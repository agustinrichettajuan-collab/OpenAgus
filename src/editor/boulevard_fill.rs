//! The gap where a road splits in two, filled as the boulevard runs on into it: one island with
//! its kerb round it, from the boulevard's end over the junction's asphalt to between the two
//! roads and on along them, over their inner footways, with grass or whatever the boulevard has.

use super::*;
use crate::boulevard::{self, Look, Top};
use crate::building_gen::poly;
use crate::busway::KERB_HIGH;
use openmapper_mesh::{Face, Mesh, Model, Part};

/// The two roads part at an angle within these (degrees).
const ANGLES: std::ops::RangeInclusive<f64> = 4.0..=95.0;
/// How far the gap goes at most, and how wide it gets, as it is filled by itself (m).
pub const LONG: f64 = 70.0;
pub const LONGS: std::ops::RangeInclusive<f64> = 5.0..=250.0;
const WIDEST: f64 = 60.0;
const STEP: f64 = 2.5;
const FOLDER: &str = "Sceneryobjects\\openMapper\\Boulevards";

/// The outline of such an island (counter-clockwise), each point with the height of its top.
#[derive(Debug, Clone)]
pub(super) struct Gap {
    pub edge: Vec<DVec3>,
    /// The edge from here to the next point is where it ends out along the roads: no kerb there.
    pub open: usize,
    /// Between the ends of the two roads: where its object stands.
    pub origin: DVec3,
    /// Down its middle, with how wide it is there.
    pub spine: Vec<(DVec3, f64)>,
    /// The road that splits, and the two it splits into.
    pub trunk: Option<i64>,
    pub ways: [i64; 2],
    pub plate: i64,
}

/// A road out of a junction: the edge of its roadway along the side the gap is on, out from its
/// end, as high as an island's top is to be there.
struct Way {
    id: i64,
    out: f64,
    edge: Vec<DVec3>,
    top: f64,
}

impl Way {
    fn long(&self) -> f64 {
        self.edge.windows(2).map(|w| (w[1] - w[0]).truncate().length()).sum()
    }

    fn at(&self, s: f64) -> DVec3 {
        let mut left = s;
        for w in self.edge.windows(2) {
            let l = (w[1] - w[0]).truncate().length();
            if left <= l { return w[0] + (w[1] - w[0]) * (left / l.max(1e-9)) }
            left -= l;
        }
        self.edge[self.edge.len() - 1]
    }
}

fn cross(a: DVec2, b: DVec2) -> f64 { a.x * b.y - a.y * b.x }

/// From `a` leaving along `da` to `b` coming in along `db`, both ends in.
fn bend(a: DVec3, da: DVec2, b: DVec3, db: DVec2, n: usize) -> Vec<DVec3> {
    let l = (b - a).truncate().length() * 0.42;
    let (p, q) = (a.truncate() + da * l, b.truncate() - db * l);
    (0..=n).map(|i| {
        let t = i as f64 / n as f64;
        let u = 1.0 - t;
        let c = a.truncate() * (u * u * u) + p * (3.0 * u * u * t) + q * (3.0 * u * t * t) + b.truncate() * (t * t * t);
        c.extend(a.z + (b.z - a.z) * t)
    }).collect()
}

