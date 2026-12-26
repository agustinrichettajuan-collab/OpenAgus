//! The stops of the ordinary streets of Buenos Aires province, after photographs: the "Parada
//! segura" (a black frame under a roof with coloured bands, a panel at one end, pierced sheet
//! at the back, a column with an emergency button) and the plain one of corrugated sheet on two
//! painted pipes with a plank to sit on.

use ab_glyph::{Font as _, ScaleFont as _};

use super::*;

/// Its own pictures' colours: the pin's yellow and the black of the frame.
const LIME: [f32; 3] = [0.80, 0.86, 0.16];
const BLACK: [f32; 3] = [0.055, 0.055, 0.06];

impl Look {
    /// The "Parada segura": 4.5 m long, 1.8 m deep.
    pub(super) fn safe(&self, b: &mut Build, lights: &mut Vec<Light>, places: &mut Vec<[f64; 5]>) {
        let z = self.walk as f32;
        let (y0, y1, x0, x1) = (-2.25f32, 2.25f32, 0.55f32, 2.35f32);
        let (low, top) = (z + 2.42, z + 2.76);
        // the roof: white underneath, black behind and at its ends, the coloured band to the road
        b.block(DARK, Vec3::new(x0 + 0.03, y0, low + 0.02), Vec3::new(x1, y1, top), 1.0);
        b.quad(CREAM, [Vec3::new(x0 + 0.03, y0 + 0.06, low + 0.012), Vec3::new(x1 - 0.05, y0 + 0.06, low + 0.012), Vec3::new(x1 - 0.05, y1 - 0.06, low + 0.012), Vec3::new(x0 + 0.03, y1 - 0.06, low + 0.012)], Vec3::NEG_Z, 1.0);
        b.block(TINT, Vec3::new(x0, y0, low), Vec3::new(x0 + 0.03, y1, top), 1.0);
        b.name(Vec3::new(x0, 0.25, (low + top) / 2.0), 3.0, 0.1875, &[Seen::Road], 0.006);
        // its words, read by who comes and from behind
        for (y, s) in [(y0 - 0.006, Seen::Coming), (y1 + 0.006, Seen::Leaving)] {
            b.board(SAFE_WORDS, Vec3::new((x0 + x1) / 2.0 + 0.1, y, (low + top) / 2.0), 1.44, 0.24, s, [0.0, 0.0, 1.0, 1.0]);
        }
        for y in [-0.95f32, 0.95] { self.lamp(b, lights, Vec3::new(1.35, y, low + 0.012), 0.75) }
        // the panel across the far end, a poster on each face
        let (px0, px1) = (x0 + 0.22, x1 - 0.32);
        b.block(DARK, Vec3::new(px0, y1 - 0.13, z - 0.2), Vec3::new(px1, y1 - 0.01, low + 0.02), 1.0);
        for (y, s) in [(y1 - 0.136, Seen::Coming), (y1 - 0.004, Seen::Leaving)] {
            b.board(SAFE_POSTER, Vec3::new((px0 + px1) / 2.0, y, z + 1.50), px1 - px0 - 0.16, 1.62, s, [0.0, 0.0, 1.0, 1.0]);
        }
        // the back: two posts, a dark beam under the roof, the pierced sheet
        for y in [y0 + 0.06, y1 - 0.16] { b.block(DARK, Vec3::new(x1 - 0.14, y - 0.06, z - 0.2), Vec3::new(x1, y + 0.06, low + 0.02), 1.0) }
        b.block(DARK, Vec3::new(x1 - 0.09, y0 + 0.5, z + 2.02), Vec3::new(x1 - 0.03, y1 - 0.2, z + 2.30), 1.0);
        let (s0, s1) = (y0 + 0.62, y1 - 0.24);
        for (x, out) in [(x1 - 0.075, Vec3::NEG_X), (x1 - 0.055, Vec3::X)] {
            let p = [Vec3::new(x, s0, z + 0.78), Vec3::new(x, s1, z + 0.78), Vec3::new(x, s1, z + 1.98), Vec3::new(x, s0, z + 1.98)];
            b.quad(PIERCED, p, out, 1.2);
        }
        for h in [z + 0.72, z + 1.97] { b.block(DARK, Vec3::new(x1 - 0.09, s0, h), Vec3::new(x1 - 0.04, s1, h + 0.05), 1.0) }
        // the bench: a coloured seat with its back, on two dark feet
        let (b0, b1) = (s0 + 0.05, s1 - 0.25);
        b.block(TINT, Vec3::new(x1 - 0.55, b0, z + 0.43), Vec3::new(x1 - 0.13, b1, z + 0.475), 1.0);
        b.block(TINT, Vec3::new(x1 - 0.14, b0, z + 0.50), Vec3::new(x1 - 0.115, b1, z + 0.70), 1.0);
        for y in [b0 + 0.05, b1 - 0.05] {
            b.block(DARK, Vec3::new(x1 - 0.55, y - 0.025, z + 0.38), Vec3::new(x1 - 0.08, y + 0.025, z + 0.43), 1.0);
            b.block(DARK, Vec3::new(x1 - 0.12, y - 0.025, z + 0.38), Vec3::new(x1 - 0.08, y + 0.025, z + 0.72), 1.0);
        }
        // the column with the button, facing the road
        b.block(TINT, Vec3::new(x1 - 0.30, y0 + 0.12, z - 0.1), Vec3::new(x1 - 0.14, y0 + 0.60, low + 0.02), 1.0);
        b.board(SAFE_BUTTON, Vec3::new(x1 - 0.306, y0 + 0.36, z + 1.32), 0.42, 0.84, Seen::Road, [0.0, 0.0, 1.0, 1.0]);
        // a blue light on the roof's corner
        b.bar(DARK, Vec3::new(x0 + 0.2, y0 + 0.2, top), Vec3::new(x0 + 0.2, y0 + 0.2, top + 0.05), 0.075);
        b.bar(BEACON, Vec3::new(x0 + 0.2, y0 + 0.2, top + 0.05), Vec3::new(x0 + 0.2, y0 + 0.2, top + 0.17), 0.06);
        // the pin with the bus over the near end
        if self.totem {
            let c = Vec3::new((x0 + x1) / 2.0 + 0.35, y0 + 0.10, top + 0.46);
            b.block(DARK, Vec3::new(c.x - 0.12, c.y - 0.05, top), Vec3::new(c.x + 0.12, c.y + 0.05, top + 0.05), 1.0);
            b.bar(DARK, Vec3::new(c.x, c.y, top), Vec3::new(c.x, c.y, top + 0.12), 0.03);
            for (dy, s) in [(-0.03f32, Seen::Coming), (0.03, Seen::Leaving)] { b.board(SAFE_PIN, c + Vec3::Y * dy, 0.62, 0.80, s, [0.0, 0.0, 1.0, 1.0]) }
        }
        for i in 0..4 { places.push([x1 as f64 - 0.36, b0 as f64 + 0.35 + i as f64 * 0.62, self.walk, 0.46, 0.0]) }
        for (x, y) in [(1.05, -0.9), (1.25, 0.6), (0.95, 1.4), (0.9, 2.9), (1.2, 3.6), (1.0, -3.0), (1.3, -3.8)] { places.push([x, y, self.walk, 0.0, 0.0]) }
    }

