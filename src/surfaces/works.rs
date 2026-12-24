//! The pictures of the larger works: bridges and tunnels (concrete, steelwork, bricks, tiles), a
//! level crossing's panels, posts and barriers. They are laid as `crate::bridge` and
//! `crate::level_crossing` lay them: what runs across a picture and down it is said at each.

use image::RgbaImage;

use super::{blots, cloud, concrete_at, dot, mix, near, paint, shade};

/// A grown pattern: the picture in `n` by `n` uneven patches. The patch's own chance, and how
/// near the place is to the edge of its patch (0 on it).
fn patches(u: f32, v: f32, n: i32, seed: u32) -> (f32, f32) {
    let (x, y) = (u * n as f32, v * n as f32);
    let (i, j) = (x.floor() as i32, y.floor() as i32);
    let mut best = [(f32::MAX, 0.0f32); 2];
    for a in -1..=1 {
        for b in -1..=1 {
            let (p, q) = ((i + a).rem_euclid(n), (j + b).rem_euclid(n));
            let at = ((i + a) as f32 + dot(p, q, seed), (j + b) as f32 + dot(p, q, seed + 1));
            let d = (at.0 - x).hypot(at.1 - y);
            if d < best[0].0 {
                best = [(d, dot(p, q, seed + 2)), best[0]];
            } else if d < best[1].0 {
                best[1] = (d, 0.0);
            }
        }
    }
    (best[0].1, best[1].0 - best[0].0)
}

/// Rust on painted steel: how much of it, 0..1, from how likely the place is to rust.
fn rust_at(u: f32, v: f32, likely: f32, seed: u32) -> f32 {
    let spread = cloud(u, v, 5, 6, seed) * 0.75 + cloud(u, v, 28, 3, seed + 5) * 0.25;
    ((spread + likely * 0.22 - 0.655) * 9.0).clamp(0.0, 1.0)
}

/// Paint `base` on steel with rust coming through.
fn painted(u: f32, v: f32, base: [f32; 3], likely: f32, seed: u32) -> [f32; 3] {
    let peel = blots(u, v, 260, 260, seed + 1) - 0.5;
    let fade = cloud(u, v, 3, 5, seed + 2) - 0.5;
    let c = shade(base, 1.0 + fade * 0.34 + peel * 0.07);
    // (chalky where the sun gets it)
    let c = mix(c, [0.52, 0.56, 0.53], (cloud(u, v, 6, 4, seed + 3) - 0.58) * 1.1);
    let r = rust_at(u, v, likely, seed + 11);
    let scale = cloud(u, v, 44, 3, seed + 12);
    let rust = mix([0.36, 0.17, 0.08], [0.55, 0.30, 0.14], scale);
    // (its edge stains the paint about it)
    mix(mix(c, [0.44, 0.33, 0.22], (r * 3.0).min(0.55)), rust, (r - 0.25) * 1.5)
}

/// A rivet's head round (`x`, `y`), `r` its radius: light from above left, and its shadow.
fn head(x: f32, y: f32, r: f32) -> f32 {
    let d = x.hypot(y) / r;
    if d < 1.0 {
        let lean = -(x + y) / r * 0.707;
        0.10 + lean * 0.30 * d.min(0.9) / 0.9
    } else {
        // (the shadow falls down and right)
        let e = ((x - r * 0.35).hypot(y - r * 0.35) / r - 1.0) * 2.6;
        -0.24 * (1.0 - e).clamp(0.0, 1.0)
    }
}

