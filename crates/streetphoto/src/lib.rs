//! The streets' pictures made from photographs of real surfaces.
//!
//! A roadway's picture is composed for its own width and a length of road: the photographs are
//! laid at their real size, two samples of each blended so that no crack or stain is seen to
//! repeat, and over them what a street in use has: the lanes' wheel tracks, the trenches dug
//! across it and filled again, slabs with their tarred joints, the dust along the kerbs. The
//! painted lines wear off where the wheels run and where the stone stands out of the asphalt.
//! A footway's picture holds the paving at its real size for its width, the kerb, and the
//! concrete gutter. Every picture runs on into itself along the road.

use std::sync::OnceLock;

pub use image::{Rgb, RgbImage};

mod road;
mod walk;

pub use road::{plain, roadway, Lane, Paint, Roadway};
pub use walk::{cement_square, footway, verge, weathered, Footway, WALK_LEN};

/// What a roadway is made of.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Road {
    /// Asphalt laid some years ago.
    Asphalt,
    /// Old asphalt: grey, cracked, dug up and patched.
    AsphaltOld,
    /// Concrete slabs, their joints sealed with tar.
    Concrete,
    /// Granite cobbles.
    Sett,
    /// Earth.
    Dirt,
}

impl Road {
    pub const ALL: [Road; 5] = [Road::Asphalt, Road::AsphaltOld, Road::Concrete, Road::Sett, Road::Dirt];

    /// A short name for files.
    pub fn code(self) -> &'static str {
        match self {
            Road::Asphalt => "asfalto",
            Road::AsphaltOld => "asfalto_viejo",
            Road::Concrete => "hormigon",
            Road::Sett => "adoquin",
            Road::Dirt => "tierra",
        }
    }
}

/// What a footway is paved with.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Walk {
    /// Every house its own: tiles, cement, slabs, one lot after another.
    Mixed,
    /// Ribbed cement tiles.
    Tiles,
    /// Smooth cement.
    Cement,
    /// Large slabs.
    Slabs,
    /// Granite cobbles.
    Sett,
    /// Trodden earth and grass.
    Dirt,
}

impl Walk {
    pub fn code(self) -> &'static str {
        match self {
            Walk::Mixed => "mixta",
            Walk::Tiles => "baldosa",
            Walk::Cement => "cemento",
            Walk::Slabs => "losetas",
            Walk::Sett => "adoquin",
            Walk::Dirt => "tierra",
        }
    }
}

type C = [f32; 3];

/// A photograph of a surface that runs on into itself every way.
struct Photo {
    w: usize,
    h: usize,
    px: Vec<C>,
    /// Metres across.
    size: f32,
    mean: C,
}

impl Photo {
    fn read(bytes: &[u8], size: f32) -> Photo {
        let img = image::load_from_memory(bytes).expect("a photograph of the program's own").to_rgb8();
        let (w, h) = (img.width() as usize, img.height() as usize);
        let px: Vec<C> = img.pixels().map(|p| [p.0[0] as f32, p.0[1] as f32, p.0[2] as f32]).collect();
        let mut mean = [0.0f64; 3];
        for p in &px {
            for c in 0..3 {
                mean[c] += p[c] as f64;
            }
        }
        let n = px.len() as f64;
        Photo { w, h, px, size, mean: mean.map(|v| (v / n) as f32) }
    }

    /// The colour at (u, v) in pictures, between its pixels.
    fn at(&self, u: f32, v: f32) -> C {
        let (x, y) = (u.rem_euclid(1.0) * self.w as f32, v.rem_euclid(1.0) * self.h as f32);
        let (x0, y0) = (x as usize, y as usize);
        let (fx, fy) = (x - x0 as f32, y - y0 as f32);
        let p = |i: usize, j: usize| self.px[(j % self.h) * self.w + i % self.w];
        let (a, b, c, d) = (p(x0, y0), p(x0 + 1, y0), p(x0, y0 + 1), p(x0 + 1, y0 + 1));
        let mut o = [0.0; 3];
        for k in 0..3 {
            o[k] = (a[k] * (1.0 - fx) + b[k] * fx) * (1.0 - fy) + (c[k] * (1.0 - fx) + d[k] * fx) * fy;
        }
        o
    }

    /// The colour at a place (m), relative to the photograph's mean, over a length `len` that
    /// it fills a whole number of times.
    fn rel(&self, x: f32, y: f32, len: f32, shift: (f32, f32)) -> C {
        let n = (len / self.size).round().max(1.0);
        let c = self.at(x / self.size + shift.0, y / len * n + shift.1);
        [c[0] / self.mean[0], c[1] / self.mean[1], c[2] / self.mean[2]]
    }
}

macro_rules! photo {
    ($name:ident, $file:literal, $size:expr) => {
        fn $name() -> &'static Photo {
            static P: OnceLock<Photo> = OnceLock::new();
            P.get_or_init(|| Photo::read(include_bytes!(concat!("../fotos/", $file)), $size))
        }
    };
}

