//! Street lights and cable posts along the roads: with the Roads tool's own tool one click
//! sets a row of them out along a road, from junction to junction or on through them; the
//! cables hang from post to post by themselves and follow a post that is moved (what they are
//! made of: [`crate::pole_model`]).

use std::collections::HashMap;

use super::*;
use crate::bay::RoadLine;
use crate::pole_model::{self, Glow, Held, Kind, Look, Own};

/// On which side of the road they stand.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Side {
    /// The one that is clicked on.
    #[default]
    Clicked,
    Both,
    /// One here, the next over there.
    Turns,
    Middle,
}

impl Side {
    pub const ALL: [Side; 4] = [Side::Clicked, Side::Both, Side::Turns, Side::Middle];

    pub fn name(self) -> &'static str {
        match self {
            Side::Clicked => tr("The side I click on", "The side I click on"),
            Side::Both => tr("Both sides", "Both sides"),
            Side::Turns => tr("Both sides, taking turns", "Both sides, taking turns"),
            Side::Middle => tr("In the middle", "In the middle"),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Settings {
    pub kind: Kind,
    pub side: Side,
    pub tall: f64,
    pub arm: f64,
    pub apart: f64,
    /// From the kerb (m).
    pub off: f64,
    pub glow: Glow,
    /// Cable posts with a light on them; a transformer on one of them.
    pub lamp: bool,
    pub transformer: bool,
    /// On through the junctions, as far as the street goes.
    pub on_through: bool,
    /// A click takes them away.
    pub remove: bool,
}

impl Default for Settings {
    fn default() -> Settings {
        let (tall, apart) = Kind::Arm.usual();
        Settings { kind: Kind::Arm, side: Side::Clicked, tall, arm: 1.8, apart, off: 0.5, glow: Glow::White, lamp: true, transformer: true, on_through: false, remove: false }
    }
}

impl Settings {
    /// Another kind, with its own height and distance; two arms go in the middle.
    pub fn choose(&mut self, k: Kind) {
        (self.tall, self.apart) = k.usual();
        if k.both_ways() { self.side = Side::Middle } else if self.side == Side::Middle && self.kind.both_ways() { self.side = Side::Clicked }
        // (few streets want every phone post lit)
        self.lamp = !matches!(k, Kind::Phone | Kind::Medium);
        self.kind = k;
    }

    fn look(&self, transformer: bool) -> Look {
        Look { kind: self.kind, tall: self.tall, arm: self.arm.min(self.tall * 0.5), glow: self.glow, lamp: self.lamp, transformer: transformer && self.transformer && self.kind.tank() }
    }
}

/// A place for one: its foot, its heading, and which row of posts it is in (0, 1).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Place {
    pub at: DVec3,
    pub heading: f64,
    pub row: u8,
}

#[derive(Default)]
pub struct Tool {
    pub on: bool,
    pub others_were: bool,
    pub settings: Settings,
    /// Where they would go, by rows broken where cables cannot hang.
    pub(super) plan: Option<Result<Vec<Place>, String>>,
    links: Vec<Link>,
    at: Option<u64>,
}

/// Cables and the two posts they hang between, as they were when last looked at.
#[derive(Debug, Clone, Copy)]
struct Link {
    cables: i64,
    ends: [(i64, Held); 2],
}

/// Cables reach no further than this (m).
const REACH: f64 = 75.0;

fn posts(doc: &Document) -> HashMap<i64, Held> {
    doc.tiles.iter().flat_map(|(k, t)| t.tile.objects.iter().filter_map(move |o| match pole_model::own(&o.file) {
        Some(Own::Post(kind, tall)) => Some((o.id, Held { at: (tile_origin(*k) + DVec2::new(o.pos[0], o.pos[1])).extend(o.pos[2]), heading: o.rot[0], kind, tall })),
        _ => None,
    })).collect()
}

fn links(doc: &Document, posts: &HashMap<i64, Held>) -> Vec<Link> {
    let near = |p: DVec2, not: Option<i64>| posts.iter().filter(|(i, h)| Some(**i) != not && (h.at.truncate() - p).length() < 0.6).min_by(|a, b| (a.1.at.truncate() - p).length().total_cmp(&(b.1.at.truncate() - p).length())).map(|(i, h)| (*i, *h));
    doc.tiles.iter().flat_map(|(k, t)| t.tile.objects.iter().map(move |o| (*k, o))).filter_map(|(k, o)| {
        let Some(Own::Cables(long)) = pole_model::own(&o.file) else { return None };
        let a = tile_origin(k) + DVec2::new(o.pos[0], o.pos[1]);
        let from = near(a, None)?;
        let to = near(a + roads::dir(o.rot[0]) * long, Some(from.0))?;
        Some(Link { cables: o.id, ends: [from, to] })
    }).collect()
}

/// Take objects off the map by their numbers.
fn take_away(doc: &mut Document, history: &mut crate::history::History, ids: &std::collections::HashSet<i64>) {
    let keys: Vec<TileKey> = doc.tiles.iter().filter(|(_, t)| t.tile.objects.iter().any(|o| ids.contains(&o.id))).map(|(k, _)| *k).collect();
    for k in keys {
        history.touch_tile(doc, k);
        if let Some(t) = doc.tiles.get_mut(&k) {
            t.tile.objects.retain(|o| !ids.contains(&o.id));
            t.touch_content();
        }
    }
}

fn put(doc: &mut Document, history: &mut crate::history::History, file: String, at: DVec3, heading: f64) -> Option<i64> {
    let k = tile_of(at.truncate());
    if !doc.tiles.contains_key(&k) { return None }
    history.touch_tile(doc, k);
    history.touch_global(doc);
    let id = doc.new_id();
    let org = tile_origin(k);
    let t = doc.tiles.get_mut(&k)?;
    t.tile.objects.push(MapObject { file, id, pos: [at.x - org.x, at.y - org.y, at.z], rot: [roads::norm_deg(heading), 0.0, 0.0], ..Default::default() });
    t.touch_content();
    Some(id)
}

/// Hang cables from `a` to `b`; None where they are too far apart or stand off the map.
fn hang(doc: &mut Document, history: &mut crate::history::History, content: &std::path::Path, a: &Held, b: &Held) -> Option<i64> {
    let long = (b.at - a.at).truncate().length();
    if !(2.0..=REACH).contains(&long) { return None }
    match pole_model::cables(content, a, b) {
        Ok((file, h)) => put(doc, history, file, a.at, h),
        Err(e) => { log::warn!("cables: {e}"); None }
    }
}

impl Editor {
    /// The road's chain at `p`, and on through junctions where it is asked: each a line with its
    /// pieces' files (and whether they are mirrored) by where they begin.
    #[allow(clippy::type_complexity)]
    fn pole_lines(&self, assets: &mut Assets, p: DVec2, on: bool) -> Result<(Vec<(RoadLine, Vec<(f64, f64, String, bool)>, bool)>, f64), String> {
        let none = || tr("Point at a road, on the side they are to stand", "Point at a road, on the side they are to stand").to_string();
        let doc = self.doc.as_ref().ok_or_else(String::new)?;
        let mut seen: HashMap<String, bool> = Default::default();
        let mut wanted = |f: &str| *seen.entry(f.to_lowercase()).or_insert_with(|| assets.spline(f).is_some_and(|m| m.joinable() && !m.is_track() && !m.is_ai_path() && m.def.paths.iter().any(|p| p.kind == 0)));
        let (k, id, _) = crate::pocket::road_near(doc, p, 18.0, &mut wanted).ok_or_else(none)?;
        let line = |k: TileKey, id: i64| {
            let chain = crate::pocket::chain_of(doc, k, id);
            let ids: Vec<i64> = chain.iter().map(|c| c.1).collect();
            let of = chain.iter().filter_map(|c| doc.spline(c.0, c.1).map(|s| (c.2, s.length, s.file.clone(), s.mirror))).collect::<Vec<_>>();
            (RoadLine { pieces: chain.iter().filter_map(|c| doc.spline(c.0, c.1).map(|q| (c.2, omsi_geometry::SplineCurve::from_map(q, tile_origin(c.0))))).collect() }, of, ids)
        };
        let (l, of, mut used) = line(k, id);
        let (at, lat) = l.project(p);
        let _ = at;
        let mut out = vec![(l, of, true)];
        if on {
            // (each way from the ends of the first: the road that goes on straight behind a
            // junction, however it was drawn)
            for ahead in [true, false] {
                let (mut end, mut dir) = { let l = &out[0].0; let s = if ahead { l.total() } else { l.start() }; (l.point(s).truncate(), roads::dir(l.heading(s)) * if ahead { 1.0 } else { -1.0 }) };
                for _ in 0..80 {
                    let mut best: Option<(f64, TileKey, i64, bool)> = None;
                    for (k, t) in &doc.tiles {
                        let org = tile_origin(*k);
                        for s in t.tile.splines.iter().filter(|s| !s.deleted && !used.contains(&s.id)) {
                            if (org + DVec2::new(s.pos[0], s.pos[1]) - end).length() > 60.0 + s.length || !wanted(&s.file) { continue }
                            let c = omsi_geometry::SplineCurve::from_map(s, org);
                            for start in [true, false] {
                                let (q, h) = if start { (c.point_at(0.0), c.heading_at(0.0)) } else { (c.end_point(), c.heading_at(s.length) + 180.0) };
                                let d = q.truncate() - end;
                                let far = d.dot(dir);
                                if (-0.5..45.0).contains(&far) && d.perp_dot(dir).abs() < 1.5 + far * 0.25 && roads::dir(h).dot(dir) > 0.86 && best.is_none_or(|b| far < b.0) { best = Some((far, *k, s.id, start)) }
                            }
                        }
                    }
                    let Some((_, k, id, start)) = best else { break };
                    let (l, of, ids) = line(k, id);
                    used.extend(ids);
                    let s = if start { l.total() } else { l.start() };
                    (end, dir) = (l.point(s).truncate(), roads::dir(l.heading(s)) * if start { 1.0 } else { -1.0 });
                    // (it runs as the first does, or against it)
                    out.push((l, of, start == ahead));
                }
            }
        }
        Ok((out, lat))
    }

