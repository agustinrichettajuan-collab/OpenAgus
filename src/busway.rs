//! A bus corridor down the middle of an avenue ("Metrobus"): a road type with two lanes for
//! buses alone where its median (or its centre line) was and kerbs between them and the cars,
//! and the same with room for a station's platforms. They are road types of their own in the
//! content folder, made from the avenue's; the first line of each says of which, so the avenue
//! can be had back. The bus lanes' path numbers are in the file's name (`Avenida_bw6-7.sli`): a
//! junction tells them from the cars' by it.
//!
//! The room comes out of the roadway, not the footways: the corridor lies in the median and, where
//! that is too narrow, in the avenue's inner lanes; the cars keep the others, a little narrower.
//! A station takes no lane at all: its platforms are thin and the lanes shift round them. The
//! kerb moves out only where the lanes would get too narrow to drive.

use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::install::Roots;
use crate::lane_count::Textures;
use crate::sli::{El, Height, Path as LanePath, Pnt, Profile, Sli, Texture};
use crate::surfaces;

/// How the corridor is made.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Look {
    /// A bus lane's width, and the kerb's between it and the cars (m).
    pub lane: f64,
    pub kerb: f64,
    /// `BUS` painted on the lanes.
    pub marks: bool,
    /// The footways stay where they are (else the cars keep their lanes and the road grows).
    pub keep: bool,
}

impl Default for Look {
    fn default() -> Look {
        Look { lane: 3.2, kerb: 0.4, marks: true, keep: true }
    }
}

/// How high the kerbs stand over the roadway (m).
pub const KERB_HIGH: f64 = 0.15;

/// What stretch of the corridor a type is for.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Part {
    Whole,
    /// A station: how wide the platforms' islands are left of the bus lanes, right of them (as
    /// the type is drawn) and between them (m; 0: none there), and whether the stop has a lane
    /// of its own beside the one buses pass on.
    Station { left: f64, right: f64, middle: f64, pass: bool },
    /// No corridor: a stretch of an ordinary road whose outer lane, right or left as the type is
    /// drawn, is footway, for a stop there.
    Bulge { right: bool },
}

/// What is written in the first line of such a type.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Made {
    pub of: String,
    pub look: Look,
    pub part: Part,
    /// Left-hand traffic (where the corridor lies on a one-way road).
    pub left_hand: bool,
}

const TAG: &str = "openMapper busway: ";

/// Where the corridor's parts lie across the type, from left to right.
#[derive(Debug, Clone, PartialEq)]
pub struct Frame {
    /// The kerb or island left of the bus lanes (from, to), the one right of them (none: no cars
    /// there), and the one between them.
    pub left: Option<(f64, f64)>,
    pub right: Option<(f64, f64)>,
    pub middle: Option<(f64, f64)>,
    /// The lanes buses pass on: middle, way (0 along the type, 1 against).
    pub lanes: Vec<(f64, i32)>,
    /// The roadway's height there.
    pub road: f64,
    /// The road's outer kerbs, left and right, and where they were on the avenue.
    pub kerbs: [f64; 2],
    pub were: [f64; 2],
    /// Where the median was (from, to), on the avenue.
    pub strip: (f64, f64),
    /// The numbers its paths had on the avenue (the bus lanes come after them).
    pub ids: Vec<usize>,
}

/// The path numbers of the bus lanes of a road type, from its name.
pub fn bus_lanes(rel: &str) -> Vec<usize> {
    let stem = rel.rsplit(['\\', '/']).next().unwrap_or(rel);
    let Some(at) = stem.to_ascii_lowercase().rfind("_bw") else { return Vec::new() };
    let nums: String = stem[at + 3..].chars().take_while(|c| c.is_ascii_digit() || *c == '-').collect();
    nums.split('-').filter_map(|n| n.parse().ok()).collect()
}

/// Whether the type is of a corridor.
pub fn is_busway(rel: &str) -> bool {
    rel.rsplit(['\\', '/']).next().unwrap_or(rel).to_ascii_lowercase().contains("_bw")
}

/// A road's rules as it gets another type: those of the bus lanes it had go, and those it has
/// now are for buses alone.
pub fn renew_rules(old: &str, new: &str, rules: &mut Vec<omsi_map::MapRule>) {
    let had = bus_lanes(old);
    rules.retain(|r| !had.iter().any(|h| *h as i32 == r.path_index));
    for i in bus_lanes(new) {
        rules.extend(crate::road_rules::buses_only(i as i32));
    }
}

/// Bus lanes on the map open to cars closed to them again: a bit of road laid anew where a
/// junction was has no rules. The step that is open keeps those tiles.
pub fn mend_rules(doc: &mut crate::doc::Document, history: &mut crate::history::History) {
    let open = |s: &omsi_map::MapSpline| !s.deleted && bus_lanes(&s.file).iter().any(|b| !s.rules.iter().any(|r| r.path_index == *b as i32 && r.kind.eq_ignore_ascii_case("no_cars")));
    let keys: Vec<crate::doc::TileKey> = doc.tiles.iter().filter(|(_, t)| t.tile.splines.iter().any(open)).map(|(k, _)| *k).collect();
    for k in keys {
        history.touch_tile(doc, k);
        let Some(t) = doc.tiles.get_mut(&k) else { continue };
        for s in t.tile.splines.iter_mut().filter(|s| open(s)) {
            let file = s.file.clone();
            renew_rules(&file, &file, &mut s.rules);
        }
        t.touch_content();
    }
}

