//! Roadways: the surface, what use has done to it, and the paint.

use super::*;

/// A lane as the picture needs it: its middle (m from the roadway's left edge) and width.
#[derive(Clone, Copy, Debug)]
pub struct Lane {
    pub x: f32,
    pub width: f32,
}

/// A line painted along the road.
#[derive(Clone, Copy, Debug)]
pub struct Paint {
    /// Its middle (m from the left edge) and width.
    pub x: f32,
    pub width: f32,
    pub color: [u8; 3],
    /// A dashed line's dash and the length after which it comes again (m).
    pub dash: Option<(f32, f32)>,
}

#[derive(Clone, Debug)]
pub struct Roadway {
    pub surface: Road,
    /// Kerb to kerb, and the length of road one picture covers (m).
    pub width: f32,
    pub len: f32,
    pub lanes: Vec<Lane>,
    pub paint: Vec<Paint>,
    /// How worn the paint is: 0 fresh, 1 all but gone.
    pub wear: f32,
    pub seed: u32,
    /// The picture's size.
    pub px: (u32, u32),
}

/// A place dug up and filled again: its middle, half sizes, how dark, and its noise.
struct Trench {
    x: f32,
    y: f32,
    hx: f32,
    hy: f32,
    dark: f32,
    seed: u32,
}

/// A crack sealed with tar: across the road, wandering.
struct Seam {
    /// Across the road at `at`, or along it.
    across: bool,
    at: f32,
    from: f32,
    to: f32,
    width: f32,
    seed: u32,
}

struct Ground {
    surface: Road,
    width: f32,
    len: f32,
    lanes: Vec<Lane>,
    seed: u32,
    trenches: Vec<Trench>,
    seams: Vec<Seam>,
    /// Concrete: the joints across the road, and along it.
    slab_len: f32,
    slab_x: Vec<f32>,
    /// The road has kerbs at its edges (a junction's middle has none).
    edges: bool,
}

impl Ground {
    fn new(surface: Road, width: f32, len: f32, lanes: &[Lane], seed: u32, edges: bool) -> Ground {
        let mut d = Dice::new(seed, 7);
        let mut trenches = Vec::new();
        let area = width * len;
        let many = match surface {
            // (a junction's middle comes again every few metres: nothing on it to be told by)
            _ if !edges => 0.0,
            Road::Asphalt => area / 260.0,
            Road::AsphaltOld => area / 105.0,
            Road::Concrete => area / 300.0,
            Road::Sett => area / 200.0,
            Road::Dirt => 0.0,
        };
        let many = if many > 0.0 { (many + d.next() * 0.8).floor() as usize } else { 0 };
        for k in 0..many {
            // (a service trench runs across the road or along it, a repair is a rectangle)
            let (hx, hy) = match k % 3 {
                0 => (width * d.within(0.1, 0.24), d.within(0.3, 0.45)),
                1 => (d.within(0.35, 0.5), d.within(1.5, 3.5)),
                _ => (d.within(0.5, 1.1), d.within(0.5, 1.4)),
            };
            let x = if k % 3 == 0 { if d.next() < 0.5 { hx } else { width - hx } } else { d.within(0.4 + hx, (width - 0.4 - hx).max(0.5 + hx)) };
            trenches.push(Trench { x, y: d.next() * len, hx, hy, dark: d.within(0.82, 1.08), seed: seed.wrapping_add(k as u32 * 977) });
        }
        let mut seams = Vec::new();
        let n = match surface {
            _ if !edges => 0,
            Road::AsphaltOld => (area / 60.0) as usize,
            Road::Asphalt => (area / 110.0) as usize,
            Road::Concrete => (area / 90.0) as usize,
            _ => 0,
        };
        for k in 0..n {
            let across = d.next() < 0.55;
            let (from, to) = if across {
                let a = d.within(0.0, width * 0.6);
                (a, a + d.within(width * 0.2, width * 0.6))
            } else {
                let a = d.next() * len;
                (a, a + d.within(2.0, 6.0))
            };
            let at = if across { d.next() * len } else { d.within(0.5, width - 0.5) };
            seams.push(Seam { across, at, from, to, width: d.within(0.012, 0.03), seed: seed.wrapping_add(4001 + k as u32 * 31) });
        }
        // (slabs: about as long as a lorry's axles stand apart, as wide as a lane)
        let n = (len / 5.0).round().max(1.0);
        let k = (width / 3.7).round().max(1.0) as usize;
        let slab_x = (1..k).map(|i| width * i as f32 / k as f32).collect();
        Ground { surface, width, len, lanes: lanes.to_vec(), seed, trenches, seams, slab_len: len / n, slab_x, edges }
    }

