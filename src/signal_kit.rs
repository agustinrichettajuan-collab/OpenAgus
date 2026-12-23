//! The traffic lights junctions get: how they look ([`Look`]) and openMapper's own models for
//! them ([`Piece`]) - a column by the kerb, a column with an arm over the road and a head
//! hanging from it, heads fixed to the side of a column (a turn's arrow, the pedestrians'),
//! made of housings with visors, lenses with the pattern of their diodes and, if wanted, a
//! black backing board. Each is an object like any made in openMapper, so it can be opened and
//! changed, and is lit by the junction as OMSI 2's own heads are: its lenses face -y.

use std::f32::consts::PI;
use std::path::Path;

use glam::{Vec2, Vec3};
use openmapper_mesh::{Material, Mesh, Model, Part};

use crate::editable::{Lamp, Light, LightKind, PartVar, Signal, Source, When};
use crate::install::Roots;

/// Where the lights of a junction come from.
#[derive(Debug, Clone, Default, PartialEq)]
pub enum Kind {
    /// OMSI 2's own heads on its small poles.
    #[default]
    Omsi,
    /// An arm over the road where two lanes or more come in, a column elsewhere.
    Auto,
    Post,
    Arm,
    /// An object of the user's, its foot this high (m): 0 stands by itself, higher it hangs on
    /// a bare column.
    Own(String, f64),
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Shell {
    #[default]
    Black,
    Yellow,
    Grey,
}

impl Shell {
    pub const ALL: [Shell; 3] = [Shell::Black, Shell::Yellow, Shell::Grey];

    fn word(self) -> &'static str {
        match self {
            Shell::Black => "black",
            Shell::Yellow => "yellow",
            Shell::Grey => "grey",
        }
    }
}

/// How the traffic lights of a junction look.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Look {
    pub kind: Kind,
    pub shell: Shell,
    /// A black board with a white edge behind each vehicle head.
    pub board: bool,
    /// Another head beyond the junction, for those stopped at the line.
    pub far: bool,
}

impl Look {
    /// What a junction given lights starts with.
    pub fn new_ones() -> Look {
        Look { kind: Kind::Auto, shell: Shell::Black, board: true, far: false }
    }

    /// Whether the models are openMapper's.
    pub fn kit(&self) -> bool {
        matches!(self.kind, Kind::Auto | Kind::Post | Kind::Arm)
    }

    /// As written in a junction's options and in the settings (no spaces in it).
    pub fn words(&self) -> String {
        let kind = match &self.kind {
            Kind::Omsi => "omsi".to_string(),
            Kind::Auto => "auto".into(),
            Kind::Post => "post".into(),
            Kind::Arm => "arm".into(),
            Kind::Own(file, z) => format!("own:{z:.2}:{}", file.replace('%', "%25").replace(' ', "%20").replace(',', "%2C")),
        };
        format!("{kind},{}{}{}", self.shell.word(), if self.board { ",board" } else { "" }, if self.far { ",far" } else { "" })
    }

    pub fn read(v: &str) -> Look {
        let mut l = Look::default();
        for w in v.split(',') {
            match w {
                "omsi" => l.kind = Kind::Omsi,
                "auto" => l.kind = Kind::Auto,
                "post" => l.kind = Kind::Post,
                "arm" => l.kind = Kind::Arm,
                "board" => l.board = true,
                "far" => l.far = true,
                _ => {
                    if let Some((z, file)) = w.strip_prefix("own:").and_then(|r| r.split_once(':')) {
                        l.kind = Kind::Own(file.replace("%2C", ",").replace("%20", " ").replace("%25", "%"), z.parse().unwrap_or(0.0));
                    } else if let Some(s) = Shell::ALL.into_iter().find(|s| s.word() == w) {
                        l.shell = s;
                    }
                }
            }
        }
        l
    }
}

/// What a head shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Face {
    Round,
    /// An arrow across the traffic (a protected turn).
    Arrow,
    /// The pedestrians' standing and walking figures.
    Walk,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Mount {
    /// A column with the head on its front.
    Post,
    /// A column with one head on its front and one hanging from an arm that reaches this many
    /// half metres over the road; `room`: its tip left free for a turn's head.
    Arm { reach: u8, room: bool },
    /// The head alone, beside the one on a column.
    Beside,
    /// The head alone, at the tip of such an arm.
    Tip { reach: u8 },
    /// The head alone, on the front of a column that carries something else on its others.
    Front,
    /// A bare column.
    Bare,
}

/// One of openMapper's models for traffic lights.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Piece {
    pub mount: Mount,
    pub face: Face,
    pub shell: Shell,
    pub board: bool,
    /// Made for traffic on the left: the arm and the turn the other way.
    pub left_hand: bool,
}

const FOLDER: &str = "Sceneryobjects\\openMapper\\Signals";
const TEXTURE: &str = "om_signals.png";

