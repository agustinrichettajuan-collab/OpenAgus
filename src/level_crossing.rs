//! Level crossings: what one is made of, without the editor (`editor::level_crossings` finds
//! where a road and tracks cross and lays it).
//!
//! The road and the tracks are cut where they cross and the pieces between given types of their
//! own with nothing to see and no lanes. In their place stands one object with the road's own
//! surface - its kerbs and footways let down to the roadway - the lanes and rails through it, the
//! panels the rails lie in and the light program,
//! so that the road waits while a train is announced: the clock rests with the road green until
//! something asks for the track's light, [`Settings::ask`] metres before the crossing; then the
//! lights flash, the arms come down, the train gets its green, and they go up again once it is
//! gone. The barriers are objects apart that follow the program's third light.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use glam::{Mat4, Vec2, Vec3};
use openmapper_mesh::{Material, Mesh, Model, Part};
use serde::{Deserialize, Serialize};

use crate::editable::{Light, LightKind, PartTurn, PartVar, Script, Source, When};
use crate::i18n::tr;
use crate::install::Roots;

pub const FOLDER: &str = "Sceneryobjects\\openMapper\\LevelCrossings";
/// Before the road type a piece on a crossing was made from.
const TAG: &str = "openMapper level crossing of: ";
/// Before the settings a crossing was made with, in its object file.
const SETTINGS: &str = "openMapper level crossing: ";
const PICTURE: &str = "om_level_crossing.png";
const PANEL: &str = "om_level_panel.png";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    /// An arm across each way in.
    #[default]
    Half,
    /// One long arm over the whole road, not two that meet.
    One,
    /// The whole road shut on both sides.
    Full,
    /// Flashing lights and a bell, no arms.
    Lights,
    /// The cross alone.
    Cross,
}

impl Kind {
    pub const ALL: [Kind; 5] = [Kind::Half, Kind::One, Kind::Full, Kind::Lights, Kind::Cross];

    pub fn name(self) -> &'static str {
        match self {
            Kind::Half => tr("Half barriers", "Полушлагбаумы"),
            Kind::One => tr("One long barrier", "One long barrier"),
            Kind::Full => tr("Full barriers", "Шлагбаумы на всю дорогу"),
            Kind::Lights => tr("Lights and bell only", "Только огни и звонок"),
            Kind::Cross => tr("Warning cross only", "Только крест"),
        }
    }

    pub fn arms(self) -> bool {
        matches!(self, Kind::Half | Kind::One | Kind::Full)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub kind: Kind,
    pub bell: bool,
    /// How far before the crossing a train is announced (m).
    pub ask: f64,
    /// How long the lights flash before the arms move (s).
    pub warn: f64,
    /// Bring the road up or down to the top of the rails.
    pub level: bool,
    /// Barriers where the cars of a one-way street come out too.
    pub both: bool,
    /// Red and white railings on the footways, set so that who walks has to turn to and fro and
    /// look both ways, with a ribbed yellow strip before the track.
    pub walkers: bool,
    /// The guard's hut beside it.
    pub hut: bool,
}

impl Default for Settings {
    fn default() -> Settings {
        Settings { kind: Kind::Half, bell: true, ask: 500.0, warn: 5.0, level: true, both: true, walkers: true, hut: false }
    }
}

// ------------------------------------------------------------------------ the light program

/// How long the arms take down and up (s); they are up by themselves in the script.
const DOWN: f64 = 8.0;
const UP: f64 = 7.0;

/// The program's lights: the road's lanes, the rails', and the one the barriers follow.
pub const ROAD: usize = 0;
pub const TRAIN: usize = 1;
pub const BARRIER: usize = 2;

fn num(v: f64) -> String {
    let s = format!("{v:.4}");
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s.is_empty() || s == "-0" { "0".into() } else { s.to_string() }
}

/// Shut (the arms down) and let the train through, and the times between, in the program's
/// clock: (arms down, resting while a train is there, opening, the cycle's end).
fn times(set: &Settings) -> (f64, f64, f64, f64) {
    let down = 2.0 + set.warn.max(3.0) + if set.kind.arms() { DOWN } else { 3.0 };
    let rest = down + 2.0;
    let open = rest + 5.0;
    (down, rest, open, open + if set.kind.arms() { UP } else { 1.0 })
}

/// The object file's lines for the lights.
pub fn program(set: &Settings) -> String {
    let (down, rest, open, end) = times(set);
    let warn = set.warn.max(3.0);
    let mut s = format!("[traffic_lights_group]\n{}\n\n", num(end));
    let mut light = |name: &str, phases: &[(i32, f64)], ask: f64| {
        let _ = write!(s, "[traffic_light]\n{name}\n\n");
        for (state, len) in phases {
            let _ = write!(s, "[phase]\n{state}\n{}\n\n", num(*len));
        }
        let _ = write!(s, "[approachdist]\n{}\n\n", num(ask));
    };
    light("Road", &[(6, 2.0), (9, 3.0), (0, end - 5.0)], 0.0);
    light("Train", &[(0, down), (6, open - down), (0, end - open)], set.ask);
    // (the arms start up a moment after the clock's last rest: a rest within a change to green
    // would not hold)
    light("Barrier", &[(6, 2.0), (9, warn), (0, open + 0.2 - 2.0 - warn), (3, end - open - 0.2)], 0.0);
    // open until a train asks; shut while one is there; and shut again for one that comes in
    // the seconds after it
    let _ = write!(s, "[traffic_light_stop]\n{TRAIN}\n1\n1\n\n[traffic_light_stop]\n{TRAIN}\n{0}\n0\n\n[traffic_light_jump]\n{TRAIN}\n{1}\n0\n{0}\n\n[traffic_light_stop]\n{TRAIN}\n{1}\n0\n\n", num(rest), num(open));
    s
}

