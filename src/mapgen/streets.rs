//! The streets of a zone (or of the whole map): OpenStreetMap's lines, each street measured on
//! the picture from the air, a list of them to look through and put right, and the design
//! made from it. Only what lies in the zone, and never on a street the map has already.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

use glam::DVec2;
use openmapper_roadnet as rn;
use rn::section::{Median, Surface};
use serde::{Deserialize, Serialize};

use super::osm::OsmData;
use super::sight::{self, Paved, Seen};
use crate::geo::Georef;
use crate::zone::plan::Zone;

/// What is looked for.
#[derive(Clone)]
pub struct Request {
    /// The rectangle on the map; None: all of `clip`.
    pub zone: Option<Zone>,
    pub clip: (DVec2, DVec2),
    pub place: Georef,
    pub left_hand: bool,
    /// The middles of the streets the map has: none is made over them.
    pub have: Vec<Vec<DVec2>>,
    /// Accesses and lanes (`highway=service`) too.
    pub service: bool,
}

impl Request {
    pub fn holds(&self, p: DVec2) -> bool {
        p.cmpge(self.clip.0).all() && p.cmple(self.clip.1).all() && self.zone.is_none_or(|z| z.holds(p))
    }

    /// The box of latitudes and longitudes round it (south, west, north, east).
    pub fn lat_lon_box(&self) -> [f64; 4] {
        let z = self.zone.unwrap_or(Zone { at: self.clip.0, along: DVec2::X, size: self.clip.1 - self.clip.0 });
        z.lat_lon_box(&self.place)
    }
}

/// The streets' lines and what each of them shows.
#[derive(Clone, Default)]
pub struct Found {
    pub ways: Vec<rn::Way>,
    pub points: Vec<rn::Point>,
    pub clip: (DVec2, DVec2),
    pub left_hand: bool,
    pub region: rn::Region,
    /// What was seen of a way, by its id.
    pub seen: HashMap<i64, Seen>,
    /// How far the picture lies off OpenStreetMap: the streets are moved by it.
    pub shift: DVec2,
    /// Where new streets meet those the map has: joined there after they are laid.
    pub joins: Vec<DVec2>,
    /// Where the zone's edge cuts a street.
    pub cuts: Vec<DVec2>,
    /// Streets left out: the map has them.
    pub already: usize,
}

/// What a person set for a street in the list.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Edit {
    pub ways: Vec<i64>,
    pub off: bool,
    pub width: Option<f64>,
    pub lanes: Option<(u8, u8)>,
    pub paved: Option<Paving>,
    pub boulevard: Option<f64>,
    pub walk: Option<f64>,
    pub tiles: Option<Tiles>,
}

/// What a roadway can be paved with, in the list.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Paving {
    Asphalt,
    NewAsphalt,
    Concrete,
    Cobbles,
    Earth,
}

impl Paving {
    pub const ALL: [Paving; 5] = [Paving::Asphalt, Paving::NewAsphalt, Paving::Concrete, Paving::Cobbles, Paving::Earth];

    fn tag(self) -> &'static str {
        match self {
            Paving::Asphalt | Paving::NewAsphalt => "asphalt",
            Paving::Concrete => "concrete:plates",
            Paving::Cobbles => "sett",
            Paving::Earth => "dirt",
        }
    }

    fn of(s: Surface) -> Paving {
        match s {
            Surface::Asphalt => Paving::NewAsphalt,
            Surface::Concrete | Surface::ConcreteSlabs => Paving::Concrete,
            Surface::Sett | Surface::PavingStones => Paving::Cobbles,
            Surface::Dirt | Surface::Gravel | Surface::Grass => Paving::Earth,
            Surface::AsphaltWorn => Paving::Asphalt,
        }
    }
}

/// What a footway can be paved with, in the list.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Tiles {
    /// Each house its own.
    Mixed,
    Cement,
    Slabs,
    Earth,
}

impl Tiles {
    pub const ALL: [Tiles; 4] = [Tiles::Mixed, Tiles::Cement, Tiles::Slabs, Tiles::Earth];

    fn tag(self) -> &'static str {
        match self {
            Tiles::Mixed => "paving_stones",
            Tiles::Cement => "concrete",
            Tiles::Slabs => "concrete:plates",
            Tiles::Earth => "dirt",
        }
    }

    fn of(s: Surface) -> Tiles {
        match s {
            Surface::Concrete => Tiles::Cement,
            Surface::ConcreteSlabs => Tiles::Slabs,
            Surface::Dirt | Surface::Gravel | Surface::Grass => Tiles::Earth,
            _ => Tiles::Mixed,
        }
    }
}