impl Piece {
    fn stem(&self) -> String {
        let mount = match self.mount {
            Mount::Post => "post".to_string(),
            Mount::Arm { reach, room } => format!("arm{:02}{}", reach as u32 * 5, if room { "t" } else { "" }),
            Mount::Beside => "beside".into(),
            Mount::Tip { reach } => format!("tip{:02}", reach as u32 * 5),
            Mount::Front => "front".into(),
            Mount::Bare => return "column".into(),
        };
        let face = match self.face {
            Face::Round => "",
            Face::Arrow => "-arrow",
            Face::Walk => "-walk",
        };
        format!("{mount}{face}-{}{}{}", self.shell.word(), if self.board { "-board" } else { "" }, if self.left_hand { "-left" } else { "" })
    }

    /// The object's file, made the first time it is asked for (one changed by its owner since
    /// stays as it is).
    pub fn file(&self, content: &Path) -> anyhow::Result<String> {
        // (the two kinds of head run different scripts, and a folder has one)
        let sub = match (self.mount, self.face) {
            (Mount::Bare, _) => "Columns",
            (_, Face::Walk) => "People",
            _ => "Cars",
        };
        let stem = self.stem();
        let rel = format!("{FOLDER}\\{sub}\\{stem}.sco");
        let path = omsi_cfg::resolve_path(content, &rel);
        if !path.is_file() {
            let roots = Roots { omsi: content.to_path_buf(), content: content.to_path_buf() };
            let dir = path.parent().unwrap_or(content).join("texture");
            std::fs::create_dir_all(&dir)?;
            let tex = dir.join(TEXTURE);
            if !tex.is_file() {
                atlas().save(&tex)?;
            }
            crate::editable::save(&roots, &rel, &self.source())?;
        }
        Ok(rel)
    }

    /// The model, its lamps and their glows.
    pub fn source(&self) -> Source {
        let mut b = Build { body: Mesh::default(), lit: Vec::new(), lights: Vec::new(), piece: *self };
        let side = if self.left_hand { 1.0 } else { -1.0 };
        match self.mount {
            Mount::Post => {
                let top = if self.face == Face::Walk { 2.95 } else { 3.45 };
                b.column(&[Vec3::ZERO, Vec3::new(0.0, 0.0, top)], 0.057, 0.057);
                b.tube(&[Vec3::new(0.0, 0.0, top), Vec3::new(0.0, 0.0, top + 0.03)], &[0.064, 0.04], STEEL);
                b.on_column(0.0, 0.057);
            }
            Mount::Arm { reach, room } => {
                let reach = reach as f32 * 0.5;
                let path = arm_path(reach + 0.15, side);
                b.column(&path, 0.095, 0.05);
                b.on_column(0.0, 0.085);
                b.hang(side * (reach - if room { 0.7 } else { 0.0 }), &path);
            }
            Mount::Tip { reach } => {
                let reach = reach as f32 * 0.5;
                b.hang(side * reach, &arm_path(reach + 0.15, side));
            }
            Mount::Beside => b.on_column(side * 0.42, 0.057),
            Mount::Front => b.on_column(0.0, 0.085),
            Mount::Bare => b.column(&[Vec3::ZERO, Vec3::new(0.0, 0.0, 3.45)], 0.057, 0.057),
        }
        let paint = |name: &str, on: bool| Material { name: name.into(), color: [1.0; 4], texture: Some(TEXTURE.into()), emissive: if on { [1.0; 3] } else { [0.0; 3] }, specular: [0.08; 3], ..Default::default() };
        let mut parts = vec![Part::new("Body", b.body)];
        let mut part_vars = Vec::new();
        for (lamp, mesh) in b.lit {
            let name = format!("{}Lit", lamp.var());
            parts.push(Part::new(&name, mesh));
            part_vars.push(PartVar { part: name, var: lamp.var().into(), value: 1.0 });
        }
        Source {
            name: format!("Signal {}", self.stem()),
            model: Model { parts, materials: vec![paint("Signal", false), paint("Lit", true)] },
            lights: b.lights,
            signal: (self.mount != Mount::Bare).then(|| Signal { lamps: self.lamps().to_vec() }),
            part_vars,
            ..Default::default()
        }
    }

    fn lamps(&self) -> &'static [Lamp] {
        if self.face == Face::Walk { &[Lamp::Red, Lamp::Green] } else { &[Lamp::Red, Lamp::Yellow, Lamp::Green] }
    }
}

/// The middle of a column with an arm, from its foot to the arm's tip.
fn arm_path(reach: f32, side: f32) -> Vec<Vec3> {
    let mut v = vec![Vec3::ZERO, Vec3::new(0.0, 0.0, 2.4), Vec3::new(0.0, 0.0, 4.6)];
    let bend = reach.min(2.6);
    let (a, c, e) = (Vec2::new(0.0, 4.6), Vec2::new(0.0, 6.55), Vec2::new(bend, 6.6));
    for i in 1..=10 {
        let t = i as f32 / 10.0;
        let p = a * (1.0 - t) * (1.0 - t) + c * 2.0 * t * (1.0 - t) + e * t * t;
        v.push(Vec3::new(p.x * side, 0.0, p.y));
    }
    if reach > bend + 0.05 {
        v.push(Vec3::new(reach * side, 0.0, 6.6 + (reach - bend) * 0.03));
    }
    v
}