/// What the barriers run: red lamps by turns, the bell, and the arm up (1) or down (0).
fn script() -> Script {
    let osc = format!(
        "' A level crossing's barrier made in openMapper: it follows the light \"Barrier\" of\n\
' the crossing it is linked to (6..8 open, 9..11 warning, 0..2 shut, 3..5 opening).\n\n\
{{init}}\n\t1 (S.L.ArmUp)\n{{end}}\n\n\
{{frame}}\n\
\t(L.L.TrafficLightPhase) s0\n\
\tl0 6 >= l0 8 <= && ! (S.L.Shut)\n\n\
\t(L.L.Flash) (L.S.Timegap) + (S.L.Flash)\n\
\t(L.L.Flash) 1 >\n\t{{if}}\n\t\t0 (S.L.Flash)\n\t{{endif}}\n\n\
\t(L.L.Flash) 0.5 < (L.L.Shut) && (S.L.RedA)\n\
\t(L.L.Flash) 0.5 >= (L.L.Shut) && (S.L.RedB)\n\n\
\tl0 3 < l0 8 > || (S.L.Bell)\n\n\
\tl0 2 >\n\t{{if}}\n\
\t\t(L.L.ArmUp) (L.S.Timegap) {UP} / + 1 min (S.L.ArmUp)\n\
\t{{else}}\n\
\t\t(L.L.ArmUp) (L.S.Timegap) {DOWN} / - 0 max (S.L.ArmUp)\n\
\t{{endif}}\n\
{{end}}\n"
    );
    Script { name: "barrier".into(), osc, vars: ["ArmUp", "Flash", "Shut", "RedA", "RedB", "Bell"].map(String::from).to_vec(), sound: String::new(), light_head: true }
}

// ----------------------------------------------------------------------------- the pictures

/// The picture of the barriers: 8 cells across, 4 down.
type Cell = (u32, u32);
const RED: Cell = (0, 0);
const DARK: Cell = (1, 0);
const BLACK: Cell = (2, 0);
const STEEL: Cell = (3, 0);
const STONE: Cell = (4, 0);
const BOARD: Cell = (5, 0);
const GREY: Cell = (6, 0);
/// The arm's stripes: a row right across.
const STRIPES: u32 = 1;

/// A second of a crossing's bell, two strokes, made up of a bell's partials: as a wave file.
fn bell() -> Vec<u8> {
    const RATE: u32 = 22050;
    let n = RATE as usize;
    let samples: Vec<i16> = (0..n)
        .map(|i| {
            let t = (i % (n / 2)) as f32 / RATE as f32;
            // (partial, loudness, how fast it dies)
            let ring: f32 = [(1046.0, 0.9, 7.0), (2093.0, 0.5, 9.0), (2489.0, 0.45, 11.0), (3136.0, 0.3, 14.0), (4186.0, 0.22, 20.0), (5587.0, 0.12, 30.0)].iter().map(|(f, a, d): &(f32, f32, f32)| a * (-d * t).exp() * (std::f32::consts::TAU * f * t).sin()).sum();
            // (a soft start and an end that meets the next stroke)
            let edge = (t / 0.0015).min(1.0) * ((0.5 - t) / 0.02).clamp(0.0, 1.0);
            (ring * edge * 0.34 * 32767.0).clamp(-32767.0, 32767.0) as i16
        })
        .collect();
    let mut w = Vec::with_capacity(44 + n * 2);
    w.extend(b"RIFF");
    w.extend((36 + n as u32 * 2).to_le_bytes());
    w.extend(b"WAVEfmt ");
    w.extend(16u32.to_le_bytes());
    for v in [1u16, 1] { w.extend(v.to_le_bytes()) }
    w.extend(RATE.to_le_bytes());
    w.extend((RATE * 2).to_le_bytes());
    for v in [2u16, 16] { w.extend(v.to_le_bytes()) }
    w.extend(b"data");
    w.extend((n as u32 * 2).to_le_bytes());
    for s in samples { w.extend(s.to_le_bytes()) }
    w
}

// ---------------------------------------------------------------------------- the barriers

fn cell(c: Cell, u: f32, v: f32) -> Vec2 {
    Vec2::new((c.0 as f32 + 0.04 + u.clamp(0.0, 1.0) * 0.92) / 8.0, (c.1 as f32 + 0.04 + (1.0 - v.clamp(0.0, 1.0)) * 0.92) / 4.0)
}

/// A box, every face the whole of a cell; `m` turns and moves it.
fn boxed(mesh: &mut Mesh, size: Vec3, m: Mat4, c: Cell) {
    solid(mesh, size, m, &|_, u, v| cell(c, u, v));
}

/// A box round the origin of `m`; `uv`: by the point across the face.
fn solid(mesh: &mut Mesh, size: Vec3, m: Mat4, uv: &dyn Fn(Vec3, f32, f32) -> Vec2) {
    let h = size * 0.5;
    for (n, a) in [(Vec3::Y, Vec3::NEG_X), (Vec3::NEG_Y, Vec3::X), (Vec3::X, Vec3::Y), (Vec3::NEG_X, Vec3::NEG_Y), (Vec3::Z, Vec3::X), (Vec3::NEG_Z, Vec3::NEG_X)] {
        let up = n.cross(a);
        let corner = |s: f32, t: f32| (n + a * s + up * t) * h;
        let q = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)];
        let v = q.iter().map(|(s, t)| mesh.add_vertex(m.transform_point3(corner(*s, *t)))).collect();
        mesh.add_face(v, q.iter().map(|(s, t)| uv(corner(*s, *t), s * 0.5 + 0.5, t * 0.5 + 0.5)).collect(), 0);
    }
}

