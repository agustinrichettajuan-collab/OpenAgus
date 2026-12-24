//! Bus stops openMapper builds itself: a pole, a shelter, and the raised platform of a bus
//! corridor with its roof, benches, railings and totem. Each is a `[busstop]` of the game's own
//! kind that shows the stop's name, with places where people wait.
//!
//! A stop's frame: x away from the kerb (0 at it), y the way its buses go, z up from the
//! roadway. A platform follows its road's bend and slope, so it is made for the place it stands
//! at; those that come out alike share their files.

use std::fmt::Write as _;
use std::path::Path;

use glam::{Mat4, Vec2, Vec3};
use openmapper_mesh::{Material, Mesh, Model, Part};
use serde::{Deserialize, Serialize};

use crate::editable::{Light, LightKind, Source, When, Writing};
use crate::i18n::tr;
use crate::install::Roots;
use crate::surfaces;

pub const FOLDER: &str = "Sceneryobjects\\openMapper\\Stops";
/// The lettering of the signs, made from openMapper's own typeface.
const FONT: &str = "openMapper Sans 48";
const SMALL_FONT: &str = "openMapper Sans 34";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    /// A pole with a sign.
    Pole,
    /// A small shelter with a bench, and the pole.
    #[default]
    Shelter,
    /// A bus corridor's raised platform with a long roof.
    Platform,
}

impl Kind {
    pub const ALL: [Kind; 3] = [Kind::Pole, Kind::Shelter, Kind::Platform];

    pub fn name(self) -> &'static str {
        match self {
            Kind::Pole => tr("Pole with a sign", "Столб с табличкой"),
            Kind::Shelter => tr("Shelter", "Павильон"),
            Kind::Platform => tr("Bus corridor platform", "Платформа автобусного коридора"),
        }
    }
}

/// What a platform's roof is like.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Style {
    /// Leaning up to the road from columns along the back.
    #[default]
    Straight,
    /// Bent over in an arch, in the colour.
    Arch,
    /// A V on columns in the middle, open at the back.
    Umbrella,
    /// Shelters by themselves in coloured frames, with room between.
    Modules,
    /// Glass on both sides, a gap at each door, gates at the way in.
    Closed,
}

impl Style {
    pub const ALL: [Style; 5] = [Style::Straight, Style::Arch, Style::Umbrella, Style::Modules, Style::Closed];

    pub fn name(self) -> &'static str {
        match self {
            Style::Straight => tr("Straight roof", "Straight roof"),
            Style::Arch => tr("Arched roof", "Arched roof"),
            Style::Umbrella => tr("Umbrella, columns in the middle", "Umbrella, columns in the middle"),
            Style::Modules => tr("Separate shelters in coloured frames", "Separate shelters in coloured frames"),
            Style::Closed => tr("Closed station of glass", "Closed station of glass"),
        }
    }
}

/// The colour of the roof's edge and the signs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Tint {
    #[default]
    Yellow,
    Blue,
    Red,
    Green,
    White,
}

impl Tint {
    pub const ALL: [Tint; 5] = [Tint::Yellow, Tint::Blue, Tint::Red, Tint::Green, Tint::White];

    pub fn name(self) -> &'static str {
        match self {
            Tint::Yellow => tr("Yellow", "Жёлтый"),
            Tint::Blue => tr("Blue", "Синий"),
            Tint::Red => tr("Red", "Красный"),
            Tint::Green => tr("Green", "Зелёный"),
            Tint::White => tr("White", "Белый"),
        }
    }

    fn rgb(self) -> [f32; 3] {
        match self {
            Tint::Yellow => [0.98, 0.76, 0.05],
            Tint::Blue => [0.07, 0.30, 0.62],
            Tint::Red => [0.76, 0.10, 0.10],
            Tint::Green => [0.06, 0.45, 0.27],
            Tint::White => [0.93, 0.93, 0.92],
        }
    }

    /// Letters seen on it: dark or light.
    fn ink(self) -> [u8; 3] {
        if matches!(self, Tint::Yellow | Tint::White) { [18, 20, 24] } else { [250, 250, 250] }
    }
}

/// What a stop is to be like.
#[derive(Debug, Clone, PartialEq)]
pub struct Look {
    pub kind: Kind,
    pub style: Style,
    pub tint: Tint,
    /// The platform's length and width (m).
    pub length: f64,
    pub width: f64,
    /// The platform's height over the roadway, and the footway's there (0: no footway).
    pub height: f64,
    pub walk: f64,
    /// Slopes down to the footway at its two ends (off where another platform goes on).
    pub ramps: [bool; 2],
    /// The berth's letter.
    pub letter: Option<char>,
    /// It lies left of its buses.
    pub left: bool,
}

/// The platform's height over the roadway (m).
pub const HEIGHT: f64 = 0.28;
/// How long the slope at its end is (m).
const RAMP: f64 = 2.4;

/// Places along the stop: (y) to its middle line's point at the kerb, and its heading there
/// (degrees, clockwise), in its frame.
pub type Line<'a> = &'a dyn Fn(f64) -> (Vec3, f64);

const PAVING: usize = 0;
const KERB: usize = 1;
const TACTILE: usize = 2;
const STEEL: usize = 3;
const DARK: usize = 4;
const TINT: usize = 5;
const SLATS: usize = 6;
const GLASS: usize = 7;
const DIFFUSER: usize = 8;
const PLAN: usize = 9;
const NAME: usize = 10;
const LETTER: usize = 11;
/// The picture the game puts the name in the place of.
const NAME_PICTURE: &str = "om_stop_name.png";
const SMALL: usize = 12;
const SMALL_PICTURE: &str = "om_stop_sign.png";

struct Build<'a> {
    mesh: Vec<Mesh>,
    line: Line<'a>,
    /// -1: the stop lies left of its buses (everything the other way round across).
    side: f64,
}

