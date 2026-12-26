//! Level crossings on the map: where a road and tracks cross, laid there and taken away again
//! (what one is made of: [`crate::level_crossing`]).

use omsi_geometry::SplineCurve;

use super::helpers::conform_ground;
use super::*;
use crate::bay::RoadLine;
use crate::level_crossing::{self as lc, Band, Kind, Panels, Post, Way, BARRIER, ROAD, TRAIN};
use crate::pocket;

/// The Roads tool's level crossing tool.
#[derive(Default)]
pub struct Tool {
    pub on: bool,
    pub others_were: bool,
    pub settings: lc::Settings,
    /// What a click would lay, or why nothing.
    plan: Option<Result<Plan, String>>,
    /// The track runs over a junction's edge under the cursor: where a click makes room for it.
    squeeze: Option<DVec2>,
}

/// A junction to be cut tighter on the side of one of its roads, for a track to cross that.
#[derive(Debug, Clone)]
struct Squeeze {
    plate: i64,
    arm: usize,
    at: DVec2,
    /// How far in over the junction the track is (below 0: on the road before it still, near).
    deep: f64,
    by: f64,
}

/// A place where a road and a track cross: each one's piece and how far along it.
#[derive(Debug, Clone, Copy)]
struct Meet {
    road: (TileKey, i64, f64),
    track: (TileKey, i64, f64),
    at: DVec2,
}

/// A track through a crossing: its line, where the road crosses it, the stretch cut out.
struct Rail {
    piece: (TileKey, i64),
    line: RoadLine,
    rails: Vec<lc::Rails>,
    paths: Vec<(f64, f64, f64, i32)>,
    from: f64,
    to: f64,
    /// Where on it the road crosses.
    at: f64,
}

/// What a crossing is made of, before anything is changed.
struct Plan {
    road: (TileKey, i64),
    line: RoadLine,
    /// The stretch of the road in it, and how far before and after it the road's height is
    /// brought to it.
    from: f64,
    to: f64,
    before: f64,
    after: f64,
    /// Where a junction leaves no road for that: how much of the crossing's own the road takes
    /// to come up, at its two ends.
    inner: [f64; 2],
    /// How much the road goes up (down below 0) to the rails.
    lift: f64,
    tracks: Vec<Rail>,
    centre: DVec3,
    heading: f64,
    /// The road's drawn width, left and right of its line.
    lo: f64,
    hi: f64,
    posts: Vec<(Post, DVec3, f64)>,
    /// The railings on its footways, and the guard's hut.
    mazes: Vec<(lc::Maze, DVec3, f64)>,
    hut: Option<(DVec3, f64)>,
    /// Barriers there was no place for between the track and a junction.
    left: usize,
    panels: Panels,
    ways: Vec<Way>,
}

/// Nearer than this along the road, two tracks are one crossing (m).
const TOGETHER: f64 = 12.0;
/// The road's kerbs come down to the roadway over this much at each end of a crossing (m).
const LET_DOWN: f64 = 2.0;
/// How near a post or an arm may stand to the middle of a track (m): clear of a train.
const CLEAR: f64 = 2.25;
/// How near a junction a track may be for the junction to be cut tighter for it (m).
const NEAR: f64 = 4.0;
/// How far out over a junction's corner a post may go where there is no road left for it (m).
const OUT: f64 = 3.0;
/// The least angle a track may cross a road at (degrees).
const LEAST_ANGLE: f64 = 30.0;

fn smooth(t: f64) -> f64 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

impl Plan {
    /// How much of the lift the road has at `s`.
    fn share(&self, s: f64) -> f64 {
        let (up, down) = (self.before + self.inner[0], self.after + self.inner[1]);
        if s < self.from + self.inner[0] { smooth((s - self.from + self.before) / up.max(0.01)) } else if s > self.to - self.inner[1] { smooth((self.to + self.after - s) / down.max(0.01)) } else { 1.0 }
    }

    /// How far the kerbs are let down at `s`: 0 as they are, 1 level with the roadway.
    fn flat(&self, s: f64) -> f64 {
        smooth((s - self.from).min(self.to - s) / LET_DOWN)
    }

    fn height(&self, s: f64) -> f64 {
        self.line.point(s).z + self.lift * self.share(s)
    }

    /// A place on the map in the crossing's own frame.
    fn local(&self, p: DVec3) -> Vec3 {
        let q = selection::turn_point(p.truncate() - self.centre.truncate(), DVec2::ZERO, -self.heading);
        Vec3::new(q.x as f32, q.y as f32, (p.z - self.centre.z) as f32)
    }
}

/// The road's surface over its line at `x` across it: its highest strip there.
fn surface(def: &omsi_scenery::sli::Spline, x: f64) -> f64 {
    let mut best = f64::MIN;
    for p in &def.profiles {
        for w in p.points.windows(2) {
            let (a, b) = (w[0].x as f64, w[1].x as f64);
            if (b - a).abs() > 1e-4 && (a.min(b) - 1e-6..=a.max(b) + 1e-6).contains(&x) {
                best = best.max(w[0].z as f64 + (w[1].z - w[0].z) as f64 * (x - a) / (b - a));
            }
        }
    }
    if best == f64::MIN { 0.0 } else { best }
}

/// `s` moved out (`way` -1 or 1) to a joint of the chain it is hardly off: the chain cannot be
/// cut that near one.
fn off_joint(s: f64, joints: &[f64], way: f64) -> f64 {
    joints.iter().copied().find(|j| (j - s).abs() < 0.7 && (j - s) * way >= -1e-6).unwrap_or_else(|| joints.iter().copied().find(|j| (j - s).abs() < 0.7).map_or(s, |j| j + way * 0.75))
}

fn line_of(doc: &Document, k: TileKey, id: i64) -> (pocket::Chain, RoadLine) {
    let chain = pocket::chain_of(doc, k, id);
    let line = RoadLine { pieces: chain.iter().filter_map(|(ck, cid, at)| doc.spline(*ck, *cid).map(|p| (*at, SplineCurve::from_map(p, tile_origin(*ck))))).collect() };
    (chain, line)
}