// ---------------------------------------------------------------- the picture on it all

/// Cells of the picture, 8 across and 4 down.
type Cell = (u32, u32);
const CELL: u32 = 128;
const BLACK: Cell = (0, 2);
const YELLOW: Cell = (1, 2);
const GREY: Cell = (2, 2);
const STEEL: Cell = (3, 2);
const BOLT: Cell = (4, 2);
const WHITE: Cell = (5, 2);
const BOARD: Cell = (6, 2);

/// A point of a cell (0..1 each way, v downward), kept off its edges.
fn uv(c: Cell, u: f32, v: f32) -> Vec2 {
    let at = |n: u32, t: f32| (n as f32 + 0.03 + t.clamp(0.0, 1.0) * 0.94) / 8.0;
    Vec2::new(at(c.0, u), at(c.1, v) * 2.0)
}

/// The cell of a lens.
fn lens_cell(face: Face, lamp: Lamp, on: bool) -> Cell {
    let n = match lamp {
        Lamp::Red => 0,
        Lamp::Yellow => 1,
        Lamp::Green => 2,
    };
    match (face, on) {
        (Face::Round, false) => (n, 0),
        (Face::Round, true) => (n + 3, 0),
        (Face::Arrow, false) => (6, 0),
        (Face::Arrow, true) => (n, 1),
        (Face::Walk, on) => (3 + n / 2 + if on { 2 } else { 0 }, 1),
    }
}

/// How far a point is from a line between two (all in a cell's own 0..1).
fn to_line(p: Vec2, a: Vec2, b: Vec2) -> f32 {
    let t = ((p - a).dot(b - a) / (b - a).length_squared()).clamp(0.0, 1.0);
    (p - a - (b - a) * t).length()
}

/// Inside a lens' figure (negative inside).
fn figure(face: Face, go: bool, p: Vec2) -> f32 {
    let v = Vec2::new;
    let limbs = |l: &[(f32, f32, f32, f32, f32)]| l.iter().map(|l| to_line(p, v(l.0, l.1), v(l.2, l.3)) - l.4).fold(f32::MAX, f32::min);
    match (face, go) {
        (Face::Round, _) => -1.0,
        (Face::Arrow, _) => limbs(&[(0.2, 0.5, 0.8, 0.5, 0.055), (0.2, 0.5, 0.42, 0.28, 0.055), (0.2, 0.5, 0.42, 0.72, 0.055)]),
        (Face::Walk, false) => ((p - v(0.5, 0.2)).length() - 0.075).min(limbs(&[(0.5, 0.36, 0.5, 0.52, 0.085), (0.38, 0.35, 0.37, 0.56, 0.03), (0.62, 0.35, 0.63, 0.56, 0.03), (0.455, 0.55, 0.455, 0.84, 0.042), (0.545, 0.55, 0.545, 0.84, 0.042)])),
        (Face::Walk, true) => ((p - v(0.54, 0.19)).length() - 0.075).min(limbs(&[(0.53, 0.36, 0.5, 0.53, 0.075), (0.52, 0.34, 0.36, 0.45, 0.03), (0.36, 0.45, 0.31, 0.55, 0.028), (0.56, 0.34, 0.66, 0.47, 0.03), (0.66, 0.47, 0.75, 0.46, 0.028), (0.49, 0.54, 0.4, 0.7, 0.042), (0.4, 0.7, 0.27, 0.84, 0.036), (0.52, 0.54, 0.61, 0.68, 0.042), (0.61, 0.68, 0.64, 0.85, 0.036)])),
    }
}

