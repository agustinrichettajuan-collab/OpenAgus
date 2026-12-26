//! Which way the cars go on a street, changed with a click a section (from junction to
//! junction): both ways, one way, the other way, and round again. The road keeps its lanes and
//! its look; its type is one with the lanes turned (`crate::lane_count::flowed`), and its
//! junctions are made again for the way they go now.

use super::lane_buttons::{Piece, Span, Work};
use super::*;
use crate::lane_count::{self, Flow};

#[derive(Default)]
pub struct Tool {
    pub on: bool,
    pub others_were: bool,
    /// On through the junctions, as long as the road is the same.
    pub on_through: bool,
    /// The sections in view: worked out again when the map or the view changes.
    seen: std::cell::RefCell<Option<Seen>>,
}

struct Seen {
    at: DVec2,
    count: u64,
    when: Instant,
    sections: Vec<Section>,
}

/// A stretch of road up to its junctions: its line the way it is drawn, and the way it goes.
#[derive(Clone)]
pub(super) struct Section {
    pub ids: Vec<i64>,
    pub line: Vec<DVec3>,
    flow: Flow,
}

const AROUND: f64 = 450.0;

impl Section {
    fn mid(&self) -> (DVec3, DVec2) {
        let long: f64 = self.line.windows(2).map(|w| (w[1] - w[0]).length()).sum();
        let mut left = long / 2.0;
        for w in self.line.windows(2) {
            let l = (w[1] - w[0]).length();
            if l >= left && l > 1e-6 { return (w[0] + (w[1] - w[0]) * (left / l), (w[1] - w[0]).truncate().normalize_or(DVec2::Y)) }
            left -= l;
        }
        (self.line[0], DVec2::Y)
    }
}

impl Editor {
    /// Which way the cars go on some pieces of a road, by the first one's line.
    pub(super) fn flow_of(&self, assets: &mut Assets, pieces: &[Piece]) -> Option<Flow> {
        let doc = self.doc.as_ref()?;
        let mut all = None;
        for p in pieces {
            let Some(s) = doc.spline(p.key, p.id) else { continue };
            let Some(m) = assets.spline(&s.file).filter(|m| m.joinable() && !m.is_track() && !m.is_ai_path()) else { continue };
            let dirs: Vec<i32> = m.def.paths.iter().filter(|p| p.kind == 0).map(|p| p.direction).collect();
            let Some(f) = Flow::of(dirs.iter()) else { continue };
            // (a mirrored piece's lanes run the other way)
            let f = if p.flip != s.mirror { f.turned() } else { f };
            all = Some(match all { None => f, Some(g) if g == f => f, _ => Flow::Both });
        }
        all
    }

    /// The cars on the roads picked going another way: `to` tells it from the way they go now,
    /// by the first piece's line. Whether it was done.
    pub fn set_flow(&mut self, assets: &mut Assets, roots: &crate::install::Roots, picked: &[(TileKey, i64)], span: Span, to: impl Fn(Flow) -> Flow) -> bool {
        let mut work: Vec<Work> = Vec::new();
        let mut types: Vec<(String, String)> = Vec::new();
        let mut why = None;
        let mut done: std::collections::HashSet<i64> = Default::default();
        for one in picked {
            if done.contains(&one.1) { continue }
            let pieces = self.pieces_of(assets, &[*one], span);
            let Some(now) = self.flow_of(assets, &pieces) else { continue };
            let to = to(now);
            let Some(doc) = self.doc.as_ref() else { return false };
            for p in &pieces {
                if !done.insert(p.id) { continue }
                let Some(s) = doc.spline(p.key, p.id) else { continue };
                if !assets.spline(&s.file).is_some_and(|m| m.joinable() && !m.is_track() && m.def.paths.iter().any(|p| p.kind == 0)) { continue }
                let own = if p.flip != s.mirror { to.turned() } else { to };
                match lane_count::flowed(roots, &s.file, own, doc.global.left_hand_traffic != s.mirror) {
                    Ok(rel) if rel.eq_ignore_ascii_case(&s.file) => {}
                    Ok(rel) => {
                        let t = (s.file.to_lowercase(), rel.clone());
                        if !types.contains(&t) { types.push(t) }
                        work.push((p.key, p.id, s.mirror, rel, Vec::new()));
                    }
                    Err(e) => why = Some(e.to_string()),
                }
            }
        }
        if work.is_empty() {
            self.error(why.unwrap_or_else(|| tr("Select a road first", "Сначала выделите дорогу").into()));
            return false;
        }
        self.new_types = true;
        self.retype_roads(assets, roots, tr("Direction of a street", "Direction of a street"), types, work, span, why, &Default::default());
        self.flows.seen.borrow_mut().take();
        true
    }