    /// Where the tool's posts would stand for a click at `p`: each road's in the order they
    /// stand, row after row.
    fn pole_places(&self, assets: &mut Assets, p: DVec2, set: &Settings) -> Result<Vec<Vec<Place>>, String> {
        let (lines, lat) = self.pole_lines(assets, p, set.on_through)?;
        let doc = self.doc.as_ref().ok_or_else(String::new)?;
        // (what they must keep off: the roadway of other roads, bus stops)
        let mut out: Vec<Vec<Place>> = Vec::new();
        let mut sides: HashMap<(String, bool), Option<[(f64, f64, f64, i32); 2]>> = Default::default();
        for (_, of, _) in &lines { for q in of { if !sides.contains_key(&(q.2.clone(), q.3)) { let v = self.sides_of(assets, &q.2); sides.insert((q.2.clone(), q.3), v); } } }
        let islands: HashMap<String, Option<(f64, f64, f64)>> = lines.iter().flat_map(|l| l.1.iter().map(|q| q.2.clone())).collect::<std::collections::HashSet<_>>().into_iter().map(|f| { let i = std::fs::read(assets.resolve(&f)).ok().and_then(|b| crate::boulevard::island(&crate::sli::Sli::from_bytes(&b))); (f, i) }).collect();
        let stops: Vec<(DVec2, f64, f64)> = doc.tiles.iter().flat_map(|(k, t)| t.tile.objects.iter().filter(|o| crate::stop_model::is_own(&o.file)).map(move |o| (tile_origin(*k) + DVec2::new(o.pos[0], o.pos[1]), o.rot[0], crate::stops::StopSettings::read(&o.extra).length / 2.0 + 3.5))).collect();
        let at_stop = |q: DVec2| stops.iter().any(|(c, h, half)| { let d = q - *c; d.dot(roads::dir(*h)).abs() < *half && d.dot(roads::right(*h)).abs() < 4.5 });
        // the side clicked, on the first road
        let first = { let (l, of, _) = &lines[0]; let at = l.project(p).0; of.iter().rev().find(|q| q.0 <= at + 1e-6).and_then(|q| sides[&(q.2.clone(), q.3)].map(|s| (s, if q.3 { -1.0 } else { 1.0 }))) };
        let clicked = first.map_or(1.0, |(s, ms)| if lat > (s[0].0 + s[1].0) / 2.0 * ms { 1.0 } else { -1.0 });
        for (l, of, same) in &lines {
            let total = l.total() - l.start();
            let margin = if total > 24.0 { 5.0 } else { 2.5 };
            let room = total - 2.0 * margin;
            if room < 1.0 { continue }
            let n = (room / set.apart.max(4.0)).round().max(1.0) as usize;
            let step = room / n as f64;
            let rows: Vec<(f64, usize, usize)> = match set.side {
                Side::Clicked => vec![(clicked * if *same { 1.0 } else { -1.0 }, 0, 1)],
                Side::Both => vec![(1.0, 0, 1), (-1.0, 0, 1)],
                Side::Turns => vec![(1.0, 0, 2), (-1.0, 1, 2)],
                Side::Middle => vec![(0.0, 0, 1)],
            };
            for (row, (side, from, by)) in rows.into_iter().enumerate() {
                let mut line = Vec::new();
                for i in (from..=n).step_by(by) {
                    let s0 = l.start() + margin + step * i as f64;
                    let place = |s: f64| -> Option<Place> {
                        if s < l.start() + 1.0 || s > l.total() - 1.0 { return None }
                        let q = of.iter().rev().find(|q| q.0 <= s + 1e-6)?;
                        let sd = sides[&(q.2.clone(), q.3)]?;
                        let ms = if q.3 { -1.0 } else { 1.0 };
                        let z = l.point(s).z;
                        let h = l.heading(s);
                        if side == 0.0 {
                            let (x, up) = islands.get(&q.2).copied().flatten().map_or(((sd[0].0 + sd[1].0) / 2.0, 0.0), |i| ((i.0 + i.1) / 2.0, i.2));
                            let at = l.offset(s, x * ms);
                            // (none before a stop on the boulevard)
                            if up > 0.0 && stops.iter().any(|(c, h, half)| { let d = at - *c; d.dot(roads::dir(*h)).abs() < *half - 4.0 && d.dot(roads::right(*h)).abs() < 3.0 }) { return None }
                            return Some(Place { at: at.extend(z + sd[0].1 + up), heading: h, row: 0 });
                        }
                        let (kerb, road, walk, _) = sd[usize::from((side > 0.0) != (ms > 0.0))];
                        let at = l.offset(s, kerb * ms + side * (set.off + if walk > 0.02 { 0.0 } else { 0.6 }));
                        let ground = doc.ground(at);
                        // (a tunnel, a bridge for the cable posts: none there)
                        if z < ground - 1.0 || set.kind.cables() && z > ground + 1.2 { return None }
                        if at_stop(at) { return None }
                        let foot = if walk > 0.02 || z > ground + 1.2 { z + road + walk } else { ground };
                        Some(Place { at: at.extend(foot), heading: if side > 0.0 { h } else { h + 180.0 }, row: row as u8 })
                    };
                    // (one whose place is taken goes a little on or back)
                    if let Some(p) = [0.0, 2.5, -2.5, 5.0, -5.0, 7.5, -7.5].into_iter().filter(|d: &f64| d.abs() < step * 0.4).find_map(|d| place(s0 + d)) { line.push(p) }
                }
                if !line.is_empty() { out.push(line) }
            }
        }
        // off other roads
        let own: Vec<DVec2> = out.iter().flatten().map(|p| p.at.truncate()).collect();
        let bad = self.on_roadways(assets, &own);
        let mut i = 0;
        for l in &mut out { l.retain(|_| { i += 1; !bad[i - 1] }) }
        out.retain(|l| !l.is_empty());
        if out.is_empty() { return Err(tr("There is no room for them on this road", "There is no room for them on this road").into()) }
        Ok(out)
    }