/// Where a street's width comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum From {
    /// Seen on the picture from the air.
    Picture,
    /// OpenStreetMap says it.
    Map,
    /// What such a street usually is.
    Usual,
    /// Set by hand.
    Hand,
}

/// A street as the list shows it.
#[derive(Clone, Debug)]
pub struct Row {
    pub key: String,
    pub name: String,
    pub kind: rn::topo::Kind,
    pub ways: Vec<i64>,
    pub length: f64,
    /// Kerb to kerb (of each half where a boulevard drawn as two lines parts them).
    pub width: f64,
    pub lanes: (u8, u8),
    pub two_lines: bool,
    pub paved: Paving,
    pub boulevard: f64,
    pub walk: f64,
    pub tiles: Tiles,
    pub from: From,
}

/// Only the streets, and what makes corners of them.
pub fn query(b: [f64; 4]) -> String {
    let bb = format!("({:.6},{:.6},{:.6},{:.6})", b[0], b[1], b[2], b[3]);
    format!("[out:json][timeout:90];(way[\"highway\"]{bb};node[\"highway\"~\"^(traffic_signals|crossing|mini_roundabout|stop|give_way)$\"]{bb};);out geom;")
}

/// How far a point lies from the nearest line running its way (within 30°).
fn beside(have: &Grid, p: DVec2, way: DVec2) -> f64 {
    let c = Grid::cell(p);
    let mut best = f64::MAX;
    for dx in -1..=1 {
        for dy in -1..=1 {
            for (a, b) in have.0.get(&(c.0 + dx, c.1 + dy)).into_iter().flatten() {
                let d = *b - *a;
                let l = d.length();
                if l < 1e-6 || (d / l).dot(way).abs() < 0.866 {
                    continue;
                }
                let t = ((p - *a).dot(d) / (l * l)).clamp(0.0, 1.0);
                best = best.min((*a + d * t - p).length());
            }
        }
    }
    best
}

/// The pieces of lines by the place they lie at.
struct Grid(HashMap<(i32, i32), Vec<(DVec2, DVec2)>>);

impl Grid {
    const SIDE: f64 = 16.0;
    fn cell(p: DVec2) -> (i32, i32) {
        ((p.x / Self::SIDE).floor() as i32, (p.y / Self::SIDE).floor() as i32)
    }
    fn new(lines: &[Vec<DVec2>]) -> Grid {
        let mut m: HashMap<(i32, i32), Vec<(DVec2, DVec2)>> = HashMap::new();
        for l in lines {
            for w in l.windows(2) {
                let n = ((w[1] - w[0]).length() / (Self::SIDE * 0.5)).ceil().max(1.0) as usize;
                let cells: HashSet<_> = (0..=n).map(|k| Self::cell(w[0].lerp(w[1], k as f64 / n as f64))).collect();
                for c in cells {
                    m.entry(c).or_default().push((w[0], w[1]));
                }
            }
        }
        Grid(m)
    }
}

/// A way's line cut to the zone and off the streets the map has: the parts left, each with its
/// nodes (a new one where it is cut), and where it was cut.
struct Parts {
    kept: Vec<(Vec<i64>, Vec<DVec2>)>,
    edge: Vec<DVec2>,
    met: Vec<DVec2>,
    covered: bool,
}