/// What a type of a corridor was made from.
pub fn made(roots: &Roots, rel: &str) -> Option<Made> {
    if !is_busway(rel) {
        return None;
    }
    let p = [&roots.content, &roots.omsi].iter().map(|r| omsi_cfg::resolve_path(r, rel)).find(|p| p.is_file())?;
    let text = omsi_cfg::vfs::read_text(&p).ok()?;
    serde_json::from_str(text.lines().next()?.trim().strip_prefix(TAG)?).ok()
}

const EPS: f64 = 1e-6;

/// The height of the lowest strip at `x`.
pub(crate) fn road_at(s: &Sli, x: f64) -> Option<f64> {
    s.profiles.iter().flat_map(|p| p.pts.windows(2)).filter_map(|w| {
        let (a, b) = (w[0].x, w[1].x);
        ((a - b).abs() > EPS && a.min(b) - EPS <= x && x <= a.max(b) + EPS).then(|| w[0].h + (w[1].h - w[0].h) * (x - a) / (b - a))
    }).min_by(f64::total_cmp)
}

/// Where the corridor goes in: what lies left of the first is kept, and right of the second;
/// the way of the lanes beside it on each side.
pub(crate) fn middle(s: &Sli, left_hand: bool) -> Result<(f64, f64, Option<i32>, Option<i32>), String> {
    use crate::i18n::tr;
    let mut cars: Vec<(f64, f64, i32)> = s.paths.iter().filter(|p| p.kind == 0).map(|p| (p.x, p.width, p.dir)).collect();
    cars.sort_by(|a, b| a.0.total_cmp(&b.0));
    if cars.is_empty() || cars.iter().any(|c| c.2 > 1) {
        return Err(tr("A bus corridor goes on a road with lanes for each way of its own", "Автобусный коридор делают на дороге с отдельными полосами для каждого направления").into());
    }
    let half = |i: usize| -> f64 {
        let gap = [i.checked_sub(1), Some(i + 1)].into_iter().flatten().filter_map(|j| cars.get(j)).filter(|c| c.2 == cars[i].2).map(|c| (c.0 - cars[i].0).abs()).filter(|d| (2.4..=4.2).contains(d)).fold(f64::MAX, f64::min);
        (if gap < f64::MAX { gap } else { (cars[i].1 / 0.9).clamp(2.7, 4.0) }) / 2.0
    };
    let turns: Vec<usize> = (0..cars.len() - 1).filter(|i| cars[*i].2 != cars[i + 1].2).collect();
    match turns[..] {
        [i] => {
            let (l, r) = (cars[i], cars[i + 1]);
            let (a, b) = if r.0 - l.0 < 4.7 { ((l.0 + r.0) / 2.0, (l.0 + r.0) / 2.0) } else { (l.0 + half(i), r.0 - half(i + 1)) };
            if s.paths.iter().any(|p| p.kind == 2 && p.x > a - 1.0 && p.x < b + 1.0) {
                return Err(tr("There is a track in the middle of this road", "Посередине этой дороги проходит путь").into());
            }
            Ok((a, b.max(a), Some(l.2), Some(r.2)))
        }
        // (a one-way road is one half of a dual one: the corridor lies on the side of the other)
        [] => {
            let left = (cars[0].2 == 0) != left_hand;
            let n = cars.len() - 1;
            if left { let a = cars[0].0 - half(0); Ok((a, a, None, Some(cars[0].2))) } else { let a = cars[n].0 + half(n); Ok((a, a, Some(cars[n].2), None)) }
        }
        _ => Err(tr("A bus corridor goes on a road with lanes for each way of its own", "Автобусный коридор делают на дороге с отдельными полосами для каждого направления").into()),
    }
}

/// The strips, grounds and holes of `s` between `lo` and `hi` moved by `by`, put into `out`
/// (its textures are the same), and its paths there with their numbers.
pub(crate) fn keep(s: &Sli, lo: f64, hi: f64, by: f64, out: &mut Sli) -> Vec<(usize, LanePath)> {
    for p in &s.profiles {
        let mut runs: Vec<Vec<Pnt>> = Vec::new();
        for w in p.pts.windows(2) {
            let (a, b) = (w[0], w[1]);
            // (an upright face on the cut itself belongs to what is taken out)
            let on = |x: f64| x >= lo - EPS && x <= hi + EPS;
            let part = if (a.x - b.x).abs() < EPS {
                (a.x > lo + 1e-3 && a.x < hi - 1e-3).then_some((a, b))
            } else {
                let at = |x: f64| { let t = (x - a.x) / (b.x - a.x); let m = |p: f64, q: f64| p + (q - p) * t; Pnt { x, h: m(a.h, b.h), u: m(a.u, b.u), v: m(a.v, b.v) } };
                let (x0, x1) = (a.x.min(b.x).max(lo), a.x.max(b.x).min(hi));
                (x1 - x0 > 1e-3).then(|| {
                    let e = |q: Pnt| if on(q.x) { q } else { at(q.x.clamp(lo, hi)) };
                    (e(a), e(b))
                })
            };
            let Some((a, b)) = part else { continue };
            let (a, b) = (Pnt { x: a.x + by, ..a }, Pnt { x: b.x + by, ..b });
            match runs.last_mut() {
                Some(r) if r.last().is_some_and(|q| (q.x - a.x).abs() < EPS && (q.h - a.h).abs() < EPS && (q.u - a.u).abs() < EPS) => r.push(b),
                _ => runs.push(vec![a, b]),
            }
        }
        out.profiles.extend(runs.into_iter().map(|pts| El::new(Profile { tex: p.tex, pts })));
    }
    for h in &s.heights {
        let (x0, x1) = (h.x0.min(h.x1).max(lo), h.x0.max(h.x1).min(hi));
        if x1 - x0 > 1e-3 {
            let at = |x: f64| h.h0 + (h.h1 - h.h0) * (x - h.x0) / (h.x1 - h.x0);
            out.heights.push(El::new(Height { x0: x0 + by, x1: x1 + by, h0: at(x0), h1: at(x1) }));
        }
    }
    for hole in &s.holes {
        if hole.pts.iter().all(|q| q[0] >= lo - EPS && q[0] <= hi + EPS) {
            let mut h = hole.v.clone();
            h.pts.iter_mut().for_each(|q| q[0] += by);
            out.holes.push(El::new(h));
        }
    }
    s.paths.iter().enumerate().filter(|(_, p)| p.x > lo && p.x < hi).map(|(i, p)| (i, LanePath { x: p.x + by, ..p.v.clone() })).collect()
}

