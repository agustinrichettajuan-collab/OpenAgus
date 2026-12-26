//! Street lights and cable posts openMapper builds itself, and the cables that hang between
//! posts.
//!
//! A post's frame: y the way its road runs, x away from the road (its arm reaches over the
//! road, to -x), z up from its foot.

use std::path::Path;

use glam::{DVec3, Vec2, Vec3};
use openmapper_mesh::{Material, Mesh, Model, Part};
use serde::{Deserialize, Serialize};

use crate::editable::{Light, LightKind, Source, When};
use crate::i18n::tr;
use crate::install::Roots;
use crate::surfaces;

pub const FOLDER: &str = "Sceneryobjects\\openMapper\\Poles";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    /// A steel column with an arm over the road.
    #[default]
    Arm,
    /// With an arm to each side: for the middle of an avenue.
    Twin,
    /// A lantern on a low iron column.
    Lantern,
    /// A wooden post with a crossarm, cables and a bundle under them.
    Wood,
    /// A post of cast concrete, thinner towards its top.
    Concrete,
    /// A tall column whose two arms part like a Y, as round Morón's square.
    Fork,
    /// A column bent over the road in one piece, as the older avenues have.
    Curved,
    /// A round globe on a low column; three of them on one, for squares and boulevards.
    Globe,
    Globes,
    /// A high mast with floodlights round its top, for a motorway or a roundabout.
    Mast,
    /// A wooden post with one thick bundle of cables and what the television hangs under it.
    Bundle,
    /// A concrete post with three bare cables on standing insulators.
    Medium,
    /// Two posts with a transformer on a platform between them.
    Double,
    /// A thin wooden post of the telephone's.
    Phone,
}

impl Kind {
    /// The lights, then those with cables.
    pub const ALL: [Kind; 14] = [Kind::Arm, Kind::Curved, Kind::Twin, Kind::Fork, Kind::Lantern, Kind::Globe, Kind::Globes, Kind::Mast, Kind::Wood, Kind::Bundle, Kind::Concrete, Kind::Medium, Kind::Double, Kind::Phone];

    pub fn name(self) -> &'static str {
        match self {
            Kind::Arm => tr("Street light with an arm", "Street light with an arm"),
            Kind::Twin => tr("Street light with two arms", "Street light with two arms"),
            Kind::Lantern => tr("Lantern", "Lantern"),
            Kind::Wood => tr("Wooden post with cables", "Wooden post with cables"),
            Kind::Concrete => tr("Concrete post with cables", "Concrete post with cables"),
            Kind::Fork => tr("Column with two arms in a Y", "Column with two arms in a Y"),
            Kind::Curved => tr("Column bent over the road", "Column bent over the road"),
            Kind::Globe => tr("Lamp with a globe", "Lamp with a globe"),
            Kind::Globes => tr("Lamp with three globes", "Lamp with three globes"),
            Kind::Mast => tr("High mast with floodlights", "High mast with floodlights"),
            Kind::Bundle => tr("Wooden post with bundled cable", "Wooden post with bundled cable"),
            Kind::Medium => tr("Medium-voltage post, three cables", "Medium-voltage post, three cables"),
            Kind::Double => tr("Two posts with a transformer", "Two posts with a transformer"),
            Kind::Phone => tr("Telephone post", "Telephone post"),
        }
    }

    pub fn cables(self) -> bool {
        matches!(self, Kind::Wood | Kind::Concrete | Kind::Bundle | Kind::Medium | Kind::Double | Kind::Phone)
    }

    /// A post a transformer can hang from.
    pub fn tank(self) -> bool {
        matches!(self, Kind::Wood | Kind::Concrete | Kind::Medium)
    }

    /// A light whose arm is as long as one likes.
    pub fn arm(self) -> bool {
        matches!(self, Kind::Arm | Kind::Twin | Kind::Fork | Kind::Curved) || self.cables()
    }

    /// An arm to each side: it goes in the middle of an avenue.
    pub fn both_ways(self) -> bool {
        matches!(self, Kind::Twin | Kind::Fork)
    }

    /// How high it is (m) and how far apart they stand, where nothing else is said.
    pub fn usual(self) -> (f64, f64) {
        match self {
            Kind::Arm => (9.0, 28.0),
            Kind::Twin => (10.0, 30.0),
            Kind::Lantern => (4.2, 18.0),
            Kind::Wood => (8.5, 30.0),
            Kind::Concrete => (9.5, 35.0),
            Kind::Fork => (9.5, 28.0),
            Kind::Curved => (9.0, 28.0),
            Kind::Globe => (3.6, 16.0),
            Kind::Globes => (4.4, 18.0),
            Kind::Mast => (16.0, 55.0),
            Kind::Bundle => (7.5, 28.0),
            Kind::Medium => (11.0, 40.0),
            Kind::Double => (9.5, 35.0),
            Kind::Phone => (6.5, 30.0),
        }
    }

    fn key(self) -> char {
        match self { Kind::Arm => 'a', Kind::Twin => 't', Kind::Lantern => 'l', Kind::Wood => 'w', Kind::Concrete => 'c', Kind::Fork => 'y', Kind::Curved => 'g', Kind::Globe => 'o', Kind::Globes => 'b', Kind::Mast => 'm', Kind::Bundle => 'p', Kind::Medium => 'd', Kind::Double => 'h', Kind::Phone => 'f' }
    }

    /// Where its cables are held: across it, how high, how thick (radius), how far they sag
    /// against the others, and how far along the road from its middle.
    fn held(self, tall: f32) -> Vec<[f32; 5]> {
        match self {
            Kind::Wood => vec![[-0.82, tall - 0.12, 0.012, 1.0, 0.135], [-0.30, tall - 0.12, 0.012, 1.0, 0.135], [0.30, tall - 0.12, 0.012, 1.0, 0.135], [0.82, tall - 0.12, 0.012, 1.0, 0.135], [-0.17, tall - 1.35, 0.028, 1.15, 0.0], [0.15, tall - 2.30, 0.016, 1.5, 0.0], [0.15, tall - 2.55, 0.011, 1.7, 0.0]],
            Kind::Concrete => vec![[-0.95, tall - 0.10, 0.012, 1.0, 0.145], [0.0, tall + 0.16, 0.012, 1.0, 0.0], [0.95, tall - 0.10, 0.012, 1.0, 0.145], [-0.20, tall - 1.75, 0.030, 1.15, 0.0], [0.18, tall - 2.75, 0.017, 1.5, 0.0]],
            // (the bundle carries the street; television and telephone sag under it)
            Kind::Bundle => vec![[-0.16, tall - 0.45, 0.030, 1.2, 0.0], [0.15, tall - 1.20, 0.017, 1.5, 0.0], [0.15, tall - 1.45, 0.012, 1.7, 0.0], [-0.15, tall - 1.60, 0.009, 1.8, 0.0]],
            Kind::Medium => vec![[-0.85, tall + 0.06, 0.009, 1.0, 0.0], [0.0, tall + 0.34, 0.009, 1.0, 0.0], [0.85, tall + 0.06, 0.009, 1.0, 0.0], [-0.20, tall - 3.10, 0.030, 1.15, 0.0]],
            Kind::Double => vec![[-0.85, tall + 0.06, 0.010, 1.0, 0.0], [0.0, tall + 0.06, 0.010, 1.0, 0.0], [0.85, tall + 0.06, 0.010, 1.0, 0.0], [-0.80, tall - 2.60, 0.030, 1.15, 0.0]],
            Kind::Phone => vec![[-0.13, tall - 0.30, 0.016, 1.3, 0.0], [0.13, tall - 0.42, 0.011, 1.5, 0.0]],
            _ => Vec::new(),
        }
    }
}

