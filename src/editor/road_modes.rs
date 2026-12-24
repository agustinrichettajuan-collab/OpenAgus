//! The ways the Roads tool draws: to the cursor (its own way), straight, by one bend or two, a
//! grid of blocks; and a road's type changed with a click. With "parallel" on, a second road
//! runs beside the one drawn.

use super::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum RoadMode {
    /// An arc on from where the road starts, to the cursor.
    #[default]
    Auto,
    Straight,
    /// Start, the corner it rounds, end.
    Curve,
    /// Start, two corners, end: an S, or a bend that opens or closes.
    Complex,
    /// A corner, the end of one side, how far the blocks go.
    Grid,
    /// A click on a road gives it the type chosen, from junction to junction.
    Replace,
}

/// The most blocks a grid has along one side.
const MOST_BLOCKS: usize = 12;

/// How far apart a road and its parallel are drawn when the program is opened (m, edge to edge).
pub const PARALLEL_GAP: f64 = 4.0;

/// A curve that leaves `pts[0]` for `pts[1]` and comes to the last point from the one before it.
pub(super) fn through(pts: &[DVec2]) -> Option<Vec<Seg>> {
    match *pts {
        [p, q] => roads::straight(p, q).map(|s| vec![s]),
        [p, b, q] => {
            // (a bend put on the road's own line is no bend)
            let ((h0, h1), (l0, l1)) = ((roads::heading_of(b - p), roads::heading_of(q - b)), ((b - p).length(), (q - b).length()));
            if l0 < 1.0 || l1 < 1.0 {
                return roads::straight(p, q).map(|s| vec![s]);
            }
            let turn = roads::signed_deg(h1 - h0).abs();
            if turn < 0.5 {
                return roads::straight(p, q).map(|s| vec![s]);
            }
            if turn > 170.0 {
                return None;
            }
            // the arc that touches both sides, as wide as the shorter one lets it; the rest of the
            // longer side straight
            let t = l0.min(l1);
            let (a, z) = (b - roads::dir(h0) * t, b + roads::dir(h1) * t);
            let mut out: Vec<Seg> = roads::straight(p, a).into_iter().collect();
            let from = out.last().map(|s| s.end()).unwrap_or(p);
            out.push(roads::arc_to(from, h0, z)?);
            out.extend(roads::straight(z, q));
            Some(out)
        }
        [p, b, c, q] => {
            if (b - p).length() < 1.0 || (c - b).length() < 1.0 || (q - c).length() < 1.0 {
                return through(&[p, if (b - p).length() < 1.0 { c } else { b }, q]);
            }
            // two rounded corners, meeting halfway between them
            let m = (b + c) * 0.5;
            let mut out = through(&[p, b, m])?;
            out.extend(through(&[m, c, q])?);
            Some(out)
        }
        _ => None,
    }
}

/// The road `lat` metres to the right of one (to the left: less than nothing). None where a bend
/// is too tight for it.
pub(super) fn beside(segs: &[Seg], lat: f64) -> Option<Vec<Seg>> {
    segs.iter()
        .map(|s| {
            let start = s.start + roads::right(s.heading) * lat;
            if s.radius == 0.0 {
                return Some(Seg { start, ..*s });
            }
            let r = s.radius - lat;
            (r.signum() == s.radius.signum() && r.abs() >= roads::MIN_RADIUS).then(|| Seg { start, radius: r, length: s.length * r / s.radius, ..*s })
        })
        .collect()
}

fn turned_round(segs: &[Seg]) -> Vec<Seg> {
    segs.iter().rev().map(roads::reverse).collect()
}

impl Editor {
    /// The mode in force: the other road tools and paths have their own ways.
    pub fn drawing_mode(&self) -> RoadMode {
        let other = self.drawing_paths() || self.multi.on || self.bus_pocket || self.fork_tool || self.roundabout || self.insert_crossing.on || self.level.on || self.stops.on || self.busway.on || self.poles.on || self.flows.on;
        if other { RoadMode::Auto } else { self.road_mode }
    }