/// An upright round (`along` its axis) from `a` to `b`.
fn rod(mesh: &mut Mesh, a: Vec3, b: Vec3, r0: f32, r1: f32, c: Cell, capped: bool) {
    const N: usize = 14;
    let along = (b - a).normalize();
    let x = if along.z.abs() > 0.9 { Vec3::X } else { Vec3::Z.cross(along).normalize() };
    let y = along.cross(x);
    let ring = |at: Vec3, r: f32| -> Vec<Vec3> { (0..N).map(|i| { let t = i as f32 / N as f32 * std::f32::consts::TAU; at + (x * t.cos() + y * t.sin()) * r }).collect() };
    let (p, q) = (ring(a, r0), ring(b, r1));
    for i in 0..N {
        let j = (i + 1) % N;
        let v = [p[i], p[j], q[j], q[i]].map(|p| mesh.add_vertex(p)).to_vec();
        let (u0, u1) = (i as f32 / N as f32, (i + 1) as f32 / N as f32);
        let f = mesh.add_face(v, vec![cell(c, u0, 0.0), cell(c, u1, 0.0), cell(c, u1, 1.0), cell(c, u0, 1.0)], 0);
        mesh.faces[f].smooth = true;
    }
    if capped {
        for (at, ring, flip) in [(a, &p, true), (b, &q, false)] {
            let mut v: Vec<u32> = ring.iter().map(|p| mesh.add_vertex(*p)).collect();
            let mut uv: Vec<Vec2> = ring.iter().map(|p| { let d = (*p - at) / r0.max(r1).max(1e-4); cell(c, 0.5 + d.dot(x) * 0.5, 0.5 + d.dot(y) * 0.5) }).collect();
            if flip { v.reverse(); uv.reverse() }
            mesh.add_face(v, uv, 0);
        }
    }
}

/// A post beside the road, in steps so that a map's crossings share a few files. Its lights
/// face -y; its arm reaches to its left (-x), or to its right.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Post {
    /// The arm's reach (half metres; 0: none).
    pub reach: u8,
    pub right: bool,
    pub lit: bool,
    pub bell: bool,
    /// A leg under the far end of the arm, which it rests on when it is down.
    pub leg: bool,
}

/// Where the arm turns, over the post's foot.
const PIVOT: f32 = 1.05;

impl Post {
    fn stem(&self) -> String {
        if !self.lit {
            return "cross".into();
        }
        format!("{}{}{}{}", if self.reach > 0 { format!("barrier_{:02}", self.reach) } else { "lights".into() }, if self.reach > 0 && self.right { "_r" } else { "" }, if self.leg { "_leg" } else { "" }, if self.bell { "_bell" } else { "" })
    }

    pub fn file(&self, content: &Path) -> anyhow::Result<String> {
        // (a folder each for those that run the script with the bell, without it, and none)
        let sub = match (self.lit, self.bell) {
            (false, _) => "Signs",
            (true, true) => "Barriers",
            (true, false) => "Quiet",
        };
        let rel = format!("{FOLDER}\\{sub}\\{}.sco", self.stem());
        let path = omsi_cfg::resolve_path(content, &rel);
        if !path.is_file() {
            let roots = Roots { omsi: content.to_path_buf(), content: content.to_path_buf() };
            let dir = path.parent().unwrap_or(content).to_path_buf();
            std::fs::create_dir_all(dir.join("texture"))?;
            crate::surfaces::renew(&dir.join("texture"), PICTURE, || crate::surfaces::picture(PICTURE))?;
            let src = self.source();
            if self.bell && self.lit {
                std::fs::create_dir_all(dir.join("sound"))?;
                std::fs::write(dir.join("sound").join("om_bell.wav"), bell())?;
                std::fs::write(dir.join("sound").join("bell.cfg"), "[sound]\r\nom_bell.wav\r\n1\r\n\r\n[conditionSingle]\r\nBell\r\n1\r\n1\r\n\r\n[3d]\r\n0\r\n0\r\n3.4\r\n18\r\n\r\n")?;
            }
            crate::editable::save(&roots, &rel, &src)?;
        }
        Ok(rel)
    }