    /// Corrugated sheet on two painted pipes, a plank between them.
    /// The concrete one: after the shelter by 1983 Avenida Eva Perón, Morón.
    pub(super) fn cement(&self, b: &mut Build, places: &mut Vec<[f64; 5]>) {
        let z = self.walk as f32;
        // the columns stand back from the kerb, the slab reaches over both ways from them
        let (x, half) = (1.45f32, 1.42f32);
        let (x0, x1, y0, y1) = (0.50f32, 2.40, -1.88f32, 1.88);
        let (under, top) = (z + 2.28, z + 2.60);
        let per = 1.6;
        // the slab, its deep edge all round (hollow under: a rim hangs from it)
        b.block(CEMENT, Vec3::new(x0, y0, top - 0.12), Vec3::new(x1, y1, top), per);
        let rim = 0.13;
        for (lo, hi) in [
            (Vec3::new(x0, y0, under), Vec3::new(x0 + rim, y1, top - 0.12)),
            (Vec3::new(x1 - rim, y0, under), Vec3::new(x1, y1, top - 0.12)),
            (Vec3::new(x0 + rim, y0, under), Vec3::new(x1 - rim, y0 + rim, top - 0.12)),
            (Vec3::new(x0 + rim, y1 - rim, under), Vec3::new(x1 - rim, y1, top - 0.12)),
        ] {
            b.block(CEMENT, lo, hi, per);
        }
        for side in [-1.0f32, 1.0] {
            let y = half * side;
            // the column: two ribs with a groove between them, seen from its sides
            let (w, d) = (0.13f32, 0.17f32);
            b.block(CEMENT, Vec3::new(x - d, y - w * 0.62, z - 0.25), Vec3::new(x + d, y + w * 0.62, top - 0.12), per);
            for s in [-1.0f32, 1.0] {
                let c = x + s * (d - 0.055);
                b.block(CEMENT, Vec3::new(c - 0.055, y - w, z - 0.25), Vec3::new(c + 0.055, y + w, under - 0.42), per);
            }
            // (and widening to the slab's front and back edges at its top)
            let (h0, h1) = (under - 0.42, top - 0.12);
            for s in [-1.0f32, 1.0] {
                let edge = if s < 0.0 { x0 + rim } else { x1 - rim };
                let near = x + s * d;
                let p = |px: f32, dy: f32, pz: f32| Vec3::new(px, y + dy, pz);
                for t in [-w, w] {
                    b.quad(CEMENT, [p(near, t, h0), p(edge, t, under), p(edge, t, h1), p(near, t, h1)], Vec3::Y * t, per);
                }
                b.quad(CEMENT, [p(near, -w, h0), p(near, w, h0), p(edge, w, under), p(edge, -w, under)], Vec3::new(s, 0.0, -1.0), per);
            }
            for t in [-w, w] {
                b.quad(CEMENT, [Vec3::new(x - d, y + t, h0), Vec3::new(x + d, y + t, h0), Vec3::new(x + d, y + t, h1), Vec3::new(x - d, y + t, h1)], Vec3::Y * t, per);
            }
            b.quad(CEMENT, [Vec3::new(x - d, y - w, h0), Vec3::new(x + d, y - w, h0), Vec3::new(x + d, y + w, h0), Vec3::new(x - d, y + w, h0)], Vec3::NEG_Z, per);
            // the seat out of it, towards the other: thick where it leaves the column
            let (a, e) = (y - side * w * 0.62, y - side * 0.58);
            let (s0, s1, up) = (x - 0.19, x + 0.19, z + 0.50);
            let q = |px: f32, py: f32, pz: f32| Vec3::new(px, py, pz);
            b.quad(CEMENT, [q(s0, a, up), q(s1, a, up), q(s1, e, up), q(s0, e, up)], Vec3::Z, per);
            b.quad(CEMENT, [q(s0, a, up - 0.17), q(s1, a, up - 0.17), q(s1, e, up - 0.08), q(s0, e, up - 0.08)], Vec3::NEG_Z, per);
            b.quad(CEMENT, [q(s0, e, up - 0.08), q(s1, e, up - 0.08), q(s1, e, up), q(s0, e, up)], Vec3::NEG_Y * side, per);
            for (px, n) in [(s0, Vec3::NEG_X), (s1, Vec3::X)] {
                b.quad(CEMENT, [q(px, a, up - 0.17), q(px, e, up - 0.08), q(px, e, up), q(px, a, up)], n, per);
            }
            places.push([x as f64, (y - side * 0.4) as f64, self.walk, 0.50, 0.0]);
        }
        if self.totem { self.pole(b, Vec3::new(0.55, y0 - 0.8, z)) }
        for (x, y) in [(0.9, 0.3), (0.8, -0.8), (1.1, 1.0), (0.9, 2.6), (1.2, 3.4), (1.0, -3.2)] { places.push([x, y, self.walk, 0.0, 0.0]) }
    }