impl Editor {
    /// Where roads and tracks cross at one level (near `near` only, if given), those of one
    /// road that lie close together in one group, in order along it.
    fn level_meets(&self, assets: &mut Assets, near: Option<(DVec2, f64)>, wait: bool) -> Vec<Vec<Meet>> {
        let Some(doc) = self.doc.as_ref() else { return Vec::new() };
        let mut kinds: std::collections::HashMap<String, u8> = Default::default();
        let (mut roads, mut tracks) = (Vec::new(), Vec::new());
        for (k, t) in &doc.tiles {
            let org = tile_origin(*k);
            for s in t.tile.splines.iter().filter(|s| !s.deleted) {
                let start = DVec2::new(org.x + s.pos[0], org.y + s.pos[1]);
                if near.is_some_and(|(c, r)| (start - c).length() > s.length + r) {
                    continue;
                }
                let kind = *kinds.entry(s.file.to_lowercase()).or_insert_with(|| {
                    let m = if wait { assets.spline_wait(&s.file, 3000) } else { assets.spline(&s.file) };
                    m.map_or(0, |m| if m.is_track() && !m.is_ai_path() { 2 } else if m.joinable() && !m.is_ai_path() && m.def.paths.iter().any(|p| p.kind == 0) { 1 } else { 0 })
                });
                let list = match kind { 1 => &mut roads, 2 => &mut tracks, _ => continue };
                let c = SplineCurve::from_map(s, org);
                let pts = crate::junction::polyline(&c);
                let (lo, hi) = pts.iter().fold((DVec2::MAX, DVec2::MIN), |b, p| (b.0.min(p.0), b.1.max(p.0)));
                list.push((*k, s.id, c, pts, lo, hi));
            }
        }
        let mut found: Vec<Meet> = Vec::new();
        for r in &roads {
            for t in &tracks {
                if r.4.cmpgt(t.5).any() || t.4.cmpgt(r.5).any() {
                    continue;
                }
                for (at, s, u) in crate::junction::crossings(&r.3, &t.3) {
                    if near.is_some_and(|(c, d)| (c - at).length() > d) || (r.2.point_at(s).z - t.2.point_at(u).z).abs() > 1.5 || found.iter().any(|m| m.road.1 == r.1 && m.track.1 == t.1 && (m.at - at).length() < 1.0) {
                        continue;
                    }
                    found.push(Meet { road: (r.0, r.1, s), track: (t.0, t.1, u), at });
                }
            }
        }
        // (by the road's whole line)
        let mut by_line: std::collections::BTreeMap<i64, Vec<(f64, Meet)>> = Default::default();
        for m in found {
            let chain = pocket::chain_of(doc, m.road.0, m.road.1);
            let Some(at) = chain.iter().find(|c| c.1 == m.road.1) else { continue };
            by_line.entry(chain[0].1).or_default().push((at.2 + m.road.2, m));
        }
        let mut out: Vec<Vec<Meet>> = Vec::new();
        for (_, mut v) in by_line {
            v.sort_by(|a, b| a.0.total_cmp(&b.0));
            let mut last = f64::MIN;
            for (s, m) in v {
                if s - last < 0.5 {
                    // (right on a joint of the track or the road: found twice)
                    continue;
                }
                if s - last > TOGETHER || out.is_empty() { out.push(Vec::new()) }
                out.last_mut().unwrap().push(m);
                last = s;
            }
        }
        out
    }