    pub fn source(&self) -> Source {
        let at = Mat4::from_translation;
        let mut b = Mesh::default();
        let top = if self.lit { 3.35 } else { 2.9 };
        boxed(&mut b, Vec3::new(0.42, 0.42, 0.5), at(Vec3::new(0.0, 0.0, -0.13)), STONE);
        rod(&mut b, Vec3::new(0.0, 0.0, 0.0), Vec3::new(0.0, 0.0, top), 0.055, 0.055, STEEL, true);
        // the warning cross
        let cross = top - 0.42;
        for (i, a) in [38.0f32, -38.0].iter().enumerate() {
            boxed(&mut b, Vec3::new(1.25, 0.018, 0.17), at(Vec3::new(0.0, -0.075 - i as f32 * 0.02, cross)) * Mat4::from_rotation_y(a.to_radians()), BOARD);
        }
        let mut parts = Vec::new();
        let (mut vars, mut lights) = (Vec::new(), Vec::new());
        if self.lit {
            // two red lamps on a black board, under hoods
            let z = 2.2;
            boxed(&mut b, Vec3::new(0.86, 0.04, 0.42), at(Vec3::new(0.0, -0.09, z)), BLACK);
            for (x, name) in [(-0.22f32, "RedA"), (0.22, "RedB")] {
                rod(&mut b, Vec3::new(x, -0.11, z), Vec3::new(x, -0.17, z), 0.13, 0.13, BLACK, true);
                rod(&mut b, Vec3::new(x, -0.165, z), Vec3::new(x, -0.176, z), 0.112, 0.112, DARK, true);
                boxed(&mut b, Vec3::new(0.26, 0.2, 0.012), at(Vec3::new(x, -0.25, z + 0.125)), BLACK);
                let mut lit = Mesh::default();
                rod(&mut lit, Vec3::new(x, -0.17, z), Vec3::new(x, -0.182, z), 0.113, 0.113, RED, true);
                for f in &mut lit.faces { f.material = 1 }
                let part = format!("{name}Lit");
                parts.push(Part::new(&part, lit));
                vars.push(PartVar { part, var: name.into(), value: 1.0 });
                lights.push(Light { kind: LightKind::Glow, pos: Vec3::new(x, -0.2, z), dir: Vec3::NEG_Y, color: [255, 40, 25], size: 0.45, range: 0.0, cone: Some((40.0, 80.0)), when: When::Var(name.into()), star: true, brightness: 1.0 });
            }
            if self.bell {
                rod(&mut b, Vec3::new(0.0, 0.0, top), Vec3::new(0.0, 0.0, top + 0.05), 0.03, 0.15, GREY, true);
                rod(&mut b, Vec3::new(0.0, 0.0, top + 0.05), Vec3::new(0.0, 0.0, top + 0.17), 0.15, 0.05, GREY, true);
            }
        }
        let mut turns = Vec::new();
        if self.reach > 0 {
            let (y, side) = (0.36, if self.right { 1.0 } else { -1.0 });
            let reach = self.reach as f32 * 0.5;
            // the machine's box behind the post, the arm on its axle
            boxed(&mut b, Vec3::new(0.46, 0.4, 1.3), at(Vec3::new(0.0, y + 0.3, 0.5)), GREY);
            boxed(&mut b, Vec3::new(0.7, 0.62, 0.3), at(Vec3::new(0.0, y + 0.28, -0.1)), STONE);
            let mut arm = Mesh::default();
            // (its stripes by the metre, the same whichever way it reaches)
            let (a, e) = (0.25f32, reach);
            let uv = |p: Vec3, _: f32, v: f32| Vec2::new((p.x + (a + e) * 0.5) / 2.0, (STRIPES as f32 + 0.06 + (1.0 - v) * 0.88) / 4.0);
            solid(&mut arm, Vec3::new(e - a, 0.045, 0.115), at(Vec3::new(side * (a + e) * 0.5, y, PIVOT)), &uv);
            boxed(&mut arm, Vec3::new(0.95, 0.06, 0.14), at(Vec3::new(side * -0.2, y, PIVOT)), GREY);
            boxed(&mut arm, Vec3::new(0.32, 0.16, 0.34), at(Vec3::new(side * -0.6, y, PIVOT - 0.04)), BLACK);
            rod(&mut arm, Vec3::new(0.0, y - 0.05, PIVOT), Vec3::new(0.0, y + 0.12, PIVOT), 0.09, 0.09, STEEL, true);
            if self.leg {
                let x = side * (reach - 0.3);
                rod(&mut arm, Vec3::new(x, y, 0.06), Vec3::new(x, y, PIVOT), 0.02, 0.02, STEEL, true);
                boxed(&mut arm, Vec3::new(0.12, 0.12, 0.03), at(Vec3::new(x, y, 0.05)), STEEL);
            }
            parts.push(Part::new("Arm", arm));
            turns.push(PartTurn { part: "Arm".into(), var: "ArmUp".into(), at: Vec3::new(0.0, y, PIVOT), degrees: -side * 87.0 });
        }
        parts.insert(0, Part::new("Body", b));
        let paint = |name: &str, on: bool| Material { name: name.into(), color: [1.0; 4], texture: Some(PICTURE.into()), emissive: if on { [1.0; 3] } else { [0.0; 3] }, specular: [0.06; 3], ..Default::default() };
        let name = match (self.lit, self.reach > 0) {
            (false, _) => "Level crossing cross".to_string(),
            (true, false) => "Level crossing lights".to_string(),
            (true, true) => format!("Level crossing barrier {:.1} m", self.reach as f32 * 0.5),
        };
        Source {
            name,
            model: Model { parts, materials: vec![paint("Paint", false), paint("Lit", true)] },
            lights,
            part_vars: vars,
            turns,
            script: self.lit.then(|| Script { sound: if self.bell { "sound\\bell.cfg".into() } else { String::new() }, ..script() }),
            abs_height: true,
            ..Default::default()
        }
    }
}

// ------------------------------------------------------------------------- the footways' maze

/// The railings on a footway before the track, `wide` quarter metres from one side to the
/// other: who walks to the track (+y) goes in on the one side and out on the other.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Maze {
    pub wide: u8,
    /// The way in lies on the left (the way out on the right), or the other way round.
    pub left: bool,
}

/// How long the maze is along the footway (m); its frame's origin is where it is come to.
pub const MAZE: f64 = 2.0;
/// The strip's place past it, to its far edge (m).
pub const MAZE_STRIP: f64 = 2.65;
/// The narrowest footway it fits on, and how wide its ways in and out are (m).
pub const MAZE_LEAST: f64 = 1.5;
const GAP: f32 = 0.9;
const TACTILE: &str = "om_tactile.png";
const HUT_ROOF: &str = "om_zinc.png";