    fn noise(&self, k: u32) -> Noise {
        Noise(self.seed.wrapping_mul(0x0100_0193) ^ k.wrapping_mul(0x9E37_79B9))
    }

    /// Two samples of a photograph, one or the other by a slow noise: what it shows once does
    /// not come again every few metres.
    fn blend(&self, p: &Photo, x: f32, y: f32, k: u32) -> C {
        let a = p.rel(x, y, self.len, (0.13, 0.31));
        let b = p.rel(self.width * 1.7 - x, y, self.len, (0.47 + k as f32 * 0.21, 0.72));
        let t = smooth(0.42, 0.58, self.noise(100 + k).at(x, y, 1.9, self.len));
        mix(a, b, t)
    }

    /// How much a place is run over: 1 in the wheels' tracks, 0 between them; and how near the
    /// middle of a lane, where oil drips.
    fn wheels(&self, x: f32) -> (f32, f32) {
        let (mut track, mut drip) = (0.0f32, 0.0f32);
        for l in &self.lanes {
            let dx = (x - l.x).abs();
            track = track.max(1.0 - smooth(0.12, 0.5, (dx - 0.85).abs()));
            drip = drip.max(1.0 - smooth(0.05, 0.45, dx));
        }
        (track, drip)
    }

    fn colour(&self, x: f32, y: f32) -> C {
        let len = self.len;
        let slow = self.noise(1).rough(x, y, 4.0, len);
        let (track, drip) = self.wheels(x);
        let along = self.noise(2).rough(x * 4.0, y, 5.0, len);
        // (what the road has seen, from a photograph of thirty metres of one)
        let seen = {
            // (a short stretch of road shows it smaller, and fainter)
            let across = if len < 12.0 { len } else { 30.0 };
            let c = asphalt_above().at(x / across + self.seed as f32 * 0.137, y / len.max(1.0));
            1.0 + ((c[0] + c[1] + c[2]) / (asphalt_above().mean.iter().sum::<f32>()) - 1.0) * if len < 12.0 { 0.4 } else { 1.0 }
        };
        let mut c = match self.surface {
            Road::Asphalt | Road::AsphaltOld => {
                let old = self.surface == Road::AsphaltOld;
                let to = if old { [112.0, 110.0, 105.0] } else { [84.0, 84.0, 84.0] };
                let rough = self.blend(asphalt_cracked(), x, y, 0);
                let fine = self.blend(asphalt_smooth(), x, y, 3);
                // (cracks come and go: old asphalt is cracked all over, newer in places)
                let t = if old { 1.0 - 0.45 * smooth(0.45, 0.7, slow) } else { smooth(0.55, 0.75, slow) * 0.8 };
                // (a crack is much darker than the stone about it; the stone's grain itself is
                // kept either way)
                let grain = tone(rough, 0.35, 0.95, to);
                let plain = tone([rough[0].max(0.8), rough[1].max(0.8), rough[2].max(0.8)], 0.3, 0.8, scale(to, 0.99));
                let mut c = mix(plain, grain, t);
                let f = (fine[0] + fine[1] + fine[2]) / 3.0;
                c = scale(c, 1.0 + (f - 1.0) * 0.6);
                c = scale(c, 1.0 + (seen - 1.0) * 0.8);
                c = scale(c, 0.93 + 0.14 * slow);
                c = scale(c, 1.0 + track * if old { 0.03 } else { -0.03 });
                scale(c, 1.0 - drip * 0.13 * smooth(0.3, 0.75, along))
            }
            Road::Concrete => self.concrete(x, y, track, drip, along, seen, slow),
            Road::Sett => {
                let p = laid_cobbles(x, y, len, self.seed);
                let mut c = tone(p, 0.4, 1.1, [112.0, 109.0, 104.0]);
                c = scale(c, 0.9 + 0.2 * slow);
                c = scale(c, 1.0 + track * 0.09);
                scale(c, 1.0 - drip * 0.12 * smooth(0.35, 0.75, along))
            }
            Road::Dirt => {
                let p = self.blend(earth(), x, y, 0);
                let base = tone(p, 0.45, 0.8, [146.0, 127.0, 102.0]);
                // (pressed and pale in the tracks, dark and damp in the low places)
                let wet = smooth(0.6, 0.72, self.noise(5).rough(x, y, 2.6, len) + (self.noise(15).rough(x, y, 0.25, len) - 0.5) * 0.18);
                let mut c = scale(base, 0.9 + 0.2 * slow);
                c = scale(c, 1.0 + track * 0.1);
                c = mix(c, scale(tone(p, 0.35, 0.5, [104.0, 90.0, 72.0]), 1.0), wet * 0.42);
                // (grass creeps in from the sides, and between the tracks)
                let edge = x.min(self.width - x);
                let n = self.noise(6).rough(x, y, 1.1, len) * 0.65 + self.noise(16).rough(x, y, 0.12, len) * 0.35;
                let g = if self.edges { (1.0 - smooth(0.25, 0.6, edge + (n - 0.5) * 1.5)).max(drip * smooth(0.56, 0.62, n) * 0.75) } else { 0.0 };
                mix(c, turf(x, y, len), g.clamp(0.0, 1.0))
            }
        };
        c = self.dug_up(c, x, y);
        c = self.sealed(c, x, y);
        // the dust and dirt that gather along the kerbs
        if self.edges && self.surface != Road::Dirt {
            let edge = x.min(self.width - x);
            let n = self.noise(8).rough(x, y, 0.9, len);
            let t = (1.0 - smooth(0.0, 0.7, edge + (n - 0.5) * 0.7)) * 0.5;
            c = mix(c, tone(earth().rel(x, y, len, (0.0, 0.0)), 0.3, 0.7, [98.0, 91.0, 80.0]), t);
        }
        c
    }