/// The light's colour.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Glow {
    #[default]
    White,
    Sodium,
}

impl Glow {
    pub fn name(self) -> &'static str {
        match self {
            Glow::White => tr("White (LED)", "White (LED)"),
            Glow::Sodium => tr("Orange (sodium)", "Orange (sodium)"),
        }
    }

    fn rgb(self) -> [u8; 3] {
        match self { Glow::White => [255, 246, 228], Glow::Sodium => [255, 176, 84] }
    }
}

/// What a post is to be like.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Look {
    pub kind: Kind,
    /// How high it is, and how far its arm reaches (m).
    pub tall: f64,
    pub arm: f64,
    pub glow: Glow,
    /// A cable post with a light on it, and with a transformer.
    pub lamp: bool,
    pub transformer: bool,
}

const STEEL: usize = 0;
const DARK: usize = 1;
const WOOD: usize = 2;
const CONCRETE: usize = 3;
const LIT: usize = 4;
const CHINA: usize = 5;
const GREY: usize = 6;
const COUNT: usize = 7;

struct Build {
    mesh: Vec<Mesh>,
    lights: Vec<Light>,
}

impl Build {
    fn new() -> Build {
        Build { mesh: vec![Mesh::default(); COUNT], lights: Vec::new() }
    }

    fn face(&mut self, m: usize, p: &[Vec3], uv: &[Vec2], smooth: bool) {
        let v: Vec<u32> = p.iter().map(|q| self.mesh[m].add_vertex(*q)).collect();
        self.mesh[m].add_face(v, uv.to_vec(), m as u32);
        if smooth { if let Some(f) = self.mesh[m].faces.last_mut() { f.smooth = true } }
    }

    /// A tube along a line, its radius at each place of it, closed at its ends.
    fn tube(&mut self, m: usize, line: &[(Vec3, f32)], sides: usize, closed: bool) {
        let n = line.len();
        let mut rings: Vec<Vec<Vec3>> = Vec::new();
        let mut x0 = Vec3::ZERO;
        for i in 0..n {
            let t = (line[(i + 1).min(n - 1)].0 - line[i.saturating_sub(1)].0).normalize_or(Vec3::Z);
            let x = if i == 0 { t.any_orthonormal_vector() } else { (x0 - t * x0.dot(t)).normalize_or(t.any_orthonormal_vector()) };
            x0 = x;
            let y = t.cross(x);
            rings.push((0..sides).map(|k| { let a = k as f32 / sides as f32 * std::f32::consts::TAU; line[i].0 + (x * a.cos() + y * a.sin()) * line[i].1 }).collect());
        }
        let mut at = 0.0;
        for i in 0..n - 1 {
            let long = (line[i + 1].0 - line[i].0).length();
            for k in 0..sides {
                let j = (k + 1) % sides;
                let (u0, u1) = (k as f32 / sides as f32, (k + 1) as f32 / sides as f32);
                self.face(m, &[rings[i][k], rings[i][j], rings[i + 1][j], rings[i + 1][k]], &[Vec2::new(u0, -at), Vec2::new(u1, -at), Vec2::new(u1, -at - long), Vec2::new(u0, -at - long)], sides > 4);
            }
            at += long;
        }
        if closed {
            let uv = vec![Vec2::splat(0.5); sides];
            let first: Vec<Vec3> = rings[0].iter().rev().copied().collect();
            self.face(m, &first, &uv, false);
            let last = rings[n - 1].clone();
            self.face(m, &last, &uv, false);
        }
    }