/// A pipe with its red and white along it, a pair of them every `pair` metres.
fn pipe(mesh: &mut Mesh, a: Vec3, b: Vec3, r: f32, pair: f32, from: f32) {
    const N: usize = 10;
    let along = (b - a).normalize_or(Vec3::Z);
    let x = if along.z.abs() > 0.9 { Vec3::X } else { Vec3::Z.cross(along).normalize() };
    let y = along.cross(x);
    // (the picture holds four pairs)
    let pair = pair * 4.0;
    let l = (b - a).length();
    let ring = |at: Vec3| -> Vec<Vec3> { (0..N).map(|i| { let t = i as f32 / N as f32 * std::f32::consts::TAU; at + (x * t.cos() + y * t.sin()) * r }).collect() };
    let (p, q) = (ring(a), ring(b));
    let v = |i: usize| (STRIPES as f32 + 0.06 + i as f32 / N as f32 * 0.88) / 4.0;
    for i in 0..N {
        let j = (i + 1) % N;
        let c = [p[i], p[j], q[j], q[i]].map(|p| mesh.add_vertex(p)).to_vec();
        let (u0, u1) = (from / pair, (from + l) / pair);
        let f = mesh.add_face(c, vec![Vec2::new(u0, v(i)), Vec2::new(u0, v(i + 1)), Vec2::new(u1, v(i + 1)), Vec2::new(u1, v(i))], 0);
        mesh.faces[f].smooth = true;
    }
    let caps: [(Vec<u32>, f32); 2] = [(p.iter().rev().map(|p| mesh.add_vertex(*p)).collect(), from), (q.iter().map(|p| mesh.add_vertex(*p)).collect(), from + l)];
    for (c, at) in caps {
        mesh.add_face(c, vec![Vec2::new(at / pair, (STRIPES as f32 + 0.5) / 4.0); N], 0);
    }
}

/// A fence from `a` to `b` (on the ground): posts and three rails.
fn fence(mesh: &mut Mesh, a: Vec3, b: Vec3, turn: f32) {
    let l = (b - a).length();
    let n = (l / 2.2).ceil().max(1.0) as usize;
    for i in 0..=n {
        let p = a.lerp(b, i as f32 / n as f32);
        // (red at its foot and its top, white between: half a metre each)
        pipe(mesh, p - Vec3::Z * 0.25, p + Vec3::Z * 1.12, 0.055, 0.92, 0.12);
    }
    for (k, z) in [0.34f32, 0.68, 1.03].into_iter().enumerate() {
        pipe(mesh, a + Vec3::Z * z, b + Vec3::Z * z, 0.028, 1.9, turn + k as f32 * 0.5);
    }
}

impl Maze {
    /// Where who walks through it goes: (across, along) one after another.
    pub fn walk(&self) -> [(f64, f64); 4] {
        let w = self.wide as f64 * 0.25;
        let (a, b) = (-(w - GAP as f64) / 2.0, (w - GAP as f64) / 2.0);
        let (i, o) = if self.left { (a, b) } else { (b, a) };
        [(i, -0.35), (i, MAZE * 0.42), (o, MAZE * 0.58), (o, MAZE + 0.35)]
    }

    pub fn file(&self, content: &Path) -> anyhow::Result<String> {
        let rel = format!("{FOLDER}\\Walkers\\railings_{:02}{}.sco", self.wide, if self.left { "_l" } else { "" });
        save_beside(content, &rel, || self.source())?;
        Ok(rel)
    }

    pub fn source(&self) -> Source {
        let half = self.wide as f32 * 0.125;
        let m = if self.left { -1.0f32 } else { 1.0 };
        let mut b = Mesh::default();
        let long = MAZE as f32;
        let p = |x: f32, y: f32| Vec3::new(x * m, y, 0.0);
        // (the way in on the +x side: the first fence from the other one, the second from it)
        fence(&mut b, p(-half, 0.0), p(half - GAP, 0.0), 0.0);
        fence(&mut b, p(half, long), p(-half + GAP, long), 0.95);
        // the sides, so that nobody goes round
        fence(&mut b, p(-half, 0.0), p(-half, long + 0.55), 0.5);
        fence(&mut b, p(half, -0.55), p(half, long), 0.3);
        // the ribbed strip before the track
        let mut t = Mesh::default();
        let (y0, y1, z) = (long + 0.25, MAZE_STRIP as f32, 0.018);
        let c = [Vec3::new(-half, y0, z), Vec3::new(half, y0, z), Vec3::new(half, y1, z), Vec3::new(-half, y1, z)].map(|p| t.add_vertex(p)).to_vec();
        t.add_face(c, [(-half, y0), (half, y0), (half, y1), (-half, y1)].map(|(x, y)| Vec2::new(x / 0.4, y / 0.4)).to_vec(), 1);
        Source {
            name: format!("Level crossing railings {:.2} m", half * 2.0),
            model: Model { parts: vec![Part::new("Railings", b), Part::new("Strip", t)], materials: vec![painted(PICTURE), painted(TACTILE)] },
            abs_height: true,
            collision: true,
            ..Default::default()
        }
    }
}

fn painted(file: &str) -> Material {
    Material { name: file.trim_end_matches(".png").into(), color: [1.0; 4], texture: Some(file.into()), specular: [0.08; 3], ..Default::default() }
}

fn save_beside(content: &Path, rel: &str, src: impl FnOnce() -> Source) -> anyhow::Result<()> {
    let path = omsi_cfg::resolve_path(content, rel);
    if path.is_file() {
        return Ok(());
    }
    let tex = path.parent().unwrap_or(content).join("texture");
    std::fs::create_dir_all(&tex)?;
    crate::surfaces::renew(&tex, PICTURE, || crate::surfaces::picture(PICTURE))?;
    crate::surfaces::keep(&tex, TACTILE, || crate::surfaces::tactile(13))?;
    crate::surfaces::keep(&tex, HUT_ROOF, || crate::stop_model::zinc())?;
    crate::surfaces::keep(&tex, "om_hut_wall.png", || image::DynamicImage::ImageRgb8(openmapper_streetphoto::weathered(Some([0.95, 0.94, 0.9]), 1.6, 512)).to_rgba8())?;
    crate::editable::save(&Roots { omsi: content.to_path_buf(), content: content.to_path_buf() }, rel, &src())?;
    Ok(())
}

