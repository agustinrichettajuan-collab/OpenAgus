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
}

impl Kind {
    pub const ALL: [Kind; 5] = [Kind::Arm, Kind::Twin, Kind::Lantern, Kind::Wood, Kind::Concrete];

    pub fn name(self) -> &'static str {
        match self {
            Kind::Arm => tr("Street light with an arm", "Street light with an arm"),
            Kind::Twin => tr("Street light with two arms", "Street light with two arms"),
            Kind::Lantern => tr("Lantern", "Lantern"),
            Kind::Wood => tr("Wooden post with cables", "Wooden post with cables"),
            Kind::Concrete => tr("Concrete post with cables", "Concrete post with cables"),
        }
    }

    pub fn cables(self) -> bool {
        matches!(self, Kind::Wood | Kind::Concrete)
    }

    /// How high it is (m) and how far apart they stand, where nothing else is said.
    pub fn usual(self) -> (f64, f64) {
        match self {
            Kind::Arm => (9.0, 28.0),
            Kind::Twin => (10.0, 30.0),
            Kind::Lantern => (4.2, 18.0),
            Kind::Wood => (8.5, 30.0),
            Kind::Concrete => (9.5, 35.0),
        }
    }

    fn key(self) -> char {
        match self { Kind::Arm => 'a', Kind::Twin => 't', Kind::Lantern => 'l', Kind::Wood => 'w', Kind::Concrete => 'c' }
    }

    /// Where its cables are held: across it, how high, how thick (radius), how far they sag
    /// against the others, and how far along the road from its middle.
    fn held(self, tall: f32) -> Vec<[f32; 5]> {
        match self {
            Kind::Wood => vec![[-0.82, tall - 0.12, 0.012, 1.0, 0.135], [-0.30, tall - 0.12, 0.012, 1.0, 0.135], [0.30, tall - 0.12, 0.012, 1.0, 0.135], [0.82, tall - 0.12, 0.012, 1.0, 0.135], [-0.17, tall - 1.35, 0.028, 1.15, 0.0], [0.15, tall - 2.30, 0.016, 1.5, 0.0], [0.15, tall - 2.55, 0.011, 1.7, 0.0]],
            Kind::Concrete => vec![[-0.95, tall - 0.10, 0.012, 1.0, 0.145], [0.0, tall + 0.16, 0.012, 1.0, 0.0], [0.95, tall - 0.10, 0.012, 1.0, 0.145], [-0.20, tall - 1.75, 0.030, 1.15, 0.0], [0.18, tall - 2.75, 0.017, 1.5, 0.0]],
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
        let e = Vec3::new(side * arm, 0.0, z + up);
        // (the head: a flat case, thinner outwards, lit underneath)
        let (x0, x1) = if side < 0.0 { (e.x - 0.58, e.x + 0.06) } else { (e.x - 0.06, e.x + 0.58) };
        self.block(DARK, Vec3::new(x0, -0.13, e.z - 0.035), Vec3::new(x1, 0.13, e.z + 0.045));
        let mid = (x0 + x1) / 2.0 + side * 0.05;
        self.block(LIT, Vec3::new(mid - 0.20, -0.095, e.z - 0.047), Vec3::new(mid + 0.20, 0.095, e.z - 0.034));
        self.light(Vec3::new(mid, 0.0, e.z - 0.10), glow, z * 1.6, 0.8);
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
        }
        b
    }

    /// What a cable post has under its crossarm: the hooks of the cables there, a light, a
    /// transformer.
    fn lower(&self, b: &mut Build, tall: f32) {
        let held = self.kind.held(tall);
        for h in held.iter().filter(|h| h[1] < tall - 1.0) {
            let r = h[0].signum() * 0.09;
            b.tube(DARK, &[(Vec3::new(r, 0.0, h[1] + 0.05), 0.012), (Vec3::new(h[0], 0.0, h[1] + 0.03), 0.014)], 4, true);
        }
        if self.lamp { b.lamp(tall - 2.05, 0.10, self.arm as f32, -1.0, self.glow, GREY) }
        if self.transformer {
            // (a tank with its fins and bushings, on the side away from the road)
            let z = tall - 3.9;
            b.block(GREY, Vec3::new(0.24, -0.38, z), Vec3::new(0.80, 0.38, z + 0.85));
            for i in 0..7 { let y = -0.33 + i as f32 * 0.11; b.block(GREY, Vec3::new(0.80, y - 0.012, z + 0.08), Vec3::new(0.92, y + 0.012, z + 0.74)) }
            b.block(DARK, Vec3::new(0.08, -0.42, z - 0.10), Vec3::new(0.86, -0.32, z));
            b.block(DARK, Vec3::new(0.08, 0.32, z - 0.10), Vec3::new(0.86, 0.42, z));
            for i in 0..3 { b.insulator(Vec3::new(0.52, -0.22 + i as f32 * 0.22, z + 1.0)) }
        }
    }

    /// The post's object: its relative path, written the first time.
    pub fn file(&self, content: &Path) -> anyhow::Result<String> {
        let glow = match self.glow { Glow::White => 'w', Glow::Sodium => 's' };
        let lit = !self.kind.cables() || self.lamp;
        let stem = format!("{}_{}{}{}{}", if self.kind.cables() { "post" } else { "light" }, self.kind.key(), (self.tall * 10.0).round() as i64, if lit { format!("_{}{glow}", (self.arm * 10.0).round() as i64) } else { String::new() }, if self.transformer { "_t" } else { "" });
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
            let kind = if w.starts_with('w') { Kind::Wood } else { Kind::Concrete };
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