/// The picture all the models share: lenses dark and lit, plastics, steel.
pub fn atlas() -> image::RgbaImage {
    let mut img = image::RgbaImage::from_pixel(CELL * 8, CELL * 4, image::Rgba([16, 16, 17, 255]));
    let mut cell = |c: Cell, f: &dyn Fn(f32, f32) -> [f32; 3]| {
        for y in 0..CELL {
            for x in 0..CELL {
                // (the part `uv` reaches, 0..1)
                let t = |n: u32| ((n as f32 + 0.5) / CELL as f32 - 0.03) / 0.94;
                let v = f(t(x), t(y)).map(|v| (v * 255.0).round().clamp(0.0, 255.0) as u8);
                img.put_pixel(c.0 * CELL + x, c.1 * CELL + y, image::Rgba([v[0], v[1], v[2], 255]));
            }
        }
    };
    let grain = |x: f32, y: f32| { let s = ((x * 91.7).floor() * 12.9898 + (y * 91.7).floor() * 78.233).sin() * 43758.547; s - s.floor() - 0.5 };
    // the lenses: a hexagonal field of diodes behind tinted glass
    let lens = |face: Face, lamp: Lamp, on: bool, x: f32, y: f32| -> [f32; 3] {
        let p = Vec2::new(x, y);
        let step = 1.0 / 15.0;
        let row = (y / (step * 0.866)).round();
        let col = ((x - if row as i32 % 2 != 0 { step * 0.5 } else { 0.0 }) / step).round();
        let seat = Vec2::new(col * step + if row as i32 % 2 != 0 { step * 0.5 } else { 0.0 }, row * step * 0.866);
        let dot = (1.0 - (p - seat).length() / (step * 0.5)).clamp(0.0, 1.0);
        let lit = match (face, lamp) {
            (Face::Walk, Lamp::Green) => [0.93, 0.97, 1.0],
            (_, Lamp::Red) => [1.0, 0.13, 0.07],
            (_, Lamp::Yellow) => [1.0, 0.68, 0.05],
            (_, Lamp::Green) => [0.1, 1.0, 0.55],
        };
        let inside = (0.5 - figure(face, lamp == Lamp::Green, p) / 0.018).clamp(0.0, 1.0);
        let r = (p - Vec2::splat(0.5)).length() * 2.0;
        if on {
            let k = (0.72 + 0.4 * dot) * (1.05 - 0.18 * r * r);
            // (a hot middle to each diode)
            lit.map(|c| ((c + (1.0 - c) * 0.35 * dot * dot) * k).min(1.0) * inside + 0.035 * (1.0 - inside))
        } else {
            let sheen = (1.0 - (p - Vec2::new(0.36, 0.3)).length() * 2.2).clamp(0.0, 1.0) * 0.07;
            let tint = if face == Face::Round { lit.map(|c| 0.035 + c * 0.13) } else { [0.055; 3] };
            tint.map(|c| c * (0.75 + 0.5 * dot) + sheen)
        }
    };
    for lamp in [Lamp::Red, Lamp::Yellow, Lamp::Green] {
        for face in [Face::Round, Face::Arrow, Face::Walk] {
            if face == Face::Walk && lamp == Lamp::Yellow {
                continue;
            }
            for on in [false, true] {
                cell(lens_cell(face, lamp, on), &|x, y| lens(face, lamp, on, x, y));
            }
        }
    }
    // plastics and paint: a little dirt from above, a little grain
    for (c, rgb, dirt) in [(BLACK, [0.085, 0.087, 0.09], 0.02), (YELLOW, [0.86, 0.62, 0.06], 0.12), (GREY, [0.42, 0.44, 0.45], 0.08), (BOLT, [0.27, 0.28, 0.29], 0.03), (WHITE, [0.88, 0.88, 0.86], 0.07), (BOARD, [0.045, 0.046, 0.048], 0.01)] {
        cell(c, &|x, y| rgb.map(|v| v - dirt * y * 0.6 + grain(x, y) * 0.02));
    }
    // galvanised steel: spangle, and darker toward the foot
    cell(STEEL, &|x, y| {
        let patch = ((x * 9.0).sin() * (y * 13.0).cos() + (x * 23.0 + y * 17.0).sin() * 0.5) * 0.02;
        let foot = ((y - 0.9) / 0.1).clamp(0.0, 1.0) * 0.12;
        [0.55, 0.565, 0.575].map(|v| v + patch + grain(x, y) * 0.035 - foot)
    });
    img
}

// ---------------------------------------------------------------- the shapes

struct Build {
    body: Mesh,
    lit: Vec<(Lamp, Mesh)>,
    lights: Vec<Light>,
    piece: Piece,
}

fn quad(m: &mut Mesh, p: [Vec3; 4], c: Cell) {
    let v = p.map(|p| m.add_vertex(p));
    m.add_face(v.to_vec(), vec![uv(c, 0.0, 1.0), uv(c, 1.0, 1.0), uv(c, 1.0, 0.0), uv(c, 0.0, 0.0)], 0);
}

/// A box from corner to corner.
fn block(m: &mut Mesh, a: Vec3, b: Vec3, c: Cell) {
    let p = |x: f32, y: f32, z: f32| Vec3::new(if x > 0.5 { b.x } else { a.x }, if y > 0.5 { b.y } else { a.y }, if z > 0.5 { b.z } else { a.z });
    quad(m, [p(0., 0., 0.), p(1., 0., 0.), p(1., 0., 1.), p(0., 0., 1.)], c);
    quad(m, [p(1., 1., 0.), p(0., 1., 0.), p(0., 1., 1.), p(1., 1., 1.)], c);
    quad(m, [p(0., 1., 0.), p(0., 0., 0.), p(0., 0., 1.), p(0., 1., 1.)], c);
    quad(m, [p(1., 0., 0.), p(1., 1., 0.), p(1., 1., 1.), p(1., 0., 1.)], c);
    quad(m, [p(0., 0., 1.), p(1., 0., 1.), p(1., 1., 1.), p(0., 1., 1.)], c);
    quad(m, [p(0., 1., 0.), p(1., 1., 0.), p(1., 0., 0.), p(0., 0., 0.)], c);
}

