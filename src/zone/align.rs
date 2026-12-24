//! Buildings brought up to their street. Footprints traced from satellite pictures stand a
//! little turned, and nearer or further than the houses really do; here each one is turned
//! square to the street it stands on, its front put on the street's line, and those side by
//! side moved wall to wall. One that another stands before (at the back of a plot) is only
//! turned. Nothing is bent or resized: the same is done to buildings already on the map.

use std::collections::HashMap;

use glam::DVec2;

use super::site::{plan_of, Site, LOW};
use crate::assets::ObjectModel;
use crate::building_gen::poly;

/// A building in plan.
#[derive(Clone, Default)]
pub struct Piece {
    /// The ground it takes.
    pub tris: Vec<[DVec2; 3]>,
    /// The foot of its walls.
    pub walls: Vec<(DVec2, DVec2)>,
}

/// Turned round a point (counter-clockwise), then moved.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Move {
    pub about: DVec2,
    pub turn: f64,
    pub by: DVec2,
}

impl Move {
    /// Whether it is worth moving a building for (it stands where it should already: a second
    /// time changes nothing).
    fn counts(&self) -> bool {
        self.turn.abs() > 0.006 || self.by.length() > 0.08
    }

    pub fn of(&self, p: DVec2) -> DVec2 {
        self.about + self.by + DVec2::from_angle(self.turn).rotate(p - self.about)
    }
}

/// Where a piece goes.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Place {
    /// None: it stays as it is.
    pub to: Option<Move>,
    /// Its place on the street is taken by a building the map has.
    pub met: bool,
}

/// The street a building stands on, as it sees it.
#[derive(Debug, Clone, Copy)]
pub struct Street {
    /// Along it, and from it to the building.
    pub along: DVec2,
    pub away: DVec2,
    /// `away · p` on the street's line, and how far from it the building is (negative: in it).
    pub line: f64,
    pub gap: f64,
}

/// How far a building may slide along its street to make room (m), and the widest gap
/// between two that is closed.
const SLIDE: f64 = 6.0;
const CLOSE: f64 = 1.6;
/// The furthest street a building is turned square to.
const SEES: f64 = 45.0;
const CELL: f64 = 12.0;

impl Piece {
    pub fn of_rings(rings: &[Vec<DVec2>]) -> Piece {
        let tris = poly::triangulate(rings, DVec2::X, &[]).map(|t| t.tris.iter().map(|i| i.map(|k| t.points[k])).collect()).unwrap_or_default();
        let r = &rings[0];
        Piece { tris, walls: (0..r.len()).map(|i| (r[i], r[(i + 1) % r.len()])).collect() }
    }

    /// An object standing at `at`: the ground its roofs cover, and the foot of its walls.
    pub fn of_model(m: &ObjectModel, at: DVec2, rot: [f64; 3]) -> Option<Piece> {
        let mut out = Piece::default();
        for part in &m.parts {
            for t in part.mesh.indices.chunks_exact(3) {
                let v = [0, 1, 2].map(|i| part.mesh.positions[t[i] as usize]);
                let p = v.map(|p| plan_of(at.extend(0.0), rot, p).truncate());
                let flat = (p[1] - p[0]).perp_dot(p[2] - p[0]).abs() > 0.01;
                if flat && v.iter().all(|p| p.z >= LOW) {
                    out.tris.push(p);
                } else if !flat && v.iter().any(|p| p.z < 0.05) {
                    let w = [(p[0], p[1]), (p[1], p[2]), (p[2], p[0])].into_iter().max_by(|a, b| a.0.distance(a.1).total_cmp(&b.0.distance(b.1)))?;
                    if w.0.distance(w.1) > 0.1 {
                        out.walls.push(w);
                    }
                }
            }
        }
        (!out.tris.is_empty() && !out.walls.is_empty()).then_some(out)
    }

    fn moved(&self, m: &Move) -> Piece {
        Piece { tris: self.tris.iter().map(|t| t.map(|p| m.of(p))).collect(), walls: self.walls.iter().map(|(a, b)| (m.of(*a), m.of(*b))).collect() }
    }