/// The number of a texture in the type, put there if it is not.
pub(crate) fn tex(s: &mut Sli, name: &str, alpha: Option<i32>) -> usize {
    s.textures.iter().position(|t| t.name().eq_ignore_ascii_case(name)).unwrap_or_else(|| {
        s.textures.push(El::new(Texture { alpha, ..Texture::new(name) }));
        s.textures.len() - 1
    })
}

/// How long the bus lanes' picture and the lettering's are along the road (m).
const SLAB: f64 = 8.0;
const WORDS: f64 = 48.0;

impl Sli {
    /// The same file with nothing drawn, driven on or levelled yet.
    pub(crate) fn emptied(&self) -> Sli {
        let mut s = self.clone();
        s.profiles.clear();
        s.paths.clear();
        s.heights.clear();
        s.rails.clear();
        s.holes.clear();
        s
    }
}

/// A kerb's strips between `x0` and `x1`, over the roadway at `h`.
fn kerb(s: &mut Sli, x0: f64, x1: f64, h: f64) {
    let t = tex(s, "om_kerb.png", None);
    let mut at = 0.0;
    let mut last: Option<(f64, f64)> = None;
    let v = 1.0 / 2.0;
    let pts = [(x0, h - 0.02), (x0, h + KERB_HIGH), (x1, h + KERB_HIGH), (x1, h - 0.02)].map(|(x, z)| {
        if let Some((a, b)) = last { at += (x - a).hypot(z - b) }
        last = Some((x, z));
        Pnt { x, h: z, u: at / 0.5, v }
    });
    s.profiles.push(El::new(Profile { tex: t, pts: pts.to_vec() }));
    s.heights.push(El::new(Height { x0, x1, h0: h, h1: h }));
}

/// A bus lane between `x0` and `x1`: `inner` the side the other one lies on (-1 left, 1 right),
/// (`lines`: see [`Lines`]).
fn lane(s: &mut Sli, x0: f64, x1: f64, h: f64, dir: i32, inner: f64, lines: Lines, look: &Look) {
    let t = tex(s, match lines { Lines::Both => "om_busway.png", Lines::Pass => "om_busway_pass.png", Lines::Stop => "om_busway_stop.png" }, None);
    // (the picture has its inner line at u = 1; along the road it reads the way the buses go)
    let (u0, u1) = if inner > 0.0 { (0.0, 1.0) } else { (1.0, 0.0) };
    let v = 1.0 / SLAB;
    s.profiles.push(El::new(Profile { tex: t, pts: vec![Pnt { x: x0, h, u: u0, v }, Pnt { x: x1, h, u: u1, v }] }));
    if look.marks {
        let t = tex(s, "om_bus_words.png", Some(2));
        let (c, w) = ((x0 + x1) / 2.0, 0.8);
        let (u0, u1, v) = if dir == 0 { (0.0, 1.0, 1.0 / WORDS) } else { (1.0, 0.0, -1.0 / WORDS) };
        s.profiles.push(El::new(Profile { tex: t, pts: vec![Pnt { x: c - w, h: h + 0.012, u: u0, v }, Pnt { x: c + w, h: h + 0.012, u: u1, v }] }));
    }
    s.heights.push(El::new(Height { x0, x1, h0: h, h1: h }));
}

/// A kerb, or an island as high as one with paving on it, over the roadway at `h`.
fn island(s: &mut Sli, x0: f64, x1: f64, h: f64) {
    if x1 - x0 < 0.8 {
        return kerb(s, x0, x1, h);
    }
    let stone = 0.15;
    kerb(s, x0, x0 + stone, h);
    kerb(s, x1 - stone, x1, h);
    let t = tex(s, "om_paving.png", None);
    let (a, b, top) = (x0 + stone, x1 - stone, h + KERB_HIGH);
    s.profiles.push(El::new(Profile { tex: t, pts: vec![Pnt { x: a, h: top, u: 0.0, v: 1.0 / 2.4 }, Pnt { x: b, h: top, u: (b - a) / 2.4, v: 1.0 / 2.4 }] }));
    s.heights.push(El::new(Height { x0: a, x1: b, h0: top, h1: top }));
}

/// The narrowest the cars' lanes get beside a corridor, beside one of its stations, and the only
/// one of its way (m).
pub(crate) const LANE_LEAST: f64 = 2.7;
const STATION_LEAST: f64 = 2.6;
/// How far the bus lanes shift away from a platform, at most (m).
const SHIFT: f64 = 1.5;
pub(crate) const LAST_LEAST: f64 = 2.9;