    pub(super) fn sheet(&self, b: &mut Build, places: &mut Vec<[f64; 5]>) {
        let z = self.walk as f32;
        let (x, half) = (1.15f32, 1.25f32);
        // (the roof leans back a little, its frame under it)
        let roof = |px: f32| z + 2.30 - (px - 0.35) * 0.07;
        for y in [-half, half] {
            // (blue at its foot and its top, white between)
            let (h0, h1) = (z + 0.72, z + 1.52);
            b.bar(PIPE, Vec3::new(x, y, z - 0.2), Vec3::new(x, y, h0), 0.045);
            b.bar(PIPE_WHITE, Vec3::new(x, y, h0), Vec3::new(x, y, h1), 0.045);
            b.bar(PIPE, Vec3::new(x, y, h1), Vec3::new(x, y, roof(x) - 0.03), 0.045);
            // (a lump of concrete round its foot)
            b.block(KERB, Vec3::new(x - 0.17, y - 0.17, z - 0.1), Vec3::new(x + 0.17, y + 0.17, z + 0.07), 1.0);
            // (the arm under the sheet, across)
            let p = |px: f32, dy: f32, dz: f32| Vec3::new(px, y + dy, roof(px) + dz);
            for s in [-0.022f32, 0.022] { b.quad(STEEL, [p(0.38, s, -0.055), p(1.92, s, -0.055), p(1.92, s, -0.008), p(0.38, s, -0.008)], Vec3::Y * s, 1.0) }
            b.quad(STEEL, [p(0.38, -0.022, -0.055), p(1.92, -0.022, -0.055), p(1.92, 0.022, -0.055), p(0.38, 0.022, -0.055)], Vec3::NEG_Z, 1.0);
        }
        let (r0, r1) = (-1.95f32, 1.95);
        for px in [0.37f32, 1.93] { b.block(STEEL, Vec3::new(px - 0.02, r0, roof(px) - 0.055), Vec3::new(px + 0.02, r1, roof(px) - 0.008), 1.0) }
        // the sheet, its waves across the way: up and down as they are
        let n = 52;
        let wave = |i: usize| (i as f32 * std::f32::consts::FRAC_PI_2).sin() * 0.011;
        for i in 0..n {
            let (a, e) = (r0 + (r1 - r0) * i as f32 / n as f32, r0 + (r1 - r0) * (i + 1) as f32 / n as f32);
            let p = |px: f32, y: f32, i: usize, d: f32| Vec3::new(px, y, roof(px) + 0.008 + wave(i) + d);
            let q = [p(0.30, a, i, 0.0), p(2.02, a, i, 0.0), p(2.02, e, i + 1, 0.0), p(0.30, e, i + 1, 0.0)];
            b.quad(CORRUGATED, q.map(|v| v + Vec3::Z * 0.004), Vec3::Z, 2.0);
            b.quad(CORRUGATED, q, Vec3::NEG_Z, 2.0);
        }
        // the plank
        let (p0, p1) = (Vec3::new(x - 0.12, -half - 0.05, z + 0.50), Vec3::new(x + 0.12, half + 0.05, z + 0.545));
        b.block(DARK, p0 - Vec3::Z * 0.012, Vec3::new(p1.x, p1.y, p0.z), 1.0);
        let top = [Vec3::new(p0.x, p0.y, p1.z), Vec3::new(p1.x, p0.y, p1.z), Vec3::new(p1.x, p1.y, p1.z), Vec3::new(p0.x, p1.y, p1.z)];
        b.face(SLATS, &top, &top.map(|p| Vec2::new(p.y / 0.96, 0.01 + (p.x - p0.x) * 0.42)));
        for sx in [p0.x, p1.x] {
            let q = [Vec3::new(sx, p0.y, p0.z), Vec3::new(sx, p1.y, p0.z), Vec3::new(sx, p1.y, p1.z), Vec3::new(sx, p0.y, p1.z)];
            b.quad(SLATS, q, Vec3::X * (sx - x), 0.96);
        }
        if self.totem { self.pole(b, Vec3::new(0.55, r0 - 0.7, z)) }
        for i in 0..3 { places.push([x as f64, -0.7 + i as f64 * 0.7, self.walk, 0.52, 0.0]) }
        for (x, y) in [(0.8, 1.9), (0.75, -1.9), (1.2, 2.7), (0.9, 3.4), (1.7, 0.5), (1.0, -3.1)] { places.push([x, y, self.walk, 0.0, 0.0]) }
    }
}

