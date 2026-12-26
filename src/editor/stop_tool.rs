//! Bus stops of openMapper's own put beside a road: with the Roads tool's stop tool, one click a
//! stop, on the kerb or in a bay cut for it, and from OpenStreetMap (what one is made of:
//! [`crate::stop_model`]).

use super::*;
use crate::bay::{self, RoadLine};
use crate::stop_model::{Kind, Look, Style, Tint, HEIGHT};
use crate::stops::{StopKind, StopSettings};

/// The stop tool's settings.
#[derive(Debug, Clone, PartialEq)]
pub struct Settings {
    pub kind: Kind,
    pub style: Style,
    pub tint: Tint,
    pub name: String,
    /// How many buses a platform takes one behind the other.
    pub buses: u8,
    /// A stop of its own for each of them, with a letter.
    pub apart: bool,
    /// In a bay cut into the footway (else beside the lane).
    pub bay: bool,
    /// In the road's outer lane, which ends there: the footway stays (platforms only).
    pub road: bool,
    /// One on the other side of the road as well.
    pub both: bool,
    /// The post with the bus on it.
    pub totem: bool,
    pub width: f64,
}

impl Default for Settings {
    fn default() -> Settings {
        Settings { kind: Kind::Platform, style: Style::Straight, tint: Tint::Yellow, name: String::new(), buses: 2, apart: false, bay: false, road: false, both: false, totem: true, width: 3.0 }
    }
}

#[derive(Default)]
pub struct Tool {
    pub on: bool,
    pub others_were: bool,
    pub settings: Settings,
    plan: Option<Result<Vec<Spot>, String>>,
}

/// A place beside a road for a stop: along the road's line, across it, and which way its buses
/// go.
#[derive(Debug, Clone)]
pub(super) struct Spot {
    pub line: RoadLine,
    pub mid: f64,
    /// The kerb, right of the line (left below 0), and which way is away from the road (1, -1).
    pub kerb: f64,
    pub out: f64,
    /// Its buses go along the line (else against it).
    pub along: bool,
    /// The roadway's height at the kerb over the line, and the footway's over the roadway.
    pub road: f64,
    pub walk: f64,
}

impl Spot {
    /// It lies left of its buses.
    fn left(&self) -> bool {
        (self.out > 0.0) != self.along
    }

    fn way(&self) -> f64 {
        if self.along { 1.0 } else { -1.0 }
    }

    /// The kerb `y` metres on, the way the buses go, and their heading there.
    pub(super) fn at(&self, y: f64) -> (DVec3, f64) {
        let s = self.mid + y * self.way();
        let p = self.line.offset(s, self.kerb);
        (p.extend(self.line.point(s).z + self.road), roads::norm_deg(self.line.heading(s) + if self.along { 0.0 } else { 180.0 }))
    }
}

/// The room a bus takes at a platform (m), and the slopes at its ends besides.
pub(super) const BERTH: f64 = 13.0;
const SLOPES: f64 = 4.8;

impl Settings {
    pub fn in_road(&self) -> bool {
        self.road && !self.bay && self.kind == Kind::Platform
    }

    /// How long the stop is along the road.
    pub fn length(&self) -> f64 {
        match self.kind {
            Kind::Pole => 6.0,
            Kind::Shelter | Kind::Safe => 7.0,
            Kind::Sheet | Kind::Cement => 6.0,
            Kind::Platform => self.buses.clamp(1, 4) as f64 * BERTH + SLOPES,
        }
    }
}

