//! Pictures of surfaces drawn by openMapper itself for what it builds (bridges, tunnels, stops,
//! level crossings): concrete, paving, steel, paint, glass and the like. Each runs on without a
//! seam at its edges, so it can be laid over any length.

use image::{Rgba, RgbaImage};

pub mod works;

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

/// An old wooden post, a metre of it, once round: grey-brown grain with cracks along it.
pub fn pole_wood(seed: u32) -> RgbaImage {
    paint(256, 512, |u, v| {
        let grain = blots(u, v, 60, 5, seed) * 0.6 + blots(u, v, 120, 9, seed + 1) * 0.4;
        let big = cloud(u, v, 3, 4, seed + 2);
        let k = 0.86 + (grain - 0.5) * 0.42 + (big - 0.5) * 0.24;
        let crack = blots(u, v, 34, 2, seed + 3);
        (mix(shade([0.42, 0.33, 0.25], k), [0.12, 0.09, 0.07], ((crack - 0.86) * 7.0).max(0.0)), 1.0)
    })
}

/// A post of cast concrete, a metre of it, once round: the mould's two seams and stains
/// running down.
pub fn pole_concrete(seed: u32) -> RgbaImage {
    paint(256, 512, |u, v| {
        let run = blots(u, v, 26, 2, seed + 5);
        let seam = near(u * 2.0, 0.25, 0.02);
        (shade(concrete_at(u, v, seed), 1.08 - (run - 0.55).max(0.0) * 0.35 - seam * 0.18), 1.0)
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

/// Black expanded metal: strands round openings longer than high, 90 cm of it.
pub fn mesh(seed: u32) -> RgbaImage {
    paint(512, 512, |u, v| {
        let (x, y) = (u * 6.0, v * 12.0);
        // (each strand a flat wave, the next one half a turn on)
        let strand = |k: f32| {
            let turn = if k.rem_euclid(2.0) < 1.0 { 1.0f32 } else { -1.0 };
            (y - k - 0.42 * turn * (x * std::f32::consts::TAU).cos()).abs()
        };
        let d = strand(y.floor() - 1.0).min(strand(y.floor())).min(strand(y.floor() + 1.0)).min(strand(y.floor() + 2.0));
        let g = 0.10 + (blots(u, v, 90, 90, seed) - 0.5) * 0.05;
        // (its colour goes on under the holes, so that no light rim shows)
        ([g, g * 0.95, g * 0.9], if d < 0.15 { 1.0 } else { 0.0 })
    })
}

/// Glass with a film on it: ripples of two depths of a colour over a light ground, half clear.
pub fn film(seed: u32, light: [f32; 3], deep: [f32; 3]) -> RgbaImage {
    paint(512, 512, |u, v| {
        let y = v * 10.0 + 0.30 * (u * 3.0 * std::f32::consts::TAU).sin() * (v * 2.0 * std::f32::consts::TAU).cos();
        let (i, t) = (y.floor().rem_euclid(10.0) as i32, y.rem_euclid(1.0));
        let thick = 0.36 + 0.20 * (u * 3.0 * std::f32::consts::TAU + i as f32 * 2.1).sin();
        let on = ((thick - (t - 0.5).abs() * 2.0) * 9.0).clamp(0.0, 1.0);
        let own = [0.55, 0.95, 0.75][i.rem_euclid(3) as usize];
        let g = (cloud(u, v, 3, 4, seed) - 0.5) * 0.08;
        (mix(light, deep, on * own).map(|c| c + g), 0.50 + on * own * 0.32)
    })
}

/// Yellow rubber with bolts along it, a metre of it.
pub fn bumper(seed: u32) -> RgbaImage {
    paint(512, 512, |u, v| {
        let worn = cloud(u, v, 4, 5, seed);
        let c = mix([0.95, 0.74, 0.06], [0.45, 0.38, 0.20], (worn - 0.56) * 2.2);
        let (x, y) = ((v * 5.0).fract() - 0.5, (u * 5.0).fract() - 0.5);
        let r = (x * x + y * y).sqrt();
        let bolt: f32 = if r < 0.10 { 0.55 } else if r < 0.14 { -0.25 } else { 0.0 };
        (mix(c, if bolt > 0.0 { [0.86, 0.86, 0.84] } else { [0.35, 0.27, 0.08] }, bolt.abs() * 1.6), 1.0)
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

/// The name of a picture in a colour (`om_coat.png` in dark grey: `om_coat_2b2e33.png`).
fn dyed_name(picture: &str, rgb: [f32; 3]) -> String {
    let c = rgb.map(|c| (c.clamp(0.0, 1.0) * 255.0).round() as u8);
    let (stem, end) = picture.rsplit_once('.').unwrap_or((picture, "png"));
    format!("{stem}_{:02x}{:02x}{:02x}.{end}", c[0], c[1], c[2])
}

/// Neither the game nor the editor colours a picture by its material: a material that has both
/// takes a picture in that colour instead. What pictures that needs: (from, to, the colour).
pub fn dye(materials: &mut [openmapper_mesh::Material]) -> Vec<(String, String, [f32; 3])> {
    let mut out: Vec<(String, String, [f32; 3])> = Vec::new();
    for m in materials {
        let rgb = [m.color[0], m.color[1], m.color[2]];
        let Some(t) = m.texture.clone().filter(|_| rgb.iter().any(|c| (c - 1.0).abs() > 0.002)) else { continue };
        let name = dyed_name(&t, rgb);
        m.texture = Some(name.clone());
        m.color = [1.0, 1.0, 1.0, m.color[3]];
        if !out.iter().any(|o| o.1 == name) { out.push((t, name, rgb)) }
    }
    out
}

/// Those pictures, made from the plain ones beside them.
pub fn keep_dyed(dir: &std::path::Path, wanted: &[(String, String, [f32; 3])]) -> anyhow::Result<()> {
    for (from, to, rgb) in wanted {
        let path = dir.join(to);
        if path.is_file() { continue }
        let mut img = image::open(dir.join(from))?.to_rgba8();
        for p in img.pixels_mut() { for i in 0..3 { p.0[i] = (p.0[i] as f32 * rgb[i] + 0.5) as u8 } }
        img.save(&path)?;
    }
    Ok(())
}

/// The stops and posts built before their colours were in their pictures (0.6.3 to 0.6.9):
/// given such pictures, their files otherwise as they are. How many.
pub fn mend_colours(content: &std::path::Path) -> usize {
    let mut n = 0;
    for folder in [crate::stop_model::FOLDER, crate::pole_model::FOLDER] {
        let dir = omsi_cfg::resolve_path(content, folder);
        for e in std::fs::read_dir(&dir).into_iter().flatten().flatten() {
            let name = e.file_name().to_string_lossy().to_string();
            let Some(stem) = name.strip_suffix(crate::editable::SUFFIX) else { continue };
            let one = || -> anyhow::Result<bool> {
                let mut src: crate::editable::Source = serde_json::from_slice(&std::fs::read(e.path())?)?;
                let wanted = dye(&mut src.model.materials);
                if wanted.is_empty() { return Ok(false) }
                keep_dyed(&dir.join("texture"), &wanted)?;
                for f in std::fs::read_dir(dir.join("model"))?.flatten() {
                    let file = f.file_name().to_string_lossy().to_lowercase();
                    if !file.starts_with(&stem.to_lowercase()) || !file.ends_with(".x") { continue }
                    let text = std::fs::read_to_string(f.path())?;
                    // (each mesh names its own picture; one material's part has one colour)
                    let new = wanted.iter().fold(text.clone(), |t, (from, to, _)| t.replace(&format!("\"{from}\""), &format!("\"{to}\"")));
                    if new != text { std::fs::write(f.path(), new)? }
                }
                // (and what the object's own file says of a picture: how it glows, that it is glass)
                let sco = dir.join(format!("{stem}.sco"));
                let text = omsi_cfg::vfs::read_text(&sco)?;
                // (names were written in the lettering's own white: in their colour now)
                let head: Vec<usize> = text.lines().enumerate().filter(|l| l.1.trim().eq_ignore_ascii_case("[texttexture]")).map(|l| l.0 + 5).collect();
                let new: Vec<&str> = text.lines().map(|l| wanted.iter().find(|w| w.0.eq_ignore_ascii_case(l.trim())).map_or(l, |w| w.1.as_str())).enumerate().map(|(i, l)| if head.contains(&i) && l.trim() == "1" { "0" } else { l }).collect();
                std::fs::write(&sco, omsi_cfg::encode_text(&(new.join("\r\n") + "\r\n")))?;
                std::fs::write(e.path(), serde_json::to_vec_pretty(&src)?)?;
                Ok(true)
            };
            match one() {
                Ok(true) => n += 1,
                Ok(false) => {}
                Err(e) => log::warn!("{name}: {e}"),
            }
        }
    }
    n
}

/// The pictures openMapper 0.6.4 and those before it wrote, by their names: how large, and the
/// mean colour of each of their sixteenths.
#[rustfmt::skip]
const FORMER: &[(&str, (u32, u32), [u8; 64])] = &[
    ("om_bridge_concrete.png", (512, 512), [156, 154, 148, 255, 159, 157, 151, 255, 157, 155, 149, 255, 157, 154, 149, 255, 157, 155, 150, 255, 158, 155, 150, 255, 157, 155, 149, 255, 158, 156, 150, 255, 160, 157, 152, 255, 159, 157, 151, 255, 158, 156, 150, 255, 162, 160, 154, 255, 160, 157, 152, 255, 159, 156, 151, 255, 158, 156, 151, 255, 160, 158, 152, 255]),
    ("om_bridge_steel.png", (512, 512), [83, 102, 93, 255, 83, 103, 96, 255, 85, 105, 98, 255, 84, 105, 97, 255, 86, 106, 98, 255, 83, 103, 95, 255, 83, 104, 96, 255, 85, 106, 98, 255, 86, 105, 97, 255, 83, 104, 96, 255, 81, 101, 93, 255, 86, 106, 98, 255, 83, 103, 96, 255, 82, 103, 95, 255, 84, 104, 96, 255, 82, 102, 95, 255]),
    ("om_bridge_plate.png", (512, 512), [83, 102, 94, 255, 83, 103, 96, 255, 85, 105, 98, 255, 84, 105, 97, 255, 86, 106, 98, 255, 83, 103, 95, 255, 83, 104, 96, 255, 85, 106, 98, 255, 86, 105, 97, 255, 83, 104, 96, 255, 81, 101, 93, 255, 87, 107, 98, 255, 83, 103, 96, 255, 82, 103, 95, 255, 84, 104, 96, 255, 82, 102, 95, 255]),
    ("om_bridge_rail.png", (256, 512), [87, 101, 96, 81, 86, 100, 95, 72, 86, 100, 95, 72, 88, 102, 97, 112, 88, 103, 98, 55, 87, 102, 96, 48, 87, 101, 96, 48, 89, 104, 99, 93, 88, 103, 98, 55, 87, 102, 96, 48, 87, 101, 96, 48, 89, 104, 99, 93, 88, 103, 98, 55, 87, 101, 96, 48, 87, 102, 96, 48, 89, 104, 99, 93]),
    ("om_bridge_handrail.png", (128, 512), [123, 127, 127, 42, 137, 141, 141, 135, 126, 130, 130, 82, 140, 144, 144, 175, 123, 127, 127, 0, 137, 141, 141, 112, 126, 130, 130, 48, 140, 144, 144, 159, 123, 127, 127, 0, 137, 141, 141, 112, 126, 130, 130, 48, 140, 144, 144, 159, 123, 127, 127, 0, 137, 141, 141, 112, 126, 130, 130, 48, 140, 144, 144, 159]),
    ("om_bridge_lattice.png", (512, 512), [71, 88, 82, 124, 65, 81, 75, 40, 67, 83, 77, 40, 73, 91, 84, 123, 65, 80, 75, 4, 68, 85, 78, 91, 69, 85, 79, 91, 64, 80, 74, 5, 64, 80, 74, 4, 69, 86, 79, 91, 66, 82, 76, 92, 65, 81, 75, 4, 71, 89, 82, 122, 65, 80, 75, 39, 66, 82, 76, 38, 70, 88, 81, 122]),
    ("om_bridge_brick.png", (512, 512), [136, 85, 69, 255, 140, 88, 72, 255, 142, 89, 72, 255, 142, 88, 71, 255, 144, 90, 73, 255, 140, 88, 72, 255, 132, 84, 69, 255, 148, 93, 75, 255, 151, 97, 79, 255, 145, 92, 75, 255, 146, 92, 74, 255, 144, 91, 75, 255, 145, 93, 76, 255, 158, 100, 81, 255, 144, 90, 72, 255, 145, 91, 74, 255]),
    ("om_bridge_brick_wall.png", (512, 512), [141, 87, 70, 255, 140, 87, 71, 255, 141, 88, 71, 255, 140, 86, 69, 255, 146, 90, 72, 255, 142, 89, 72, 255, 142, 89, 72, 255, 145, 90, 72, 255, 146, 93, 76, 255, 146, 92, 75, 255, 144, 90, 73, 255, 146, 92, 75, 255, 145, 92, 75, 255, 147, 93, 75, 255, 142, 88, 71, 255, 147, 92, 75, 255]),
    ("om_bridge_tiles.png", (512, 512), [99, 99, 96, 255, 183, 181, 172, 255, 156, 160, 157, 255, 143, 142, 137, 255, 100, 100, 97, 255, 181, 179, 170, 255, 156, 160, 157, 255, 145, 143, 139, 255, 104, 104, 101, 255, 183, 181, 172, 255, 158, 162, 158, 255, 150, 149, 144, 255, 104, 104, 101, 255, 182, 180, 171, 255, 157, 161, 158, 255, 147, 146, 141, 255]),
    ("om_bridge_ceiling.png", (512, 512), [97, 95, 91, 255, 100, 98, 94, 255, 98, 96, 92, 255, 97, 95, 91, 255, 99, 97, 93, 255, 99, 97, 93, 255, 99, 97, 93, 255, 99, 97, 93, 255, 102, 100, 96, 255, 101, 99, 95, 255, 100, 98, 94, 255, 104, 102, 98, 255, 102, 100, 96, 255, 100, 98, 94, 255, 100, 98, 94, 255, 101, 99, 95, 255]),
    ("om_bridge_lamp.png", (32, 32), [173, 170, 157, 255, 204, 198, 179, 255, 204, 198, 179, 255, 173, 170, 157, 255, 204, 198, 179, 255, 255, 244, 214, 255, 255, 244, 214, 255, 204, 198, 179, 255, 204, 198, 179, 255, 255, 244, 214, 255, 255, 244, 214, 255, 204, 198, 179, 255, 173, 170, 157, 255, 204, 198, 179, 255, 204, 198, 179, 255, 173, 170, 157, 255]),
    ("om_signals.png", (1024, 512), [41, 23, 13, 255, 105, 38, 26, 255, 113, 166, 67, 255, 16, 16, 16, 255, 34, 20, 11, 255, 14, 25, 20, 255, 26, 14, 14, 255, 24, 25, 26, 255, 115, 85, 14, 255, 119, 124, 127, 255, 143, 144, 143, 255, 13, 13, 14, 255, 16, 16, 17, 255, 16, 16, 17, 255, 16, 16, 17, 255, 16, 16, 17, 255]),
    ("om_level_crossing.png", (512, 256), [127, 22, 16, 255, 87, 90, 93, 255, 187, 157, 152, 255, 89, 91, 91, 255, 212, 126, 123, 255, 212, 126, 123, 255, 212, 126, 123, 255, 212, 126, 123, 255, 76, 76, 76, 255, 76, 76, 76, 255, 76, 76, 76, 255, 76, 76, 76, 255, 76, 76, 76, 255, 76, 76, 76, 255, 76, 76, 76, 255, 76, 76, 76, 255]),
    ("om_level_panel.png", (512, 256), [117, 115, 111, 255, 174, 172, 168, 255, 25, 24, 23, 255, 219, 219, 214, 255, 118, 116, 112, 255, 174, 172, 169, 255, 25, 24, 22, 255, 219, 219, 214, 255, 117, 115, 111, 255, 174, 172, 169, 255, 25, 24, 22, 255, 219, 219, 214, 255, 117, 116, 111, 255, 174, 172, 169, 255, 25, 24, 22, 255, 219, 219, 214, 255]),
];

/// Whether the picture is as a former openMapper wrote it: nobody has painted on it since.
fn is_former(path: &std::path::Path, name: &str) -> bool {
    let Some((_, size, cells)) = FORMER.iter().find(|f| f.0.eq_ignore_ascii_case(name)) else { return false };
    if image::image_dimensions(path).ok() != Some(*size) {
        return false;
    }
    let Ok(img) = image::open(path).map(|i| i.to_rgba8()) else { return false };
    let (w, h) = (size.0 / 4, size.1 / 4);
    (0..16usize).all(|n| {
        let (cx, cy) = (n as u32 % 4, n as u32 / 4);
        let mut sum = [0u64; 4];
        for y in 0..h {
            for x in 0..w {
                let p = img.get_pixel(cx * w + x, cy * h + y).0;
                for k in 0..4 { sum[k] += p[k] as u64 }
            }
        }
        (0..4).all(|k| (sum[k] as f64 / (w * h) as f64 - cells[n * 4 + k] as f64).abs() < 1.6)
    })
}

/// The picture `name` in `dir`: made where it is not there, and in the place of the one a former
/// version made. One somebody painted is left alone.
pub fn renew(dir: &std::path::Path, name: &str, make: impl FnOnce() -> RgbaImage) -> anyhow::Result<()> {
    std::fs::create_dir_all(dir)?;
    let path = dir.join(name);
    if !path.is_file() || is_former(&path, name) {
        make().save(&path)?;
    }
    Ok(())
}

/// The former pictures of what is built already, under a content folder, made anew. How many.
pub fn renew_all(content: &std::path::Path) -> usize {
    let mut n = 0;
    let mut open: Vec<(std::path::PathBuf, u8)> = ["Splines", "Sceneryobjects"].iter().map(|f| (omsi_cfg::resolve_path(content, &format!("{f}\\openMapper")), 0)).collect();
    // (the same picture is made once)
    let mut made: std::collections::HashMap<&str, RgbaImage> = Default::default();
    while let Some((dir, deep)) = open.pop() {
        for e in std::fs::read_dir(&dir).into_iter().flatten().flatten() {
            let p = e.path();
            if p.is_dir() {
                if deep < 3 { open.push((p, deep + 1)) }
                continue;
            }
            let name = e.file_name().to_string_lossy().to_lowercase();
            let Some(f) = FORMER.iter().find(|f| f.0 == name) else { continue };
            if !is_former(&p, &name) {
                continue;
            }
            let img = made.entry(f.0).or_insert_with(|| picture(f.0));
            match img.save(&p) {
                Ok(()) => n += 1,
                Err(e) => log::warn!("{}: {e}", p.display()),
            }
        }
    }
    n
}

/// One of the works' pictures by its file's name.
pub fn picture(name: &str) -> RgbaImage {
    // (the tests build hundreds of bridges, each in a folder of its own: drawn once for all)
    #[cfg(test)]
    {
        static DRAWN: std::sync::Mutex<Vec<(String, RgbaImage)>> = std::sync::Mutex::new(Vec::new());
        let mut d = DRAWN.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(p) = d.iter().find(|p| p.0 == name) {
            return p.1.clone();
        }
        let p = draw(name);
        d.push((name.to_string(), p.clone()));
        p
    }
    #[cfg(not(test))]
    draw(name)
}

fn draw(name: &str) -> RgbaImage {
    match name {
        "om_signals.png" => crate::signal_kit::atlas(),
        "om_level_crossing.png" => works::barrier_sheet(),
        "om_level_panel.png" => works::panels(),
        "om_bridge_steel.png" => works::girder(true),
        "om_bridge_plate.png" => works::girder(false),
        "om_bridge_rail.png" => works::railing(),
        "om_bridge_handrail.png" => works::handrail(),
        "om_bridge_lattice.png" => works::lattice(),
        "om_bridge_brick.png" => works::bricks(true),
        "om_bridge_brick_wall.png" => works::bricks(false),
        "om_bridge_tiles.png" => works::wall_tiles(crate::bridge::CEILING as f32 + 0.3),
        "om_bridge_ceiling.png" => works::vault(),
        "om_bridge_lamp.png" => works::lamp_glass(),
        _ => works::cast(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A named picture, and whether it has to go on both across and down.
    type Pictured = (&'static str, RgbaImage, bool);

    /// A former picture gives way to the new one, one somebody painted stays.
    #[test]
    fn former_pictures_are_made_anew() {
        let d = std::env::temp_dir().join(format!("om-renew-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let dir = d.join("Splines").join("openMapper").join("texture");
        std::fs::create_dir_all(&dir).unwrap();
        let (name, (w, h), cells) = FORMER[0];
        // (one of the same size and colours, as the old one was)
        let old = |k: i32| RgbaImage::from_fn(w, h, |x, y| { let n = ((y / (h / 4)) * 4 + x / (w / 4)) as usize * 4; Rgba([0, 1, 2, 3].map(|i| (cells[n + i] as i32 + if i < 3 { k } else { 0 }) as u8)) });
        old(0).save(dir.join(name)).unwrap();
        assert_eq!(renew_all(&d), 1);
        assert_eq!(image::image_dimensions(dir.join(name)).unwrap(), (1024, 1024));
        assert_eq!(renew_all(&d), 0);
        old(9).save(dir.join(name)).unwrap();
        assert_eq!(renew_all(&d), 0, "painted by hand");
        renew(&dir, name, || panic!("left alone")).unwrap();
        for f in FORMER { assert_ne!(picture(f.0).dimensions(), f.1, "{} is told from the former one by its size", f.0) }
        let _ = std::fs::remove_dir_all(d);
    }

    /// `BRIDGE_OUT=dir`: the pictures written there. Each goes on at its edges.
    #[test]
    fn the_surfaces_have_no_seam() {
        let all: Vec<Pictured> = vec![("paving", paving(1), true), ("tactile", tactile(1), true), ("kerb", kerbstone(1), true), ("steel", steel(1), true), ("coat", coat(1), true), ("slats", slats(1), true), ("glass", glass(1), false), ("diffuser", diffuser(1), false), ("plan", plan_sheet(1), false), ("concrete", paint(512, 512, |u, v| (concrete_at(u, v, 1), 1.0)), true), ("cast", works::cast(), true), ("girder", works::girder(true), true), ("plate", works::girder(false), true), ("brick", works::bricks(true), true), ("brick_wall", works::bricks(false), true), ("vault", works::vault(), true), ("tiles", picture("om_bridge_tiles.png"), false), ("lattice", works::lattice(), false), ("railing", works::railing(), false), ("handrail", works::handrail(), false), ("lamp", works::lamp_glass(), false), ("panels", works::panels(), false), ("barriers", works::barrier_sheet(), false), ("signals", crate::signal_kit::atlas(), false)];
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
