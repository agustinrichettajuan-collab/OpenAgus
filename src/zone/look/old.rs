//! The houses as they were before: up to 0.7.2 one sheet of drawn fronts, eight cells by
//! eight; from 0.7.3 to 0.7.5 the first of the photographs. What a map has of them is read back here,
//! to be given new ones.

use glam::{DVec2, Vec2};

use super::{fronts::{Blank, BLANKS, FRONTS}, spot, House, Kind, Role, Side, BEFORE, PARAPET, SINK};
use crate::editable::Source;

/// Their pictures' files, as their sources name them: the drawn one, those of the first
/// photographs, of 0.7.3 to 0.7.5.
pub const MARKS: [&str; 4] = ["barrio_v1", "barrio_v2", "barrio_v3", "barrio_v4"];
const DRAWN: &str = "barrio_v1.dds";

const SHEET: u32 = 2048;
const CELL: u32 = 256;
const COLOURS: usize = 8;
const WIDE_SHOPS: usize = 4;
const NARROW_SHOPS: usize = 8;

/// Where a picture is on the sheet: column and row of its cell, whether it is wide.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Cell(pub u32, pub u32, pub bool);

impl Cell {
    const SHEET_IRON: Cell = Cell(4, 6, false);
    const HOLLOW_BRICK: Cell = Cell(5, 6, false);
    const GREY_RENDER: Cell = Cell(6, 6, false);
    const WHITE_RENDER: Cell = Cell(7, 6, false);
    const MEMBRANE: Cell = Cell(0, 7, false);
    const TERRACE: Cell = Cell(1, 7, false);
    const SCREED: Cell = Cell(2, 7, false);
    const BACK: Cell = Cell(3, 7, false);
    const ENTRANCE: Cell = Cell(4, 7, false);
    const BALCONY: Cell = Cell(5, 7, false);
    const TANK: Cell = Cell(6, 7, false);
    const ZINC: Cell = Cell(7, 7, false);

    fn front(colour: usize, wide: bool) -> Cell {
        let i = (colour % COLOURS) as u32;
        if wide { Cell(i % 4 * 2, i / 4, true) } else { Cell(i, 2, false) }
    }

    fn upper(colour: usize) -> Cell {
        Cell((colour % COLOURS) as u32, 3, false)
    }

    fn shop(n: usize, wide: bool) -> Cell {
        if wide { Cell((n % WIDE_SHOPS) as u32 * 2, 4, true) } else { Cell((n % NARROW_SHOPS) as u32, 5, false) }
    }

    fn shed(n: usize) -> Cell {
        Cell((n % 2) as u32 * 2, 6, true)
    }

    /// Its corner and size on the sheet (0..1), a little inside its edges so that a
    /// neighbour's colours do not show along them from afar.
    fn uv(self) -> ([f32; 2], [f32; 2]) {
        const IN: f32 = 3.0;
        let s = SHEET as f32;
        let w = if self.2 { 2 * CELL } else { CELL } as f32;
        ([((self.0 * CELL) as f32 + IN) / s, ((self.1 * CELL) as f32 + IN) / s], [(w - 2.0 * IN) / s, (CELL as f32 - 2.0 * IN) / s])
    }
}

/// The garage gate painted in the cell a place on the sheet (0..1) lies in: the cell, the
/// gate's left edge and width and the cell's own width (m). None: a cell with no gate.
fn gate_of(uv: glam::Vec2) -> Option<(Cell, f64, f64, f64)> {
    let inside = |c: Cell| { let (o, s) = c.uv(); uv.x >= o[0] && uv.y >= o[1] && uv.x <= o[0] + s[0] && uv.y <= o[1] + s[1] };
    if let Some(i) = (0..COLOURS).find(|i| inside(Cell::front(*i, true))) {
        let (x, w) = match i % 4 {
            0 => (4.9, 2.5),
            1 => (0.5, 2.6),
            2 => return None,
            _ => (5.2, 2.4),
        };
        return Some((Cell::front(i, true), x, w, 8.0));
    }
    (0..2).find(|n| inside(Cell::shed(*n))).map(|n| if n == 0 { (Cell::shed(0), 1.9, 4.2, 8.0) } else { (Cell::shed(1), 2.0, 4.0, 8.0) })
}