/// A box with rounded upright edges as seen from the front: a housing.
fn housing(m: &mut Mesh, mid: Vec3, w: f32, h: f32, y0: f32, y1: f32, r: f32, c: Cell) {
    let mut rim = Vec::new();
    for (sx, sz, from) in [(1.0, 1.0, 0.0f32), (-1.0, 1.0, 90.0), (-1.0, -1.0, 180.0), (1.0, -1.0, 270.0)] {
        for k in 0..=3 {
            let a = (from + k as f32 * 30.0).to_radians();
            rim.push(Vec2::new(sx * (w / 2.0 - r) + r * a.cos(), sz * (h / 2.0 - r) + r * a.sin()));
        }
    }
    let at = |p: Vec2, y: f32| Vec3::new(mid.x + p.x, mid.y + y, mid.z + p.y);
    let flat = |p: Vec2| uv(c, p.x / w + 0.5, 0.5 - p.y / h);
    let n = rim.len();
    let front: Vec<u32> = rim.iter().map(|p| m.add_vertex(at(*p, y0))).collect();
    let back: Vec<u32> = rim.iter().map(|p| m.add_vertex(at(*p, y1))).collect();
    m.add_face(front.clone(), rim.iter().map(|p| flat(*p)).collect(), 0);
    m.add_face(back.iter().rev().copied().collect(), rim.iter().rev().map(|p| flat(*p)).collect(), 0);
    for i in 0..n {
        let j = (i + 1) % n;
        let f = m.add_face(vec![front[j], front[i], back[i], back[j]], vec![flat(rim[j]), flat(rim[i]), flat(rim[i] * 0.9), flat(rim[j] * 0.9)], 0);
        m.faces[f].smooth = true;
    }
}

/// The visor over a lens: a tube round its top and sides, cut away toward its bottom.
fn visor(m: &mut Mesh, at: Vec3, r: f32, len: f32, c: Cell) {
    const N: usize = 18;
    let ring = |i: usize, r: f32, y: f32| { let a = (-40.0 + 260.0 * i as f32 / N as f32).to_radians(); at + Vec3::new(r * a.cos(), y, r * a.sin()) };
    let reach = |i: usize| { let a = (-40.0 + 260.0 * i as f32 / N as f32).to_radians(); -len * (0.42 + 0.58 * ((a.sin() + 0.64) / 1.64).clamp(0.0, 1.0)) };
    let inner = r - 0.004;
    let mut row = |f: &dyn Fn(usize) -> Vec3| -> Vec<u32> { (0..=N).map(|i| m.add_vertex(f(i))).collect() };
    let (ob, of) = (row(&|i| ring(i, r, 0.0)), row(&|i| ring(i, r, reach(i))));
    let (ib, inf) = (row(&|i| ring(i, inner, 0.0)), row(&|i| ring(i, inner, reach(i))));
    for i in 0..N {
        let (u0, u1) = (i as f32 / N as f32, (i + 1) as f32 / N as f32);
        for (q, smooth, cell) in [([of[i], of[i + 1], ob[i + 1], ob[i]], true, c), ([ib[i], ib[i + 1], inf[i + 1], inf[i]], true, BOARD), ([inf[i], inf[i + 1], of[i + 1], of[i]], false, c)] {
            let f = m.add_face(q.to_vec(), vec![uv(cell, u0, 0.2), uv(cell, u1, 0.2), uv(cell, u1, 0.8), uv(cell, u0, 0.8)], 0);
            m.faces[f].smooth = smooth;
        }
    }
}

/// A lens: a shallow dome facing -y, the whole of a cell on it (turned over for `flip`).
fn lens(m: &mut Mesh, at: Vec3, r: f32, bulge: f32, c: Cell, flip: bool, material: u32) {
    const N: usize = 24;
    let place = |k: f32, a: f32| at + Vec3::new(k * r * a.cos(), -bulge * (1.0 - k * k), k * r * a.sin());
    let tex = |k: f32, a: f32| uv(c, 0.5 + 0.5 * k * a.cos() * if flip { -1.0 } else { 1.0 }, 0.5 - 0.5 * k * a.sin());
    let mid = m.add_vertex(place(0.0, 0.0));
    let ring = |m: &mut Mesh, k: f32| -> Vec<u32> { (0..N).map(|i| m.add_vertex(place(k, i as f32 * 2.0 * PI / N as f32))).collect() };
    let (a, b) = (ring(m, 0.55), ring(m, 1.0));
    for i in 0..N {
        let j = (i + 1) % N;
        let (t, s) = (i as f32 * 2.0 * PI / N as f32, (i + 1) as f32 * 2.0 * PI / N as f32);
        let f = m.add_face(vec![mid, a[i], a[j]], vec![tex(0.0, 0.0), tex(0.55, t), tex(0.55, s)], material);
        m.faces[f].smooth = true;
        let f = m.add_face(vec![a[i], b[i], b[j], a[j]], vec![tex(0.55, t), tex(1.0, t), tex(1.0, s), tex(0.55, s)], material);
        m.faces[f].smooth = true;
    }
}

