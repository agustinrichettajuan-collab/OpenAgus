//! Boulevards put into streets with a click a section (from junction to junction, or on through
//! them), taken out again, and the lanes for turning left that are cut out of one before a
//! junction, with its traffic lights ([`crate::boulevard`], [`crate::junction::TurnLane`]).

use super::lane_buttons::Span;
use super::*;
use crate::boulevard::{self, Look, Top};
use crate::junction::{TurnLane, DEFAULT_STORAGE, DEFAULT_TAPER};
use crate::signal_plan::{Choice, Template, Times};

/// What a click does.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Does {
    #[default]
    Lay,
    /// The lane for turning left before the junction clicked beside, put in or taken away.
    Turn,
    /// The gap between two roads that part at a junction.
    Fill,
    Remove,
}

pub struct Tool {
    pub on: bool,
    pub others_were: bool,
    pub does: Does,
    pub look: Look,
    /// On through the junctions, which then leave it whole where side streets come in.
    pub on_through: bool,
    /// A tree every so many metres, of the kind chosen in the plant tool or the first installed.
    pub trees: bool,
    pub apart: f64,
    /// Traffic lights where a lane for turning left is made, with a time of its own for it.
    pub lights: bool,
    /// How far out between two roads that part a gap is filled (m), and whether it is by itself
    /// where a boulevard laid runs into one.
    pub long: f64,
    pub fills: bool,
}

impl Default for Tool {
    fn default() -> Tool {
        Tool { on: false, others_were: false, does: Does::Lay, look: Look::default(), on_through: true, trees: false, apart: 12.0, lights: true, long: super::boulevard_fill::LONG, fills: true }
    }
}

/// How near a street's end a click is for that junction (m).
const REACH: f64 = 90.0;

impl Editor {
    fn boulevard_span(&self) -> Span {
        if self.boulevard.on_through { Span::Through } else { Span::Road }
    }

    /// A click with the tool.
    pub fn boulevard_click(&mut self, assets: &mut Assets, lib: &Library) {
        let Some(c) = self.cursor.map(|c| c.truncate()) else { return };
        if self.boulevard.does == Does::Turn { return self.turn_click(assets, c) }
        if self.boulevard.does == Does::Fill { return self.fill_click(assets, lib, c) }
        if self.boulevard.does == Does::Remove && self.unfill(assets, c) { return }
        let Some(s) = self.section_at(assets, c) else { return self.error(tr("Click on a street", "Click on a street").to_string()) };
        let Some(k) = self.doc.as_ref().and_then(|d| d.find_spline(s.ids[0]).map(|f| f.0)) else { return };
        let picked = [(k, s.ids[0])];
        let span = self.boulevard_span();
        let roots = assets.roots();
        let ids: Vec<(TileKey, i64)> = self.pieces_of(assets, &picked, span).iter().map(|p| (p.key, p.id)).collect();
        if self.boulevard.does == Does::Remove {
            let r = roots.clone();
            self.swap_with(assets, &picked, span, tr("Boulevard taken out", "Boulevard taken out"), None, &move |rel, _| boulevard::made(&r, rel).map(|m| m.of).ok_or_else(|| anyhow::anyhow!(tr("This street has no boulevard made with this tool", "This street has no boulevard made with this tool"))));
            self.select(None);
            return;
        }
        let (look, r) = (self.boulevard.look, roots.clone());
        // (the junctions on its way are made again: they leave it whole where they can)
        let kept = self.medians.keep;
        self.medians.keep = kept || self.boulevard.on_through;
        let done = self.swap_with(assets, &picked, span, tr("Boulevard laid", "Boulevard laid"), None, &move |rel, left| boulevard::make(&r, rel, &look, left));
        self.medians.keep = kept;
        self.select(None);
        if done && self.boulevard.trees { self.boulevard_trees(assets, lib, &ids) }
        if done && self.boulevard.fills {
            let ids: Vec<i64> = ids.iter().map(|i| i.1).collect();
            self.fill_after(assets, lib, &ids);
        }
        self.replan = true;
    }