/// The garage gate on the wall a face shows, as `look::gate_on` gives it.
pub fn gate_on(mid: Vec2) -> Option<(f32, f32)> {
    let (cell, x, w, across) = gate_of(mid)?;
    let (o, s) = cell.uv();
    Some((o[0] + s[0] * (x / across) as f32, o[0] + s[0] * ((x + w) / across) as f32))
}

/// The house a source was made from; None if it was not made so, or was changed since.
pub fn house_of(src: &Source, seed: u64) -> Option<House> {
    let ([part], [mat]) = (&src.model.parts[..], &src.model.materials[..]) else { return None };
    if let Some((_, sheet)) = BEFORE.iter().copied().find(|b| mat.texture.as_deref() == Some(b.0)) {
        return with_photographs(src, sheet, seed);
    }
    if mat.texture.as_deref() != Some(DRAWN) || !src.lights.is_empty() || !src.extra.is_empty() || src.shape.is_some() {
        return None;
    }
    let m = &part.mesh;
    // each wall is its footing, then its parapet (outside, inside), then its storeys
    struct Wall {
        a: DVec2,
        b: DVec2,
        cells: Vec<(u32, u32)>,
        foot: f64,
    }
    let mut walls: Vec<Wall> = Vec::new();
    let mut levels: Vec<i64> = Vec::new();
    let (mut roof, mut flat) = (None, None);
    for f in &m.faces {
        let p: Vec<glam::DVec3> = f.verts.iter().map(|v| m.positions.get(*v as usize).map(|p| p.as_dvec3())).collect::<Option<_>>()?;
        let mid = f.uvs.iter().copied().sum::<Vec2>() / f.uvs.len().max(1) as f32;
        let cell = ((mid.x * 8.0).floor() as u32, (mid.y * 8.0).floor() as u32);
        if roof.is_some() {
            break;
        }
        if p.len() == 4 && (p[0].z + 1.5).abs() < 1e-3 && p[2].z.abs() < 1e-3 {
            walls.push(Wall { a: p[0].truncate(), b: p[1].truncate(), cells: Vec::new(), foot: f64::NAN });
        } else if p.iter().all(|q| (q.z - p[0].z).abs() < 1e-3) {
            (roof, flat) = (Some(p[0].z), Some(cell));
        } else {
            let w = walls.last_mut()?;
            if w.foot.is_nan() {
                w.foot = p[0].z;
            } else if (p[0].z - w.foot).abs() > 1e-3 {
                w.cells.push(cell);
                levels.push((p[0].z * 100.0).round() as i64);
            }
        }
    }
    let height = roof?;
    levels.sort_unstable();
    levels.dedup();
    if walls.iter().any(|w| (w.foot - height).abs() > 1e-3 || w.cells.is_empty()) || levels.first() != Some(&0) {
        return None;
    }
    let rings = rings_of(&walls.iter().map(|w| (w.a, w.b)).collect::<Vec<_>>())?;
    let has = |t: &dyn Fn((u32, u32)) -> bool| walls.iter().flat_map(|w| &w.cells).any(|c| t(*c));
    let balcony = (Cell::BALCONY.0, Cell::BALCONY.1);
    let kind = if flat == Some((Cell::ZINC.0, Cell::ZINC.1)) {
        Kind::Shed
    } else if has(&|c| c == balcony || c == (Cell::ENTRANCE.0, Cell::ENTRANCE.1)) {
        Kind::Flats
    } else if has(&|c| c.1 == 4 || c.1 == 5) {
        Kind::Shop
    } else {
        Kind::House
    };
    let sides = walls[..rings[0].len()].iter().map(|w| {
        let any = |t: &dyn Fn(&(u32, u32)) -> bool| w.cells.iter().any(t);
        if any(&|c| *c == (Cell::BACK.0, Cell::BACK.1)) {
            Side::Back
        } else if any(&|c| c.1 <= 5 || (c.1 == 6 && c.0 < 4) || *c == balcony || *c == (Cell::ENTRANCE.0, Cell::ENTRANCE.1)) {
            Side::Front
        } else {
            Side::Party
        }
    }).collect();
    Some(House { rings, sides, kind, floors: levels.len() as u32, height, seed })
}