    pub fn holds(&self, p: DVec2) -> bool {
        self.tris.iter().any(|t| in_tri(t, p))
    }

    fn area(&self) -> f64 {
        self.tris.iter().map(|t| (t[1] - t[0]).perp_dot(t[2] - t[0]).abs() * 0.5).sum()
    }

    pub fn middle(&self) -> DVec2 {
        let (mut s, mut n) = (DVec2::ZERO, 0.0);
        for t in &self.tris {
            let a = (t[1] - t[0]).perp_dot(t[2] - t[0]).abs();
            s += (t[0] + t[1] + t[2]) / 3.0 * a;
            n += a;
        }
        if n > 0.0 { s / n } else { self.walls.first().map(|w| w.0).unwrap_or_default() }
    }

    /// Which way its walls run, as an angle between 0 and a quarter turn.
    fn axis(&self) -> f64 {
        let s: DVec2 = self.walls.iter().map(|(a, b)| { let d = *b - *a; DVec2::from_angle(d.to_angle() * 4.0) * d.length() }).sum();
        s.to_angle() / 4.0
    }

    /// From where to where it reaches along `d`.
    fn span(&self, d: DVec2) -> (f64, f64) {
        self.walls.iter().flat_map(|w| [w.0, w.1]).map(|p| p.dot(d)).fold((f64::MAX, f64::MIN), |a, v| (a.0.min(v), a.1.max(v)))
    }

    /// Places along the foot of its walls.
    pub fn round(&self) -> impl Iterator<Item = DVec2> + '_ {
        self.walls.iter().flat_map(|(a, b)| {
            let n = (a.distance(*b) / 1.5).ceil().clamp(1.0, 40.0) as usize;
            (0..=n).map(move |i| a.lerp(*b, i as f64 / n as f64))
        })
    }

    /// About `n` places spread over the ground it takes.
    pub fn samples(&self, n: usize) -> Vec<DVec2> {
        let (lo, hi) = self.tris.iter().flatten().fold((DVec2::splat(f64::MAX), DVec2::splat(f64::MIN)), |(a, b), p| (a.min(*p), b.max(*p)));
        let step = (self.area() / n as f64).sqrt().max(0.2);
        let mut out = Vec::new();
        let mut y = lo.y + step * 0.5;
        while y < hi.y {
            let mut x = lo.x + step * 0.5;
            while x < hi.x {
                let p = DVec2::new(x, y);
                if self.holds(p) {
                    out.push(p);
                }
                x += step;
            }
            y += step;
        }
        if out.is_empty() {
            out.push(self.middle());
        }
        out
    }
}

fn in_tri(t: &[DVec2; 3], p: DVec2) -> bool {
    let s = |a: DVec2, b: DVec2| (b - a).perp_dot(p - a);
    let (a, b, c) = (s(t[0], t[1]), s(t[1], t[2]), s(t[2], t[0]));
    (a >= 0.0 && b >= 0.0 && c >= 0.0) || (a <= 0.0 && b <= 0.0 && c <= 0.0)
}

/// Pieces found by where they are.
#[derive(Default)]
struct Ground {
    cells: HashMap<(i64, i64), Vec<(usize, [DVec2; 3])>>,
}

impl Ground {
    fn add(&mut self, i: usize, p: &Piece) {
        let c = |p: DVec2| ((p.x / CELL).floor() as i64, (p.y / CELL).floor() as i64);
        for t in &p.tris {
            let (a, b) = (c(t[0].min(t[1]).min(t[2])), c(t[0].max(t[1]).max(t[2])));
            for x in a.0..=b.0 {
                for y in a.1..=b.1 {
                    self.cells.entry((x, y)).or_default().push((i, *t));
                }
            }
        }
    }

    /// The pieces but this one that cover a place (one of several triangles: more than once).
    fn others(&self, p: DVec2, me: usize) -> impl Iterator<Item = usize> + '_ {
        self.cells.get(&((p.x / CELL).floor() as i64, (p.y / CELL).floor() as i64)).into_iter().flatten().filter(move |(i, t)| *i != me && in_tri(t, p)).map(|(i, _)| *i)
    }

    fn other(&self, p: DVec2, me: usize) -> bool {
        self.others(p, me).next().is_some()
    }
}