/// The guard's hut: white walls, a door, windows on the track and the road, a sheet roof.
pub fn hut(content: &Path) -> anyhow::Result<String> {
    let rel = format!("{FOLDER}\\Walkers\\guards_hut.sco");
    save_beside(content, &rel, || {
        let at = Mat4::from_translation;
        let (mut w, mut b, mut r) = (Mesh::default(), Mesh::default(), Mesh::default());
        let by_metre = |p: Vec3, _: f32, _: f32| if p.x.abs() > 1.19 { Vec2::new(p.y, -p.z) / 1.6 } else { Vec2::new(p.x, -p.z) / 1.6 };
        solid(&mut w, Vec3::new(2.4, 1.9, 2.5), at(Vec3::new(0.0, 0.0, 1.1)), &by_metre);
        boxed(&mut b, Vec3::new(3.0, 2.5, 0.22), at(Vec3::new(0.0, 0.0, -0.02)), STONE);
        // windows, each dark glass in a frame with bars, and the door
        for (x, y, wide, turn) in [(-0.45f32, -0.96f32, 0.9f32, 0.0f32), (1.21, 0.1, 0.9, 90.0), (0.4, 0.96, 0.8, 180.0)] {
            let m = at(Vec3::new(x, y, 1.45)) * Mat4::from_rotation_z(turn.to_radians());
            boxed(&mut b, Vec3::new(wide + 0.12, 0.05, 0.92), m, GREY);
            boxed(&mut b, Vec3::new(wide, 0.07, 0.8), m, DARK);
            for i in 0..5 {
                let dx = (i as f32 / 4.0 - 0.5) * (wide - 0.1);
                boxed(&mut b, Vec3::new(0.018, 0.1, 0.8), m * at(Vec3::new(dx, 0.0, 0.0)), STEEL);
            }
        }
        boxed(&mut b, Vec3::new(0.86, 0.06, 2.02), at(Vec3::new(0.65, -0.96, 1.02)), GREY);
        boxed(&mut b, Vec3::new(0.76, 0.08, 1.94), at(Vec3::new(0.65, -0.96, 1.0)), STEEL);
        // the roof, leaning back, over a porch on two pipes
        let slope = (-6.0f32).to_radians();
        solid(&mut r, Vec3::new(3.2, 3.4, 0.05), at(Vec3::new(0.0, -0.35, 2.52)) * Mat4::from_rotation_x(slope), &|p, _, _| Vec2::new(p.x, p.y) / 2.0);
        for x in [-1.45f32, 1.45] {
            rod(&mut b, Vec3::new(x, -1.9, 0.0), Vec3::new(x, -1.9, 2.64), 0.035, 0.035, STEEL, false);
        }
        for f in w.faces.iter_mut() { f.material = 1 }
        for f in r.faces.iter_mut() { f.material = 2 }
        Source {
            name: "Level crossing guard's hut".into(),
            model: Model { parts: vec![Part::new("Body", b), Part::new("Walls", w), Part::new("Roof", r)], materials: vec![painted(PICTURE), painted("om_hut_wall.png"), painted(HUT_ROOF)] },
            abs_height: true,
            collision: true,
            ..Default::default()
        }
    })?;
    Ok(rel)
}

// -------------------------------------------------------------------------- the crossing itself

/// A lane or a rail through the crossing, in its frame: where it starts, how it runs.
#[derive(Debug, Clone, PartialEq)]
pub struct Way {
    pub start: [f64; 3],
    pub heading: f64,
    pub radius: f64,
    pub length: f64,
    /// The height it ends at.
    pub end: f64,
    pub kind: i32,
    pub width: f64,
    pub direction: i32,
    pub light: Option<usize>,
}

/// The band of the panels' picture a strip shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Band {
    Slab,
    Rail,
    Groove,
    Paint,
}

/// The panels and the paint, a strip at a time, and the road they lie on: its own strips, with
/// its own pictures (each: the file, and how it treats transparency).
#[derive(Default)]
pub struct Panels {
    mesh: Mesh,
    road: Mesh,
    skins: Vec<(PathBuf, u8)>,
}

impl Panels {
    /// A patch between two cross lines (left and right of each, along the way it runs), `s0` and
    /// `s1` metres along.
    pub fn patch(&mut self, [l0, r0, l1, r1]: [Vec3; 4], band: Band, s0: f32, s1: f32) {
        let b = band as u32 as f32;
        let u = |t: f32| (b + 0.03 + t * 0.94) / 4.0;
        let v = [l0, r0, r1, l1].map(|p| self.mesh.add_vertex(p)).to_vec();
        self.mesh.add_face(v, vec![Vec2::new(u(0.0), s0 / 2.0), Vec2::new(u(1.0), s0 / 2.0), Vec2::new(u(1.0), s1 / 2.0), Vec2::new(u(0.0), s1 / 2.0)], 0);
    }

    /// A strip of the road drawn with `skin`: its cross lines one after another, each point with
    /// its place on the picture.
    pub fn strip(&mut self, skin: (PathBuf, u8), rows: &[Vec<(Vec3, Vec2)>]) {
        let at = self.skins.iter().position(|s| *s == skin).unwrap_or_else(|| {
            self.skins.push(skin);
            self.skins.len() - 1
        });
        let ids: Vec<Vec<u32>> = rows.iter().map(|r| r.iter().map(|p| self.road.add_vertex(p.0)).collect()).collect();
        for (i, w) in rows.windows(2).enumerate() {
            for j in 0..w[0].len().saturating_sub(1) {
                let v = vec![ids[i][j], ids[i][j + 1], ids[i + 1][j + 1], ids[i + 1][j]];
                // (a kerb pressed flat has no face left)
                if (w[0][j].0.distance(w[0][j + 1].0)) < 1e-3 && w[1][j].0.distance(w[1][j + 1].0) < 1e-3 {
                    continue;
                }
                self.road.add_face(v, vec![w[0][j].1, w[0][j + 1].1, w[1][j + 1].1, w[1][j].1], at as u32 + 1);
            }
        }
    }
}