/// The rings a building's walls go round; each closes where its first corner comes again.
fn rings_of(walls: &[(DVec2, DVec2)]) -> Option<Vec<Vec<DVec2>>> {
    let mut rings: Vec<Vec<DVec2>> = Vec::new();
    let mut from: Option<DVec2> = None;
    for (a, b) in walls {
        if from.is_none() {
            rings.push(Vec::new());
            from = Some(*a);
        }
        rings.last_mut()?.push(*a);
        if from.is_some_and(|f| f.distance(*b) < 1e-3) {
            from = None;
        }
    }
    (from.is_none() && !rings.is_empty() && rings.iter().all(|r| r.len() >= 3)).then_some(rings)
}

/// The same of a house of 0.7.3: its walls are its footing, the parapet's inner face, then
/// what it shows, up to the parapet's top; the roof comes after them.
fn with_photographs(src: &Source, sheet: usize, seed: u64) -> Option<House> {
    let ([part], true) = (&src.model.parts[..], src.lights.is_empty() && src.extra.is_empty() && src.shape.is_none()) else { return None };
    struct Shown {
        z: (f64, f64),
        role: Option<Role>,
        /// how much of its picture's height it shows
        of: f64,
        white: bool,
    }
    struct Wall {
        a: DVec2,
        b: DVec2,
        inner: bool,
        shows: Vec<Shown>,
    }
    let within = |s: super::Spot, p: Vec2| p.x >= s.0[0] && p.y >= s.0[1] && p.x <= s.0[0] + s.1[0] && p.y <= s.0[1] + s.1[1];
    let m = &part.mesh;
    let mut walls: Vec<Wall> = Vec::new();
    let mut roof: Option<(f64, Vec2)> = None;
    for f in &m.faces {
        let p: Vec<glam::DVec3> = f.verts.iter().map(|v| m.positions.get(*v as usize).map(|p| p.as_dvec3())).collect::<Option<_>>()?;
        let mid = f.uvs.iter().copied().sum::<Vec2>() / f.uvs.len().max(1) as f32;
        let (lo, hi) = p.iter().fold((f64::MAX, f64::MIN), |(a, b), q| (a.min(q.z), b.max(q.z)));
        if hi - lo < 1e-3 {
            roof = Some((lo, mid));
            break;
        }
        if p.len() != 4 {
            return None;
        }
        if (lo + SINK).abs() < 1e-3 && hi.abs() < 1e-3 {
            walls.push(Wall { a: p[0].truncate(), b: p[1].truncate(), inner: false, shows: Vec::new() });
            continue;
        }
        let w = walls.last_mut()?;
        if !w.inner {
            w.inner = true;
            continue;
        }
        let tall = f.uvs.iter().map(|u| u.y).fold(f32::MIN, f32::max) - f.uvs.iter().map(|u| u.y).fold(f32::MAX, f32::min);
        // (the window for the back walls is a part of a storey's picture)
        let front = FRONTS.iter().filter(|f| f.sheet == sheet && (f.role == Role::Rear) == (hi - lo < 1.8)).find(|f| within(spot(sheet, f.at), mid));
        w.shows.push(Shown { z: (lo, hi), role: front.map(|f| f.role), of: front.map_or(0.0, |f| (tall / spot(sheet, f.at).1[1]) as f64), white: within(spot(sheet, BLANKS[sheet][Blank::White as usize]), mid) });
    }
    let (height, flat) = roof?;
    let rings = rings_of(&walls.iter().map(|w| (w.a, w.b)).collect::<Vec<_>>())?;
    if walls.iter().any(|w| w.shows.is_empty() || (w.shows.iter().map(|s| s.z.1).fold(f64::MIN, f64::max) - height - PARAPET).abs() > 2e-3) {
        return None;
    }
    let is = |r: Role| walls.iter().flat_map(|w| &w.shows).any(|s| s.role == Some(r));
    let kind = if within(spot(sheet, BLANKS[sheet][Blank::Zinc as usize]), flat) {
        Kind::Shed
    } else if is(Role::Entrance) || is(Role::Offices) {
        Kind::Flats
    } else if is(Role::Shop) {
        Kind::Shop
    } else {
        Kind::House
    };
    // how many floors: by the storeys on a front, or by the windows on a back wall
    let floors = walls.iter().map(|w| {
        let mut seen: Vec<(i64, u32)> = w.shows.iter().filter_map(|s| {
            let n = match s.role? {
                Role::Offices => 3,
                Role::Storeys if s.of > 0.75 => 2,
                // (a house of two storeys is one picture)
                Role::House | Role::Shop if s.z.1 - s.z.0 > 5.2 => 2,
                _ => 1,
            };
            Some(((s.z.0 * 50.0).round() as i64, n))
        }).collect();
        seen.sort_unstable();
        seen.dedup_by_key(|s| s.0);
        seen.iter().map(|s| s.1).sum::<u32>()
    }).max()?.max(1);
    let sides = walls[..rings[0].len()].iter().map(|w| {
        if w.shows.iter().any(|s| s.role == Some(Role::Rear)) {
            Side::Back
        } else if w.shows.iter().any(|s| s.role.is_some()) || (w.a.distance(w.b) < 2.2 && w.shows.iter().all(|s| s.white)) {
            Side::Front
        } else {
            Side::Party
        }
    }).collect();
    Some(House { rings, sides, kind, floors: if kind == Kind::Shed { 1 } else { floors }, height, seed })
}