    #[allow(clippy::too_many_arguments)]
    fn concrete(&self, x: f32, y: f32, track: f32, drip: f32, along: f32, seen: f32, slow: f32) -> C {
        let len = self.len;
        let to = [158.0, 152.0, 141.0];
        let row = (y / self.slab_len).floor();
        let col = self.slab_x.iter().filter(|s| **s < x).count();
        let die = |k: i32| self.noise(20).cell(col as i32 * 7 + k, row as i32);
        // (each slab from its own part of the photograph, a little lighter or darker)
        let p = concrete_used().rel(x, y, len, (die(1), die(2)));
        let mut c = tone(p, 0.45, 0.85, scale(to, 0.93 + 0.14 * die(3)));
        // (a slab broken by the lorries here and there)
        if die(4) < 0.14 {
            let q = concrete_broken().rel(x, y, len, (die(5), die(6)));
            c = mix(c, tone(q, 0.4, 1.0, scale(to, 0.95)), smooth(0.35, 0.55, self.noise(9).rough(x, y, 2.4, len)));
        }
        c = scale(c, 1.0 + (seen - 1.0) * 0.55);
        c = scale(c, 0.93 + 0.14 * slow);
        c = scale(c, 1.0 - track * 0.09);
        c = scale(c, 1.0 - drip * 0.2 * smooth(0.3, 0.7, along));
        // the joints: tar run along them, thicker and thinner, spread by the wheels
        let yj = away(y, (y / self.slab_len).round() * self.slab_len, len).abs();
        let xj = self.slab_x.iter().map(|s| (x - s).abs()).fold(f32::MAX, f32::min);
        let n = self.noise(10);
        let wob = |a: f32, b: f32| (n.at(a, b, 0.22, len) - 0.5) * 0.035 + (n.at(a + 9.0, b, 0.06, len) - 0.5) * 0.016;
        let tar = |d: f32, w: f32| 1.0 - smooth(w, w + 0.02, d);
        let gone = smooth(0.7, 0.8, self.noise(11).at(x, y, 1.6, len));
        let t = tar(yj + wob(x, y), 0.024).max(tar(xj + wob(x, y), 0.02)) * (1.0 - gone * 0.7);
        let tarred = scale([52.0, 50.0, 48.0], 0.8 + 0.4 * self.noise(12).at(x, y, 0.05, len));
        c = mix(c, tarred, t * 0.92);
        // (dirt either side of them)
        scale(c, 1.0 - 0.1 * (1.0 - smooth(0.03, 0.22, yj.min(xj))))
    }