    fn block(&mut self, m: usize, lo: Vec3, hi: Vec3) {
        let c = |x: bool, y: bool, z: bool| Vec3::new(if x { hi.x } else { lo.x }, if y { hi.y } else { lo.y }, if z { hi.z } else { lo.z });
        let sides = [
            ([c(true, false, false), c(true, true, false), c(true, true, true), c(true, false, true)], 0),
            ([c(false, true, false), c(false, false, false), c(false, false, true), c(false, true, true)], 0),
            ([c(false, false, false), c(true, false, false), c(true, false, true), c(false, false, true)], 1),
            ([c(true, true, false), c(false, true, false), c(false, true, true), c(true, true, true)], 1),
            ([c(false, false, true), c(true, false, true), c(true, true, true), c(false, true, true)], 2),
            ([c(false, true, false), c(true, true, false), c(true, false, false), c(false, false, false)], 2),
        ];
        for (p, axis) in sides {
            let uv = p.map(|p| match axis { 0 => Vec2::new(p.y, -p.z), 1 => Vec2::new(p.x, -p.z), _ => Vec2::new(p.x, p.y) });
            self.face(m, &p, &uv, false);
        }
    }

    /// An arm out of a column at `z` over the road (`side` -1) or the footway (1), with its
    /// head, and the light under it.
    fn lamp(&mut self, z: f32, from: f32, arm: f32, side: f32, glow: Glow, m: usize) {
        let up = 0.10 + arm * 0.16;
        let line: Vec<(Vec3, f32)> = (0..=6).map(|i| { let t = i as f32 / 6.0; (Vec3::new(side * (from + (arm - from) * t), 0.0, z + up * (t * std::f32::consts::FRAC_PI_2).sin()), 0.032 - 0.006 * t) }).collect();
        self.tube(m, &line, 6, false);
        self.head(Vec3::new(side * arm, 0.0, z + up), side, glow, z * 1.6);
    }

    /// A lamp's head at the end `e` of an arm, reaching out to `side`, and its light.
    fn head(&mut self, e: Vec3, side: f32, glow: Glow, range: f32) {
        // (the head: a flat case, thinner outwards, lit underneath)
        let (x0, x1) = if side < 0.0 { (e.x - 0.58, e.x + 0.06) } else { (e.x - 0.06, e.x + 0.58) };
        self.block(DARK, Vec3::new(x0, -0.13, e.z - 0.035), Vec3::new(x1, 0.13, e.z + 0.045));
        let mid = (x0 + x1) / 2.0 + side * 0.05;
        self.block(LIT, Vec3::new(mid - 0.20, -0.095, e.z - 0.047), Vec3::new(mid + 0.20, 0.095, e.z - 0.034));
        self.light(Vec3::new(mid, 0.0, e.z - 0.10), glow, range, 0.8);
    }

    /// A tube along a bend from `p` over `c` to `q`, thinner towards its end.
    fn bend(&mut self, m: usize, p: Vec3, c: Vec3, q: Vec3, r: (f32, f32)) {
        let n = 9;
        let line: Vec<(Vec3, f32)> = (0..=n).map(|i| { let t = i as f32 / n as f32; (p * (1.0 - t) * (1.0 - t) + c * 2.0 * t * (1.0 - t) + q * t * t, r.0 + (r.1 - r.0) * t) }).collect();
        self.tube(m, &line, 8, true);
    }

    /// A globe of milk glass on its holder, its middle at `at`.
    fn globe(&mut self, at: Vec3, r: f32, glow: Glow) {
        let n = 7;
        let ring = |i: usize| { let a = i as f32 / n as f32 * std::f32::consts::PI; (at - Vec3::Z * r * a.cos(), (r * a.sin()).max(0.012)) };
        let line: Vec<(Vec3, f32)> = (0..=n).map(ring).collect();
        self.tube(LIT, &line, 12, true);
        self.tube(DARK, &[(at - Vec3::Z * (r + 0.09), 0.045), (at - Vec3::Z * (r + 0.02), 0.085), (at - Vec3::Z * (r - 0.03), 0.075)], 8, true);
        self.light(at, glow, 9.0, 0.95);
    }