/// Concrete cast against boards, 4 m square: panels of 2 m, the holes of their ties, no two
/// alike, damp patches.
pub fn cast() -> RgbaImage {
    paint(1024, 1024, |u, v| {
        let (x, y) = (u * 2.0, v * 2.0);
        let (i, j) = (x.floor() as i32, y.floor() as i32);
        let (a, b) = (x.fract(), y.fract());
        let own = dot(i, j, 71) - 0.5;
        // (the boards' grain, along the panel: eight to it, each a hair higher or lower)
        let board = (b * 8.0).floor() as i32;
        let grain = blots(u, v, 24, 512, 72) - 0.5;
        let step = dot(i * 9 + board, j * 7 + 3, 73) - 0.5;
        let seam = near(b * 8.0, 0.0, 0.05);
        let mut c = shade(concrete_at(u, v, 70), 1.03 + own * 0.10 + step * 0.05 + grain * 0.055);
        c = shade(c, 1.0 - seam * 0.10);
        // panels' joints: an open line and a lip of grout beside it
        let joint = near(a, 0.0, 0.006).max(near(b, 0.0, 0.006));
        let lip = near(a, 0.012, 0.008).max(near(b, 0.012, 0.008));
        c = c.map(|k| k + lip * 0.045);
        // the ties' holes, four to a panel
        let (p, q) = ((a - 0.25).abs().min((a - 0.75).abs()), (b - 0.25).abs().min((b - 0.75).abs()));
        let d = p.hypot(q) * 2.0;
        if d < 0.030 { c = shade(c, if d < 0.022 { 0.46 } else { 1.12 }) }
        // damp and dust
        let damp = cloud(u, v, 4, 5, 77);
        c = mix(c, [0.31, 0.31, 0.29], (damp - 0.60) * 2.1);
        c = mix(c, [0.69, 0.67, 0.62], (cloud(u, v, 7, 4, 78) - 0.63) * 1.6);
        (mix(c, [0.22, 0.215, 0.20], joint * 1.3), 1.0)
    })
}

/// The green-grey of the girders.
const GIRDER: [f32; 3] = [0.31, 0.40, 0.37];

/// Painted steel, 2 m square, the road running down the picture; `web`: with a stiffening rib and
/// its rivets every metre, else plates welded together.
pub fn girder(web: bool) -> RgbaImage {
    paint(1024, 1024, |u, v| {
        // (metres along from the last rib)
        let m = (v * 2.0).fract();
        let (mut k, mut likely) = (0.0, 0.0f32);
        if web {
            if m < 0.058 {
                // (an angle's leg standing out: lit on its near edge, dark on its far one)
                k = if m < 0.010 { 0.26 } else if m > 0.046 { -0.30 } else { 0.05 };
                likely = 0.35;
            } else if m < 0.090 {
                k = -0.26 * (1.0 - (m - 0.058) / 0.032);
                likely = 0.5;
            } else if m < 0.185 {
                // (the leg that lies on the web, a rivet every 12.5 cm)
                let x = (u * 16.0).fract() - 0.5;
                k = 0.03 + head(x * 0.125, m - 0.135, 0.020) - if m > 0.178 { 0.2 } else { 0.0 };
                likely = 0.25 + if (m - 0.135).hypot(x * 0.125) < 0.034 { 0.45 } else { 0.0 };
            }
            // (dirt lies along the web's foot and head)
            likely += near(u, 0.0, 0.10) * 0.4;
            // (the picture comes back every 2 m: no blot so large that it is known again)
            likely = likely * 0.6 - 0.12;
        } else {
            let weld = near(m, 0.5, 0.010).max(near(u, 0.5, 0.005));
            k = weld * (0.10 + (blots(u, v, 200, 200, 90) - 0.5) * 0.3);
            likely = near(m, 0.5, 0.05).max(near(u, 0.5, 0.025)) * 0.3 - 0.14;
        }
        (painted(u, v, GIRDER, likely, if web { 81 } else { 84 }).map(|c| c * (1.0 + k)), 1.0)
    })
}