    fn dug_up(&self, mut c: C, x: f32, y: f32) -> C {
        for t in &self.trenches {
            let n = Noise(t.seed);
            let j = |a: f32| (n.at(a, 0.0, 0.9, 1000.0) - 0.5) * 0.05 + (n.at(a + 50.0, 0.0, 0.06, 1000.0) - 0.5) * 0.018;
            let (dx, dy) = ((x - t.x).abs() - t.hx, away(y, t.y, self.len).abs() - t.hy);
            if dx > 0.2 || dy > 0.2 {
                continue;
            }
            let side = away(y, t.y, self.len);
            let d = (dx + j(side + 20.0)).max(dy + j(x + if side > 0.0 { 40.0 } else { 0.0 }));
            let t_in = 1.0 - smooth(-0.012, 0.012, d);
            if t_in > 0.0 || d < 0.05 {
                // (on concrete a repair is asphalt or new, paler concrete)
                let pale = self.surface == Road::Concrete && n.cell(3, 3) < 0.4;
                let p = asphalt_smooth().rel(x, y, self.len, (n.cell(1, 1), n.cell(1, 2)));
                let q = asphalt_cracked().rel(x, y, self.len, (n.cell(2, 1), n.cell(2, 2)));
                let fill = if pale {
                    tone(cement().rel(x, y, self.len, (0.2, 0.1)), 0.3, 0.8, [172.0, 168.0, 160.0])
                } else {
                    let g = (q[0].max(0.75) + q[1].max(0.75) + q[2].max(0.75)) / 3.0;
                    scale(tone(p, 0.25, 0.7, scale([92.0, 91.0, 89.0], t.dark)), (0.35 + 0.65 * g) * (0.88 + 0.24 * self.noise(21).rough(x, y, 1.1, self.len)))
                };
                c = mix(c, fill, t_in);
                // the seam round it
                let e = 1.0 - smooth(0.004, 0.022, (d + (n.at(x + y, y, 0.1, self.len) - 0.5) * 0.012).abs());
                c = scale(c, 1.0 - e * (0.12 + 0.3 * n.at(x + y, y, 0.7, self.len)));
            }
        }
        c
    }

    /// Dug up after the lines were painted?
    fn dug_since(&self, x: f32, y: f32) -> bool {
        self.trenches.iter().enumerate().any(|(k, t)| k % 2 == 0 && (x - t.x).abs() < t.hx && away(y, t.y, self.len).abs() < t.hy)
    }

    fn sealed(&self, mut c: C, x: f32, y: f32) -> C {
        for s in &self.seams {
            let n = Noise(s.seed);
            let (a, off) = if s.across { (x, away(y, s.at, self.len)) } else { (s.from + (y - s.from).rem_euclid(self.len), x - s.at) };
            if a < s.from || a > s.to || off.abs() > 0.6 {
                continue;
            }
            let way = (n.at(a, 0.0, 1.3, 1000.0) - 0.5) * 0.7 + (n.at(a, 7.0, 0.3, 1000.0) - 0.5) * 0.16 + (n.at(a, 9.0, 0.07, 1000.0) - 0.5) * 0.03;
            let ends = smooth(0.0, 0.4, (a - s.from).min(s.to - a));
            let w = s.width * (0.5 + n.at(a, 3.0, 0.2, 1000.0)) * ends;
            let t = 1.0 - smooth(w, w + 0.012, (off - way).abs());
            if t > 0.0 {
                c = mix(c, [46.0, 45.0, 44.0], t * 0.85);
            }
        }
        c
    }
}