/// One at the front of its plot, on its way to the street's line.
struct Front {
    i: usize,
    street: Street,
    turn: f64,
    /// The middle of its front on the street's line and half its width, before it slides; and
    /// how far along the street it does.
    mid: DVec2,
    half: f64,
    slide: f64,
    /// A corner's, where the other street holds it.
    held: bool,
}

/// How each piece goes to its street. Those further than `reach`
/// from the street's line are only turned. `cut`: what still lies on a junction's corner is
/// cut off afterwards; without, the piece is moved clear of it.
pub fn to_streets(site: &Site, pieces: &[Piece], reach: f64, cut: bool) -> Vec<Place> {
    let mut out = once(site, pieces, reach, cut);
    // (those that made room let others settle: looked at again as they stand now)
    for _ in 0..3 {
        let now: Vec<Piece> = pieces.iter().zip(&out).map(|(p, m)| m.to.map(|m| p.moved(&m)).unwrap_or_else(|| p.clone())).collect();
        let more = once(site, &now, reach, cut);
        if more.iter().all(|m| m.to.is_none()) {
            break;
        }
        for ((o, n), p) in out.iter_mut().zip(more).zip(pieces) {
            if let Some(n) = n.to {
                let was = o.to.unwrap_or(Move { about: p.middle(), turn: 0.0, by: DVec2::ZERO });
                let all = Move { about: was.about, turn: was.turn + n.turn, by: n.of(was.of(was.about)) - was.about };
                o.to = all.counts().then_some(all);
            }
        }
    }
    // where there is no room for all (a sharp corner of two streets), those that got in each
    // other's way go back: they stood clear of one another before
    for _ in 0..8 {
        let mut ground = Ground::default();
        let now: Vec<Piece> = pieces.iter().zip(&out).map(|(p, m)| m.to.map(|m| p.moved(&m)).unwrap_or_else(|| p.clone())).collect();
        now.iter().enumerate().for_each(|(i, p)| ground.add(i, p));
        let mut back = std::collections::HashSet::new();
        for (i, p) in now.iter().enumerate() {
            let s = p.samples(60);
            let mut on: HashMap<usize, usize> = HashMap::new();
            for q in &s {
                // (a building has more than one face over a place: counted once)
                ground.others(*q, i).collect::<std::collections::HashSet<_>>().into_iter().for_each(|j| *on.entry(j).or_default() += 1);
            }
            if on.values().sum::<usize>() * 100 > s.len() * 12 {
                back.extend(on.into_keys().chain([i]).filter(|i| out[*i].to.is_some()));
            }
        }
        if back.is_empty() {
            break;
        }
        back.into_iter().for_each(|i| out[i].to = None);
    }
    out
}