/// Bricks in courses: `along`, down the picture (a road type's strips, 2 m to it); else across it
/// (4 m to it, as a block's faces are laid).
pub fn bricks(along: bool) -> RgbaImage {
    let size = if along { 2.0f32 } else { 4.0 };
    paint(1024, 1024, |u, v| {
        let (up, run) = if along { (u * size, v * size) } else { ((1.0 - v) * size, u * size) };
        let (tall, long) = (2.0 / 24.0, 0.25f32);
        let row = (up / tall).floor() as i32;
        let at = run + if row.rem_euclid(2) == 0 { 0.0 } else { long * 0.5 };
        let n = ((at / long).floor() as i32).rem_euclid((size / long).round() as i32);
        let (y, x) = ((up / tall).fract() * tall, (at / long).fract() * long);
        // (uneven edges)
        let rough = (blots(u, v, 170, 170, 101) - 0.5) * 0.006;
        let edge = y.min(tall - y).min(x).min(long - x) + rough;
        let own = dot(n * 7 + 3, row * 13 + 5, 102);
        let base = mix(mix([0.47, 0.22, 0.15], [0.60, 0.33, 0.22], own), [0.30, 0.16, 0.13], if own > 0.90 { 0.75 } else { 0.0 });
        let face = (cloud(u, v, 30, 3, 103) - 0.5) * 0.24 + (blots(u, v, 300, 300, 104) - 0.5) * 0.12;
        let mut c = shade(base, 1.0 + face);
        // (its upper edge catches the light, its foot lies in shade)
        if edge > 0.006 && edge < 0.012 {
            c = shade(c, if y > tall * 0.5 { 1.16 } else { 0.80 });
        }
        let mortar = shade([0.60, 0.57, 0.51], 0.86 + (cloud(u, v, 60, 2, 105) - 0.5) * 0.4);
        // (the joint is set back: dark under the brick above)
        let mortar = shade(mortar, if tall - y < 0.006 && x > 0.006 { 0.62 } else { 0.94 });
        c = mix(mortar, c, (edge - 0.0055) * 900.0);
        // lime washed out, soot
        c = mix(c, [0.74, 0.71, 0.66], (cloud(u, v, 4, 5, 106) - 0.62) * 1.8);
        (mix(c, [0.17, 0.15, 0.14], (cloud(u, v, 3, 5, 107) - 0.57) * 2.0), 1.0)
    })
}

/// A tunnel's wall: a dark foot, tiles grown grey and a band of colour. Across the picture: from
/// 30 cm under the road up, `high` metres; down it: 4 m along the road.
pub fn wall_tiles(high: f32) -> RgbaImage {
    paint(1024, 1024, |u, v| {
        let up = u * high - 0.3;
        let along = v * 4.0;
        let soot = cloud(u, v, 4, 5, 121);
        // (what runs down it: streaks from above, longest at the joints of the wall's plates)
        let run = blots(u, v, 3, 170, 122) * 0.6 + blots(u, v, 5, 60, 123) * 0.4;
        let mut c = if !(0.9..5.2).contains(&up) {
            // (concrete below and above the tiles)
            shade(concrete_at(u, v, 124), if up < 0.9 { 0.62 } else { 0.80 })
        } else {
            let (x, y) = ((up - 0.9) / 0.2, along / 0.2);
            let (i, j) = (x.floor() as i32, y.floor() as i32 % 20);
            let (a, b) = (x.fract(), y.fract());
            let own = dot(i, j, 125);
            let band = (3.3..3.7).contains(&up);
            let glaze = if band { [0.10, 0.27, 0.47] } else { mix([0.80, 0.79, 0.73], [0.89, 0.88, 0.83], own) };
            // (each lies a little askew and mirrors the lamps differently)
            let sheen = ((a - 0.5) * (own - 0.5) + (b - 0.5) * (dot(j, i, 126) - 0.5)) * 0.14;
            let e = a.min(1.0 - a).min(b).min(1.0 - b);
            let bevel = if e < 0.045 { if a < 0.045 || b < 0.045 { 0.08 } else { -0.10 } } else { 0.0 };
            let mut c = glaze.map(|k| k + sheen + bevel + (own - 0.5) * 0.05);
            // (one gone here and there, its bed showing)
            if own > 0.9965 { c = shade(concrete_at(u, v, 127), 0.72) }
            mix([0.34, 0.33, 0.30], c, (e - 0.014) * 90.0)
        };
        // a joint right through every 4 m
        let joint = near(v, 0.0, 0.0035);
        // spray from the road, and what the traffic breathes on it above
        let spray = ((1.75 - up) * 0.62).clamp(0.0, 0.62) * (0.65 + soot * 0.7);
        c = mix(c, [0.25, 0.24, 0.22], spray);
        c = mix(c, [0.23, 0.22, 0.20], ((run - 0.60) * 1.7).clamp(0.0, 0.45) + ((soot - 0.55) * 1.1).max(0.0));
        c = mix(c, [0.20, 0.19, 0.18], ((up - 4.0) * 0.22).clamp(0.0, 0.3));
        (mix(c, [0.10, 0.10, 0.10], joint * 1.4), 1.0)
    })
}