/// Cobbles in their rows, each few rows shifted along: the same stones do not stand over each
/// other all the way.
pub(crate) fn laid_cobbles(x: f32, y: f32, len: f32, seed: u32) -> C {
    let p = cobbles();
    let n = (len / p.size).round().max(1.0);
    let v = y / len * n;
    // (the picture's rows part a little under its top)
    let band = (v - 0.0725).floor().rem_euclid(n) as i32;
    let k = Noise(seed ^ 0x77);
    let u = x / p.size + k.cell(band, 5);
    let c = p.at(if k.cell(band, 6) < 0.5 { u } else { -u }, v);
    [c[0] / p.mean[0], c[1] / p.mean[1], c[2] / p.mean[2]]
}

/// Grass by the road, greener than the photograph's end of summer.
pub(crate) fn turf(x: f32, y: f32, len: f32) -> C {
    let p = grass().rel(x, y, len, (0.2, 0.6));
    let c = tone(p, 1.0, 1.1, [90.0, 99.0, 58.0]);
    let n = Noise(77).rough(x, y, 1.7, len);
    scale(c, 0.88 + 0.24 * n)
}

/// The roadway's picture.
pub fn roadway(r: &Roadway) -> RgbImage {
    let g = Ground::new(r.surface, r.width.max(1.0), r.len.max(1.0), &r.lanes, r.seed, true);
    let (w, h) = r.px;
    let fine = g.noise(30);
    let slow = g.noise(31);
    draw(w, h, |px, py| {
            let y = (py as f32 + 0.5) / h as f32 * g.len;
            let x = (px as f32 + 0.5) / w as f32 * g.width;
            let mut c = g.colour(x, y);
            for p in &r.paint {
                let half = g.width / w as f32 * 0.5;
                let cover = ((x + half).min(p.x + p.width * 0.5) - (x - half).max(p.x - p.width * 0.5)) / (2.0 * half);
                if cover <= 0.0 || g.dug_since(x, y) {
                    continue;
                }
                let ends = match p.dash {
                    None => 1.0,
                    Some((dash, period)) => {
                        let period = g.len / (g.len / period.max(0.5)).round().max(1.0);
                        let a = y.rem_euclid(period);
                        let rag = (fine.at(x, y, 0.07, g.len) - 0.5) * 0.08;
                        smooth(-0.01, 0.02, a + rag * 0.5) * (1.0 - smooth(dash - 0.02, dash + 0.01, a + rag))
                    }
                };
                // (worn through first where the stone stands out, and in whole stretches)
                let stone = {
                    let q = asphalt_cracked().rel(x, y, g.len, (0.13, 0.31));
                    (q[0] + q[1] + q[2]) / 3.0
                };
                let (track, _) = g.wheels(x);
                let n = 0.45 * fine.rough(x, y, 0.12, g.len) + 0.35 * slow.rough(x, y, 1.6, g.len) + 0.2 * (stone - 0.5).clamp(0.0, 1.0);
                let worn = (r.wear + track * 0.12).clamp(0.0, 1.0);
                let left = smooth(worn - 0.08, worn + 0.08, n + 0.05);
                let t = cover.min(1.0) * ends * left * (0.93 - 0.22 * worn);
                let grime = 0.88 + 0.16 * slow.at(x, y, 0.6, g.len);
                let ink = [p.color[0] as f32 * grime, p.color[1] as f32 * grime, p.color[2] as f32 * grime];
                c = mix(c, ink, t.clamp(0.0, 1.0));
            }
            pixel(c)
    })
}

/// The surface alone, `size` metres square, running on into itself both ways: for a junction's
/// middle.
pub fn plain(surface: Road, size: f32, px: u32) -> RgbImage {
    // (drawn larger, its margin laid over the other side so the sides meet)
    let m = size * 0.12;
    let g = Ground::new(surface, size + m, size, &[], 11, false);
    let at = |x: f32, y: f32| g.colour(x, y);
    draw(px, px, |q, py| {
        let y = (py as f32 + 0.5) / px as f32 * size;
        let x = (q as f32 + 0.5) / px as f32 * size;
        pixel(if x < m { mix(at(x + size, y), at(x, y), smooth(0.0, m, x)) } else { at(x, y) })
    })
}