/// Letters drawn over a picture: `size` pixels tall, from `x` on the line `y`; how far they went.
fn letters(img: &mut image::RgbaImage, text: &str, size: f32, x: f32, y: f32, rgb: [f32; 3], bold: f32) -> f32 {
    let f = face();
    let s = f.as_scaled(size);
    let mut at = x;
    for c in text.chars() {
        let id = f.glyph_id(c);
        for on in [0.0, bold / 2.0, bold] {
            let Some(o) = f.outline_glyph(id.with_scale_and_position(size, ab_glyph::point(at + on, y))) else { continue };
            let b = o.px_bounds();
            o.draw(|dx, dy, v| {
                let (px, py) = (b.min.x as i64 + dx as i64, b.min.y as i64 + dy as i64);
                if px >= 0 && py >= 0 && px < img.width() as i64 && py < img.height() as i64 {
                    let p = img.get_pixel_mut(px as u32, py as u32);
                    let v = v.clamp(0.0, 1.0);
                    for i in 0..3 { p.0[i] = (p.0[i] as f32 * (1.0 - v) + rgb[i] * 255.0 * v) as u8 }
                    p.0[3] = p.0[3].max((v * 255.0) as u8);
                }
            });
        }
        at += s.h_advance(id) + bold;
    }
    at
}