    /// A transformer: a tank with its fins and bushings, from `lo` up, its fins to +x.
    fn tank(&mut self, x: f32, z: f32) {
        self.block(GREY, Vec3::new(x, -0.38, z), Vec3::new(x + 0.56, 0.38, z + 0.85));
        for i in 0..7 { let y = -0.33 + i as f32 * 0.11; self.block(GREY, Vec3::new(x + 0.56, y - 0.012, z + 0.08), Vec3::new(x + 0.68, y + 0.012, z + 0.74)) }
        for i in 0..3 { self.insulator(Vec3::new(x + 0.28, -0.22 + i as f32 * 0.22, z + 1.0)) }
    }

    /// The door for a column's fuse.
    fn door(&mut self, r: f32) {
        self.block(DARK, Vec3::new(r - 0.02, -0.045, 0.55), Vec3::new(r + 0.008, 0.045, 0.85));
    }

    fn light(&mut self, pos: Vec3, glow: Glow, range: f32, size: f32) {
        self.lights.push(Light { kind: LightKind::Glow, pos, dir: Vec3::NEG_Z, color: glow.rgb(), size, range: 0.0, cone: None, when: When::Night, star: false, brightness: 0.9 });
        self.lights.push(Light { kind: LightKind::Ground, pos, dir: Vec3::NEG_Z, color: glow.rgb(), size: 0.0, range: range.clamp(5.0, 18.0), cone: None, when: When::Night, star: false, brightness: 1.0 });
    }

    /// An insulator of brown or white china on its pin.
    fn insulator(&mut self, at: Vec3) {
        self.tube(DARK, &[(at - Vec3::Z * 0.16, 0.010), (at - Vec3::Z * 0.06, 0.010)], 4, false);
        self.tube(CHINA, &[(at - Vec3::Z * 0.09, 0.050), (at - Vec3::Z * 0.045, 0.042), (at - Vec3::Z * 0.04, 0.034), (at + Vec3::Z * 0.0, 0.026), (at + Vec3::Z * 0.025, 0.010)], 8, true);
    }
}

fn material(m: usize, glow: Glow) -> Material {
    let mat = |name: &str, file: &str| Material { name: name.into(), color: [1.0; 4], texture: Some(file.into()), specular: [0.05; 3], ..Default::default() };
    let g = glow.rgb().map(|c| c as f32 / 255.0);
    match m {
        STEEL => Material { specular: [0.3; 3], power: 24.0, ..mat("Steel", "om_steel.png") },
        DARK => Material { color: [0.16, 0.17, 0.18, 1.0], specular: [0.15; 3], ..mat("Dark", "om_coat.png") },
        WOOD => mat("Wood", "om_pole_wood.png"),
        CONCRETE => mat("Concrete", "om_pole_concrete.png"),
        LIT => Material { color: [g[0], g[1], g[2], 1.0], emissive: [0.55; 3], ..mat("Lit", "om_diffuser.png") },
        CHINA => Material { color: [0.36, 0.20, 0.13, 1.0], specular: [0.5; 3], power: 40.0, ..mat("China", "om_coat.png") },
        _ => Material { color: [0.55, 0.57, 0.58, 1.0], specular: [0.15; 3], ..mat("Grey", "om_coat.png") },
    }
}

const NAMES: [&str; COUNT] = ["Steel", "Dark", "Wood", "Concrete", "Lit", "China", "Grey"];

fn source(name: String, b: Build, glow: Glow, collision: bool) -> Source {
    let parts = b.mesh.into_iter().enumerate().filter(|(_, m)| !m.is_empty()).map(|(i, m)| Part::new(NAMES[i], m)).collect();
    Source { name, model: Model { parts, materials: (0..COUNT).map(|m| material(m, glow)).collect() }, lights: b.lights, abs_height: true, collision, ..Default::default() }
}

fn write(content: &Path, stem: &str, make: impl FnOnce() -> Source) -> anyhow::Result<String> {
    let rel = format!("{FOLDER}\\{stem}.sco");
    let path = omsi_cfg::resolve_path(content, &rel);
    if !path.is_file() {
        let tex = path.parent().unwrap_or(content).join("texture");
        surfaces::keep(&tex, "om_steel.png", || surfaces::steel(14))?;
        surfaces::keep(&tex, "om_coat.png", || surfaces::coat(15))?;
        surfaces::keep(&tex, "om_diffuser.png", || surfaces::diffuser(19))?;
        surfaces::keep(&tex, "om_pole_wood.png", || surfaces::pole_wood(31))?;
        surfaces::keep(&tex, "om_pole_concrete.png", || surfaces::pole_concrete(32))?;
        let roots = Roots { omsi: content.to_path_buf(), content: content.to_path_buf() };
        let mut src = make();
        surfaces::keep_dyed(&tex, &surfaces::dye(&mut src.model.materials))?;
        crate::editable::save(&roots, &rel, &src)?;
    }
    Ok(rel)
}