impl Editor {
    /// Both sides of a road type as a stop stands beside them: (kerb, roadway's height, footway's
    /// over it, the way of the lane beside it: 0, 1 or 2), right then left as it is drawn.
    pub(super) fn sides_of(&self, assets: &mut Assets, rel: &str) -> Option<[(f64, f64, f64, i32); 2]> {
        let m = assets.spline_wait(rel, 3000)?;
        let text = omsi_cfg::vfs::read_text(&assets.resolve(rel)).ok()?;
        let lanes: Vec<(f64, f64, i32)> = m.def.paths.iter().filter(|p| p.kind == 0).map(|p| (p.start[0] as f64, p.width as f64 / 2.0, p.direction)).collect();
        if lanes.is_empty() {
            return None;
        }
        let edges = bay::roadway(&text).map(|r| (r.0 as f64, r.1 as f64, r.2 as f64)).unwrap_or_else(|| (lanes.iter().map(|l| l.0 - l.1).fold(f64::MAX, f64::min), lanes.iter().map(|l| l.0 + l.1).fold(f64::MIN, f64::max), 0.0));
        Some([1.0, -1.0].map(|s: f64| {
            let kerb = if s > 0.0 { edges.1 } else { edges.0 };
            let walk = bay::bay_texts(&text, s, 3.0).map_or(0.0, |t| (t.section.top - t.section.road_h) as f64);
            let lane = lanes.iter().max_by(|a, b| (a.0 * s).total_cmp(&(b.0 * s))).unwrap();
            (kerb, edges.2, walk.clamp(0.0, 0.4), lane.2)
        }))
    }

    /// The place for a stop `length` long beside the road nearest `p`, on the side `p` is on.
    /// `flow`: its buses' heading, if it is told. The road slid along to where it has room.
    pub(super) fn stop_place(&self, assets: &mut Assets, p: DVec2, reach: f64, length: f64, other: bool) -> Result<Spot, String> {
        let none = || tr("Point at a road, on the side the stop is to be", "Наведите на дорогу с той стороны, где нужна остановка").to_string();
        let doc = self.doc.as_ref().ok_or_else(String::new)?;
        let mut seen: std::collections::HashMap<String, bool> = Default::default();
        let mut wanted = |f: &str| *seen.entry(f.to_lowercase()).or_insert_with(|| assets.spline(f).is_some_and(|m| m.joinable() && !m.is_track() && !m.is_ai_path() && m.def.paths.iter().any(|p| p.kind == 0)));
        let (k, id, _) = crate::pocket::road_near(doc, p, reach, &mut wanted).ok_or_else(none)?;
        let s = doc.spline(k, id).ok_or_else(none)?;
        let sides = self.sides_of(assets, &s.file).ok_or_else(none)?;
        let ms = if s.mirror { -1.0 } else { 1.0 };
        let island = std::fs::read(assets.resolve(&s.file)).ok().map(|b| crate::sli::Sli::from_bytes(&b));
        let chain = crate::pocket::chain_of(doc, k, id);
        // (the run of the road that is all of this type, round the click)
        let same = |c: &(TileKey, i64, f64)| doc.spline(c.0, c.1).is_some_and(|q| q.file.eq_ignore_ascii_case(&s.file) && q.mirror == s.mirror);
        let me = chain.iter().position(|c| c.1 == id).ok_or_else(none)?;
        let first = (0..me).rev().take_while(|i| same(&chain[*i])).last().unwrap_or(me);
        let last = (me..chain.len()).take_while(|i| same(&chain[*i])).last().unwrap_or(me);
        let line = RoadLine { pieces: chain[first..=last].iter().filter_map(|c| doc.spline(c.0, c.1).map(|p| (c.2, omsi_geometry::SplineCurve::from_map(p, tile_origin(c.0))))).collect() };
        let (at, lat) = line.project(p);
        // (on the boulevard in its middle: at the kerb the click is nearer to, unless only at the
        // other one the buses have it on the side of their doors)
        if let Some((lo, hi, up)) = island.as_ref().and_then(crate::boulevard::island).filter(|i| { let x = lat * ms; x > i.0 - 0.4 && x < i.1 + 0.4 }) {
            let deep = self.stops.settings.kind.deep(self.stops.settings.width);
            if hi - lo < deep - 0.05 {
                return Err(format!("{} {deep:.1} m", tr("The boulevard is too narrow for this stop. It needs", "The boulevard is too narrow for this stop. It needs")));
            }
            let sli = island.as_ref().unwrap();
            let way = |right: bool| {
                let edge = if right { hi } else { lo };
                let lane = sli.paths.iter().filter(|p| p.kind == 0 && (p.x > edge) == right).min_by(|a, b| (a.x - edge).abs().total_cmp(&(b.x - edge).abs()));
                lane.map(|l| match l.dir { 0 => ms > 0.0, 1 => ms < 0.0, _ => right != doc.global.left_hand_traffic })
            };
            // (the edge's own side: away from the road is towards the other edge)
            let out = |right: bool| if right { -ms } else { ms };
            let doors = |right: bool| way(right).map(|along| ((out(right) > 0.0) != along) == doc.global.left_hand_traffic);
            let near = (lat * ms > (lo + hi) / 2.0) != other;
            let right = if doors(near) != Some(true) && doors(!near) == Some(true) && !other { !near } else { near };
            let along = way(right).ok_or_else(none)?;
            let (a, b) = (line.start() + length / 2.0 + 0.5, line.total() - length / 2.0 - 0.5);
            if b < a { return Err(tr("The road is too short here for a stop of that length", "Дорога здесь слишком короткая для остановки такой длины").into()) }
            return Ok(Spot { line, mid: at.clamp(a, b), kerb: if right { hi } else { lo } * ms, out: out(right), along, road: sides[0].1, walk: up.clamp(0.0, 0.4) });
        }
        let middle = (sides[0].0 + sides[1].0) / 2.0 * ms;
        let right = (lat > middle) != other;
        let (kerb, road, walk, dir) = sides[usize::from(right != (ms > 0.0))];
        let along = match dir {
            0 => ms > 0.0,
            1 => ms < 0.0,
            // (a lane for both ways: as the side of the road says)
            _ => right != doc.global.left_hand_traffic,
        };
        let (lo, hi) = (line.start() + length / 2.0 + 0.5, line.total() - length / 2.0 - 0.5);
        if hi < lo {
            return Err(tr("The road is too short here for a stop of that length", "Дорога здесь слишком короткая для остановки такой длины").into());
        }
        Ok(Spot { line, mid: at.clamp(lo, hi), kerb: kerb * ms, out: if right { 1.0 } else { -1.0 }, along, road, walk })
    }