fn parts(nodes: &[i64], pts: &[DVec2], holds: &dyn Fn(DVec2) -> bool, have: Option<&Grid>, next: &mut i64) -> Parts {
    // the line's points and more between them, two metres apart, each with its node if it is one
    let mut line: Vec<(DVec2, Option<i64>, DVec2)> = Vec::new();
    for (i, w) in pts.windows(2).enumerate() {
        let d = w[1] - w[0];
        let n = (d.length() / 2.0).ceil().max(1.0) as usize;
        for k in 0..n {
            line.push((w[0] + d * (k as f64 / n as f64), (k == 0).then(|| nodes[i]), d.normalize_or_zero()));
        }
    }
    if let (Some(p), Some(n)) = (pts.last(), nodes.last()) {
        let d = line.last().map(|l| l.2).unwrap_or(DVec2::X);
        line.push((*p, Some(*n), d));
    }
    let mut taken: Vec<bool> = line.iter().map(|(p, _, d)| have.is_some_and(|g| beside(g, *p, *d) < 6.5)).collect();
    // (a street crossed is no street run along: less than fifteen metres of it do not count;
    // nor is the little left between two of the map's streets a street)
    let runs = |t: &mut Vec<bool>, of: bool, least: usize, inner: bool| {
        let mut i = 0;
        while i < t.len() {
            let j = (i..t.len()).find(|&k| t[k] != t[i]).unwrap_or(t.len());
            if t[i] == of && j - i < least && !(inner && (i == 0 || j == t.len())) && !(i == 0 && j == t.len()) {
                t[i..j].fill(!of);
            }
            i = j;
        }
    };
    runs(&mut taken, true, 8, false);
    runs(&mut taken, false, 9, false);
    let covered = taken.iter().any(|t| *t);
    let ok: Vec<bool> = line.iter().zip(&taken).map(|(l, t)| !t && holds(l.0)).collect();
    let mut out = Parts { kept: Vec::new(), edge: Vec::new(), met: Vec::new(), covered };
    let mut i = 0;
    while i < line.len() {
        if !ok[i] {
            i += 1;
            continue;
        }
        let j = (i..line.len()).find(|&k| !ok[k]).unwrap_or(line.len());
        let (mut n, mut p) = (Vec::new(), Vec::new());
        for (k, l) in line[i..j].iter().enumerate() {
            let cut = (k == 0 && i > 0) || (k + 1 == j - i && j < line.len());
            match l.1 {
                Some(id) => {
                    n.push(id);
                    p.push(l.0);
                }
                None if cut => {
                    *next -= 1;
                    n.push(*next);
                    p.push(l.0);
                }
                None => {}
            }
        }
        for (at, past) in [(i, i.checked_sub(1)), (j - 1, (j < line.len()).then_some(j))] {
            if let Some(past) = past {
                if taken[past] { out.met.push(line[at].0) } else { out.edge.push(line[at].0) }
            }
        }
        if p.len() >= 2 && p.windows(2).map(|w| (w[1] - w[0]).length()).sum::<f64>() > 6.0 {
            out.kept.push((n, p));
        }
        i = j;
    }
    out
}

/// The streets of the request in OpenStreetMap's data.
pub fn from_osm(req: &Request, osm: &OsmData) -> Found {
    let ev = super::Evidence { osm: osm.clone(), georef: req.place.clone(), clip: req.clip, lidar: None };
    let opt = super::Options { paths: false, service_roads: req.service, left_hand: req.left_hand, ..Default::default() };
    let all = super::roads::input(&ev, &opt);
    let mut f = Found { points: all.points.into_iter().filter(|p| req.holds(p.at)).collect(), clip: req.clip, left_hand: req.left_hand, region: all.region, ..Default::default() };
    let grid = (!req.have.is_empty()).then(|| Grid::new(&req.have));
    let mut next = -1_000_000i64;
    let mut gone: HashMap<i64, DVec2> = HashMap::new();
    let mut kept: HashSet<i64> = HashSet::new();
    for w in all.ways {
        let road = w.tags.get("highway").is_some_and(|h| !matches!(h.as_str(), "footway" | "path" | "cycleway" | "steps" | "pedestrian" | "bridleway" | "corridor" | "proposed" | "construction" | "platform"));
        if !road {
            continue;
        }
        let p = parts(&w.nodes, &w.pts, &|p| req.holds(p), grid.as_ref(), &mut next);
        if p.covered {
            f.already += 1;
            let left: HashSet<i64> = p.kept.iter().flat_map(|k| k.0.iter().copied()).collect();
            gone.extend(w.nodes.iter().zip(&w.pts).filter(|(n, _)| !left.contains(n)).map(|(n, p)| (*n, *p)));
        }
        f.joins.extend(p.met);
        f.cuts.extend(p.edge);
        for (k, (nodes, pts)) in p.kept.into_iter().enumerate() {
            kept.extend(nodes.iter().copied());
            // (its id tells its parts apart, and the way they are of)
            f.ways.push(rn::Way { id: w.id + k as i64 * PART, nodes, pts, tags: w.tags.clone() });
        }
    }
    // (a new street that crosses or runs into one the map has)
    f.joins.extend(gone.iter().filter(|(n, p)| kept.contains(n) && req.holds(**p)).map(|(_, p)| *p));
    // the ones OSM does not join but that cross on the map: a new street over an old one
    if let Some(g) = &grid {
        for w in &f.ways {
            for s in w.pts.windows(2) {
                let (c0, c1) = (Grid::cell(s[0].min(s[1])), Grid::cell(s[0].max(s[1])));
                for x in c0.0..=c1.0 {
                    for y in c0.1..=c1.1 {
                        for (a, b) in g.0.get(&(x, y)).into_iter().flatten() {
                            let (d, e) = (s[1] - s[0], *b - *a);
                            let k = d.perp_dot(e);
                            if k.abs() < 1e-9 {
                                continue;
                            }
                            let (t, u) = ((*a - s[0]).perp_dot(e) / k, (*a - s[0]).perp_dot(d) / k);
                            if (0.0..=1.0).contains(&t) && (0.0..=1.0).contains(&u) {
                                f.joins.push(s[0] + d * t);
                            }
                        }
                    }
                }
            }
        }
    }
    let mut once: Vec<DVec2> = Vec::new();
    for p in std::mem::take(&mut f.joins) {
        if !once.iter().any(|q| (*q - p).length() < 9.0) {
            once.push(p);
        }
    }
    f.joins = once;
    f
}

