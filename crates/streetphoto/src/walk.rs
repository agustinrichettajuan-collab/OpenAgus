//! Footways: the paving at its real size, the kerb and the gutter in one picture, laid out as
//! OMSI's own footway textures are: the paving from u 0.187 (its outer edge) to the kerb, the
//! kerb's top up to 0.953, its face up to 0.995; the gutter in the first part, which those
//! leave empty.

use super::road::{laid_cobbles, turf};
use super::*;

/// The length of footway one picture covers (m): four lots.
pub const WALK_LEN: f32 = 34.64;
/// A lot's front (m).
const LOT: f32 = WALK_LEN / 4.0;

#[derive(Clone, Copy, Debug)]
pub struct Footway {
    pub paving: Walk,
    /// The footway's width (m).
    pub width: f32,
    /// A strip of grass lies between the kerb and the footway (the kerb is drawn apart).
    pub verge: bool,
    /// The width of the concrete gutter by the kerb (m).
    pub gutter: f32,
    /// The kerb is of granite (else concrete).
    pub granite: bool,
    pub seed: u32,
    pub px: (u32, u32),
}

/// One paving at a place: `d` from the kerb, `y` along.
fn paving(kind: usize, tint: f32, d: f32, y: f32, len: f32) -> C {
    match kind {
        // ribbed tiles: grey, yellowish, red
        0 => tone(tiles().rel(d, y, len, (0.0, 0.0)), 0.3, 1.15, [147.0, 143.0, 134.0]),
        1 => tone(tiles().rel(d, y, len, (0.5, 0.0)), 0.4, 1.15, [164.0, 153.0, 128.0]),
        2 => tone(tiles().rel(d, y, len, (0.0, 0.5)), 0.5, 1.1, [139.0, 96.0, 80.0]),
        // speckled granite tiles
        3 => tone(granite().rel(d, y, len, (0.0, 0.0)), 0.4, 1.2, [150.0, 145.0, 136.0]),
        // slabs
        4 => tone(slabs().rel(y, d, 1.0e9, (0.0, 0.0)), 0.4, 1.0, [150.0, 147.0, 140.0]),
        // smooth cement in panels, and old rough cement
        k => {
            let old = k == 6;
            let p = if old { concrete_used().rel(d, y, len, (tint, 0.3)) } else { cement().rel(d, y, len, (tint, 0.1)) };
            let mut c = tone(p, 0.4, if old { 0.8 } else { 1.2 }, if old { [140.0, 134.0, 124.0] } else { [161.0, 158.0, 150.0] });
            let (a, b) = ((y / 1.44).rem_euclid(1.0) * 1.44, (d / 1.3).rem_euclid(1.0) * 1.3);
            let j = a.min(1.44 - a).min(b.min(1.3 - b));
            c = scale(c, 1.0 - 0.45 * (1.0 - smooth(0.004, 0.018, j)));
            c
        }
    }
}

fn lot(f: &Footway, d: f32, y: f32) -> C {
    let len = WALK_LEN;
    let n = Noise(f.seed ^ 0x55);
    let i = (y / LOT).floor() as i32;
    let one = match f.paving {
        Walk::Tiles => Some(1),
        Walk::Cement => Some(5),
        Walk::Slabs => Some(4),
        _ => None,
    };
    // (no two lots side by side the same)
    const ORDER: [[usize; 4]; 4] = [[1, 5, 0, 6], [5, 3, 6, 2], [0, 6, 4, 5], [3, 1, 5, 0]];
    let kind = one.unwrap_or(ORDER[(f.seed % 4) as usize][i.rem_euclid(4) as usize]);
    let tint = n.cell(i, 1);
    let mut c = paving(kind, tint, d, y, len);
    c = scale(c, 0.93 + 0.14 * n.cell(i, 2));
    if one.is_none() {
        // the way in for the car: a strip of cement across the footway
        let at = (i as f32 + 0.25 + 0.5 * n.cell(i, 3)) * LOT;
        if n.cell(i, 4) < 0.6 && kind < 5 {
            let e = (y - at).abs() - 1.35;
            c = mix(c, paving(5, 0.4, d, y, len), 1.0 - smooth(-0.01, 0.01, e));
            c = scale(c, 1.0 - 0.4 * (1.0 - smooth(0.004, 0.02, e.abs())));
        }
        // the joint between one lot's and the next one's
        let j = away(y, (y / LOT).round() * LOT, len).abs() + (n.at(d, y, 0.15, len) - 0.5) * 0.015;
        c = scale(c, 1.0 - 0.5 * (1.0 - smooth(0.006, 0.022, j)));
    }
    // a place opened for a pipe and closed with cement
    let mut dice = Dice::new(f.seed, 91);
    for k in 0..3 {
        let (y0, d0) = (dice.next() * len, dice.within(0.5, (f.width - 0.4).max(0.6)));
        let (hy, hd) = (dice.within(0.25, 0.7), dice.within(0.25, 0.6));
        let w = (n.at(d, y, 0.12, len) - 0.5) * 0.022;
        let e = (away(y, y0, len).abs() - hy).max((d - d0).abs() - hd) + w;
        if e < 0.03 {
            let fill = tone(cement().rel(d, y, len, (0.3 * k as f32, 0.5)), 0.3, 1.0, [152.0, 149.0, 142.0]);
            c = mix(c, fill, 1.0 - smooth(-0.01, 0.01, e));
            c = scale(c, 1.0 - 0.25 * (1.0 - smooth(0.003, 0.02, e.abs())));
        }
    }
    c
}