    pub fn set_road_mode(&mut self, m: RoadMode) {
        self.road_mode = m;
        self.road_start = None;
        self.road_plan = None;
        self.road_bends.clear();
        self.grid_pts.clear();
        if m != RoadMode::Auto {
            (self.bus_pocket, self.fork_tool, self.roundabout) = (false, false, false);
            self.insert_crossing.on = false;
            self.level.on = false;
            self.stops.on = false;
            self.poles.on = false;
            self.flows.on = false;
            self.busway.on = false;
            self.multi.on = false;
            self.multi.stop();
        }
    }

    /// How many corners are still to be clicked before the road's end.
    pub(super) fn bends_left(&self) -> usize {
        let n = match self.drawing_mode() {
            RoadMode::Curve => 1,
            RoadMode::Complex => 2,
            _ => 0,
        };
        n - self.road_bends.len().min(n)
    }

    /// A corner for the cursor: the first one after a road's end lies on that road's line, so
    /// the new road goes on from it without a kink.
    pub(super) fn bend_at(&self, start: &Anchor, fixed: bool, c: DVec2) -> DVec2 {
        let q = self.snap_point(c);
        let p = start.pos.truncate();
        if fixed && self.road_bends.is_empty() {
            let d = roads::dir(start.heading);
            return p + d * (q - p).dot(d).max(1.0);
        }
        if self.snap_angle && self.road_bends.is_empty() {
            let d = q - p;
            return p + roads::dir(snap_deg(roads::heading_of(d), self.angle_step)) * d.length();
        }
        q
    }

    /// The road for the mode in force from its start to `target`. `None`: the usual way.
    pub(super) fn plan_by_mode(&self, start: &Anchor, fixed: bool, target: DVec2, end: Option<&Anchor>) -> Option<Option<Vec<Seg>>> {
        let p = start.pos.truncate();
        match self.drawing_mode() {
            RoadMode::Straight if fixed => {
                let d = roads::dir(start.heading);
                let len = (target - p).dot(d);
                Some(roads::straight(p, p + d * len.max(0.0)).map(|s| vec![s]))
            }
            RoadMode::Straight => Some(roads::straight(p, target).map(|s| vec![s])),
            RoadMode::Curve | RoadMode::Complex => {
                let mut pts = vec![p];
                pts.extend(&self.road_bends);
                // (onto a road's end: the last corner moves onto that end's line)
                if let (Some(e), Some(b)) = (end.filter(|e| e.mid.is_none()), self.road_bends.last()) {
                    let d = roads::dir(e.heading);
                    let on = target + d * (*b - target).dot(d).max(1.0);
                    if fixed && self.road_bends.len() == 1 {
                        return Some(roads::plan(start, true, target, Some(e)));
                    }
                    *pts.last_mut().unwrap() = on;
                }
                pts.push(target);
                Some(through(&pts))
            }
            _ => None,
        }
    }

    // ------------------------------------------------------------ parallel

    /// How far beside the drawn road the second one runs (m, right of it more than nothing):
    /// on the side oncoming traffic has.
    fn parallel_lat(&self, half: f64) -> f64 {
        let left = self.doc.as_ref().map(|d| d.global.left_hand_traffic).unwrap_or(false);
        let d = 2.0 * half + self.parallel_gap.max(0.0);
        if left != self.parallel_other_side { d } else { -d }
    }

    /// The second road for one planned: beside it, and the other way where it is one-way.
    pub(super) fn parallel_plan(&self, assets: &mut Assets, segs: &[Seg]) -> Option<Vec<Seg>> {
        let m = assets.spline(self.road_type.as_deref()?)?;
        let out = beside(segs, self.parallel_lat(m.half_width as f64))?;
        Some(if one_way_out(&m, false).is_some() { turned_round(&out) } else { out })
    }

    pub(super) fn parallel_on(&self) -> bool {
        self.parallel && !self.drawing_paths() && !matches!(self.drawing_mode(), RoadMode::Grid | RoadMode::Replace)
    }