fn once(site: &Site, pieces: &[Piece], reach: f64, cut: bool) -> Vec<Place> {
    let mut out = vec![Place::default(); pieces.len()];
    let mut ground = Ground::default();
    for (i, p) in pieces.iter().enumerate() {
        ground.add(i, p);
    }
    let mut fronts: Vec<Front> = Vec::new();
    let mut turned: Vec<(usize, Move)> = Vec::new();
    for (i, p) in pieces.iter().enumerate() {
        let c = p.middle();
        let Some(s) = site.street_of(p, c, SEES, None) else { continue };
        // (the least turn that sets its walls along the street or square to it)
        let q = std::f64::consts::FRAC_PI_2;
        let turn = (s.along.to_angle() - p.axis() + q * 0.5).rem_euclid(q) - q * 0.5;
        let still = Move { about: c, turn, by: DVec2::ZERO };
        if s.gap > reach || blocked(site, &ground, p, i, &s) {
            turned.push((i, still));
            continue;
        }
        let t = p.moved(&still);
        let (a, b) = t.span(s.along);
        let mut f = Front { i, street: s, turn, mid: s.along * ((a + b) * 0.5) + s.away * s.line, half: (b - a) * 0.5, slide: 0.0, held: false };
        // the other street of a corner: its line is kept too
        if let Some(o) = site.street_of(&f.placed(p, c), c, SLIDE, Some(s.along)) {
            let k = o.away.dot(s.along);
            if k.abs() > 0.5 && (o.gap / k).abs() <= SLIDE {
                f.slide = -o.gap / k;
                f.held = true;
            }
        }
        if !cut {
            f.held |= f.clear_the_corner(site, p, c);
        }
        fronts.push(f);
    }
    side_by_side(&mut fronts);
    // the largest first: each takes the best of its places that is free
    let mut free = Ground::default();
    for (i, p) in pieces.iter().enumerate() {
        if !turned.iter().any(|t| t.0 == i) && !fronts.iter().any(|f| f.i == i) {
            free.add(i, p);
        }
    }
    let mut wishes: Vec<(usize, bool, Vec<Move>)> = Vec::new();
    for f in &fronts {
        let (p, c) = (&pieces[f.i], pieces[f.i].middle());
        let slid = f.place(site, p, c);
        let straight = Front { slide: 0.0, ..*f }.place(site, p, c);
        let s = p.moved(&straight).samples(90);
        out[f.i].met = s.iter().filter(|q| site.taken(**q)).count() * 10 > s.len();
        wishes.push((f.i, true, vec![slid, straight, Move { about: c, turn: f.turn, by: DVec2::ZERO }]));
    }
    wishes.extend(turned.into_iter().map(|(i, m)| (i, false, vec![m])));
    wishes.sort_by(|a, b| b.1.cmp(&a.1).then(pieces[b.0].area().total_cmp(&pieces[a.0].area())));
    let paved = if cut { 0.25 } else { 0.03 };
    for (i, _, moves) in wishes {
        let p = &pieces[i];
        let stay = Move { about: DVec2::ZERO, turn: 0.0, by: DVec2::ZERO };
        let mut best: Option<(f64, Move)> = None;
        for m in moves.into_iter().chain([stay]) {
            let s = p.moved(&m).samples(90);
            let part = |is: &dyn Fn(DVec2) -> bool| s.iter().filter(|q| is(**q)).count() as f64 / s.len() as f64;
            let bad = (part(&|q| site.taken(q) || free.other(q, i)) - 0.08).max(0.0) + (part(&|q| site.paved(q)) - paved).max(0.0);
            if best.is_none_or(|b| bad < b.0 - 1e-9) {
                best = Some((bad, m));
            }
            if bad <= 0.0 {
                break;
            }
        }
        let m = best.map(|b| b.1).unwrap_or(stay);
        free.add(i, &p.moved(&m));
        if m.counts() {
            out[i].to = Some(m);
        }
    }
    out
}

impl Front {
    /// The middle of its front where it is now.
    fn now(&self) -> DVec2 {
        self.mid + self.street.along * self.slide
    }

    /// Its piece turned and put on the street's line, slid as far as it is.
    fn at(&self, p: &Piece, c: DVec2) -> Move {
        let m = Move { about: c, turn: self.turn, by: DVec2::ZERO };
        let near = p.moved(&m).span(self.street.away).0;
        Move { by: self.street.away * (self.street.line + 0.01 - near) + self.street.along * self.slide, ..m }
    }

    fn placed(&self, p: &Piece, c: DVec2) -> Piece {
        p.moved(&self.at(p, c))
    }

    /// The same, with what a bend of the street does to it: no corner of it in the street, and
    /// one of them on its line.
    fn place(&self, site: &Site, p: &Piece, c: DVec2) -> Move {
        let mut m = self.at(p, c);
        for _ in 0..3 {
            let now = p.moved(&m);
            let Some(s) = site.street_of(&now, m.of(c), 4.0, None) else { break };
            if s.away.dot(self.street.away) < 0.8 || s.gap.abs() < 0.015 {
                break;
            }
            m.by += s.away * (0.01 - s.gap);
        }
        m
    }

