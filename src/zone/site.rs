//! What a building's place is weighed against: the buildings and other tall things the map
//! has there already (whoever put them), its roads with their sidewalks, its junctions. A
//! footprint that something stands on is left out; one that reaches into a street is cut
//! back to the street's line, as the front of a house is.

use std::collections::{HashMap, HashSet};

use glam::{DVec2, DVec3};

use super::align::{Piece, Street};
use crate::assets::{Assets, ObjectModel, SplineModel};
use crate::building_gen::poly;
use crate::doc::{tile_origin, tile_size, Document};

const CELL: f64 = 10.0;
/// A thing standing lower than this is something laid on the ground, not a building.
pub(super) const LOW: f32 = 1.6;
/// How much of a footprint may have something standing on it already.
const TAKEN: f64 = 0.10;
/// The widest sidewalk a road's own profile is believed to have beside its lanes.
const SIDEWALK: f64 = 5.0;

/// Triangles in plan, found by where they are.
#[derive(Default, Clone)]
struct Cover {
    tris: Vec<[DVec2; 3]>,
    cells: HashMap<(i64, i64), Vec<u32>>,
}

fn cell(p: DVec2) -> (i64, i64) {
    ((p.x / CELL).floor() as i64, (p.y / CELL).floor() as i64)
}

impl Cover {
    fn add(&mut self, t: [DVec2; 3]) {
        if (t[1] - t[0]).perp_dot(t[2] - t[0]).abs() < 0.01 {
            return;
        }
        let (a, b) = (cell(t[0].min(t[1]).min(t[2])), cell(t[0].max(t[1]).max(t[2])));
        // (a triangle kilometres long is no building and no street)
        if (b.0 - a.0 + 1) * (b.1 - a.1 + 1) > 4000 {
            return;
        }
        let i = self.tris.len() as u32;
        self.tris.push(t);
        for x in a.0..=b.0 {
            for y in a.1..=b.1 {
                self.cells.entry((x, y)).or_default().push(i);
            }
        }
    }

    fn add_ring(&mut self, rings: &[Vec<DVec2>]) {
        if let Some(t) = poly::triangulate(rings, DVec2::X, &[]) {
            for i in &t.tris {
                self.add(i.map(|k| t.points[k]));
            }
        }
    }

    fn holds(&self, p: DVec2) -> bool {
        self.cells.get(&cell(p)).is_some_and(|v| {
            v.iter().any(|&i| {
                let t = &self.tris[i as usize];
                let s = |a: DVec2, b: DVec2| (b - a).perp_dot(p - a);
                let (a, b, c) = (s(t[0], t[1]), s(t[1], t[2]), s(t[2], t[0]));
                (a >= 0.0 && b >= 0.0 && c >= 0.0) || (a <= 0.0 && b <= 0.0 && c <= 0.0)
            })
        })
    }
}

/// A stretch of road, straight: from, to, how far it is paved left and right of its line.
#[derive(Clone, Copy, Debug)]
struct Stretch {
    a: DVec2,
    b: DVec2,
    left: f64,
    right: f64,
}

impl Stretch {
    /// How far to the right of the line `p` is (negative: left), and how far along (0..1 on it).
    fn frame(&self, p: DVec2) -> (f64, f64) {
        let d = self.b - self.a;
        let l2 = d.length_squared().max(1e-9);
        let l = l2.sqrt();
        (-d.perp_dot(p - self.a) / l, d.dot(p - self.a) / l2)
    }

    fn paved(&self, p: DVec2) -> bool {
        let (off, t) = self.frame(p);
        (-0.001..=1.001).contains(&t) && off > -self.left && off < self.right
    }
}

/// The map round the rectangle, as buildings are put into it.
#[derive(Default, Clone)]
pub struct Site {
    /// What stands there.
    solid: Cover,
    /// Junctions' plates.
    plates: Cover,
    roads: Vec<Stretch>,
    road_cells: HashMap<(i64, i64), Vec<u32>>,
    widest: f64,
}

/// Why a footprint is left out.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Out {
    /// Something stands there.
    Taken,
    /// It stands in a street.
    Road,
}