/// A tunnel's ceiling, 4 m square: sooty concrete, a joint every 4 m along it (down the picture),
/// the marks of the boards across.
pub fn vault() -> RgbaImage {
    paint(1024, 1024, |u, v| {
        let plank = (v * 16.0).floor() as i32;
        let own = dot(plank, 5, 131) - 0.5;
        let seam = near(v * 16.0, 0.0, 0.05);
        let mut c = shade(concrete_at(u, v, 132), 0.72 + own * 0.06 - seam * 0.07);
        c = mix(c, [0.15, 0.145, 0.14], (cloud(u, v, 3, 5, 133) - 0.45) * 1.3);
        // (water has come through at the joint and left its lime)
        let lime = near(v, 0.0, 0.06) * cloud(u, v, 14, 4, 134);
        c = mix(c, [0.62, 0.61, 0.57], (lime - 0.42) * 1.6);
        (mix(c, [0.08, 0.08, 0.08], near(v, 0.0, 0.005) * 1.5), 1.0)
    })
}

/// The light a round bar gives back across it (`t` -1..1): its shape.
fn round_bar(t: f32) -> f32 {
    let t = t.clamp(-1.0, 1.0);
    0.62 + 0.52 * (1.0 - (t + 0.35).abs()).max(0.0) - 0.18 * t.max(0.0)
}

/// The lattice of a high girder: posts every 4 m and a cross between them, of riveted bars.
/// Across the picture: from the lower chord up (4.35 m); down it: 4 m along the road.
pub fn lattice() -> RgbaImage {
    paint(1024, 1024, |u, v| {
        let post = !(0.035..=0.965).contains(&v);
        let (d1, d2) = (u - v, u + v - 1.0);
        let bar = |d: f32| d.abs() < 0.045;
        // (plates where the bars meet)
        let mid = (u - 0.5).abs() + (v - 0.5).abs() < 0.10;
        let foot = !(0.09..=0.91).contains(&u) && !(0.12..=0.88).contains(&v);
        let plate = mid || foot;
        let on = post || plate || bar(d1) || bar(d2);
        // each bar is two angles back to back: a lit edge, a flat, the groove between, a dark edge
        let angle = |d: f32| { let t = d / 0.045; if t < -0.80 { 0.24 } else if t > 0.80 { -0.32 } else if t.abs() < 0.10 { -0.30 } else if t < 0.0 { 0.06 } else { -0.05 } };
        let rivet = |x: f32, y: f32, n: f32| head(((x * n).fract() - 0.5) / n, ((y * n).fract() - 0.5) / n, 0.0062);
        let (mut k, mut likely) = (0.0, 0.15);
        if plate {
            k = 0.05 + rivet(u, v, 32.0);
            likely = 0.42;
        } else if post {
            let t = if v < 0.5 { v / 0.035 } else { (v - 1.0) / 0.035 };
            k = if t < -0.84 { 0.22 } else if t > 0.84 { -0.30 } else if t.abs() < 0.06 { -0.28 } else { 0.0 } + if (0.35..0.75).contains(&t.abs()) { head(((u * 24.0).fract() - 0.5) / 24.0, (t.abs() - 0.55) * 0.035, 0.0065) } else { 0.0 };
        } else if bar(d1) || bar(d2) {
            // (the one in front hides the other)
            let (d, s) = if bar(d1) { (d1, u + v) } else { (d2, u - v) };
            k = angle(d) + if (0.35..0.75).contains(&(d.abs() / 0.045)) { head(((s * 20.0).rem_euclid(1.0) - 0.5) / 20.0 * 0.7, d.abs() - 0.025, 0.0058) } else { 0.0 };
            if !bar(d1) && d1.abs() < 0.062 { k -= 0.22 }
        }
        (painted(u, v, GIRDER, likely, 141).map(|c| c * (1.0 + k)), if on { 1.0 } else { 0.0 })
    })
}