    /// Slid along the street until it is off the junction's corner. Whether it had to.
    fn clear_the_corner(&mut self, site: &Site, p: &Piece, c: DVec2) -> bool {
        let on = |f: &Front| {
            let s = f.placed(p, c).samples(90);
            let v: Vec<DVec2> = s.iter().copied().filter(|q| site.on_junction(*q)).collect();
            (v.len() * 100 > s.len() * 2).then(|| v.iter().copied().sum::<DVec2>() / v.len() as f64)
        };
        let Some(first) = on(self) else { return false };
        let was = self.slide;
        let way = if (self.at(p, c).of(c) - first).dot(self.street.along) >= 0.0 { 0.4 } else { -0.4 };
        while (self.slide + way).abs() <= SLIDE {
            self.slide += way;
            if on(self).is_none() {
                return true;
            }
        }
        self.slide = was;
        true
    }
}

/// Whether something stands between a piece and its street.
fn blocked(site: &Site, ground: &Ground, p: &Piece, i: usize, s: &Street) -> bool {
    let (a, b) = p.span(s.along);
    let near = p.span(s.away).0;
    let mut stopped = 0;
    for k in 1..=5 {
        let foot = s.along * (a + (b - a) * k as f64 / 6.0);
        let mut h = near - 0.4;
        while h > s.line + 0.4 {
            let q = foot + s.away * h;
            if ground.other(q, i) || site.taken(q) {
                stopped += 1;
                break;
            }
            h -= 0.5;
        }
    }
    stopped >= 3
}

/// Those next to each other on a street, moved along it until wall meets wall: apart where
/// they overlap, together over a narrow gap.
fn side_by_side(fronts: &mut [Front]) {
    let mut pairs = Vec::new();
    let mids: Vec<DVec2> = fronts.iter().map(|f| f.mid).collect();
    let mut cells: HashMap<(i64, i64), Vec<usize>> = HashMap::new();
    let cell = |p: DVec2| ((p.x / 60.0).floor() as i64, (p.y / 60.0).floor() as i64);
    for (i, m) in mids.iter().enumerate() {
        cells.entry(cell(*m)).or_default().push(i);
    }
    for i in 0..fronts.len() {
        let c = cell(mids[i]);
        for x in c.0 - 1..=c.0 + 1 {
            for y in c.1 - 1..=c.1 + 1 {
                for &j in cells.get(&(x, y)).into_iter().flatten().filter(|j| **j > i) {
                    let (f, g) = (&fronts[i], &fronts[j]);
                    // (on the same side of the same street, allowing for a bend of it)
                    if f.street.away.dot(g.street.away) < 0.97 || (g.mid - f.mid).dot(f.street.away).abs() > 2.0 {
                        continue;
                    }
                    let gap = apart(f, g);
                    let least = f.half.min(g.half) * 2.0;
                    if gap < SLIDE && gap > -least * 0.6 {
                        pairs.push((i, j));
                    }
                }
            }
        }
    }
    for _ in 0..150 {
        let mut most: f64 = 0.0;
        for &(i, j) in &pairs {
            let gap = apart(&fronts[i], &fronts[j]);
            if gap > CLOSE {
                continue;
            }
            let need = gap;
            if need.abs() < 0.005 {
                continue;
            }
            let (wi, wj) = match (fronts[i].held, fronts[j].held) {
                (true, true) => continue,
                (true, false) => (0.0, 1.0),
                (false, true) => (1.0, 0.0),
                _ => (0.5, 0.5),
            };
            // (which way j lies from i, and the two each by its own street's way)
            let same = fronts[i].street.along.dot(fronts[j].street.along).signum();
            let to = (fronts[j].now() - fronts[i].now()).dot(fronts[i].street.along).signum();
            let a = fronts[i].slide + to * need * wi;
            let b = fronts[j].slide - to * same * need * wj;
            most = most.max((a - fronts[i].slide).abs()).max((b - fronts[j].slide).abs());
            if wi > 0.0 {
                fronts[i].slide = a.clamp(-SLIDE, SLIDE);
            }
            if wj > 0.0 {
                fronts[j].slide = b.clamp(-SLIDE, SLIDE);
            }
        }
        if most < 0.01 {
            break;
        }
    }
}