impl Build<'_> {
    /// The place `x` across, `y` along, `z` up.
    fn at(&self, p: Vec3) -> Vec3 {
        let (o, h) = (self.line)(p.y as f64);
        let r = (h as f32).to_radians();
        // (x runs away from the kerb, to the right of the way the buses go)
        let x = p.x * self.side as f32;
        o + Vec3::new(r.cos() * x, -r.sin() * x, p.z)
    }

    /// A face by its corners (anticlockwise as seen, for a stop on the right).
    fn face(&mut self, m: usize, p: &[Vec3], uv: &[Vec2]) {
        let mut v: Vec<u32> = p.iter().map(|q| { let q = self.at(*q); self.mesh[m].add_vertex(q) }).collect();
        let mut uv = uv.to_vec();
        if self.side < 0.0 { v.reverse(); uv.reverse() }
        self.mesh[m].add_face(v, uv, m as u32);
    }

    /// A box between two corners, its picture laid by the metre (`per` metres to it).
    fn block(&mut self, m: usize, lo: Vec3, hi: Vec3, per: f32) {
        // (cut along the way, so that a long one follows the bend)
        let n = ((hi.y - lo.y) / 2.0).ceil().max(1.0) as usize;
        for i in 0..n {
            let (a, b) = (lo.y + (hi.y - lo.y) * i as f32 / n as f32, lo.y + (hi.y - lo.y) * (i + 1) as f32 / n as f32);
            let c = |x: bool, y: bool, z: bool| Vec3::new(if x { hi.x } else { lo.x }, if y { b } else { a }, if z { hi.z } else { lo.z });
            let long = |p: Vec3| Vec2::new(p.z / per, p.y / per);
            let flat = |p: Vec3| Vec2::new(p.x / per, p.y / per);
            let across = |p: Vec3| Vec2::new(p.x / per, p.z / per);
            let mut put = |p: [Vec3; 4], uv: &dyn Fn(Vec3) -> Vec2| self.face(m, &p, &p.map(uv));
            put([c(true, false, false), c(true, true, false), c(true, true, true), c(true, false, true)], &long);
            put([c(false, true, false), c(false, false, false), c(false, false, true), c(false, true, true)], &long);
            put([c(false, false, true), c(true, false, true), c(true, true, true), c(false, true, true)], &flat);
            put([c(false, true, false), c(true, true, false), c(true, false, false), c(false, false, false)], &flat);
            if i == 0 { put([c(false, false, false), c(true, false, false), c(true, false, true), c(false, false, true)], &across) }
            if i == n - 1 { put([c(true, true, false), c(false, true, false), c(false, true, true), c(true, true, true)], &across) }
        }
    }

    /// A round bar from `a` to `b`.
    fn bar(&mut self, m: usize, a: Vec3, b: Vec3, r: f32) {
        const N: usize = 8;
        let along = (b - a).normalize_or(Vec3::Z);
        let x = if along.z.abs() > 0.9 { Vec3::X } else { Vec3::Z.cross(along).normalize() };
        let y = along.cross(x);
        let long = (b - a).length();
        let first = self.mesh[m].faces.len();
        for i in 0..N {
            let p = |i: usize| { let t = i as f32 / N as f32 * std::f32::consts::TAU; (x * t.cos() + y * t.sin()) * r };
            let (u0, u1) = (i as f32 / N as f32 * 0.4, (i + 1) as f32 / N as f32 * 0.4);
            self.face(m, &[a + p(i), a + p(i + 1), b + p(i + 1), b + p(i)], &[Vec2::new(u0, 0.0), Vec2::new(u1, 0.0), Vec2::new(u1, long), Vec2::new(u0, long)]);
        }
        for f in &mut self.mesh[m].faces[first..] { f.smooth = true }
        let ring = |c: Vec3, back: bool| -> Vec<Vec3> { (0..N).map(|i| { let i = if back { N - 1 - i } else { i }; let t = i as f32 / N as f32 * std::f32::consts::TAU; c + (x * t.cos() + y * t.sin()) * r }).collect() };
        self.face(m, &ring(b, false), &[Vec2::splat(0.5); N]);
        self.face(m, &ring(a, true), &[Vec2::splat(0.5); N]);
    }

    /// A flat picture standing across the way (`toward` -1 seen by who comes, 1 from the other
    /// side), or along it (seen from the road or from behind).
    fn board(&mut self, m: usize, mid: Vec3, wide: f32, tall: f32, seen: Seen, uv: [f32; 4]) {
        let (w, h) = (wide / 2.0, tall / 2.0);
        // (its right as one looks at it)
        let r = match seen { Seen::Coming => Vec3::X, Seen::Leaving => Vec3::NEG_X, Seen::Road => Vec3::NEG_Y, Seen::Back => Vec3::Y };
        let c = [mid - r * w - Vec3::Z * h, mid + r * w - Vec3::Z * h, mid + r * w + Vec3::Z * h, mid - r * w + Vec3::Z * h];
        // (left of the buses the frame is turned round across: writing is turned back)
        let (u0, u1) = if self.side < 0.0 { (uv[2], uv[0]) } else { (uv[0], uv[2]) };
        self.face(m, &c, &[Vec2::new(u0, uv[3]), Vec2::new(u1, uv[3]), Vec2::new(u1, uv[1]), Vec2::new(u0, uv[1])]);
    }

    /// The name on a band of the tint, on both faces of a board.
    fn name(&mut self, mid: Vec3, wide: f32, tall: f32, both: &[Seen], off: f32) {
        for s in both.iter().copied() {
            let n = match s { Seen::Coming => Vec3::NEG_Y, Seen::Leaving => Vec3::Y, Seen::Road => Vec3::NEG_X, Seen::Back => Vec3::X };
            // (a sign seen from the front has room for less than the roof's edge)
            let m = if matches!(s, Seen::Coming | Seen::Leaving) { SMALL } else { NAME };
            self.board(m, mid + n * off, wide, tall, s, [0.0, 0.0, 1.0, 1.0]);
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Seen {
    Coming,
    Leaving,
    Road,
    Back,
}

impl Look {
    fn build<'a>(&self, line: Line<'a>) -> (Build<'a>, Vec<Light>, Vec<[f64; 5]>) {
        let mut b = Build { mesh: vec![Mesh::default(); 13], line, side: if self.left { -1.0 } else { 1.0 } };
        let (mut lights, mut places) = (Vec::new(), Vec::new());
        match self.kind {
            Kind::Pole => {
                let z = self.walk as f32;
                self.pole(&mut b, Vec3::new(0.55, 0.0, z));
                for (x, y) in [(1.0, -1.2), (1.3, 0.9), (0.95, 2.0), (1.5, -2.4), (1.2, 3.1)] { places.push([x, y, self.walk, 0.0, 0.0]) }
            }
            Kind::Shelter => self.shelter(&mut b, &mut lights, &mut places),
            Kind::Platform => self.platform(&mut b, &mut lights, &mut places),
        }
        // (people look at the road)
        for p in &mut places {
            p[4] = if self.left { 90.0 } else { 270.0 };
        }
        (b, lights, places)
    }

    /// A pole with its sign: the name on the tint, a bus on white over it.
    fn pole(&self, b: &mut Build, foot: Vec3) {
        b.block(DARK, foot + Vec3::new(-0.09, -0.09, -0.02), foot + Vec3::new(0.09, 0.09, 0.03), 1.0);
        b.bar(STEEL, foot, foot + Vec3::Z * 2.75, 0.03);
        let mid = foot + Vec3::new(0.30, 0.0, 2.45);
        b.block(TINT, mid - Vec3::new(0.26, 0.012, 0.29), mid + Vec3::new(0.26, 0.012, 0.29), 1.0);
        for s in [Seen::Coming, Seen::Leaving] {
            let n = if s == Seen::Coming { Vec3::NEG_Y } else { Vec3::Y };
            b.board(LETTER, mid + n * 0.016 + Vec3::Z * 0.09, 0.40, 0.34, s, [0.0, 0.0, 1.0, 1.0]);
        }
        b.name(mid - Vec3::Z * 0.19, 0.48, 0.12, &[Seen::Coming, Seen::Leaving], 0.016);
    }

    fn shelter(&self, b: &mut Build, lights: &mut Vec<Light>, places: &mut Vec<[f64; 5]>) {
        let z = self.walk as f32;
        let (y0, y1, front, back) = (-2.1f32, 2.1, 0.75f32, 2.05);
        for y in [y0, 0.0, y1] {
            b.block(DARK, Vec3::new(back - 0.05, y - 0.05, z - 0.3), Vec3::new(back + 0.05, y + 0.05, z + 2.5), 1.0);
        }
        b.block(DARK, Vec3::new(front - 0.03, y0 - 0.05, z - 0.3), Vec3::new(front + 0.06, y0 + 0.05, z + 2.5), 1.0);
        for (a, e) in [(y0, 0.0), (0.0, y1)] {
            self.pane(b, Vec3::new(back, a + 0.05, z + 0.25), e - a - 0.1, 1.95);
        }
        // the end wall towards the coming bus: glass, so that it is seen
        b.board(GLASS, Vec3::new((front + back) / 2.0, y0, z + 1.22), back - front - 0.12, 1.95, Seen::Coming, [0.0, 0.0, 1.0, 1.0]);
        b.board(GLASS, Vec3::new((front + back) / 2.0, y0 + 0.01, z + 1.22), back - front - 0.12, 1.95, Seen::Leaving, [0.0, 0.0, 1.0, 1.0]);
        // the roof
        b.block(DARK, Vec3::new(0.55, y0 - 0.25, z + 2.5), Vec3::new(back + 0.2, y1 + 0.25, z + 2.6), 1.0);
        b.block(TINT, Vec3::new(0.5, y0 - 0.28, z + 2.46), Vec3::new(0.55, y1 + 0.28, z + 2.72), 1.0);
        b.name(Vec3::new(0.5, 0.0, z + 2.59), 3.6, 0.225, &[Seen::Road], 0.006);
        self.lamp(b, lights, Vec3::new(1.3, 0.0, z + 2.49), 2.2);
        self.bench(b, Vec3::new(back - 0.42, -1.0, z), 1.7);
        self.case(b, Vec3::new(back - 0.05, 1.2, z + 1.45));
        self.pole(b, Vec3::new(0.55, y0 - 1.3, z));
        for i in 0..3 { places.push([back as f64 - 0.42, -1.55 + i as f64 * 0.55, self.walk, 0.45, 0.0]) }
        for (x, y) in [(1.1, 0.9), (1.3, 1.7), (1.0, -0.4), (0.95, 2.7), (1.2, 3.5), (1.0, -3.0)] { places.push([x, y, self.walk, 0.0, 0.0]) }
    }

    /// A pane along the way, seen from both sides.
    fn pane(&self, b: &mut Build, lo: Vec3, long: f32, tall: f32) {
        let mid = lo + Vec3::new(0.0, long / 2.0, tall / 2.0);
        b.board(GLASS, mid, long, tall, Seen::Road, [0.0, 0.0, 1.0, 1.0]);
        b.board(GLASS, mid + Vec3::X * 0.012, long, tall, Seen::Back, [0.0, 0.0, 1.0, 1.0]);
    }

    fn lamp(&self, b: &mut Build, lights: &mut Vec<Light>, at: Vec3, long: f32) {
        b.block(DIFFUSER, at - Vec3::new(0.09, long / 2.0, 0.035), at + Vec3::new(0.09, long / 2.0, 0.0), 1.0);
        let p = b.at(at - Vec3::Z * 0.08);
        lights.push(Light { kind: LightKind::Glow, pos: p, dir: Vec3::NEG_Z, color: [255, 250, 236], size: 0.55, range: 0.0, cone: None, when: When::Night, star: false, brightness: 0.55 });
        lights.push(Light { kind: LightKind::Ground, pos: p, dir: Vec3::NEG_Z, color: [255, 244, 222], size: 0.0, range: 5.0, cone: None, when: When::Night, star: false, brightness: 0.9 });
    }

    /// A bench `long` metres along, its middle at `at`.
    fn bench(&self, b: &mut Build, at: Vec3, long: f32) {
        let l = long / 2.0;
        // (the slats run along the bench: its picture turned a quarter)
        let (lo, hi) = (at + Vec3::new(-0.2, -l, 0.41), at + Vec3::new(0.2, l, 0.455));
        b.block(DARK, lo - Vec3::Z * 0.03, Vec3::new(hi.x, hi.y, lo.z), 1.0);
        let p = [Vec3::new(lo.x, lo.y, hi.z), Vec3::new(hi.x, lo.y, hi.z), Vec3::new(hi.x, hi.y, hi.z), Vec3::new(lo.x, hi.y, hi.z)];
        let uv = |p: Vec3| Vec2::new(p.y / 0.96, (p.x - lo.x) / 0.96);
        b.face(SLATS, &p, &p.map(uv));
        for x in [lo.x, hi.x] {
            let p = if x > at.x { [Vec3::new(x, lo.y, lo.z), Vec3::new(x, hi.y, lo.z), Vec3::new(x, hi.y, hi.z), Vec3::new(x, lo.y, hi.z)] } else { [Vec3::new(x, hi.y, lo.z), Vec3::new(x, lo.y, lo.z), Vec3::new(x, lo.y, hi.z), Vec3::new(x, hi.y, hi.z)] };
            b.face(SLATS, &p, &p.map(|p| Vec2::new(p.y / 0.96, 0.02 + (p.z - lo.z))));
        }
        for y in [-l + 0.18, l - 0.18] {
            b.block(STEEL, at + Vec3::new(-0.16, y - 0.03, 0.0), at + Vec3::new(0.16, y + 0.03, 0.38), 1.0);
        }
    }

    /// A case with a plan of the town, seen from the road.
    fn case(&self, b: &mut Build, at: Vec3) {
        b.block(DARK, at - Vec3::new(0.05, 0.34, 0.49), at + Vec3::new(0.01, 0.34, 0.49), 1.0);
        b.board(PLAN, at - Vec3::X * 0.056, 0.62, 0.92, Seen::Road, [0.0, 0.0, 1.0, 1.0]);
    }

    fn platform(&self, b: &mut Build, lights: &mut Vec<Light>, places: &mut Vec<[f64; 5]>) {
        let (len, w, h, walk) = (self.length as f32, self.width as f32, self.height as f32, self.walk as f32);
        let (y0, y1) = (-len / 2.0, len / 2.0);
        let ramp = |on: bool| if on { RAMP as f32 } else { 0.0 };
        let (a, e) = (y0 + ramp(self.ramps[0]), y1 - ramp(self.ramps[1]));
        // its top's height along it
        let top = |y: f32| if y < a { walk + (h - walk) * (y - y0) / (a - y0).max(0.01) } else if y > e { walk + (h - walk) * (y1 - y) / (y1 - e).max(0.01) } else { h };
        let n = (len / 1.5).ceil() as usize;
        let mut ys: Vec<f32> = (0..=n).map(|i| y0 + len * i as f32 / n as f32).chain([a, e]).collect();
        ys.sort_by(f32::total_cmp);
        ys.dedup_by(|p, q| (*p - *q).abs() < 0.02);
        // across it: the kerb stone, paving, the yellow strip, paving, the back edge
        let strips = [(0.0, 0.30, KERB), (0.30, 0.55, PAVING), (0.55, 0.95, TACTILE), (0.95, w - 0.18, PAVING), (w - 0.18, w, KERB)];
        for s in ys.windows(2) {
            for (x0, x1, m) in strips {
                let p = [Vec3::new(x0, s[0], top(s[0])), Vec3::new(x1, s[0], top(s[0])), Vec3::new(x1, s[1], top(s[1])), Vec3::new(x0, s[1], top(s[1]))];
                let uv = p.map(|p| match m { KERB => Vec2::new((p.x - x0) / 0.5, p.y / 2.0), TACTILE => Vec2::new((p.x - x0) / 0.4, p.y / 0.4), _ => Vec2::new(p.x / 2.4, p.y / 2.4) });
                b.face(m, &p, &uv);
            }
            // (its sides, down into the ground)
            let down = -0.5;
            let front = [Vec3::new(0.0, s[1], down), Vec3::new(0.0, s[0], down), Vec3::new(0.0, s[0], top(s[0])), Vec3::new(0.0, s[1], top(s[1]))];
            b.face(KERB, &front, &front.map(|p| Vec2::new(p.z / 0.5, p.y / 2.0)));
            let rear = [Vec3::new(w, s[0], down), Vec3::new(w, s[1], down), Vec3::new(w, s[1], top(s[1])), Vec3::new(w, s[0], top(s[0]))];
            b.face(KERB, &rear, &rear.map(|p| Vec2::new(p.z / 0.5, p.y / 2.0)));
        }
        for (y, back) in [(y0, false), (y1, true)] {
            let q = [Vec3::new(0.0, y, -0.5), Vec3::new(w, y, -0.5), Vec3::new(w, y, top(y)), Vec3::new(0.0, y, top(y))];
            let q = if back { [q[1], q[0], q[3], q[2]] } else { q };
            b.face(KERB, &q, &q.map(|p| Vec2::new(p.z / 0.5, p.x / 2.0)));
        }
        // the roof over the middle: what it looks like is the style's
        let long = (e - a - 2.4).max(5.0).min(e - a);
        let r0 = a + ((e - a - long) / 2.0).min(0.6);
        let back = w - 0.32;
        let style = self.style;
        // (the columns stand along the back, or in the middle; its height across, and the places
        // across it bends at)
        let post = match style { Style::Umbrella => w * 0.60, _ => back };
        let roof = |x: f32| -> f32 {
            match style {
                // (it leans up towards the road)
                Style::Straight => h + 2.62 + (back - x) * 0.13,
                Style::Arch => { let t = ((back + 0.3 - x) / (back + 0.3)).clamp(0.0, 1.0); h + 2.30 + 0.86 * (t * 2.05).sin() }
                Style::Umbrella => h + 2.52 + (x - post).abs() * 0.24,
                Style::Modules => h + 2.62,
                Style::Closed => h + 2.95,
            }
        };
        let (x0, x1) = match style { Style::Umbrella => (0.38f32, w + 0.05), Style::Closed => (0.30, w - 0.02), _ => (0.38, w - 0.02) };
        let bends: Vec<f32> = match style {
            Style::Arch => (0..=9).map(|i| x0 + (x1 - x0) * i as f32 / 9.0).collect(),
            Style::Umbrella => vec![x0, post, x1],
            _ => vec![x0, x1],
        };
        let (over, thick) = match style { Style::Arch => (TINT, 0.07), Style::Modules => (DARK, 0.16), Style::Closed => (DARK, 0.18), _ => (DARK, 0.10) };
        // (its lengths, each with its bays: one, but for the modules)
        let runs: Vec<(f32, f32, usize)> = if style == Style::Modules {
            let n = ((long + 2.2) / 6.6).round().max(1.0) as usize;
            let one = (long - 2.2 * (n - 1) as f32) / n as f32;
            (0..n).map(|i| (r0 + (one + 2.2) * i as f32, one, (one / 2.3).round().max(1.0) as usize)).collect()
        } else {
            vec![(r0, long, (long / 3.4).round().max(1.0) as usize)]
        };
        for (r0, long, bays) in runs.iter().copied() {
            let step = long / bays as f32;
            for i in 0..=bays {
                let y = r0 + step * i as f32;
                let stem = if style == Style::Modules { TINT } else { DARK };
                b.block(stem, Vec3::new(post - 0.07, y - 0.05, h - 0.1), Vec3::new(post + 0.07, y + 0.05, roof(post)), 1.0);
                b.block(STEEL, Vec3::new(post - 0.13, y - 0.11, h), Vec3::new(post + 0.13, y + 0.11, h + 0.025), 1.0);
                match style {
                    // (a frame right round: posts at the road's side too, clear of the doors' way)
                    Style::Modules if i == 0 || i == bays => {
                        b.block(TINT, Vec3::new(x0 + 0.35, y - 0.05, h - 0.1), Vec3::new(x0 + 0.47, y + 0.05, roof(x0)), 1.0);
                        b.board(GLASS, Vec3::new((x0 + 0.47 + post) / 2.0, y, h + 1.25), post - x0 - 0.62, 2.1, Seen::Coming, [0.0, 0.0, 1.0, 1.0]);
                        b.board(GLASS, Vec3::new((x0 + 0.47 + post) / 2.0, y + 0.01, h + 1.25), post - x0 - 0.62, 2.1, Seen::Leaving, [0.0, 0.0, 1.0, 1.0]);
                        continue;
                    }
                    Style::Modules => continue,
                    Style::Closed => {
                        b.block(DARK, Vec3::new(0.56, y - 0.05, h - 0.1), Vec3::new(0.66, y + 0.05, roof(0.6)), 1.0);
                        continue;
                    }
                    _ => {}
                }
                // (the rafter under it, thinner towards its ends)
                let deep = |x: f32| 0.07 + 0.17 * (1.0 - (x - post).abs() / (post - x0).max(0.5)).clamp(0.0, 1.0);
                let q = |x: f32, dz: f32, y: f32| Vec3::new(x, y, roof(x) + dz);
                for k in bends.windows(2) {
                    for (s, t) in [(y + 0.04, 1.0f32), (y - 0.04, -1.0)] {
                        let mut p = vec![q(k[1], -deep(k[1]), s), q(k[1], 0.0, s), q(k[0], 0.0, s), q(k[0], -deep(k[0]), s)];
                        if t < 0.0 { p.reverse() }
                        let uv: Vec<Vec2> = p.iter().map(|p| Vec2::new(p.x, p.z)).collect();
                        b.face(DARK, &p, &uv);
                    }
                    let under = [q(k[0], -deep(k[0]), y - 0.04), q(k[0], -deep(k[0]), y + 0.04), q(k[1], -deep(k[1]), y + 0.04), q(k[1], -deep(k[1]), y - 0.04)];
                    b.face(DARK, &under, &under.map(|p| Vec2::new(p.x, p.y)));
                }
            }
            let (ra, re) = (r0 - 0.45, r0 + long + 0.45);
            let cut = ((re - ra) / 2.0).ceil() as usize;
            let q = |x: f32, dz: f32, y: f32| Vec3::new(x, y, roof(x) + dz);
            for i in 0..cut {
                let (s, t) = (ra + (re - ra) * i as f32 / cut as f32, ra + (re - ra) * (i + 1) as f32 / cut as f32);
                for k in bends.windows(2) {
                    let top = [q(k[0], thick, s), q(k[1], thick, s), q(k[1], thick, t), q(k[0], thick, t)];
                    b.face(over, &top, &top.map(|p| Vec2::new(p.x, p.y)));
                    let under = [q(k[1], 0.0, s), q(k[0], 0.0, s), q(k[0], 0.0, t), q(k[1], 0.0, t)];
                    b.face(STEEL, &under, &under.map(|p| Vec2::new(p.x, p.y)));
                }
                let rear = [q(x1, 0.0, s), q(x1, 0.0, t), q(x1, thick, t), q(x1, thick, s)];
                b.face(over, &rear, &rear.map(|p| Vec2::new(p.z, p.y)));
            }
            for (y, last) in [(ra, false), (re, true)] {
                for k in bends.windows(2) {
                    let p = [q(k[0], 0.0, y), q(k[1], 0.0, y), q(k[1], thick, y), q(k[0], thick, y)];
                    let p = if last { [p[1], p[0], p[3], p[2]] } else { p };
                    b.face(over, &p, &p.map(|p| Vec2::new(p.x, p.z)));
                }
            }
            // the coloured band along its edge, the name on it
            let band = roof(x0) + if style == Style::Closed { 0.06 } else { 0.0 };
            b.block(TINT, Vec3::new(x0 - 0.05, ra - 0.03, band - 0.14), Vec3::new(x0, re + 0.03, band + 0.16), 1.0);
            if matches!(style, Style::Umbrella | Style::Closed) {
                b.block(TINT, Vec3::new(x1, ra - 0.03, roof(x1) - 0.10), Vec3::new(x1 + 0.05, re + 0.03, roof(x1) + 0.18), 1.0);
            }
            let names = (long / 9.0).round().max(1.0) as usize;
            for i in 0..names {
                let y = r0 + long * (i as f32 + 0.5) / names as f32;
                b.name(Vec3::new(x0 - 0.05, y, band + 0.01), long.min(5.12), 0.32 * (long.min(5.12) / 5.12), &[Seen::Road], 0.006);
            }
            // between the columns: glass, a bench or the plan
            for i in 0..bays {
                let y = r0 + step * i as f32;
                let mid = y + step / 2.0;
                let plan = i % 3 == 2 || (style == Style::Modules && i == bays - 1);
                if style != Style::Umbrella || plan {
                    self.pane(b, Vec3::new(post, y + 0.07, h + 0.16), step - 0.14, if style == Style::Closed { 2.7 } else { 2.2 });
                }
                if style == Style::Closed {
                    // (glass towards the road, a door's width open in each bay)
                    let door = 1.5f32.min(step - 1.0);
                    let side = (step - door) / 2.0 - 0.07;
                    for lo in [y + 0.06, y + step - 0.06 - side] {
                        self.pane(b, Vec3::new(0.61, lo, h + 0.12), side, 2.2);
                        b.block(TINT, Vec3::new(0.57, lo, h + 1.0), Vec3::new(0.60, lo + side, h + 1.08), 1.0);
                    }
                    b.block(DARK, Vec3::new(0.57, y, h + 2.36), Vec3::new(0.65, y + step, h + 2.46), 1.0);
                }
                if plan {
                    self.case(b, Vec3::new(post - 0.02, mid, h + 1.45));
                } else {
                    self.bench(b, Vec3::new(post - 0.36, mid, h), (step - 0.9).min(2.2));
                    for k in 0..3 { places.push([post as f64 - 0.36, mid as f64 - 0.6 + k as f64 * 0.6, self.height, 0.45, 0.0]) }
                }
                let x = if style == Style::Umbrella { (x0 + post) / 2.0 } else { 1.35f32.min(w - 0.7) };
                self.lamp(b, lights, Vec3::new(x, mid, roof(x)), (step - 0.8).min(1.8));
            }
        }
        // (the closed one's way in, behind: gates between two low walls)
        if style == Style::Closed {
            let y = r0 - 0.1;
            for i in 0..3 {
                let x = 0.75 + (back - 0.75) * (i as f32 + 0.5) / 3.0;
                b.block(STEEL, Vec3::new(x - 0.1, y - 0.55, h), Vec3::new(x + 0.1, y + 0.35, h + 0.98), 1.0);
                b.block(TINT, Vec3::new(x - 0.1, y - 0.55, h + 0.98), Vec3::new(x + 0.1, y + 0.35, h + 1.03), 1.0);
            }
        }
        // railings along the back beyond the roof, down the slopes
        for (from, to) in [(y0, r0 - 0.1), (r0 + long + 0.1, y1)] {
            let n = ((to - from) / 1.6).ceil().max(1.0) as usize;
            if to - from < 0.5 { continue }
            let x = w - 0.09;
            let at = |i: usize, z: f32| { let y = from + (to - from) * i as f32 / n as f32; Vec3::new(x, y, top(y) + z) };
            for i in 0..=n { b.bar(STEEL, at(i, -0.05), at(i, 1.02), 0.022) }
            for i in 0..n { for z in [0.38, 0.70, 1.02] { b.bar(STEEL, at(i, z), at(i + 1, z), if z > 1.0 { 0.026 } else { 0.012 }) } }
        }
        // the totem where the front of the bus stops: a slab as tall as a door, name and letter
        let t = Vec3::new(1.35f32.min(w - 0.42), e - 0.6, h);
        b.block(DARK, t + Vec3::new(-0.36, -0.07, -0.05), t + Vec3::new(0.36, 0.07, 2.3), 1.0);
        b.block(TINT, t + Vec3::new(-0.36, -0.07, 2.3), t + Vec3::new(0.36, 0.07, 3.2), 1.0);
        for s in [Seen::Coming, Seen::Leaving] {
            let n = if s == Seen::Coming { Vec3::NEG_Y } else { Vec3::Y };
            b.board(LETTER, t + n * 0.075 + Vec3::Z * 2.82, 0.62, 0.62, s, [0.0, 0.0, 1.0, 1.0]);
            b.board(PLAN, t + n * 0.075 + Vec3::Z * 1.35, 0.56, 0.84, s, [0.0, 0.0, 1.0, 1.0]);
        }
        b.name(t + Vec3::Z * 2.40, 0.68, 0.17, &[Seen::Coming, Seen::Leaving], 0.076);
        // a bin at the other end of the roof
        let c = Vec3::new(back - 0.05, r0 - 0.35, h);
        if r0 - 0.35 > a - 0.3 { b.block(STEEL, c + Vec3::new(-0.2, -0.17, 0.0), c + Vec3::new(0.2, 0.17, 0.85), 1.0); b.block(DARK, c + Vec3::new(-0.21, -0.18, 0.85), c + Vec3::new(0.21, 0.18, 0.92), 1.0) }
        // where people stand: along the yellow strip and further back, not in rows
        let n = ((e - a) / 0.95).floor() as usize;
        for i in 0..n {
            let y = a as f64 + 0.5 + i as f64 * 0.95;
            let x = [1.15f64, 1.75, 1.3, 1.95, 1.05][i % 5].min(self.width - 0.7);
            if (y - t.y as f64).abs() > 0.5 { places.push([x, y, self.height, 0.0, 0.0]) }
        }
    }

    fn stem(&self) -> String {
        match self.kind { Kind::Pole => "pole", Kind::Shelter => "shelter", Kind::Platform => "platform" }.to_string()
    }

    /// The stop's object: its relative path, written the first time.
    pub fn file(&self, content: &Path, line: Line) -> anyhow::Result<String> {
        let (b, lights, places) = self.build(line);
        let dir = omsi_cfg::resolve_path(content, FOLDER);
        let tex = dir.join("texture");
        let mut mats: Vec<Material> = Vec::new();
        let mat = |name: &str, file: &str| Material { name: name.into(), color: [1.0; 4], texture: Some(file.into()), specular: [0.05; 3], ..Default::default() };
        mats.push(mat("Paving", "om_paving.png"));
        mats.push(mat("Kerb", "om_kerb.png"));
        mats.push(mat("Tactile", "om_tactile.png"));
        mats.push(Material { specular: [0.35; 3], power: 24.0, ..mat("Steel", "om_steel.png") });
        // (paint is white in its picture: the colour is the material's)
        mats.push(Material { color: [0.17, 0.18, 0.20, 1.0], specular: [0.18; 3], ..mat("Dark", "om_coat.png") });
        let t = self.tint.rgb();
        mats.push(Material { color: [t[0], t[1], t[2], 1.0], specular: [0.18; 3], ..mat("Tint", "om_coat_tint.png") });
        mats.push(mat("Slats", "om_slats.png"));
        mats.push(Material { alpha: 2, specular: [0.5; 3], power: 40.0, ..mat("Glass", "om_glass.png") });
        mats.push(Material { emissive: [0.35; 3], ..mat("Diffuser", "om_diffuser.png") });
        mats.push(mat("Plan", "om_plan.png"));
        mats.push(Material { alpha: 2, ..mat("Name", NAME_PICTURE) });
        let sign = match self.letter { Some(c) => format!("om_berth_{}.png", c.to_ascii_lowercase()), None => "om_bus.png".into() };
        mats.push(mat("Letter", &sign));
        mats.push(Material { alpha: 2, ..mat("Sign", SMALL_PICTURE) });
        let mut parts: Vec<Part> = Vec::new();
        // (what is seen through last)
        for m in (0..13).filter(|m| ![GLASS, NAME, SMALL].contains(m)).chain([NAME, SMALL, GLASS]) {
            if !b.mesh[m].is_empty() { parts.push(Part::new(["Paving", "Kerb", "Tactile", "Steel", "Dark", "Tint", "Slats", "Glass", "Diffuser", "Plan", "Name", "Letter", "Sign"][m], b.mesh[m].clone())) }
        }
        let ink = self.tint.ink();
        let src = Source {
            name: self.kind.name().to_string(),
            model: Model { parts, materials: mats },
            lights,
            writings: vec![Writing { picture: NAME_PICTURE.into(), label: 0, font: FONT.into(), size: [1024, 64], color: ink }, Writing { picture: SMALL_PICTURE.into(), label: 0, font: SMALL_FONT.into(), size: [512, 64], color: ink }],
            abs_height: true,
            collision: self.kind != Kind::Pole,
            ..Default::default()
        };
        let hash = {
            use std::hash::{Hash, Hasher};
            let mut h = std::collections::hash_map::DefaultHasher::new();
            serde_json::to_string(&src)?.hash(&mut h);
            format!("{places:?}").hash(&mut h);
            h.finish()
        };
        let name = format!("{}_{hash:016x}", self.stem());
        let rel = format!("{FOLDER}\\{name}.sco");
        if omsi_cfg::resolve_path(content, &rel).is_file() {
            return Ok(rel);
        }
        surfaces::keep(&tex, "om_paving.png", || surfaces::paving(11))?;
        surfaces::keep(&tex, "om_kerb.png", || surfaces::kerbstone(12))?;
        surfaces::keep(&tex, "om_tactile.png", || surfaces::tactile(13))?;
        surfaces::keep(&tex, "om_steel.png", || surfaces::steel(14))?;
        surfaces::keep(&tex, "om_coat.png", || surfaces::coat(15))?;
        surfaces::keep(&tex, "om_coat_tint.png", || surfaces::coat(16))?;
        surfaces::keep(&tex, "om_slats.png", || surfaces::slats(17))?;
        surfaces::keep(&tex, "om_glass.png", || surfaces::glass(18))?;
        surfaces::keep(&tex, "om_diffuser.png", || surfaces::diffuser(19))?;
        surfaces::keep(&tex, "om_plan.png", || surfaces::plan_sheet(20))?;
        for p in [NAME_PICTURE, SMALL_PICTURE] { surfaces::keep(&tex, p, || image::RgbaImage::new(64, 8))? }
        let letter = self.letter;
        surfaces::keep(&tex, &sign, || sign_picture(letter))?;
        font(content, FONT, 48)?;
        font(content, SMALL_FONT, 34)?;
        let mut cabin = String::from("People wait here\n\n");
        for p in &places {
            // (each on the stop's own line, bend and slope and all)
            let (q, turn) = (b.at(Vec3::new(p[0] as f32, p[1] as f32, p[2] as f32)), (b.line)(p[1]).1);
            let _ = write!(cabin, "[passpos]\n{:.3}\n{:.3}\n{:.3}\n{:.2}\n{:.1}\n\n", q.x, q.y, q.z, p[3], (p[4] + turn).rem_euclid(360.0));
        }
        std::fs::create_dir_all(dir.join("model"))?;
        std::fs::write(dir.join("model").join(format!("{name}_places.cfg")), cabin.replace('\n', "\r\n"))?;
        let src = Source { extra: format!("[busstop]\n\n[passengercabin]\nmodel\\{name}_places.cfg\n\n"), ..src };
        crate::editable::save(&Roots { omsi: content.to_path_buf(), content: content.to_path_buf() }, &rel, &src)?;
        Ok(rel)
    }
}

/// Whether the object is one of these stops.
pub fn is_own(file: &str) -> bool {
    file.replace('/', "\\").to_lowercase().starts_with(&format!("{}\\", FOLDER.to_lowercase()))
}

// ---------------------------------------------------------------------------------- lettering

pub(crate) fn face() -> ab_glyph::FontRef<'static> {
    ab_glyph::FontRef::try_from_slice(include_bytes!("../assets/fonts/InterUI.ttf")).expect("the program's own typeface")
}