impl Look {
    fn build(&self) -> Build {
        let mut b = Build::new();
        let tall = self.tall as f32;
        let arm = self.arm as f32;
        match self.kind {
            Kind::Arm | Kind::Twin => {
                b.block(STEEL, Vec3::new(-0.17, -0.17, -0.05), Vec3::new(0.17, 0.17, 0.02));
                b.tube(STEEL, &[(Vec3::new(0.0, 0.0, -0.3), 0.092), (Vec3::Z * 1.1, 0.092), (Vec3::Z * 1.16, 0.078), (Vec3::Z * tall, 0.045)], 10, true);
                // (the little door for its fuse)
                b.block(DARK, Vec3::new(0.070, -0.045, 0.55), Vec3::new(0.098, 0.045, 0.85));
                b.lamp(tall - 0.12, 0.03, arm, -1.0, self.glow, STEEL);
                if self.kind == Kind::Twin { b.lamp(tall - 0.12, 0.03, arm, 1.0, self.glow, STEEL) }
            }
            Kind::Lantern => {
                b.tube(DARK, &[(Vec3::Z * -0.2, 0.15), (Vec3::Z * 0.22, 0.15), (Vec3::Z * 0.28, 0.11), (Vec3::Z * 0.75, 0.085), (Vec3::Z * 0.80, 0.10), (Vec3::Z * 0.85, 0.06), (Vec3::Z * (tall - 0.75), 0.042), (Vec3::Z * (tall - 0.70), 0.075), (Vec3::Z * (tall - 0.62), 0.05)], 10, true);
                // (four panes leaning out, a hat over them)
                let (z0, z1) = (tall - 0.60, tall - 0.14);
                let (r0, r1) = (0.105f32, 0.175f32);
                for k in 0..4 {
                    let q = glam::Quat::from_rotation_z(k as f32 * std::f32::consts::FRAC_PI_2);
                    let p = [Vec3::new(r0, -r0, z0), Vec3::new(r0, r0, z0), Vec3::new(r1, r1, z1), Vec3::new(r1, -r1, z1)].map(|p| q * p);
                    b.face(LIT, &p, &[Vec2::new(0.1, 0.9), Vec2::new(0.9, 0.9), Vec2::new(0.9, 0.1), Vec2::new(0.1, 0.1)], false);
                    let (e0, e1) = (q * Vec3::new(r0, r0, z0), q * Vec3::new(r1, r1, z1));
                    b.tube(DARK, &[(e0, 0.011), (e1, 0.011)], 4, false);
                    let hat = [q * Vec3::new(0.215, -0.215, z1), q * Vec3::new(0.215, 0.215, z1), Vec3::new(0.0, 0.0, tall + 0.04)];
                    b.face(DARK, &hat, &[Vec2::ZERO, Vec2::new(0.4, 0.0), Vec2::new(0.2, 0.3)], false);
                }
                let s = 0.215;
                b.face(DARK, &[Vec3::new(-s, s, z1), Vec3::new(s, s, z1), Vec3::new(s, -s, z1), Vec3::new(-s, -s, z1)], &[Vec2::ZERO; 4], false);
                b.tube(DARK, &[(Vec3::Z * (tall + 0.02), 0.02), (Vec3::Z * (tall + 0.10), 0.028), (Vec3::Z * (tall + 0.14), 0.004)], 6, true);
                b.light(Vec3::Z * (tall - 0.38), self.glow, 8.0, 0.75);
            }
            Kind::Wood => {
                b.tube(WOOD, &[(Vec3::Z * -0.4, 0.145), (Vec3::Z * (tall * 0.5), 0.120), (Vec3::Z * (tall + 0.05), 0.095)], 9, true);
                b.block(WOOD, Vec3::new(-0.98, 0.09, tall - 0.42), Vec3::new(0.98, 0.18, tall - 0.29));
                for s in [-1.0f32, 1.0] { b.tube(DARK, &[(Vec3::new(0.62 * s, 0.135, tall - 0.36), 0.014), (Vec3::new(0.10 * s, 0.11, tall - 0.92), 0.014)], 4, false) }
                for h in self.kind.held(tall).iter().take(4) { b.insulator(Vec3::new(h[0], 0.135, h[1])) }
                self.lower(&mut b, tall);
            }
            Kind::Concrete => {
                b.tube(CONCRETE, &[(Vec3::Z * -0.4, 0.180), (Vec3::Z * (tall * 0.5), 0.145), (Vec3::Z * tall, 0.105)], 10, true);
                b.block(GREY, Vec3::new(-1.08, 0.10, tall - 0.38), Vec3::new(1.08, 0.19, tall - 0.28));
                b.block(GREY, Vec3::new(-0.13, -0.13, tall - 0.40), Vec3::new(0.13, 0.13, tall - 0.26));
                let held = self.kind.held(tall);
                for h in [held[0], held[2]] { b.insulator(Vec3::new(h[0], 0.145, h[1])) }
                b.insulator(Vec3::new(0.0, 0.0, held[1][1]));
                self.lower(&mut b, tall);
            }
            Kind::Fork => {
                b.block(STEEL, Vec3::new(-0.20, -0.20, -0.05), Vec3::new(0.20, 0.20, 0.025));
                let part = tall - 1.55;
                b.tube(STEEL, &[(Vec3::Z * -0.3, 0.105), (Vec3::Z * 1.3, 0.105), (Vec3::Z * 1.38, 0.085), (Vec3::Z * part, 0.062)], 10, true);
                b.door(0.105);
                for s in [-1.0f32, 1.0] {
                    b.bend(STEEL, Vec3::new(0.0, 0.0, part - 0.12), Vec3::new(s * arm * 0.12, 0.0, tall - 0.62), Vec3::new(s * arm, 0.0, tall), (0.045, 0.028));
                    b.head(Vec3::new(s * arm, 0.0, tall), s, self.glow, tall * 1.6);
                }
            }
            Kind::Curved => {
                let from = tall - 1.7;
                b.tube(STEEL, &[(Vec3::Z * -0.3, 0.098), (Vec3::Z * 1.0, 0.098), (Vec3::Z * 1.07, 0.082), (Vec3::Z * from, 0.056)], 10, true);
                b.door(0.098);
                b.bend(STEEL, Vec3::new(0.0, 0.0, from - 0.03), Vec3::new(0.0, 0.0, tall + 0.05), Vec3::new(-arm, 0.0, tall), (0.055, 0.030));
                b.head(Vec3::new(-arm, 0.0, tall), -1.0, self.glow, tall * 1.6);
            }
            Kind::Globe | Kind::Globes => {
                b.tube(DARK, &[(Vec3::Z * -0.2, 0.13), (Vec3::Z * 0.18, 0.13), (Vec3::Z * 0.24, 0.085), (Vec3::Z * 0.62, 0.07), (Vec3::Z * 0.68, 0.085), (Vec3::Z * 0.73, 0.05), (Vec3::Z * (tall - 0.55), 0.038)], 10, true);
                if self.kind == Kind::Globe {
                    b.globe(Vec3::Z * (tall - 0.22), 0.22, self.glow);
                } else {
                    let r = 0.19;
                    b.globe(Vec3::Z * (tall - r), r, self.glow);
                    for s in [-1.0f32, 1.0] {
                        let e = Vec3::new(s * 0.52, 0.0, tall - 0.95);
                        b.bend(DARK, Vec3::new(0.0, 0.0, tall - 1.25), Vec3::new(s * 0.52, 0.0, tall - 1.42), e - Vec3::Z * 0.10, (0.024, 0.020));
                        b.globe(e + Vec3::Z * r, r, self.glow);
                    }
                    b.tube(DARK, &[(Vec3::Z * (tall - 0.60), 0.034), (Vec3::Z * (tall - 2.0 * r - 0.02), 0.030)], 8, true);
                }
            }
            Kind::Mast => {
                b.block(CONCRETE, Vec3::new(-0.45, -0.45, -0.3), Vec3::new(0.45, 0.45, 0.10));
                b.tube(STEEL, &[(Vec3::Z * 0.0, 0.20), (Vec3::Z * (tall * 0.5), 0.145), (Vec3::Z * tall, 0.085)], 12, true);
                b.door(0.195);
                let z = tall - 0.35;
                let n = 16;
                let ring: Vec<(Vec3, f32)> = (0..=n).map(|i| { let a = i as f32 / n as f32 * std::f32::consts::TAU; (Vec3::new(a.cos() * 0.75, a.sin() * 0.75, z), 0.03) }).collect();
                b.tube(STEEL, &ring, 5, false);
                for i in 0..6 {
                    let a = i as f32 / 6.0 * std::f32::consts::TAU;
                    let q = glam::Quat::from_rotation_z(a);
                    b.tube(STEEL, &[(Vec3::Z * z, 0.022), (q * Vec3::X * 0.75 + Vec3::Z * z, 0.022)], 5, false);
                    // (a floodlight leaning out: its case, its glass under it)
                    let out = q * Vec3::X;
                    let side = q * Vec3::Y;
                    let c = out * 0.98 + Vec3::Z * (z - 0.06);
                    let (d, up) = (out * 0.24 - Vec3::Z * 0.08, Vec3::new(out.x * 0.30, out.y * 0.30, 0.95).normalize() * 0.07);
                    let p = |a: f32, b: f32, h: f32| c + d * a + side * 0.21 * b + up * h;
                    let corner = [p(-1.0, -1.0, 1.0), p(1.0, -1.0, 1.0), p(1.0, 1.0, 1.0), p(-1.0, 1.0, 1.0)];
                    let low = [p(-1.0, 1.0, -1.0), p(1.0, 1.0, -1.0), p(1.0, -1.0, -1.0), p(-1.0, -1.0, -1.0)];
                    let uv = [Vec2::ZERO, Vec2::X, Vec2::ONE, Vec2::Y];
                    b.face(DARK, &corner, &uv, false);
                    b.face(LIT, &low, &uv, false);
                    for k in 0..4 { let j = (k + 1) % 4; let l = [low[3], low[2], low[1], low[0]]; b.face(DARK, &[l[k], l[j], corner[j], corner[k]], &uv, false) }
                    if i % 2 == 0 { b.light(c + out * 0.2 - Vec3::Z * 0.15, self.glow, 18.0, 1.1) }
                }
            }
            Kind::Bundle => {
                b.tube(WOOD, &[(Vec3::Z * -0.4, 0.125), (Vec3::Z * (tall * 0.5), 0.105), (Vec3::Z * tall, 0.085)], 9, true);
                // (the clamp the bundle hangs from, and a box with the houses' cables)
                b.block(GREY, Vec3::new(-0.16, -0.05, tall - 0.42), Vec3::new(-0.08, 0.05, tall - 0.30));
                b.block(DARK, Vec3::new(-0.11, 0.08, tall - 0.95), Vec3::new(0.11, 0.21, tall - 0.62));
                self.lower(&mut b, tall);
            }
            Kind::Medium => {
                b.tube(CONCRETE, &[(Vec3::Z * -0.4, 0.200), (Vec3::Z * (tall * 0.5), 0.155), (Vec3::Z * tall, 0.110)], 10, true);
                b.block(GREY, Vec3::new(-0.98, 0.11, tall - 0.30), Vec3::new(0.98, 0.20, tall - 0.20));
                for s in [-1.0f32, 1.0] { b.tube(GREY, &[(Vec3::new(0.70 * s, 0.155, tall - 0.24), 0.018), (Vec3::new(0.09 * s, 0.12, tall - 0.85), 0.018)], 4, false) }
                for h in self.kind.held(tall).iter().take(3) {
                    let y = if h[0] == 0.0 { 0.0 } else { 0.155 };
                    let at = Vec3::new(h[0], y, h[1] - 0.01);
                    // (three skirts of china, one over the other)
                    b.tube(CHINA, &[(at - Vec3::Z * 0.27, 0.030), (at - Vec3::Z * 0.24, 0.075), (at - Vec3::Z * 0.20, 0.032), (at - Vec3::Z * 0.17, 0.070), (at - Vec3::Z * 0.13, 0.030), (at - Vec3::Z * 0.10, 0.062), (at - Vec3::Z * 0.05, 0.026), (at, 0.022)], 10, true);
                }
                self.lower(&mut b, tall);
            }
            Kind::Double => {
                for s in [-1.0f32, 1.0] { b.tube(CONCRETE, &[(Vec3::new(s, 0.0, -0.4), 0.180), (Vec3::new(s, 0.0, tall * 0.5), 0.145), (Vec3::new(s, 0.0, tall), 0.110)], 10, true) }
                b.block(GREY, Vec3::new(-1.20, 0.11, tall - 0.30), Vec3::new(1.20, 0.20, tall - 0.20));
                for h in self.kind.held(tall).iter().take(3) { b.insulator(Vec3::new(h[0], 0.155, h[1])); }
                // the platform, the transformer on it, its switches over it
                let z = tall - 5.2;
                for y in [-0.20f32, 0.20] { b.block(GREY, Vec3::new(-1.15, y - 0.05, z - 0.12), Vec3::new(1.15, y + 0.05, z)) }
                b.block(GREY, Vec3::new(-0.75, -0.42, z), Vec3::new(0.75, 0.42, z + 0.04));
                b.tank(-0.34, z + 0.05);
                b.block(GREY, Vec3::new(-1.10, 0.10, z + 2.35), Vec3::new(1.10, 0.17, z + 2.43));
                for i in 0..3 {
                    let x = (i as f32 - 1.0) * 0.55;
                    b.insulator(Vec3::new(x, 0.135, z + 2.62));
                    b.tube(DARK, &[(Vec3::new(x, 0.12, z + 2.62), 0.007), (Vec3::new(x * 0.4 - 0.06, -0.22 + i as f32 * 0.22, z + 1.12), 0.007)], 3, false);
                    b.tube(DARK, &[(Vec3::new(x, 0.135, z + 2.64), 0.007), (Vec3::new(x * 1.5, 0.155, tall + 0.04), 0.007)], 3, false);
                }
                b.block(GREY, Vec3::new(0.86, 0.16, 1.3), Vec3::new(1.14, 0.36, 1.9));
                b.tube(DARK, &[(Vec3::new(-0.86, 0.0, tall - 2.56), 0.012), (Vec3::new(-0.80, 0.0, tall - 2.57), 0.014)], 4, true);
                if self.lamp { b.lamp(tall - 1.6, 1.08, self.arm as f32 + 1.0, -1.0, self.glow, GREY) }
            }
            Kind::Phone => {
                b.tube(WOOD, &[(Vec3::Z * -0.4, 0.105), (Vec3::Z * (tall * 0.5), 0.088), (Vec3::Z * tall, 0.070)], 8, true);
                b.block(GREY, Vec3::new(-0.09, 0.06, tall - 1.05), Vec3::new(0.09, 0.17, tall - 0.75));
                self.lower(&mut b, tall);
            }
        }
        b
    }

