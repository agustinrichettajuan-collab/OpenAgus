//! The way the cars go shown on the roads: on the one being drawn, on those selected and, with
//! the Roads tool, on those round the cursor. An arrow on each lane, blue where the road goes
//! both ways and orange where it goes one way (as the tool that turns them has it).

use omsi_geometry::SplineCurve;

use super::*;

/// How far from the cursor the roads there show theirs with the Roads tool (m).
const ROUND: f64 = 60.0;
const BOTH: [f32; 3] = [0.36, 0.68, 1.0];
const ONE: [f32; 3] = [1.0, 0.62, 0.16];

/// A street's lanes for cars, across it as it lies: how far right of its line, whether they run
/// along it (Some) or both ways (None); and whether it is one-way.
pub(super) fn car_lanes(def: &omsi_scenery::sli::Spline, mirror: bool) -> (Vec<(f64, Option<bool>)>, bool) {
    let s = if mirror { -1.0 } else { 1.0 };
    let lanes: Vec<(f64, Option<bool>)> = def.paths.iter().filter(|p| p.kind == 0).map(|p| (p.start[0] as f64 * s, match p.direction { 0 => Some(!mirror), 1 => Some(mirror), _ => None })).collect();
    let one = lanes.first().is_some_and(|f| f.1.is_some() && lanes.iter().all(|l| l.1 == f.1));
    (lanes, one)
}

/// An arrow lying on the road: dark under it, so that it is seen on any paving.
fn arrow(out: &mut Vec<OverlayPoint>, c: DVec3, d: DVec2, len: f64, color: [f32; 4]) {
    let r = DVec2::new(d.y, -d.x);
    for (k, up, color) in [(1.28, 0.20, [0.04, 0.05, 0.07, color[3] * 0.75]), (1.0, 0.23, color)] {
        let v = |a: f64, b: f64| OverlayPoint { pos: (c.truncate() + d * a + r * b).extend(c.z + up), color };
        let grow = (k - 1.0) * len * 0.5;
        let (tip, neck, tail) = (len * 0.5 + grow, len * 0.02, -len * 0.5 - grow * 0.6);
        let (wide, thin) = (len * 0.27 + grow * 0.7, len * 0.075 + grow * 0.5);
        let neck = neck - grow * 0.5;
        out.extend([v(tip, 0.0), v(neck, wide), v(neck, -wide)]);
        out.extend([v(neck, thin), v(tail, thin), v(tail, -thin), v(neck, thin), v(tail, -thin), v(neck, -thin)]);
    }
}

/// The arrows along one piece of road (`c`: its line on the map).
fn along(out: &mut Vec<OverlayPoint>, def: &omsi_scenery::sli::Spline, mirror: bool, c: &SplineCurve, far: f64, alpha: f32) {
    let (lanes, one) = car_lanes(def, mirror);
    if lanes.is_empty() || c.length < 1.0 {
        return;
    }
    let len = (far * 0.028).clamp(2.4, 9.0);
    let step = (len * 4.5).max(14.0);
    let n = (c.length / step).round().max(1.0) as usize;
    // (seen from far there is no room for each lane's: one for each way)
    let mut shown: Vec<(f64, Option<bool>)> = lanes.clone();
    if len > 4.5 {
        shown.clear();
        for way in [Some(true), Some(false), None] {
            let xs: Vec<f64> = lanes.iter().filter(|l| l.1 == way).map(|l| l.0).collect();
            if !xs.is_empty() { shown.push((xs.iter().sum::<f64>() / xs.len() as f64, way)) }
        }
    }
    let base = if one { ONE } else { BOTH };
    for i in 0..n {
        let s = c.length * (i as f64 + 0.5) / n as f64;
        let (p, h) = (c.point_at(s), c.heading_at(s));
        let (d, r) = (roads::dir(h), roads::right(h));
        for (x, way) in &shown {
            let color = [base[0], base[1], base[2], alpha];
            let at = |ahead: f64| (p.truncate() + r * *x + d * ahead).extend(p.z + surface(def, if mirror { -*x } else { *x }));
            match way {
                Some(true) => arrow(out, at(0.0), d, len, color),
                Some(false) => arrow(out, at(0.0), -d, len, color),
                None => {
                    arrow(out, at(len * 0.45), d, len * 0.8, color);
                    arrow(out, at(-len * 0.45), -d, len * 0.8, color);
                }
            }
        }
    }
}