    /// The street type chosen with this boulevard in it, to draw new streets with.
    pub fn draw_with_boulevard(&mut self, assets: &mut Assets) {
        let Some(rel) = self.road_type.clone() else { return self.error(tr("Pick a road type in the catalogue first", "Сначала выберите тип дороги в каталоге").to_string()) };
        let left = self.doc.as_ref().is_some_and(|d| d.global.left_hand_traffic);
        let roots = assets.roots();
        let plain = if crate::bridge::info(&roots.content, &rel).is_some() { crate::bridge::made(&roots, &rel, None).unwrap_or(rel) } else { rel };
        match boulevard::make(&roots, &plain, &self.boulevard.look, left) {
            Ok(rel) => {
                assets.spline_wait(&rel, 5000);
                self.new_types = true;
                self.boulevard.on = false;
                self.took(rel, true);
                self.replan = true;
                self.toast(tr("Draw: the new streets have this boulevard", "Draw: the new streets have this boulevard"));
            }
            Err(e) => self.error(e.to_string()),
        }
    }

    /// The trees that stand on them: those chosen in the plant tool, else some installed.
    pub(super) fn boulevard_mix(&mut self, lib: &Library) -> Option<Vec<String>> {
        let tree = |f: &str| lib.find(f).is_some_and(|a| a.category == crate::library::Category::Trees);
        let mut mix: Vec<String> = self.plant_mix.iter().filter(|f| tree(f)).cloned().collect();
        if mix.is_empty() {
            // (palms and planes are what such boulevards have; else any tree)
            let all: Vec<&crate::library::Asset> = lib.filter(crate::library::Kind::Object, Some(crate::library::Category::Trees), "").collect();
            let named = |w: &[&str]| all.iter().filter(|a| { let n = a.name.to_lowercase(); w.iter().any(|x| n.contains(x)) }).take(4).map(|a| a.rel.clone()).collect::<Vec<_>>();
            mix = named(&["palm", "platan", "tipa", "jacaranda", "fresno", "plane"]);
            if mix.is_empty() { mix = all.iter().filter(|a| !a.name.to_lowercase().contains("bush")).take(3).map(|a| a.rel.clone()).collect() }
        }
        if mix.is_empty() {
            self.toast(tr("There are no trees installed to plant", "There are no trees installed to plant"));
            return None;
        }
        Some(mix)
    }

    /// Trees down the middle of the boulevards just laid, in a step of their own.
    fn boulevard_trees(&mut self, assets: &mut Assets, lib: &Library, ids: &[(TileKey, i64)]) {
        let Some(mix) = self.boulevard_mix(lib) else { return };
        let mut spots: Vec<(DVec2, f64)> = Vec::new();
        for (k, id) in ids {
            let Some(s) = self.doc.as_ref().and_then(|d| d.spline(*k, *id)).cloned() else { continue };
            let Some((lo, hi, _)) = self.island_of(assets, &s.file) else { continue };
            let c = omsi_geometry::SplineCurve::from_map(&s, tile_origin(*k));
            let x = (lo + hi) / 2.0 * if s.mirror { -1.0 } else { 1.0 };
            let n = ((s.length - 6.0) / self.boulevard.apart.max(3.0)).floor();
            if n < 0.0 { continue }
            let step = if n > 0.0 { (s.length - 6.0) / n } else { 0.0 };
            for i in 0..=n as usize {
                let at = 3.0 + step * i as f64;
                spots.push((c.point_at(at).truncate() + roads::right(c.heading_at(at)) * x, 0.0));
            }
        }
        if spots.is_empty() { return }
        let places: Vec<DVec2> = spots.iter().map(|s| s.0).collect();
        self.plant_osm(&places, &mix);
    }

    /// The raised strip in a road type's middle: from, to, and how high it stands.
    pub(super) fn island_of(&mut self, assets: &mut Assets, rel: &str) -> Option<(f64, f64, f64)> {
        let key = rel.to_lowercase();
        if let Some(i) = self.islands.get(&key) { return *i }
        let i = std::fs::read(assets.resolve(rel)).ok().and_then(|b| boulevard::island(&crate::sli::Sli::from_bytes(&b)));
        self.islands.insert(key, i);
        i
    }