    /// Which of some places lie on a road's lanes.
    fn on_roadways(&self, assets: &mut Assets, at: &[DVec2]) -> Vec<bool> {
        let mut bad = vec![false; at.len()];
        let Some(doc) = self.doc.as_ref() else { return bad };
        let mut lanes: HashMap<String, Option<(f64, f64)>> = Default::default();
        let (lo, hi) = at.iter().fold((DVec2::splat(f64::MAX), DVec2::splat(f64::MIN)), |a, p| (a.0.min(*p), a.1.max(*p)));
        for (k, t) in &doc.tiles {
            let org = tile_origin(*k);
            for s in t.tile.splines.iter().filter(|s| !s.deleted) {
                let o = org + DVec2::new(s.pos[0], s.pos[1]);
                let r = s.length + 20.0;
                if o.x + r < lo.x || o.x - r > hi.x || o.y + r < lo.y || o.y - r > hi.y { continue }
                let Some((x0, x1)) = *lanes.entry(s.file.to_lowercase()).or_insert_with(|| assets.spline(&s.file).filter(|m| !m.is_ai_path() && m.joinable()).and_then(|m| {
                    let v: Vec<(f64, f64)> = m.def.paths.iter().filter(|p| p.kind == 0).map(|p| (p.start[0] as f64 - p.width as f64 / 2.0, p.start[0] as f64 + p.width as f64 / 2.0)).collect();
                    (!v.is_empty()).then(|| v.iter().fold((f64::MAX, f64::MIN), |a, p| (a.0.min(p.0), a.1.max(p.1))))
                })) else { continue };
                // (an avenue's middle is its own: a gap between lanes there counts as none)
                let c = omsi_geometry::SplineCurve::from_map(s, org);
                let (x0, x1) = if s.mirror { (-x1, -x0) } else { (x0, x1) };
                let z = |s: f64| c.point_at(s).z;
                for (i, p) in at.iter().enumerate() {
                    if bad[i] || (*p - o).length() >= r { continue }
                    let n = (s.length / 1.0).ceil().max(1.0) as usize;
                    let near = (0..=n).map(|j| s.length * j as f64 / n as f64).min_by(|a, b| (c.point_at(*a).truncate() - *p).length_squared().total_cmp(&(c.point_at(*b).truncate() - *p).length_squared())).unwrap_or(0.0);
                    let d = *p - c.point_at(near).truncate();
                    let h = c.heading_at(near);
                    let lat = d.dot(roads::right(h));
                    if d.dot(roads::dir(h)).abs() < 1.2 && lat > x0 + 0.15 && lat < x1 - 0.15 && (z(near) - doc.ground(*p)).abs() < 2.5 && !self.is_median(assets, &s.file, if s.mirror { -lat } else { lat }) { bad[i] = true }
                }
            }
        }
        bad
    }