    /// The stop under the cursor, as the tool shows it.
    pub(super) fn plan_stop(&mut self, assets: &mut Assets) {
        self.stops.plan = None;
        self.bay_plan = None;
        let Some(c) = self.cursor.map(|c| c.truncate()) else { return };
        if self.stops.settings.bay {
            return self.with_stop_bay(|ed| ed.plan_bay(assets));
        }
        if self.stops.settings.in_road() {
            return self.plan_bulge(assets, c);
        }
        let set = self.stops.settings.clone();
        let plan = self.stop_place(assets, c, 16.0, set.length(), false).and_then(|a| if set.both { Ok(vec![a, self.stop_place(assets, c, 16.0, set.length(), true)?]) } else { Ok(vec![a]) });
        self.stops.plan = Some(plan);
    }

    /// The bay tool's own settings as this stop needs them, while `f` runs.
    fn with_stop_bay<R>(&mut self, f: impl FnOnce(&mut Editor) -> R) -> R {
        let was = (self.pocket_len, self.pocket_width, self.pocket_stop);
        self.pocket_len = self.stops.settings.length().max(14.0);
        self.pocket_width = 3.2;
        self.pocket_stop = true;
        let r = f(self);
        (self.pocket_len, self.pocket_width, self.pocket_stop) = was;
        r
    }

    pub fn stop_problem(&self) -> Option<&str> {
        match &self.stops.plan {
            Some(Err(e)) if !e.is_empty() => Some(e),
            _ if self.stops.settings.in_road() => self.station_problem(),
            _ => self.bay_problem(),
        }
    }

    /// A click with the tool: the stop laid, in one step.
    pub fn stop_click(&mut self, assets: &mut Assets, lib: &Library) {
        if self.stops.settings.bay {
            return self.with_stop_bay(|ed| ed.bay_click(assets, lib));
        }
        let Some(c) = self.cursor.map(|c| c.truncate()) else { return };
        if self.stops.settings.in_road() {
            match self.lay_bulges(assets, c) {
                Ok(made) => {
                    self.set_selection(made.iter().map(|m| Sel::Object(m.0, m.1)).collect());
                    self.toast(tr("Bus stop laid", "Остановка сделана"));
                }
                Err(e) => self.error(e),
            }
            return;
        }
        let set = self.stops.settings.clone();
        // (read again: what the cursor went over may not have been loaded yet)
        let spots = self.stop_place(assets, c, 16.0, set.length(), false).and_then(|a| if set.both { Ok(vec![a, self.stop_place(assets, c, 16.0, set.length(), true)?]) } else { Ok(vec![a]) });
        let spots = match spots {
            Ok(s) => s,
            Err(e) => return self.error(e),
        };
        self.history.begin(tr("Bus stop", "Остановка"));
        let mut made = Vec::new();
        for s in &spots {
            match self.put_stop(s, &set, None) {
                Ok(m) => made.extend(m),
                Err(e) => {
                    if let Some(d) = self.doc.as_mut() { self.history.rollback(d) }
                    return self.error(e);
                }
            }
        }
        self.history.commit();
        self.set_selection(made.iter().map(|m| Sel::Object(m.0, m.1)).collect());
        self.toast(tr("Bus stop laid", "Остановка сделана"));
        self.stops.plan = None;
    }