/// The gap between two along the street (negative: how far they overlap).
fn apart(f: &Front, g: &Front) -> f64 {
    (g.now() - f.now()).dot(f.street.along).abs() - f.half - g.half
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A house `w` wide and `d` deep, its middle at (x, y), turned by `deg`.
    fn house(x: f64, y: f64, w: f64, d: f64, deg: f64) -> Piece {
        let a = DVec2::from_angle(deg.to_radians());
        Piece::of_rings(&[vec![DVec2::new(-w, -d), DVec2::new(w, -d), DVec2::new(w, d), DVec2::new(-w, d)].into_iter().map(|p| DVec2::new(x, y) + a.rotate(p * 0.5)).collect()])
    }

    fn placed(p: &[Piece], to: &[Place]) -> Vec<Piece> {
        p.iter().zip(to).map(|(p, m)| m.to.map(|m| p.moved(&m)).unwrap_or(p.clone())).collect()
    }

    /// Houses traced crooked and at any distance, both sides of a street, one behind another:
    /// all fronts on the line, wall to wall, and done again nothing moves.
    #[test]
    fn a_crooked_row_becomes_a_street() {
        let site = Site::street(6.0);
        let mut p = Vec::new();
        for i in 0..9 {
            let k = i as f64;
            // (between 1 m in the street and 8 m from it, up to 20 degrees off, 0.7 m between them)
            p.push(house(-40.0 + k * 9.4, 12.0 + (k * 3.7) % 7.0, 8.7, 14.0, (k * 13.0) % 40.0 - 20.0));
            p.push(house(-38.0 + k * 9.0, -13.0 - (k * 2.9) % 8.0, 8.7, 13.0, (k * 17.0) % 30.0 - 15.0));
        }
        p.push(house(-12.0, 33.0, 5.0, 5.0, 11.0));
        let to = to_streets(&site, &p, 12.0, true);
        let now = placed(&p, &to);
        for (i, n) in now.iter().take(18).enumerate() {
            let (lo, hi) = n.span(DVec2::Y);
            let front = if i % 2 == 0 { lo } else { -hi };
            assert!((front - 6.0).abs() < 0.03, "house {i}'s front is at {front}");
            assert!(n.axis().abs() < 1e-3 || (n.axis().abs() - std::f64::consts::FRAC_PI_2).abs() < 1e-3);
            assert!(!to[i].met);
        }
        for side in 0..2 {
            let mut row: Vec<(f64, f64)> = now.iter().take(18).skip(side).step_by(2).map(|n| n.span(DVec2::X)).collect();
            row.sort_by(|a, b| a.0.total_cmp(&b.0));
            for w in row.windows(2) {
                assert!((w[1].0 - w[0].1).abs() < 0.12, "side {side}: {} m between two", w[1].0 - w[0].1);
            }
        }
        // the hut behind is turned with the rest, where it was
        assert!((now[18].middle() - p[18].middle()).length() < 1e-6 && now[18].axis().abs() < 1e-3);
        assert!(to_streets(&site, &now, 12.0, true).iter().all(|m| m.to.is_none_or(|m| m.by.length() < 0.15 && m.turn.abs() < 1e-3)));
    }

    /// One too far from its street is left there; what the map has already is said.
    #[test]
    fn a_house_set_far_back_stays_and_a_taken_place_is_told() {
        let mut site = Site::street(6.0);
        let p = [house(0.0, 40.0, 10.0, 10.0, 0.0)];
        assert!(to_streets(&site, &p, 12.0, true)[0].to.is_none());
        site.add_building(&[vec![DVec2::new(20.0, 6.0), DVec2::new(30.0, 6.0), DVec2::new(30.0, 14.0), DVec2::new(20.0, 14.0)]]);
        let p = [house(25.0, 21.5, 9.0, 9.0, 5.0), house(-20.0, 14.0, 9.0, 9.0, 5.0)];
        let to = to_streets(&site, &p, 12.0, true);
        // (it stands behind the other: not brought before it)
        assert!(to[0].to.is_none_or(|m| m.by.length() < 1e-6) && to[1].to.is_some() && !to[1].met);
        let to = to_streets(&site, &[house(25.0, 11.0, 9.0, 9.0, 5.0)], 12.0, true);
        assert!(to[0].met);
    }
}
