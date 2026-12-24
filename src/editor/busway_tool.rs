//! Bus corridors in the middle of avenues: the button that gives a road one (or takes it
//! away), and the tool that puts stations on it, a click each. What they are made of:
//! [`crate::busway`]. A station is a stretch of the corridor of a type with room for its
//! platforms; at its ends the lanes shift over a taper, or in the junction it lies at.

use super::lane_buttons::{Span, Work};
use super::stop_tool::{Settings as StopSet, Spot};
use super::*;
use crate::bay::RoadLine;
use crate::busway::{self, Frame, Look, Part, KERB_HIGH};
use crate::junction::Arm;
use crate::lane_count::Moved;
use crate::stop_model::{Kind, Style, Tint};

/// Where a station's platforms are.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Place {
    /// One on each side of a junction, each for the buses of its way.
    Corner,
    /// One, for the buses of the side pointed at, between their lane and the cars.
    One,
    /// One for each way, across from each other.
    Facing,
    /// One between the two bus lanes, for buses with doors on that side.
    Central,
}

impl Place {
    pub const ALL: [Place; 4] = [Place::Corner, Place::One, Place::Facing, Place::Central];

    pub fn name(self) -> &'static str {
        match self {
            Place::Corner => tr("At a junction, one on each side of it", "At a junction, one on each side of it"),
            Place::One => tr("One platform, for this side's buses", "One platform, for this side's buses"),
            Place::Facing => tr("Two platforms, across from each other", "Two platforms, across from each other"),
            Place::Central => tr("One in the middle (buses with doors on the left)", "One in the middle (buses with doors on the left)"),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Settings {
    pub place: Place,
    /// At a junction: the platforms after it, as the buses go (else before it).
    pub after: bool,
    pub name: String,
    pub style: Style,
    pub tint: Tint,
    pub buses: u8,
    pub apart: bool,
    /// A second lane beside the platform, so that other buses pass.
    pub pass: bool,
    /// The post with the bus on it.
    pub totem: bool,
    pub width: f64,
    /// How long the lanes take to shift at an end that is no junction (m).
    pub taper: f64,
}

impl Default for Settings {
    fn default() -> Settings {
        Settings { place: Place::Corner, after: false, name: String::new(), style: Style::Straight, tint: Tint::Yellow, buses: 2, apart: true, pass: false, totem: true, width: 2.0, taper: 20.0 }
    }
}

impl Settings {
    fn platform(&self) -> f64 {
        StopSet { kind: Kind::Platform, buses: self.buses, ..Default::default() }.length()
    }

    fn taper(&self) -> f64 {
        self.taper.clamp(10.0, 50.0)
    }
}

#[derive(Default)]
pub struct Tool {
    pub on: bool,
    pub others_were: bool,
    pub settings: Settings,
    pub look: Look,
    plan: Option<Result<Vec<Site>, String>>,
}

/// The room left behind a platform, and before it at the junction's crossing (m).
const BEHIND: f64 = 0.1;
const NOSE: f64 = 4.0;

/// A station's stretch worked out: where along the road's line, its type, its platforms.
#[derive(Debug, Clone)]
struct Site {
    road: (TileKey, i64),
    line: RoadLine,
    of: busway::Made,
    whole: Frame,
    mirror: bool,
    from: f64,
    to: f64,
    /// The platforms' middle.
    mid: f64,
    part: Part,
    frame: Frame,
    /// Each platform's place across (its kerb, which way is away from it), whether its buses go
    /// along the line.
    platforms: Vec<(f64, f64, bool)>,
    /// The junction it lies at, and the heading of the road out of it.
    junction: Option<(i64, f64)>,
}

/// How far each side's kerb moves from one type to another, as [`Editor::retype_roads`] wants it.
fn moved(from: [f64; 2], to: [f64; 2]) -> Vec<(f64, Moved)> {
    [(1.0, 1), (-1.0, 0)].map(|(sg, i)| (sg, Moved { by: (to[i] - from[i]) * sg, from: from[i] * sg - 0.4, gone: None })).into_iter().filter(|m| m.1.by.abs() > 1e-6).collect()
}

fn on_first() -> String {
    tr("Point at a road with a bus corridor (a button in the road's properties gives it one)", "Point at a road with a bus corridor (a button in the road's properties gives it one)").to_string()
}

impl Editor {
    fn picked_roads(&self) -> Vec<(TileKey, i64)> {
        self.selection().into_iter().filter_map(|s| if let Sel::Spline(k, id) = s { Some((k, id)) } else { None }).collect()
    }

    /// Whether the roads picked have a corridor already, and whether one is a station's.
    pub fn has_busway(&self) -> (bool, bool) {
        let Some(doc) = self.doc.as_ref() else { return (false, false) };
        let files: Vec<&str> = self.picked_roads().into_iter().filter_map(|(k, id)| doc.spline(k, id)).map(|s| s.file.as_str()).filter(|f| busway::is_busway(f)).collect();
        (!files.is_empty(), files.iter().any(|f| f.contains("_station_")))
    }

    /// The selected roads given a bus corridor in their middle, or (`on` false) made again
    /// without; from junction to junction, or on through them.
    pub fn set_busway(&mut self, assets: &mut Assets, roots: &crate::install::Roots, on: bool, span: Span) {
        let picked = self.picked_roads();
        // (a corridor begins and ends at junctions)
        let span = if span == Span::Through { span } else { Span::Road };
        let pieces = self.pieces_of(assets, &picked, span);
        let look = self.busway.look;
        let Some(doc) = self.doc.as_ref() else { return };
        let left_hand = doc.global.left_hand_traffic;
        // (each old type: the new one, what moves, the frame its rules are numbered by, and where
        // the green strip was)
        type New = (busway::Type, Vec<(f64, Moved)>, Option<Frame>, (f64, f64));
        let mut types: std::collections::HashMap<String, Result<Option<New>, String>> = Default::default();
        let (mut work, mut why): (Vec<Work>, _) = (Vec::new(), None);
        let mut strips: Vec<(TileKey, i64, f64, f64)> = Vec::new();
        let mut rules: std::collections::HashMap<i64, Vec<omsi_map::MapRule>> = Default::default();
        for p in &pieces {
            let Some(s) = doc.spline(p.key, p.id) else { continue };
            if !assets.spline(&s.file).is_some_and(|m| m.joinable() && !m.is_track()) {
                continue;
            }
            let done = types.entry(s.file.to_lowercase()).or_insert_with(|| {
                let was = busway::made(roots, &s.file);
                if was.as_ref().is_some_and(|m| m.part != Part::Whole) {
                    return Err(tr("Take the stations off this road first", "Сначала уберите станции с этой дороги").into());
                }
                let make = |of: &str, look: &Look, left: bool| busway::make(roots, of, look, left, Part::Whole).map_err(|e| e.to_string());
                match (on, was) {
                    (true, None) => {
                        let t = make(&s.file, &look, left_hand)?;
                        let (m, strip) = (moved(t.frame.were, t.frame.kerbs), t.frame.strip);
                        Ok(Some((t, m, None, strip)))
                    }
                    (false, Some(m)) => {
                        let mut t = make(&m.of, &m.look, m.left_hand)?;
                        let (mv, from) = (moved(t.frame.kerbs, t.frame.were), t.frame.clone());
                        // (the avenue itself: its lanes all there, by their own numbers)
                        t.rel = m.of.clone();
                        t.frame.ids = (0..64).collect();
                        Ok(Some((t, mv, Some(from), (0.0, 0.0))))
                    }
                    _ => Ok(None),
                }
            });
            match done {
                Ok(Some((t, mv, from, strip))) => {
                    work.push((p.key, p.id, s.mirror, t.rel.clone(), mv.clone()));
                    rules.insert(p.id, t.rules(&s.rules, from.as_ref()));
                    let m = if s.mirror { -1.0 } else { 1.0 };
                    if strip.1 - strip.0 > 0.5 { strips.push((p.key, p.id, (strip.0 * m).min(strip.1 * m), (strip.0 * m).max(strip.1 * m))) }
                }
                Ok(None) => {}
                Err(e) => why = Some(e.clone()),
            }
        }
        // (a station beyond a taper is part of the corridor as well)
        if !on && why.is_none() {
            let plates: Vec<i64> = self.own_plates().into_iter().collect();
            let near = |ed: &Editor, a: &Arm| ed.doc.as_ref().and_then(|d| d.spline(a.key, a.id)).is_some_and(|s| s.file.contains("_station_"));
            for id in plates {
                let arms = self.arms_of_plate(assets, id);
                if arms.len() == 2 && arms.iter().any(|a| work.iter().any(|w| w.1 == a.id)) && arms.iter().any(|a| near(self, a)) {
                    why = Some(tr("Take the stations off this road first", "Сначала уберите станции с этой дороги").into());
                }
            }
        }
        // (a road with stations on it is not half changed)
        if work.is_empty() || (!on && why.is_some()) {
            return self.error(why.unwrap_or_else(|| tr("Select a road first", "Сначала выделите дорогу").into()));
        }
        let list: Vec<(String, String)> = types.into_iter().filter_map(|(k, v)| v.ok().flatten().map(|v| (k, v.0.rel))).collect();
        let what = tr("Bus corridor", "Bus corridor");
        let mark = self.history.mark();
        self.clear_strip(&strips);
        self.retype_roads(assets, roots, what, list, work, span, why, &rules);
        self.history.merge_since(mark, what);
    }

    /// What stands on a boulevard's green strip taken away: the corridor takes its place.
    fn clear_strip(&mut self, strips: &[(TileKey, i64, f64, f64)]) {
        let Some(doc) = self.doc.as_mut() else { return };
        if strips.is_empty() {
            return;
        }
        let curves: Vec<(omsi_geometry::SplineCurve, f64, f64)> = strips.iter().filter_map(|(k, id, lo, hi)| doc.spline(*k, *id).map(|s| (omsi_geometry::SplineCurve::from_map(s, tile_origin(*k)), *lo, *hi))).collect();
        let mut out: Vec<(TileKey, i64)> = Vec::new();
        for (k, t) in &doc.tiles {
            for o in t.tile.objects.iter().filter(|o| !is_own_junction(&o.file) && o.var_parent.is_none()) {
                let p = tile_origin(*k) + DVec2::new(o.pos[0], o.pos[1]);
                let on = curves.iter().any(|(c, lo, hi)| {
                    if (c.point_at(c.length / 2.0).truncate() - p).length() > c.length / 2.0 + 20.0 {
                        return false;
                    }
                    let n = c.length.ceil().max(1.0) as usize;
                    let s = (0..=n).map(|i| c.length * i as f64 / n as f64).min_by(|a, b| (c.point_at(*a).truncate() - p).length().total_cmp(&(c.point_at(*b).truncate() - p).length())).unwrap();
                    let d = p - c.point_at(s).truncate();
                    let x = d.dot(roads::right(c.heading_at(s)));
                    x > lo + 0.2 && x < hi - 0.2 && d.length() < x.abs() + 1.0
                });
                if on { out.push((*k, o.id)) }
            }
        }
        self.history.begin(tr("Bus corridor", "Bus corridor"));
        for k in out.iter().map(|o| o.0).chain(strips.iter().map(|r| r.0)) { self.history.touch_tile(doc, k) }
        self.history.touch_global(doc);
        let n = out.len();
        for (k, id) in out { doc.delete_object(k, id) }
        for (k, id, lo, hi) in strips {
            let Some(t) = doc.tiles.get_mut(k) else { continue };
            let Some(i) = t.tile.splines.iter().position(|s| s.id == *id) else { continue };
            let m = if t.tile.splines[i].mirror { -1.0 } else { 1.0 };
            t.tile.spline_attachments.retain(|a| a.spline_index != i as i32 || !((lo + 0.2..hi - 0.2).contains(&(a.offset[0] * m))));
            t.touch_content();
        }
        self.history.commit();
        if n > 0 {
            self.toast(format!("{} {n}", tr("Objects taken off the green strip:", "Objects taken off the green strip:")));
        }
    }

    // --------------------------------------------------------------------------- the stations

    /// A station's stretch on the corridor through `road`. `place`: its middle along the road's
    /// line, or the end of the line it lies at (true: the far one). `sides`: the platforms' (1
    /// right of the line, -1 left; none: between the lanes).
    fn site(&self, roots: &crate::install::Roots, road: (TileKey, i64), at: Result<f64, bool>, sides: &[f64], bulge: bool, set: &Settings) -> Result<Site, String> {
        let doc = self.doc.as_ref().ok_or_else(String::new)?;
        let s = doc.spline(road.0, road.1).ok_or_else(on_first)?;
        let ms = if s.mirror { -1.0 } else { 1.0 };
        // (a stop beside an ordinary road: its outer lane there given to the footway)
        let of = if bulge && !busway::is_busway(&s.file) { busway::Made { of: s.file.clone(), look: self.busway.look, part: Part::Whole, left_hand: doc.global.left_hand_traffic } } else { busway::made(roots, &s.file).ok_or_else(on_first)? };
        let bulge = bulge && !busway::is_busway(&s.file);
        let taken = || tr("There is a station here already", "There is a station here already").to_string();
        if of.part != Part::Whole {
            return Err(taken());
        }
        let chain = crate::pocket::chain_of(doc, road.0, road.1);
        let line = RoadLine { pieces: chain.iter().filter_map(|c| doc.spline(c.0, c.1).map(|q| (c.2, omsi_geometry::SplineCurve::from_map(q, tile_origin(c.0))))).collect() };
        let (total, half, taper) = (line.total(), set.platform() / 2.0, set.taper());
        let short = || format!("{} ({:.0} m)", tr("The road is too short here for a station of that length", "The road is too short here for a station of that length"), 2.0 * half + NOSE + 1.0);
        if total < 2.0 * half + NOSE + 1.0 {
            return Err(short());
        }
        // (up to the road's end where no taper and a bit of road fit beyond it)
        let rest = taper + 4.0;
        let (from, to, mid) = match at {
            Ok(m) => {
                let m = m.clamp(half + 0.8, total - half - 0.8);
                let (a, b) = (m - half - 1.5 - taper / 2.0, m + half + 1.5 + taper / 2.0);
                (if a < rest { 0.0 } else { a }, if total - b < rest { total } else { b }, m)
            }
            Err(far) => {
                let l = NOSE + 2.0 * half + 1.5 + taper / 2.0;
                let l = if total - l < rest { total } else { l };
                if far { (total - l, total, total - NOSE - half) } else { (0.0, l, NOSE + half) }
            }
        };
        for (ck, cid, a) in &chain {
            let Some(q) = doc.spline(*ck, *cid) else { continue };
            if a + q.length > from + 0.01 && *a < to - 0.01 && (!q.file.eq_ignore_ascii_case(&s.file) || q.mirror != s.mirror) {
                return Err(if q.file.contains("_station_") { taken() } else { tr("The road changes its type where the station would be", "The road changes its type where the station would be").into() });
            }
        }
        let bulged = Part::Bulge { right: sides.first().is_some_and(|q| q * ms > 0.0) };
        let whole = busway::make(roots, &of.of, &of.look, of.left_hand, if bulge { bulged } else { Part::Whole }).map_err(|e| e.to_string())?.frame;
        let whole = if bulge { busway::plain(&of.of, &whole).frame } else { whole };
        let wide = set.width.clamp(1.7, 5.0);
        let part = if bulge {
            bulged
        } else if sides.is_empty() {
            if whole.lanes.len() < 2 {
                return Err(tr("A platform in the middle needs a bus lane on each side of it", "A platform in the middle needs a bus lane on each side of it").into());
            }
            Part::Station { left: 0.0, right: 0.0, middle: 2.0 * wide, pass: false }
        } else {
            let on = |right: bool| if sides.iter().any(|q| (q * ms > 0.0) == right) { wide + BEHIND } else { 0.0 };
            let (left, right) = (on(false), on(true));
            if (left > 0.0 && whole.left.is_none()) || (right > 0.0 && whole.right.is_none()) {
                return Err(tr("There are no cars on that side of the corridor", "There are no cars on that side of the corridor").into());
            }
            Part::Station { left, right, middle: 0.0, pass: set.pass }
        };
        let frame = busway::make(roots, &of.of, &of.look, of.left_hand, part).map_err(|e| e.to_string())?.frame;
        // (the way of the bus lane right or left of the middle, as the line goes)
        let along = |right: bool| (if right { frame.lanes.last() } else { frame.lanes.first() }.map_or(0, |l| l.1) == 0) != s.mirror;
        let mut platforms = Vec::new();
        if let Some((a, b)) = frame.middle {
            platforms.push((b * ms, -ms, along(true)));
            platforms.push((a * ms, ms, along(false)));
        }
        for q in sides {
            let right = q * ms > 0.0;
            let x = if right { frame.right.map(|r| r.0) } else { frame.left.map(|l| l.1) }.unwrap_or(0.0);
            platforms.push((x * ms, *q, along(right)));
        }
        Ok(Site { road, line, of, whole, mirror: s.mirror, from, to, mid, part, frame, platforms, junction: None })
    }

    /// Whether the buses right (1) or left (-1) of the corridor's middle go along the road's line.
    fn buses_along(&self, roots: &crate::install::Roots, road: (TileKey, i64), side: f64) -> Option<bool> {
        let s = self.doc.as_ref()?.spline(road.0, road.1)?;
        let m = busway::made(roots, &s.file)?;
        let f = busway::make(roots, &m.of, &m.look, m.left_hand, Part::Whole).ok()?.frame;
        let right = (side > 0.0) != s.mirror;
        if (if right { f.right } else { f.left }).is_none() {
            return None;
        }
        Some((if right { f.lanes.last() } else { f.lanes.first() }?.1 == 0) != s.mirror)
    }

    fn sites(&mut self, assets: &mut Assets, p: DVec2) -> Result<Vec<Site>, String> {
        let roots = assets.roots();
        let doc = self.doc.as_ref().ok_or_else(String::new)?;
        let place = self.busway.settings.place;
        if place == Place::Corner {
            // the junction pointed at, and the corridor's arms at it
            let mut plates: Vec<(f64, i64)> = self.own_plates().into_iter().filter_map(|id| doc.tiles.iter().find_map(|(k, t)| t.tile.objects.iter().find(|o| o.id == id).map(|o| ((tile_origin(*k) + DVec2::new(o.pos[0], o.pos[1]) - p).length(), id)))).filter(|d| d.0 < 60.0).collect();
            plates.sort_by(|a, b| a.0.total_cmp(&b.0));
            let mut problem = None;
            for (_, id) in plates {
                let arms = self.arms_of_plate(assets, id);
                if arms.len() < 3 {
                    continue;
                }
                let mut out = Vec::new();
                for a in &arms {
                    let Some(doc) = self.doc.as_ref() else { continue };
                    let Some(s) = doc.spline(a.key, a.id).filter(|s| busway::is_busway(&s.file)) else { continue };
                    let c = omsi_geometry::SplineCurve::from_map(s, tile_origin(a.key));
                    let (end, h) = if a.at_end { (c.point_at(s.length), c.heading_at(s.length) + 180.0) } else { (c.point_at(0.0), c.heading_at(0.0)) };
                    let chain = crate::pocket::chain_of(doc, a.key, a.id);
                    // (which end of the road's line that is)
                    let start = chain.first().is_some_and(|f| f.1 == a.id && !a.at_end && (chain.len() > 1 || end.truncate() == c.point_at(0.0).truncate()));
                    let far = !start;
                    // (before the junction: the buses that come into it)
                    let side = [1.0, -1.0].into_iter().find(|q| self.buses_along(&roots, (a.key, a.id), *q).is_some_and(|along| (along == far) != self.busway.settings.after));
                    let Some(side) = side else { continue };
                    match self.site(&roots, (a.key, a.id), Err(far), &[side], false, &self.busway.settings) {
                        Ok(mut s) => {
                            s.junction = Some((id, roads::norm_deg(h)));
                            out.push(s);
                        }
                        Err(e) => problem = Some(e),
                    }
                }
                if !out.is_empty() {
                    return Ok(out);
                }
            }
            return Err(problem.unwrap_or_else(|| tr("Point at a junction on a road with a bus corridor", "Point at a junction on a road with a bus corridor").into()));
        }
        let (k, id, _) = crate::pocket::road_near(doc, p, 18.0, &mut |f| busway::is_busway(f)).ok_or_else(on_first)?;
        let chain = crate::pocket::chain_of(doc, k, id);
        let line = RoadLine { pieces: chain.iter().filter_map(|c| doc.spline(c.0, c.1).map(|q| (c.2, omsi_geometry::SplineCurve::from_map(q, tile_origin(c.0))))).collect() };
        let (at, lat) = line.project(p);
        let sides: &[f64] = match place { Place::Central => &[], Place::Facing => &[1.0, -1.0], _ => if lat >= 0.0 { &[1.0] } else { &[-1.0] } };
        Ok(vec![self.site(&roots, (k, id), Ok(at), sides, false, &self.busway.settings)?])
    }

    pub(super) fn plan_station(&mut self, assets: &mut Assets) {
        self.busway.plan = None;
        let Some(c) = self.cursor.map(|c| c.truncate()) else { return };
        self.busway.plan = Some(self.sites(assets, c));
    }

    pub fn station_problem(&self) -> Option<&str> {
        match &self.busway.plan {
            Some(Err(e)) if !e.is_empty() => Some(e),
            _ => None,
        }
    }

    /// A click with the tool: the station laid, in one step.
    pub fn station_click(&mut self, assets: &mut Assets) {
        let Some(c) = self.cursor.map(|c| c.truncate()) else { return };
        let sites = match self.sites(assets, c) {
            Ok(p) => p,
            Err(e) => return self.error(e),
        };
        self.busway.plan = None;
        let what = tr("Bus corridor station", "Bus corridor station");
        let mark = self.history.mark();
        // (the way to the platforms: a crossing over each of those arms)
        if let Some((id, _)) = sites[0].junction {
            let k = self.doc.as_ref().and_then(|d| d.tiles.iter().find(|(_, t)| t.tile.objects.iter().any(|o| o.id == id)).map(|t| *t.0));
            if let Some(k) = k {
                let mut o = self.junction_options_of(k, id);
                let new: Vec<f64> = sites.iter().filter_map(|s| s.junction.map(|j| j.1)).filter(|h| !o.crossing_at(*h)).collect();
                if !new.is_empty() {
                    o.crossings.extend(new);
                    self.junction_options.insert(id, o.clone());
                    self.pending_options.insert(id, o);
                }
            }
        }
        let mut made = Vec::new();
        let mut wrong = None;
        for s in &sites {
            match self.lay_station(assets, s, &self.busway.settings.clone()) {
                Ok(m) => made.extend(m),
                Err(e) => { wrong = Some(e); break }
            }
        }
        self.history.merge_since(mark, what);
        if let Some(e) = wrong {
            return self.error(e);
        }
        self.set_selection(made.iter().map(|m| Sel::Object(m.0, m.1)).collect());
        self.toast(tr("Station laid", "Station laid"));
    }

    fn lay_station(&mut self, assets: &mut Assets, p: &Site, set: &Settings) -> Result<Vec<(TileKey, i64)>, String> {
        let roots = assets.roots();
        let new = busway::make(&roots, &p.of.of, &p.of.look, p.of.left_hand, p.part).map_err(|e| e.to_string())?;
        let what = tr("Bus corridor station", "Bus corridor station");
        self.history.begin(what);
        let doc = self.doc.as_mut().ok_or_else(String::new)?;
        for c in crate::pocket::chain_of(doc, p.road.0, p.road.1) { self.history.touch_tile(doc, c.0) }
        self.history.touch_global(doc);
        let cut = match crate::pocket::cut_out(doc, p.road.0, p.road.1, p.from, p.to) {
            Ok(c) => c,
            Err(e) => {
                self.history.rollback(doc);
                return Err(e.into());
            }
        };
        let mv = moved(p.whole.kerbs, new.frame.kerbs);
        let mut rules = std::collections::HashMap::new();
        let mut work: Vec<Work> = Vec::new();
        let mut old = String::new();
        for (k, id) in &cut.inner {
            let Some(s) = doc.spline(*k, *id) else { continue };
            old = s.file.to_lowercase();
            rules.insert(*id, new.rules(&s.rules, Some(&p.whole)));
            work.push((*k, *id, p.mirror, new.rel.clone(), mv.clone()));
        }
        self.history.commit();
        self.retype_roads(assets, &roots, what, vec![(old, new.rel.clone())], work, Span::Selected(set.taper()), None, &rules);
        // the platforms
        self.history.begin(what);
        let mut made = Vec::new();
        for (kerb, out, along) in &p.platforms {
            let stop = StopSet { kind: Kind::Platform, style: set.style, tint: set.tint, name: set.name.clone(), buses: set.buses, apart: set.apart, bay: false, road: false, both: false, totem: set.totem, width: match (p.part, p.frame.right.or(p.frame.left)) { (Part::Station { middle, .. }, _) if middle > 0.0 => middle / 2.0 - 0.02, (Part::Bulge { .. }, Some((a, b))) => set.width.min(b - a), _ => set.width } };
            let spot = Spot { line: p.line.clone(), mid: p.mid, kerb: *kerb, out: *out, along: *along, road: p.frame.road, walk: KERB_HIGH };
            made.extend(self.put_stop(&spot, &stop, None)?);
        }
        self.history.commit();
        Ok(made)
    }

    /// Where a stop of the stop tool goes in the outer lane of the road at `p`, on the side it is
    /// on (and on the other as well).
    fn bulges(&self, assets: &mut Assets, p: DVec2, stop: &StopSet) -> Result<Vec<Site>, String> {
        let roots = assets.roots();
        let doc = self.doc.as_ref().ok_or_else(String::new)?;
        let mut ok: std::collections::HashMap<String, bool> = Default::default();
        let mut wanted = |f: &str| *ok.entry(f.to_lowercase()).or_insert_with(|| assets.spline(f).is_some_and(|m| m.joinable() && !m.is_track() && !m.is_ai_path() && m.def.paths.iter().any(|p| p.kind == 0)));
        let none = || tr("Point at a road, on the side the stop is to be", "Наведите на дорогу с той стороны, где нужна остановка").to_string();
        let (k, id, _) = crate::pocket::road_near(doc, p, 16.0, &mut wanted).ok_or_else(none)?;
        if doc.spline(k, id).is_some_and(|s| busway::is_busway(&s.file)) {
            return Err(tr("This road has a bus corridor or a stop like that already", "This road has a bus corridor or a stop like that already").into());
        }
        let chain = crate::pocket::chain_of(doc, k, id);
        let line = RoadLine { pieces: chain.iter().filter_map(|c| doc.spline(c.0, c.1).map(|q| (c.2, omsi_geometry::SplineCurve::from_map(q, tile_origin(c.0))))).collect() };
        let (at, lat) = line.project(p);
        let side = if lat >= 0.0 { 1.0 } else { -1.0 };
        let set = Settings { name: stop.name.clone(), style: stop.style, tint: stop.tint, buses: stop.buses, apart: stop.apart, width: stop.width, totem: stop.totem, pass: false, ..self.busway.settings.clone() };
        let mut out = vec![self.site(&roots, (k, id), Ok(at), &[side], true, &set)?];
        if stop.both {
            // (behind the first: one stretch is of one type)
            let l = out[0].to - out[0].from + 1.5 * set.taper() + 8.0;
            let total = line.total();
            let c = if at - l > l / 2.0 { at - l } else { at + l };
            if c + l / 2.0 > total {
                return Err(tr("The road is too short here for one on each side", "The road is too short here for one on each side").into());
            }
            out.push(self.site(&roots, (k, id), Ok(c), &[-side], true, &set)?);
        }
        Ok(out)
    }

    pub(super) fn plan_bulge(&mut self, assets: &mut Assets, p: DVec2) {
        let set = self.stops.settings.clone();
        self.busway.plan = Some(self.bulges(assets, p, &set));
    }

    /// The stop tool's stop in the road's outer lane, in one step.
    pub(super) fn lay_bulges(&mut self, assets: &mut Assets, p: DVec2) -> Result<Vec<(TileKey, i64)>, String> {
        let stop = self.stops.settings.clone();
        let mut made = Vec::new();
        let mark = self.history.mark();
        let sites = self.bulges(assets, p, &stop)?;
        self.busway.plan = None;
        let set = Settings { name: stop.name.clone(), style: stop.style, tint: stop.tint, buses: stop.buses, apart: stop.apart, width: stop.width, totem: stop.totem, pass: false, ..self.busway.settings.clone() };
        for (i, s) in sites.iter().enumerate() {
            // (the road's line is another once it is cut: worked out again)
            let s = if i == 0 { s.clone() } else {
                let at = s.line.offset(s.mid, 0.0);
                let doc = self.doc.as_ref().ok_or_else(String::new)?;
                let (k, id, _) = crate::pocket::road_near(doc, at, 3.0, &mut |f| f.eq_ignore_ascii_case(&s.of.of)).ok_or_else(String::new)?;
                let chain = crate::pocket::chain_of(doc, k, id);
                let line = RoadLine { pieces: chain.iter().filter_map(|c| doc.spline(c.0, c.1).map(|q| (c.2, omsi_geometry::SplineCurve::from_map(q, tile_origin(c.0))))).collect() };
                let side = s.platforms[0].1;
                self.site(&assets.roots(), (k, id), Ok(line.project(at).0), &[side], true, &set)?
            };
            made.extend(self.lay_station(assets, &s, &set)?);
        }
        self.history.merge_since(mark, tr("Bus stop", "Остановка"));
        Ok(made)
    }

    /// The stations of the selected roads taken away: the corridor runs through as before.
    pub fn take_stations(&mut self, assets: &mut Assets, roots: &crate::install::Roots) {
        let what = tr("Station taken away", "Station taken away");
        let picked = self.picked_roads();
        let pieces = self.pieces_of(assets, &picked, Span::Road);
        let Some(doc) = self.doc.as_ref() else { return };
        let mut work: Vec<Work> = Vec::new();
        let mut rules = std::collections::HashMap::new();
        let mut types: Vec<(String, String)> = Vec::new();
        let mut area: Vec<(omsi_geometry::SplineCurve, f64, f64)> = Vec::new();
        for p in &pieces {
            let Some(s) = doc.spline(p.key, p.id) else { continue };
            let Some(m) = busway::made(roots, &s.file).filter(|m| m.part != Part::Whole) else { continue };
            let make = |part: Part| busway::make(roots, &m.of, &m.look, m.left_hand, part);
            let Ok(was) = make(m.part) else { continue };
            let new = if matches!(m.part, Part::Bulge { .. }) { busway::plain(&m.of, &was.frame) } else { match make(Part::Whole) { Ok(t) => t, _ => continue } };
            rules.insert(p.id, new.rules(&s.rules, Some(&was.frame)));
            work.push((p.key, p.id, s.mirror, new.rel.clone(), moved(was.frame.kerbs, new.frame.kerbs)));
            if !types.iter().any(|t| t.0 == s.file.to_lowercase()) { types.push((s.file.to_lowercase(), new.rel.clone())) }
            let k = was.frame.kerbs;
            area.push((omsi_geometry::SplineCurve::from_map(s, tile_origin(p.key)), if s.mirror { -k[1] } else { k[0] }, if s.mirror { -k[0] } else { k[1] }));
        }
        if work.is_empty() {
            return self.error(tr("Select the road at a station first", "Select the road at a station first"));
        }
        // its platforms, on the roadway between the road's kerbs
        let stops: Vec<(TileKey, i64)> = doc.tiles.iter().flat_map(|(k, t)| t.tile.objects.iter().filter(|o| crate::stop_model::is_own(&o.file)).map(move |o| (*k, o.id, tile_origin(*k) + DVec2::new(o.pos[0], o.pos[1])))).filter(|(_, _, q)| area.iter().any(|(c, lo, hi)| {
            let n = c.length.ceil().max(1.0) as usize;
            let s = (0..=n).map(|i| c.length * i as f64 / n as f64).min_by(|a, b| (c.point_at(*a).truncate() - *q).length().total_cmp(&(c.point_at(*b).truncate() - *q).length())).unwrap();
            let d = *q - c.point_at(s).truncate();
            let x = d.dot(roads::right(c.heading_at(s)));
            x > lo + 0.5 && x < hi - 0.5 && d.length() < x.abs() + 1.0
        })).map(|s| (s.0, s.1)).collect();
        let ids: Vec<i64> = work.iter().map(|w| w.1).collect();
        let work_rules = work.first().and_then(|w| rules.get(&w.1).map(|r| (w.3.clone(), r.clone())));
        let mark = self.history.mark();
        self.history.begin(what);
        if let Some(doc) = self.doc.as_mut() {
            for (k, id) in stops {
                self.history.touch_tile(doc, k);
                doc.delete_object(k, id);
            }
        }
        self.history.commit();
        let known: std::collections::HashSet<i64> = self.doc.iter().flat_map(|d| d.tiles.values()).flat_map(|t| t.tile.splines.iter().map(|s| s.id)).collect();
        self.retype_roads(assets, roots, what, types, work, Span::Road, None, &rules);
        // the tapers: the road is one again
        let tapers: Vec<i64> = self.own_plates().into_iter().filter(|id| {
            let arms = self.arms_of_plate(assets, *id);
            let file = |a: &Arm| self.doc.as_ref().and_then(|d| d.spline(a.key, a.id)).map(|s| s.file.to_lowercase());
            arms.len() == 2 && arms.iter().any(|a| ids.contains(&a.id)) && file(&arms[0]) == file(&arms[1])
        }).collect();
        self.history.begin(what);
        if let Some(doc) = self.doc.as_mut() {
            for k in doc.tiles.keys().copied().collect::<Vec<_>>() { self.history.touch_tile(doc, k) }
            self.history.touch_global(doc);
        }
        for id in tapers { self.dissolve(assets, id); }
        // (the bits of road laid there again keep the rules of the road they are of)
        if let (Some(doc), Some(w)) = (self.doc.as_mut(), work_rules) {
            for t in doc.tiles.values_mut() {
                for s in t.tile.splines.iter_mut().filter(|s| s.file.eq_ignore_ascii_case(&w.0) && !known.contains(&s.id)) {
                    s.rules = w.1.clone();
                    busway::renew_rules("", &w.0, &mut s.rules);
                }
            }
        }
        self.finish_step();
        self.history.commit();
        self.history.merge_since(mark, what);
    }

    /// The tool over the view: the stretch and the platforms where they will be.
    pub(super) fn station_extras(&self, x: &mut FrameExtras, cam: &crate::camera::Camera, w: f32) {
        match &self.busway.plan {
            Some(Ok(sites)) => {
                let stop = &self.stops.settings;
                let (half, wide) = if self.stops.on { (stop.length() / 2.0, stop.width) } else { (self.busway.settings.platform() / 2.0, self.busway.settings.width) };
                for p in sites {
                    let lift = |s: f64, lat: f64| p.line.offset(s, lat).extend(p.line.point(s).z + 0.35);
                    let run = |to: &mut FrameExtras, a: f64, b: f64, lat: f64, w: f32, c: [f32; 4]| {
                        let n = ((b - a) / 3.0).ceil().max(1.0) as usize;
                        for i in 0..n { line(&mut to.overlay, cam, lift(a + (b - a) * i as f64 / n as f64, lat), lift(a + (b - a) * (i + 1) as f64 / n as f64, lat), w, c) }
                    };
                    let ms = if p.mirror { -1.0 } else { 1.0 };
                    for k in p.frame.kerbs { run(x, p.from, p.to, k * ms, w, [1.0, 1.0, 1.0, 0.9]) }
                    let c = [0.35, 0.9, 0.45, 0.95];
                    for (kerb, out, _) in &p.platforms {
                        for l in [*kerb, kerb + out * wide] { run(x, p.mid - half, p.mid + half, l, w * 1.3, c) }
                        for s in [-half, half] { line(&mut x.overlay, cam, lift(p.mid + s, *kerb), lift(p.mid + s, kerb + out * wide), w * 1.3, c) }
                    }
                }
            }
            Some(Err(_)) => if let Some(c) = self.cursor { disc(&mut x.overlay, cam, c, w * 3.0, [1.0, 0.3, 0.3, 0.9]) },
            None => {}
        }
    }
}