/// The cars' lanes of a half (`sg` 1 right, -1 left, from `b` outward): how many, and how wide.
pub(crate) fn lanes_beside(s: &Sli, sg: f64, b: f64) -> (usize, f64) {
    let mut x: Vec<(f64, f64)> = s.paths.iter().filter(|p| p.kind == 0 && p.x * sg > b).map(|p| (p.x * sg, p.width)).collect();
    x.sort_by(|a, b| a.0.total_cmp(&b.0));
    (x.len(), if x.len() > 1 { (x[x.len() - 1].0 - x[0].0) / (x.len() - 1) as f64 } else { x.first().map_or(3.3, |l| (l.1 / 0.9).clamp(2.8, 4.0)) })
}

/// Whether the corridor takes a lane of the cars on that side: the one it lies in. Never more.
fn takes_lane(s: &Sli, sg: f64, b: f64, e: f64, k: f64, fit: bool) -> bool {
    let (n, lane) = lanes_beside(s, sg, b);
    fit && n > 1 && (k - e) / (k - b).max(0.1) * lane < LANE_LEAST
}

/// The cars' half of `s` on one side (`sg` 1 right, -1 left; places outward from the middle):
/// its roadway from `b` to the kerb at `k` fitted in from `e` on (`fit`: up to the kerb, or as
/// far past it as its lanes need; else as wide as it was), a lane less if `take`, put into
/// `out`; its paths with their numbers, and where the kerb is then.
#[allow(clippy::too_many_arguments)]
fn half(s: &Sli, sg: f64, b: f64, e: f64, k: f64, fit: bool, take: bool, least: f64, out: &mut Sli) -> (Vec<(usize, LanePath)>, f64) {
    let mut t = s.clone();
    let mut ids: Vec<usize> = (0..s.paths.len()).collect();
    let (mut now, mut scale) = (k, 1.0);
    let side = if sg > 0.0 { crate::lane_count::Side::Right } else { crate::lane_count::Side::Left };
    if take && let Ok(m) = crate::lane_count::narrow(&mut t, side) {
        if let Some(g) = m.gone { ids.remove(g); }
        now += m.by;
    }
    if fit {
        let (n, lane) = lanes_beside(&t, sg, b);
        let least = if n > 1 { least } else { LAST_LEAST } / lane;
        scale = ((k - e) / (now - b).max(0.1)).max(least.min(1.0));
    }
    let to = |x: f64| { let x = x * sg; (if x <= now { e + (x - b) * scale } else { e + (now - b) * scale + x - now }) * sg };
    let mut part = t.emptied();
    let paths = if sg > 0.0 { keep(&t, b, 1e6, 0.0, &mut part) } else { keep(&t, -1e6, -b, 0.0, &mut part) };
    // (textures are the same ones, in the same order)
    for mut p in std::mem::take(&mut part.profiles) {
        p.v.pts.iter_mut().for_each(|q| q.x = to(q.x));
        out.profiles.push(p);
    }
    for mut h in std::mem::take(&mut part.heights) {
        (h.v.x0, h.v.x1) = (to(h.x0), to(h.x1));
        out.heights.push(h);
    }
    for mut h in std::mem::take(&mut part.holes) {
        h.v.pts.iter_mut().for_each(|q| q[0] = to(q[0]));
        out.holes.push(h);
    }
    let paths = paths.into_iter().map(|(i, p)| {
        let w = if p.x * sg <= now { scale.min(1.0) } else { 1.0 };
        (ids[i], LanePath { x: to(p.x), width: p.width * w, ..p })
    }).collect();
    (paths, e + (now - b) * scale)
}