#[cfg(test)]
pub mod tests {
    use glam::DVec3;
    use openmapper_mesh::{Face, Material, Mesh, Model, Part};

    use super::super::pick;
    use super::*;
    use crate::building_gen::poly;

    const UP: f64 = 3.2;
    const PLAIN: (f64, f64) = (2.78, 3.14);

    /// Houses of every kind.
    pub fn some() -> Vec<House> {
        let l = |w: f64, d: f64| vec![DVec2::ZERO, DVec2::new(w, 0.0), DVec2::new(w, d), DVec2::new(0.0, d)];
        let one = vec![Side::Front, Side::Party, Side::Back, Side::Party];
        let corner = vec![Side::Front, Side::Front, Side::Back, Side::Party];
        vec![
            House { rings: vec![l(8.66, 14.0)], sides: one.clone(), kind: Kind::House, floors: 1, height: 3.3, seed: 1 },
            House { rings: vec![l(8.66, 14.0)], sides: one.clone(), kind: Kind::House, floors: 1, height: 3.3, seed: 2 },
            House { rings: vec![l(9.5, 16.0)], sides: corner.clone(), kind: Kind::House, floors: 2, height: 6.2, seed: 3 },
            House { rings: vec![l(12.0, 16.0)], sides: corner.clone(), kind: Kind::Shop, floors: 2, height: 6.2, seed: 4 },
            House { rings: vec![l(5.0, 16.0)], sides: one.clone(), kind: Kind::Shop, floors: 1, height: 3.4, seed: 5 },
            House { rings: vec![l(16.0, 18.0), vec![DVec2::new(6.0, 6.0), DVec2::new(6.0, 12.0), DVec2::new(10.0, 12.0), DVec2::new(10.0, 6.0)]], sides: one.clone(), kind: Kind::Flats, floors: 6, height: 18.0, seed: 6 },
            House { rings: vec![l(30.0, 40.0)], sides: one, kind: Kind::Shed, floors: 1, height: 3.3, seed: 7 },
        ]
    }

    /// A house's source as 0.7.2 wrote it.
    pub fn as_before(h: &House) -> Source {
        let mat = Material { name: "Building".into(), color: [1.0; 4], texture: Some(DRAWN.into()), night_map: Some("barrio_v1_noche.dds".into()), specular: [0.03; 3], ..Default::default() };
        Source { name: "Casa".into(), model: Model { parts: vec![Part::new("Building", h.build_before())], materials: vec![mat] }, collision: true, ..Default::default() }
    }

    struct Maker {
        mesh: Mesh,
    }