    /// Put a stop at `spot` in the step that is open. `name`: its name, else the tool's.
    pub(super) fn put_stop(&mut self, spot: &Spot, set: &Settings, name: Option<&str>) -> Result<Vec<(TileKey, i64)>, String> {
        let content = self.content_dir.clone().ok_or_else(|| tr("The stop needs a content folder to be written into", "Для остановки нужна папка контента").to_string())?;
        let berths = if set.kind == Kind::Platform { set.buses.clamp(1, 4) as usize } else { 1 };
        // (each berth's length and middle, from the front one back; the slopes at the two ends)
        let whole = set.length();
        let mut pieces: Vec<(f64, f64, [bool; 2], Option<char>, f64)> = Vec::new();
        if set.kind == Kind::Platform && set.apart && berths > 1 {
            let half = SLOPES / 2.0;
            let mut front = whole / 2.0;
            for i in 0..berths {
                let len = BERTH + if i == 0 { half } else { 0.0 } + if i == berths - 1 { half } else { 0.0 };
                pieces.push((front - len / 2.0, len, [i == berths - 1, i == 0], Some((b'A' + i as u8) as char), 12.0));
                front -= len;
            }
        } else {
            pieces.push((0.0, whole, [true, true], None, if set.kind == Kind::Platform { berths as f64 * BERTH } else { 12.0 }));
        }
        let around: Vec<DVec2> = pieces.iter().map(|p| spot.at(p.0).0.truncate()).collect();
        self.touch_around(&around, 2.0);
        let Some(doc) = self.doc.as_mut() else { return Err(String::new()) };
        self.history.touch_global(doc);
        let given = name.map(str::trim).filter(|n| !n.is_empty()).or(Some(set.name.trim()).filter(|n| !n.is_empty())).unwrap_or(tr("New stop", "Новая остановка"));
        let base = crate::stops::unique_name(&crate::stops::all(doc), None, given, around[0]);
        let mut made = Vec::new();
        for (mid, length, ramps, letter, room) in pieces {
            let (o, h) = spot.at(mid);
            let line = |y: f64| -> (Vec3, f64) {
                let (p, hp) = spot.at(mid + y);
                let q = selection::turn_point(p.truncate() - o.truncate(), DVec2::ZERO, -h);
                // (a hair's bend is none: straight stops share their files)
                let r = |v: f64| ((v * 200.0).round() / 200.0) as f32;
                (Vec3::new(r(q.x), r(q.y), r(p.z - o.z)), (roads::norm_deg(hp - h) * 20.0).round() / 20.0)
            };
            let look = Look { kind: set.kind, style: if set.kind == Kind::Platform { set.style } else { Style::Straight }, tint: set.tint, length, width: set.width.clamp(1.7, 5.0), height: HEIGHT.max(spot.walk + 0.08), walk: spot.walk, ramps, letter, totem: set.totem || set.kind == Kind::Pole, left: spot.left() };
            let file = look.file(&content, &line).map_err(|e| e.to_string())?;
            let k = tile_of(o.truncate());
            let org = tile_origin(k);
            let label = letter.map_or(base.clone(), |c| format!("{base} {c}"));
            let mut settings = StopSettings::new(&label, StopKind::Regular);
            settings.length = room;
            if spot.left() { settings.side = crate::stops::Side::Left }
            if set.kind == Kind::Platform { (settings.enter_max, settings.enter_min, settings.exit) = (14, 3, 16) }
            let mut extra = StopSettings::new_strings(&label, StopKind::Regular);
            settings.write(&mut extra);
            let id = doc.new_id();
            let t = doc.tiles.get_mut(&k).ok_or_else(|| tr("The stop would stand off the map's tiles", "Остановка оказалась бы за плитками карты").to_string())?;
            t.tile.objects.push(MapObject { file, id, pos: [o.x - org.x, o.y - org.y, o.z], rot: [h, 0.0, 0.0], extra, flag: 7, ..Default::default() });
            t.touch_content();
            made.push((k, id));
        }
        Ok(made)
    }