fn trodden(d: f32, y: f32, width: f32, seed: u32) -> C {
    let len = WALK_LEN;
    let p = earth().rel(d, y, len, (0.1, 0.4));
    let c = tone(p, 0.45, 0.85, [148.0, 130.0, 104.0]);
    let n = Noise(seed ^ 0x99).rough(d, y, 1.2, len);
    let path = 1.0 - smooth(0.25, 0.7, (d - width * 0.55).abs() + (n - 0.5) * 0.6);
    mix(turf(d, y, len), c, path.max(smooth(0.62, 0.72, n)))
}

/// Concrete of a kerb or a gutter (or a kerb of granite).
fn cast(x: f32, y: f32, granite: bool, seed: u32, to: C) -> C {
    let len = WALK_LEN;
    let p = if granite { super::granite().rel(x * 2.0, y * 1.0, len, (0.3, 0.2)) } else { concrete_used().rel(x * 1.5, y, len, (0.4, 0.2)) };
    let n = Noise(seed ^ 0x33);
    let c = tone(p, 0.35, if granite { 0.8 } else { 0.9 }, to);
    scale(c, 0.86 + 0.28 * n.rough(x, y, 1.3, len))
}

/// The footway's picture.
pub fn footway(f: &Footway) -> RgbImage {
    let (w, h) = f.px;
    let len = WALK_LEN;
    let width = f.width.max(0.5);
    let n = Noise(f.seed ^ 0x1234);
    // (kerbstones one after another; poured kerbs have a joint every few metres)
    let stone = if f.granite { len / 30.0 } else { len / 8.0 };
    let kerb: C = if f.granite { [142.0, 140.0, 136.0] } else { [172.0, 168.0, 157.0] };
    draw(w, h, |px, py| {
        // (the kerb and the paving are laid with the road's way running up the picture)
        let y = (py as f32 + 0.5) / h as f32 * len;
        let joint = away(y, (y / stone).round() * stone, len).abs();
        let cut = 1.0 - 0.5 * (1.0 - smooth(0.006, 0.02, joint));
            let u = (px as f32 + 0.5) / w as f32;
            pixel(if f.paving == Walk::Dirt && u > 0.900 {
                turf((0.953 - u) * 4.0, y, len)
            } else if u < 0.187 {
                // the gutter: from the roadway's side (u 0) to the kerb's foot
                let t = (u / 0.18).clamp(0.0, 1.0);
                let x = t * f.gutter.max(0.3);
                let c = cast(x, y, false, f.seed, [150.0, 146.0, 136.0]);
                let dirt = smooth(0.45, 1.0, t + (n.rough(x, y, 0.8, len) - 0.5) * 0.7);
                let c = mix(c, tone(earth().rel(x, y, len, (0.0, 0.0)), 0.3, 0.7, [92.0, 85.0, 74.0]), dirt * 0.6);
                scale(c, cut * (1.0 - 0.45 * (1.0 - smooth(0.0, 0.05, t + (n.at(3.0, y, 0.2, len) - 0.5) * 0.04))))
            } else if u > 0.953 {
                // the kerb's face, blackened by the tyres and dirty at its foot
                let t = ((u - 0.953) / 0.042).clamp(0.0, 1.0);
                let c = scale(cast(t * 0.15, y, f.granite, f.seed, kerb), cut * (0.9 - 0.32 * t));
                let rub = smooth(0.55, 0.75, n.rough(t, y, 2.2, len)) * 0.35;
                scale(c, 1.0 - rub * (1.0 - (t - 0.35).abs()))
            } else {
                // d: from the kerb's edge (the footway's, past a strip of grass)
                let (d, top) = if f.verge {
                    if u > 0.900 { ((0.953 - u) / 0.053 * 0.2, 1.0) } else { ((0.900 - u) / 0.713 * width, -1.0) }
                } else {
                    ((0.953 - u) / 0.766 * width, 0.15)
                };
                if d < top {
                    let c = scale(cast(d, y, f.granite, f.seed, kerb), cut);
                    let back = if f.verge { 1.0 } else { 1.0 - 0.4 * smooth(top - 0.02, top, d) };
                    scale(c, back * (0.92 + 0.08 * smooth(0.0, 0.03, d)))
                } else {
                    let d = if f.verge { d } else { d - 0.15 };
                    let c = match f.paving {
                        Walk::Sett => tone(laid_cobbles(d, y, len, f.seed), 0.45, 1.1, [122.0, 118.0, 111.0]),
                        Walk::Dirt => trodden(d, y, width, f.seed),
                        _ => lot(f, d, y),
                    };
                    let slow = n.rough(d, y, 2.6, len);
                    let c = scale(c, 0.9 + 0.2 * slow);
                    // (moss and dust along the walls)
                    let wall = 1.0 - smooth(0.0, 0.45, width - d + (n.rough(d, y, 0.6, len) - 0.5) * 0.5);
                    if f.paving == Walk::Dirt { c } else { scale(c, 1.0 - 0.18 * wall) }
                }
            })
    })
}