/// The sign's square: a berth's letter, or a bus seen from the front, white on dark blue.
fn sign_picture(letter: Option<char>) -> image::RgbaImage {
    use ab_glyph::{Font as _, ScaleFont as _};
    const N: u32 = 256;
    let ground = [0.07, 0.16, 0.30];
    let glyph = letter.and_then(|c| {
        let f = face();
        let g = f.glyph_id(c).with_scale(230.0);
        let o = f.outline_glyph(g)?;
        let b = o.px_bounds();
        let mut cover = vec![0.0f32; (N * N) as usize];
        let (dx, dy) = ((N as f32 - b.width()) / 2.0, (N as f32 - b.height()) / 2.0);
        o.draw(|x, y, v| {
            let (x, y) = (x + dx as u32, y + dy as u32);
            if x < N && y < N { cover[(y * N + x) as usize] = v }
        });
        let _ = f.as_scaled(1.0).height();
        Some(cover)
    });
    surfaces::paint(N, N, |u, v| {
        let white = match &glyph {
            Some(c) => c[((v * N as f32) as u32 * N + (u * N as f32) as u32) as usize],
            None => {
                // (each edge a pixel soft)
                let round = |x0: f32, y0: f32, x1: f32, y1: f32, r: f32| {
                    let (cx, cy) = ((x0 + x1) / 2.0, (y0 + y1) / 2.0);
                    let d = Vec2::new(((u - cx).abs() - (x1 - x0) / 2.0 + r).max(0.0), ((v - cy).abs() - (y1 - y0) / 2.0 + r).max(0.0)).length() - r;
                    (0.5 - d * N as f32).clamp(0.0, 1.0)
                };
                let body = round(0.22, 0.14, 0.78, 0.80, 0.07).max(round(0.14, 0.30, 0.19, 0.48, 0.02)).max(round(0.81, 0.30, 0.86, 0.48, 0.02)).max(round(0.27, 0.76, 0.37, 0.88, 0.02)).max(round(0.63, 0.76, 0.73, 0.88, 0.02));
                let holes = round(0.28, 0.27, 0.72, 0.53, 0.03).max(round(0.36, 0.18, 0.64, 0.225, 0.015)).max(round(0.28, 0.63, 0.37, 0.70, 0.03)).max(round(0.63, 0.63, 0.72, 0.70, 0.03));
                (body - holes).max(0.0)
            }
        };
        (surfaces::mix(ground, [0.98; 3], white), 1.0)
    })
}