impl Editor {
    /// (the pieces one after another, whichever way each runs: a road's first bit is often laid
    /// the other way round)
    fn way_out(&self, assets: &mut Assets, a: &crate::junction::Arm, left: bool, long: f64) -> Option<Way> {
        let doc = self.doc.as_ref()?;
        let (mut key, mut id, mut at_end) = (a.key, a.id, a.at_end);
        let mut seen = std::collections::HashSet::new();
        let mut edge: Vec<DVec3> = Vec::new();
        let (mut first, mut got) = (None, 0.0);
        while seen.insert(id) && got < long + STEP {
            let Some(s) = doc.spline(key, id) else { break };
            let Some((k0, k1, road, foot)) = edges(assets, &s.file) else { break };
            let c = omsi_geometry::SplineCurve::from_map(s, tile_origin(key));
            // (the roadway's edge on the gap's side: right of the spline's own way, or left)
            let right = left == at_end;
            let type_right = right != s.mirror;
            let (k, walk) = if type_right { (k1, foot[1]) } else { (k0, foot[0]) };
            let top = (road + KERB_HIGH).max(walk.filter(|w| *w < road + 0.5).map_or(f64::MIN, |w| w + 0.025));
            // (a centimetre over the edge: the footway's own kerb face lies behind the new one)
            let lat = k * if s.mirror { -1.0 } else { 1.0 } + if right { -0.012 } else { 0.012 };
            let n = (s.length / STEP).ceil().max(1.0) as usize;
            for i in 0..=n {
                let q = s.length * i as f64 / n as f64;
                let q = if at_end { s.length - q } else { q };
                let p = c.point_at(q);
                let e = (p.truncate() + roads::right(c.heading_at(q)) * lat).extend(p.z + top);
                if edge.last().is_none_or(|l| (*l - e).truncate().length() > 0.05) { edge.push(e) }
            }
            first.get_or_insert((roads::norm_deg(if at_end { c.heading_at(s.length) + 180.0 } else { c.heading_at(0.0) }), top));
            got += s.length;
            // on to the piece that lies at its other end
            let next = if at_end { s.prev_id } else { s.next_id };
            let far = if at_end { c.point_at(0.0) } else { c.end_point() };
            let Some((nk, n)) = doc.find_spline(next) else { break };
            let nc = omsi_geometry::SplineCurve::from_map(n, tile_origin(nk));
            let (d0, d1) = ((nc.point_at(0.0) - far).length(), (nc.end_point() - far).length());
            if d0.min(d1) > 0.6 { break }
            (key, id, at_end) = (nk, n.id, d1 < d0);
        }
        let (out, top) = first.filter(|_| edge.len() > 1)?;
        Some(Way { id: a.id, out, edge, top })
    }

    /// The gaps of the junction `id`, each between two of its roads that part at a sharp angle.
    pub(super) fn gaps_of(&self, assets: &mut Assets, id: i64, long: f64) -> Vec<Gap> {
        let arms = self.arms_of_plate(assets, id);
        if arms.len() < 2 || arms.len() > 8 { return Vec::new() }
        let ways: Vec<Option<(Way, Way)>> = arms.iter().map(|a| Some((self.way_out(assets, a, true, long)?, self.way_out(assets, a, false, long)?))).collect();
        let mut out = Vec::new();
        for (i, r) in ways.iter().enumerate() {
            let Some((r, _)) = r else { continue };
            // (the next road to its left)
            let near = ways.iter().enumerate().filter(|(j, _)| *j != i).filter_map(|(j, w)| w.as_ref().map(|w| (j, roads::norm_deg(r.out - w.1.out)))).min_by(|a, b| a.1.total_cmp(&b.1));
            let Some((j, angle)) = near else { continue };
            if !ANGLES.contains(&angle) { continue }
            let l = &ways[j].as_ref().unwrap().1;
            let mid = roads::norm_deg(r.out - angle / 2.0);
            let trunk = (0..arms.len()).filter(|n| *n != i && *n != j).filter_map(|n| ways[n].as_ref().map(|w| (n, roads::signed_deg(w.0.out + 180.0 - mid).abs()))).filter(|t| t.1 < 55.0).min_by(|a, b| a.1.total_cmp(&b.1)).map(|t| t.0);
            if let Some(g) = self.gap(assets, id, r, l, trunk.map(|n| (&arms[n], &ways[n].as_ref().unwrap().0)), long) { out.push(g) }
        }
        out
    }