/// The strip of grass between a kerb and a footway (or a boulevard's): `across` by `along`
/// metres of it.
pub fn verge(across: f32, along: f32, px: (u32, u32)) -> RgbImage {
    let mut img = RgbImage::new(px.0, px.1);
    let bare = Noise(4242);
    let m = across * 0.2;
    for py in 0..px.1 {
        let y = (py as f32 + 0.5) / px.1 as f32 * along;
        for q in 0..px.0 {
            let x = (q as f32 + 0.5) / px.0 as f32 * across;
            let at = |x: f32| {
                let t = smooth(0.66, 0.8, bare.rough(x, y, 1.5, along));
                mix(turf(x, y, along), tone(earth().rel(x, y, along, (0.0, 0.0)), 0.45, 0.8, [128.0, 112.0, 88.0]), t * 0.8)
            };
            let c = if x < m { mix(at(x + across), at(x), smooth(0.0, m, x)) } else { at(x) };
            img.put_pixel(q, py, pixel(c));
        }
    }
    img
}

/// Cement in panels, `size` metres square, running on into itself both ways.
pub fn cement_square(size: f32, px: u32) -> RgbImage {
    let n = Noise(909);
    RgbImage::from_fn(px, px, |x, y| {
        let (x, y) = ((x as f32 + 0.5) / px as f32 * size, (y as f32 + 0.5) / px as f32 * size);
        let c = tone(cement().at(x / size, y / size).map(|v| v / 85.0), 0.3, 1.1, [158.0, 155.0, 147.0]);
        let panel = size / 3.0;
        let j = |a: f32| { let r = a.rem_euclid(panel); r.min(panel - r) };
        let line = 1.0 - smooth(0.004, 0.018, j(x).min(j(y)));
        pixel(scale(c, (1.0 - 0.4 * line) * (0.94 + 0.12 * n.at(0.0, y, 1.0, size))))
    })
}

/// Concrete out in the weather for years, `size` metres square, running on into itself both
/// ways: bare, or painted `coat` once, the paint faded and come off in flakes.
pub fn weathered(coat: Option<[f32; 3]>, size: f32, px: u32) -> RgbImage {
    let n = |k: u32| Noise(5150 + k * 77);
    // (its margin laid over the other side, so the sides meet)
    let m = size * 0.15;
    let at = |x: f32, y: f32| -> C {
        let old = tone(concrete_used().rel(x, y, size, (0.2, 0.55)), 0.4, 1.15, [139.0, 134.0, 124.0]);
        let mut c = scale(old, 0.86 + 0.28 * n(1).rough(x, y, 0.7, size));
        if let Some(coat) = coat {
            let grain = concrete_used().rel(x, y, size, (0.7, 0.1));
            let g = (grain[0] + grain[1] + grain[2]) / 3.0;
            // (greyed by the sun)
            let grey = (coat[0] + coat[1] + coat[2]) / 3.0;
            let ink = coat.map(|v| (v * 0.46 + grey * 0.40 + 0.09) * 205.0 * (0.8 + 0.2 * g) * (0.86 + 0.28 * n(2).rough(x, y, 0.5, size)));
            let flakes = 0.42 * n(3).rough(x, y, 0.3, size) + 0.4 * n(4).rough(x, y, 0.07, size) + 0.18 * g * 0.5;
            let on = (1.0 - smooth(0.55, 0.61, flakes)) * (0.8 + 0.2 * n(7).rough(x, y, 0.35, size));
            c = mix(c, ink, on);
        }
        // (rain has run down it)
        let run = smooth(0.55, 0.85, n(5).at(x, 0.0, 0.11, size)) * n(6).at(x, y, 0.8, size);
        scale(c, 1.0 - 0.3 * run)
    };
    draw(px, px, |q, p| {
        let (x, y) = ((q as f32 + 0.5) / px as f32 * size, (p as f32 + 0.5) / px as f32 * size);
        pixel(if x < m { mix(at(x + size, y), at(x, y), smooth(0.0, m, x)) } else { at(x, y) })
    })
}