/// The lettering as OMSI reads it: a picture of the letters and where each one is.
fn font(content: &Path, name: &str, tall: u32) -> anyhow::Result<()> {
    use ab_glyph::{Font as _, ScaleFont as _};
    let dir = omsi_cfg::resolve_path(content, "Fonts");
    let (oft, bmp) = (dir.join(format!("openMapper_Sans_{tall}.oft")), dir.join(format!("openMapper_Sans_{tall}.bmp")));
    if oft.is_file() && bmp.is_file() {
        return Ok(());
    }
    std::fs::create_dir_all(&dir)?;
    let f = face();
    let s = f.as_scaled(tall as f32 * 0.98);
    // (every letter of the code page OMSI's western texts are in)
    let letters: Vec<char> = (' '..='~').chain('\u{a1}'..='\u{ff}').filter(|c| *c == ' ' || f.glyph_id(*c).0 != 0).collect();
    const WIDE: u32 = 1024;
    let (mut x, mut row) = (1u32, 0u32);
    let mut spots = Vec::new();
    for c in &letters {
        let w = s.h_advance(f.glyph_id(*c)).ceil().max(4.0) as u32 + 2;
        if x + w + 1 > WIDE {
            (x, row) = (1, row + 1);
        }
        spots.push((*c, x, w, row * (tall + 2)));
        x += w + 2;
    }
    let mut img = image::RgbImage::new(WIDE, ((row + 1) * (tall + 2)).next_power_of_two());
    let mut text = format!("Lettering of openMapper's signs, made from the Inter typeface (SIL Open Font License)\n\n[newfont]\n{name}\nopenMapper_Sans_{tall}.bmp\nopenMapper_Sans_{tall}.bmp\n{tall}\n0\n\n");
    for (c, x, w, y) in spots {
        let _ = write!(text, "[char]\n{c}\n{x}\n{}\n{y}\n\n", x + w);
        let g = f.glyph_id(c).with_scale_and_position(tall as f32 * 0.98, ab_glyph::point(x as f32 + 1.0, y as f32 + s.ascent()));
        if let Some(o) = f.outline_glyph(g) {
            let b = o.px_bounds();
            o.draw(|dx, dy, v| {
                let (px, py) = (b.min.x as i64 + dx as i64, b.min.y as i64 + dy as i64);
                if px >= x as i64 && px < (x + w) as i64 && py >= y as i64 && py < (y + tall) as i64 {
                    let k = (v.clamp(0.0, 1.0) * 255.0) as u8;
                    img.put_pixel(px as u32, py as u32, image::Rgb([k; 3]));
                }
            });
        }
    }
    img.save(&bmp)?;
    std::fs::write(&oft, omsi_cfg::encode_text(&text.replace('\n', "\r\n")))?;
    crate::texts::fonts_changed(content, content);
    Ok(())
}

/// A stop's own turn: what stands straight in its frame.
pub fn straight(y: f64) -> (Vec3, f64) {
    (Mat4::IDENTITY.transform_point3(Vec3::new(0.0, y as f32, 0.0)), 0.0)
}