    /// What a cable post has under its crossarm: the hooks of the cables there, a light, a
    /// transformer.
    fn lower(&self, b: &mut Build, tall: f32) {
        let held = self.kind.held(tall);
        for h in held.iter().filter(|h| h[1] < tall - if matches!(self.kind, Kind::Bundle | Kind::Phone) { 0.0 } else { 1.0 }) {
            let r = h[0].signum() * 0.07;
            b.tube(DARK, &[(Vec3::new(r, 0.0, h[1] + 0.05), 0.012), (Vec3::new(h[0], 0.0, h[1] + 0.03), 0.014)], 4, true);
        }
        if self.lamp { b.lamp(tall - 2.05, 0.10, self.arm as f32, -1.0, self.glow, GREY) }
        if self.transformer && self.kind.tank() {
            // (on the side away from the road)
            let z = tall - 3.9;
            b.tank(0.24, z);
            b.block(DARK, Vec3::new(0.08, -0.42, z - 0.10), Vec3::new(0.86, -0.32, z));
            b.block(DARK, Vec3::new(0.08, 0.32, z - 0.10), Vec3::new(0.86, 0.42, z));
        }
    }

    /// The post's object: its relative path, written the first time.
    pub fn file(&self, content: &Path) -> anyhow::Result<String> {
        let glow = match self.glow { Glow::White => 'w', Glow::Sodium => 's' };
        let lit = !self.kind.cables() || self.lamp;
        let stem = format!("{}_{}{}{}{}", if self.kind.cables() { "post" } else { "light" }, self.kind.key(), (self.tall * 10.0).round() as i64, if lit { format!("_{}{glow}", (self.arm * 10.0).round() as i64) } else { String::new() }, if self.transformer && self.kind.tank() { "_t" } else { "" });
        write(content, &stem, || source(self.kind.name().to_string(), self.build(), self.glow, true))
    }
}

