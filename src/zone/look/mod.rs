//! The neighbourhood look: houses as the suburbs of Buenos Aires have them. Low, built up to
//! the sidewalk and wall to wall, with flat roofs behind a parapet and a water tank on top,
//! blind walls towards the neighbours. Their fronts are photographs of real ones (houses,
//! shops, factories, flats), straightened and cleaned, all on six sheets, so a street of them
//! costs the game six textures; which one a building has follows from the length of its wall,
//! its height and its number.

mod fronts;
pub mod old;

use std::path::Path;

use fronts::{Blank, BLANKS, FRONTS, SIDE};
use glam::{DVec2, DVec3, Vec2};
use openmapper_mesh::{Face, Material, Mesh, Model, Part};
use sha2::{Digest, Sha256};

use crate::building_gen::poly;
use crate::editable;
use crate::install::Roots;

/// The sheets' files, by day and by night.
const FILES: [(&str, &str); 7] = [
    ("barrio_v5a.dds", "barrio_v5a_noche.dds"),
    ("barrio_v5b.dds", "barrio_v5b_noche.dds"),
    ("barrio_v5c.dds", "barrio_v5c_noche.dds"),
    ("barrio_v5d.dds", "barrio_v5d_noche.dds"),
    ("barrio_v5e.dds", "barrio_v5e_noche.dds"),
    ("barrio_v5f.dds", "barrio_v5f_noche.dds"),
    ("barrio_v5g.dds", "barrio_v5g_noche.dds"),
];
/// The first of them as 0.7.3 to 0.7.5 named them, and which each is: the same pictures.
const BEFORE: [(&str, usize); 12] = [
    ("barrio_v2a.dds", 0), ("barrio_v2b.dds", 1),
    ("barrio_v3a.dds", 0), ("barrio_v3b.dds", 1), ("barrio_v3c.dds", 2), ("barrio_v3d.dds", 3),
    ("barrio_v4a.dds", 0), ("barrio_v4b.dds", 1), ("barrio_v4c.dds", 2), ("barrio_v4d.dds", 3), ("barrio_v4e.dds", 4), ("barrio_v4f.dds", 5),
];
const PICTURES: [(&[u8], &[u8]); 7] = [
    (include_bytes!("../../../assets/barrio/barrio_a.jpg"), include_bytes!("../../../assets/barrio/barrio_a_noche.jpg")),
    (include_bytes!("../../../assets/barrio/barrio_b.jpg"), include_bytes!("../../../assets/barrio/barrio_b_noche.jpg")),
    (include_bytes!("../../../assets/barrio/barrio_c.jpg"), include_bytes!("../../../assets/barrio/barrio_c_noche.jpg")),
    (include_bytes!("../../../assets/barrio/barrio_d.jpg"), include_bytes!("../../../assets/barrio/barrio_d_noche.jpg")),
    (include_bytes!("../../../assets/barrio/barrio_e.jpg"), include_bytes!("../../../assets/barrio/barrio_e_noche.jpg")),
    (include_bytes!("../../../assets/barrio/barrio_f.jpg"), include_bytes!("../../../assets/barrio/barrio_f_noche.jpg")),
    (include_bytes!("../../../assets/barrio/barrio_g.jpg"), include_bytes!("../../../assets/barrio/barrio_g_noche.jpg")),
];
/// Who took the photographs, written beside them.
const AUTHORS: (&str, &str) = ("barrio_autores.txt", include_str!("../../../assets/barrio/AUTORES.txt"));
/// (changes when what is made changes: part of every building's name)
const VERSION: u32 = 5;

/// What a front is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    /// A house from the ground to its top.
    House,
    Shop,
    Works,
    /// One storey over a house or a shop.
    Upper,
    /// Of a block of flats: its ground floor, a storey, two storeys.
    Entrance,
    Storey,
    Storeys,
    /// A block of offices, all of it.
    Offices,
    /// A window alone, for the walls towards the yard.
    Rear,
}

/// A front on a sheet, or a part of one.
#[derive(Debug)]
pub struct Front {
    pub name: &'static str,
    pub sheet: usize,
    /// Its left upper corner, width and height (texels).
    pub at: [u32; 4],
    /// What it measures (m).
    pub w: f64,
    pub h: f64,
    pub role: Role,
    /// Its garage gate: the middle from the left, the width (m).
    pub gate: Option<(f64, f64)>,
    /// It has writing on it: never shown mirrored.
    pub text: bool,
    /// The photograph it is from.
    pub photo: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    House,
    Shop,
    Flats,
    Shed,
}

/// What a wall looks onto.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    /// The street.
    Front,
    /// A neighbour's wall, or a gap no one can walk through.
    Party,
    /// A yard.
    Back,
}

/// Everything a building of this look is made from.
#[derive(Debug, Clone)]
pub struct House {
    /// Its footprint (local metres; outer ring counter-clockwise, courtyards clockwise).
    pub rings: Vec<Vec<DVec2>>,
    /// What each wall of the outer ring looks onto (from corner i to the next).
    pub sides: Vec<Side>,
    pub kind: Kind,
    pub floors: u32,
    /// Its height up to the roof (m), the parapet on top of it.
    pub height: f64,
    /// A number of its own: colour, doors, tank follow from it.
    pub seed: u64,
}

const PARAPET: f64 = 0.45;
const SINK: f64 = 1.5;
/// The least a factory's front is tall (m): lower ones are estimates that missed.
const WORKS: f64 = 5.2;

fn mix(seed: u64, salt: u64) -> f64 {
    crate::mapgen::buildings::chance(seed as i64, 0x4152, salt)
}

fn pick(seed: u64, salt: u64, n: usize) -> usize {
    ((mix(seed, salt) * n as f64) as usize).min(n - 1)
}

/// A place on a sheet: its corner and size (0..1), a little inside its edges.
type Spot = ([f32; 2], [f32; 2]);