/// What a part's id is its way's id more by.
const PART: i64 = 1 << 44;

/// The widths a roadway of a kind can have: (one way, or one half; both ways).
fn widths(kind: &str, two_way: bool) -> (f64, f64) {
    match (kind.trim_end_matches("_link"), two_way) {
        ("motorway" | "trunk" | "primary", true) => (7.5, 30.0),
        ("motorway" | "trunk" | "primary", false) => (5.5, 17.0),
        ("secondary", true) => (7.0, 24.0),
        ("secondary", false) => (5.0, 15.0),
        ("tertiary", _) => (5.5, 16.0),
        ("service", _) => (3.0, 8.0),
        _ => (4.6, 12.5),
    }
}

/// Every street looked at on the picture: what it shows goes into `f.seen`, and the shift
/// between the map and the picture is taken up.
pub fn look(f: &mut Found, colour: &dyn Fn(DVec2) -> Option<[u8; 3]>, done: &dyn Fn(usize) -> bool) {
    let mut off = Vec::new();
    for (i, w) in f.ways.iter().enumerate() {
        if !done(i) {
            return;
        }
        let tag = |k: &str| w.tags.get(k).map(String::as_str).unwrap_or("");
        if !matches!(tag("tunnel"), "" | "no") || !matches!(tag("junction"), "") {
            continue;
        }
        let two_way = !matches!(tag("oneway"), "yes" | "1" | "-1" | "true");
        let (lo, hi) = widths(tag("highway"), two_way);
        let Some(s) = sight::see(&w.pts, lo, hi, two_way, colour) else { continue };
        if let (Some(a), Some(b)) = (w.pts.first(), w.pts.last()) {
            if (*b - *a).length() > s.length * 0.9 {
                off.push(((*b - *a).normalize_or_zero(), s.offset, s.length));
            }
        }
        f.seen.insert(w.id, s);
    }
    // (streets both ways and enough of them, or there is no telling)
    if off.len() >= 4 {
        let t = sight::shift(&off);
        if (0.6..7.0).contains(&t.length()) {
            f.shift = t;
        }
    }
}

/// What the ways of one street show, all together.
fn of_street(f: &Found, ways: &[i64]) -> Option<Seen> {
    let mut v: Vec<Seen> = ways.iter().filter_map(|w| f.seen.get(w)).copied().collect();
    let total: f64 = v.iter().map(|s| s.length).sum();
    let mid = |v: &mut Vec<Seen>, by: &dyn Fn(&Seen) -> f64| {
        v.sort_by(|a, b| by(a).total_cmp(&by(b)));
        let mut acc = 0.0;
        v.iter().find(|s| { acc += s.length; acc >= total * 0.5 }).copied()
    };
    let width = mid(&mut v, &|s| s.width)?;
    let with: f64 = v.iter().filter(|s| s.boulevard.is_some()).map(|s| s.length).sum();
    let boulevard = if with > total * 0.6 { mid(&mut v, &|s| s.boulevard.unwrap_or(0.0)).and_then(|s| s.boulevard) } else { None };
    let mut votes = [(Paved::Asphalt, 0.0), (Paved::Concrete, 0.0), (Paved::Earth, 0.0)];
    for s in &v {
        if let Some(x) = votes.iter_mut().find(|x| x.0 == s.paved) {
            x.1 += s.length;
        }
    }
    let best = votes.iter().max_by(|a, b| a.1.total_cmp(&b.1)).unwrap();
    let paved = if best.1 > total * 0.55 { best.0 } else { Paved::Unknown };
    Some(Seen { boulevard, paved, length: total, ..width })
}