    fn gap(&self, assets: &mut Assets, plate: i64, r: &Way, l: &Way, trunk: Option<(&crate::junction::Arm, &Way)>, long: f64) -> Option<Gap> {
        // out along both, as far as they go, are asked to, or are not yet far apart
        let most = r.long().min(l.long()).min(long);
        let n = (most / STEP).floor().max(1.0) as usize;
        let (mut right, mut left) = (Vec::new(), Vec::new());
        for i in 0..=n {
            let s = most * i as f64 / n as f64;
            let (p, q) = (r.at(s), l.at(s));
            let d = (q - p).truncate();
            if i > 1 && d.length() > WIDEST { break }
            // (still over one another there: the island begins further out)
            if cross(roads::dir(r.out), d) < 0.35 { if right.is_empty() { continue } else { break } }
            right.push(p);
            left.push(q);
        }
        if right.len() < 2 { return None }
        let whole = (right[0] - r.at(0.0)).length() < 0.05;
        let (r0, l0) = (right[0], left[0]);
        let origin = (r0 + l0) / 2.0;
        let mut spine: Vec<(DVec3, f64)> = right.iter().zip(&left).map(|(a, b)| ((*a + *b) / 2.0, (*b - *a).truncate().length())).collect();
        // back over the junction's asphalt to the end of the boulevard, or to a point
        let mut nose: Vec<DVec3> = Vec::new();
        if let Some((arm, t)) = trunk.filter(|_| whole) {
            let doc = self.doc.as_ref()?;
            let s = doc.spline(arm.key, arm.id)?;
            let c = omsi_geometry::SplineCurve::from_map(s, tile_origin(arm.key));
            let end = if arm.at_end { c.end_point() } else { c.point_at(0.0) };
            let sli = crate::sli::Sli::from_bytes(&std::fs::read(assets.resolve(&s.file)).ok()?);
            let island = boulevard::island(&sli);
            // (right of the way in to the junction, from its type's x)
            let to = |x: f64| x * if s.mirror { -1.0 } else { 1.0 } * if arm.at_end { 1.0 } else { -1.0 };
            let (a, b) = match island {
                Some(i) => { let (p, q) = (to(i.0), to(i.1)); (p.min(q), p.max(q)) }
                None => { let m = middle_of(&sli).map(&to).unwrap_or(0.0); (m, m) }
            };
            let d = -roads::dir(t.out);
            let side = roads::right(roads::norm_deg(t.out + 180.0));
            // (a hair into the boulevard's own end)
            let at = |x: f64| (end.truncate() + side * x - d * if island.is_some() { 0.04 } else { 0.0 }).extend(end.z + t.top.max(KERB_HIGH));
            let ends = [at(b - 0.01), at(a + 0.01)];
            let far = (origin - end).truncate().length();
            if far > 1.5 && far < 70.0 {
                let n = ((far / 1.5).ceil() as usize).clamp(4, 30);
                let rs = bend(r0, -roads::dir(r.out), ends[0], -d, n);
                let ls = bend(l0, -roads::dir(l.out), ends[1], -d, n);
                let gap = |i: usize| (ls[i] - rs[i]).truncate().length();
                // (without a boulevard it ends in a point where there is no more room for it)
                let last = if island.is_some() { n } else { (1..=n).take_while(|i| gap(*i) > 0.7 && cross((rs[*i] - rs[i - 1]).truncate(), (ls[*i] - rs[*i]).truncate()) < 0.0).last().unwrap_or(0) };
                if last > 0 {
                    // (from the right-hand road's end round to the left-hand one's)
                    let mut v: Vec<DVec3> = ls[1..=last].to_vec();
                    if island.is_none() {
                        let (p, q) = (ls[last], rs[last]);
                        let m = (p + q) / 2.0;
                        let back = ((p - ls[last - 1]) + (q - rs[last - 1])).truncate().normalize_or_zero();
                        let w = (p - q).truncate().length() / 2.0;
                        for a in [0.35f64, 0.75, 1.0] {
                            let (sn, cs) = (a * std::f64::consts::FRAC_PI_2).sin_cos();
                            v.push(m + (p - m) * cs + (back * w * sn).extend(0.0));
                        }
                        for a in [0.75f64, 0.35] {
                            let (sn, cs) = (a * std::f64::consts::FRAC_PI_2).sin_cos();
                            v.push(m + (q - m) * cs + (back * w * sn).extend(0.0));
                        }
                    }
                    v.extend(rs[1..=last].iter().rev());
                    nose = v;
                    for i in 1..=last { spine.push(((rs[i] + ls[i]) / 2.0, gap(i))) }
                }
            }
        }
        // counter-clockwise: out along the right-hand road, back along the left-hand one, round
        // the nose
        let make = |nose: &[DVec3]| {
            let mut e: Vec<DVec3> = right.clone();
            let open = e.len() - 1;
            e.extend(left.iter().rev());
            e.extend(nose);
            // (points on top of one another make no edge)
            let mut v: Vec<DVec3> = Vec::new();
            let mut o = open;
            for (i, p) in e.iter().enumerate() {
                if v.last().is_some_and(|q| (*q - *p).truncate().length() < 0.03) { if i <= open { o -= 1 } continue }
                v.push(*p);
            }
            while v.len() > 3 && (v[0] - v[v.len() - 1]).truncate().length() < 0.03 { v.pop(); }
            (v, o)
        };
        let fine = |v: &[DVec3]| { let r: Vec<DVec2> = v.iter().map(|p| p.truncate()).collect(); r.len() > 3 && poly::area(&r) > 0.8 && poly::simple(&[r]) };
        let (mut edge, mut open) = make(&nose);
        if !fine(&edge) { (edge, open) = make(&[]); }
        if !fine(&edge) { return None }
        Some(Gap { edge, open, origin, spine, trunk: trunk.map(|t| t.0.id), ways: [r.id, l.id], plate })
    }

