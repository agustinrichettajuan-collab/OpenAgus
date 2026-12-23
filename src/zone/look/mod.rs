//! The neighbourhood look: houses as the suburbs west of Buenos Aires have them. Low, built
//! up to the sidewalk and wall to wall, with flat roofs behind a parapet and a water tank on
//! top; fronts with a grille and a garage gate, shops with roller shutters under a sign,
//! blind walls towards the neighbours. All of them share one picture (`paint`), so a street
//! of them costs the game one texture.

pub mod paint;

use glam::{DVec2, DVec3, Vec2};
use openmapper_mesh::{Face, Material, Mesh, Model, Part};
use paint::Cell;
use sha2::{Digest, Sha256};

use crate::building_gen::poly;
use crate::editable;
use crate::install::Roots;

const TEXTURE: &str = "barrio_v1.dds";
const NIGHT: &str = "barrio_v1_noche.dds";
/// (changes when what is made changes: part of every building's name)
const VERSION: u32 = 1;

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

fn mix(seed: u64, salt: u64) -> f64 {
    crate::mapgen::buildings::chance(seed as i64, 0x4152, salt)
}

fn pick(seed: u64, salt: u64, n: usize) -> usize {
    ((mix(seed, salt) * n as f64) as usize).min(n - 1)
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

    /// The heights its floors start at, and the roof's.
    fn storeys(&self) -> Vec<f64> {
        let n = self.floors.max(1);
        let low = if n == 1 { self.height } else { (self.height / n as f64).clamp(3.0, 3.6) };
        let rest = (self.height - low) / (n.max(2) - 1) as f64;
        (0..=n).map(|i| if i == 0 { 0.0 } else { low + rest * (i - 1) as f64 }).collect()
    }

    pub fn build(&self) -> Mesh {
        let mut m = Maker { mesh: Mesh::default() };
        let z = self.storeys();
        let top = self.height;
        let colour = pick(self.seed, 1, paint::COLOURS);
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
                    Side::Front if matches!(self.kind, Kind::House | Kind::Shop) => (Cell::upper(colour), (paint::PLAIN.0 / paint::UP, paint::PLAIN.1 / paint::UP)),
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
                        Side::Front if matches!(self.kind, Kind::House | Kind::Shop) => m.panel(a, b, (0.0, len), zz, Cell::upper(colour), (paint::PLAIN.0 / paint::UP, paint::PLAIN.1 / paint::UP), false),
                        Side::Back if len >= 2.5 && self.kind != Kind::Shed => {
                            let at = pick(self.seed, 80 + salt, ((len / 4.0).round() as usize).max(1));
                            m.row(a, b, 0.0, zz, 4.0, |k| (if k == at { if f == 0 { Cell::BACK } else { Cell::upper(colour) } } else { blind }, false));
                        }
                        _ => m.row(a, b, 0.0, zz, 4.0, |_| (blind, false)),
                    }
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

    /// A water tank on its little stand, where the roof has room for it.
    fn tank(&self, m: &mut Maker, z: f64) {
        let to_edge = |p: DVec2| self.rings.iter().flat_map(|r| (0..r.len()).map(move |i| crate::roads::dist_to_segment(p, r[i], r[(i + 1) % r.len()]))).fold(f64::MAX, f64::min);
        let Some((room, c)) = super::site::samples(&self.rings, 40).into_iter().map(|p| (to_edge(p), p)).max_by(|a, b| a.0.total_cmp(&b.0)) else { return };
        if room < 1.1 {
            return;
        }
        let (r, foot, h) = (0.55, 0.5 + 0.7 * mix(self.seed, 10), 1.15);
        let ring = |r: f64, n: usize, turn: f64| -> Vec<DVec2> { (0..n).map(|i| c + DVec2::from_angle((i as f64 + turn) * std::f64::consts::TAU / n as f64) * r).collect() };
        for (pts, z0, z1, cell) in [(ring(0.75, 4, 0.5), z, z + foot, Cell::GREY_RENDER), (ring(r, 8, 0.0), z + foot, z + foot + h, Cell::TANK)] {
            let n = pts.len();
            for i in 0..n {
                let (a, b) = (pts[i], pts[(i + 1) % n]);
                m.panel(a, b, (0.0, a.distance(b)), (z0, z1), cell, (0.0, 1.0), false);
            }
            m.face(&pts.iter().map(|p| p.extend(z1)).collect::<Vec<_>>(), cell, &vec![(0.5, 0.92); n]);
        }
    }
}