    /// Both ways, one way, the other way: what a click makes of it.
    pub fn next_flow(f: Flow) -> Flow {
        match f { Flow::Both => Flow::Along, Flow::Along => Flow::Against, Flow::Against => Flow::Both }
    }

    /// A click with the tool: the section under the cursor goes the next way.
    pub fn flow_click(&mut self, assets: &mut Assets) {
        let Some(c) = self.cursor.map(|c| c.truncate()) else { return };
        let Some(s) = self.section_at(assets, c) else { return self.error(tr("Click on a street, or on its button", "Click on a street, or on its button").to_string()) };
        let Some(k) = self.doc.as_ref().and_then(|d| d.find_spline(s.ids[0]).map(|f| f.0)) else { return };
        let roots = assets.roots();
        let span = if self.flows.on_through { Span::Through } else { Span::Road };
        if self.set_flow(assets, &roots, &[(k, s.ids[0])], span, Self::next_flow) {
            self.select(None);
            let now = { let p = self.pieces_of(assets, &[(k, s.ids[0])], Span::Road); self.flow_of(assets, &p) };
            self.toast(match now { Some(Flow::Both) => tr("Both ways", "Both ways"), _ => tr("One way", "One way") });
        }
    }

    /// The section whose button or road is nearest a place.
    pub(super) fn section_at(&self, assets: &mut Assets, p: DVec2) -> Option<Section> {
        self.look_sections(assets, p);
        let seen = self.flows.seen.borrow();
        let off = |s: &Section| -> f64 {
            let road = s.line.windows(2).map(|w| { let (a, b) = (w[0].truncate(), w[1].truncate()); let d = b - a; let t = ((p - a).dot(d) / d.length_squared().max(1e-9)).clamp(0.0, 1.0); (p - a - d * t).length() }).fold(f64::MAX, f64::min);
            road.min((s.mid().0.truncate() - p).length() - 3.0)
        };
        seen.as_ref()?.sections.iter().map(|s| (off(s), s)).filter(|s| s.0 < 9.0).min_by(|a, b| a.0.total_cmp(&b.0)).map(|s| s.1.clone())
    }