impl Build {
    fn shell(&self) -> Cell {
        match self.piece.shell {
            Shell::Black => BLACK,
            Shell::Yellow => YELLOW,
            Shell::Grey => GREY,
        }
    }

    /// A round tube along a line in the x-z plane, a radius at each point.
    fn tube(&mut self, path: &[Vec3], radii: &[f32], c: Cell) {
        const N: usize = 12;
        let total: f32 = path.windows(2).map(|p| (p[1] - p[0]).length()).sum::<f32>().max(0.01);
        let mut rows: Vec<(Vec<u32>, f32)> = Vec::new();
        let mut run = 0.0;
        for (i, p) in path.iter().enumerate() {
            if i > 0 {
                run += (*p - path[i - 1]).length();
            }
            let d = (path[(i + 1).min(path.len() - 1)] - path[i.saturating_sub(1)]).normalize_or(Vec3::Z);
            let (e, f) = (d.cross(Vec3::Y).normalize_or(Vec3::X), Vec3::Y);
            rows.push(((0..N).map(|k| { let a = k as f32 * 2.0 * PI / N as f32; self.body.add_vertex(*p + (e * a.cos() + f * a.sin()) * radii[i]) }).collect(), 1.0 - run / total));
        }
        for w in rows.windows(2) {
            for k in 0..N {
                let j = (k + 1) % N;
                let (u0, u1) = (k as f32 / N as f32, (k + 1) as f32 / N as f32);
                let f = self.body.add_face(vec![w[0].0[j], w[0].0[k], w[1].0[k], w[1].0[j]], vec![uv(c, u1, w[0].1), uv(c, u0, w[0].1), uv(c, u0, w[1].1), uv(c, u1, w[1].1)], 0);
                self.body.faces[f].smooth = true;
            }
        }
        // (its far end closed)
        let last = rows.last().unwrap().0.clone();
        let uvs = (0..N).map(|k| { let a = k as f32 * 2.0 * PI / N as f32; uv(c, 0.5 + 0.4 * a.cos(), 0.3 + 0.2 * a.sin()) }).rev().collect();
        self.body.add_face(last.into_iter().rev().collect(), uvs, 0);
    }