/// The type of a stretch of corridor, and where its parts are. The bus lanes' paths come last.
pub fn section(s: &Sli, look: &Look, left_hand: bool, part: Part) -> Result<(Sli, Frame), String> {
    let (a, b, l, r) = middle(s, left_hand)?;
    let (kerb_w, lane_w) = (look.kerb.clamp(0.3, 2.0), look.lane.clamp(3.0, 4.5));
    let (pl, pr, pm, pass) = match part { Part::Whole | Part::Bulge { .. } => (0.0, 0.0, 0.0, false), Part::Station { left, right, middle, pass } => (left, right, middle, pass) };
    // (the outer kerbs)
    let ends = s.paths.iter().filter(|p| p.kind == 0).fold((f64::MAX, f64::MIN), |e, p| (e.0.min(p.x - p.width / 2.0), e.1.max(p.x + p.width / 2.0)));
    let (k0, k1) = crate::bay::roadway(&s.to_text()).map_or(ends, |r| ((r.0 as f64).min(ends.0), (r.1 as f64).max(ends.1)));
    let road = [l.and_then(|_| road_at(s, a - 0.05)), r.and_then(|_| road_at(s, b + 0.05))].into_iter().flatten().fold(f64::MIN, f64::max);
    let road = if road > f64::MIN && road.abs() < 1.0 { road } else { 0.0 };
    // (from the bus lanes outward on each side: a second lane, then the kerb or the island)
    let beside = |island: f64| (if island > 0.0 && pass { lane_w } else { 0.0 }, island.max(kerb_w));
    let (sl, wl) = beside(pl);
    let (sr, wr) = beside(pr);
    // (the bus lanes stay where they are along the whole corridor)
    let (mut lo, mut hi) = match (l, r) {
        (Some(_), Some(_)) => { let c = (a + b) / 2.0; (c - pm / 2.0 - lane_w, c + pm / 2.0 + lane_w) }
        (None, _) => { let x = if look.keep { a } else { a - kerb_w - lane_w }; (x, x + lane_w) }
        _ => { let x = if look.keep { b } else { b + kerb_w + lane_w }; (x - lane_w, x) }
    };
    // (the lane the corridor lies in is the only one it takes: worked out without the stations)
    let base = beside(0.0).1;
    let takes = [
        l.is_some() && takes_lane(s, -1.0, -a, -(lo + pm / 2.0 - base).min(a), -k0, look.keep),
        r.is_some() && takes_lane(s, 1.0, b, (hi - pm / 2.0 + base).max(b), k1, look.keep),
    ];
    // (a platform on one side only: the bus lanes shift a little to the other, so that the cars
    // have as much room on both)
    if look.keep && l.is_some() && r.is_some() && pm == 0.0 && (pl > 0.0) != (pr > 0.0) {
        let n = [lanes_beside(s, -1.0, -a).0 - usize::from(takes[0]), lanes_beside(s, 1.0, b).0 - usize::from(takes[1])];
        let each = (k1 - k0 - sl - wl - sr - wr - 2.0 * lane_w) / (n[0] + n[1]) as f64;
        let by = k0 + each * n[0] as f64 + wl + sl - lo;
        let by = if pr > 0.0 { by.clamp(-SHIFT, 0.0) } else { by.clamp(0.0, SHIFT) };
        (lo, hi) = (lo + by, hi + by);
    }
    let least = if part == Part::Whole { LANE_LEAST } else { STATION_LEAST };
    // (a green strip wider than that leaves its room to the kerbs)
    let el = if l.is_some() { (lo - sl - wl).min(a) } else { lo };
    let er = if r.is_some() { (hi + sr + wr).max(b) } else { hi };
    let mut out = s.emptied();
    let (mut paths, kl) = if l.is_some() { half(s, -1.0, -a, -el, -k0, look.keep, takes[0], least, &mut out) } else { (keep(s, -1e6, a, lo - a, &mut out), -(k0 + lo - a)) };
    let mut f = Frame { left: l.map(|_| (el, lo - sl)), right: r.map(|_| (hi + sr, er)), middle: (pm > 0.0).then_some(((lo + hi) / 2.0 - pm / 2.0, (lo + hi) / 2.0 + pm / 2.0)), lanes: Vec::new(), road, kerbs: [-kl, 0.0], were: [k0, k1], strip: (a, b), ids: Vec::new() };
    let mut stops: Vec<(f64, i32)> = Vec::new();
    if let (Some(d), true) = (l, sl > 0.0) {
        lane(&mut out, lo - sl, lo, road, d, 1.0, Lines::Stop, look);
        stops.push((lo - sl / 2.0, d));
    }
    if let Some(d) = l {
        lane(&mut out, lo, lo + lane_w, road, d, 1.0, if sl > 0.0 { Lines::Pass } else { Lines::Both }, look);
        f.lanes.push((lo + lane_w / 2.0, d));
    }
    if let Some((x0, x1)) = f.middle { island(&mut out, x0, x1, road) }
    if let Some(d) = r {
        lane(&mut out, hi - lane_w, hi, road, d, -1.0, if sr > 0.0 { Lines::Pass } else { Lines::Both }, look);
        f.lanes.push((hi - lane_w / 2.0, d));
    }
    if let (Some(d), true) = (r, sr > 0.0) {
        lane(&mut out, hi, hi + sr, road, d, -1.0, Lines::Stop, look);
        stops.push((hi + sr / 2.0, d));
    }
    for (x0, x1) in [f.left, f.right].into_iter().flatten() { island(&mut out, x0, x1, road) }
    let (more, kr) = if r.is_some() { half(s, 1.0, b, er, k1, look.keep, takes[1], least, &mut out) } else { (keep(s, b, 1e6, hi - b, &mut out), k1 + hi - b) };
    f.kerbs[1] = kr;
    paths.extend(more);
    paths.sort_by_key(|p| p.0);
    f.ids = paths.iter().map(|p| p.0).collect();
    out.paths = paths.into_iter().map(|p| El::new(p.1)).collect();
    for (x, dir) in f.lanes.iter().chain(&stops) {
        out.paths.push(El::new(LanePath { kind: 0, x: *x, h: road, width: 3.0, dir: *dir, extra: None }));
    }
    Ok((out, f))
}