fn wide(text: &str, size: f32, bold: f32) -> f32 {
    let f = face();
    let s = f.as_scaled(size);
    text.chars().map(|c| s.h_advance(f.glyph_id(c)) + bold).sum()
}

/// The words over the end: "Parada" in the colour, "segura" in the pin's yellow.
pub(super) fn words(tint: Tint) -> image::RgbaImage {
    let mut img = surfaces::paint(768, 128, |_, _| (BLACK, 1.0));
    let ink = if tint == Tint::White { [0.93; 3] } else { surfaces::mix(tint.rgb(), [1.0; 3], 0.12) };
    let (size, bold) = (112.0, 3.0);
    let long = wide("Parada segura", size, bold);
    let x = letters(&mut img, "Parada ", size, (768.0 - long) / 2.0, 94.0, ink, bold);
    letters(&mut img, "segura", size, x, 94.0, LIME, bold + 1.5);
    img
}

/// How far (`u`, `v`), in heights of the pin, is inside the pin's outline: a ring drawn down to
/// a point. Below 0 outside.
fn pin(x: f32, y: f32, r: f32) -> f32 {
    let ring = r - x.hypot(y);
    // (the sides run from the ring's flanks to the point)
    let tip = r * 1.55;
    let side = if y > 0.0 { let half = (tip - y) / tip * r * 1.02; half - x.abs() } else { -1.0 };
    ring.max(side.min(tip - y))
}

fn bus(u: f32, v: f32, soft: f32) -> f32 {
    let round = |x0: f32, y0: f32, x1: f32, y1: f32, r: f32| {
        let (cx, cy) = ((x0 + x1) / 2.0, (y0 + y1) / 2.0);
        let d = Vec2::new(((u - cx).abs() - (x1 - x0) / 2.0 + r).max(0.0), ((v - cy).abs() - (y1 - y0) / 2.0 + r).max(0.0)).length() - r;
        (0.5 - d / soft).clamp(0.0, 1.0)
    };
    let body = round(0.2, 0.1, 0.8, 0.82, 0.09).max(round(0.09, 0.30, 0.15, 0.50, 0.02)).max(round(0.85, 0.30, 0.91, 0.50, 0.02)).max(round(0.26, 0.78, 0.38, 0.92, 0.03)).max(round(0.62, 0.78, 0.74, 0.92, 0.03));
    let holes = round(0.27, 0.27, 0.73, 0.54, 0.04).max(round(0.34, 0.15, 0.66, 0.21, 0.02)).max(round(0.27, 0.64, 0.37, 0.72, 0.03)).max(round(0.63, 0.64, 0.73, 0.72, 0.03));
    (body - holes).max(0.0)
}