fn key_of(w: &rn::Way) -> String {
    match w.tags.get("name").map(|n| n.trim()).filter(|n| !n.is_empty()) {
        Some(n) => format!("{n}|{}", w.tags.get("highway").map(|h| h.trim_end_matches("_link")).unwrap_or("")),
        None => format!("#{}", w.id),
    }
}

/// The input for the designer: each street's tags with what was seen of it and what was set by
/// hand.
fn input(f: &Found, edits: &BTreeMap<String, Edit>, seed: u64) -> rn::Input {
    let mut by_key: BTreeMap<String, Vec<i64>> = BTreeMap::new();
    for w in &f.ways {
        by_key.entry(key_of(w)).or_default().push(w.id);
    }
    let seen: HashMap<i64, Seen> = by_key.values().filter_map(|ids| of_street(f, ids).map(|s| (ids, s))).flat_map(|(ids, s)| ids.iter().map(move |i| (*i, s))).collect();
    let hand: HashMap<i64, &Edit> = edits.values().flat_map(|e| e.ways.iter().map(move |w| (*w, e))).collect();
    let mut ways = Vec::new();
    for w in &f.ways {
        let e = hand.get(&w.id).copied();
        if e.is_some_and(|e| e.off) {
            continue;
        }
        let mut w = w.clone();
        for p in &mut w.pts {
            *p += f.shift;
        }
        let known = w.tags.get("surface").cloned().unwrap_or_default();
        let mut set = |k: &str, v: String| { w.tags.insert(k.into(), v); };
        if let Some(s) = seen.get(&w.id) {
            set("width", format!("{:.1}", s.width));
            if let Some(b) = s.boulevard {
                set("oa:median", format!("{b:.1}"));
            }
            // (what it is paved with: the map's word where it has one that says it)
            if matches!(known.as_str(), "" | "paved" | "asphalt" | "unpaved") {
                match s.paved {
                    Paved::Concrete if known != "unpaved" => set("surface", "concrete:plates".into()),
                    Paved::Earth if known != "asphalt" => set("surface", "dirt".into()),
                    _ => {}
                }
            }
        }
        if let Some(e) = e {
            if let Some(v) = e.width {
                set("width", format!("{v:.1}"));
            }
            if let Some(p) = e.paved {
                set("surface", p.tag().into());
                if p == Paving::NewAsphalt {
                    set("oa:new", "yes".into());
                }
            }
            if let Some(b) = e.boulevard {
                set("oa:median", format!("{b:.1}"));
            }
            if let Some(v) = e.walk {
                set("sidewalk", if v > 0.0 { "both".into() } else { "no".into() });
                set("sidewalk:both:width", format!("{v:.2}"));
            }
            if let Some(t) = e.tiles {
                set("oa:walk", t.tag().into());
            }
            if let Some((a, b)) = e.lanes {
                set("lanes", (a + b).to_string());
                if b > 0 {
                    set("lanes:forward", a.to_string());
                    set("lanes:backward", b.to_string());
                }
            }
        }
        ways.push(w);
    }
    let points = f.points.iter().map(|p| rn::Point { at: p.at + f.shift, ..p.clone() }).collect();
    let grow = DVec2::splat(8.0);
    rn::Input { ways, points, clip: rn::geom::Bbox { min: f.clip.0 - grow, max: f.clip.1 + grow }, left_hand: f.left_hand, region: f.region, seed }
}