    /// Lay the second road, inside the open step of the first.
    pub(super) fn lay_parallel(&mut self, assets: &mut Assets, rel: &str, segs: &[Seg], z: (f64, f64), half: f64) {
        let Some(plan) = self.parallel_plan(assets, segs) else {
            self.error(tr("The bend is too tight for a road beside it", "Слишком крутой поворот для параллельной дороги"));
            return;
        };
        let pieces = roads::split(&plan, 50.0);
        let Some(doc) = self.doc.as_ref() else { return };
        if pieces.iter().any(|p| !doc.tiles.contains_key(&tile_of(p.start))) {
            self.error(tr("The road leaves the map: add tiles there first", "Дорога выходит за карту: сначала добавьте тайлы"));
            return;
        }
        let (first, last) = (pieces[0], *pieces.last().unwrap());
        let back = (first.start - segs[0].start).length() > (last.end() - segs[0].start).length();
        let (z0, z1) = if back { (z.1, z.0) } else { z };
        // (on from the parallel of the road before, where that ends here in line)
        let meet = |doc: &Document, p: DVec2, z: f64, out: f64| -> Option<Anchor> {
            let (k, id, at_end) = selection::free_end_at(doc, p)?;
            let s = doc.spline(k, id)?;
            let c = omsi_geometry::SplineCurve::from_map(s, tile_origin(k));
            let (q, h) = if at_end { (c.end_point(), c.heading_at(s.length)) } else { (c.point_at(0.0), c.heading_at(0.0) + 180.0) };
            ((q.z - z).abs() < 1.0 && roads::signed_deg(h - out).abs() < 2.0 && s.file.eq_ignore_ascii_case(rel)).then_some(Anchor { pos: q, heading: roads::norm_deg(h), spline: Some((k, id, at_end)), mid: None })
        };
        let a = meet(doc, first.start, z0, first.heading);
        let b = meet(doc, last.end(), z1, last.end_heading() + 180.0);
        let start = a.unwrap_or(Anchor { pos: first.start.extend(z0), heading: first.heading, ..Default::default() });
        let Some(made) = self.lay_road(assets, rel, &pieces, z0, z1, start, b, half) else { return };
        if self.auto_junctions && self.joins(assets) && !self.drawing_track(assets) {
            self.fold_now = true;
            self.make_junctions(assets, &made, half, None, None);
            self.fold_now = false;
        }
    }

    // ------------------------------------------------------------ grid

    /// The grid's streets for the cursor now: those along its first side, then those across;
    /// while its first side is being drawn, only that.
    pub(super) fn grid_plan(&self) -> Option<(Vec<Seg>, Vec<Seg>)> {
        let c = self.snap_point(self.cursor?.truncate());
        let a = *self.grid_pts.first()?;
        let block = |v: f64| if v.is_finite() { v.clamp(20.0, 500.0) } else { 100.0 };
        let (long, deep) = (block(self.grid_block[0]), block(self.grid_block[1]));
        let to = self.grid_pts.get(1).copied().unwrap_or(c) - a;
        if to.length() < 1.0 {
            return None;
        }
        let mut h = roads::heading_of(to);
        if self.snap_angle {
            h = snap_deg(h, self.angle_step);
        }
        let n = ((to.length() / long).round() as usize).clamp(1, MOST_BLOCKS);
        let (d, r) = (roads::dir(h), roads::right(h));
        if self.grid_pts.len() < 2 {
            return Some((roads::straight(a, a + d * long * n as f64).into_iter().collect(), Vec::new()));
        }
        let off = (c - a).dot(r);
        let r = if off < 0.0 { -r } else { r };
        let m = ((off.abs() / deep).round() as usize).clamp(1, MOST_BLOCKS);
        let along = (0..=m).filter_map(|j| { let p = a + r * deep * j as f64; roads::straight(p, p + d * long * n as f64) }).collect();
        let across = (0..=n).filter_map(|i| { let p = a + d * long * i as f64; roads::straight(p, p + r * deep * m as f64) }).collect();
        Some((along, across))
    }