    /// The sections round a place, kept until the map or the place changes.
    fn look_sections(&self, assets: &mut Assets, at: DVec2) {
        let count = self.history.count();
        if self.flows.seen.borrow().as_ref().is_some_and(|s| s.count == count && (s.at - at).length() < AROUND * 0.4 && s.when.elapsed().as_secs_f64() < 3.0) { return }
        let Some(doc) = self.doc.as_ref() else { return };
        let mut used: std::collections::HashSet<i64> = Default::default();
        let mut sections = Vec::new();
        for (k, t) in &doc.tiles {
            let org = tile_origin(*k);
            for s in t.tile.splines.iter().filter(|s| !s.deleted) {
                if used.contains(&s.id) || (org + DVec2::new(s.pos[0], s.pos[1]) - at).length() > AROUND + s.length { continue }
                if !assets.spline(&s.file).is_some_and(|m| m.joinable() && !m.is_track() && !m.is_ai_path() && m.def.paths.iter().any(|p| p.kind == 0)) { continue }
                let pieces = self.pieces_of(assets, &[(*k, s.id)], Span::Road);
                used.extend(pieces.iter().map(|p| p.id));
                let Some(flow) = self.flow_of(assets, &pieces) else { continue };
                // (its line, the way of the first piece: the pieces that lie end to end)
                let mut runs: Vec<Vec<DVec3>> = pieces.iter().filter_map(|p| {
                    let s = doc.spline(p.key, p.id)?;
                    let c = omsi_geometry::SplineCurve::from_map(s, tile_origin(p.key));
                    let n = (s.length / 6.0).ceil().max(1.0) as usize;
                    let mut v: Vec<DVec3> = (0..=n).map(|i| c.point_at(s.length * i as f64 / n as f64)).collect();
                    if p.flip { v.reverse() }
                    Some(v)
                }).collect();
                if runs.is_empty() { continue }
                let mut line = runs.remove(0);
                while let Some((i, front)) = runs.iter().enumerate().find_map(|(i, r)| if (r[0] - *line.last().unwrap()).length() < 0.6 { Some((i, false)) } else if (*r.last().unwrap() - line[0]).length() < 0.6 { Some((i, true)) } else { None }) {
                    let mut r = runs.remove(i);
                    if front { r.pop(); r.extend(line); line = r } else { line.extend(r.into_iter().skip(1)) }
                }
                sections.push(Section { ids: std::iter::once(s.id).chain(pieces.iter().map(|p| p.id).filter(|i| *i != s.id)).collect(), line, flow });
            }
        }
        *self.flows.seen.borrow_mut() = Some(Seen { at, count, when: Instant::now(), sections });
    }

    /// A button over each section in view, with the way it goes.
    pub(super) fn flow_extras(&self, x: &mut FrameExtras, cam: &crate::camera::Camera, assets: &mut Assets) {
        self.look_sections(assets, cam.target.truncate());
        let hover = self.cursor.filter(|_| self.cursor_in_view).and_then(|c| self.section_at(assets, c.truncate())).map(|s| s.ids[0]);
        let seen = self.flows.seen.borrow();
        let Some(seen) = seen.as_ref() else { return };
        // (as large on the screen from near as from far)
        let size = (cam.distance * 0.024).clamp(1.6, 26.0);
        for s in &seen.sections {
            let on = hover == Some(s.ids[0]);
            let color = match s.flow { Flow::Both => [0.30, 0.62, 1.0, 0.95], _ => [1.0, 0.62, 0.16, 0.95] };
            let (mid, d) = s.mid();
            let up = DVec3::Z * 0.35;
            if on {
                let line: Vec<DVec3> = s.line.iter().map(|p| *p + up).collect();
                shapes::ribbon(&mut x.overlay, cam, &line, (size * 0.28) as f32, [color[0], color[1], color[2], 0.8]);
            }
            shapes::disc(&mut x.overlay, cam, mid + up, (size * if on { 1.15 } else { 1.0 }) as f32, [0.08, 0.10, 0.13, 0.92]);
            shapes::disc(&mut x.overlay, cam, mid + up * 1.1, (size * if on { 1.02 } else { 0.88 }) as f32, color);
            // the arrow, white: one head or two
            let v = |p: DVec2, z: f64| OverlayPoint { pos: p.extend(mid.z + 0.62 + z), color: [1.0, 1.0, 1.0, 1.0] };
            let (c, r) = (mid.truncate(), DVec2::new(d.y, -d.x));
            let head = |out: &mut Vec<OverlayPoint>, d: DVec2| { let b = c + d * size * 0.12; out.extend([v(c + d * size * 0.72, 0.0), v(b + r * size * 0.40, 0.0), v(b - r * size * 0.40, 0.0)]) };
            let (from, to) = match s.flow { Flow::Along => (-0.62, 0.2), Flow::Against => (-0.2, 0.62), Flow::Both => (-0.2, 0.2) };
            if s.flow != Flow::Against { head(&mut x.overlay, d) }
            if s.flow != Flow::Along { head(&mut x.overlay, -d) }
            let (a, b, h) = (c + d * size * from, c + d * size * to, r * size * 0.13);
            x.overlay.extend([v(a + h, 0.0), v(b + h, 0.0), v(b - h, 0.0), v(a + h, 0.0), v(b - h, 0.0), v(a - h, 0.0)]);
        }
    }
}