/// How far a road's profile is paved, left and right: as it is drawn, but no further than a
/// sidewalk from its outermost lane (some road types carry their embankment with them).
fn paved_span(m: &SplineModel) -> Option<(f64, f64)> {
    let (x0, x1, _, standing) = m.surface_span();
    if standing || m.is_ai_path() || m.def.only_editor || (!m.joinable() && m.def.paths.is_empty()) {
        return None;
    }
    let lanes = m.def.paths.iter().map(|p| ((p.start[0] - p.width * 0.5) as f64, (p.start[0] + p.width * 0.5) as f64));
    let (lo, hi) = lanes.fold((f64::MAX, f64::MIN), |a, b| (a.0.min(b.0), a.1.max(b.1)));
    if lo > hi {
        return Some((-x0 as f64, x1 as f64));
    }
    Some((-(x0 as f64).max(lo - SIDEWALK), (x1 as f64).min(hi + SIDEWALK)))
}

pub(super) fn plan_of(pos: DVec3, rot: [f64; 3], p: glam::Vec3) -> DVec3 {
    crate::render::object_matrix(DVec3::ZERO, rot).transform_point3(p).as_dvec3() + pos
}

impl Site {
    /// How many models of the map round a box (world) are still being read, each asked for.
    /// Until there are none the map is not known: a building whose model is not there yet
    /// would get another one on top.
    pub fn unread(doc: &Document, assets: &mut Assets, lo: DVec2, hi: DVec2) -> usize {
        let near = |p: DVec2, r: f64| p.x > lo.x - r && p.y > lo.y - r && p.x < hi.x + r && p.y < hi.y + r;
        let (mut objects, mut splines) = (HashSet::new(), HashSet::new());
        for (k, t) in &doc.tiles {
            let org = tile_origin(*k);
            if near(org + DVec2::splat(tile_size() * 0.5), tile_size() * 1.6) {
                splines.extend(t.tile.splines.iter().filter(|s| !s.deleted).map(|s| s.file.as_str()));
                objects.extend(t.tile.objects.iter().filter(|o| near(org + DVec2::new(o.pos[0], o.pos[1]), 150.0)).map(|o| o.file.as_str()));
            }
        }
        let o = objects.into_iter().filter(|f| assets.object(f).is_none() && !assets.object_failed(f)).count();
        o + splines.into_iter().filter(|f| assets.spline(f).is_none() && !assets.spline_failed(f)).count()
    }

    /// Read the map round a box (world). What is still being read is waited for.
    pub fn read(doc: &Document, assets: &mut Assets, lo: DVec2, hi: DVec2) -> Site {
        Self::read_without(doc, assets, lo, hi, &HashSet::new())
    }