    /// The gap a place lies in, or beside.
    pub(super) fn gap_at(&self, assets: &mut Assets, c: DVec2, long: f64) -> Option<Gap> {
        let doc = self.doc.as_ref()?;
        let near: Vec<i64> = doc.tiles.iter().flat_map(|(k, t)| t.tile.objects.iter().filter(|o| is_own_junction(&o.file)).map(|o| (o.id, (tile_origin(*k) + DVec2::new(o.pos[0], o.pos[1]) - c).length())).collect::<Vec<_>>()).filter(|o| o.1 < 40.0 + long).map(|o| o.0).collect();
        let off = |g: &Gap| {
            let r: Vec<DVec2> = g.edge.iter().map(|p| p.truncate()).collect();
            if poly::inside(&r, c) { 0.0 } else { (0..r.len()).map(|i| roads::dist_to_segment(c, r[i], r[(i + 1) % r.len()])).fold(f64::MAX, f64::min) }
        };
        near.into_iter().flat_map(|id| self.gaps_of(assets, id, long)).map(|g| (off(&g), g)).filter(|g| g.0 < 9.0).min_by(|a, b| a.0.total_cmp(&b.0)).map(|g| g.1)
    }

    fn fills_near(&self, p: DVec2, reach: f64) -> Vec<(TileKey, i64)> {
        let Some(doc) = self.doc.as_ref() else { return Vec::new() };
        doc.tiles.iter().flat_map(|(k, t)| t.tile.objects.iter().filter(|o| is_fill(&o.file) && (tile_origin(*k) + DVec2::new(o.pos[0], o.pos[1]) - p).length() < reach).map(|o| (*k, o.id)).collect::<Vec<_>>()).collect()
    }

