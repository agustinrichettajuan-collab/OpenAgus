//! Pictures of surfaces drawn by openMapper itself for what it builds (bridges, tunnels, stops,
//! level crossings): concrete, paving, steel, paint, glass and the like. Each runs on without a
//! seam at its edges, so it can be laid over any length.

use image::{Rgba, RgbaImage};

/// A whole number's own chance, 0..1.
fn dot(x: i32, y: i32, seed: u32) -> f32 {
    let n = (x as u32).wrapping_mul(374_761_393) ^ (y as u32).wrapping_mul(668_265_263) ^ seed.wrapping_mul(2_246_822_519);
    let n = (n ^ (n >> 13)).wrapping_mul(1_274_126_177);
    let n = (n ^ (n >> 16)).wrapping_mul(2_654_435_761);
    ((n >> 8) & 0xffff) as f32 / 65535.0
}

/// Soft noise at (`u`, `v`) of a picture (0..1 each way), `nx` by `ny` blots to it, seamless.
pub fn blots(u: f32, v: f32, nx: i32, ny: i32, seed: u32) -> f32 {
    let (x, y) = (u * nx as f32, v * ny as f32);
    let (i, j) = (x.floor() as i32, y.floor() as i32);
    let s = |t: f32| t * t * t * (t * (t * 6.0 - 15.0) + 10.0);
    let (a, b) = (s(x - x.floor()), s(y - y.floor()));
    let at = |i: i32, j: i32| dot(i.rem_euclid(nx), j.rem_euclid(ny), seed);
    let top = at(i, j) * (1.0 - a) + at(i + 1, j) * a;
    let low = at(i, j + 1) * (1.0 - a) + at(i + 1, j + 1) * a;
    top * (1.0 - b) + low * b
}

/// Noise of many sizes at once (0..1, about 0.5), from `n` blots across, each `octaves` finer.
pub fn cloud(u: f32, v: f32, n: i32, octaves: u32, seed: u32) -> f32 {
    let (mut sum, mut all, mut k, mut n) = (0.0, 0.0, 1.0, n);
    for o in 0..octaves {
        sum += blots(u, v, n, n, seed + o * 17) * k;
        all += k;
        k *= 0.55;
        n *= 2;
    }
    sum / all
}

pub fn mix(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    let t = t.clamp(0.0, 1.0);
    [0, 1, 2].map(|i| a[i] + (b[i] - a[i]) * t)
}

fn shade(c: [f32; 3], k: f32) -> [f32; 3] {
    c.map(|v| v * k)
}