    /// The crossing of a group of meets, worked out.
    fn level_plan_of(&self, assets: &mut Assets, group: &[Meet]) -> Result<Plan, String> {
        let set = &self.level.settings;
        let doc = self.doc.as_ref().ok_or_else(String::new)?;
        let first = group.first().ok_or_else(String::new)?;
        let road = (first.road.0, first.road.1);
        let (chain, line) = line_of(doc, road.0, road.1);
        let piece = doc.spline(road.0, road.1).ok_or_else(String::new)?;
        let model = assets.spline_wait(&piece.file, 3000).ok_or_else(|| tr("The road type could not be read", "Не удалось прочитать тип дороги").to_string())?;
        let ms = if piece.mirror { -1.0 } else { 1.0 };
        let (a, b) = pocket::extent(&model).unwrap_or((-4.0, 4.0));
        let (lo, hi) = if ms > 0.0 { (a as f64, b as f64) } else { (-b as f64, -a as f64) };
        let (lo, hi) = (lo.max(-14.0), hi.min(14.0));
        let top = |lat: f64| surface(&model.def, lat * ms);
        // (the roadway's own height near a place across the road: what stands over it by more
        // than its markings is let down in the crossing)
        let beds: Vec<(f64, f64, f64)> = model.def.paths.iter().filter(|p| p.kind == 0).map(|p| (p.start[0] as f64 * ms, p.width as f64 / 2.0, surface(&model.def, p.start[0] as f64))).collect();
        let bed = |lat: f64| beds.iter().min_by(|a, b| ((a.0 - lat).abs() - a.1).max(0.0).total_cmp(&((b.0 - lat).abs() - b.1).max(0.0))).map_or(0.0, |b| b.2);
        let down = |lat: f64, h: f64, w: f64| { let r = bed(lat); if h > r + 0.03 { r + (h - r) * (1.0 - w) } else { h } };
        // the lanes: across, over the line, how wide, which way (along the line forward)
        let lanes: Vec<(f64, f64, f64, i32, i32)> = model.def.paths.iter().map(|p| (p.start[0] as f64 * ms, p.start[1] as f64, p.width as f64, p.kind, if ms < 0.0 && p.direction < 2 { 1 - p.direction } else { p.direction })).collect();
        // the tracks, and how much of the road each takes
        let joints: Vec<f64> = chain.iter().map(|c| c.2).chain(std::iter::once(line.total())).collect();
        let mut tracks = Vec::new();
        let (mut from, mut to) = (f64::MAX, f64::MIN);
        let mut lifts = Vec::new();
        // (where each track is met, its slant and how wide the panels in it are)
        let mut met: Vec<(f64, f64, f64, f64)> = Vec::new();
        for m in group {
            let s = chain.iter().find(|c| c.1 == m.road.1).map(|c| c.2 + m.road.2).ok_or_else(String::new)?;
            let (tchain, tline) = line_of(doc, m.track.0, m.track.1);
            let tp = doc.spline(m.track.0, m.track.1).ok_or_else(String::new)?;
            let tm = assets.spline_wait(&tp.file, 3000).ok_or_else(String::new)?;
            let tms = if tp.mirror { -1.0 } else { 1.0 };
            let rails: Vec<lc::Rails> = lc::rails(&tm.def).into_iter().map(|r| lc::Rails { x: r.x * tms, ..r }).collect();
            let u = tchain.iter().find(|c| c.1 == m.track.1).map(|c| c.2 + m.track.2).ok_or_else(String::new)?;
            let angle = (line.heading(s) - tline.heading(u)).to_radians();
            let (sin, cos) = (angle.sin().abs(), angle.cos().abs());
            if sin < LEAST_ANGLE.to_radians().sin() {
                return Err(tr("The track crosses the road at too flat an angle for a level crossing", "Путь пересекает дорогу под слишком острым углом для переезда").into());
            }
            let band = rails.iter().map(|r| r.x.abs() + r.half + 0.75).fold(1.5, f64::max);
            // (as far along the road as the posts at its edges stand clear of a train)
            let reach = ((lo.abs().max(hi.abs()) + 0.9) * cos + band + 1.3) / sin;
            from = from.min(s - reach - 2.2);
            to = to.max(s + reach + 2.2);
            met.push((s, angle.cos() * angle.sin().signum(), sin, band));
            // the track's stretch: where it lies on the road
            let near = line.around(s - 45.0, s + 45.0, 0.0);
            let on = |t: f64| [-band, 0.0, band].iter().any(|x| { let (_, lat) = near.project(tline.offset(t, *x)); lat > lo - 0.1 && lat < hi + 0.1 });
            let walk = |way: f64| { let mut t = u; while (t - u).abs() < 44.0 && t + way * 0.1 > tline.start() && t + way * 0.1 < tline.total() && on(t + way * 0.1) { t += way * 0.1 } t };
            let tj: Vec<f64> = tchain.iter().map(|c| c.2).chain(std::iter::once(tline.total())).collect();
            let (w0, w1) = (walk(-1.0), walk(1.0));
            let ends = w0 - tline.start() < 0.2 || tline.total() - w1 < 0.2;
            let (t0, t1) = (off_joint(w0, &tj, -1.0), off_joint(w1, &tj, 1.0));
            if ends || t0 < -0.01 || t1 > tline.total() + 0.01 || t1 - t0 < 2.0 {
                return Err(tr("The track ends on the road: it has to run on past it on both sides", "Путь кончается на дороге: он должен продолжаться с обеих сторон").into());
            }
            let head = rails.iter().map(|r| r.top).fold(f64::MIN, f64::max).max(-1.0);
            lifts.push(tline.point(u).z + head - line.point(s).z - top((lo + hi) / 2.0));
            let paths = tm.def.paths.iter().filter(|p| p.kind == 2).map(|p| (p.start[0] as f64 * tms, p.start[1] as f64, p.width as f64, if tms < 0.0 && p.direction < 2 { 1 - p.direction } else { p.direction })).collect();
            tracks.push(Rail { piece: (m.track.0, m.track.1), line: tline, rails, paths, from: t0, to: t1, at: u });
        }
        // (a junction near the track: the crossing goes up to it, and its posts stand as near the
        // track as a train lets them)
        let (first_met, last_met) = met.iter().fold((f64::MAX, f64::MIN), |b, m| (b.0.min(m.0), b.1.max(m.0)));
        let (from, to) = (off_joint(from.max(0.0), &joints, -1.0).max(0.0), off_joint(to.min(line.total()), &joints, 1.0).min(line.total()));
        if first_met < 0.8 || last_met > line.total() - 0.8 {
            return Err(tr("Too near the end of the road or a junction: the crossing needs some metres of road on both sides of the track", "Слишком близко к концу дороги или перекрёстку: переезду нужно несколько метров дороги с обеих сторон пути").into());
        }
        // (the road all of one type, laid one way, on the ground)
        for (ck, cid, at) in &chain {
            let Some(p) = doc.spline(*ck, *cid) else { continue };
            if at + p.length > from + 0.02 && *at < to - 0.02 && (!p.file.eq_ignore_ascii_case(&piece.file) || p.mirror != piece.mirror) {
                return Err(tr("The road changes its type on the track: lay the crossing where it is all one type", "Дорога меняет тип на пути: сделайте переезд там, где тип один").into());
            }
        }
        if self.content_dir.as_ref().is_some_and(|c| crate::bridge::info(c, &piece.file).is_some()) {
            return Err(tr("The road is on a bridge or in a cutting there", "Дорога там на мосту или в выемке").into());
        }
        // up or down to the rails, as gently as there is room for
        let lift = lifts.iter().sum::<f64>() / lifts.len() as f64;
        let lift = if set.level && lift.abs() > 0.02 { lift } else { 0.0 };
        let want = (lift.abs() * 45.0).clamp(6.0, 25.0);
        let mut room = [from, line.total() - to].map(|r| if lift == 0.0 { 0.0 } else { r.min(want) });
        for (r, (edge, way)) in room.iter_mut().zip([(from, -1.0), (to, 1.0)]) {
            if *r > 0.0 { *r = (off_joint(edge + way * *r, &joints, -way) - edge) * way }
        }
        // (none before a junction: up between it and the track, if that is not a jump)
        let mut inner = [0.0; 2];
        for (n, near) in [(0, first_met - from), (1, to - last_met)] {
            if lift != 0.0 && room[n] < 2.0 {
                room[n] = 0.0;
                inner[n] = near - met.iter().map(|m| 0.9 / m.2).fold(0.0, f64::max);
            }
        }
        let lift = if (0..2).any(|n| room[n] + inner[n] < if room[n] > 0.0 { 2.0 } else { lift.abs() * 6.0 }) { 0.0 } else { lift };
        if lift == 0.0 { inner = [0.0; 2] }
        let mid = (from + to) / 2.0;
        let c = line.point(mid);
        let mut plan = Plan { road, from, to, before: room[0], after: room[1], inner, lift, tracks, centre: DVec3::new(c.x, c.y, c.z + lift), heading: line.heading(mid), lo, hi, posts: Vec::new(), mazes: Vec::new(), hut: None, left: 0, panels: Panels::default(), ways: Vec::new(), line };

        // the lanes through it
        let lit = set.kind != Kind::Cross;
        // (which of the ways are each footway's: they turn to and fro through its railings)
        let mut foot_ways: Vec<(usize, std::ops::Range<usize>)> = Vec::new();
        for (lane, &(x, h, width, kind, dir)) in lanes.iter().enumerate() {
            let segs = plan.line.parallel(from, to, x).ok_or_else(|| tr("The road or the track bends too tightly there", "Дорога или путь там изгибается слишком круто").to_string())?;
            // (a footway goes down with its kerb: cut where the slopes end)
            let segs = if kind == 1 && h > bed(x) + 0.03 {
                [(from, from + LET_DOWN), (from + LET_DOWN, to - LET_DOWN), (to - LET_DOWN, to)].iter().filter_map(|(a, b)| plan.line.parallel(*a, *b, x)).flatten().collect()
            } else {
                segs
            };
            // (and in short lengths where the road comes up inside the crossing)
            let segs = if plan.inner.iter().any(|i| *i > 0.0) {
                let mut cuts = vec![from, from + LET_DOWN, to - LET_DOWN, to];
                for (a, b) in [(from, from + plan.inner[0]), (to - plan.inner[1], to)] {
                    let n = ((b - a) / 0.8).ceil() as usize;
                    cuts.extend((0..=n).filter(|_| n > 0).map(|i| a + (b - a) * i as f64 / n as f64));
                }
                cuts.retain(|c| *c >= from && *c <= to);
                cuts.sort_by(f64::total_cmp);
                cuts.dedup_by(|a, b| *a - *b < 0.25);
                *cuts.last_mut().unwrap() = to;
                cuts.windows(2).filter_map(|w| plan.line.parallel(w[0], w[1], x)).flatten().collect()
            } else {
                segs
            };
            let segs = if dir == 1 { crate::bay::reversed(&segs) } else { segs };
            let z = |p: DVec2| { let s = plan.line.project(p).0; plan.height(s) + down(x, h, plan.flat(s)) };
            let ways: Vec<Way> = segs.iter().enumerate().map(|(i, g)| {
                let (p, q) = (g.start, g.end());
                let l = plan.local(p.extend(z(p)));
                Way { start: [l.x as f64, l.y as f64, l.z as f64], heading: roads::norm_deg(g.heading - plan.heading), radius: g.radius, length: g.length, end: plan.local(q.extend(z(q))).z as f64, kind, width, direction: if dir == 2 { 2 } else { 0 }, light: (lit && (i == 0 || dir == 2)).then_some(ROAD) }
            }).collect();
            if kind == 1 {
                foot_ways.push((lane, plan.ways.len()..plan.ways.len() + ways.len()));
            }
            plan.ways.extend(ways);
        }
        // the rails', a path for each of the track's own
        let mut ways = Vec::new();
        for t in &plan.tracks {
            for &(x, h, width, dir) in &t.paths {
                let segs = t.line.parallel(t.from, t.to, x).ok_or_else(|| tr("The road or the track bends too tightly there", "Дорога или путь там изгибается слишком круто").to_string())?;
                let segs = if dir == 1 { crate::bay::reversed(&segs) } else { segs };
                for g in &segs {
                    let z = |p: DVec2| t.line.point(t.line.project(p).0).z + h;
                    let (p, q) = (g.start, g.end());
                    let l = plan.local(p.extend(z(p)));
                    ways.push(Way { start: [l.x as f64, l.y as f64, l.z as f64], heading: roads::norm_deg(g.heading - plan.heading), radius: g.radius, length: g.length, end: plan.local(q.extend(z(q))).z as f64, kind: 2, width, direction: if dir == 2 { 2 } else { 0 }, light: lit.then_some(TRAIN) });
                }
            }
        }
        plan.ways.extend(ways);

        // the road itself, its kerbs let down
        let mut panels = Panels::default();
        let n = ((to - from) / 0.5).ceil() as usize;
        let rows: Vec<f64> = (0..=n).map(|i| from + (to - from) * i as f64 / n as f64).collect();
        let along = chain.iter().rev().find(|c| c.2 <= from + 1e-6).and_then(|c| doc.spline(c.0, c.1).map(|s| s.tex_offset + from - c.2)).unwrap_or(0.0);
        for p in model.def.profiles.iter().filter(|p| p.points.len() >= 2) {
            let Some(file) = model.materials.get(p.texture).and_then(|m| m.texture.clone()) else { continue };
            let mut pts: Vec<_> = p.points.iter().collect();
            if ms < 0.0 { pts.reverse() }
            let strip: Vec<Vec<(Vec3, glam::Vec2)>> = rows.iter().map(|s| {
                let w = plan.flat(*s);
                pts.iter().map(|q| {
                    let x = q.x as f64 * ms;
                    let at = plan.line.offset(*s, x).extend(plan.height(*s) + down(x, q.z as f64, w));
                    (plan.local(at), glam::Vec2::new(q.u, q.v_scale * (along + s - from) as f32))
                }).collect()
            }).collect();
            panels.strip((file, model.def.textures.get(p.texture).map_or(0, |t| t.alpha.clamp(0, 2)) as u8), &strip);
        }
        // the panels the rails lie in, on it
        let near = plan.line.around(from, to, 10.0);
        // (the ground between two tracks close together is panels too: how far each reaches out)
        let laid: Vec<(DVec2, f64)> = plan.tracks.iter().flat_map(|t| t.rails.iter().map(|r| (t.line.offset(t.at, r.x), r.half + 0.85))).collect();
        for t in &plan.tracks {
            for r in &t.rails {
                let fill = |way: f64| {
                    let gap = laid.iter().map(|(p, wide)| ((t.line.project(*p).1 - r.x) * way, *wide)).filter(|(d, _)| *d > 0.5).map(|(d, wide)| d - wide - r.half - 0.85).fold(f64::MAX, f64::min);
                    if gap > 0.02 && gap < 3.0 { gap / 2.0 + 0.01 } else { 0.0 }
                };
                let out = [fill(-1.0), fill(1.0)];
                // (across the track: where each strip begins, what it is, how far it stands up)
                let (g, head) = (r.half, 0.036);
                let mut cuts = vec![(-g - 0.85, Band::Slab), (-g - head, Band::Rail), (-g + head, Band::Groove), (-g + head + 0.06, Band::Slab), (g - head - 0.06, Band::Groove), (g - head, Band::Rail), (g + head, Band::Slab), (g + 0.85, Band::Slab)];
                if out[0] > 0.0 { cuts.insert(0, (-g - 0.85 - out[0], Band::Slab)) }
                if out[1] > 0.0 { cuts.push((g + 0.85 + out[1], Band::Slab)) }
                let n = ((t.to - t.from) / 0.3).ceil() as usize;
                let at = |i: usize, x: f64, up: f64| -> Vec3 {
                    let s = t.from + (t.to - t.from) * i as f64 / n as f64;
                    let p = t.line.offset(s, r.x + x);
                    let (along, lat) = near.project(p);
                    // (past the road's edge on a slant: level with the edge)
                    plan.local(p.extend(plan.height(along) + { let x = lat.clamp(lo + 0.01, hi - 0.01); down(x, top(x), plan.flat(along)) } + up))
                };
                for w in cuts.windows(2) {
                    let up = if w[0].1 == Band::Rail { 0.02 } else { 0.014 };
                    for i in 0..n {
                        let s = |i: usize| ((t.to - t.from) * i as f64 / n as f64) as f32;
                        panels.patch([at(i, w[0].0, up), at(i, w[1].0, up), at(i + 1, w[0].0, up), at(i + 1, w[1].0, up)], w[0].1, s(i), s(i + 1));
                    }
                }
            }
        }
        // the barriers: at each way in, on the side its traffic keeps to
        let cars: Vec<&(f64, f64, f64, i32, i32)> = lanes.iter().filter(|l| l.3 == 0).collect();
        let span = |dir: i32| cars.iter().filter(|l| l.4 == dir || l.4 == 2).fold((f64::MAX, f64::MIN), |b, l| (b.0.min(l.0 - l.2 / 2.0), b.1.max(l.0 + l.2 / 2.0)));
        let (fore, back, all) = (span(0), span(1), (0..2).map(span).fold((f64::MAX, f64::MIN), |b, s| (b.0.min(s.0), b.1.max(s.1))));
        let left_hand = doc.global.left_hand_traffic;
        // (how near each way in the traffic stands: before the arm)
        let mut stands = [f64::MAX; 2];
        for (n, (edge, way, own, other)) in [(from, 1.0f64, fore, back), (to, -1.0, back, fore)].into_iter().enumerate() {
            let comes = own.0 < own.1;
            if all.0 >= all.1 || !comes && !(set.kind == Kind::Full || set.both && set.kind.arms()) {
                continue;
            }
            // (the side seen the way the traffic comes: right, or left where it keeps left)
            let near_side = if left_hand { -way } else { way };
            let one = set.kind == Kind::One;
            let two = !one && (set.kind == Kind::Full || ((other.0 > other.1 || !comes) && all.1 - all.0 > 5.0));
            let middle = if two || !comes || other.0 > other.1 { (all.0 + all.1) / 2.0 } else if near_side > 0.0 { (own.0.max(other.1.min(own.1)) + own.0) / 2.0 } else { (own.1.min(other.0.max(own.0)) + own.1) / 2.0 };
            for side in if two { vec![near_side, -near_side] } else { vec![near_side] } {
                let mut lat = if side > 0.0 { all.1 + 0.75 } else { all.0 - 0.75 };
                // (one lane each way in a narrow street: an arm over the whole of a one-way one)
                let end = if one { if side > 0.0 { all.0 - 0.4 } else { all.1 + 0.4 } } else if two || comes && other.0 <= other.1 { middle } else if side > 0.0 { all.0 } else { all.1 };
                // where it stands: some way off the track, or as near as a train lets it
                let mut s = edge + way * 2.1;
                let close = met.iter().map(|m| {
                    // (the track at the post's side and at the arm's end, on a slant)
                    let at = |lat: f64| m.0 - way * CLEAR / m.2 - lat * m.1 / m.2;
                    let (a, b) = (at(lat + 0.3 * side), at(end));
                    if way > 0.0 { a.min(b) } else { a.max(b) }
                }).fold(f64::MAX * way, |b, v| if way > 0.0 { b.min(v) } else { b.max(v) });
                if (close - s) * way < 0.0 { s = close }
                let over = (edge - s) * way;
                if over > OUT {
                    // (no place for it even on the corner)
                    plan.left += 1;
                    continue;
                }
                // (out on the corner: behind its kerb, which bends away)
                if over > 0.0 { lat += side * (5.0 - (25.0 - over * over).sqrt()) }
                let reach = ((((lat - end).abs() - if one { 0.0 } else { 0.2 }) * 2.0).floor()).clamp(3.0, if one { 32.0 } else { 20.0 }) as u8;
                stands[n] = stands[n].min((s - edge) * way);
                let z = plan.height(s.clamp(from, to)) + if (lo..=hi).contains(&lat) { down(lat, top(lat), plan.flat(s.clamp(from, to))) } else { 0.0 };
                let heading = plan.line.heading(s) + if way > 0.0 { 0.0 } else { 180.0 };
                // (seen as the traffic comes, the arm runs in towards the road's middle)
                let post = Post { reach: if set.kind.arms() { reach } else { 0 }, right: side * way < 0.0, lit, bell: set.bell && lit && side == near_side, leg: one && reach > 10 };
                // (past the road's end: straight on)
                let on = s.clamp(from, to);
                let foot = plan.line.offset(on, lat) + roads::dir(plan.line.heading(on)) * (s - on);
                plan.posts.push((post, foot.extend(z), roads::norm_deg(heading)));
            }
        }
        // the railings on each footway, either side of the tracks, and who walks through them
        if set.walkers {
            let feet: Vec<f64> = lanes.iter().filter(|l| l.3 == 1).map(|l| l.0).collect();
            for lat in feet {
                let side = lat.signum();
                let outer = if side > 0.0 { hi } else { lo };
                // (its two edges: the path runs along its middle; the barrier's post stands by the kerb)
                let half = (outer - lat).abs().min(2.0);
                let mut near = lat - side * half;
                let post = plan.posts.iter().map(|(_, p, _)| plan.line.project(p.truncate()).1).filter(|l| l * side > 0.0).map(|l| l + side * 0.42).fold(near, |b, l| if side > 0.0 { b.max(l) } else { b.min(l) });
                near = if side > 0.0 { near.max(post) } else { near.min(post) };
                let wide = (outer - near).abs() - 0.12;
                if wide < lc::MAZE_LEAST {
                    continue;
                }
                let wide = ((wide * 4.0).floor() as u8).min(14);
                let mid = outer - side * (0.06 + wide as f64 * 0.125);
                let w = wide as f64 * 0.125;
                for (edge, way) in [(from, 1.0f64), (to, -1.0)] {
                    // (its strip ends where a train is clear of who stands there)
                    let clear = met.iter().flat_map(|m| [mid - w, mid + w].map(|x| m.0 - way * (CLEAR + 0.25) / m.2 - x * m.1 / m.2)).fold(f64::MAX * way, |b, v| if way > 0.0 { b.min(v) } else { b.max(v) });
                    let s = clear - way * lc::MAZE_STRIP;
                    if (s - edge) * way < -3.0 || s < 0.6 || s > plan.line.total() - 0.6 {
                        continue;
                    }
                    let maze = lc::Maze { wide, left: side * way > 0.0 };
                    let foot = plan.line.offset(s, mid);
                    let z = plan.height(s.clamp(from, to)) + { let f = if s >= from && s <= to { plan.flat(s) } else { 0.0 }; down(mid.clamp(lo + 0.02, hi - 0.02), top(mid), f) };
                    let heading = roads::norm_deg(plan.line.heading(s) + if way > 0.0 { 0.0 } else { 180.0 });
                    plan.mazes.push((maze, foot.extend(z), heading));
                    if set.hut && plan.hut.is_none() && side * way > 0.0 {
                        let out = plan.line.offset(s, outer + side * 2.6);
                        plan.hut = Some((out.extend(doc.ground(out)), roads::norm_deg(plan.line.heading(s) - side * 90.0)));
                    }
                }
            }
        }
        for (lane, range) in foot_ways.into_iter().rev() {
            let (x, h, width, kind, dir) = lanes[lane];
            // (each place on the way, along the road and across it)
            let mut via: Vec<(f64, f64)> = Vec::new();
            for (m, foot, heading) in &plan.mazes {
                let (s, mid) = plan.line.project(foot.truncate());
                if mid * x <= 0.0 {
                    continue;
                }
                let way = if roads::signed_deg(heading - plan.line.heading(s)).abs() < 90.0 { 1.0 } else { -1.0 };
                via.extend(m.walk().iter().map(|(across, along)| (s + way * along, mid + way * across)));
            }
            via.retain(|v| v.0 > from + 0.25 && v.0 < to - 0.25);
            if via.is_empty() {
                continue;
            }
            via.sort_by(|a, b| a.0.total_cmp(&b.0));
            via.insert(0, (from, x));
            via.push((to, x));
            if dir == 1 { via.reverse() }
            let place = |&(s, lat): &(f64, f64)| plan.line.offset(s, lat).extend(plan.height(s) + down(x, h, plan.flat(s)));
            let new: Vec<Way> = via.windows(2).filter_map(|w| {
                let (p, q) = (place(&w[0]), place(&w[1]));
                let g = roads::straight(p.truncate(), q.truncate())?;
                let l = plan.local(p);
                Some(Way { start: [l.x as f64, l.y as f64, l.z as f64], heading: roads::norm_deg(g.heading - plan.heading), radius: 0.0, length: g.length, end: plan.local(q).z as f64, kind, width: width.min(0.6), direction: dir, light: plan.ways[range.start].light })
            }).collect();
            plan.ways.splice(range, new);
        }
        // the stop lines, across the lanes that come in (none where the arm stands at the
        // junction's edge: the junction's own is there)
        for (n, (edge, way, dir)) in [(from, 1.0, 0), (to, -1.0, 1)].into_iter().enumerate() {
            for l in cars.iter().filter(|l| (l.4 == dir || l.4 == 2) && stands[n] > 1.1) {
                let (a, b) = if l.4 == 2 { if way > 0.0 { (l.0, l.0 + l.2 / 2.0) } else { (l.0 - l.2 / 2.0, l.0) } } else { (l.0 - l.2 / 2.0, l.0 + l.2 / 2.0) };
                let p = |s: f64, lat: f64| plan.local(plan.line.offset(s, lat).extend(plan.height(s) + top(lat) + 0.014));
                let (s0, s1) = (edge + way * 0.35, edge + way * 0.75);
                let (s0, s1) = (s0.min(s1), s0.max(s1));
                panels.patch([p(s0, a + 0.1), p(s0, b - 0.1), p(s1, a + 0.1), p(s1, b - 0.1)], Band::Paint, 0.0, 0.4);
            }
        }
        plan.panels = panels;

        let tiles = plan.tracks.iter().flat_map(|t| [t.line.point(t.from), t.line.point(t.to)]).chain([plan.line.point(from), plan.line.point(to)]).chain(plan.posts.iter().map(|p| p.1)).chain(plan.mazes.iter().map(|p| p.1)).chain(plan.hut.iter().map(|p| p.0));
        if tiles.map(|p| tile_of(p.truncate())).any(|k| !doc.tiles.contains_key(&k)) {
            return Err(tr("The crossing would reach off the map's tiles", "Переезд вышел бы за плитки карты").into());
        }
        Ok(plan)
    }