/// The road's height over its line at `x` across it.
fn surface(def: &omsi_scenery::sli::Spline, x: f64) -> f64 {
    let tops = def.profiles.iter().flat_map(|p| p.points.windows(2)).filter_map(|w| {
        let (a, b) = (w[0].x as f64, w[1].x as f64);
        ((b - a).abs() > 1e-4 && x >= a.min(b) && x <= a.max(b)).then(|| w[0].z as f64 + (w[1].z - w[0].z) as f64 * (x - a) / (b - a))
    });
    // (a tunnel's ceiling is no road)
    tops.filter(|z| *z < 1.5).fold(f64::MIN, f64::max).max(-1.0)
}

impl Editor {
    /// The arrows over what is drawn, selected or near the cursor.
    pub(super) fn way_extras(&self, x: &mut FrameExtras, cam: &crate::camera::Camera, assets: &mut Assets) {
        if !self.show_ways || self.drawing_paths() || self.tool == Tool::Traffic || self.flows.on && self.tool == Tool::Roads {
            return;
        }
        let Some(doc) = self.doc.as_ref() else { return };
        let far = cam.distance;
        if far > 900.0 {
            return;
        }
        let mut out = Vec::new();
        // those selected, and with the Roads tool those round the cursor
        let picked: std::collections::HashSet<i64> = self.selection().into_iter().filter_map(|s| if let Sel::Spline(_, id) = s { Some(id) } else { None }).collect();
        let about = self.cursor.filter(|_| self.tool == Tool::Roads && self.cursor_in_view).map(|c| c.truncate());
        if about.is_some() || !picked.is_empty() {
            for (k, t) in &doc.tiles {
                let org = tile_origin(*k);
                for s in t.tile.splines.iter().filter(|s| !s.deleted) {
                    let on = picked.contains(&s.id);
                    let near = about.is_some_and(|c| (org + DVec2::new(s.pos[0], s.pos[1]) - c).length() < ROUND + s.length);
                    if !on && !near {
                        continue;
                    }
                    let Some(m) = assets.spline(&s.file).filter(|m| m.joinable() && !m.is_track() && !m.is_ai_path()) else { continue };
                    let c = SplineCurve::from_map(s, org);
                    if !on && about.is_some_and(|a| (0..=8).all(|i| (c.point_at(s.length * i as f64 / 8.0).truncate() - a).length() > ROUND)) {
                        continue;
                    }
                    along(&mut out, &m.def, s.mirror, &c, far, if on { 0.95 } else { 0.55 });
                }
            }
        }
        // the road being drawn (one put in place of another keeps the way that one goes, which
        // the arrows on it tell already)
        if !self.swapping() {
            for (rel, s, _) in &x.ghost_splines {
                if let Some(m) = assets.spline(rel).filter(|m| m.joinable() && !m.is_track() && !m.is_ai_path()) {
                    along(&mut out, &m.def, s.mirror, &SplineCurve::from_map(s, DVec2::ZERO), far, 0.95);
                }
            }
        }
        x.overlay.extend(out);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_arrows_go_the_way_of_the_lanes() {
        let path = |x: f32, direction: i32| omsi_scenery::PathDef { kind: 0, start: [x, 0.0, 0.0], direction, ..Default::default() };
        let street = omsi_scenery::sli::Spline { paths: vec![path(-2.0, 1), path(2.0, 0)], ..Default::default() };
        assert_eq!(car_lanes(&street, false), (vec![(-2.0, Some(false)), (2.0, Some(true))], false));
        // (mirrored, traffic still keeps to the side of the way it goes the other way round)
        assert_eq!(car_lanes(&street, true), (vec![(2.0, Some(true)), (-2.0, Some(false))], false));
        let one = omsi_scenery::sli::Spline { paths: vec![path(-2.0, 0), path(2.0, 0)], ..Default::default() };
        assert!(car_lanes(&one, false).1 && car_lanes(&one, true) == (vec![(2.0, Some(false)), (-2.0, Some(false))], true));
        let mut out = Vec::new();
        let s = MapSpline { length: 60.0, ..Default::default() };
        along(&mut out, &one, false, &SplineCurve::from_map(&s, DVec2::ZERO), 50.0, 1.0);
        // two lanes, four of them along 60 m; the tip ahead of the tail
        assert_eq!(out.len(), 2 * 4 * 18);
        assert!(out[0].pos.y > out[4].pos.y);
    }
}