    /// The same as if these objects (by their id) were not there.
    pub fn read_without(doc: &Document, assets: &mut Assets, lo: DVec2, hi: DVec2, left_out: &HashSet<i64>) -> Site {
        let mut s = Site::default();
        let started = std::time::Instant::now();
        while Site::unread(doc, assets, lo, hi) > 0 && started.elapsed().as_secs() < 60 {
            assets.poll();
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        // (a road's start may be a tile away, a hall's origin a hundred metres)
        let near = |p: DVec2, r: f64| p.x > lo.x - r && p.y > lo.y - r && p.x < hi.x + r && p.y < hi.y + r;
        for (k, t) in &doc.tiles {
            let org = tile_origin(*k);
            if !near(org + DVec2::splat(tile_size() * 0.5), tile_size() * 1.6) {
                continue;
            }
            for sp in t.tile.splines.iter().filter(|s| !s.deleted) {
                let Some((left, right)) = assets.spline(&sp.file).as_deref().and_then(paved_span) else { continue };
                let c = omsi_geometry::SplineCurve::from_map(sp, org);
                let n = (sp.length / 4.0).ceil().max(1.0) as usize;
                let pts: Vec<DVec2> = (0..=n).map(|i| c.point_at(sp.length * i as f64 / n as f64).truncate()).collect();
                for w in pts.windows(2).filter(|w| near(w[0], 60.0)) {
                    s.add_road(Stretch { a: w[0], b: w[1], left, right });
                }
            }
            for o in t.tile.objects.iter().filter(|o| !left_out.contains(&o.id)) {
                let at = org + DVec2::new(o.pos[0], o.pos[1]);
                if !near(at, 150.0) {
                    continue;
                }
                if let Some(m) = assets.object(&o.file) {
                    s.add_object(&m, crate::editor::is_own_junction(&o.file), at, o.rot);
                }
            }
        }
        s
    }

    fn add_road(&mut self, r: Stretch) {
        self.widest = self.widest.max(r.left).max(r.right);
        let i = self.roads.len() as u32;
        self.roads.push(r);
        let mut seen = HashSet::new();
        for t in 0..=2 {
            let c = cell(r.a.lerp(r.b, t as f64 * 0.5));
            if seen.insert(c) {
                self.road_cells.entry(c).or_default().push(i);
            }
        }
    }

    fn add_object(&mut self, m: &ObjectModel, junction: bool, at: DVec2, rot: [f64; 3]) {
        if m.is_tree || m.technical {
            return;
        }
        let pos = at.extend(0.0);
        let plate = junction || (m.surface && m.paths.iter().any(|p| p.kind == 0));
        let tall = m.hi.z - m.lo.z.max(0.0) >= LOW && !m.surface;
        if !plate && !tall {
            return;
        }
        let into = if plate { &mut self.plates } else { &mut self.solid };
        let before = into.tris.len();
        for part in &m.parts {
            for t in part.mesh.indices.chunks_exact(3) {
                let v = [0, 1, 2].map(|i| part.mesh.positions[t[i] as usize]);
                // (a building's roofs and floors above the ground; its base plate or a garden
                // that comes with it is no building)
                if !plate && v.iter().all(|p| p.z < LOW) {
                    continue;
                }
                into.add(v.map(|p| plan_of(pos, rot, p).truncate()));
            }
        }
        // (walls with no roof, as many a backdrop is: the ground they stand round)
        let (w, d) = ((m.hi.x - m.lo.x) as f64, (m.hi.y - m.lo.y) as f64);
        if !plate && into.tris.len() == before && w.min(d) > 1.0 && w * d >= 9.0 {
            let c = [(m.lo.x, m.lo.y), (m.hi.x, m.lo.y), (m.hi.x, m.hi.y), (m.lo.x, m.hi.y)].map(|p| plan_of(pos, rot, glam::Vec3::new(p.0, p.1, 0.0)).truncate());
            into.add([c[0], c[1], c[2]]);
            into.add([c[0], c[2], c[3]]);
        }
    }

    /// A building put there now: the next ones keep clear of it.
    pub fn add_building(&mut self, rings: &[Vec<DVec2>]) {
        self.solid.add_ring(rings);
    }

    pub fn has_roads(&self) -> bool {
        !self.roads.is_empty()
    }

    fn roads_near(&self, p: DVec2, r: f64) -> impl Iterator<Item = &Stretch> + '_ {
        let n = ((r + 4.0) / CELL).ceil() as i64;
        let c = cell(p);
        let mut ids: Vec<u32> = (c.0 - n..=c.0 + n).flat_map(|x| (c.1 - n..=c.1 + n).filter_map(move |y| self.road_cells.get(&(x, y)))).flatten().copied().collect();
        ids.sort_unstable();
        ids.dedup();
        ids.into_iter().map(|i| &self.roads[i as usize])
    }

    /// Is `p` on a road, its sidewalk or a junction.
    pub fn paved(&self, p: DVec2) -> bool {
        self.plates.holds(p) || self.roads_near(p, self.widest).any(|r| r.paved(p))
    }

    pub fn on_junction(&self, p: DVec2) -> bool {
        self.plates.holds(p)
    }

    /// The street a building (its middle at `c`) stands on, if its line is within `reach`: the
    /// nearest, taking no account of those that run as `not` does.
    pub fn street_of(&self, piece: &Piece, c: DVec2, reach: f64, not: Option<DVec2>) -> Option<Street> {
        let round: Vec<DVec2> = piece.round().collect();
        let far = round.iter().map(|p| p.distance(c)).fold(0.0, f64::max);
        let mut seen: Vec<(f64, DVec2, DVec2, f64)> = Vec::new();
        for r in self.roads_near(c, far + reach + self.widest) {
            let d = (r.b - r.a).normalize_or_zero();
            if d == DVec2::ZERO || not.is_some_and(|n| n.dot(d).abs() > 0.8) {
                continue;
            }
            let side = if r.frame(c).0 >= 0.0 { 1.0 } else { -1.0 };
            let edge = if side > 0.0 { r.right } else { r.left };
            let gap = round.iter().map(|p| r.frame(*p)).filter(|f| (0.0..=1.0).contains(&f.1)).map(|f| f.0 * side - edge).fold(f64::MAX, f64::min);
            if gap <= reach {
                let away = DVec2::new(d.y, -d.x) * side;
                seen.push((gap, d, away, away.dot(r.a) + edge));
            }
        }
        let best = *seen.iter().min_by(|a, b| a.0.total_cmp(&b.0))?;
        // (its way: that of all the stretches before the building, not of one of a few metres)
        let along = seen.iter().filter(|s| s.0 < best.0 + 1.5 && s.2.dot(best.2) > 0.9).map(|s| s.1 * s.1.dot(best.1).signum()).sum::<DVec2>().normalize_or(best.1);
        let away = if along.perp().dot(best.2) > 0.0 { along.perp() } else { -along.perp() };
        // (the line through where that nearest one is met)
        let line = round.iter().map(|p| away.dot(*p)).fold(f64::MAX, f64::min) - best.0;
        Some(Street { along, away, line, gap: best.0 })
    }