    /// Between a road's lanes, not on one.
    fn is_median(&self, assets: &mut Assets, file: &str, lat: f64) -> bool {
        assets.spline(file).is_some_and(|m| !m.def.paths.iter().any(|p| p.kind == 0 && (lat - p.start[0] as f64).abs() < p.width as f64 / 2.0 - 0.1))
    }

    pub(super) fn plan_poles(&mut self, assets: &mut Assets) {
        self.poles.plan = None;
        let Some(c) = self.cursor.map(|c| c.truncate()) else { return };
        let set = self.poles.settings.clone();
        self.poles.plan = Some(self.pole_places(assets, c, &set).map(|v| v.into_iter().flatten().collect()));
    }

    pub fn pole_problem(&self) -> Option<&str> {
        match &self.poles.plan { Some(Err(e)) if !e.is_empty() => Some(e), _ => None }
    }

    /// A click with the tool: the row put up (or taken away), in one step.
    pub fn pole_click(&mut self, assets: &mut Assets) {
        let Some(c) = self.cursor.map(|c| c.truncate()) else { return };
        let set = self.poles.settings.clone();
        let rows = match self.pole_places(assets, c, &set) {
            Ok(r) => r,
            Err(e) => return self.error(e),
        };
        let Some(content) = self.content_dir.clone() else { return self.error(tr("They need a content folder to be written into", "They need a content folder to be written into").to_string()) };
        self.history.begin(if set.remove { tr("Take posts away", "Take posts away") } else { tr("Posts along the road", "Posts along the road") });
        let gone = self.clear_poles(&rows, &set);
        if set.remove {
            self.history.commit();
            if gone == 0 { self.toast(tr("There are none along here", "There are none along here")) }
            self.poles.plan = None;
            return;
        }
        let mut made = 0;
        let mut ends: Vec<(i64, Held, DVec2)> = Vec::new();
        for (r, row) in rows.iter().enumerate() {
            let mut last: Option<(Held, usize)> = None;
            for (i, p) in row.iter().enumerate() {
                let look = set.look(r == 0 && i == row.len() / 2);
                let file = match look.file(&content) {
                    Ok(f) => f,
                    Err(e) => { if let Some(d) = self.doc.as_mut() { self.history.rollback(d) } return self.error(e.to_string()) }
                };
                let Some(doc) = self.doc.as_mut() else { return };
                let Some(id) = put(doc, &mut self.history, file, p.at, p.heading) else { continue };
                made += 1;
                if !set.kind.cables() { continue }
                let me = Held { at: p.at, heading: roads::norm_deg(p.heading), kind: set.kind, tall: set.tall };
                if let Some((was, _)) = last { hang(doc, &mut self.history, &content, &was, &me); }
                // (its row's two ends look on out of it)
                let out = |a: &Place, b: &Place| (a.at - b.at).truncate().normalize_or_zero();
                if i == 0 { ends.push((id, me, if row.len() > 1 { out(&row[0], &row[1]) } else { DVec2::ZERO })) }
                if i == row.len() - 1 && i > 0 { ends.push((id, me, out(&row[i], &row[i - 1]))) }
                last = Some((me, i));
            }
        }
        if set.kind.cables() { self.join_rows(&content, &ends) }
        self.history.commit();
        if made == 0 { return self.error(tr("There is no room for them on this road", "There is no room for them on this road").to_string()) }
        self.toast(format!("{} {made}", tr("Posts put up:", "Posts put up:")));
        self.poles.plan = None;
    }

