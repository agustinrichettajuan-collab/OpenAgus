//! Speed humps, raised crossings and dips: a piece of road of its own (as a pedestrian
//! crossing's is, see [`crate::crossing_insert`]) whose roadway rises or sinks across its
//! middle. The surface itself does, so the wheels of a bus go over it, and the AI's lanes go up
//! and down with it.

use super::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shape {
    /// Rounded, with painted bars up both its sides.
    Hump,
    /// Flat on top, with a zebra crossing on it.
    Table,
    /// Sunk, in concrete: the water's way across a street.
    Dip,
}

impl Shape {
    pub const ALL: [Shape; 3] = [Shape::Hump, Shape::Table, Shape::Dip];

    fn word(self) -> &'static str {
        match self {
            Shape::Hump => "hump",
            Shape::Table => "table",
            Shape::Dip => "dip",
        }
    }
}

/// What it is and how high it rises, or how deep it goes (m).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Hump {
    pub shape: Shape,
    pub high: f64,
}

/// How high or deep they may be (m).
pub const HEIGHTS: std::ops::RangeInclusive<f64> = 0.03..=0.12;

impl Hump {
    pub fn new(shape: Shape) -> Hump {
        Hump { shape, high: if shape == Shape::Table { 0.09 } else { 0.07 } }
    }

    pub(super) fn words(&self) -> String {
        format!(" hump={}:{:.3}", self.shape.word(), self.high)
    }

    pub(super) fn read(v: &str) -> Option<Hump> {
        let (s, h) = v.split_once(':')?;
        Some(Hump { shape: Shape::ALL.into_iter().find(|x| x.word() == s)?, high: h.parse().ok()? })
    }

    /// Half its length along the road (m).
    fn half(&self) -> f64 {
        match self.shape {
            Shape::Hump => 1.85,
            Shape::Table => 2.75,
            Shape::Dip => 1.6,
        }
    }

    /// How far the roadway is off its height `along` m from the middle.
    pub fn rise(&self, along: f64) -> f64 {
        let (a, l) = (along.abs(), self.half());
        if a >= l {
            return 0.0;
        }
        let wave = |t: f64| 0.5 + 0.5 * (t * std::f64::consts::PI).cos();
        match self.shape {
            Shape::Hump => self.high * wave(a / l),
            // (a ramp of a little over a metre up to the flat top)
            Shape::Table => self.high * if a < 1.6 { 1.0 } else { wave((a - 1.6) / (l - 1.6)) },
            Shape::Dip => -self.high * wave(a / l),
        }
    }