    /// Is something standing at `p`.
    pub fn taken(&self, p: DVec2) -> bool {
        self.solid.holds(p)
    }

    /// The share of a shape's ground for which `is` holds.
    fn share(rings: &[Vec<DVec2>], is: impl Fn(DVec2) -> bool) -> f64 {
        let s = samples(rings, 160);
        s.iter().filter(|p| is(**p)).count() as f64 / s.len().max(1) as f64
    }

    /// Whether something stands on more of a shape's ground than two walls sharing it take.
    pub fn mostly_taken(&self, rings: &[Vec<DVec2>]) -> bool {
        Self::share(rings, |p| self.taken(p)) > TAKEN
    }

    /// Whether more of a shape's ground is in a street than its line leaves.
    pub fn mostly_paved(&self, rings: &[Vec<DVec2>]) -> bool {
        Self::share(rings, |p| self.paved(p)) > 0.04
    }

    /// The shape as it can stand here: cut back from the streets it reaches into, or why it
    /// cannot stand.
    pub fn fit(&self, rings: &[Vec<DVec2>]) -> Result<Vec<Vec<DVec2>>, Out> {
        if Self::share(rings, |p| self.taken(p)) > TAKEN {
            return Err(Out::Taken);
        }
        let mut rings = rings.to_vec();
        let whole = poly::area(&rings[0]).abs();
        // (the streets by turns, the one it reaches furthest into first)
        for _ in 0..4 {
            let c = poly::centroid(&rings[0]);
            let reach = rings[0].iter().map(|p| p.distance(c)).fold(0.0, f64::max);
            let mut worst: Option<(f64, DVec2, f64)> = None;
            for r in self.roads_near(c, reach + self.widest) {
                let (off, _) = r.frame(c);
                let d = (r.b - r.a).normalize_or_zero();
                // (away from the road, on the side its middle is)
                let (side, edge) = if off >= 0.0 { (1.0, r.right) } else { (-1.0, r.left) };
                let away = DVec2::new(d.y, -d.x) * side;
                // (only what is beside this stretch counts)
                let n = rings[0].len();
                for i in 0..n {
                    let (p, q) = (rings[0][i], rings[0][(i + 1) % n]);
                    for s in 0..4 {
                        let p = p.lerp(q, s as f64 / 4.0);
                        let (o, t) = r.frame(p);
                        let deep = edge - o * side;
                        if (0.0..=1.0).contains(&t) && deep > 0.02 && o * side > -r.left.max(r.right) && worst.is_none_or(|w| deep > w.0) {
                            worst = Some((deep, away, away.dot(r.a) + edge));
                        }
                    }
                }
            }
            // a junction's plate: the corner cut off square to the way in from the plate
            if worst.is_none() {
                let on: Vec<DVec2> = samples(&rings, 160).into_iter().filter(|p| self.plates.holds(*p)).collect();
                if !on.is_empty() {
                    let m = on.iter().copied().sum::<DVec2>() / on.len() as f64;
                    let away = (c - m).normalize_or_zero();
                    let to = on.iter().map(|p| away.dot(*p)).fold(f64::MIN, f64::max) + 0.3;
                    worst = Some((1.0, away, to));
                }
            }
            let Some((_, away, line)) = worst else { break };
            if away == DVec2::ZERO {
                return Err(Out::Road);
            }
            // (kept: where `away · p` is past the line)
            let cut = |r: &Vec<DVec2>| poly::clean(&poly::clip_half(r, -away, -line), 0.05, 2.0);
            let Some(outer) = cut(&rings[0]) else { return Err(Out::Road) };
            let holes: Vec<_> = rings[1..].iter().filter_map(cut).collect();
            rings = std::iter::once(outer).chain(holes).collect();
            if poly::area(&rings[0]).abs() < (whole * 0.55).max(6.0) {
                return Err(Out::Road);
            }
        }
        if !poly::simple(&rings) {
            rings.truncate(1);
            if !poly::simple(&rings) {
                return Err(Out::Road);
            }
        }
        // (cut back, what is left of it may lie more on its neighbour than the whole did)
        if Self::share(&rings, |p| self.taken(p)) > TAKEN {
            return Err(Out::Taken);
        }
        if Self::share(&rings, |p| self.paved(p)) > 0.03 {
            return Err(Out::Road);
        }
        Ok(rings)
    }
}