/// Write a crossing's object: its relative path. Those that come out alike share it.
pub fn write(content: &Path, set: &Settings, panels: Panels, ways: &[Way]) -> anyhow::Result<String> {
    let mut extra = format!("{SETTINGS}{}\n\n[surface]\n\n[nocollision]\n\n", serde_json::to_string(set)?);
    if set.kind != Kind::Cross {
        extra.push_str(&program(set));
    }
    for w in ways {
        let grad = if w.length > 0.01 { (w.end - w.start[2]) / w.length } else { 0.0 };
        let _ = write!(extra, "[path]\n{}\n{}\n{}\n{}\n{}\n{}\n{}\n{}\n{}\n{}\n{}\n0\n\n", num(w.start[0]), num(w.start[1]), num(w.start[2]), num(w.heading), num(w.radius), num(w.length), num(grad), num(grad), w.kind, num(w.width), w.direction);
        if let Some(l) = w.light {
            let _ = write!(extra, "[use_traffic_light]\n{l}\n\n");
        }
    }
    let material = Material { name: "Panels".into(), color: [1.0; 4], texture: Some(PANEL.into()), specular: [0.03; 3], ..Default::default() };
    let tex = omsi_cfg::resolve_path(content, &format!("{FOLDER}\\Crossings")).join("texture");
    std::fs::create_dir_all(&tex)?;
    let mut materials = vec![material];
    for (file, alpha) in &panels.skins {
        materials.push(Material { name: "Road".into(), color: [1.0; 4], texture: crate::junction::place_texture(file, &tex), alpha: *alpha, specular: [0.03; 3], ..Default::default() });
    }
    // (the road first: what lies on it is drawn over it)
    let src = Source { name: "Level crossing".into(), model: Model { parts: vec![Part::new("Road", panels.road), Part::new("Panels", panels.mesh)], materials }, abs_height: true, extra, ..Default::default() };
    let hash = {
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        serde_json::to_string(&src)?.hash(&mut h);
        h.finish()
    };
    let rel = format!("{FOLDER}\\Crossings\\crossing_{hash:016x}.sco");
    let path = omsi_cfg::resolve_path(content, &rel);
    if !path.is_file() {
        crate::surfaces::renew(&tex, PANEL, || crate::surfaces::picture(PANEL))?;
        crate::editable::save(&Roots { omsi: content.to_path_buf(), content: content.to_path_buf() }, &rel, &src)?;
    }
    Ok(rel)
}

/// Whether the object file is a crossing (not one of its barriers).
pub fn is_crossing(file: &str) -> bool {
    file.replace('/', "\\").to_lowercase().starts_with(&format!("{}\\crossings\\", FOLDER.to_lowercase()))
}

// -------------------------------------------------------------------- the road's and track's own

fn find(roots: &Roots, rel: &str) -> anyhow::Result<std::path::PathBuf> {
    [&roots.content, &roots.omsi].iter().map(|r| omsi_cfg::resolve_path(r, rel)).find(|p| p.is_file()).ok_or_else(|| anyhow::anyhow!("{rel} is not installed"))
}

/// The road or track type `rel` as it lies in a crossing: nothing to see and no lanes, as the
/// crossing has both. It keeps the place, and says what lay there.
pub fn made(roots: &Roots, rel: &str) -> anyhow::Result<String> {
    find(roots, rel)?;
    let stem = crate::editable::safe_name(&Path::new(&rel.replace('\\', "/")).file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default());
    let dir = roots.content.join("Splines").join("openMapper");
    std::fs::create_dir_all(&dir)?;
    let body = "[friendlyname]\nIn a level crossing\n\n[onlyeditor]\n";
    let bytes = omsi_cfg::encode_text(&format!("{TAG}{rel}\n\n{}\n", body).replace('\n', "\r\n"));
    for n in 0..60u8 {
        let name = format!("{stem}_crossing{}", if n == 0 { String::new() } else { format!("_{n}") });
        let path = dir.join(format!("{name}.sli"));
        let rel = format!("Splines\\openMapper\\{name}.sli");
        match std::fs::read(&path) {
            Ok(b) if b == bytes => return Ok(rel),
            Ok(_) => continue,
            Err(_) => {
                crate::hot::own_change();
                crate::doc::safe::write_atomic(&path, &bytes)?;
                return Ok(rel);
            }
        }
    }
    anyhow::bail!("too many road types called {stem}")
}

/// The road type a piece on a crossing was made from.
pub fn origin(content: &Path, rel: &str) -> Option<String> {
    if !rel.to_lowercase().contains("_crossing") {
        return None;
    }
    let text = omsi_cfg::vfs::read_text(&omsi_cfg::resolve_path(content, rel)).ok()?;
    text.lines().next()?.trim().strip_prefix(TAG).map(str::to_string)
}

/// A pair of rails of a track type: the middle between them, half their gauge, their top.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rails {
    pub x: f64,
    pub half: f64,
    pub top: f64,
    pub path: usize,
}