    /// The islands `gaps` laid, in a step of their own; one that was there makes room.
    pub(super) fn fill_gaps(&mut self, assets: &mut Assets, gaps: &[Gap]) -> usize {
        let Some(content) = self.content_dir.clone() else { return 0 };
        if gaps.is_empty() { return 0 }
        let mut look = self.boulevard.look;
        if look.width < 1.0 && look.top == Top::Concrete { look.top = Top::Grass }
        self.history.begin(tr("Gap filled", "Gap filled"));
        let mut n = 0;
        for g in gaps {
            for (k, id) in self.fills_near(g.origin.truncate(), 14.0) {
                let Some(doc) = self.doc.as_mut() else { break };
                self.history.touch_tile(doc, k);
                if let Some(t) = doc.tiles.get_mut(&k) { t.tile.objects.retain(|o| o.id != id); t.touch_content() }
            }
            let rel = match write(&content, g, &look) { Ok(r) => r, Err(e) => { self.error(e.to_string()); continue } };
            let k = tile_of(g.origin.truncate());
            let org = tile_origin(k);
            let Some(doc) = self.doc.as_mut() else { break };
            if !doc.tiles.contains_key(&k) { continue }
            self.history.touch_tile(doc, k);
            self.history.touch_global(doc);
            let id = doc.new_id();
            let t = doc.tiles.get_mut(&k).unwrap();
            t.tile.objects.push(MapObject { file: rel, id, pos: [g.origin.x - org.x, g.origin.y - org.y, g.origin.z], ..Default::default() });
            t.touch_content();
            lower(doc, &mut self.history, g);
            n += 1;
        }
        self.history.commit();
        // (nobody goes round from the one road into the other over the island: each lane leads on
        // into the road on its side, as at a fork)
        for g in gaps {
            if g.trunk.is_none() || self.arms_of_plate(assets, g.plate).len() != 3 { continue }
            let Some(file) = self.doc.as_ref().and_then(|d| d.tiles.values().flat_map(|t| t.tile.objects.iter()).find(|o| o.id == g.plate)).map(|o| o.file.clone()) else { continue };
            let mut o = self.junction_options.get(&g.plate).cloned().unwrap_or_else(|| crate::junction::Options::read(&omsi_cfg::resolve_path(&content, &file)));
            if o.fork || o.lanes.is_some() || !o.turns.is_empty() || o.median.is_some() { continue }
            o.fork = true;
            self.set_junction_options(g.plate, o);
        }
        n
    }

    /// A click with the tool on the gap between two roads.
    pub(super) fn fill_click(&mut self, assets: &mut Assets, lib: &Library, c: DVec2) {
        let Some(g) = self.gap_at(assets, c, self.boulevard.long) else {
            return self.error(tr("Click between two roads that part at a junction", "Click between two roads that part at a junction").to_string());
        };
        if self.fill_gaps(assets, std::slice::from_ref(&g)) > 0 {
            self.toast(tr("Gap filled", "Gap filled"));
            if self.boulevard.trees { self.fill_trees(assets, lib, &g) }
        }
        self.select(None);
    }

    /// The island in the gap a place lies in taken away. Whether there was one.
    pub(super) fn unfill(&mut self, assets: &mut Assets, c: DVec2) -> bool {
        let Some(g) = self.gap_at(assets, c, self.boulevard.long) else { return false };
        let r: Vec<DVec2> = g.edge.iter().map(|p| p.truncate()).collect();
        let there = self.fills_near(g.origin.truncate(), 14.0);
        if there.is_empty() || !poly::inside(&r, c) { return false }
        self.history.begin(tr("Gap opened again", "Gap opened again"));
        for (k, id) in there {
            let Some(doc) = self.doc.as_mut() else { break };
            self.history.touch_tile(doc, k);
            if let Some(t) = doc.tiles.get_mut(&k) { t.tile.objects.retain(|o| o.id != id); t.touch_content() }
        }
        self.history.commit();
        self.toast(tr("Gap opened again", "Gap opened again"));
        true
    }