    pub(super) fn grid_click(&mut self, assets: &mut Assets) {
        let Some(rel) = self.road_type.clone() else {
            self.toast(tr("Pick a road type in the catalogue first", "Сначала выберите тип дороги в каталоге"));
            return;
        };
        let Some(c) = self.cursor else { return };
        if self.grid_pts.is_empty() {
            self.grid_pts.push(self.snap_point(c.truncate()));
            return;
        }
        let Some((along, across)) = self.grid_plan() else { return };
        if self.grid_pts.len() == 1 {
            // (kept as it was drawn: whole blocks, at the angle it snapped to)
            self.grid_pts.push(along[0].end());
            return;
        }
        let Some(half) = assets.spline(&rel).map(|m| m.half_width as f64) else { return };
        let Some(doc) = self.doc.as_mut() else { return };
        let streets: Vec<Vec<Seg>> = along.iter().chain(&across).map(|s| roads::split(&[*s], 50.0)).collect();
        if streets.iter().flatten().any(|p| !doc.tiles.contains_key(&tile_of(p.start)) || !doc.tiles.contains_key(&tile_of(p.end() - roads::dir(p.heading) * 0.5))) {
            self.error(tr("The grid leaves the map: add tiles there first", "Сетка выходит за карту: сначала добавьте тайлы"));
            return;
        }
        self.grid_pts.clear();
        self.history.begin(tr("Build a grid of streets", "Строительство сетки улиц"));
        let keys: Vec<TileKey> = doc.tiles.keys().copied().collect();
        for k in keys {
            self.history.touch_tile(doc, k);
        }
        self.history.touch_global(doc);
        let mut n = 0;
        self.fold_now = true;
        for pieces in streets {
            let (a, b) = (pieces[0], *pieces.last().unwrap());
            let Some(doc) = self.doc.as_ref() else { break };
            let (z0, z1) = (doc.ground(a.start), doc.ground(b.end()));
            let start = Anchor { pos: a.start.extend(z0), heading: a.heading, ..Default::default() };
            let Some(made) = self.lay_road(assets, &rel, &pieces, z0, z1, start, None, half) else { continue };
            if self.auto_junctions {
                n += self.make_junctions(assets, &made, half, None, None);
            }
        }
        self.fold_now = false;
        self.finish_step();
        self.toast(format!("{} {n}", tr("Junctions made:", "Перекрёстков создано:")));
    }

    // ------------------------------------------------------------ replace

    /// The road a click would give the chosen type: its pieces from junction to junction.
    pub(super) fn replace_target(&self, assets: &mut Assets) -> Vec<Sel> {
        let (Some(doc), Some(c)) = (self.doc.as_ref(), self.cursor) else { return Vec::new() };
        let Some((k, id, _)) = crate::switches::spline_at(doc, c.truncate(), 8.0) else { return Vec::new() };
        let is_road = doc.spline(k, id).and_then(|s| assets.spline(&s.file)).is_some_and(|m| m.joinable() && !m.is_track());
        if is_road { crate::trolley::road_chain(doc, k, id) } else { Vec::new() }
    }

    pub(super) fn replace_click(&mut self, assets: &mut Assets) {
        let Some(rel) = self.road_type.clone() else {
            self.toast(tr("Pick a road type in the catalogue first", "Сначала выберите тип дороги в каталоге"));
            return;
        };
        if !assets.spline(&rel).is_some_and(|m| m.joinable() && !m.is_track()) {
            return;
        }
        let road = self.replace_target(assets);
        let Some(doc) = self.doc.as_mut() else { return };
        let old: Vec<(TileKey, i64)> = road.iter().filter_map(|s| if let Sel::Spline(k, id) = *s { Some((k, id)) } else { None }).filter(|(k, id)| doc.spline(*k, *id).is_some_and(|s| !s.file.eq_ignore_ascii_case(&rel))).collect();
        if old.is_empty() {
            return;
        }
        self.history.begin(tr("Change road type", "Смена типа дороги"));
        self.history.touch_global(doc);
        for (k, id) in old {
            self.history.touch_tile(doc, k);
            if let Some(t) = doc.tiles.get_mut(&k) {
                if let Some(s) = t.tile.splines.iter_mut().find(|s| s.id == id) {
                    s.file = rel.clone();
                }
                t.touch_content();
            }
        }
        // (its junctions made again: as wide as the road is now, with its lanes)
        for j in self.junctions_at_ends(&road) {
            self.rebuild_junction(assets, j);
        }
        self.finish_step();
    }
}