    impl Maker {
        /// A flat face; `at` gives each corner's place in the cell (0..1 across, 0..1 up).
        fn face(&mut self, pts: &[DVec3], cell: Cell, at: &[(f64, f64)]) {
            let (o, s) = cell.uv();
            let uvs = at.iter().map(|(u, v)| Vec2::new(o[0] + s[0] * u.clamp(0.0, 1.0) as f32, o[1] + s[1] * (1.0 - v.clamp(0.0, 1.0)) as f32)).collect();
            let v = pts.iter().map(|p| self.mesh.add_vertex(p.as_vec3())).collect();
            self.mesh.faces.push(Face::new(v, uvs, 0));
        }

        /// An upright rectangle on the wall a → b, from `s0` to `s1` along it and `z0` to `z1`
        /// up, showing the cell from `v.0` to `v.1` of its height, turned round if `flip`.
        #[allow(clippy::too_many_arguments)]
        fn panel(&mut self, a: DVec2, b: DVec2, s: (f64, f64), z: (f64, f64), cell: Cell, v: (f64, f64), flip: bool) {
            let d = (b - a).normalize_or_zero();
            let (p, q) = (a + d * s.0, a + d * s.1);
            let (u0, u1) = if flip { (1.0, 0.0) } else { (0.0, 1.0) };
            self.face(&[p.extend(z.0), q.extend(z.0), q.extend(z.1), p.extend(z.1)], cell, &[(u0, v.0), (u1, v.0), (u1, v.1), (u0, v.1)]);
        }

        /// The wall's length cut into pieces about `want` long, each its own panel.
        fn row(&mut self, a: DVec2, b: DVec2, from: f64, z: (f64, f64), want: f64, mut cell: impl FnMut(usize) -> (Cell, bool)) {
            let len = a.distance(b) - from;
            let n = (len / want).round().max(1.0) as usize;
            for i in 0..n {
                let (c, flip) = cell(i);
                // (the grime along the ground is the ground floor's only)
                let blind = matches!(c, Cell::GREY_RENDER | Cell::WHITE_RENDER | Cell::HOLLOW_BRICK | Cell::SHEET_IRON);
                let v = if blind && z.0 > 0.0 { (0.3, 1.0) } else { (0.0, 1.0) };
                self.panel(a, b, (from + len * i as f64 / n as f64, from + len * (i + 1) as f64 / n as f64), z, c, v, flip);
            }
        }
    }

    impl House {
        /// The heights its floors start at, and the roof's.
        fn storeys(&self) -> Vec<f64> {
            let n = self.floors.max(1);
            let low = if n == 1 { self.height } else { (self.height / n as f64).clamp(3.0, 3.6) };
            let rest = (self.height - low) / (n.max(2) - 1) as f64;
            (0..=n).map(|i| if i == 0 { 0.0 } else { low + rest * (i - 1) as f64 }).collect()
        }