fn spot(sheet: usize, at: [u32; 4]) -> Spot {
    let (s, i) = (SIDE[sheet], 0.75);
    ([(at[0] as f32 + i) / s, (at[1] as f32 + i) / s], [(at[2] as f32 - 2.0 * i) / s, (at[3] as f32 - 2.0 * i) / s])
}

/// A front on a stretch of a wall: which one, from where to where (m), how much of its width
/// is shown, mirrored or not.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Piece {
    front: usize,
    s: (f64, f64),
    shown: f64,
    flip: bool,
}

/// The fronts of `list` that fill a wall `len` long one beside the other, with as little
/// stretching as there is, no photograph twice running.
fn fill(list: &[usize], len: f64, seed: u64, salt: u64) -> Vec<Piece> {
    let mut best: Option<(f64, Vec<usize>)> = None;
    for t in 0..28u64 {
        let mut row: Vec<usize> = Vec::new();
        let mut sum = 0.0;
        while sum < len * 0.86 && row.len() < 40 {
            let last = row.last().map(|f| FRONTS[*f].photo);
            let room = len - sum;
            // (one that ends the row well rather than any)
            let ok: Vec<usize> = list.iter().copied().filter(|f| Some(FRONTS[*f].photo) != last && FRONTS[*f].w < room * 1.22 + 0.2).collect();
            let from = if ok.is_empty() { list } else { &ok[..] };
            let Some(f) = (!from.is_empty()).then(|| from[pick(seed, salt ^ (t * 64 + row.len() as u64 + 1) << 8, from.len())]) else { break };
            row.push(f);
            sum += FRONTS[f].w;
        }
        if row.is_empty() {
            break;
        }
        let twice = row.windows(2).filter(|w| FRONTS[w[0]].photo == FRONTS[w[1]].photo).count() as f64;
        // (within a tenth there is nothing to choose between them: chance does)
        let cost = ((len / sum).ln().abs() - 0.1).max(0.0) + 0.3 * twice + 0.02 * mix(seed, salt ^ t << 20);
        if best.as_ref().is_none_or(|b| cost < b.0) {
            best = Some((cost, row));
        }
    }
    let Some((_, row)) = best else { return Vec::new() };
    let by = len / row.iter().map(|f| FRONTS[*f].w).sum::<f64>();
    let mut s = 0.0;
    row.iter().enumerate().map(|(i, f)| {
        let e = s + FRONTS[*f].w * by;
        let flip = !FRONTS[*f].text && pick(seed, salt ^ (i as u64 + 1) << 4, 2) == 1;
        // (what would be squeezed too thin is cut instead; not through a word)
        let shown = if FRONTS[*f].text { 1.0 } else { (by / 0.78).min(1.0) };
        let p = Piece { front: *f, s: (s, e), shown, flip };
        s = e;
        p
    }).collect()
}

struct Maker {
    mesh: Mesh,
    sheet: usize,
}

impl Maker {
    /// A flat face; `at` gives each corner's place in the picture (0..1 across, 0..1 up).
    fn face(&mut self, pts: &[DVec3], (o, s): Spot, at: &[(f64, f64)]) {
        let uvs = at.iter().map(|(u, v)| Vec2::new(o[0] + s[0] * u.clamp(0.0, 1.0) as f32, o[1] + s[1] * (1.0 - v.clamp(0.0, 1.0)) as f32)).collect();
        let v = pts.iter().map(|p| self.mesh.add_vertex(p.as_vec3())).collect();
        self.mesh.faces.push(Face::new(v, uvs, 0));
    }

    /// An upright rectangle on the wall a → b, from `s.0` to `s.1` along it and `z.0` to `z.1`
    /// up, showing the picture from `u.0` to `u.1` across and `v.0` to `v.1` of its height.
    #[allow(clippy::too_many_arguments)]
    fn panel(&mut self, a: DVec2, b: DVec2, s: (f64, f64), z: (f64, f64), on: Spot, u: (f64, f64), v: (f64, f64)) {
        let d = (b - a).normalize_or_zero();
        let (p, q) = (a + d * s.0, a + d * s.1);
        self.face(&[p.extend(z.0), q.extend(z.0), q.extend(z.1), p.extend(z.1)], on, &[(u.0, v.0), (u.1, v.0), (u.1, v.1), (u.0, v.1)]);
    }

    fn blank(&self, b: Blank) -> Spot {
        spot(self.sheet, BLANKS[self.sheet][b as usize])
    }

    /// Bare wall, in pieces about 4 m long and 3.2 m high.
    fn bare(&mut self, a: DVec2, b: DVec2, s: (f64, f64), z: (f64, f64), what: Blank) {
        let (n, m) = (((s.1 - s.0) / 4.0).round().max(1.0) as usize, ((z.1 - z.0) / 3.2).round().max(1.0) as usize);
        let on = self.blank(what);
        for i in 0..n {
            for k in 0..m {
                let at = |r: (f64, f64), i: usize, n: usize| (r.0 + (r.1 - r.0) * i as f64 / n as f64, r.0 + (r.1 - r.0) * (i + 1) as f64 / n as f64);
                let zz = at(z, k, m);
                self.panel(a, b, at(s, i, n), zz, on, if (i + k) % 2 == 1 { (1.0, 0.0) } else { (0.0, 1.0) }, (0.0, ((zz.1 - zz.0) / 3.2).min(1.0)));
            }
        }
    }

    /// Fronts side by side on a wall, their pictures from `v.0` to `v.1` of their height.
    fn show(&mut self, a: DVec2, b: DVec2, pieces: &[Piece], z: (f64, f64), v: (f64, f64)) {
        for p in pieces {
            let f = &FRONTS[p.front];
            // (a factory's upper wall is cut rather than squeezed)
            let up = if f.role == Role::Works { v.0 + (v.1 - v.0) * ((z.1 - z.0) / (f.h * 0.88)).min(1.0) } else { v.1 };
            let u = if p.flip { (1.0, 1.0 - p.shown) } else { (0.0, p.shown) };
            self.panel(a, b, p.s, z, spot(f.sheet, f.at), u, (v.0, up));
        }
    }
}