    /// Where a boulevard just laid on `ids` runs into the splitting of its road into one road
    /// each way, the gap between them is filled by itself.
    pub(super) fn fill_after(&mut self, assets: &mut Assets, lib: &Library, ids: &[i64]) -> usize {
        let mut found = Vec::new();
        for id in self.own_plates() {
            for g in self.gaps_of(assets, id, self.boulevard.long) {
                if !g.trunk.is_some_and(|t| ids.contains(&t)) { continue }
                // (into the junction by the one, out of it by the other)
                let way = |ed: &Editor, assets: &mut Assets, sid: i64| -> Option<bool> {
                    let doc = ed.doc.as_ref()?;
                    let (_, s) = doc.find_spline(sid)?;
                    let arm = ed.arms_of_plate(assets, id).into_iter().find(|a| a.id == sid)?;
                    let m = assets.spline(&s.file)?;
                    let mut dirs = m.def.paths.iter().filter(|p| p.kind == 0).map(|p| p.direction);
                    let d = dirs.next()?;
                    if d > 1 || dirs.any(|e| e != d) { return None }
                    Some((d == 0) == arm.at_end)
                };
                if let (Some(a), Some(b)) = (way(self, assets, g.ways[0]), way(self, assets, g.ways[1])) && a != b { found.push(g) }
            }
        }
        let n = self.fill_gaps(assets, &found);
        if n > 0 {
            self.toast(tr("The gap where the road splits is filled too", "The gap where the road splits is filled too"));
            if self.boulevard.trees { for g in &found { self.fill_trees(assets, lib, g) } }
        }
        n
    }

    fn fill_trees(&mut self, assets: &mut Assets, lib: &Library, g: &Gap) {
        let Some(mix) = self.boulevard_mix(lib) else { return };
        let _ = assets;
        let mut spots: Vec<DVec2> = Vec::new();
        for (p, w) in &g.spine {
            if *w < 2.6 || spots.iter().any(|q| (*q - p.truncate()).length() < self.boulevard.apart.max(3.0)) { continue }
            spots.push(p.truncate());
        }
        self.plant_osm(&spots, &mix);
    }

    /// The gap under the cursor.
    pub(super) fn gap_extras(&self, x: &mut FrameExtras, cam: &crate::camera::Camera, assets: &mut Assets, c: DVec2) {
        let Some(g) = self.gap_at(assets, c, self.boulevard.long) else { return };
        let mut line: Vec<DVec3> = g.edge.iter().map(|p| *p + DVec3::Z * 0.25).collect();
        line.push(line[0]);
        shapes::ribbon(&mut x.overlay, cam, &line, 0.45, [0.36, 0.86, 0.32, 0.95]);
        let ring: Vec<DVec2> = g.edge.iter().map(|p| p.truncate()).collect();
        if let Some(t) = poly::triangulate(&[ring], DVec2::X, &[]) {
            for tri in t.tris {
                x.overlay.extend(tri.map(|i| OverlayPoint { pos: g.edge[i] + DVec3::Z * 0.2, color: [0.36, 0.78, 0.30, 0.38] }));
            }
        }
    }
}

pub fn is_fill(rel: &str) -> bool {
    rel.replace('/', "\\").to_lowercase().starts_with(&format!("{}\\fill_", FOLDER.to_lowercase()))
}

/// A road type's roadway: its edges, its height, and how high the footway beyond each edge is.
fn edges(assets: &mut Assets, rel: &str) -> Option<(f64, f64, f64, [Option<f64>; 2])> {
    let sli = crate::sli::Sli::from_bytes(&std::fs::read(assets.resolve(rel)).ok()?);
    let (k0, k1, road) = crate::bay::roadway(&sli.to_text())?;
    let (k0, k1) = (k0 as f64, k1 as f64);
    let foot = |x: f64| sli.heights.iter().filter(|h| h.x0.min(h.x1) <= x && x <= h.x0.max(h.x1)).map(|h| h.h0.max(h.h1)).max_by(f64::total_cmp);
    Some((k0, k1, road as f64, [foot(k0 - 0.5), foot(k1 + 0.5)]))
}