    /// The level crossing under the cursor, as the tool shows it.
    pub(super) fn plan_level_crossing(&mut self, assets: &mut Assets) {
        (self.level.plan, self.level.squeeze) = (None, None);
        let Some(c) = self.cursor.map(|c| c.truncate()) else { return };
        let groups = self.level_meets(assets, Some((c, 20.0)), false);
        let far = |g: &Vec<Meet>| g.iter().map(|m| (m.at - c).length()).fold(f64::MAX, f64::min);
        let best = groups.iter().min_by(|a, b| far(a).total_cmp(&far(b)));
        // (a track over the edge of a junction: a click makes room for it there)
        if let Some(q) = self.squeezes(assets, Some((c, 20.0)), false).into_iter().min_by(|a, b| (a.at - c).length().total_cmp(&(b.at - c).length())) && best.is_none_or(|g| if q.deep > 0.0 { far(g) > (q.at - c).length() } else { self.level_plan_of(assets, g).is_err() }) {
            self.level.squeeze = Some(q.at);
            return;
        }
        let Some(g) = best else { return };
        self.level.plan = Some(self.level_plan_of(assets, g));
    }

    /// Where a track runs over the edge of a junction, over a road that would be there if the
    /// junction were cut tighter on that side.
    fn squeezes(&self, assets: &mut Assets, near: Option<(DVec2, f64)>, wait: bool) -> Vec<Squeeze> {
        let Some(doc) = self.doc.as_ref() else { return Vec::new() };
        let plates: Vec<(i64, DVec2)> = doc.tiles.iter().flat_map(|(k, t)| t.tile.objects.iter().filter(|o| is_own_junction(&o.file)).map(move |o| (o.id, tile_origin(*k) + DVec2::new(o.pos[0], o.pos[1])))).filter(|p| near.is_none_or(|(c, r)| (p.1 - c).length() < r + 25.0)).collect();
        if plates.is_empty() {
            return Vec::new();
        }
        let mut tracks = Vec::new();
        for (k, t) in &doc.tiles {
            for s in t.tile.splines.iter().filter(|s| !s.deleted) {
                let start = tile_origin(*k) + DVec2::new(s.pos[0], s.pos[1]);
                if !plates.iter().any(|p| (p.1 - start).length() < s.length + 40.0) {
                    continue;
                }
                let m = if wait { assets.spline_wait(&s.file, 3000) } else { assets.spline(&s.file) };
                if m.is_some_and(|m| m.is_track() && !m.is_ai_path()) {
                    let c = SplineCurve::from_map(s, tile_origin(*k));
                    let pts = crate::junction::polyline(&c);
                    tracks.push((c, pts));
                }
            }
        }
        if tracks.is_empty() {
            return Vec::new();
        }
        let mut out: Vec<Squeeze> = Vec::new();
        for (id, _) in plates {
            let arms = self.arms_of_plate(assets, id);
            for (n, a) in arms.iter().enumerate() {
                let Some(s) = doc.spline(a.key, a.id) else { continue };
                let c = SplineCurve::from_map(s, tile_origin(a.key));
                let (end, h) = if a.at_end { (c.end_point(), c.heading_at(s.length)) } else { (c.point_at(0.0), c.heading_at(0.0) + 180.0) };
                let room = crate::junction::room_inward(doc, assets, &arms, n);
                let way = [(end.truncate() - roads::dir(h) * NEAR, -NEAR), (end.truncate() + roads::dir(h) * room, room)];
                // (the innermost track there is room for: `crossings` tells how far along `way`)
                let hit = tracks.iter().flat_map(|(c, pts)| crate::junction::crossings(&way, pts).into_iter().filter(|x| (c.point_at(x.2).z - end.z).abs() < 1.5).map(|x| (x.0, x.1, (h - c.heading_at(x.2)).to_radians().sin().abs()))).filter(|x| x.2 > 0.5 && room - x.1 > 0.8).max_by(|a, b| a.1.total_cmp(&b.1));
                if let Some((at, deep, sin)) = hit.filter(|x| near.is_none_or(|(c, r)| (x.0 - c).length() < r)) {
                    let by = (deep + 5.0 / sin).min(room);
                    if by > 0.6 { out.push(Squeeze { plate: id, arm: n, at, deep, by }) }
                }
            }
        }
        out
    }