photo!(asphalt_cracked, "asfalto_grietas.jpg", 3.0);
photo!(asphalt_above, "asfalto_desde_arriba.jpg", 30.0);
photo!(asphalt_smooth, "asfalto_liso.jpg", 2.08);
photo!(concrete_used, "hormigon_usado.jpg", 2.5);
photo!(concrete_broken, "hormigon_roto.jpg", 2.6);
photo!(cobbles, "adoquin.jpg", 2.5);
photo!(earth, "tierra.jpg", 2.07);
photo!(grass, "pasto.jpg", 2.51);
photo!(tiles, "baldosa.jpg", 2.4);
photo!(slabs, "losetas.jpg", 2.4);
photo!(granite, "granitica.jpg", 2.4);
photo!(cement, "cemento.jpg", 3.0);

/// `rel` with its colour drained to `keep` (0: grey), its contrast made `gain` times, as a
/// colour about `to`.
fn tone(rel: C, keep: f32, gain: f32, to: C) -> C {
    let g = (rel[0] + rel[1] + rel[2]) / 3.0;
    let mut o = [0.0; 3];
    for k in 0..3 {
        let v = g + (rel[k] - g) * keep;
        o[k] = to[k] * (1.0 + (v - 1.0) * gain).max(0.0);
    }
    o
}

fn mix(a: C, b: C, t: f32) -> C {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t]
}

fn scale(a: C, k: f32) -> C {
    [a[0] * k, a[1] * k, a[2] * k]
}

fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Smooth noise from 0 to 1 that repeats along y every `ny` cells.
#[derive(Clone, Copy)]
struct Noise(u32);

impl Noise {
    fn cell(&self, x: i32, y: i32) -> f32 {
        let mut h = self.0 ^ (x as u32).wrapping_mul(0x9E37_79B1) ^ (y as u32).wrapping_mul(0x85EB_CA77);
        h ^= h >> 15;
        h = h.wrapping_mul(0x2C1B_3C6D);
        h ^= h >> 12;
        h = h.wrapping_mul(0x297A_2D39);
        h ^= h >> 15;
        h as f32 / u32::MAX as f32
    }

    /// At `x`, `y` metres, cells about `cell` metres large, over a length `len`.
    fn at(&self, x: f32, y: f32, cell: f32, len: f32) -> f32 {
        let ny = (len / cell).round().max(1.0);
        let (x, y) = (x / cell, y / len * ny);
        let (x0, y0) = (x.floor(), y.floor());
        let (fx, fy) = (smooth(0.0, 1.0, x - x0), smooth(0.0, 1.0, y - y0));
        let (i, n) = (x0 as i32, ny as i32);
        let (j0, j1) = ((y0 as i32).rem_euclid(n), (y0 as i32 + 1).rem_euclid(n));
        let top = self.cell(i, j0) * (1.0 - fx) + self.cell(i + 1, j0) * fx;
        let bot = self.cell(i, j1) * (1.0 - fx) + self.cell(i + 1, j1) * fx;
        top * (1.0 - fy) + bot * fy
    }

    /// Three sizes of it together.
    fn rough(&self, x: f32, y: f32, cell: f32, len: f32) -> f32 {
        let n = |k: u32| Noise(self.0.wrapping_add(k.wrapping_mul(0x51_7CC1)));
        n(1).at(x, y, cell, len) * 0.55 + n(2).at(x, y, cell / 2.3, len) * 0.3 + n(3).at(x, y, cell / 5.1, len) * 0.15
    }
}

/// Numbers drawn one after another from a seed.
struct Dice(u64);

impl Dice {
    fn new(seed: u32, what: u32) -> Dice {
        Dice(((seed as u64) << 32 | what as u64) ^ 0x9E37_79B9_7F4A_7C15)
    }
    fn next(&mut self) -> f32 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        ((z ^ (z >> 31)) >> 40) as f32 / (1u64 << 24) as f32
    }
    fn within(&mut self, a: f32, b: f32) -> f32 {
        a + (b - a) * self.next()
    }
}

/// How far `y` lies from `at` along a length that runs on into itself.
fn away(y: f32, at: f32, len: f32) -> f32 {
    let d = (y - at).rem_euclid(len);
    if d > len * 0.5 { d - len } else { d }
}

fn pixel(c: C) -> Rgb<u8> {
    Rgb(c.map(|v| v.round().clamp(0.0, 255.0) as u8))
}

/// A picture drawn a band of rows on each core.
fn draw(w: u32, h: u32, at: impl Fn(u32, u32) -> Rgb<u8> + Sync) -> RgbImage {
    let n = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(2).clamp(1, 16);
    let mut buf = vec![0u8; (w * h * 3) as usize];
    let rows = (h as usize).div_ceil(n).max(1);
    std::thread::scope(|s| {
        for (k, band) in buf.chunks_mut(rows * w as usize * 3).enumerate() {
            let at = &at;
            s.spawn(move || {
                for (i, p) in band.chunks_mut(3).enumerate() {
                    p.copy_from_slice(&at(i as u32 % w, (k * rows) as u32 + i as u32 / w).0);
                }
            });
        }
    });
    RgbImage::from_raw(w, h, buf).expect("as large as it was made")
}