    /// The junction a click on a street is for (the nearer end of its section), and the heading
    /// of the street out of it.
    fn junction_beside(&self, assets: &mut Assets, c: DVec2) -> Option<(TileKey, i64, f64, f64)> {
        let s = self.section_at(assets, c)?;
        let (first, last) = (s.line.first()?.truncate(), s.line.last()?.truncate());
        let long: f64 = s.line.windows(2).map(|w| (w[1] - w[0]).length()).sum();
        let ends = if (first - c).length() < (last - c).length() { [first, last] } else { [last, first] };
        for (n, e) in ends.into_iter().enumerate() {
            if n > 0 || (e - c).length() > REACH.max(long * 0.6) { break }
            let mut best: Option<(f64, TileKey, i64, f64)> = None;
            for id in self.own_plates() {
                for a in self.arms_of_plate(assets, id) {
                    if !s.ids.contains(&a.id) { continue }
                    let doc = self.doc.as_ref()?;
                    let Some(q) = doc.spline(a.key, a.id) else { continue };
                    let curve = omsi_geometry::SplineCurve::from_map(q, tile_origin(a.key));
                    let (p, h) = if a.at_end { (curve.end_point().truncate(), curve.heading_at(q.length) + 180.0) } else { (curve.point_at(0.0).truncate(), curve.heading_at(0.0)) };
                    let d = (p - e).length();
                    if d < 3.0 && best.is_none_or(|b| d < b.0) {
                        let k = doc.tiles.iter().find(|(_, t)| t.tile.objects.iter().any(|o| o.id == id)).map(|t| *t.0)?;
                        best = Some((d, k, id, roads::norm_deg(h)));
                    }
                }
            }
            if let Some((_, k, id, h)) = best { return Some((k, id, h, long)) }
        }
        None
    }

    /// The lane for turning left on the street clicked, before the junction it is nearest: made,
    /// or taken away where there is one.
    fn turn_click(&mut self, assets: &mut Assets, c: DVec2) {
        let Some((k, id, out, long)) = self.junction_beside(assets, c) else {
            return self.error(tr("Click on a street with a boulevard, near the junction where they turn", "Click on a street with a boulevard, near the junction where they turn").to_string());
        };
        let Some(content) = self.content_dir.clone() else { return };
        let Some(file) = self.doc.as_ref().and_then(|d| d.object(k, id)).map(|o| o.file.clone()) else { return };
        let mut new = self.junction_options.get(&id).cloned().unwrap_or_else(|| crate::junction::Options::read(&omsi_cfg::resolve_path(&content, &file)));
        let apart = |a: f64, b: f64| roads::signed_deg(a - b).abs();
        if new.turns.iter().any(|t| apart(t.out, out) < 25.0 && t.has_lane()) {
            new.turns.retain(|t| apart(t.out, out) >= 25.0);
            // (its time in the lights goes with the last of them)
            if !new.turns.iter().any(|t| t.has_lane()) && new.plan.as_ref().is_some_and(|p| matches!(p.template, Template::ProtectedTurn | Template::TeeThree)) { new.plan = None }
            self.set_junction_options(id, new);
            return self.toast(tr("The lane for turning left is taken away", "The lane for turning left is taken away"));
        }
        // (a short block: no more than two fifths of it, so that both its ends can have one)
        let room = (long * 0.42).clamp(16.0, DEFAULT_TAPER + DEFAULT_STORAGE);
        let k2 = room / (DEFAULT_TAPER + DEFAULT_STORAGE);
        new.turns.retain(|t| apart(t.out, out) >= 25.0);
        new.turns.push(TurnLane { out, taper: (DEFAULT_TAPER * k2 * 0.8).max(10.0), storage: (DEFAULT_STORAGE * k2 * 1.2).max(6.0) });
        // (the boulevard opens at a junction where people turn)
        if new.median.is_some() {
            let arms = self.junction_arms(k, id);
            if arms.iter().any(|a| apart(*a, out) < 25.0) && new.median.is_some_and(|m| { let o = self.doc.as_ref().and_then(|d| d.object(k, id)).map_or(0.0, |o| o.rot[0]); let m = m + o; apart(m, out) < 30.0 || apart(m + 180.0, out) < 30.0 }) { new.median = None }
        }
        let arms = self.arms_of_plate(assets, id).len();
        if self.boulevard.lights && arms >= 3 {
            if !new.lights { new.look = self.medians.look.clone() }
            new.lights = true;
            if new.plan.is_none() { new.plan = Some(Choice { template: if arms == 3 { Template::TeeThree } else { Template::ProtectedTurn }, times: Times { greens: Vec::new(), yellow: 3.0, all_red: 2.0, red_yellow: 2.0 } }) }
        }
        self.set_junction_options(id, new);
        self.select(None);
        self.toast(tr("Lane for turning left made: click again to take it away", "Lane for turning left made: click again to take it away"));
    }