    /// The posts (or lights) that stand where a new row goes, taken away with their cables.
    /// How many there were.
    fn clear_poles(&mut self, rows: &[Vec<Place>], set: &Settings) -> usize {
        let Some(doc) = self.doc.as_mut() else { return 0 };
        let hang = links(doc, &posts(doc));
        let near = |p: DVec2| rows.iter().any(|r| if r.len() == 1 { (r[0].at.truncate() - p).length() < 8.0 } else {
            r.windows(2).enumerate().any(|(i, w)| {
                let (a, b) = (w[0].at.truncate(), w[1].at.truncate());
                let (d, long) = ((b - a).normalize_or_zero(), (b - a).length());
                let t = (p - a).dot(d);
                let (lo, hi) = (if i == 0 { -7.0 } else { 0.0 }, if i == r.len() - 2 { long + 7.0 } else { long });
                t >= lo && t <= hi && (p - a).perp_dot(d).abs() < 2.2
            })
        });
        let cables = set.kind.cables();
        let mut ids: std::collections::HashSet<i64> = doc.tiles.iter().flat_map(|(k, t)| t.tile.objects.iter().map(move |o| (*k, o))).filter(|(k, o)| match pole_model::own(&o.file) {
            Some(Own::Light) => set.remove || !cables,
            Some(Own::Post(..)) => set.remove || cables,
            _ => false,
        } && near(tile_origin(*k) + DVec2::new(o.pos[0], o.pos[1]))).map(|(_, o)| o.id).collect();
        let n = ids.len();
        for l in &hang { if l.ends.iter().any(|e| ids.contains(&e.0)) { ids.insert(l.cables); } }
        if !ids.is_empty() { take_away(doc, &mut self.history, &ids) }
        n
    }