/// The road with its outer lane on one side given to the footway, and where that lies.
fn bulge(s: &Sli, right: bool) -> Result<(Sli, Frame), String> {
    use crate::i18n::tr;
    let sg = if right { 1.0 } else { -1.0 };
    let ends = s.paths.iter().filter(|p| p.kind == 0).fold((f64::MAX, f64::MIN), |e, p| (e.0.min(p.x - p.width / 2.0), e.1.max(p.x + p.width / 2.0)));
    let (k0, k1) = crate::bay::roadway(&s.to_text()).map_or(ends, |r| ((r.0 as f64).min(ends.0), (r.1 as f64).max(ends.1)));
    let k = if right { k1 } else { -k0 };
    let mut t = s.clone();
    let m = crate::lane_count::narrow(&mut t, if right { crate::lane_count::Side::Right } else { crate::lane_count::Side::Left }).map_err(|_| tr("That side of the road has only one lane: put the stop on the footway or in a bay", "That side of the road has only one lane: put the stop on the footway or in a bay").to_string())?;
    let mut ids: Vec<usize> = (0..s.paths.len()).collect();
    if let Some(g) = m.gone { ids.remove(g); }
    // (what lay past the kerb goes back to where it was, the footway carried in to the new kerb)
    let now = k + m.by;
    let mut out = t.emptied();
    let (inner, outer) = if right { ((-1e6, now), (now, 1e6)) } else { ((-now, 1e6), (-1e6, -now)) };
    let mut paths = keep(&t, inner.0, inner.1, 0.0, &mut out);
    paths.extend(keep(&t, outer.0, outer.1, -m.by * sg, &mut out));
    paths.sort_by_key(|p| p.0);
    let road = road_at(&t, (now - 0.3) * sg).filter(|h| h.abs() < 1.0).unwrap_or(0.0);
    let zone = if right { (now, k) } else { (-k, -now) };
    island(&mut out, zone.0, zone.1, road);
    let dir = s.paths.iter().filter(|p| p.kind == 0).max_by(|a, b| (a.x * sg).total_cmp(&(b.x * sg))).map_or(0, |p| p.dir);
    let f = Frame { left: (!right).then_some(zone), right: right.then_some(zone), middle: None, lanes: vec![((now - 1.7) * sg, dir)], road, kerbs: [k0, k1], were: [k0, k1], strip: (0.0, 0.0), ids: paths.iter().map(|p| ids[p.0]).collect() };
    out.paths = paths.into_iter().map(|p| El::new(p.1)).collect();
    Ok((out, f))
}

/// The avenue itself as a type with nothing changed, for its rules and kerbs.
pub fn plain(rel: &str, f: &Frame) -> Type {
    Type { rel: rel.to_string(), frame: Frame { kerbs: f.were, ids: (0..64).collect(), ..f.clone() } }
}

/// A type of a corridor as it is written: its name, and where its parts are.
#[derive(Debug, Clone)]
pub struct Type {
    pub rel: String,
    pub frame: Frame,
}

impl Type {
    /// A road's rules, by the path numbers of `from` (none: the avenue itself), as this type has
    /// them; `renew_rules` adds the bus lanes'.
    pub fn rules(&self, all: &[omsi_map::MapRule], from: Option<&Frame>) -> Vec<omsi_map::MapRule> {
        all.iter().filter_map(|r| {
            let n = match from { Some(f) => *f.ids.get(r.path_index as usize)?, None => r.path_index as usize };
            Some(omsi_map::MapRule { path_index: self.frame.ids.iter().position(|i| *i == n)? as i32, ..r.clone() })
        }).collect()
    }
}

/// The avenue `of` with a corridor (a stretch of it), written the first time.
pub fn make(roots: &Roots, of: &str, look: &Look, left_hand: bool, part: Part) -> anyhow::Result<Type> {
    let from = [&roots.content, &roots.omsi].iter().map(|r| omsi_cfg::resolve_path(r, of)).find(|p| p.is_file()).ok_or_else(|| anyhow::anyhow!("{of} is not installed"))?;
    let s = Sli::from_bytes(&std::fs::read(&from)?);
    let (p, frame) = match part { Part::Bulge { right } => bulge(&s, right), _ => section(&s, look, left_hand, part) }.map_err(|e| anyhow::anyhow!(e))?;
    let buses: Vec<String> = (frame.ids.len()..p.paths.len()).map(|i| i.to_string()).collect();
    let dir = roots.content.join("Splines").join("openMapper").join("Busway");
    let tex_dir = dir.join("texture");
    std::fs::create_dir_all(&tex_dir)?;
    let textures = Textures::of(roots, &from);
    for t in &s.textures {
        textures.bring(t.name(), &tex_dir);
    }
    pictures(&tex_dir)?;
    let stem = crate::editable::safe_name(&Path::new(&of.replace('\\', "/")).file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| "road".into()));
    let word = match part {
        Part::Whole => String::new(),
        Part::Bulge { right } => format!("_station_{}", if right { "r" } else { "l" }),
        Part::Station { left, right, middle, pass } => format!("_station_{}_{}_{}{}", (left * 10.0).round(), (middle * 10.0).round(), (right * 10.0).round(), if pass { "p" } else { "" }),
    };
    let made = Made { of: of.to_string(), look: *look, part, left_hand };
    let mut text = p.to_text().replace("\r\n", "\n");
    // (its name in the lists)
    let mut lines: Vec<String> = text.lines().map(str::to_string).collect();
    if let Some(i) = lines.iter().position(|l| l.trim().eq_ignore_ascii_case("[friendlyname]")).filter(|i| i + 1 < lines.len()) {
        lines[i + 1] = format!("{}{}", lines[i + 1].trim(), if buses.is_empty() { "" } else { " + Bus" });
    } else {
        lines.splice(0..0, ["[friendlyname]".to_string(), format!("{stem} + Bus"), String::new()]);
    }
    text = format!("{TAG}{}\n\n{}\n", serde_json::to_string(&made)?, lines.join("\n"));
    let bytes = omsi_cfg::encode_text(&text.replace('\n', "\r\n"));
    for n in 0..60u8 {
        let more = if n == 0 { String::new() } else { format!("_v{n}") };
        let name = format!("{stem}{word}{more}_bw{}", buses.join("-"));
        let path = dir.join(format!("{name}.sli"));
        let rel = format!("Splines\\openMapper\\Busway\\{name}.sli");
        match std::fs::read(&path) {
            Ok(b) if b == bytes => return Ok(Type { rel, frame }),
            Ok(_) => continue,
            Err(_) => {
                crate::hot::own_change();
                crate::doc::safe::write_atomic(&path, &bytes)?;
                return Ok(Type { rel, frame });
            }
        }
    }
    anyhow::bail!("too many road types called {stem}")
}