/// The design, and the list of its streets, the longest first.
pub fn design(f: &Found, edits: &BTreeMap<String, Edit>, seed: u64) -> (rn::Design, Vec<Row>) {
    let input = input(f, edits, seed);
    let mut d = rn::design(&input, &rn::Options { paths: false, props: false });
    // (cut at the zone's edge a street goes on: it gets no rounded end there; nor where it
    // runs into a street of the map)
    let open: Vec<DVec2> = f.cuts.iter().chain(&f.joins).map(|p| *p + f.shift).collect();
    for s in &mut d.streets {
        let ends = [s.segs.first().map(|g| g.start), s.segs.last().map(|g| rn::geom::chain_points(std::slice::from_ref(g), 1000.0).last().copied().unwrap_or(g.start))];
        for (k, p) in ends.into_iter().enumerate() {
            if s.ends[k] == rn::junction::EndAt::DeadEnd && p.is_some_and(|p| open.iter().any(|q| (*q - p).length() < 7.0)) {
                s.ends[k] = rn::junction::EndAt::MapEdge;
            }
        }
    }
    let tags: HashMap<i64, &rn::Way> = f.ways.iter().map(|w| (w.id, w)).collect();
    let mut rows: BTreeMap<String, (Row, f64)> = BTreeMap::new();
    for s in d.streets.iter() {
        let (st, sec) = (&d.net.streets[s.street], &s.section);
        let Some(first) = st.ways.iter().find_map(|w| tags.get(w)) else { continue };
        if st.ring.is_some() {
            continue;
        }
        let key = key_of(first);
        let length: f64 = s.segs.iter().map(|g| g.length).sum();
        let two_lines = st.divided.is_some() && !st.oneway;
        let lanes = if two_lines { sec.lanes_fwd.max(sec.lanes_back) } else { sec.lanes_fwd + sec.lanes_back } as f64;
        let sh = if two_lines { sec.sides[0].shoulder.max(sec.sides[1].shoulder) + 0.0 } else { sec.sides[0].shoulder + sec.sides[1].shoulder };
        let e = edits.get(&key);
        let from = match () {
            _ if e.is_some_and(|e| e.width.is_some()) => From::Hand,
            _ if st.ways.iter().any(|w| f.seen.contains_key(w)) => From::Picture,
            _ if first.tags.contains_key("width") => From::Map,
            _ => From::Usual,
        };
        let side = if sec.sides[1].sidewalk > sec.sides[0].sidewalk { &sec.sides[1] } else { &sec.sides[0] };
        let row = Row {
            key: key.clone(),
            name: st.name.trim().to_string(),
            kind: st.kind,
            ways: Vec::new(),
            length: 0.0,
            width: lanes * sec.lane_width + sh,
            lanes: (sec.lanes_fwd, sec.lanes_back),
            two_lines,
            paved: Paving::of(sec.surface),
            boulevard: if matches!(sec.median, Median::Grass | Median::Kerbed) { sec.median_width } else { 0.0 },
            walk: side.sidewalk,
            tiles: Tiles::of(side.sidewalk_surface),
            from,
        };
        let r = rows.entry(key).or_insert_with(|| (row.clone(), 0.0));
        // (a street of several pieces is shown as its longest)
        if length > r.1 {
            let (ways, total) = (std::mem::take(&mut r.0.ways), r.0.length);
            *r = (row, length);
            (r.0.ways, r.0.length) = (ways, total);
        }
        r.0.length += length;
    }
    for w in &f.ways {
        if let Some(r) = rows.get_mut(&key_of(w)) {
            r.0.ways.push(w.id);
        }
    }
    let mut rows: Vec<Row> = rows.into_values().map(|r| r.0).collect();
    rows.sort_by(|a, b| b.kind.rank().cmp(&a.kind.rank()).then(b.length.total_cmp(&a.length)));
    (d, rows)
}

#[derive(Default)]
pub struct Progress {
    pub stop: AtomicBool,
    /// 0 the map, 1 the pictures, 2 the design; and how many of a hundred of it.
    pub step: AtomicU32,
    pub percent: AtomicU32,
}

/// Look the request up: the map's data, the picture from the air (`source` and the way its
/// tiles are fetched), every street seen on it.
pub fn find(req: &Request, picture: Option<&(crate::geo::sources::Source, crate::geo::sources::GeoPrefs)>, p: &Progress) -> Result<(Found, Option<String>), String> {
    let stopped = || p.stop.load(Ordering::Relaxed);
    let text = crate::geo::fetch::overpass(&query(req.lat_lon_box())).map_err(|e| e.to_string())?;
    let osm = super::osm::parse_json(&text)?;
    let mut f = from_osm(req, &osm);
    let mut note = None;
    if let (Some((src, prefs)), false) = (picture, stopped()) {
        p.step.store(1, Ordering::Relaxed);
        if let Err(e) = from_air(&mut f, &req.place, src, prefs, p) {
            note = Some(e);
        }
    }
    if stopped() {
        return Err(String::new());
    }
    p.step.store(2, Ordering::Relaxed);
    Ok((f, note))
}