    /// A column along `path`, thinner toward its end, on its foot plate, with its hatch.
    fn column(&mut self, path: &[Vec3], foot: f32, tip: f32) {
        let total: f32 = path.windows(2).map(|p| (p[1] - p[0]).length()).sum();
        let mut run = 0.0;
        let radii: Vec<f32> = (0..path.len()).map(|i| { if i > 0 { run += (path[i] - path[i - 1]).length(); } foot + (tip - foot) * run / total }).collect();
        self.tube(path, &radii, STEEL);
        let w = foot + 0.075;
        block(&mut self.body, Vec3::new(-w, -w, -0.05), Vec3::new(w, w, 0.018), BOLT);
        for (x, y) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
            let p = Vec3::new(x * (w - 0.03), y * (w - 0.03), 0.018);
            self.tube(&[p, p + Vec3::Z * 0.035], &[0.012, 0.012], STEEL);
        }
        // the sleeve at its foot and the hatch to its wires, on the side away from the road
        self.tube(&[Vec3::ZERO, Vec3::Z * 0.32, Vec3::Z * 0.36], &[foot + 0.014, foot + 0.014, foot], STEEL);
        block(&mut self.body, Vec3::new(-foot * 0.55, foot * 0.7, 0.62), Vec3::new(foot * 0.55, foot + 0.008, 0.92), BOLT);
    }

    /// A head of lamps `d` across, its top at `top`, the front of its housing at `y`.
    fn head(&mut self, top: Vec3, d: f32, board: bool) {
        let (sw, depth, gap) = (d * 1.28, d * 0.72, 0.006);
        let shell = self.shell();
        let (face, flip) = (self.piece.face, self.piece.left_hand);
        let lamps = self.piece.lamps();
        let sh = sw;
        let whole = sh * lamps.len() as f32;
        if board {
            let (w, z0, z1) = (sw / 2.0 + 0.13, top.z - whole - 0.13, top.z + 0.13);
            let (y, e) = (top.y + depth * 0.45, 0.035);
            // the white edge and the black inside it, in one plane; steel behind
            let p = |x: f32, z: f32| Vec3::new(top.x + x, y, z);
            quad(&mut self.body, [p(-w + e, z0 + e), p(w - e, z0 + e), p(w - e, z1 - e), p(-w + e, z1 - e)], BOARD);
            quad(&mut self.body, [p(-w, z0), p(w, z0), p(w, z0 + e), p(-w, z0 + e)], WHITE);
            quad(&mut self.body, [p(-w, z1 - e), p(w, z1 - e), p(w, z1), p(-w, z1)], WHITE);
            quad(&mut self.body, [p(-w, z0 + e), p(-w + e, z0 + e), p(-w + e, z1 - e), p(-w, z1 - e)], WHITE);
            quad(&mut self.body, [p(w - e, z0 + e), p(w, z0 + e), p(w, z1 - e), p(w - e, z1 - e)], WHITE);
            let q = |x: f32, z: f32| Vec3::new(top.x + x, y + 0.004, z);
            quad(&mut self.body, [q(w, z0), q(-w, z0), q(-w, z1), q(w, z1)], BOLT);
        }
        for (i, lamp) in lamps.iter().enumerate() {
            let mid = Vec3::new(top.x, top.y, top.z - sh * (i as f32 + 0.5));
            // each lamp in a box of its own, its door a little smaller and in front
            housing(&mut self.body, mid, sw - 0.004, sh - gap, 0.022, depth, d * 0.12, shell);
            housing(&mut self.body, mid, sw - 0.022, sh - gap - 0.018, 0.0, 0.03, d * 0.1, shell);
            let r = d / 2.0;
            visor(&mut self.body, mid, r + 0.012, d * if face == Face::Walk { 0.6 } else { 0.95 }, shell);
            let seat = mid - Vec3::Y * 0.003;
            lens(&mut self.body, seat, r, d * 0.06, lens_cell(face, *lamp, false), flip, 0);
            if !self.lit.iter().any(|l| l.0 == *lamp) {
                self.lit.push((*lamp, Mesh::default()));
            }
            let lit = &mut self.lit.iter_mut().find(|l| l.0 == *lamp).unwrap().1;
            lens(lit, seat - Vec3::Y * 0.003, r - 0.001, d * 0.06, lens_cell(face, *lamp, true), flip, 1);
            let color = if face == Face::Walk && *lamp == Lamp::Green { [235, 245, 255] } else { lamp.rgb() };
            // (figures glow little, or the glow hides them)
            let (size, brightness) = if face == Face::Round { (d * 1.35, 1.0) } else { (d * 0.8, 0.45) };
            self.lights.push(Light { kind: LightKind::Glow, pos: seat - Vec3::Y * (d * 0.06 + 0.02), dir: Vec3::Y, color, size, range: 0.0, cone: Some((25.0, 60.0)), when: When::Var(lamp.var().into()), star: false, brightness });
        }
    }

    /// A head on the front of a column of radius `r`, `x` to the side of it, on two brackets.
    fn on_column(&mut self, x: f32, r: f32) {
        let walk = self.piece.face == Face::Walk;
        let d = 0.2;
        let (depth, h) = (d * 0.72, d * 1.28 * self.piece.lamps().len() as f32);
        let foot = if walk { 2.25 } else { 2.5 };
        let y = -(r + 0.07 + depth);
        self.head(Vec3::new(x, y, foot + h), d, self.piece.board && !walk && x == 0.0);
        for z in [foot + 0.05, foot + h - 0.05] {
            let (a, b) = (x.min(0.0) - 0.022, x.max(0.0) + 0.022);
            block(&mut self.body, Vec3::new(a, y + depth - 0.01, z - 0.018), Vec3::new(b, y + depth + 0.03, z + 0.018), BOLT);
            block(&mut self.body, Vec3::new(-0.022, y + depth, z - 0.018), Vec3::new(0.022, 0.0, z + 0.018), BOLT);
            self.tube(&[Vec3::Z * (z - 0.03), Vec3::Z * (z + 0.03)], &[r + 0.006, r + 0.006], BOLT);
        }
    }

    /// A head of the large size hanging from an arm at `x`.
    fn hang(&mut self, x: f32, path: &[Vec3]) {
        let i = path.windows(2).position(|p| (p[0].x - x) * (p[1].x - x) <= 0.0 && p[0].x != p[1].x).unwrap_or(path.len() - 2);
        let (a, b) = (path[i], path[i + 1]);
        let z = a.z + (b.z - a.z) * ((x - a.x) / (b.x - a.x)).clamp(0.0, 1.0);
        let d = 0.3;
        let depth = d * 0.72;
        let top = z - 0.17;
        self.head(Vec3::new(x, -depth / 2.0, top), d, self.piece.board);
        self.tube(&[Vec3::new(x, 0.0, top - 0.02), Vec3::new(x, 0.0, z)], &[0.03, 0.03], BOLT);
        self.tube(&[Vec3::new(x - 0.06, 0.0, z - 0.002), Vec3::new(x + 0.06, 0.0, z + 0.002)], &[0.075, 0.075], BOLT);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pieces() -> Vec<Piece> {
        let p = |mount, face, shell, board| Piece { mount, face, shell, board, left_hand: false };
        vec![
            p(Mount::Post, Face::Round, Shell::Black, true),
            p(Mount::Post, Face::Round, Shell::Yellow, false),
            p(Mount::Arm { reach: 9, room: false }, Face::Round, Shell::Black, true),
            p(Mount::Arm { reach: 12, room: true }, Face::Round, Shell::Yellow, false),
            p(Mount::Tip { reach: 12 }, Face::Arrow, Shell::Yellow, false),
            p(Mount::Beside, Face::Arrow, Shell::Black, false),
            p(Mount::Post, Face::Walk, Shell::Black, false),
            p(Mount::Front, Face::Walk, Shell::Black, false),
            p(Mount::Bare, Face::Round, Shell::Black, false),
        ]
    }

    #[test]
    fn the_models_are_signal_heads_omsi_can_read() {
        let dir = std::env::temp_dir().join(format!("om-kit-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let mut names = std::collections::HashSet::new();
        for p in pieces() {
            let rel = p.file(&dir).unwrap();
            assert!(names.insert(rel.clone()), "{rel} twice");
            let path = omsi_cfg::resolve_path(&dir, &rel);
            let sco = omsi_scenery::sco::SceneryObject::load(&path).unwrap();
            let lamps = if p.mount == Mount::Bare { 0 } else { p.lamps().len() };
            assert_eq!(sco.is_traffic_light, lamps > 0, "{rel}");
            assert_eq!(sco.model.meshes.len(), 1 + lamps, "{rel}");
            let heads = if matches!(p.mount, Mount::Arm { .. }) { 2 } else { 1 };
            assert_eq!(sco.model.meshes[0].light_enh_2.len(), lamps * heads);
            let src = p.source();
            let (lo, hi) = src.model.parts[0].mesh.bounds().unwrap();
            // the lenses are on the side facing -y, the arm over the road clears a bus
            for l in &src.lights {
                assert!(l.pos.y < -0.05 && l.pos.z > 2.2, "{rel} {:?}", l.pos);
                assert!(l.pos.x.abs() < 0.6 || l.pos.z > 5.0, "{rel} {:?}", l.pos);
            }
            assert!(hi.z < 7.2 && lo.x > -7.0, "{rel} {lo} {hi}");
            for part in &src.model.parts {
                assert!(part.mesh.faces.iter().all(|f| f.uvs.iter().all(|u| (0.0..=1.0).contains(&u.x) && (0.0..=1.0).contains(&u.y))), "{rel}");
            }
            // every lens faces the traffic
            for part in &src.model.parts[1..] {
                assert!((0..part.mesh.faces.len()).all(|f| part.mesh.face_normal(f).y < -0.7), "{rel} {}", part.name);
            }
        }
        // one changed by its owner is left alone
        let p = pieces()[0];
        let path = omsi_cfg::resolve_path(&dir, &p.file(&dir).unwrap());
        std::fs::write(&path, "changed").unwrap();
        p.file(&dir).unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "changed");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_look_is_written_and_read_back() {
        for l in [Look::default(), Look::new_ones(), Look { kind: Kind::Arm, shell: Shell::Yellow, board: false, far: true }, Look { kind: Kind::Own("Sceneryobjects\\My lights, new\\100% LED.sco".into(), 2.5), ..Default::default() }] {
            let w = l.words();
            assert!(!w.contains(' '), "{w}");
            assert_eq!(Look::read(&w), l, "{w}");
        }
    }

    /// `KIT_OUT=dir`: the models' triangles (15 floats each) and their picture, to draw them.
    #[test]
    fn the_models_to_look_at() {
        let Ok(out) = std::env::var("KIT_OUT") else { return };
        let img = image::DynamicImage::ImageRgba8(atlas()).to_rgb8();
        img.save(format!("{out}/tex.ppm")).unwrap();
        atlas().save(format!("{out}/tex.png")).unwrap();
        for (n, p) in pieces().iter().enumerate() {
            let src = p.source();
            let mut b: Vec<u8> = Vec::new();
            for part in &src.model.parts {
                // (the red lit, the others dark)
                if part.name.ends_with("Lit") && part.name != if n == 2 { "GreenLit" } else { "RedLit" } {
                    continue;
                }
                let t = part.mesh.triangles(45.0);
                for i in &t.indices {
                    let (p, u) = (t.positions[*i as usize], t.uvs[*i as usize]);
                    for v in [p.x, p.y, p.z, u.x, u.y] {
                        b.extend(v.to_le_bytes());
                    }
                }
            }
            std::fs::write(format!("{out}/{n}.tri"), b).unwrap();
        }
    }
}