// ------------------------------------------------------------------------------ the pictures

/// The lines of a bus lane's picture: at the kerb and in the middle, left over for a second
/// lane, or that lane's own.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Lines {
    Both,
    Pass,
    Stop,
}

fn pictures(dir: &Path) -> anyhow::Result<()> {
    surfaces::keep(dir, "om_kerb.png", || surfaces::kerbstone(12))?;
    surfaces::keep(dir, "om_busway.png", || slab(Lines::Both))?;
    surfaces::keep(dir, "om_busway_pass.png", || slab(Lines::Pass))?;
    surfaces::keep(dir, "om_busway_stop.png", || slab(Lines::Stop))?;
    surfaces::keep(dir, "om_paving.png", || surfaces::paving(11))?;
    surfaces::keep(dir, "om_bus_words.png", words)?;
    Ok(())
}

/// A lane's concrete, 8 m of it: joints across every 4 m, a yellow line at its inner edge
/// (u = 1), a white one at its outer one (dashed where another lane lies there).
fn slab(lines: Lines) -> image::RgbaImage {
    surfaces::paint(512, 1024, |u, v| {
        let base = surfaces::concrete_at(u, v, 41).map(|c| c * 0.86);
        let (x, y) = (u * 3.4, v * 8.0);
        let joint = (y.rem_euclid(4.0) - 0.02).abs() < 0.012;
        let wheel = 1.0 - 0.10 * [0.85f32, 2.55].iter().map(|c| (-((x - c) / 0.35).powi(2)).exp()).sum::<f32>();
        let mut c = base.map(|v| v * wheel * if joint { 0.55 } else { 1.0 });
        let wear = 0.80 + 0.18 * surfaces::cloud(u, v, 6, 3, 43);
        if (0.10..0.22).contains(&x) && (lines != Lines::Pass || y.rem_euclid(4.0) < 2.0) {
            c = surfaces::mix(c, [0.90, 0.90, 0.88], wear);
        }
        if lines != Lines::Stop && (3.18..3.30).contains(&x) {
            c = surfaces::mix(c, [0.93, 0.72, 0.10], wear);
        }
        (c, 1.0)
    })
}

/// The lettering on a lane: `SOLO BUS` once in 48 m, drawn out long as it is read from a seat.
fn words() -> image::RgbaImage {
    use ab_glyph::{Font as _, ScaleFont as _};
    let (w, h) = (256u32, 2048u32);
    let mut img = image::RgbaImage::from_pixel(w, h, image::Rgba([236, 236, 230, 0]));
    let f = crate::stop_model::face();
    // (1.6 m across, 48 m along: a letter 2.6 m long; read from the top down, as a page is)
    for (word, at) in [("BUS", 6.0f32), ("SOLO", 10.0)] {
        let long = 2.6 / WORDS as f32 * h as f32;
        // (drawn in a square first, stretched to fit across)
        let px = 160.0;
        let s = f.as_scaled(px);
        let adv: f32 = word.chars().map(|c| s.h_advance(f.glyph_id(c))).sum();
        let (cap, mut x) = (px * 0.60, 0.0);
        let mut mask = image::GrayImage::new(adv.ceil() as u32 + 4, cap.ceil() as u32 + 4);
        for c in word.chars() {
            let g = f.glyph_id(c);
            if let Some(o) = f.outline_glyph(g.with_scale_and_position(px, ab_glyph::point(x + 2.0, cap + 1.0))) {
                let b = o.px_bounds();
                o.draw(|dx, dy, v| {
                    let (px, py) = (b.min.x as i32 + dx as i32, b.min.y as i32 + dy as i32);
                    if px >= 0 && py >= 0 && (px as u32) < mask.width() && (py as u32) < mask.height() {
                        let old = mask.get_pixel(px as u32, py as u32).0[0];
                        mask.put_pixel(px as u32, py as u32, image::Luma([old.max((v * 255.0) as u8)]));
                    }
                });
            }
            x += s.h_advance(g);
        }
        let m = image::imageops::resize(&mask, (w as f32 * 0.94) as u32, long as u32, image::imageops::FilterType::Triangle);
        // (v grows along the road: a letter's top is the farther end)
        let y0 = at / WORDS as f32 * h as f32;
        for (mx, my, p) in m.enumerate_pixels() {
            let y = y0 + long - 1.0 - my as f32;
            let (x, y) = (mx + (w as f32 * 0.03) as u32, y as u32);
            if x < w && y < h {
                let wear = 0.72 + 0.22 * surfaces::cloud(x as f32 / w as f32, y as f32 / h as f32 * 24.0 % 1.0, 6, 3, 47);
                img.put_pixel(x, y, image::Rgba([236, 236, 230, (p.0[0] as f32 * wear) as u8]));
            }
        }
    }
    // (a picture's first row is at its top: v runs down it)
    img
}

#[cfg(test)]
mod tests {
    use super::*;

    fn road(d: &Path, r: &Roots, f: impl Fn(&mut crate::road_maker::RoadSpec)) -> String {
        let tex = |n: &str, c: u8| { let p = d.join(n); image::RgbaImage::from_pixel(8, 8, image::Rgba([c, c, c, 255])).save(&p).unwrap(); p };
        let mut spec = crate::road_maker::RoadSpec { name: "Avenida".into(), roadway_tex: tex("road.png", 80), footway_tex: tex("walk.png", 150), median_tex: tex("grass.png", 110), lanes_fwd: 2, lanes_back: 2, ..Default::default() };
        f(&mut spec);
        spec.write(&r.content).unwrap()
    }