/// The line between the lanes each way of a road without a boulevard.
fn middle_of(s: &crate::sli::Sli) -> Option<f64> {
    let of = |d: i32| { let v: Vec<f64> = s.paths.iter().filter(|p| p.kind == 0 && p.dir == d).map(|p| p.x).collect(); (!v.is_empty()).then_some(v) };
    let (a, b) = (of(0)?, of(1)?);
    let far = |v: &[f64]| (v.iter().copied().fold(f64::MAX, f64::min), v.iter().copied().fold(f64::MIN, f64::max));
    let (a, b) = (far(&a), far(&b));
    Some(if a.0 > b.1 { (a.0 + b.1) / 2.0 } else { (b.0 + a.1) / 2.0 })
}

/// The ring moved in by `d` at each corner.
fn inset(r: &[DVec2], d: f64) -> Vec<DVec2> {
    let n = r.len();
    (0..n).map(|i| {
        let (a, b, c) = (r[(i + n - 1) % n], r[i], r[(i + 1) % n]);
        let (u, v) = ((b - a).normalize_or_zero(), (c - b).normalize_or_zero());
        // (inwards is left of the way round)
        let (p, q) = (u.perp(), v.perp());
        let m = (p + q).normalize_or_zero();
        let k = m.dot(p).max(0.5);
        b + m * (d / k)
    }).collect()
}

/// Its object written: its relative path.
fn write(content: &std::path::Path, g: &Gap, look: &Look) -> anyhow::Result<String> {
    let o = g.origin;
    let ring: Vec<DVec2> = g.edge.iter().map(|p| p.truncate() - o.truncate()).collect();
    let z: Vec<f64> = g.edge.iter().map(|p| p.z - o.z).collect();
    let n = ring.len();
    let stone = look.border.clamp(0.12, 0.5);
    let inner = inset(&ring, stone);
    let inner = if poly::simple(&[inner.clone()]) && poly::area(&inner) > 0.2 { inner } else { inset(&ring, 0.06) };
    let v3 = |p: DVec2, z: f64| glam::Vec3::new(p.x as f32, p.y as f32, z as f32);
    let v2 = |a: f64, b: f64| glam::Vec2::new(a as f32, b as f32);
    let (kerb, long, wide) = look.kerb_picture();
    let (top, per) = look.top_picture();
    let mut m = Mesh::default();
    let mut far = 0.0;
    for i in 0..n {
        let j = (i + 1) % n;
        let l = (ring[j] - ring[i]).length();
        if i == g.open {
            // (its end out there: the grass runs down to the ground)
            let out = -(ring[j] - ring[i]).normalize_or_zero().perp() * 0.9;
            let p = [v3(ring[i], z[i]), v3(ring[i] + out, z[i] - 0.45), v3(ring[j] + out, z[j] - 0.45), v3(ring[j], z[j]), v3(inner[j], z[j]), v3(inner[i], z[i])];
            let uv = |q: glam::Vec3| glam::Vec2::new((q.x as f64 / per) as f32, (q.y as f64 / per) as f32);
            let ids = p.map(|q| m.add_vertex(q));
            m.faces.push(Face::new(vec![ids[0], ids[1], ids[2], ids[3]], [p[0], p[1], p[2], p[3]].map(uv).to_vec(), 1));
            m.faces.push(Face::new(vec![ids[0], ids[3], ids[4], ids[5]], [p[0], p[3], p[4], p[5]].map(uv).to_vec(), 1));
            continue;
        }
        let (s0, s1) = (far, far + l);
        far = s1;
        let foot = KERB_HIGH + 0.06;
        let p = [v3(ring[i], z[i] - foot), v3(ring[j], z[j] - foot), v3(ring[j], z[j]), v3(ring[i], z[i]), v3(inner[j], z[j]), v3(inner[i], z[i])];
        let ids = p.map(|q| m.add_vertex(q));
        let (u1, u2) = (foot / long, (foot + stone.min(0.30_f64.max(if wide { stone } else { 0.0 }))) / long);
        let (a, b) = (s0 / if wide { 3.0 } else { 2.0 }, s1 / if wide { 3.0 } else { 2.0 });
        m.faces.push(Face::new(vec![ids[0], ids[1], ids[2], ids[3]], vec![v2(0.0, a), v2(0.0, b), v2(u1, b), v2(u1, a)], 0));
        m.faces.push(Face::new(vec![ids[3], ids[2], ids[4], ids[5]], vec![v2(u1, a), v2(u1, b), v2(u2, b), v2(u2, a)], 0));
    }
    let t = poly::triangulate(&[inner.clone()], DVec2::X, &[]).ok_or_else(|| anyhow::anyhow!("no shape"))?;
    let ids: Vec<u32> = inner.iter().zip(&z).map(|(p, z)| m.add_vertex(v3(*p, *z))).collect();
    for tri in &t.tris {
        m.faces.push(Face::new(tri.iter().map(|i| ids[*i]).collect(), tri.iter().map(|i| v2(inner[*i].x / per, inner[*i].y / per)).collect(), 1));
    }
    let skin = |name: &str, tex: &str| openmapper_mesh::Material { name: name.into(), color: [1.0; 4], texture: Some(tex.into()), specular: [0.03; 3], ..Default::default() };
    let src = crate::editable::Source { name: "Boulevard".into(), model: Model { parts: vec![Part::new("Island", m)], materials: vec![skin("Kerb", kerb), skin("Top", top)] }, abs_height: true, extra: "[surface]\n\n[nocollision]\n\n".into(), ..Default::default() };
    let hash = {
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        serde_json::to_string(&src)?.hash(&mut h);
        h.finish()
    };
    let rel = format!("{FOLDER}\\fill_{hash:016x}.sco");
    let path = omsi_cfg::resolve_path(content, &rel);
    let tex = path.with_file_name("texture");
    std::fs::create_dir_all(&tex)?;
    boulevard::pictures(&tex, look)?;
    if !path.is_file() {
        let roots = crate::install::Roots { omsi: content.to_path_buf(), content: content.to_path_buf() };
        crate::editable::save(&roots, &rel, &src)?;
    }
    crate::hot::own_change();
    Ok(rel)
}