    /// The new rows' ends joined to the posts that go on from them, over a junction.
    fn join_rows(&mut self, content: &std::path::Path, ends: &[(i64, Held, DVec2)]) {
        let Some(doc) = self.doc.as_mut() else { return };
        let all = posts(doc);
        let mut count: HashMap<i64, usize> = Default::default();
        let mut pairs: std::collections::HashSet<(i64, i64)> = Default::default();
        for l in links(doc, &all) { for e in l.ends { *count.entry(e.0).or_default() += 1 } pairs.insert((l.ends[0].0.min(l.ends[1].0), l.ends[0].0.max(l.ends[1].0))); }
        for (id, me, out) in ends {
            let other = all.iter().filter(|(i, h)| **i != *id && count.get(i).copied().unwrap_or(0) < 2 && !pairs.contains(&((**i).min(*id), (**i).max(*id))) && {
                let d = (h.at - me.at).truncate();
                (4.0..55.0).contains(&d.length()) && d.normalize().dot(*out) > 0.8
            }).min_by(|a, b| (a.1.at - me.at).length().total_cmp(&(b.1.at - me.at).length())).map(|(i, h)| (*i, *h));
            let Some((i, h)) = other else { continue };
            if hang(doc, &mut self.history, content, me, &h).is_some() {
                pairs.insert((i.min(*id), i.max(*id)));
                *count.entry(i).or_default() += 1;
                *count.entry(*id).or_default() += 1;
            }
        }
    }