/// The pin at a place of a picture: its colour and how much of it is there.
fn pin_at(x: f32, y: f32, r: f32, soft: f32) -> ([f32; 3], f32) {
    let inside = (pin(x, y, r) / soft + 0.5).clamp(0.0, 1.0);
    if inside <= 0.0 { return (BLACK, 0.0) }
    let inner = ((r * 0.90 - x.hypot(y)) / soft + 0.5).clamp(0.0, 1.0);
    // (black within a thin ring, yellow down to the point)
    let ground = if y > r * 0.42 { surfaces::mix(LIME, BLACK, inner * ((r * 0.62 - y) / soft + 0.5).clamp(0.0, 1.0)) } else { BLACK };
    let ring = (1.0 - ((x.hypot(y) - r * 0.93).abs() / (r * 0.035))).clamp(0.0, 1.0);
    let c = surfaces::mix(ground, [0.82, 0.83, 0.80], ring * 0.8);
    let k = r * 1.05;
    let white = bus(x / k + 0.5, (y + r * 0.10) / k + 0.5, soft / k);
    (surfaces::mix(c, [0.97; 3], white), inside)
}

pub(super) fn pin_sign() -> image::RgbaImage {
    surfaces::paint(248, 320, |u, v| { let (x, y) = ((u - 0.5) * 0.775, v - 0.40); pin_at(x, y, 0.372, 0.006) })
}

/// The poster: the pin and the words on the colour, fading to lighter below.
pub(super) fn poster(tint: Tint) -> image::RgbaImage {
    let t = tint.rgb();
    let (w, h) = (512u32, 704u32);
    let mut img = surfaces::paint(w, h, |u, v| {
        let ray = ((u * 1.3 + v * 0.7) * 3.0).sin() * 0.5 + 0.5;
        let mut c = surfaces::mix(t, [1.0; 3], 0.05 + 0.10 * ray * (1.0 - v));
        // (dots towards its foot)
        let (gx, gy) = (u * 26.0, v * 36.0);
        let (fx, fy) = (gx.fract() - 0.5, gy.fract() - 0.5);
        let r = 0.34 * ((v - 0.58) / 0.42).clamp(0.0, 1.0);
        if fx.hypot(fy) < r { c = surfaces::mix(c, [0.86, 0.93, 0.95], 0.55) }
        let (x, y) = ((u - 0.70) * w as f32 / h as f32, v - 0.29);
        let (p, a) = pin_at(x, y, 0.095, 0.0025);
        let glare = surfaces::blots(u, v, 3, 3, 5) * 0.05;
        (surfaces::mix(c, p, a).map(|k| k + glare), 1.0)
    });
    let white = [0.97; 3];
    letters(&mut img, "Programa de", 40.0, 46.0, 316.0, LIME, 0.8);
    let x = letters(&mut img, "Paradas ", 58.0, 46.0, 378.0, BLACK, 0.6);
    letters(&mut img, "seguras", 58.0, x, 378.0, BLACK, 2.4);
    letters(&mut img, "Esperá el colectivo", 30.0, 46.0, 640.0, white, 0.8);
    letters(&mut img, "acompañado y con luz", 30.0, 46.0, 676.0, white, 0.8);
    img
}

/// The button's plate on the coloured column.
pub(super) fn button(tint: Tint) -> image::RgbaImage {
    let t = tint.rgb();
    let (w, h) = (256u32, 512u32);
    let mut img = surfaces::paint(w, h, |u, v| {
        let k = 0.96 + (surfaces::blots(u, v, 5, 9, 41) - 0.5) * 0.05;
        let (x, y) = (u * 256.0, v * 512.0);
        let mut c = t.map(|c| c * k);
        // an arrow down to it
        if (y - 214.0).abs() < 22.0 && (x - 128.0).abs() < 7.0 || y > 226.0 && y < 252.0 && (x - 128.0).abs() < (252.0 - y) * 0.85 { c = surfaces::mix(c, [1.0; 3], 0.55) }
        // the plate, its loudspeaker and its button
        if (x - 128.0).abs() < 62.0 && (y - 372.0).abs() < 92.0 {
            c = [0.84, 0.52, 0.28].map(|c: f32| c * (0.95 + (surfaces::blots(u, v, 60, 9, 42) - 0.5) * 0.1));
            let slot = (y - 322.0).abs() < 26.0 && (x - 128.0).abs() < 36.0 && (y as i32 / 6) % 2 == 0;
            if slot { c = [0.20, 0.13, 0.08] }
            let d = (x - 128.0).hypot(y - 400.0);
            if d < 27.0 { c = if d < 21.0 { [0.78, 0.09, 0.08] } else { [0.25, 0.20, 0.17] } }
        }
        (c, 1.0)
    });
    for (text, y, c) in [("Botón", 66.0, LIME), ("antipánico de", 102.0, LIME), ("EMERGENCIA", 140.0, [0.98; 3])] {
        let size = 34.0;
        let x = (w as f32 - wide(text, size, 0.8)) / 2.0;
        letters(&mut img, text, size, x, y, c, 0.8);
    }
    img
}