    /// Stops of openMapper's own where OpenStreetMap has them: (where, name, whether it has a
    /// shelter). `kind`: all of one kind, else a shelter where it says so and a pole elsewhere.
    /// One step; how many were put.
    pub fn place_own_osm_stops(&mut self, assets: &mut Assets, stops: &[(DVec2, String, bool)], kind: Option<Kind>) -> usize {
        let Some(doc) = self.doc.as_ref() else { return 0 };
        let mut stood: Vec<DVec2> = crate::stops::all(doc).iter().map(|s| s.at).collect();
        self.history.begin(tr("Stops from OpenStreetMap", "Остановки из OpenStreetMap"));
        let mut n = 0;
        for (p, name, shelter) in stops {
            let set = Settings { kind: kind.unwrap_or(if *shelter { Kind::Shelter } else { Kind::Pole }), tint: self.stops.settings.tint, totem: self.stops.settings.totem, buses: 1, name: String::new(), ..Default::default() };
            let Ok(spot) = self.stop_place(assets, *p, 25.0, set.length(), false) else {
                log::debug!("osm stop {name} at {p:?}: no road near");
                continue;
            };
            let at = spot.at(0.0).0.truncate();
            if (at - *p).length() > 45.0 || stood.iter().any(|s| (*s - at).length() < 10.0) {
                continue;
            }
            let label = if name.trim().is_empty() { tr("Stop", "Остановка") } else { name.trim() };
            match self.put_stop(&spot, &set, Some(label)) {
                Ok(_) => { stood.push(at); n += 1 }
                Err(e) => log::info!("osm stop {name}: {e}"),
            }
        }
        if n == 0 { self.history.cancel() } else { self.history.commit() }
        n
    }

    /// The tool over the view: the stop's outline beside the road, an arrow the way its buses go.
    pub(super) fn stop_extras(&self, x: &mut FrameExtras, cam: &crate::camera::Camera, w: f32) {
        if self.stops.settings.bay {
            return self.bay_extras(x, cam, w);
        }
        if self.stops.settings.in_road() {
            return self.station_extras(x, cam, w);
        }
        match &self.stops.plan {
            Some(Ok(spots)) => {
                let set = &self.stops.settings;
                let half = set.length() / 2.0;
                let wide = if set.kind == Kind::Platform { set.width } else { 2.3 };
                for s in spots {
                    let n = 10;
                    let p = |i: usize, a: f64| { let (o, h) = s.at(-half + 2.0 * half * i as f64 / n as f64); let r = roads::right(h) * if s.left() { -a } else { a }; o + r.extend(HEIGHT + 0.05) };
                    let c = [0.35, 0.9, 0.45, 0.95];
                    for i in 0..n { for a in [0.0, wide] { line(&mut x.overlay, cam, p(i, a), p(i + 1, a), w, c) } }
                    for i in [0, n] { line(&mut x.overlay, cam, p(i, 0.0), p(i, wide), w, c) }
                    let tip = p(n, -1.6);
                    line(&mut x.overlay, cam, p(n - 3, -1.6), tip, w * 1.3, [1.0, 0.8, 0.2, 0.95]);
                    for a in [-2.2, -1.0] { line(&mut x.overlay, cam, p(n - 1, a), tip, w * 1.3, [1.0, 0.8, 0.2, 0.95]) }
                }
            }
            Some(Err(_)) => if let Some(c) = self.cursor { disc(&mut x.overlay, cam, c, w * 3.0, [1.0, 0.3, 0.3, 0.9]) },
            None => {}
        }
    }
}