/// What an object of openMapper's own is, by its file: a light, a cable post (its kind and how
/// high it is) or the cables between two of them (how long they are).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Own {
    Light,
    Post(Kind, f64),
    Cables(f64),
}

pub fn own(file: &str) -> Option<Own> {
    let f = file.replace('/', "\\").to_lowercase();
    let stem = f.strip_prefix(&FOLDER.to_lowercase())?.strip_prefix('\\')?.strip_suffix(".sco")?;
    let mut p = stem.split('_');
    match (p.next()?, p.next()?) {
        ("light", _) => Some(Own::Light),
        ("post", w) => {
            let kind = Kind::ALL.into_iter().find(|k| k.cables() && w.starts_with(k.key())).unwrap_or(Kind::Concrete);
            Some(Own::Post(kind, w.get(1..)?.parse::<f64>().ok()? / 10.0))
        }
        ("cables", l) => Some(Own::Cables(l.parse::<f64>().ok()? / 100.0)),
        _ => None,
    }
}

/// A post as its cables see it: its foot, its heading, what it is.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Held {
    pub at: DVec3,
    pub heading: f64,
    pub kind: Kind,
    pub tall: f64,
}

/// The cables from one post to another: their object and its heading (it stands at the first
/// post's foot, its y towards the other).
pub fn cables(content: &Path, a: &Held, b: &Held) -> anyhow::Result<(String, f64)> {
    let d = b.at - a.at;
    let long = d.truncate().length();
    let h = crate::roads::norm_deg(d.x.atan2(d.y).to_degrees());
    let ends = |p: &Held, foot: DVec3| -> Vec<[f32; 5]> {
        let turn = (p.heading - h).rem_euclid(360.0);
        // (a post that looks the other way holds the same cables, left for right)
        let flip = (90.0..270.0).contains(&turn);
        let r = (turn as f32).to_radians();
        p.kind.held(p.tall as f32).iter().map(|c| {
            let (x, y) = (if flip { -c[0] } else { c[0] }, c[4]);
            let (x, y) = (x * r.cos() + y * r.sin(), -x * r.sin() + y * r.cos());
            [foot.x as f32 + x, foot.y as f32 + y, foot.z as f32 + c[1], c[2], c[3]]
        }).collect()
    };
    let (mut p, mut q) = (ends(a, DVec3::ZERO), ends(b, DVec3::new(0.0, long, d.z)));
    // (posts of two kinds: as many as both hold, each to the nearest in height)
    if a.kind != b.kind {
        let n = p.len().min(q.len());
        let top = |v: &mut Vec<[f32; 5]>| v.sort_by(|a, b| b[2].total_cmp(&a[2]).then(a[0].total_cmp(&b[0])));
        top(&mut p);
        top(&mut q);
        p.truncate(n);
        q.truncate(n);
    }
    let round = |v: f32| (v * 20.0).round() / 20.0;
    for v in p.iter_mut().chain(q.iter_mut()) { for c in v.iter_mut().take(3) { *c = round(*c) } }
    let hash = {
        use std::hash::{Hash, Hasher};
        let mut s = std::collections::hash_map::DefaultHasher::new();
        for v in p.iter().chain(&q) { for c in v { ((c * 1000.0).round() as i64).hash(&mut s) } }
        s.finish()
    };
    let rel = write(content, &format!("cables_{}_{hash:016x}", (long * 100.0).round() as i64), || {
        let mut m = Build::new();
        for (u, v) in p.iter().zip(&q) {
            let (from, to) = (Vec3::new(u[0], u[1], u[2]), Vec3::new(v[0], v[1], v[2]));
            let sag = (to - from).length() * 0.022 * u[4];
            let n = 8;
            let line: Vec<(Vec3, f32)> = (0..=n).map(|i| { let t = i as f32 / n as f32; (from.lerp(to, t) - Vec3::Z * sag * 4.0 * t * (1.0 - t), u[3]) }).collect();
            m.tube(DARK, &line, 3, false);
        }
        source(tr("Cables", "Cables").to_string(), m, Glow::White, false)
    })?;
    Ok((rel, h))
}