/// Sheet pierced with round holes of many sizes, white, to be tinted: 1.2 m of it.
pub(super) fn pierced(seed: u32) -> image::RgbaImage {
    surfaces::paint(1024, 1024, |u, v| {
        let k = 0.94 + (surfaces::cloud(u, v, 3, 4, seed) - 0.5) * 0.12;
        let mut open = false;
        for (n, share, big) in [(18i32, 0.62f32, 0.40f32), (31, 0.55, 0.36), (52, 0.40, 0.34)] {
            let (x, y) = (u * n as f32, v * n as f32);
            let (i, j) = (x.floor() as i32, y.floor() as i32);
            // (its own place and size within its square)
            let own = |s: u32| surfaces::blots((i as f32 + 0.001) / n as f32, (j as f32 + 0.001) / n as f32, n, n, seed + s + n as u32);
            if own(1) > share { continue }
            let r = big * (0.35 + 0.65 * own(2));
            let (cx, cy) = (0.5 + (own(3) - 0.5) * (0.9 - 2.0 * r).max(0.0), 0.5 + (own(4) - 0.5) * (0.9 - 2.0 * r).max(0.0));
            open |= (x.fract() - cx).hypot(y.fract() - cy) < r;
        }
        ([k, k, k * 0.99], if open { 0.0 } else { 1.0 })
    })
}

/// Zinc sheet: grey, spangled, rust along its edges and in runs. Two metres of it.
pub(super) fn zinc(seed: u32) -> image::RgbaImage {
    surfaces::paint(512, 512, |u, v| {
        let spangle = surfaces::blots(u, v, 70, 70, seed) - 0.5;
        let big = surfaces::cloud(u, v, 3, 5, seed + 1);
        let run = surfaces::blots(u, v, 60, 4, seed + 2) * 0.6 + surfaces::cloud(u, v, 5, 4, seed + 3) * 0.4;
        let k = 0.62 + spangle * 0.07 + (big - 0.5) * 0.22;
        let rust = ((run - 0.58) * 4.0).clamp(0.0, 1.0);
        (surfaces::mix([k * 0.97, k, k * 1.01], [0.42 + spangle * 0.1, 0.25, 0.15], rust * 0.75), 1.0)
    })
}

/// A pipe painted in a colour, the paint come off in places: a metre of it.
pub(super) fn pipe(tint: Tint, seed: u32) -> image::RgbaImage {
    let t = tint.rgb();
    surfaces::paint(128, 1024, |u, v| {
        let paint = if tint == Tint::White { [0.83, 0.83, 0.79] } else { surfaces::mix(t, [0.35, 0.38, 0.45], 0.25) };
        let off = surfaces::cloud(u, v, 6, 4, seed + 4) * 0.7 + surfaces::blots(u, v, 9, 70, seed + 5) * 0.3;
        let bare = ((off - 0.60) * 14.0).clamp(0.0, 1.0);
        let under = surfaces::mix([0.42, 0.40, 0.37], [0.36, 0.20, 0.12], surfaces::blots(u, v, 5, 30, seed + 6));
        let k = 0.93 + (surfaces::blots(u, v, 30, 200, seed + 7) - 0.5) * 0.14;
        (surfaces::mix(paint, under, bare).map(|c| c * k), 1.0)
    })
}