    /// Paint it, and bend the roadway, its paint and the lanes on it.
    pub(super) fn shape(&self, mesh: &mut Mesh, recs: &mut Vec<PathRec>, plate: &PlateFrame, tex_dir: &Path) {
        let Some(g) = plate.arms.first() else { return };
        let (d, r) = (roads::dir(g.out), roads::right(g.out));
        let flat = |name: &str, c: [u8; 3]| {
            let p = tex_dir.join(name);
            if !p.exists() {
                let _ = image::RgbaImage::from_fn(16, 16, |x, y| { let k = ((x * 7 + y * 5) % 11) as i16 - 5; image::Rgba([(c[0] as i16 + k) as u8, (c[1] as i16 + k) as u8, (c[2] as i16 + k) as u8, 255]) }).save(&p);
            }
            p
        };
        match self.shape {
            Shape::Hump => {
                let mat = mesh.material(Some(flat("om_hump_yellow.png", [226, 178, 38])));
                let mut x = -g.left_w + 0.35;
                while x < g.right_w - 0.3 {
                    // (bars up the one side and, set over by half, down the other)
                    mesh.paint_strip(r * x - d * (self.half() - 0.1), r * x - d * 0.12, 0.45, mat);
                    if x + 0.5 < g.right_w - 0.25 {
                        mesh.paint_strip(r * (x + 0.5) + d * 0.12, r * (x + 0.5) + d * (self.half() - 0.1), 0.45, mat);
                    }
                    x += 1.0;
                }
            }
            Shape::Table => {}
            Shape::Dip => {
                let mat = mesh.material(Some(flat("om_dip_concrete.png", [150, 147, 139])));
                mesh.paint_strip(-r * g.left_w, r * g.right_w, self.half() * 2.0, mat);
            }
        }
        // the roadway's height, level or on a slope
        let ends: Vec<(f64, f64)> = plate.arms.iter().map(|g| (g.end.truncate().dot(d), g.end.z + g.road_z)).collect();
        let base = |s: f64| match ends[..] {
            [(a, za), (b, zb), ..] if (b - a).abs() > 0.1 => za + (zb - za) * ((s - a) / (b - a)),
            _ => ends[0].1,
        };
        let (l, step) = (self.half(), 0.185);
        let n = (l * 2.0 / step).round() as usize;
        let cuts: Vec<f64> = (0..=n).map(|i| -l + 2.0 * l * i as f64 / n as f64).collect();
        let slab = |s: f64| cuts.iter().filter(|c| s > **c + 1e-9).count();
        let along = |p: DVec3| p.truncate().dot(d);
        for (idx, mat) in std::mem::take(&mut mesh.tris) {
            let corners: Vec<signals::Corner> = idx.iter().map(|i| { let v = mesh.verts[*i]; (DVec3::from(v.0), DVec3::from(v.1), DVec2::from(v.2)) }).collect();
            let on = |c: &signals::Corner| c.0.z <= base(along(c.0)) + 0.03;
            let (lo, hi) = corners.iter().fold((f64::MAX, f64::MIN), |(a, b), c| (a.min(along(c.0)), b.max(along(c.0))));
            // (the footways, and what lies clear of it, stay as they are)
            if !corners.iter().any(on) || hi <= -l || lo >= l {
                mesh.tris.push((idx, mat));
                continue;
            }
            for k in slab(lo + 1e-7)..=slab(hi - 1e-7) {
                let mut poly = corners.clone();
                if k > 0 {
                    poly = signals::clip(&poly, DVec2::ZERO, d, cuts[k - 1], true);
                }
                if k < cuts.len() && poly.len() >= 3 {
                    poly = signals::clip(&poly, DVec2::ZERO, d, cuts[k], false);
                }
                if poly.len() < 3 {
                    continue;
                }
                let first = mesh.verts.len();
                for c in &poly {
                    let s = along(c.0);
                    let (mut p, mut nrm) = (c.0, c.1);
                    if on(c) {
                        p.z += self.rise(s);
                        if nrm.z > 0.7 {
                            let slope = (self.rise(s + 0.02) - self.rise(s - 0.02)) / 0.04;
                            nrm = (nrm - (d * slope).extend(0.0)).normalize();
                        }
                    }
                    mesh.verts.push((p.to_array(), nrm.to_array(), c.2.to_array()));
                }
                for n in 1..poly.len() - 1 {
                    mesh.tris.push(([first, first + n, first + n + 1], mat));
                }
            }
        }
        // the lanes over it
        for rec in std::mem::take(recs) {
            let at = |t: f64| rec.seg.point(rec.seg.length * t).dot(d);
            let z = |t: f64| rec.z0 + (rec.z1 - rec.z0) * t;
            let flat = (0..=20).all(|i| { let t = i as f64 / 20.0; self.rise(at(t)).abs() < 1e-9 || z(t) > base(at(t)) + 0.06 });
            if flat {
                recs.push(rec);
                continue;
            }
            let n = (rec.seg.length / 0.4).ceil().max(1.0) as usize;
            for i in 0..n {
                let (a, b) = (i as f64 / n as f64, (i + 1) as f64 / n as f64);
                recs.push(PathRec { seg: rec.seg.piece(rec.seg.length * a, rec.seg.length * b), z0: z(a) + self.rise(at(a)), z1: z(b) + self.rise(at(b)), ..rec });
            }
        }
    }
}