    /// The junction cut tighter on one side: its road carried on into it as far as the track
    /// needs, its corners made as small as that leaves them.
    fn squeeze(&mut self, assets: &mut Assets, q: &Squeeze) {
        let arms = self.arms_of_plate(assets, q.plate);
        let Some(mut arm) = arms.get(q.arm).cloned() else { return };
        let Some(doc) = self.doc.as_mut() else { return };
        let history = &mut self.history;
        crate::junction::carry_on(doc, &mut arm, q.by, &mut |d, k| history.touch_tile(d, k));
        self.pending_arms.entry(q.plate).or_default().push(arm);
        self.rebuild_junction(assets, q.plate);
    }

    pub fn level_crossing_problem(&self) -> Option<&str> {
        match &self.level.plan {
            Some(Err(e)) if !e.is_empty() => Some(e),
            _ => None,
        }
    }

    /// The crossing already laid nearest `p`, within `r` metres.
    pub(super) fn level_crossing_at(&self, p: DVec2, r: f64) -> Option<(TileKey, i64)> {
        let doc = self.doc.as_ref()?;
        doc.tiles.iter().flat_map(|(k, t)| t.tile.objects.iter().filter(|o| lc::is_crossing(&o.file)).map(move |o| ((tile_origin(*k) + DVec2::new(o.pos[0], o.pos[1]) - p).length(), (*k, o.id)))).filter(|o| o.0 < r).min_by(|a, b| a.0.total_cmp(&b.0)).map(|o| o.1)
    }

