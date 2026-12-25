//! From footprints to houses: each fitted into the map as it is (`site`), given its storeys,
//! what it is used for and what each of its walls looks onto (`look`).

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::Arc;

use glam::DVec2;

use super::look::{House, Kind, Side};
use super::overture::Footprint;
use super::align::{self, Piece};
use super::shelf::{Front, Shelf};
use super::site::{samples, Out, Site};
use crate::building_gen::poly;
use crate::geo::Georef;

/// The largest area built at once (m²): some two and a half thousand houses.
pub const LARGEST: f64 = 1.0e6;

/// A rectangle marked on the map, its sides along the view it was drawn in.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Zone {
    pub at: DVec2,
    /// The unit way its first side runs; the second runs to the left of it.
    pub along: DVec2,
    /// How far it reaches both ways (either may be negative while it is drawn).
    pub size: DVec2,
}

impl Zone {
    pub fn new(a: DVec2, b: DVec2, along: DVec2) -> Zone {
        let d = b - a;
        Zone { at: a, along, size: DVec2::new(d.dot(along), d.dot(along.perp())) }
    }

    pub fn corners(&self) -> [DVec2; 4] {
        let (u, v) = (self.along * self.size.x, self.along.perp() * self.size.y);
        [self.at, self.at + u, self.at + u + v, self.at + v]
    }

    pub fn holds(&self, p: DVec2) -> bool {
        let d = p - self.at;
        let on = |v: f64, s: f64| v >= s.min(0.0) && v <= s.max(0.0);
        on(d.dot(self.along), self.size.x) && on(d.dot(self.along.perp()), self.size.y)
    }

    pub fn area(&self) -> f64 {
        (self.size.x * self.size.y).abs()
    }

    pub fn bounds(&self) -> (DVec2, DVec2) {
        self.corners().iter().fold((DVec2::splat(f64::MAX), DVec2::splat(f64::MIN)), |(a, b), p| (a.min(*p), b.max(*p)))
    }