/// The shared pictures written beside the map's buildings, once.
pub fn write_pictures(roots: &Roots, map: &str) -> anyhow::Result<()> {
    let (dir, _) = editable::folder_of(roots, &crate::building_gen::rel_of(map, "x"));
    let tex = dir.join("texture");
    if tex.join(TEXTURE).is_file() && tex.join(NIGHT).is_file() {
        return Ok(());
    }
    std::fs::create_dir_all(&tex)?;
    let (day, night) = paint::sheets();
    std::fs::write(tex.join(NIGHT), crate::import3d::textures::dds_dxt(&night, 0))?;
    std::fs::write(tex.join(TEXTURE), crate::import3d::textures::dds_dxt(&day, 0))?;
    Ok(())
}

/// Make the building, unless it is made already; its file as the map names it.
pub fn make(roots: &Roots, map: &str, h: &House) -> anyhow::Result<String> {
    let rel = crate::building_gen::rel_of(map, &h.key());
    if editable::is_editable(roots, &rel) && editable::sco_path(roots, &rel).is_some() {
        return Ok(rel);
    }
    let mat = Material { name: "Building".into(), color: [1.0; 4], texture: Some(TEXTURE.into()), night_map: Some(NIGHT.into()), specular: [0.03; 3], ..Default::default() };
    let src = editable::Source { name: format!("Casa {}", h.key()), model: Model { parts: vec![Part::new("Building", h.build())], materials: vec![mat] }, collision: true, ..Default::default() };
    editable::save(roots, &rel, &src)?;
    Ok(rel)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lot(w: f64, d: f64) -> House {
        House { rings: vec![vec![DVec2::ZERO, DVec2::new(w, 0.0), DVec2::new(w, d), DVec2::new(0.0, d)]], sides: vec![Side::Front, Side::Party, Side::Back, Side::Party], kind: Kind::House, floors: 1, height: 3.4, seed: 11 }
    }

    /// Every wall faces out, the roof up, and the picture is never asked for outside its cell.
    #[test]
    fn walls_face_out_and_the_roof_up() {
        for (kind, floors) in [(Kind::House, 1), (Kind::House, 2), (Kind::Shop, 2), (Kind::Flats, 6), (Kind::Shed, 1)] {
            for w in [2.0, 4.5, 8.66, 26.0] {
                let h = House { kind, floors, height: 3.2 * floors as f64, ..lot(w, 20.0) };
                let m = h.build();
                assert!(m.is_valid());
                let (lo, hi) = m.bounds().unwrap();
                assert!((lo.z + 1.5).abs() < 1e-4 && hi.z >= (h.height + PARAPET) as f32 - 1e-3);
                let c = glam::Vec3::new(w as f32 * 0.5, 10.0, 0.0);
                for f in 0..m.faces.len() {
                    let (n, p) = (m.face_normal(f), m.face_center(f));
                    assert!(m.faces[f].uvs.iter().all(|u| u.min_element() > 0.0 && u.max_element() < 1.0));
                    let wall = p.z < h.height as f32 - 0.01;
                    if wall {
                        assert!(n.dot(p - c) > 0.0, "{kind:?} {w}: a wall at {p} faces {n}");
                    }
                }
                let up: f32 = (0..m.faces.len()).filter(|f| m.face_normal(*f).z > 0.99 && (m.face_center(*f).z - h.height as f32).abs() < 1e-3).map(|f| m.face_area(f)).sum();
                assert!((up - (w * 20.0) as f32).abs() < 0.1, "the roof covers it: {up}");
            }
        }
    }

    #[test]
    fn the_same_house_has_the_same_name() {
        assert_eq!(lot(8.0, 20.0).key(), lot(8.0, 20.0).key());
        assert_ne!(lot(8.0, 20.0).key(), lot(8.1, 20.0).key());
        assert_ne!(lot(8.0, 20.0).key(), House { seed: 12, ..lot(8.0, 20.0) }.key());
    }

    /// `BARRIO_OUT=dir` writes the sheets there to look at.
    #[test]
    fn the_sheet_is_drawn_in_every_cell() {
        let (day, night) = paint::sheets();
        for r in 0..8 {
            for c in 0..8 {
                let px: std::collections::HashSet<_> = (0..256).step_by(5).flat_map(|i| (0..256).step_by(7).map(move |j| (i, j))).map(|(i, j)| day.get_pixel(c * 256 + i, r * 256 + j).0).collect();
                assert!(px.len() > 8, "cell {c} {r} is empty");
            }
        }
        assert!(night.pixels().any(|p| p.0[0] > 150) && night.pixels().filter(|p| p.0[0] == 0).count() > 2048 * 1024);
        if let Ok(d) = std::env::var("BARRIO_OUT") {
            day.save(format!("{d}/barrio.png")).unwrap();
            night.save(format!("{d}/barrio_noche.png")).unwrap();
        }
    }
}