    /// A click with the tool: the crossing under the cursor laid; on one that is there already,
    /// made again as the settings are now.
    pub fn level_crossing_click(&mut self, assets: &mut Assets) {
        let Some(c) = self.cursor.map(|c| c.truncate()) else { return };
        let was = self.level_crossing_at(c, 9.0);
        self.history.begin(tr("Level crossing", "Железнодорожный переезд"));
        let at = match was {
            Some((k, id)) => {
                let at = self.doc.as_ref().and_then(|d| d.object(k, id)).map(|o| tile_origin(k) + DVec2::new(o.pos[0], o.pos[1])).unwrap_or(c);
                self.take_level_crossing(k, id);
                at
            }
            None => c,
        };
        match self.level_crossing_near(assets, at) {
            Ok(((k, id), left)) => {
                self.history.commit();
                self.select(Some(Sel::Object(k, id)));
                let none = if left > 0 { format!(" · {} {left}", tr("barriers without room before the junction:", "barriers without room before the junction:")) } else { String::new() };
                self.toast(format!("{} 1{none}", tr("Level crossings laid:", "Сделано переездов:")));
            }
            Err(e) => {
                self.cancel_level();
                self.error(e);
            }
        }
        (self.level.plan, self.level.squeeze) = (None, None);
    }