/// A railing: a post every two metres, a rail on top, one halfway and thin bars between.
/// Across the picture: from its foot up (1.05 m); down it: 2 m along the road.
pub fn railing() -> RgbaImage {
    paint(512, 1024, |u, v| {
        let (up, along) = (u * 1.05, v * 2.0);
        let post = along < 0.07;
        let t = (along % 0.125 - 0.011) / 0.011;
        let bar = t.abs() < 1.0 && up > 0.12;
        let top = up > 0.99;
        let low = (0.10..0.135).contains(&up);
        let k = if post {
            round_bar((along - 0.035) / 0.035) * if up < 0.05 { 0.8 } else { 1.0 }
        } else if top {
            round_bar(-(up - 1.02) / 0.03)
        } else if low {
            round_bar(-(up - 0.1175) / 0.0175)
        } else {
            // (in the shade of the rail over it)
            round_bar(t) * if up > 0.955 { 0.72 } else { 1.0 }
        };
        let likely = if low || up < 0.16 { 0.8 } else if top { 0.1 } else { 0.3 };
        (painted(u, v, [0.36, 0.43, 0.41], likely, 151).map(|c| c * (0.35 + k * 0.72)), if post || top || low || bar { 1.0 } else { 0.0 })
    })
}

/// Galvanised steel at a place: spangle, dull and bright.
fn zinc(u: f32, v: f32, seed: u32) -> [f32; 3] {
    let (own, edge) = patches(u, v, 46, seed);
    let k = 0.57 + (own - 0.5) * 0.14 - if edge < 0.05 { 0.03 } else { 0.0 } + (cloud(u, v, 4, 4, seed + 4) - 0.5) * 0.16;
    [k * 0.985, k, k * 1.015]
}

/// A handrail on a low wall: a post every two metres, two tubes. Across the picture: from its
/// foot up (0.45 m); down it: 2 m along the road.
pub fn handrail() -> RgbaImage {
    paint(256, 1024, |u, v| {
        let (up, along) = (u * 0.45, v * 2.0);
        let (d, at) = [0.21f32, 0.41].iter().map(|c| ((up - c) / 0.035, *c)).min_by(|a, b| a.0.abs().total_cmp(&b.0.abs())).unwrap_or((9.0, 0.0));
        let tube = d.abs() < 1.0;
        let post = along < 0.08;
        let mut k = if tube { round_bar(-d) } else { round_bar((along - 0.04) / 0.04) };
        // (a sleeve where the tube goes through the post)
        if tube && (0.08..0.10).contains(&along) { k *= 0.7 }
        let _ = at;
        (zinc(u * 0.25, v, 161).map(|c| c * (0.42 + k * 0.72)), if tube || post { 1.0 } else { 0.0 })
    })
}

/// A lit lamp's glass: a ribbed cover in its frame.
pub fn lamp_glass() -> RgbaImage {
    paint(128, 128, |u, v| {
        let e = u.min(v).min(1.0 - u).min(1.0 - v);
        let rib = ((v * 14.0).fract() - 0.5).abs();
        let k = 0.93 + rib * 0.12 - ((u - 0.5).powi(2)) * 0.25;
        (if e < 0.07 { shade([0.46, 0.47, 0.46], 0.8 + e * 4.0) } else { [k, k * 0.965, k * 0.86] }, 1.0)
    })
}