        fn build_before(&self) -> Mesh {
            let mut m = Maker { mesh: Mesh::default() };
            let z = self.storeys();
            let top = self.height;
            let colour = pick(self.seed, 1, COLOURS);
            let blind = [Cell::GREY_RENDER, Cell::WHITE_RENDER, Cell::HOLLOW_BRICK, Cell::GREY_RENDER][pick(self.seed, 2, 4)];
            let blind = if self.kind == Kind::Shed && pick(self.seed, 3, 2) == 1 { Cell::SHEET_IRON } else { blind };
            let mut doors = 0;
            for (ri, ring) in self.rings.iter().enumerate() {
                for i in 0..ring.len() {
                    let (a, b) = (ring[i], ring[(i + 1) % ring.len()]);
                    let len = a.distance(b);
                    let side = if ri == 0 { self.sides.get(i).copied().unwrap_or(Side::Back) } else { Side::Back };
                    // the footing, so that a slope does not show under it
                    m.panel(a, b, (0.0, len), (-SINK, 0.0), Cell::SCREED, (0.0, 0.45), false);
                    // the parapet, both its faces
                    let over = match side {
                        Side::Front if matches!(self.kind, Kind::House | Kind::Shop) => (Cell::upper(colour), (PLAIN.0 / UP, PLAIN.1 / UP)),
                        Side::Front if self.kind == Kind::Flats => (Cell::BALCONY, (0.86, 0.98)),
                        _ => (blind, (0.6, 0.75)),
                    };
                    m.panel(a, b, (0.0, len), (top, top + PARAPET), over.0, over.1, false);
                    m.panel(b, a, (0.0, len), (top, top + PARAPET), Cell::GREY_RENDER, (0.6, 0.75), false);
                    for f in 0..z.len() - 1 {
                        let zz = (z[f], z[f + 1]);
                        let salt = (i * 16 + f) as u64;
                        match side {
                            Side::Front if len >= 2.2 => match (self.kind, f) {
                                (Kind::Shed, 0) => m.row(a, b, 0.0, zz, 9.0, |k| (Cell::shed(pick(self.seed, 3, 2)), k % 2 == 1)),
                                (Kind::Shed, _) => m.row(a, b, 0.0, zz, 4.0, |_| (blind, false)),
                                (Kind::Flats, 0) => {
                                    let at = pick(self.seed, 40 + salt, ((len / 4.0).round() as usize).max(1));
                                    m.row(a, b, 0.0, zz, 4.0, |k| (if k == at { Cell::ENTRANCE } else if self.seed % 3 == 0 { Cell::shop(pick(self.seed, 60 + k as u64, 8), false) } else { Cell::upper(6) }, false));
                                }
                                (Kind::Flats, _) => m.row(a, b, 0.0, zz, 4.0, |_| (Cell::BALCONY, false)),
                                (Kind::Shop, 0) => {
                                    let wide = len >= 6.0;
                                    let first = pick(self.seed, 20 + i as u64, 8);
                                    m.row(a, b, 0.0, zz, if wide { 8.0 } else { 4.0 }, |k| (Cell::shop(first + k * 3, wide), false));
                                }
                                (_, 0) => {
                                    // (one front with its door and gate; what is left of a long
                                    // wall has windows only)
                                    doors += 1;
                                    let wide = len >= 5.6;
                                    let own = if doors > 1 { 0.0 } else if len < 11.0 { len } else { 8.0 };
                                    if own > 0.0 {
                                        m.panel(a, b, (0.0, own), zz, Cell::front(colour, wide), (0.0, 1.0), pick(self.seed, 5, 2) == 1);
                                    }
                                    if own < len {
                                        m.row(a, b, own, zz, 4.0, |k| (Cell::upper(colour), k % 2 == 1));
                                    }
                                }
                                _ => m.row(a, b, 0.0, zz, 4.0, |k| (Cell::upper(colour), k % 2 == 1)),
                            },
                            // (a bit of front too short for a door: its colour, as a chamfer has)
                            Side::Front if matches!(self.kind, Kind::House | Kind::Shop) => m.panel(a, b, (0.0, len), zz, Cell::upper(colour), (PLAIN.0 / UP, PLAIN.1 / UP), false),
                            Side::Back if len >= 2.5 && self.kind != Kind::Shed => {
                                let at = pick(self.seed, 80 + salt, ((len / 4.0).round() as usize).max(1));
                                m.row(a, b, 0.0, zz, 4.0, |k| (if k == at { if f == 0 { Cell::BACK } else { Cell::upper(colour) } } else { blind }, false));
                            }
                            _ => m.row(a, b, 0.0, zz, 4.0, |_| (blind, false)),
                        }
                    }
                }
            }
            self.roof_before(&mut m, top);
            let mut mesh = m.mesh;
            mesh.weld(1e-4);
            mesh
        }

        fn roof_before(&self, m: &mut Maker, z: f64) {
            let cell = match self.kind {
                Kind::Shed => Cell::ZINC,
                Kind::Flats => Cell::SCREED,
                _ => [Cell::MEMBRANE, Cell::TERRACE, Cell::SCREED, Cell::MEMBRANE][pick(self.seed, 6, 4)],
            };
            let (lo, hi) = self.rings[0].iter().fold((DVec2::splat(f64::MAX), DVec2::splat(f64::MIN)), |(a, b), p| (a.min(*p), b.max(*p)));
            let size = (hi - lo).max(DVec2::splat(0.1));
            let Some(t) = poly::triangulate(&self.rings, DVec2::X, &[]) else { return };
            for tri in &t.tris {
                let p = tri.map(|i| t.points[i]);
                m.face(&p.map(|q| q.extend(z)), cell, &p.map(|q| ((q.x - lo.x) / size.x, (q.y - lo.y) / size.y)));
            }
        }
    }
}