    /// The crossing nearest `at` laid in the step that is open, a junction in its way cut
    /// tighter first; with it, how many barriers there was no place for.
    fn level_crossing_near(&mut self, assets: &mut Assets, at: DVec2) -> Result<((TileKey, i64), usize), String> {
        let near = |ed: &Editor, assets: &mut Assets| {
            let far = |g: &Vec<Meet>| g.iter().map(|m| (m.at - at).length()).fold(f64::MAX, f64::min);
            ed.level_meets(assets, Some((at, 20.0)), true).into_iter().map(|g| (far(&g), g)).min_by(|a, b| a.0.total_cmp(&b.0))
        };
        let mut best = near(self, assets);
        let tight = self.squeezes(assets, Some((at, 20.0)), true).into_iter().min_by(|a, b| (a.at - at).length().total_cmp(&(b.at - at).length()));
        if let Some(q) = tight {
            // (only where it has to be: the track over it, or no room for all the barriers)
            let must = match &best {
                None => true,
                Some(b) if q.deep > 0.0 => b.0 > (q.at - at).length(),
                Some(b) => self.level_plan_of(assets, &b.1).map_or(true, |p| p.left > 0),
            };
            if must {
                self.squeeze(assets, &q);
                best = near(self, assets);
            }
        }
        let (_, g) = best.ok_or_else(|| tr("Point at a place where a road and a track cross on the ground", "Наведите на место, где дорога и путь пересекаются на одном уровне").to_string())?;
        let plan = self.level_plan_of(assets, &g)?;
        let left = plan.left;
        Ok((self.lay_level_crossing(assets, plan)?, left))
    }

    fn cancel_level(&mut self) {
        if let Some(d) = self.doc.as_mut() {
            self.history.rollback(d);
        }
    }

    /// A level crossing wherever a road and a track cross on the ground: how many were laid,
    /// and how many places had no room for one. One step.
    pub fn level_crossings_everywhere(&mut self, assets: &mut Assets) -> (usize, usize) {
        let groups = self.level_meets(assets, None, true);
        let (mut laid, mut left) = (0, 0);
        self.history.begin(tr("Level crossing", "Железнодорожный переезд"));
        for g in groups {
            // (the pieces are cut as they are laid: found again where they are now)
            let at = g.iter().map(|m| m.at).sum::<DVec2>() / g.len() as f64;
            if !self.level_meets(assets, Some((at, 20.0)), true).iter().any(|n| n.iter().any(|m| g.iter().any(|o| (o.at - m.at).length() < 0.5))) { continue }
            match self.level_crossing_near(assets, at) {
                Ok(_) => laid += 1,
                Err(e) => {
                    log::info!("level crossing at {:.0} {:.0}: {e}", at.x, at.y);
                    left += 1;
                }
            }
        }
        // (and where a junction is in the way of a track)
        for q in self.squeezes(assets, None, true).into_iter().filter(|q| q.deep > 0.0) {
            if self.level_crossing_at(q.at, 9.0).is_some() || !self.squeezes(assets, Some((q.at, 3.0)), true).iter().any(|n| (n.at - q.at).length() < 0.5) {
                continue;
            }
            match self.level_crossing_near(assets, q.at) {
                Ok(_) => laid += 1,
                Err(e) => {
                    log::info!("level crossing by a junction at {:.0} {:.0}: {e}", q.at.x, q.at.y);
                    left += 1;
                }
            }
        }
        if laid > 0 { self.history.commit() } else { self.cancel_level() }
        let text = format!("{} {laid}{}", tr("Level crossings laid:", "Сделано переездов:"), if left > 0 { format!(" · {} {left}", tr("no room for:", "не нашлось места для:")) } else { String::new() });
        if laid > 0 { self.toast(text) } else { self.error(text) }
        (laid, left)
    }

    fn touch_near(&mut self, p: DVec2, reach: f64) {
        self.touch_around(&[p], reach);
        if let Some(d) = self.doc.as_ref() { self.history.touch_global(d) }
    }

    /// Lay a planned crossing in the step that is open.
    fn lay_level_crossing(&mut self, assets: &mut Assets, plan: Plan) -> Result<(TileKey, i64), String> {
        let content = self.content_dir.clone().ok_or_else(|| tr("The crossing's plate needs a content folder to be written into", "Для площадки перехода нужна папка контента").to_string())?;
        let set = self.level.settings.clone();
        let roots = assets.roots();
        let fail = |e: anyhow::Error| e.to_string();
        let doc = self.doc.as_ref().ok_or_else(String::new)?;
        let road_file = doc.spline(plan.road.0, plan.road.1).map(|s| s.file.clone()).ok_or_else(String::new)?;
        let road_type = lc::made(&roots, &road_file).map_err(fail)?;
        let mut track_types = Vec::new();
        for t in &plan.tracks {
            let file = doc.spline(t.piece.0, t.piece.1).map(|s| s.file.clone()).ok_or_else(String::new)?;
            track_types.push(lc::made(&roots, &file).map_err(fail)?);
        }
        let mut posts = Vec::new();
        for (p, at, h) in &plan.posts {
            posts.push((p.file(&content).map_err(fail)?, *p, *at, *h));
        }
        let mut mazes = Vec::new();
        for (m, at, h) in &plan.mazes {
            mazes.push((m.file(&content).map_err(fail)?, *at, *h));
        }
        if let Some((at, h)) = plan.hut {
            mazes.push((lc::hut(&content).map_err(fail)?, at, h));
        }
        let mut plan = plan;
        let rel = lc::write(&content, &set, std::mem::take(&mut plan.panels), &plan.ways).map_err(fail)?;
        // (whatever is cut, linked or stands there)
        self.touch_near(plan.centre.truncate(), 60.0 + plan.to - plan.from + plan.before.max(plan.after));
        let chains: Vec<TileKey> = std::iter::once(plan.road).chain(plan.tracks.iter().map(|t| t.piece)).flat_map(|(k, id)| self.doc.as_ref().map(|d| pocket::chain_of(d, k, id)).unwrap_or_default()).map(|c| c.0).collect();
        let doc = self.doc.as_mut().ok_or_else(String::new)?;
        for k in chains { self.history.touch_tile(doc, k) }
        // the road up to the rails
        if plan.lift != 0.0 {
            let (a, b) = (plan.from - plan.before, plan.to + plan.after);
            pocket::cut_out(doc, plan.road.0, plan.road.1, a, b)?;
            pocket::cut_out(doc, plan.road.0, plan.road.1, plan.from, plan.to)?;
            for (k, id, at) in pocket::chain_of(doc, plan.road.0, plan.road.1) {
                let Some(t) = doc.tiles.get_mut(&k) else { continue };
                let Some(s) = t.tile.splines.iter_mut().find(|s| s.id == id) else { continue };
                if at + s.length < a + 0.01 || at > b - 0.01 {
                    continue;
                }
                let slope = |s: f64| (plan.share(s + 0.01) - plan.share(s - 0.01)) / 0.02 * plan.lift;
                let (z0, z1) = (plan.height(at), plan.height(at + s.length));
                // (the slopes seen from inside the piece)
                s.grad_start = (plan.line.slope(at + 0.02) + slope(at + 0.02)) * 100.0;
                s.grad_end = (plan.line.slope(at + s.length - 0.02) + slope(at + s.length - 0.02)) * 100.0;
                s.pos[2] = z0;
                s.delta_h = Some(z1 - z0);
                s.is_h = true;
                t.touch_content();
            }
        }
        // the road and the tracks out of sight there
        let mut inner = vec![(plan.road, plan.from, plan.to, road_type)];
        inner.extend(plan.tracks.iter().zip(track_types).map(|(t, f)| (t.piece, t.from, t.to, f)));
        for ((k, id), from, to, file) in inner {
            let cut = pocket::cut_out(doc, k, id, from, to)?;
            let first = cut.inner[0];
            let start = pocket::chain_position(doc, first.0, first.1).map(|p| p.0).ok_or_else(String::new)?;
            let len: f64 = cut.inner.iter().filter_map(|(k, id)| doc.spline(*k, *id)).map(|s| s.length).sum();
            if (start - from).abs() > 0.05 || (start + len - to).abs() > 0.05 {
                return Err(tr("The road or the track could not be cut at the crossing", "Не удалось разрезать дорогу или путь у переезда").into());
            }
            for (k, id) in &cut.inner {
                let Some(t) = doc.tiles.get_mut(k) else { continue };
                if let Some(s) = t.tile.splines.iter_mut().find(|s| s.id == *id) {
                    s.file = file.clone();
                    s.rules.clear();
                }
                t.touch_content();
            }
        }
        // the crossing and its barriers
        let put = |doc: &mut Document, file: String, at: DVec3, heading: f64, light: Option<usize>, parent: Option<i64>| -> Result<(TileKey, i64), String> {
            let k = tile_of(at.truncate());
            let id = doc.new_id();
            let org = tile_origin(k);
            let t = doc.tiles.get_mut(&k).ok_or_else(String::new)?;
            let extra: Vec<String> = light.iter().map(|l| l.to_string()).collect();
            t.tile.objects.push(MapObject { file, id, pos: [at.x - org.x, at.y - org.y, at.z], rot: [heading, 0.0, 0.0], flag: extra.len() as i32, extra, var_parent: parent, ..Default::default() });
            t.touch_content();
            Ok((k, id))
        };
        let made = put(doc, rel, plan.centre, roads::norm_deg(plan.heading), None, None)?;
        for (file, post, at, heading) in posts {
            put(doc, file, at, heading, post.lit.then_some(BARRIER), Some(made.1))?;
        }
        for (file, at, heading) in mazes {
            put(doc, file, at, heading, None, Some(made.1))?;
        }
        if plan.lift != 0.0 && self.auto_terrain && self.follow_ground {
            let (a, b) = (plan.from - plan.before, plan.to + plan.after);
            let doc = self.doc.as_mut().ok_or_else(String::new)?;
            let curves: Vec<SplineCurve> = pocket::chain_of(doc, plan.road.0, plan.road.1).iter().filter(|c| c.2 < b - 0.01).filter_map(|(k, id, at)| doc.spline(*k, *id).filter(|s| at + s.length > a + 0.01).map(|s| SplineCurve::from_map(s, tile_origin(*k)))).collect();
            conform_ground(doc, &curves, plan.hi.max(-plan.lo));
        }
        Ok(made)
    }