impl House {
    /// The name of what it makes: the same for the same building.
    pub fn key(&self) -> String {
        let mut h = Sha256::new();
        h.update(b"barrio");
        h.update(VERSION.to_le_bytes());
        for r in &self.rings {
            h.update((r.len() as u32).to_le_bytes());
            for p in r {
                h.update(((p.x * 100.0).round() as i64).to_le_bytes());
                h.update(((p.y * 100.0).round() as i64).to_le_bytes());
            }
        }
        h.update(self.sides.iter().map(|s| *s as u8).collect::<Vec<_>>());
        h.update([self.kind as u8, self.floors as u8]);
        h.update(((self.height * 100.0).round() as i64).to_le_bytes());
        h.update(self.seed.to_le_bytes());
        h.finalize()[..6].iter().map(|b| format!("{b:02x}")).collect()
    }

    /// Up to its roof (m).
    fn top(&self) -> f64 {
        let area: f64 = self.rings.first().map_or(0.0, |r| poly::area(r).abs());
        // (what an estimate from space makes 3 m of is no factory's height)
        if self.kind == Kind::Shed && area > 160.0 { self.height.max(WORKS + 1.6 * mix(self.seed, 30)) } else { self.height }
    }

    /// Which of the sheets it is on (all of a building's walls are on one): each about as
    /// often as it has fronts for a building like it.
    pub(crate) fn sheet(&self) -> usize {
        let share: [f64; 7] = match self.kind {
            Kind::Shop if self.floors > 2 => [0.1, 0.0, 0.17, 0.17, 0.15, 0.15, 0.26],
            Kind::Shop => [0.1, 0.04, 0.17, 0.17, 0.11, 0.11, 0.3],
            Kind::House => [0.09, 0.03, 0.2, 0.2, 0.24, 0.24, 0.0],
            Kind::Shed => [0.16, 0.0, 0.13, 0.13, 0.14, 0.14, 0.3],
            // (the ground floors of most are broad ones)
            Kind::Flats if self.broadest() >= 7.5 => [0.12, 0.0, 0.1, 0.12, 0.31, 0.31, 0.04],
            Kind::Flats if self.broadest() >= 5.0 => [0.3, 0.0, 0.0, 0.0, 0.35, 0.35, 0.0],
            Kind::Flats => [1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
        };
        let mut at = mix(self.seed, 31);
        for (i, s) in share.iter().enumerate() {
            if at < *s {
                return i;
            }
            at -= s;
        }
        0
    }

    /// Its longest wall on the street (m).
    fn broadest(&self) -> f64 {
        let Some(r) = self.rings.first() else { return 0.0 };
        (0..r.len()).filter(|i| self.sides.get(*i) == Some(&Side::Front)).map(|i| r[i].distance(r[(i + 1) % r.len()])).fold(0.0, f64::max)
    }

    /// The fronts of a role for a wall `h` tall: those whose own height is near it.
    fn list(&self, role: Role, h: f64, sheet: usize) -> Vec<usize> {
        let all = |ok: &dyn Fn(f64) -> bool| -> Vec<usize> { FRONTS.iter().enumerate().filter(|(_, f)| f.sheet == sheet && f.role == role && ok(h / f.h)).map(|(i, _)| i).collect() };
        let near = all(&|r| (0.76..1.3).contains(&r));
        if near.is_empty() { all(&|_| true) } else { near }
    }

    /// What stands on a front wall `len` long: the pieces, from where to where they reach up
    /// (m), and which part of their pictures' height is shown.
    fn front(&self, i: usize, len: f64) -> Vec<(Vec<Piece>, (f64, f64), (f64, f64))> {
        let (seed, sheet, h) = (self.seed, self.sheet(), self.top() + PARAPET);
        let salt = 1000 * (i as u64 + 1);
        let n = self.floors.max(1) as usize;
        let whole = |list: Vec<usize>| vec![(fill(&list, len, seed, salt), (0.0, h), (0.0, 1.0))];
        // the storeys over a ground floor `g` tall, each with its own row
        let over = |g: f64, n: usize, role: Role, own: Option<usize>| -> Vec<(Vec<Piece>, (f64, f64), (f64, f64))> {
            let up = (h - g) / n as f64;
            let mut list = self.list(role, up, sheet);
            // (those of the very building the ground floor is of, where there are any)
            if list.iter().any(|f| Some(FRONTS[*f].photo) == own) && pick(seed, 48, 3) > 0 {
                list.retain(|f| Some(FRONTS[*f].photo) == own);
            }
            // (one over the other as they are built: the same windows)
            let row = fill(&list, len, seed, salt + 7);
            (0..n).map(|k| (row.clone(), (g + up * k as f64, g + up * (k + 1) as f64), (0.0, 1.0))).collect()
        };
        match self.kind {
            Kind::Shed => whole(self.list(Role::Works, h, sheet)),
            Kind::Flats if n == 3 && sheet == 0 && (7.4..11.2).contains(&len) && pick(seed, 41, 3) > 0 => whole(self.list(Role::Offices, h, 0)),
            Kind::Flats => {
                let g = if n == 1 { h } else { (h / n as f64 * 1.1).clamp(3.0, 3.8) };
                let doors = self.list(Role::Entrance, g, sheet);
                let door = doors[pick(seed, 47, doors.len())];
                let w = FRONTS[door].w;
                let mut ground = Vec::new();
                // the way in, shops beside it where there is room
                let mut shops = self.list(Role::Shop, g, sheet);
                if sheet >= 4 {
                    // (its shops are tall ones: other ground floors as well)
                    shops.retain(|f| (0.76..1.3).contains(&(g / FRONTS[*f].h)));
                    shops.extend(doors.iter().copied().filter(|f| *f != door));
                }
                if len < w * 1.6 {
                    ground = fill(&[door], len, seed, salt);
                } else {
                    let rest = fill(&shops, len - w, seed, salt);
                    let before = pick(seed, 42 + salt, rest.len() + 1);
                    let mut s = 0.0;
                    for k in 0..=rest.len() {
                        if k == before {
                            ground.push(Piece { front: door, s: (s, s + w), shown: 1.0, flip: pick(seed, 43, 2) == 1 });
                            s += w;
                        }
                        if let Some(p) = rest.get(k) {
                            let l = p.s.1 - p.s.0;
                            ground.push(Piece { s: (s, s + l), ..*p });
                            s += l;
                        }
                    }
                }
                let mut out = vec![(ground, (0.0, g), (0.0, 1.0))];
                if n >= 5 && sheet == 0 && pick(seed, 44, 3) > 0 {
                    // two storeys to a picture; an odd one shows the lower half of it
                    let up = (h - g) / (n - 1) as f64;
                    let row = fill(&self.list(Role::Storeys, up * 2.0, 0), len, seed, salt + 7);
                    let mut k = 0;
                    while k < n - 1 {
                        let two = (n - 1 - k).min(2);
                        out.push((row.clone(), (g + up * k as f64, g + up * (k + two) as f64), (0.0, two as f64 / 2.0)));
                        k += two;
                    }
                } else if n > 1 {
                    out.extend(over(g, n - 1, Role::Storey, Some(FRONTS[door].photo)));
                }
                out
            }
            Kind::Shop | Kind::House => {
                let role = if self.kind == Kind::Shop { Role::Shop } else { Role::House };
                if n == 1 {
                    return whole(self.list(role, h, sheet));
                }
                // two storeys from one photograph, more often than not
                let tall: Vec<usize> = self.list(role, h, sheet).into_iter().filter(|f| (0.76..1.3).contains(&(h / FRONTS[*f].h))).collect();
                if !tall.is_empty() && mix(seed, 45) < 0.68 {
                    return whole(tall);
                }
                let g = (h - 2.75 * (n - 1) as f64).clamp(2.9, 4.0);
                let low: Vec<usize> = self.list(role, g, sheet).into_iter().filter(|f| FRONTS[*f].h < 5.2).collect();
                let mut out = vec![(fill(&low, len, seed, salt), (0.0, g), (0.0, 1.0))];
                out.extend(over(g, n - 1, Role::Upper, None));
                out
            }
        }
    }

    /// The photographs its fronts are from, so that no neighbour has the same.
    pub fn photos(&self) -> Vec<usize> {
        let Some(r) = self.rings.first() else { return Vec::new() };
        let mut out: Vec<usize> = (0..r.len()).filter(|i| self.sides.get(*i) == Some(&Side::Front)).map(|i| (i, r[i].distance(r[(i + 1) % r.len()]))).filter(|(_, l)| *l >= 2.2).flat_map(|(i, l)| self.front(i, l).into_iter().next()).flat_map(|f| f.0).map(|p| FRONTS[p.front].photo).collect();
        out.sort_unstable();
        out.dedup();
        out
    }

    pub fn build(&self) -> Mesh {
        let sheet = self.sheet();
        let mut m = Maker { mesh: Mesh::default(), sheet };
        let top = self.top();
        let blind = [Blank::Grey, Blank::White, Blank::Brick, Blank::Grey, Blank::Brick][pick(self.seed, 2, 5)];
        let blind = if self.kind == Kind::Shed && pick(self.seed, 3, 2) == 1 { Blank::Sheet } else { blind };
        for (ri, ring) in self.rings.iter().enumerate() {
            for i in 0..ring.len() {
                let (a, b) = (ring[i], ring[(i + 1) % ring.len()]);
                let len = a.distance(b);
                let side = if ri == 0 { self.sides.get(i).copied().unwrap_or(Side::Back) } else { Side::Back };
                // the footing, so that a slope does not show under it; the parapet's inner face
                let grey = m.blank(Blank::Grey);
                m.panel(a, b, (0.0, len), (-SINK, 0.0), grey, (0.0, 1.0), (0.0, 0.45));
                m.panel(b, a, (0.0, len), (top, top + PARAPET), grey, (0.0, 1.0), (0.6, 0.75));
                match side {
                    Side::Front if len >= 2.2 => {
                        for (pieces, z, v) in self.front(i, len) {
                            m.show(a, b, &pieces, z, v);
                        }
                    }
                    // (a bit of front too short for a door: plain, as a chamfer is)
                    Side::Front => m.bare(a, b, (0.0, len), (0.0, top + PARAPET), Blank::White),
                    Side::Back if len >= 3.4 && self.kind != Kind::Shed => {
                        let rear = FRONTS.iter().position(|f| f.role == Role::Rear && f.sheet == sheet).unwrap_or(0);
                        let (w, tall) = (FRONTS[rear].w, FRONTS[rear].h);
                        let n = self.floors.max(1) as usize;
                        let at = 0.4 + (len - w - 0.8) * mix(self.seed, 80 + i as u64);
                        let up = top / n as f64;
                        for s in [(0.0, at), (at + w, len)] {
                            m.bare(a, b, s, (0.0, top + PARAPET), blind);
                        }
                        // (the wall under and over each storey's window)
                        let mut from = 0.0;
                        for k in 0..n {
                            let sill = up * k as f64 + (up - tall).max(0.1) * 0.6;
                            m.bare(a, b, (at, at + w), (from, sill), blind);
                            let one = [Piece { front: rear, s: (at, at + w), shown: 1.0, flip: false }];
                            from = (sill + tall).min(top);
                            m.show(a, b, &one, (sill, from), (0.0, 1.0));
                        }
                        m.bare(a, b, (at, at + w), (from, top + PARAPET), blind);
                    }
                    _ => m.bare(a, b, (0.0, len), (0.0, top + PARAPET), blind),
                }
            }
        }
        self.roof(&mut m, top);
        if self.floors <= 3 && matches!(self.kind, Kind::House | Kind::Shop) && mix(self.seed, 9) < 0.65 {
            self.tank(&mut m, top);
        }
        let mut mesh = m.mesh;
        mesh.weld(1e-4);
        mesh
    }

    fn roof(&self, m: &mut Maker, z: f64) {
        let cell = m.blank(match self.kind {
            Kind::Shed => Blank::Zinc,
            Kind::Flats => Blank::Screed,
            _ => [Blank::Membrane, Blank::Terrace, Blank::Screed, Blank::Membrane][pick(self.seed, 6, 4)],
        });
        let (lo, hi) = self.rings[0].iter().fold((DVec2::splat(f64::MAX), DVec2::splat(f64::MIN)), |(a, b), p| (a.min(*p), b.max(*p)));
        let size = (hi - lo).max(DVec2::splat(0.1));
        let Some(t) = poly::triangulate(&self.rings, DVec2::X, &[]) else { return };
        for tri in &t.tris {
            let p = tri.map(|i| t.points[i]);
            m.face(&p.map(|q| q.extend(z)), cell, &p.map(|q| ((q.x - lo.x) / size.x, (q.y - lo.y) / size.y)));
        }
    }

    /// A water tank on its little stand, where the roof has room for it.
    fn tank(&self, m: &mut Maker, z: f64) {
        let to_edge = |p: DVec2| self.rings.iter().flat_map(|r| (0..r.len()).map(move |i| crate::roads::dist_to_segment(p, r[i], r[(i + 1) % r.len()]))).fold(f64::MAX, f64::min);
        let Some((room, c)) = super::site::samples(&self.rings, 40).into_iter().map(|p| (to_edge(p), p)).max_by(|a, b| a.0.total_cmp(&b.0)) else { return };
        if room < 1.1 {
            return;
        }
        let (r, foot, h) = (0.55, 0.5 + 0.7 * mix(self.seed, 10), 1.15);
        let ring = |r: f64, n: usize, turn: f64| -> Vec<DVec2> { (0..n).map(|i| c + DVec2::from_angle((i as f64 + turn) * std::f64::consts::TAU / n as f64) * r).collect() };
        for (pts, z0, z1, cell) in [(ring(0.75, 4, 0.5), z, z + foot, m.blank(Blank::Grey)), (ring(r, 8, 0.0), z + foot, z + foot + h, m.blank(Blank::Tank))] {
            let n = pts.len();
            for i in 0..n {
                let (a, b) = (pts[i], pts[(i + 1) % n]);
                m.panel(a, b, (0.0, a.distance(b)), (z0, z1), cell, (0.0, 1.0), (0.0, 1.0));
            }
            m.face(&pts.iter().map(|p| p.extend(z1)).collect::<Vec<_>>(), cell, &vec![(0.5, 0.92); n]);
        }
    }
}

fn there(tex: &Path) -> bool {
    FILES.iter().all(|(d, n)| tex.join(d).is_file() && tex.join(n).is_file())
}

/// One at a time: a map being opened may have its houses renewed while others are made.
static PAINTER: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// The sheets as files.
fn sheets() -> anyhow::Result<Vec<(&'static str, Vec<u8>)>> {
    std::thread::scope(|s| {
        let jobs: Vec<_> = FILES.iter().zip(PICTURES).flat_map(|((d, n), (day, night))| [(*d, day), (*n, night)]).map(|(name, jpg)| s.spawn(move || -> anyhow::Result<_> { Ok((name, crate::import3d::textures::dds_dxt(&image::load_from_memory(jpg)?.to_rgba8(), 0))) })).collect();
        jobs.into_iter().map(|j| j.join().unwrap_or_else(|_| Err(anyhow::anyhow!("a picture of the houses")))).collect()
    })
}

/// The shared pictures written beside the map's buildings, once.
pub fn write_pictures(roots: &Roots, map: &str) -> anyhow::Result<()> {
    let (dir, _) = editable::folder_of(roots, &crate::building_gen::rel_of(map, "x"));
    write_into(&dir.join("texture"))
}

fn write_into(tex: &Path) -> anyhow::Result<()> {
    let _one = PAINTER.lock().unwrap_or_else(|e| e.into_inner());
    if there(tex) {
        return Ok(());
    }
    std::fs::create_dir_all(tex)?;
    std::fs::write(tex.join(AUTHORS.0), AUTHORS.1)?;
    // (the tests make towns by the dozen: made once for all)
    static ONCE: std::sync::OnceLock<Vec<(&'static str, Vec<u8>)>> = std::sync::OnceLock::new();
    let made;
    let files = if cfg!(test) { ONCE.get_or_init(|| sheets().unwrap_or_default()) } else { made = sheets()?; &made };
    for (name, bytes) in files {
        // (whole or not at all: the editor or the game may be reading it)
        let part = tex.join(format!("{name}.part"));
        std::fs::write(&part, bytes)?;
        std::fs::rename(&part, tex.join(name))?;
    }
    Ok(())
}

fn source(name: &str, h: &House) -> editable::Source {
    let (day, night) = FILES[h.sheet()];
    let mat = Material { name: "Building".into(), color: [1.0; 4], texture: Some(day.into()), night_map: Some(night.into()), specular: [0.03; 3], ..Default::default() };
    editable::Source { name: name.into(), model: Model { parts: vec![Part::new("Building", h.build())], materials: vec![mat] }, collision: true, ..Default::default() }
}

/// Make the building, unless it is made already; its file as the map names it.
pub fn make(roots: &Roots, map: &str, h: &House) -> anyhow::Result<String> {
    let rel = crate::building_gen::rel_of(map, &h.key());
    if editable::is_editable(roots, &rel) && editable::sco_path(roots, &rel).is_some() {
        return Ok(rel);
    }
    editable::save(roots, &rel, &source(&format!("Casa {}", h.key()), h))?;
    Ok(rel)
}

/// Buildings standing about, each with a number that gives it other fronts than those near it.
/// `what` are the middles of their footprints on the map.
pub fn unlike_neighbours(houses: &mut [House], what: &[DVec2]) {
    const NEAR: f64 = 26.0;
    let cell = |p: DVec2| ((p.x / NEAR).floor() as i64, (p.y / NEAR).floor() as i64);
    let mut seen: std::collections::HashMap<(i64, i64), Vec<(DVec2, Vec<usize>)>> = Default::default();
    for (h, at) in houses.iter_mut().zip(what) {
        let (cx, cy) = cell(*at);
        let near: Vec<(f64, &Vec<usize>)> = (-1..=1).flat_map(|x| (-1..=1).map(move |y| (cx + x, cy + y))).filter_map(|k| seen.get(&k)).flatten().filter(|n| n.0.distance(*at) < NEAR).map(|n| (n.0.distance(*at), &n.1)).collect();
        let first = h.seed;
        let mut best = (f64::MAX, first, Vec::new());
        for t in 0..14u64 {
            h.seed = first.wrapping_add(t.wrapping_mul(0x9E37_79B9_7F4A_7C15));
            let mine = h.photos();
            // (the nearer the one alike, the worse)
            let bad: f64 = near.iter().map(|(d, o)| o.iter().filter(|p| mine.contains(p)).count() as f64 * (NEAR - d)).sum();
            if bad < best.0 {
                best = (bad, h.seed, mine);
            }
            if bad == 0.0 {
                break;
            }
        }
        h.seed = best.1;
        seen.entry((cx, cy)).or_default().push((*at, best.2));
    }
}

/// The houses a map has from before these fronts, given some of them; they keep their
/// names and places. `all`: each building's file, once, and where it stands. The files
/// of those changed.
pub fn renew(roots: &Roots, all: &[(String, DVec2)]) -> Vec<std::path::PathBuf> {
    use std::sync::atomic::{AtomicUsize, Ordering};
    let threads = std::thread::available_parallelism().map_or(2, |n| n.get()).clamp(1, 6);
    let next = AtomicUsize::new(0);
    let found: std::sync::Mutex<Vec<(usize, String, House)>> = Default::default();
    std::thread::scope(|s| {
        for _ in 0..threads {
            s.spawn(|| {
                loop {
                    let i = next.fetch_add(1, Ordering::Relaxed);
                    let Some((rel, _)) = all.get(i) else { break };
                    // (looked at as text first: most of a map's buildings may be new already)
                    let (dir, stem) = editable::folder_of(roots, rel);
                    let is_old = std::fs::read_to_string(dir.join(format!("{stem}.sco"))).is_ok() && std::fs::read(dir.join(format!("{stem}{}", editable::SUFFIX))).is_ok_and(|t| t.windows(old::MARKS[0].len()).any(|w| old::MARKS.iter().any(|m| w == m.as_bytes())));
                    if !is_old {
                        continue;
                    }
                    let Some(src) = editable::load(roots, rel) else { continue };
                    if let Some(h) = old::house_of(&src, u64::from_str_radix(stem.trim_start_matches('B'), 16).unwrap_or(1)) {
                        found.lock().unwrap_or_else(|e| e.into_inner()).push((i, src.name.clone(), h));
                    }
                }
            });
        }
    });
    let mut found = found.into_inner().unwrap_or_else(|e| e.into_inner());
    found.sort_by_key(|f| f.0);
    if found.is_empty() {
        return Vec::new();
    }
    let what: Vec<DVec2> = found.iter().map(|f| all[f.0].1).collect();
    let mut houses: Vec<House> = found.iter().map(|f| f.2.clone()).collect();
    unlike_neighbours(&mut houses, &what);
    let mut dirs: Vec<std::path::PathBuf> = found.iter().map(|f| editable::folder_of(roots, &all[f.0].0).0).collect();
    dirs.sort();
    dirs.dedup();
    for d in dirs {
        if let Err(e) = write_into(&d.join("texture")) {
            log::warn!("the houses' pictures: {e}");
            return Vec::new();
        }
    }
    let next = AtomicUsize::new(0);
    let done: std::sync::Mutex<Vec<std::path::PathBuf>> = Default::default();
    std::thread::scope(|s| {
        for _ in 0..threads {
            s.spawn(|| {
                loop {
                    let k = next.fetch_add(1, Ordering::Relaxed);
                    let (Some(f), Some(h)) = (found.get(k), houses.get(k)) else { break };
                    match editable::save(roots, &all[f.0].0, &source(&f.1, h)) {
                        Ok(()) => done.lock().unwrap_or_else(|e| e.into_inner()).extend(editable::sco_path(roots, &all[f.0].0)),
                        Err(e) => log::warn!("{}: {e}", all[f.0].0),
                    }
                }
            });
        }
    });
    done.into_inner().unwrap_or_else(|e| e.into_inner())
}

#[cfg(test)]
pub fn sheet_file(h: &House) -> &'static str {
    FILES[h.sheet()].0
}

/// The garage gate on the wall a face of a made building shows, if it has one: where across
/// the picture its two edges are, as the face's own `uvs` count. `tex`: its picture's file.
pub fn gate_on(tex: &str, mid: Vec2) -> Option<(f32, f32)> {
    if let Some(sheet) = FILES.iter().map(|f| f.0).position(|f| f.eq_ignore_ascii_case(tex)).or_else(|| BEFORE.iter().find(|f| f.0.eq_ignore_ascii_case(tex)).map(|f| f.1)) {
        return FRONTS.iter().filter(|f| f.sheet == sheet).find_map(|f| {
            let (x, w) = f.gate?;
            let (o, s) = spot(sheet, f.at);
            let inside = mid.x >= o[0] && mid.y >= o[1] && mid.x <= o[0] + s[0] && mid.y <= o[1] + s[1];
            inside.then(|| (o[0] + s[0] * ((x - w * 0.5) / f.w) as f32, o[0] + s[0] * ((x + w * 0.5) / f.w) as f32))
        });
    }
    tex.to_lowercase().starts_with("barrio").then(|| old::gate_on(mid)).flatten()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lot(w: f64, d: f64) -> House {
        House { rings: vec![vec![DVec2::ZERO, DVec2::new(w, 0.0), DVec2::new(w, d), DVec2::new(0.0, d)]], sides: vec![Side::Front, Side::Party, Side::Back, Side::Party], kind: Kind::House, floors: 1, height: 3.4, seed: 11 }
    }

    /// Every wall faces out and is covered once, the roof up.
    #[test]
    fn walls_face_out_and_the_roof_up() {
        for (kind, floors) in [(Kind::House, 1), (Kind::House, 2), (Kind::House, 3), (Kind::Shop, 1), (Kind::Shop, 2), (Kind::Flats, 3), (Kind::Flats, 6), (Kind::Flats, 11), (Kind::Shed, 1)] {
            for w in [2.0, 2.6, 4.5, 8.66, 26.0] {
                for seed in 0..12 {
                    let h = House { kind, floors, seed, height: 3.2 * floors as f64, ..lot(w, 20.0) };
                    let (m, top) = (h.build(), h.top());
                    assert!(m.is_valid());
                    let (lo, hi) = m.bounds().unwrap();
                    assert!((lo.z + 1.5).abs() < 1e-4 && hi.z >= (top + PARAPET) as f32 - 1e-3);
                    let c = glam::Vec3::new(w as f32 * 0.5, 10.0, 0.0);
                    let mut street = 0.0;
                    for f in 0..m.faces.len() {
                        let (n, p) = (m.face_normal(f), m.face_center(f));
                        assert!(m.faces[f].uvs.iter().all(|u| u.min_element() > 0.0 && u.max_element() < 1.0));
                        if p.z < top as f32 - 0.01 {
                            assert!(n.dot(p - c) > 0.0, "{kind:?} {w}: a wall at {p} faces {n}");
                        }
                        if n.y < -0.99 && p.y.abs() < 1e-3 && p.z > 0.0 {
                            street += m.face_area(f);
                        }
                    }
                    let want = (w * (top + PARAPET)) as f32;
                    assert!((street - want).abs() < want * 1e-3 + 0.01, "{kind:?} {w} {floors}: {street} of {want}");
                    let up: f32 = (0..m.faces.len()).filter(|f| m.face_normal(*f).z > 0.99 && (m.face_center(*f).z - top as f32).abs() < 1e-3).map(|f| m.face_area(f)).sum();
                    assert!((up - (w * 20.0) as f32).abs() < 0.1, "the roof covers it: {up}");
                }
            }
        }
    }

    #[test]
    fn the_same_house_has_the_same_name() {
        assert_eq!(lot(8.0, 20.0).key(), lot(8.0, 20.0).key());
        assert_ne!(lot(8.0, 20.0).key(), lot(8.1, 20.0).key());
        assert_ne!(lot(8.0, 20.0).key(), House { seed: 12, ..lot(8.0, 20.0) }.key());
    }

    /// The table and the pictures belong together; no front is stretched out of shape on the
    /// widths houses have; none with writing on it is mirrored.
    #[test]
    fn the_fronts_fit_their_walls() {
        for (k, (day, night)) in PICTURES.iter().enumerate() {
            let (d, n) = (image::load_from_memory(day).unwrap(), image::load_from_memory(night).unwrap());
            assert_eq!((d.width() as f32, d.height() as f32), (SIDE[k], SIDE[k]));
            assert_eq!(n.width() * 2, d.width());
            assert!(FRONTS.iter().filter(|f| f.sheet == k).map(|f| f.at).chain(BLANKS[k]).all(|a| a[2] > 60 && a[3] > 60 && a[0] + a[2] <= d.width() && a[1] + a[3] <= d.height()));
        }
        let mut photos = std::collections::HashSet::new();
        let (mut all, mut bad) = (0, 0);
        for (kind, floors) in [(Kind::House, 1), (Kind::House, 2), (Kind::Shop, 1), (Kind::Shop, 2), (Kind::Flats, 3), (Kind::Flats, 4), (Kind::Flats, 9), (Kind::Shed, 1)] {
            for seed in 0..2000u64 {
                let w = 3.0 + 14.0 * mix(seed, 5);
                let h = House { kind, floors, seed, height: 3.05 * floors as f64 - 0.1 + 1.2 * mix(seed, 6), ..lot(w, 18.0) };
                for (row, z, v) in h.front(0, w) {
                    assert!(row.windows(2).all(|p| (p[0].s.1 - p[1].s.0).abs() < 1e-9) && row[0].s.0 == 0.0 && (row.last().unwrap().s.1 - w).abs() < 1e-6);
                    for p in row {
                        let f = &FRONTS[p.front];
                        assert_eq!(f.sheet, h.sheet(), "one building, one sheet: {}", f.name);
                        assert!(!(p.flip && f.text), "{}", f.name);
                        photos.insert(f.photo);
                        let by = (p.s.1 - p.s.0) / (f.w * p.shown) / ((z.1 - z.0) / (f.h * (v.1 - v.0)));
                        all += 1;
                        let off = f.role != Role::Works && !(0.62..1.6).contains(&by);
                        bad += usize::from(off);
                    }
                }
            }
        }
        println!("SHOW {all} fronts, {bad} out of shape, {} of {} photographs", photos.len(), fronts::PHOTOS);
        println!("SHOW never seen: {:?}", FRONTS.iter().filter(|f| !photos.contains(&f.photo)).map(|f| f.name).collect::<Vec<_>>());
        assert!(bad * 25 < all && photos.len() == fronts::PHOTOS);
    }

    /// A row of houses: hardly one beside another of the same photograph.
    #[test]
    fn neighbours_are_unlike() {
        let mut row: Vec<House> = (0..120).map(|i| House { kind: if i % 8 == 3 { Kind::Shop } else { Kind::House }, floors: 1 + (i % 4 == 1) as u32, height: 3.3 + 2.95 * f64::from(i % 4 == 1), seed: i, ..lot(6.5 + (i % 5) as f64, 18.0) }).collect();
        let at: Vec<DVec2> = (0..120).map(|i| DVec2::new(9.0 * i as f64, 0.0)).collect();
        let alike = |r: &[House]| r.windows(2).filter(|w| { let b = w[1].photos(); w[0].photos().iter().any(|p| b.contains(p)) }).count();
        let before = alike(&row);
        unlike_neighbours(&mut row, &at);
        println!("SHOW alike side by side: {before}, then {}", alike(&row));
        assert!(alike(&row) == 0, "{} of 119", alike(&row));
    }

    /// Every house 0.7.3 and 0.7.4 made is read back as it was: what it is and how tall, its walls and
    /// what they look onto.
    #[test]
    fn the_first_photographed_houses_are_read_back() {
        let mut n = [0; 4];
        for (i, h) in old::tests::some().into_iter().enumerate() {
            for seed in 0..60 {
                let mut h = House { seed, ..h.clone() };
                let sheet = h.sheet();
                let names: Vec<&str> = BEFORE.iter().filter(|b| b.1 == sheet).map(|b| b.0).collect();
                let Some(name) = names.get(seed as usize % names.len().max(1)) else { continue };
                let mut src = source("Casa", &h);
                src.model.materials[0].texture = Some((*name).into());
                for f in FRONTS.iter().filter(|f| f.sheet == sheet) {
                    let (o, s) = spot(sheet, f.at);
                    let mid = Vec2::new(o[0] + s[0] * 0.5, o[1] + s[1] * 0.5);
                    assert_eq!(gate_on(name, mid), gate_on(FILES[sheet].0, mid));
                }
                if h.kind == Kind::Shed {
                    h.sides[2] = Side::Party;
                }
                let back = old::house_of(&src, seed).unwrap_or_else(|| panic!("house {i}, {seed}"));
                assert_eq!((&back.sides, back.kind, back.floors, back.rings.len()), (&h.sides, h.kind, h.floors, h.rings.len()), "house {i}, {seed}");
                assert!((back.height - h.top()).abs() < 1e-3 && back.rings.iter().flatten().zip(h.rings.iter().flatten()).all(|(a, b)| a.distance(*b) < 1e-3));
                n[h.kind as usize] += 1;
            }
        }
        assert!(n.iter().all(|n| *n > 5), "{n:?}");
    }

    /// Houses as 0.7.2 made them, two of which are not to be touched: each other one read back
    /// as it was, given new fronts under its name, and that once.
    #[test]
    fn houses_made_before_take_the_photographs() {
        let d = std::env::temp_dir().join(format!("openmapper-barrio-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let roots = Roots { omsi: d.join("omsi"), content: d.join("content") };
        let mut all = Vec::new();
        for (i, mut h) in old::tests::some().into_iter().enumerate() {
            let rel = crate::building_gen::rel_of("Mapa", &format!("{:012x}", 0xabc000 + i));
            let mut src = old::tests::as_before(&h);
            if h.kind == Kind::Shed {
                // (its walls to the neighbours and to the yard were, and are, the same)
                h.sides[2] = Side::Party;
            }
            assert_eq!(old::house_of(&src, h.seed).as_ref().map(|b| (b.sides.clone(), b.kind, b.floors, b.rings.len())), Some((h.sides.clone(), h.kind, h.floors, h.rings.len())), "house {i}");
            let back = old::house_of(&src, h.seed).unwrap();
            assert!((back.height - h.height).abs() < 1e-3 && back.rings.iter().flatten().zip(h.rings.iter().flatten()).all(|(a, b)| a.distance(*b) < 1e-3));
            if i == 1 {
                // (one its owner gave a photograph)
                src.model.materials.push(Material { texture: Some("mifoto.dds".into()), ..Default::default() });
            }
            editable::save(&roots, &rel, &src).unwrap();
            all.push((rel, DVec2::new(10.0 * i as f64, 0.0)));
        }
        all.push(("Sceneryobjects\\openMapper\\Buildings\\Mapa\\Bfeed.sco".into(), DVec2::ZERO));
        // (`RENEW=n`: how long as many more take)
        if let Some(n) = std::env::var("RENEW").ok().and_then(|n| n.parse::<usize>().ok()) {
            let more: Vec<(String, DVec2)> = (0..n).map(|i| {
                let rel = crate::building_gen::rel_of("Otro", &format!("{:012x}", 0xdef000 + i));
                editable::save(&roots, &rel, &old::tests::as_before(&old::tests::some()[i % 5])).unwrap();
                (rel, DVec2::new(9.0 * (i % 60) as f64, 40.0 * (i / 60) as f64))
            }).collect();
            let t = std::time::Instant::now();
            println!("SHOW {} renewed in {:?}", renew(&roots, &more).len(), t.elapsed());
        }
        assert_eq!(renew(&roots, &all).len(), all.len() - 2);
        let (dir, _) = editable::folder_of(&roots, &all[0].0);
        for (i, (rel, _)) in all[..all.len() - 1].iter().enumerate() {
            let src = editable::load(&roots, rel).unwrap();
            let t = src.model.materials[0].texture.clone().unwrap();
            assert_eq!(t.starts_with("barrio_v5"), i != 1, "{t}");
            assert!(i == 1 || dir.join("texture").join(&t).is_file());
            assert!(editable::sco_path(&roots, rel).is_some());
        }
        assert!(std::fs::read_to_string(dir.join("texture").join(AUTHORS.0)).unwrap().contains("Greshake"));
        assert!(renew(&roots, &all).is_empty(), "once");
        let _ = std::fs::remove_dir_all(&d);
    }
}