    /// The box of latitudes and longitudes round it (south, west, north, east).
    pub fn lat_lon_box(&self, g: &Georef) -> [f64; 4] {
        self.corners().iter().map(|p| g.lat_lon(*p)).fold([f64::MAX, f64::MAX, f64::MIN, f64::MIN], |b, (la, lo)| [b[0].min(la), b[1].min(lo), b[2].max(la), b[3].max(lo)])
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Options {
    /// How many of a hundred fronts are shops, and houses of two storeys (where nothing says).
    pub shops: u32,
    pub two_floors: u32,
    /// Ask for Google's estimated heights.
    pub heights: bool,
    /// Buildings smaller than this are left out (m²).
    pub smallest: f64,
    pub seed: u64,
    /// Turned square to their street and brought up to its line, if they stand no further
    /// from it than this (m).
    pub to_street: bool,
    pub reach: f64,
}

impl Default for Options {
    fn default() -> Self {
        Options { shops: 12, two_floors: 25, heights: true, smallest: 15.0, seed: 1, to_street: true, reach: 12.0 }
    }
}

/// One building to put down: its first corner goes to `at`.
#[derive(Debug, Clone)]
pub struct Lot {
    pub at: DVec2,
    pub house: House,
    /// An object the user has, put here instead (`house` is then only the ground it takes).
    pub object: Option<Object>,
}

#[derive(Debug, Clone)]
pub struct Object {
    pub file: String,
    /// Its heading (degrees).
    pub turn: f64,
}

impl Lot {
    /// Its footprint on the map.
    pub fn rings(&self) -> Vec<Vec<DVec2>> {
        self.house.rings.iter().map(|r| r.iter().map(|p| *p + self.at).collect()).collect()
    }
}

/// What was found in the zone.
#[derive(Debug, Clone, Default)]
pub struct Found {
    pub lots: Vec<Lot>,
    /// Left out: something of the map stands there; in a street; too small.
    pub taken: usize,
    pub road: usize,
    pub small: usize,
    /// Places nothing of the user's folder is of a size for, and how many buildings it has.
    pub empty: usize,
    pub shelf: Option<usize>,
    /// How many heights were measured or tagged, estimated by Google, guessed by kind.
    pub known: usize,
    pub estimated: usize,
    pub guessed: usize,
    /// Why Google's heights could not be had, if they could not.
    pub no_heights: Option<String>,
}

/// A footprint on the map.
pub struct Ground {
    pub rings: Vec<Vec<DVec2>>,
    pub seed: u64,
    pub height: Option<f64>,
    pub estimate: Option<f64>,
    pub floors: Option<u32>,
    pub class: String,
    pub subtype: String,
}

#[derive(Default)]
pub struct Progress {
    pub stop: AtomicBool,
    /// 0 the footprints, 1 the heights, 2 the houses; then how many are made.
    pub step: AtomicU32,
    pub done: AtomicU32,
}

/// The models of the objects of a folder of the user's, by their files.
pub type Models = Vec<(String, Arc<crate::assets::ObjectModel>)>;

/// Download what is needed and lay the zone out (on a thread of its own).
pub fn work(g: &Georef, zone: Zone, site: Site, opt: &Options, shelf: Option<(Models, Front)>, p: &Arc<Progress>) -> Result<Found, String> {
    let bbox = zone.lat_lon_box(g);
    let prints = super::overture::buildings(bbox, &p.stop)?;
    p.step.store(1, Ordering::Relaxed);
    let mut ground = on_map(g, &zone, &prints);
    let mut why = None;
    if opt.heights && ground.iter().any(|x| x.height.is_none() && x.floors.is_none()) {
        match super::heights::Heights::load(bbox, &p.stop) {
            Ok(h) => {
                for x in ground.iter_mut() {
                    let inside: Vec<_> = samples(&x.rings, 50).into_iter().map(|q| g.lat_lon(q)).collect();
                    x.estimate = h.of(&inside);
                }
            }
            Err(e) => why = Some(e),
        }
    }
    p.step.store(2, Ordering::Relaxed);
    if p.stop.load(Ordering::Relaxed) {
        return Err(String::new());
    }
    let mut f = lay_out(ground, site.clone(), opt);
    if let Some((models, front)) = shelf {
        let s = Shelf::read(&models, front, &p.stop);
        (f.lots, f.empty) = s.fill(std::mem::take(&mut f.lots), &site, opt);
        f.shelf = Some(s.items.len());
    }
    f.no_heights = why;
    Ok(f)
}

/// The footprints whose middle is in the zone, on the map.
fn on_map(g: &Georef, zone: &Zone, prints: &[Footprint]) -> Vec<Ground> {
    let place = |r: &Vec<(f64, f64)>| -> Vec<DVec2> { r.iter().map(|p| g.world(p.0, p.1)).collect() };
    prints
        .iter()
        .filter_map(|f| {
            let outer = poly::clean(&place(&f.outer), 0.35, 6.0)?;
            if !zone.holds(poly::centroid(&outer)) || matches!(f.class.as_str(), "roof" | "carport") {
                return None;
            }
            let mut rings = vec![outer];
            rings.extend(f.holes.iter().filter_map(|h| poly::clean(&place(h), 0.35, 6.0)).filter(|h| poly::area(h).abs() > 4.0));
            for (i, r) in rings.iter_mut().enumerate() {
                if (poly::area(r) > 0.0) != (i == 0) {
                    r.reverse();
                }
            }
            if !poly::simple(&rings) {
                rings.truncate(1);
                if !poly::simple(&rings) {
                    rings[0] = poly::hull(&rings[0]);
                }
            }
            Some(Ground { rings, seed: crate::geo::fetch::fnv(f.id.as_bytes()), height: f.height, estimate: None, floors: f.floors, class: f.class.clone(), subtype: f.subtype.clone() })
        })
        .collect()
}

/// Buildings' outlines found by where they are.
#[derive(Default)]
struct Near {
    cells: HashMap<(i64, i64), Vec<usize>>,
}

const CELL: f64 = 25.0;

impl Near {
    fn add(&mut self, i: usize, r: &[DVec2]) {
        let (lo, hi) = r.iter().fold((DVec2::splat(f64::MAX), DVec2::splat(f64::MIN)), |(a, b), p| (a.min(*p), b.max(*p)));
        for x in (lo.x / CELL).floor() as i64..=(hi.x / CELL).floor() as i64 {
            for y in (lo.y / CELL).floor() as i64..=(hi.y / CELL).floor() as i64 {
                self.cells.entry((x, y)).or_default().push(i);
            }
        }
    }

    fn at(&self, p: DVec2) -> &[usize] {
        self.cells.get(&((p.x / CELL).floor() as i64, (p.y / CELL).floor() as i64)).map(Vec::as_slice).unwrap_or(&[])
    }
}

/// How far a wall can be seen across to a street, and how far from it anything stands.
const SIGHT: f64 = 16.0;

/// Lay the footprints out as houses on the map.
pub fn lay_out(ground: Vec<Ground>, mut site: Site, opt: &Options) -> Found {
    let mut out = Found::default();
    let before = site.clone();
    let ground = if opt.to_street && before.has_roads() { lined_up(ground, &before, opt, &mut out) } else { ground };
    let mut kept: Vec<(Ground, Vec<Vec<DVec2>>)> = Vec::new();
    for g in ground {
        if poly::area(&g.rings[0]).abs() < opt.smallest {
            out.small += 1;
            continue;
        }
        match site.fit(&g.rings) {
            Ok(rings) => {
                site.add_building(&rings);
                kept.push((g, rings));
            }
            // (two outlines of one building in the data itself are not the map's doing)
            Err(Out::Taken) => out.taken += usize::from(before.fit(&g.rings) == Err(Out::Taken)),
            Err(Out::Road) => out.road += 1,
        }
    }
    let mut near = Near::default();
    for (i, (_, r)) in kept.iter().enumerate() {
        near.add(i, &r[0]);
    }
    let roads = before.has_roads();
    for (i, (g, rings)) in kept.iter().enumerate() {
        let r = &rings[0];
        let n = r.len();
        // what each wall looks onto: a street, a neighbour, or open ground, and how far
        let mut looks: Vec<(Side, f64, f64)> = Vec::with_capacity(n);
        for k in 0..n {
            let (a, b) = (r[k], r[(k + 1) % n]);
            let d = (b - a).normalize_or_zero();
            let away = DVec2::new(d.y, -d.x);
            let mid = (a + b) * 0.5;
            let mut free = SIGHT;
            let mut street = false;
            let mut s = 0.4;
            while s < SIGHT {
                let p = mid + away * s;
                if roads && before.paved(p) {
                    street = true;
                    free = s;
                    break;
                }
                if before.taken(p) || near.at(p).iter().any(|j| *j != i && poly::inside_shape(&kept[*j].1, p)) || poly::inside_shape(rings, p) {
                    free = s;
                    break;
                }
                s += 0.4;
            }
            let side = if street { Side::Front } else if free < 1.3 { Side::Party } else { Side::Back };
            looks.push((side, free, a.distance(b)));
        }
        // (no roads on the map yet, or none near: the widest open side is the front; but not
        // of a hut at the back of a plot)
        let seen = looks.iter().any(|l| l.0 == Side::Front && l.2 >= 2.2);
        if !seen && !(roads && (crowded(&looks) || poly::area(r).abs() < 45.0)) {
            if let Some(k) = (0..n).filter(|k| looks[*k].1 >= 7.0 && looks[*k].2 >= 2.5).max_by(|a, b| (looks[*a].1 * 4.0 + looks[*a].2.min(12.0)).total_cmp(&(looks[*b].1 * 4.0 + looks[*b].2.min(12.0)))) {
                looks[k].0 = Side::Front;
            }
        }
        let sides: Vec<Side> = looks.iter().map(|l| l.0).collect();
        let front: f64 = looks.iter().filter(|l| l.0 == Side::Front).map(|l| l.2).sum();
        let area = poly::area(r).abs();
        let chance = |salt: u64| crate::mapgen::buildings::chance(g.seed as i64, opt.seed, salt);
        let said = g.height.or(g.floors.map(|f| f as f64 * 3.0 + 0.4));
        match (said, g.estimate) {
            (Some(_), _) => out.known += 1,
            (None, Some(_)) => out.estimated += 1,
            _ => out.guessed += 1,
        }
        let (floors, height) = storeys(g, area, front > 0.0, chance(3) * 100.0 < opt.two_floors as f64, chance(4));
        let kind = kind_of(g, area, floors, front, chance(5) * 100.0 < opt.shops as f64 * if looks.iter().filter(|l| l.0 == Side::Front && l.2 > 4.0).count() > 1 { 2.5 } else { 1.0 });
        let at = r[0];
        out.lots.push(Lot { at, house: House { rings: rings.iter().map(|r| r.iter().map(|p| *p - at).collect()).collect(), sides, kind, floors, height, seed: g.seed ^ opt.seed }, object: None });
    }
    out
}

/// The footprints brought up to their streets, but for those that would not be put anyway.
fn lined_up(ground: Vec<Ground>, site: &Site, opt: &Options, out: &mut Found) -> Vec<Ground> {
    let mut seen = site.clone();
    let mut keep = Vec::new();
    for g in ground {
        if poly::area(&g.rings[0]).abs() < opt.smallest {
            out.small += 1;
        } else if seen.mostly_taken(&g.rings) {
            // (one building outlined twice in the data must not become two side by side)
            out.taken += usize::from(site.mostly_taken(&g.rings));
        } else if site.paved(poly::centroid(&g.rings[0])) {
            out.road += 1;
        } else {
            seen.add_building(&g.rings);
            keep.push(g);
        }
    }
    let pieces: Vec<Piece> = keep.iter().map(|g| Piece::of_rings(&g.rings)).collect();
    let moves = align::to_streets(site, &pieces, opt.reach, true);
    keep.into_iter()
        .zip(moves)
        .filter_map(|(mut g, m)| {
            if let Some(m) = m.to {
                g.rings = g.rings.iter().map(|r| r.iter().map(|p| m.of(*p)).collect()).collect();
            }
            // (brought up to where the map has it already)
            if m.met || site.mostly_taken(&g.rings) {
                out.taken += 1;
                return None;
            }
            Some(g)
        })
        .collect()
}

/// Whether a building has something close on every side: one at the back of a plot.
fn crowded(looks: &[(Side, f64, f64)]) -> bool {
    looks.iter().all(|l| l.1 < SIGHT - 0.5 || l.2 < 2.5)
}

/// Its storeys and its height to the roof.
fn storeys(g: &Ground, area: f64, front: bool, two: bool, vary: f64) -> (u32, f64) {
    if let Some(h) = g.height {
        let n = g.floors.unwrap_or(if h < 4.8 { 1 } else { (h / 3.0).round() as u32 }).clamp(1, 40);
        return (n, (h - 0.45).max(n as f64 * 2.6));
    }
    if let Some(n) = g.floors {
        return (n.clamp(1, 40), n.clamp(1, 40) as f64 * 2.95 + 0.2);
    }
    if let Some(h) = g.estimate {
        // (an estimate from space tells one storey from three, not 3 m from 3.4)
        let n = if h < 5.2 { 1 } else { ((h / 3.05).round() as u32).max(2) };
        let n = if area < 45.0 { n.min(2) } else { n };
        return (n, n as f64 * 2.95 + 0.1 + 0.35 * vary);
    }
    let n = if two && front && area > 40.0 { 2 } else { 1 };
    (n, if !front && area < 40.0 { 2.6 } else { n as f64 * 2.95 + 0.1 + 0.4 * vary })
}

fn kind_of(g: &Ground, area: f64, floors: u32, front: f64, shop: bool) -> Kind {
    let (c, s) = (g.class.as_str(), g.subtype.as_str());
    if matches!(c, "industrial" | "warehouse" | "hangar" | "factory" | "manufacture" | "barn" | "garages") || s == "industrial" {
        return Kind::Shed;
    }
    if matches!(c, "retail" | "commercial" | "supermarket" | "kiosk") || s == "commercial" {
        return if area > 900.0 { Kind::Shed } else if floors >= 4 { Kind::Flats } else { Kind::Shop };
    }
    if floors >= 4 || (matches!(c, "apartments") && floors >= 2) {
        return Kind::Flats;
    }
    if c.is_empty() && s.is_empty() && area > 700.0 && floors <= 3 {
        return Kind::Shed;
    }
    if c.is_empty() && shop && front >= 3.0 { Kind::Shop } else { Kind::House }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ground(x: f64, y: f64, w: f64, h: f64, seed: u64) -> Ground {
        Ground { rings: vec![vec![DVec2::new(x, y), DVec2::new(x + w, y), DVec2::new(x + w, y + h), DVec2::new(x, y + h)]], seed, height: None, estimate: None, floors: None, class: String::new(), subtype: String::new() }
    }

    fn block() -> Vec<Ground> {
        // ten houses wall to wall, reaching half a metre into the street, a hut behind one
        let mut v: Vec<Ground> = (0..10).map(|i| ground(-43.0 + i as f64 * 8.66, 5.5, 8.6, 16.0, i + 1)).collect();
        v.push(ground(-40.0, 26.0, 4.0, 5.0, 77));
        v
    }

    #[test]
    fn a_row_of_houses_faces_the_street_with_blind_walls_between() {
        let f = lay_out(block(), Site::street(6.0), &Options { to_street: false, ..Default::default() });
        assert_eq!((f.lots.len(), f.taken, f.road, f.guessed), (11, 0, 0, 11));
        for l in &f.lots[1..9] {
            let mut round = l.house.sides.clone();
            let first = round.iter().position(|s| *s == Side::Front).unwrap();
            round.rotate_left(first);
            assert_eq!(round, [Side::Front, Side::Party, Side::Back, Side::Party], "{l:?}");
            let r = &l.rings()[0];
            assert!(r.iter().all(|p| p.y >= 6.0 - 1e-6), "built up to the street and no further");
            assert!(l.house.height >= 2.9 && l.house.height < 7.0);
        }
        assert!(f.lots[10].house.sides.iter().all(|s| *s != Side::Front), "the hut at the back has no front: {:?}", f.lots[10].house.sides);
    }

    /// `BARRIO_OUT=dir` writes a street of houses there as triangles, to look at.
    #[test]
    fn a_street_to_look_at() {
        let mut v: Vec<Ground> = Vec::new();
        let mut x = -76.0;
        for (i, w) in [8.66, 8.4, 10.0, 6.0, 8.66, 17.3, 8.66, 5.0, 8.66, 12.0, 8.66, 8.66, 20.0, 8.66].iter().enumerate() {
            let d = 13.0 + (i * 7 % 9) as f64;
            v.push(ground(x, 5.6, w - 0.06, d, crate::geo::fetch::fnv(&[i as u8, 3])));
            v.push(ground(-x - w, -5.6 - d, w - 0.06, d, crate::geo::fetch::fnv(&[i as u8, 9])));
            x += w;
        }
        v[4].estimate = Some(6.4);
        v[10].height = Some(19.0);
        v[13].estimate = Some(6.1);
        v[24].class = "warehouse".into();
        v[24].height = Some(6.5);
        let f = lay_out(v, Site::street(6.0), &Options { shops: 25, to_street: false, ..Default::default() });
        assert_eq!(f.lots.len(), 28);
        let Ok(dir) = std::env::var("BARRIO_OUT") else { return };
        let mut out: Vec<u8> = Vec::new();
        for l in &f.lots {
            let t = l.house.build().triangles(30.0);
            for i in &t.indices {
                let (p, u) = (t.positions[*i as usize], t.uvs[*i as usize]);
                for k in [p.x + l.at.x as f32, p.y + l.at.y as f32, p.z, u.x, u.y] {
                    out.extend(k.to_le_bytes());
                }
            }
        }
        std::fs::write(format!("{dir}/barrio.tri"), out).unwrap();
    }

    /// What the user asked for: the zone marked again, or over houses of the map, puts
    /// nothing twice.
    #[test]
    fn the_same_zone_again_adds_nothing() {
        let first = lay_out(block(), Site::street(6.0), &Options { to_street: false, ..Default::default() });
        let mut site = Site::street(6.0);
        for l in &first.lots {
            site.add_building(&l.rings());
        }
        let again = lay_out(block(), site.clone(), &Options { to_street: false, ..Default::default() });
        assert_eq!((again.lots.len(), again.taken), (0, 11));
        // a new one beside them still goes in
        let mut more = block();
        more.push(ground(43.7, 6.2, 9.0, 12.0, 99));
        let again = lay_out(more, site, &Options { to_street: false, ..Default::default() });
        assert_eq!((again.lots.len(), again.taken), (1, 11));
    }

    #[test]
    fn heights_are_measured_then_estimated_then_guessed() {
        let mut v = vec![ground(-20.0, 6.5, 9.0, 12.0, 1), ground(0.0, 6.5, 9.0, 12.0, 2), ground(20.0, 6.5, 9.0, 12.0, 3), ground(35.0, 6.5, 9.0, 12.0, 4)];
        v[0].height = Some(12.4);
        v[1].estimate = Some(3.9);
        v[2].estimate = Some(6.3);
        v[3].floors = Some(9);
        let f = lay_out(v, Site::street(6.0), &Options { to_street: false, ..Default::default() });
        assert_eq!((f.known, f.estimated, f.guessed), (2, 2, 0));
        let got: Vec<_> = f.lots.iter().map(|l| (l.house.floors, l.house.kind)).collect();
        assert_eq!(got.iter().map(|g| g.0).collect::<Vec<_>>(), [4, 1, 2, 9]);
        assert_eq!((got[0].1, got[3].1), (Kind::Flats, Kind::Flats));
        assert!((f.lots[0].house.height + 0.45 - 12.4).abs() < 1e-9);
    }

    #[test]
    fn with_no_street_the_open_side_is_the_front() {
        let f = lay_out(vec![ground(0.0, 0.0, 9.0, 12.0, 1), ground(9.0, 0.0, 9.0, 12.0, 2)], Site::default(), &Options { to_street: false, ..Default::default() });
        for l in &f.lots {
            assert_eq!(l.house.sides.iter().filter(|s| **s == Side::Front).count(), 1);
        }
    }

    #[test]
    fn a_zone_drawn_any_way_round_holds_its_inside() {
        let along = DVec2::from_angle(0.7);
        let (a, b) = (DVec2::new(100.0, 50.0), DVec2::new(20.0, 90.0));
        for z in [Zone::new(a, b, along), Zone::new(b, a, along)] {
            assert!(z.holds((a + b) * 0.5) && z.holds(a.lerp(b, 0.01)) && !z.holds(a + (a - b) * 0.1));
            let c = z.corners();
            assert!(c[2].distance(if z.at == a { b } else { a }) < 1e-9);
            assert!((poly::area(&c).abs() - z.area()).abs() < 1e-6);
        }
    }
}