/// A level crossing's panels, 4 bands across: concrete slabs, the rail's head, the groove beside
/// it, white paint. Down it: 2 m along the track.
pub fn panels() -> RgbaImage {
    paint(1024, 1024, |u, v| {
        let (band, x) = ((u * 4.0).floor() as i32, (u * 4.0).fract());
        // (each band by itself: what lies beside it is not beside it on the crossing)
        let (gu, along) = (x * 0.25 + band as f32 * 0.25, v);
        let c = match band {
            0 => {
                let y = (v * 2.0).fract();
                let (own, end) = (dot((v * 2.0) as i32, 1, 171) - 0.5, y.min(1.0 - y));
                let side = x.min(1.0 - x);
                let mut c = shade(concrete_at(gu, along, 172), 0.80 + own * 0.08);
                // (ribs against slipping, worn smooth where the wheels go)
                let rib = ((y * 24.0).fract() - 0.5).abs() * 2.0;
                let worn = cloud(gu, along, 6, 4, 173);
                if end > 0.05 && side > 0.05 { c = shade(c, 1.0 + (rib - 0.5) * 0.16 * (1.3 - worn)) }
                // (tyres' rubber, oil)
                c = mix(c, [0.16, 0.155, 0.15], (cloud(gu, along, 3, 5, 174) - 0.52) * 1.7);
                // the steel angle round each slab, and the gap between them
                if end < 0.030 || side < 0.030 {
                    let r = cloud(gu, along, 30, 3, 175);
                    c = mix(mix([0.40, 0.39, 0.38], [0.36, 0.20, 0.11], r * 1.1), [0.62, 0.61, 0.60], if (0.022..0.030).contains(&end.min(side)) { 0.5 } else { 0.0 });
                }
                // (the holes it is lifted by)
                let (p, q) = ((x - 0.5).abs() - 0.32, (y - 0.5).abs() - 0.34);
                let d = p.hypot(q * 1.4);
                if d < 0.030 { c = if d < 0.022 { [0.09, 0.085, 0.08] } else { [0.45, 0.40, 0.35] } }
                if end < 0.007 { [0.06, 0.058, 0.055] } else { c }
            }
            1 => {
                // (polished in the middle, brown at the sides)
                let t = ((x - 0.5) * 2.0).abs();
                let grain = blots(gu, along, 480, 5, 176) - 0.5;
                let k = 0.80 - t * t * 0.22 + grain * 0.12;
                mix([k * 0.985, k, k * 1.02], shade([0.38, 0.23, 0.14], 0.8 + cloud(gu, along, 40, 3, 177) * 0.5), (t - 0.70) * 4.0)
            }
            2 => {
                let k = 0.07 + cloud(gu, along, 22, 4, 178) * 0.09;
                // (grit and a leaf)
                let bit = blots(gu, along, 240, 240, 179);
                if bit > 0.93 { [0.33, 0.29, 0.22] } else { [k * 1.05, k, k * 0.92] }
            }
            _ => {
                let worn = cloud(gu, along, 14, 5, 180);
                let c = shade([0.90, 0.90, 0.87], 0.93 + (blots(gu, along, 280, 280, 181) - 0.5) * 0.14);
                mix(c, [0.33, 0.33, 0.33], (worn - 0.60) * 3.2)
            }
        };
        (c, 1.0)
    })
}