    /// The cable posts selected, in the order they were.
    fn selected_posts(&self) -> Vec<(i64, Held)> {
        let Some(doc) = self.doc.as_ref() else { return Vec::new() };
        let all = posts(doc);
        self.selection().into_iter().filter_map(|s| match s { Sel::Object(_, id) => all.get(&id).map(|h| (id, *h)), _ => None }).collect()
    }

    pub fn can_hang(&self) -> bool {
        self.selected.is_some() && self.also.len() < 60 && self.selected_posts().len() > 1
    }

    /// Cables between the posts selected, one after the other.
    pub fn hang_selected(&mut self) {
        let v = self.selected_posts();
        let Some(content) = self.content_dir.clone() else { return };
        let Some(doc) = self.doc.as_mut() else { return };
        let have: Vec<[i64; 2]> = links(doc, &posts(doc)).iter().map(|l| [l.ends[0].0, l.ends[1].0]).collect();
        self.history.begin(tr("Cables", "Cables"));
        let mut n = 0;
        for w in v.windows(2) {
            if have.iter().any(|h| h.contains(&w[0].0) && h.contains(&w[1].0)) { continue }
            n += usize::from(hang(doc, &mut self.history, &content, &w[0].1, &w[1].1).is_some());
        }
        if n == 0 {
            self.history.cancel();
            return self.error(tr("The posts are too far apart, or have cables between them already", "The posts are too far apart, or have cables between them already").to_string());
        }
        self.history.commit();
    }