    /// The street under the cursor, with what a click would do.
    pub(super) fn boulevard_extras(&self, x: &mut FrameExtras, cam: &crate::camera::Camera, assets: &mut Assets) {
        let Some(c) = self.cursor.filter(|_| self.cursor_in_view).map(|c| c.truncate()) else { return };
        if self.boulevard.does == Does::Turn {
            let Some((_, _, out, long)) = self.junction_beside(assets, c) else { return };
            let Some(s) = self.section_at(assets, c) else { return };
            let (first, last) = (s.line[0], s.line[s.line.len() - 1]);
            let from_first = (first.truncate() - c).length() < (last.truncate() - c).length();
            let line: Vec<DVec3> = if from_first { s.line.clone() } else { s.line.iter().rev().copied().collect() };
            // (the stretch it takes, an arrow turning left at its end)
            let room = (long * 0.42).clamp(16.0, DEFAULT_TAPER + DEFAULT_STORAGE);
            let mut run = vec![line[0] + DVec3::Z * 0.4];
            let mut got = 0.0;
            for w in line.windows(2) {
                let l = (w[1] - w[0]).length();
                if got + l >= room { run.push(w[0] + (w[1] - w[0]) * ((room - got) / l.max(1e-6)) + DVec3::Z * 0.4); break }
                got += l;
                run.push(w[1] + DVec3::Z * 0.4);
            }
            let col = [1.0, 0.78, 0.18, 0.92];
            shapes::ribbon(&mut x.overlay, cam, &run, 1.1, col);
            let (tip, d) = (run[0], -roads::dir(out));
            let left = DVec2::new(-d.y, d.x) * if self.doc.as_ref().is_some_and(|d| d.global.left_hand_traffic) { -1.0 } else { 1.0 };
            let turn = [tip, tip + (d * 2.5).extend(0.0), tip + (d * 4.0 + left * 1.6).extend(0.0), tip + (d * 4.4 + left * 4.5).extend(0.0)];
            shapes::ribbon(&mut x.overlay, cam, &turn, 0.8, col);
            let (e, n) = (turn[3], d);
            let v = |p: DVec2| OverlayPoint { pos: p.extend(e.z + 0.02), color: [col[0] as f32, col[1] as f32, col[2] as f32, 0.95] };
            x.overlay.extend([v(e.truncate() + left * 2.4), v(e.truncate() + n * 1.5), v(e.truncate() - n * 1.5)]);
            return;
        }
        if self.boulevard.does == Does::Fill { return self.gap_extras(x, cam, assets, c) }
        let Some(s) = self.section_at(assets, c) else { return };
        let line: Vec<DVec3> = s.line.iter().map(|p| *p + DVec3::Z * 0.35).collect();
        let remove = self.boulevard.does == Does::Remove;
        let look = self.boulevard.look;
        let col = if remove { [0.95, 0.30, 0.22, 0.75] } else { match look.top { Top::Grass => [0.36, 0.72, 0.28, 0.85], Top::Paving | Top::Concrete => [0.80, 0.78, 0.70, 0.85], Top::Brick => [0.76, 0.36, 0.26, 0.85] } };
        shapes::ribbon(&mut x.overlay, cam, &line, look.width as f32, col);
    }
}