/// The barriers' picture, 8 cells across, 4 down: red lens lit and dark, black, steel, stone,
/// the sign's board, grey; the second row the arm's stripes right across (4 m of it).
pub fn barrier_sheet() -> RgbaImage {
    paint(2048, 1024, |u, v| {
        let (cx, cy) = ((u * 8.0).floor() as i32, (v * 4.0).floor() as i32);
        let (x, y) = ((u * 8.0).fract(), (v * 4.0).fract());
        let grit = blots(u, v, 520, 260, 191) - 0.5;
        if cy == 1 {
            // red and white, half a metre each, leaning; sheeting that throws the light back
            let s = (u * 8.0 + y * 0.5).rem_euclid(2.0);
            let base = if s < 1.0 { [0.74, 0.06, 0.06] } else { [0.92, 0.92, 0.90] };
            let edge = s.fract().min(1.0 - s.fract());
            let (a, b) = ((u * 160.0).fract() - 0.5, (v * 80.0 + ((u * 160.0).floor() % 2.0) * 0.5).fract() - 0.5);
            let comb = if a.abs().max(b.abs()) > 0.43 { -0.045 } else { 0.0 };
            let dirt = cloud(u, v, 9, 5, 192);
            let mut c = base.map(|k| k + comb + grit * 0.03);
            c = mix(c, [0.36, 0.33, 0.29], (dirt - 0.57) * 1.6);
            return (mix(c, [0.35, 0.10, 0.10], if edge < 0.010 { 0.5 } else { 0.0 }), 1.0);
        }
        let r = (x - 0.5).hypot(y - 0.5);
        // (the lens: rings of prisms behind the glass)
        let ring = ((r * 26.0).fract() - 0.5).abs();
        let spoke = (((y - 0.5).atan2(x - 0.5) * 5.1).sin()).abs();
        let c = match (cx, cy) {
            (0, 0) => { let k = 1.05 - (r * 1.6).powi(2) * 0.45 + ring * 0.12; [k, 0.13 * k + (0.30 - r).max(0.0) * 0.9, 0.08 * k + (0.24 - r).max(0.0) * 0.5] }
            (1, 0) => {
                let shine = (1.0 - (x - 0.36).hypot(y - 0.30) * 3.2).clamp(0.0, 1.0) * 0.20;
                let k = 0.27 - r * 0.22 + ring * 0.07 + spoke * 0.015;
                [k * 1.45 + shine, k * 0.28 + shine, k * 0.26 + shine]
            }
            (2, 0) => { let k = 0.075 + (cloud(u, v, 40, 3, 193) - 0.5) * 0.05 + near(y, 0.98, 0.06) * 0.05; [k, k, k * 1.05] }
            (3, 0) => zinc(u * 0.999, v * 0.999, 194),
            (4, 0) => {
                let c = shade(concrete_at(u, v, 195), 0.98 + grit * 0.10);
                mix(c, [0.28, 0.27, 0.24], ((0.30 - (1.0 - y)) * 1.6).max(0.0) * cloud(u, v, 30, 3, 196))
            }
            (5, 0) => {
                let worn = (cloud(u, v, 34, 4, 197) - 0.62) * 2.0;
                let edge = !(0.16..=0.84).contains(&y);
                let c = if edge { [0.73, 0.06, 0.06] } else { [0.93, 0.93, 0.91] };
                mix(c.map(|k| k + grit * 0.03), [0.45, 0.42, 0.38], worn)
            }
            (6, 0) => { let k = 0.41 + (cloud(u, v, 40, 4, 198) - 0.5) * 0.14 + grit * 0.03; [k * 0.98, k, k * 1.01] }
            _ => { let k = 0.30 + grit * 0.03; [k; 3] }
        };
        (c, 1.0)
    })
}

/// Plastic or paint on a signal's housing at a place of its cell: weathered from above, dust in
/// its lower corners, edges rubbed.
pub fn shell_at(x: f32, y: f32, rgb: [f32; 3], dirt: f32, seed: u32) -> [f32; 3] {
    let e = x.min(1.0 - x).min(y).min(1.0 - y);
    let wear = cloud(x * 0.999, y * 0.999, 5, 5, seed);
    let grain = blots(x * 0.999, y * 0.999, 120, 120, seed + 1) - 0.5;
    let light = rgb.iter().sum::<f32>() / 3.0;
    let mut c = shade(rgb, 1.0 + (wear - 0.5) * 0.22 + grain * 0.10);
    // (streaks the rain leaves)
    let run = blots(x * 0.999, y * 0.999, 46, 3, seed + 2);
    c = mix(c, if light > 0.3 { [0.36, 0.33, 0.28] } else { [0.24, 0.24, 0.23] }, dirt * (((run - 0.55) * 2.0).max(0.0) + y * 0.45 + (wear - 0.55).max(0.0) * 2.2));
    if e < 0.025 { c = mix(c, if light > 0.3 { [0.93, 0.80, 0.42].map(|k: f32| k.min(1.0)) } else { [0.30, 0.31, 0.32] }, 0.25) }
    c
}

/// Galvanised steel for a signal's posts at a place of its cell.
pub fn post_at(x: f32, y: f32, seed: u32) -> [f32; 3] {
    let c = zinc(x * 0.999, y * 0.999, seed);
    let run = blots(x * 0.999, y * 0.999, 30, 3, seed + 8);
    let c = mix(c, [0.34, 0.33, 0.31], ((run - 0.6) * 1.2).max(0.0));
    mix(c, [0.24, 0.225, 0.20], ((y - 0.88) / 0.12).clamp(0.0, 1.0) * 0.6)
}