/// A picture `w` by `h` from what is at each place (0..1 across and down): colour and how solid.
pub fn paint(w: u32, h: u32, f: impl Fn(f32, f32) -> ([f32; 3], f32)) -> RgbaImage {
    RgbaImage::from_fn(w, h, |x, y| {
        let (c, a) = f((x as f32 + 0.5) / w as f32, (y as f32 + 0.5) / h as f32);
        let p = |v: f32| (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
        Rgba([p(c[0]), p(c[1]), p(c[2]), p(a)])
    })
}

/// How near `t` (0..1 round) is to a line at `at`, 1 on it and 0 `half` away.
fn near(t: f32, at: f32, half: f32) -> f32 {
    let d = (t - at + 0.5).rem_euclid(1.0) - 0.5;
    (1.0 - d.abs() / half).clamp(0.0, 1.0)
}

/// Cast concrete: grey, blotched, with pores and faint stains.
pub fn concrete_at(u: f32, v: f32, seed: u32) -> [f32; 3] {
    let big = cloud(u, v, 3, 5, seed);
    let fine = cloud(u, v, 40, 3, seed + 90);
    let pore = blots(u, v, 190, 190, seed + 7);
    let warm = blots(u, v, 4, 4, seed + 31);
    let k = 0.60 + (big - 0.5) * 0.34 + (fine - 0.5) * 0.16 - if pore > 0.93 { (pore - 0.93) * 2.4 } else { 0.0 };
    [k * (1.0 + warm * 0.03), k, k * (0.985 - warm * 0.05)]
}

/// Precast paving 40 cm square over 2.4 m: slabs each of its own shade, sanded joints.
pub fn paving(seed: u32) -> RgbaImage {
    const N: f32 = 6.0;
    paint(1024, 1024, |u, v| {
        let (x, y) = (u * N, v * N);
        let (i, j) = (x.floor() as i32, y.floor() as i32);
        let own = dot(i, j, seed) - 0.5;
        let joint = near(x.fract(), 0.0, 0.016).max(near(y.fract(), 0.0, 0.016));
        let bevel = near(x.fract(), 0.022, 0.014).max(near(y.fract(), 0.022, 0.014));
        let mut c = shade(concrete_at(u, v, seed + 3), 1.02 + own * 0.13);
        // (a slab laid the other way shows its grain otherwise)
        let grit = blots(u, v, 260, 260, seed + 5) - 0.5;
        c = c.map(|v| v + grit * 0.06 + bevel * 0.035);
        let dirt = cloud(u, v, 4, 4, seed + 77);
        c = mix(c, [0.36, 0.34, 0.31], (dirt - 0.62) * 0.9);
        (mix(c, [0.27, 0.26, 0.24], (joint * 1.6).min(1.0)), 1.0)
    })
}

/// The yellow strip with studs along a platform's edge, 40 cm of it.
pub fn tactile(seed: u32) -> RgbaImage {
    const N: f32 = 7.0;
    paint(512, 512, |u, v| {
        let (x, y) = ((u * N).fract() - 0.5, (v * N).fract() - 0.5);
        let r = (x * x + y * y).sqrt();
        let worn = cloud(u, v, 5, 4, seed);
        let base = mix([0.86, 0.66, 0.09], [0.62, 0.52, 0.26], (worn - 0.45) * 1.7);
        // (light from the upper left on the studs' rims)
        let rim = if (0.20..0.31).contains(&r) { -(x + y) * 0.75 } else { 0.0 };
        let top = if r < 0.24 { 0.05 } else { 0.0 };
        let foot = if (0.31..0.37).contains(&r) { -0.10 } else { 0.0 };
        let edge = near(u, 0.0, 0.012).max(near(v, 0.0, 0.012));
        let g = (blots(u, v, 170, 170, seed + 2) - 0.5) * 0.07;
        (mix(base.map(|c| c + rim * 0.5 + top + foot + g), [0.3, 0.26, 0.14], edge * 0.8), 1.0)
    })
}

/// Kerb stones a metre long along the picture (down it), fine-grained granite.
pub fn kerbstone(seed: u32) -> RgbaImage {
    paint(256, 512, |u, v| {
        let speck = blots(u, v, 90, 180, seed);
        let big = cloud(u, v, 3, 4, seed + 4);
        let mut k = 0.66 + (big - 0.5) * 0.2 + (speck - 0.5) * 0.2;
        if speck < 0.12 { k -= 0.16 }
        let joint = near(v * 2.0 % 1.0, 0.0, 0.012);
        (mix([k * 1.0, k * 0.985, k * 0.96], [0.26, 0.25, 0.24], joint * 1.5), 1.0)
    })
}

/// Brushed steel, the grain running down the picture.
pub fn steel(seed: u32) -> RgbaImage {
    paint(512, 512, |u, v| {
        let grain = blots(u, v, 230, 3, seed) * 0.6 + blots(u, v, 110, 5, seed + 1) * 0.4;
        let sheen = cloud(u, v, 2, 3, seed + 2);
        let k = 0.58 + (grain - 0.5) * 0.13 + (sheen - 0.5) * 0.2;
        ([k * 0.985, k, k * 1.015], 1.0)
    })
}

/// Paint on metal, white, to be tinted: a little uneven, dust where it gathers.
pub fn coat(seed: u32) -> RgbaImage {
    paint(512, 512, |u, v| {
        let peel = blots(u, v, 210, 210, seed) - 0.5;
        let dust = cloud(u, v, 3, 5, seed + 1);
        let k = 0.90 + peel * 0.035 - ((dust - 0.55).max(0.0)) * 0.42;
        ([k, k * 0.995, k * 0.98], 1.0)
    })
}

/// A seat of slats, warm wood, each 12 cm wide along the picture (down it): 96 cm.
pub fn slats(seed: u32) -> RgbaImage {
    paint(512, 512, |u, v| {
        let y = v * 8.0;
        let (i, t) = (y.floor() as i32, y.fract());
        let own = dot(i, 3, seed);
        let grain = blots(u * 0.999, (v + own * 0.37).fract(), 5, 190, seed + 1) * 0.65 + blots(u, v, 14, 340, seed + 2) * 0.35;
        let k = 0.82 + (own - 0.5) * 0.22 + (grain - 0.5) * 0.42;
        let gap = near(t, 0.0, 0.09);
        (mix(shade([0.56, 0.35, 0.19], k), [0.07, 0.06, 0.05], gap * 1.7), 1.0)
    })
}

/// Safety glass with a pattern of dots at its foot so that people see it: mostly clear.
pub fn glass(seed: u32) -> RgbaImage {
    paint(512, 512, |u, v| {
        let streak = cloud(u, v, 3, 4, seed);
        let shine = near((u + v * 0.6).fract(), 0.3, 0.16) * 0.10 + near((u + v * 0.6).fract(), 0.42, 0.04) * 0.07;
        let frame = near(u, 0.0, 0.022).max(near(v, 0.0, 0.022));
        // (a band of dots at eye height)
        let (dx, dy) = ((u * 26.0).fract() - 0.5, (v * 26.0).fract() - 0.5);
        let dots = (0.40..0.48).contains(&v) && dx * dx + dy * dy < 0.07;
        if frame > 0.0 { return ([0.30, 0.32, 0.33], 0.95) }
        if dots { return ([0.93, 0.95, 0.95], 0.72) }
        ([0.70, 0.79, 0.80], 0.17 + (streak - 0.5) * 0.10 + shine)
    })
}

/// A lit panel under a roof: a white diffuser between dark rails, a metre long.
pub fn diffuser(seed: u32) -> RgbaImage {
    paint(256, 256, |u, v| {
        let rail = near(u, 0.0, 0.05).max(near(v, 0.0, 0.03));
        let g = (blots(u, v, 90, 90, seed) - 0.5) * 0.02;
        let fall = 0.96 - ((u - 0.5).powi(2)) * 0.35;
        (mix([fall + g, fall + g, fall * 0.965 + g], [0.2, 0.21, 0.22], rail * 1.5), 1.0)
    })
}

/// The plan case's sheet: a town of blocks with a line and its stops, no town there is.
pub fn plan_sheet(seed: u32) -> RgbaImage {
    paint(512, 768, |u, v| {
        if !(0.03..0.97).contains(&u) || !(0.02..0.98).contains(&v) { return ([0.16, 0.17, 0.18], 1.0) }
        if v < 0.13 {
            // (a heading: a bar and two rows of writing)
            let row = (0.055..0.075).contains(&v) && u < 0.62 && u > 0.08 || (0.09..0.102).contains(&v) && u < 0.46 && u > 0.08;
            return (if row && blots(u, v, 60, 40, seed) > 0.3 { [0.96, 0.96, 0.94] } else { [0.13, 0.22, 0.34] }, 1.0);
        }
        let (x, y) = (u * 9.0 + v * 1.1, v * 12.0 - u * 0.8);
        let block = [dot(x.floor() as i32, y.floor() as i32, seed), dot(y.floor() as i32, x.floor() as i32, seed + 1)];
        let street = near(x.fract(), 0.0, 0.09).max(near(y.fract(), 0.0, 0.09)) > 0.2;
        let mut c = if street { [0.99, 0.985, 0.97] } else if block[0] > 0.86 { [0.70, 0.82, 0.62] } else { shade([0.90, 0.875, 0.83], 0.97 + block[1] * 0.05) };
        let way = 0.22 + v * 0.5 + (v * 9.0).sin() * 0.05;
        if (u - way).abs() < 0.013 { c = [0.80, 0.14, 0.12] }
        let k = (v * 14.0).round() / 14.0;
        let at = 0.22 + k * 0.5 + (k * 9.0).sin() * 0.05;
        let d = ((u - at) * 0.667).hypot(v - k);
        if d < 0.014 { c = if d < 0.008 { [1.0; 3] } else { [0.12, 0.12, 0.13] } }
        (c, 1.0)
    })
}

/// Written once into `dir` under its name, whatever is there of the same name left alone.
pub fn keep(dir: &std::path::Path, name: &str, make: impl FnOnce() -> RgbaImage) -> anyhow::Result<()> {
    std::fs::create_dir_all(dir)?;
    let path = dir.join(name);
    if !path.is_file() {
        make().save(&path)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A named picture, and whether it has to go on both across and down.
    type Pictured = (&'static str, RgbaImage, bool);

    /// `BRIDGE_OUT=dir`: the pictures written there. Each goes on at its edges.
    #[test]
    fn the_surfaces_have_no_seam() {
        let all: Vec<Pictured> = vec![("paving", paving(1), true), ("tactile", tactile(1), true), ("kerb", kerbstone(1), true), ("steel", steel(1), true), ("coat", coat(1), true), ("slats", slats(1), true), ("glass", glass(1), false), ("diffuser", diffuser(1), false), ("plan", plan_sheet(1), false), ("concrete", paint(512, 512, |u, v| (concrete_at(u, v, 1), 1.0)), true)];
        for (name, img, tiles) in all {
            if let Ok(out) = std::env::var("BRIDGE_OUT") {
                let _ = std::fs::create_dir_all(format!("{out}/surfaces"));
                img.save(format!("{out}/surfaces/{name}.png")).unwrap();
            }
            if !tiles { continue }
            let (w, h) = img.dimensions();
            let step = |a: u32, b: u32, down: bool| -> f64 { let n = if down { w } else { h }; (0..n).map(|i| { let p = |k: u32| if down { img.get_pixel(i, k) } else { img.get_pixel(k, i) }; (0..3).map(|c| (p(a)[c] as f64 - p(b)[c] as f64).abs()).sum::<f64>() }).sum::<f64>() / n as f64 };
            for down in [false, true] {
                let n = if down { h } else { w };
                let inside = (0..n - 1).map(|k| step(k, k + 1, down)).fold(0.0, f64::max);
                assert!(step(n - 1, 0, down) <= inside + 1.0, "{name} has a seam ({down})");
            }
        }
    }
}