/// The rails of a track type, one pair for each of its paths: from the highest points either
/// side of the path; a track drawn without rails gets the usual gauge at the path's height.
pub fn rails(def: &omsi_scenery::sli::Spline) -> Vec<Rails> {
    let mut out: Vec<Rails> = Vec::new();
    for (i, p) in def.paths.iter().enumerate().filter(|p| p.1.kind == 2) {
        let (x, z) = (p.start[0] as f64, p.start[1] as f64);
        if out.iter().any(|r| (r.x - x).abs() < 0.3) {
            continue;
        }
        let near: Vec<(f64, f64)> = def.profiles.iter().flat_map(|f| f.points.iter().map(|q| ((q.x as f64 - x).abs(), q.z as f64))).filter(|q| (0.4..=1.0).contains(&q.0)).collect();
        let top = near.iter().map(|q| q.1).fold(f64::MIN, f64::max);
        let heads: Vec<f64> = near.iter().filter(|q| q.1 > top - 0.01).map(|q| q.0).collect();
        // (heads close together: rails; the edge of a flat bed is not one)
        let (lo, hi) = heads.iter().fold((f64::MAX, f64::MIN), |b, v| (b.0.min(*v), b.1.max(*v)));
        if !heads.is_empty() && hi - lo < 0.14 && (top - z).abs() < 0.6 {
            out.push(Rails { x, half: (lo + hi) / 2.0, top, path: i });
        } else {
            out.push(Rails { x, half: 0.7525, top: z, path: i });
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The barrier's script, run as the game runs it against the phases of its light.
    #[test]
    fn the_barrier_comes_down_and_goes_up() {
        let dir = std::env::temp_dir().join(format!("om-barrier-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let post = Post { reach: 8, right: false, lit: true, bell: true, leg: false };
        let rel = post.file(&dir).unwrap();
        let path = omsi_cfg::resolve_path(&dir, &rel);
        let sco = omsi_scenery::sco::SceneryObject::load(&path).unwrap();
        assert!(sco.is_traffic_light && sco.sound.as_deref() == Some("sound\\bell.cfg"));
        assert!(path.with_file_name("sound").join("om_bell.wav").metadata().unwrap().len() > 40_000);
        let arm = sco.model.meshes.iter().find(|m| m.file.contains("Arm")).unwrap();
        assert_eq!((arm.animations.len(), arm.animations[0].variable.as_str()), (1, "ArmUp"));
        // (OMSI's frame for a turn: about the x axis of the origin's, both signs turned round)
        let turned = |up: f32, p: Vec3| {
            let a = &arm.animations[0];
            let mut m = Mat4::IDENTITY;
            for o in &a.origins {
                m *= match o {
                    omsi_model::AnimOrigin::Trans(t) => Mat4::from_translation(Vec3::from_array(*t)),
                    omsi_model::AnimOrigin::RotZ(d) => Mat4::from_rotation_z(-d.to_radians()),
                    _ => panic!(),
                };
            }
            (m * Mat4::from_rotation_x(-(up * a.factor).to_radians()) * m.inverse()).transform_point3(p)
        };
        let tip = Vec3::new(-4.0, 0.36, PIVOT);
        assert!(turned(0.0, tip).distance(tip) < 1e-4);
        assert!(turned(1.0, tip).z > 4.9 && turned(1.0, tip).x.abs() < 0.3, "{:?}", turned(1.0, tip));
        let s = path.with_file_name("script");
        let p = omsi_script::compile(&omsi_script::CompileInput { builtin_vars: vec!["TrafficLightPhase".into()], varlists: vec![s.join("barrier_varlist.txt")], scripts: vec![s.join("barrier.osc")], ..Default::default() });
        assert!(p.errors.is_empty(), "{:?}", p.errors);
        struct Clock;
        impl omsi_script::Host for Clock {
            fn sys_var(&mut self, _: omsi_script::SysVar) -> f32 {
                0.1
            }
            fn callback(&mut self, _: &str, _: omsi_script::NameId, _: &mut omsi_script::Stacks, _: &mut omsi_script::State) {}
            fn sound_trigger(&mut self, _: &str, _: omsi_script::NameId) {}
        }
        let (mut vm, mut st) = (omsi_script::Vm::new(), omsi_script::State::new(&p));
        let v = |n: &str| p.var_names.iter().position(|x| x.eq_ignore_ascii_case(n)).unwrap();
        vm.run_init(&p, &mut st, &mut Clock);
        assert_eq!(st.vars[v("ArmUp")], 1.0);
        let mut run = |phase: f32, frames: usize| -> (f32, f32, usize, bool) {
            let (mut a, mut both) = (0, false);
            for _ in 0..frames {
                st.vars[v("TrafficLightPhase")] = phase;
                vm.run_frame(&p, &mut st, &mut Clock);
                a += (st.vars[v("RedA")] == 1.0) as usize;
                both |= st.vars[v("RedA")] == st.vars[v("RedB")] && st.vars[v("Shut")] == 1.0;
            }
            (st.vars[v("ArmUp")], st.vars[v("Bell")], a, both)
        };
        assert_eq!(run(6.0, 20), (1.0, 0.0, 0, false), "open: dark, still, up");
        let warn = run(9.0, 50);
        assert!(warn.0 == 1.0 && warn.1 == 1.0 && (15..35).contains(&warn.2) && !warn.3, "warning: {warn:?}");
        let half = run(0.0, 40);
        assert!((half.0 - 0.5).abs() < 0.03, "coming down: {half:?}");
        assert_eq!(run(0.0, 60).0, 0.0);
        let up = run(3.0, 35);
        assert!((up.0 - 0.5).abs() < 0.03 && up.1 == 0.0 && up.2 > 5, "going up, still flashing: {up:?}");
        assert_eq!(run(6.0, 60), (1.0, 0.0, 0, false));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