    /// The crossing taken away, in the step that is open: the road and the tracks run through
    /// as before.
    pub(super) fn take_level_crossing(&mut self, k: TileKey, id: i64) {
        let Some(content) = self.content_dir.clone() else { return };
        let world = |k: TileKey, o: &MapObject| tile_origin(k) + DVec2::new(o.pos[0], o.pos[1]);
        let Some((at, others)) = self.doc.as_ref().and_then(|d| {
            let at = world(k, d.object(k, id)?);
            let others: Vec<DVec2> = d.tiles.iter().flat_map(|(k, t)| t.tile.objects.iter().filter(|o| o.id != id && lc::is_crossing(&o.file)).map(move |o| world(*k, o))).filter(|p| (*p - at).length() < 120.0).collect();
            Some((at, others))
        }) else { return };
        self.touch_near(at, 80.0);
        let Some(doc) = self.doc.as_mut() else { return };
        let mut back = Vec::new();
        for (tk, t) in &doc.tiles {
            for s in t.tile.splines.iter().filter(|s| !s.deleted && s.file.to_lowercase().contains("_crossing")) {
                let mid = SplineCurve::from_map(s, tile_origin(*tk)).point_at(s.length / 2.0).truncate();
                // (this one's pieces: nearer to it than to any other crossing)
                let d = (mid - at).length();
                if d > 40.0 || others.iter().any(|o| (*o - mid).length() < d) {
                    continue;
                }
                if let Some(file) = lc::origin(&content, &s.file) {
                    // (its rules as the road beside it has them)
                    let rules = [s.prev_id, s.next_id].iter().find_map(|n| doc.tiles.values().flat_map(|t| &t.tile.splines).find(|o| o.id == *n && o.file.eq_ignore_ascii_case(&file))).map(|o| o.rules.clone()).unwrap_or_default();
                    back.push((*tk, s.id, file, rules));
                }
            }
        }
        for (k, id, file, rules) in back {
            self.history.touch_tile(doc, k);
            let Some(t) = doc.tiles.get_mut(&k) else { continue };
            if let Some(s) = t.tile.splines.iter_mut().find(|s| s.id == id) {
                (s.file, s.rules) = (file, rules);
            }
            t.touch_content();
        }
        for (k, c) in crate::junction::children(doc, id).into_iter().chain([(k, id)]) {
            self.history.touch_tile(doc, k);
            doc.delete_object(k, c);
        }
    }

    /// The tool over the view: the road's stretch and the arms where they will be.
    pub(super) fn level_extras(&self, x: &mut FrameExtras, cam: &crate::camera::Camera, w: f32) {
        match &self.level.plan {
            Some(Ok(p)) => {
                let n = 8;
                let at = |i: usize, lat: f64| { let s = p.from + (p.to - p.from) * i as f64 / n as f64; p.line.offset(s, lat).extend(p.height(s) + 0.25) };
                let green = [0.35, 0.9, 0.45, 0.95];
                for i in 0..n {
                    for lat in [p.lo, p.hi] { line(&mut x.overlay, cam, at(i, lat), at(i + 1, lat), w, green) }
                }
                for i in [0, n] { line(&mut x.overlay, cam, at(i, p.lo), at(i, p.hi), w, green) }
                for (m, foot, h) in &p.mazes {
                    let (r, f) = (roads::right(*h) * m.wide as f64 * 0.125, roads::dir(*h) * lc::MAZE);
                    let q = [foot.truncate() - r, foot.truncate() + r, foot.truncate() + r + f, foot.truncate() - r + f].map(|p| p.extend(foot.z + 0.7));
                    for i in 0..4 { line(&mut x.overlay, cam, q[i], q[(i + 1) % 4], w, [0.95, 0.2, 0.15, 0.95]) }
                }
                for (post, foot, h) in &p.posts {
                    let up = *foot + DVec3::Z * 1.05;
                    line(&mut x.overlay, cam, *foot, *foot + DVec3::Z * 3.0, w, [0.95, 0.95, 0.95, 0.95]);
                    if post.reach > 0 {
                        let r = roads::right(*h) * post.reach as f64 * if post.right { 0.5 } else { -0.5 };
                        line(&mut x.overlay, cam, up, up + r.extend(0.0), w * 1.4, [0.95, 0.2, 0.15, 0.95]);
                    }
                }
            }
            Some(Err(_)) => {
                if let Some(c) = self.cursor { disc(&mut x.overlay, cam, c, w * 3.0, [1.0, 0.3, 0.3, 0.9]) }
            }
            None => {
                if let Some(c) = self.level.squeeze { disc(&mut x.overlay, cam, c.extend(self.cursor.map_or(0.0, |c| c.z) + 0.2), w * 5.0, [0.35, 0.9, 0.45, 0.95]) }
            }
        }
    }
}