    fn covered(s: &Sli, from: f64, to: f64) {
        let mut x = from + 0.01;
        while x < to {
            assert!(s.profiles.iter().any(|p| p.pts.windows(2).any(|w| (w[0].x - w[1].x).abs() > 1e-6 && w[0].x.min(w[1].x) <= x && x <= w[0].x.max(w[1].x))), "a gap at {x}");
            assert!(s.heights.iter().any(|h| h.x0 <= x && x <= h.x1), "no ground at {x}");
            x += 0.05;
        }
    }

    #[test]
    fn an_avenue_gets_a_corridor_out_of_its_roadway() {
        let d = std::env::temp_dir().join(format!("om-busway-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let r = Roots { omsi: d.join("omsi"), content: d.join("content") };
        std::fs::create_dir_all(&r.content).unwrap();
        std::fs::create_dir_all(&r.omsi).unwrap();
        let read = |rel: &str| Sli::from_bytes(&std::fs::read(omsi_cfg::resolve_path(&r.content, rel)).unwrap());
        let look = Look::default();
        let islands = |a: f64, b: f64, m: f64, pass: bool| Part::Station { left: a, right: b, middle: m, pass };
        // (lanes each way, median) and the cars' lanes left: a station takes none
        for (n, median, cars_left) in [(2, 0.0, 1), (2, 6.0, 2), (3, 0.0, 2), (4, 5.0, 4), (1, 0.0, 1)] {
            let rel = road(&d, &r, |s| { s.name = format!("Av{n}{}", median as i32); (s.lanes_fwd, s.lanes_back) = (n, n); s.median = median; s.median_raised = median > 0.0; });
            let of = read(&rel);
            for part in [Part::Whole, islands(0.0, 2.1, 0.0, false), islands(2.1, 0.0, 0.0, true), islands(2.1, 2.1, 0.0, false), islands(0.0, 0.0, 4.0, false)] {
                let t = make(&r, &rel, &look, false, part).unwrap();
                let s = read(&t.rel);
                let f = &t.frame;
                let buses = bus_lanes(&t.rel);
                let pass = matches!(part, Part::Station { pass: true, .. });
                assert_eq!(buses, (f.ids.len()..s.paths.len()).collect::<Vec<_>>());
                assert_eq!(buses.len(), if pass { 3 } else { 2 });
                let mut l: Vec<(f64, i32, bool)> = s.paths.iter().enumerate().filter(|(_, p)| p.kind == 0).map(|(i, p)| (p.x, p.dir, buses.contains(&i))).collect();
                l.sort_by(|a, b| a.0.total_cmp(&b.0));
                assert!(l.windows(2).all(|w| w[0].1 >= w[1].1 && w[1].0 - w[0].0 > 2.55), "in order, clear of each other: {n} {median} {part:?} {l:?}");
                let cars = |d: i32| l.iter().filter(|l| l.1 == d && !l.2).count();
                assert_eq!((cars(1), cars(0)), (cars_left, cars_left), "{n} {median} {part:?}: {l:?}");
                // the kerbs stay, or go out for lanes too narrow; what lies past them with them
                let out = [f.were[0] - f.kerbs[0], f.kerbs[1] - f.were[1]];
                assert!(out.iter().all(|o| *o > -1e-6), "{n} {median} {part:?}: {out:?}");
                if n >= 2 && part == Part::Whole { assert!(out.iter().all(|o| *o < 1e-6)) }
                // (six lanes with a thin platform: as on the avenue San Martín)
                if n >= 3 && !pass && part != Part::Whole { assert!(out.iter().all(|o| *o < 0.4), "{part:?} {out:?}") }
                let walk = |s: &Sli, sg: f64| s.paths.iter().filter(|p| p.kind == 1).map(|p| p.x * sg).fold(f64::MIN, f64::max);
                assert!((walk(&s, 1.0) - walk(&of, 1.0) - out[1]).abs() < 1e-3 && (walk(&s, -1.0) - walk(&of, -1.0) - out[0]).abs() < 1e-3);
                assert!(!s.profiles.iter().any(|p| s.textures[p.tex].name() == "grass.png"), "the green is gone");
                let (lo, hi) = s.profiles.iter().flat_map(|p| &p.pts).fold((f64::MAX, f64::MIN), |e, p| (e.0.min(p.x), e.1.max(p.x)));
                covered(&s, lo, hi);
                assert_eq!(made(&r, &t.rel).unwrap(), Made { of: rel.clone(), look, part, left_hand: false });
                assert!(omsi_scenery::Spline::load(&omsi_cfg::resolve_path(&r.content, &t.rel)).unwrap().paths.len() == s.paths.len());
                // the bus lanes shift aside by little
                assert!((f.lanes[0].0 + f.lanes[1].0).abs() / 2.0 <= SHIFT + 1e-6);
            }
        }
        // one half of a dual road: on the side of the other one
        let one = road(&d, &r, |s| { s.name = "Mano".into(); s.lanes_back = 0; });
        let t = make(&r, &one, &look, false, Part::Whole).unwrap();
        let s = read(&t.rel);
        let bus = s.paths[bus_lanes(&t.rel)[0]].x;
        assert!(s.paths.iter().filter(|p| p.kind == 0).all(|p| p.x >= bus) && t.frame.left.is_none() && t.frame.road.abs() < 0.15, "{:?}", t.frame);
        assert!(make(&r, &one, &look, true, Part::Whole).unwrap().frame.right.is_none());
        let _ = std::fs::remove_dir_all(d);
    }
}