/// How many tiles of the picture are held at once at most.
const TILES: usize = 1500;

fn from_air(f: &mut Found, place: &Georef, src: &crate::geo::sources::Source, prefs: &crate::geo::sources::GeoPrefs, p: &Progress) -> Result<(), String> {
    use crate::geo::fetch::{self, Tile};
    let mid = (f.clip.0 + f.clip.1) * 0.5;
    let lat = place.lat_lon(mid).0;
    // (about a quarter of a metre a pixel: finer says no more)
    let mut z = (12..=src.max_zoom).find(|z| src.metres_per_pixel(lat, *z) <= 0.3).unwrap_or(src.max_zoom);
    let cell = |z: u8, w: DVec2| {
        let m = place.merc(w) * (1u64 << z) as f64;
        (m.x.floor() as u32, m.y.floor() as u32)
    };
    let needed = |z: u8| -> Vec<(u32, u32)> {
        let mut t: HashSet<(u32, u32)> = HashSet::new();
        for w in &f.ways {
            for s in w.pts.windows(2) {
                let d = s[1] - s[0];
                let n = (d.length() / 15.0).ceil().max(1.0) as usize;
                let r = DVec2::new(d.y, -d.x).normalize_or_zero();
                for k in 0..=n {
                    for x in [-20.0, 0.0, 20.0] {
                        t.insert(cell(z, s[0] + d * (k as f64 / n as f64) + r * x));
                    }
                }
            }
        }
        let mut v: Vec<_> = t.into_iter().collect();
        v.sort_unstable();
        v
    };
    let mut want = needed(z);
    while want.len() > TILES && z > 17 {
        z -= 1;
        want = needed(z);
    }
    want.truncate(TILES);
    let mut got: HashMap<(u32, u32), image::RgbImage> = HashMap::new();
    let mut error = String::new();
    // (where the source has nothing so fine, a step coarser)
    while got.len() * 2 < want.len().max(1) {
        if p.stop.load(Ordering::Relaxed) {
            return Ok(());
        }
        let held: std::sync::Mutex<HashMap<(u32, u32), image::RgbImage>> = Default::default();
        let bad: std::sync::Mutex<String> = Default::default();
        let next = std::sync::atomic::AtomicUsize::new(0);
        std::thread::scope(|s| {
            for _ in 0..6 {
                s.spawn(|| loop {
                    let i = next.fetch_add(1, Ordering::Relaxed);
                    let Some(&(x, y)) = want.get(i).filter(|_| !p.stop.load(Ordering::Relaxed)) else { return };
                    match fetch::tile(src, prefs, z, x, y) {
                        Ok(Tile::Data(b)) => {
                            if let Ok(img) = image::load_from_memory(&b) {
                                held.lock().unwrap_or_else(|e| e.into_inner()).insert((x, y), img.to_rgb8());
                            }
                        }
                        Ok(_) => {}
                        Err(e) => *bad.lock().unwrap_or_else(|e| e.into_inner()) = e.to_string(),
                    }
                    p.percent.store((i * 90 / want.len().max(1)) as u32, Ordering::Relaxed);
                });
            }
        });
        got = held.into_inner().unwrap_or_else(|e| e.into_inner());
        error = bad.into_inner().unwrap_or_else(|e| e.into_inner());
        if z <= 17 || !error.is_empty() || got.len() * 2 >= want.len() {
            break;
        }
        z -= 1;
        want = needed(z);
        want.truncate(TILES);
    }
    if got.is_empty() {
        return Err(if error.is_empty() { "-".into() } else { error });
    }
    let colour = |w: DVec2| {
        let m = place.merc(w) * (1u64 << z) as f64;
        let img = got.get(&(m.x.floor() as u32, m.y.floor() as u32))?;
        let (px, py) = ((m.x.fract() * img.width() as f64) as u32, (m.y.fract() * img.height() as f64) as u32);
        Some(img.get_pixel(px.min(img.width() - 1), py.min(img.height() - 1)).0)
    };
    let n = f.ways.len().max(1);
    let done = |i: usize| {
        p.percent.store(90 + (i * 10 / n) as u32, Ordering::Relaxed);
        !p.stop.load(Ordering::Relaxed)
    };
    look(f, &colour, &done);
    Ok(())
}

#[cfg(test)]
#[path = "streets_tests.rs"]
mod tests;