    /// Cables follow their posts: hung again where one was moved or turned, and from neighbour
    /// to neighbour where one was taken away, in the same step.
    pub(super) fn poles_tick(&mut self) {
        if self.history.is_open() || self.drag != Drag::None || !self.pending_rebuild.is_empty() { return }
        let now = self.history.count();
        if self.poles.at == Some(now) { return }
        let first = self.poles.at.is_none();
        self.poles.at = Some(now);
        let Some(doc) = self.doc.as_ref() else { return };
        let has = |doc: &Document| doc.tiles.values().any(|t| t.tile.objects.iter().any(|o| matches!(pole_model::own(&o.file), Some(Own::Cables(_)))));
        if self.poles.links.is_empty() && !has(doc) { return }
        let all = posts(doc);
        let old = std::mem::take(&mut self.poles.links);
        let there: std::collections::HashSet<i64> = doc.tiles.values().flat_map(|t| t.tile.objects.iter().filter(|o| matches!(pole_model::own(&o.file), Some(Own::Cables(_)))).map(|o| o.id)).collect();
        // (cables that are there but not between posts as they stand now)
        let now_links = links(doc, &all);
        let whole = |l: &Link| now_links.iter().any(|n| n.cables == l.cables && n.ends[0].0 == l.ends[0].0 && n.ends[1].0 == l.ends[1].0);
        let still = |l: &Link| l.ends.iter().all(|e| all.get(&e.0).is_some_and(|h| (h.at - e.1.at).length() < 1e-3 && (h.heading - e.1.heading).abs() < 1e-3 && h.kind == e.1.kind && h.tall == e.1.tall));
        let work: Vec<Link> = if first { Vec::new() } else { old.iter().filter(|l| there.contains(&l.cables) && !(whole(l) && still(l))).copied().collect() };
        let Some(content) = self.content_dir.clone().filter(|_| !work.is_empty()) else {
            self.poles.links = now_links;
            return;
        };
        let label = self.history.undo_label().unwrap_or(tr("Cables", "Cables")).to_string();
        self.history.begin(&label);
        let Some(doc) = self.doc.as_mut() else { return };
        let mut changed = false;
        // (whose post is gone: what is left of them, by that post)
        let mut loose: HashMap<i64, Vec<Held>> = Default::default();
        for l in &work {
            let e = [all.get(&l.ends[0].0), all.get(&l.ends[1].0)];
            match e {
                [Some(a), Some(b)] => {
                    // (as they hang already, after an undo: nothing to do)
                    if let Ok((file, h)) = pole_model::cables(&content, a, b) {
                        let same = doc.tiles.iter().any(|(k, t)| t.tile.objects.iter().any(|o| o.id == l.cables && o.file.eq_ignore_ascii_case(&file) && (tile_origin(*k) + DVec2::new(o.pos[0], o.pos[1]) - a.at.truncate()).length() < 0.02 && (o.pos[2] - a.at.z).abs() < 0.02 && roads::signed_deg(o.rot[0] - h).abs() < 0.05));
                        if same { continue }
                    }
                    take_away(doc, &mut self.history, &[l.cables].into());
                    hang(doc, &mut self.history, &content, a, b);
                }
                [a, b] => {
                    take_away(doc, &mut self.history, &[l.cables].into());
                    for (gone, kept) in [(l.ends[0].0, b), (l.ends[1].0, a)] {
                        if !all.contains_key(&gone) { if let Some(h) = kept { loose.entry(gone).or_default().push(*h) } }
                    }
                }
            }
            changed = true;
        }
        for v in loose.values().filter(|v| v.len() == 2) { hang(doc, &mut self.history, &content, &v[0], &v[1]); }
        if changed {
            self.history.commit();
            self.history.merge_since(now.saturating_sub(1), &label);
        } else {
            self.history.cancel();
        }
        self.poles.at = Some(self.history.count());
        let Some(doc) = self.doc.as_ref() else { return };
        self.poles.links = links(doc, &posts(doc));
    }

    /// The posts where they would stand.
    pub(super) fn pole_extras(&self, x: &mut FrameExtras, cam: &crate::camera::Camera, w: f32) {
        let Some(Ok(v)) = &self.poles.plan else { return };
        let set = &self.poles.settings;
        let color = if set.remove { [1.0, 0.4, 0.4, 0.95] } else { [0.45, 0.9, 1.0, 0.95] };
        for (i, p) in v.iter().enumerate() {
            let top = p.at + DVec3::Z * set.tall;
            shapes::disc(&mut x.overlay, cam, p.at, 0.45, color);
            shapes::line(&mut x.overlay, cam, p.at, top, w * 0.6, color);
            let r = roads::right(p.heading).extend(0.0);
            if set.kind.cables() {
                shapes::line(&mut x.overlay, cam, top - r * 0.9, top + r * 0.9, w * 0.5, color);
                if let Some(n) = v.get(i + 1).filter(|n| n.row == p.row && (n.at - p.at).length() < REACH && !set.remove) {
                    shapes::line(&mut x.overlay, cam, top, n.at + DVec3::Z * set.tall, w * 0.3, [color[0], color[1], color[2], 0.6]);
                }
            } else if set.kind.arm() {
                shapes::line(&mut x.overlay, cam, top, top - r * set.arm, w * 0.6, color);
                if set.kind.both_ways() { shapes::line(&mut x.overlay, cam, top, top + r * set.arm, w * 0.6, color) }
            }
        }
    }
}