/// The ground under it brought down where it would show through.
fn lower(doc: &mut Document, hist: &mut History, g: &Gap) {
    let cell = tile_size() / (TERRAIN_SAMPLES - 1) as f64;
    let n = (TERRAIN_SAMPLES - 1) as i64;
    let r: Vec<DVec2> = g.edge.iter().map(|p| p.truncate()).collect();
    let (lo, hi) = r.iter().fold((DVec2::MAX, DVec2::MIN), |e, p| (e.0.min(*p), e.1.max(*p)));
    let over = cell;
    for gy in ((lo.y - over) / cell).floor() as i64..=((hi.y + over) / cell).ceil() as i64 {
        for gx in ((lo.x - over) / cell).floor() as i64..=((hi.x + over) / cell).ceil() as i64 {
            let p = DVec2::new(gx as f64 * cell, gy as f64 * cell);
            let off = (0..r.len()).map(|i| roads::dist_to_segment(p, r[i], r[(i + 1) % r.len()])).fold(f64::MAX, f64::min);
            if !poly::inside(&r, p) && off > over { continue }
            // (as high as its edge is thereabouts)
            let (mut z, mut w) = (0.0, 0.0);
            for e in &g.edge {
                let k = 1.0 / ((e.truncate() - p).length_squared() + 1.0);
                z += e.z * k;
                w += k;
            }
            let most = (z / w - KERB_HIGH - 0.10) as f32;
            if let Some(h) = world_sample(doc, gx, gy, n) && h > most { set_world_sample(doc, hist, gx, gy, n, most) }
        }
    }
}