/// About `n` places spread evenly inside a shape (at least one, its middle).
pub fn samples(rings: &[Vec<DVec2>], n: usize) -> Vec<DVec2> {
    let Some(outer) = rings.first().filter(|r| r.len() >= 3) else { return Vec::new() };
    let (lo, hi) = outer.iter().fold((DVec2::splat(f64::MAX), DVec2::splat(f64::MIN)), |(a, b), p| (a.min(*p), b.max(*p)));
    let step = (poly::area(outer).abs() / n as f64).sqrt().max(0.15);
    let mut out = Vec::new();
    let mut y = lo.y + step * 0.5;
    while y < hi.y {
        let mut x = lo.x + step * 0.5;
        while x < hi.x {
            let p = DVec2::new(x, y);
            if poly::inside_shape(rings, p) {
                out.push(p);
            }
            x += step;
        }
        y += step;
    }
    if out.is_empty() {
        out.push(poly::centroid(outer));
    }
    out
}

#[cfg(test)]
impl Site {
    /// A street along the x axis, `half` metres to either side, for tests.
    pub fn street(half: f64) -> Site {
        let mut s = Site::default();
        for i in -30..30 {
            let x = i as f64 * 4.0;
            s.add_road(Stretch { a: DVec2::new(x, 0.0), b: DVec2::new(x + 4.0, 0.0), left: half, right: half });
        }
        s
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rect(x: f64, y: f64, w: f64, h: f64) -> Vec<Vec<DVec2>> {
        vec![vec![DVec2::new(x, y), DVec2::new(x + w, y), DVec2::new(x + w, y + h), DVec2::new(x, y + h)]]
    }

    #[test]
    fn a_house_is_cut_back_to_the_street_line() {
        let s = Site::street(6.0);
        // clear of it: as it was
        assert_eq!(s.fit(&rect(0.0, 6.5, 9.0, 20.0)).unwrap(), rect(0.0, 6.5, 9.0, 20.0));
        // 1.5 m into it: cut to its edge, on either side
        for (y, lo, hi) in [(4.5, 6.0, 24.5), (-24.5, -24.5, -6.0)] {
            let got = s.fit(&rect(0.0, y, 9.0, 20.0)).unwrap();
            let (a, b) = got[0].iter().fold((f64::MAX, f64::MIN), |m, p| (m.0.min(p.y), m.1.max(p.y)));
            assert!((a - lo).abs() < 1e-6 && (b - hi).abs() < 1e-6, "{a} {b}");
            assert!(poly::area(&got[0]) > 0.0, "still counter-clockwise");
        }
        // in the middle of the street, or mostly
        assert_eq!(s.fit(&rect(0.0, -4.0, 9.0, 8.0)), Err(Out::Road));
        assert_eq!(s.fit(&rect(0.0, 0.0, 9.0, 10.0)), Err(Out::Road));
    }

    #[test]
    fn nothing_goes_where_a_building_stands() {
        let mut s = Site::street(6.0);
        s.add_building(&rect(0.0, 7.0, 9.0, 20.0));
        assert_eq!(s.fit(&rect(0.4, 7.2, 9.0, 20.0)), Err(Out::Taken), "the same one again, a little off");
        assert_eq!(s.fit(&rect(2.0, 10.0, 3.0, 3.0)), Err(Out::Taken));
        // the neighbour, wall to wall and 30 cm over
        assert!(s.fit(&rect(8.7, 7.0, 9.0, 20.0)).is_ok());
    }

    #[test]
    fn a_corner_house_gets_its_corner_cut() {
        let mut s = Site::default();
        let r: Vec<DVec2> = (0..24).map(|i| DVec2::from_angle(i as f64 * std::f64::consts::TAU / 24.0) * 10.0).collect();
        s.plates.add_ring(&[r]);
        let got = s.fit(&rect(6.5, 6.5, 12.0, 14.0)).unwrap();
        assert_eq!(got[0].len(), 5, "{got:?}");
        assert!(got[0].iter().all(|p| p.length() > 9.9));
    }
}
