//! What a picture from the air says about a street: how wide its roadway is, whether a
//! boulevard parts it, what it is paved with, how far the picture lies off the map.
//!
//! Cut across every metre or so, a street shows cars, shadows and trees here and there; the
//! middle colour of all the cuts at each distance from the line shows none of them, only what
//! runs along: roadway, gutter, grass, boulevard. On that one cut the roadway is the stretch
//! round the line that keeps its brightness and its tint.

use glam::DVec2;

/// What a street shows.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Seen {
    /// The roadway (m, kerb to kerb; without the boulevard).
    pub width: f64,
    /// The boulevard's width, where one parts the roadway of a street drawn as one line.
    pub boulevard: Option<f64>,
    /// How far right of the line its middle lies (m).
    pub offset: f64,
    pub paved: Paved,
    /// Metres of street looked at.
    pub length: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Paved {
    /// Not told for sure.
    Unknown,
    Asphalt,
    Concrete,
    Earth,
}

/// How far each side a cut reaches, and its step (m).
const REACH: f64 = 19.0;
const STEP: f64 = 0.25;
/// The least cuts a street is judged from.
const LEAST: usize = 14;

/// The middle cut of a street: brightness and tint at each step from `-REACH`.
pub struct Cut {
    at: Vec<[f64; 3]>,
    cuts: usize,
}

fn median(v: &mut [f64]) -> f64 {
    v.sort_by(f64::total_cmp);
    v[v.len() / 2]
}

fn light(c: [f64; 3]) -> f64 {
    (c[0] + c[1] + c[2]) / 3.0
}

/// How warm: earth and dry grass are, asphalt is not.
fn tint(c: [f64; 3]) -> f64 {
    (c[0] - c[2]) / c[0].max(30.0)
}

impl Cut {
    /// Of the line `pts`, its ends (`clear` m, where the corners are) left out.
    pub fn of(pts: &[DVec2], clear: f64, colour: &dyn Fn(DVec2) -> Option<[u8; 3]>) -> Option<Cut> {
        let total: f64 = pts.windows(2).map(|w| (w[1] - w[0]).length()).sum();
        let n = (2.0 * REACH / STEP) as usize + 1;
        let mut cols: Vec<[Vec<f64>; 3]> = vec![Default::default(); n];
        let mut cuts = 0;
        let mut s = clear;
        let (mut seg, mut before) = (0, 0.0);
        while s < total - clear {
            while seg + 1 < pts.len() && before + (pts[seg + 1] - pts[seg]).length() < s {
                before += (pts[seg + 1] - pts[seg]).length();
                seg += 1;
            }
            let Some(q) = pts.get(seg + 1) else { break };
            let d = (*q - pts[seg]).normalize_or_zero();
            let p = pts[seg] + d * (s - before);
            let right = DVec2::new(d.y, -d.x);
            s += 1.2;
            let row: Option<Vec<[u8; 3]>> = (0..n).map(|i| colour(p + right * (i as f64 * STEP - REACH))).collect();
            let Some(row) = row else { continue };
            cuts += 1;
            for (c, v) in cols.iter_mut().zip(row) {
                for k in 0..3 {
                    c[k].push(v[k] as f64);
                }
            }
        }
        (cuts >= LEAST).then(|| Cut { at: cols.iter_mut().map(|c| [median(&mut c[0]), median(&mut c[1]), median(&mut c[2])]).collect(), cuts })
    }

    fn index(&self, x: f64) -> usize {
        (((x + REACH) / STEP).round().max(0.0) as usize).min(self.at.len() - 1)
    }

    /// The colour about `x`, over three quarters of a metre.
    fn near(&self, x: f64) -> [f64; 3] {
        let i = self.index(x);
        let (a, b) = (i.saturating_sub(1), (i + 1).min(self.at.len() - 1));
        let n = (b - a + 1) as f64;
        (0..3).map(|k| self.at[a..=b].iter().map(|c| c[k]).sum::<f64>() / n).collect::<Vec<_>>().try_into().unwrap()
    }

    /// The stretch about `x` that looks like the ground there: (from, to, its colour).
    fn run(&self, x: f64) -> (f64, f64, [f64; 3]) {
        let mut m: [Vec<f64>; 3] = Default::default();
        for i in self.index(x - 0.75)..=self.index(x + 0.75) {
            for k in 0..3 {
                m[k].push(self.at[i][k]);
            }
        }
        let of = [median(&mut m[0]), median(&mut m[1]), median(&mut m[2])];
        let (l, t) = (light(of), tint(of));
        let like = |x: f64| {
            let c = self.near(x);
            (light(c) - l).abs() < (l * 0.17).max(17.0) && (tint(c) - t).abs() < 0.125
        };
        let end = |way: f64| {
            let mut a = x;
            loop {
                let next = a + way * STEP;
                // (a painted line or a joint is not an edge)
                if next.abs() > REACH - 1.0 || !(like(next) || (like(next + way * 0.5) && like(next + way * 0.75))) {
                    return a;
                }
                a = next;
            }
        };
        (end(-1.0) - STEP / 2.0, end(1.0) + STEP / 2.0, of)
    }
}

fn alike(a: [f64; 3], b: [f64; 3]) -> bool {
    (light(a) - light(b)).abs() < 26.0 && (tint(a) - tint(b)).abs() < 0.12
}

fn paved(c: [f64; 3]) -> Paved {
    let (l, t) = (light(c), tint(c));
    match () {
        _ if t > 0.31 && l > 88.0 => Paved::Earth,
        _ if t < 0.285 && l > 132.0 => Paved::Concrete,
        _ if t < 0.27 && l < 116.0 => Paved::Asphalt,
        _ => Paved::Unknown,
    }
}

/// Green or dry grass, or a tree's shade: no roadway.
fn grown(c: [f64; 3]) -> bool {
    light(c) < 42.0 || (c[1] > c[0] + 5.0 && c[1] > c[2] + 14.0)
}

/// What the street along `pts` shows. `least` and `most`: the roadway's widths that can be
/// (by its kind); None: hidden, or nothing to be sure of.
pub fn see(pts: &[DVec2], least: f64, most: f64, two_way: bool, colour: &dyn Fn(DVec2) -> Option<[u8; 3]>) -> Option<Seen> {
    let clear = 14.0;
    let cut = Cut::of(pts, clear, colour)?;
    let length = cut.cuts as f64 * 1.2;
    // two roadways with a strip between them, drawn as one street
    if two_way {
        let mut best: Option<(f64, Seen)> = None;
        for i in 0..5 {
            let x = 3.5 + i as f64;
            let ((a, b, left), (c, d, right)) = (cut.run(-x), cut.run(x));
            let gap = c - b;
            let mid = cut.near((b + c) / 2.0);
            if !(1.2..=16.0).contains(&gap) || b > 0.75 || c < -0.75 || b - a < 4.5 || d - c < 4.5 || !alike(left, right) || alike(mid, left) || alike(mid, right) || grown(left) || grown(right) {
                continue;
            }
            // (a strip lighter or warmer than the asphalt all along: earth, grass or cement)
            let w = (b - a) + (d - c);
            if w > most * 1.4 {
                continue;
            }
            let seen = Seen { width: w, boulevard: Some(gap), offset: (a + d) / 2.0, paved: paved(left), length };
            let even = ((b - a) - (d - c)).abs();
            if best.is_none_or(|(e, _)| even < e) {
                best = Some((even, seen));
            }
        }
        if let Some((even, s)) = best {
            if even < 3.0 {
                return Some(s);
            }
        }
    }
    // the roadway, looked for from the line itself and a little either side of it (the map or
    // the picture may lie a metre or two off)
    let mut best: Option<(f64, f64, [f64; 3])> = None;
    for x in [0.0, 1.0, -1.0, 2.0, -2.0] {
        let r = cut.run(x);
        if grown(r.2) || r.1 - r.0 > most {
            continue;
        }
        if best.is_none_or(|b| r.1 - r.0 > b.1 - b.0 + 0.5) {
            best = Some(r);
        }
    }
    let (a, b, c) = best?;
    let (w, offset) = (b - a, (a + b) / 2.0);
    if w < least || offset.abs() > 6.0 {
        return None;
    }
    Some(Seen { width: w, boulevard: None, offset, paved: paved(c), length })
}

/// The shift that brings the map onto the picture: every street says how far it lies off
/// across itself, all together where to.
pub fn shift(streets: &[(DVec2, f64, f64)]) -> DVec2 {
    // (its way, metres off to its right, metres of it): the least squares, twice, the second
    // time without those far off it
    let mut t = DVec2::ZERO;
    for round in 0..2 {
        let (mut xx, mut xy, mut yy, mut x, mut y) = (0.05, 0.0, 0.05, 0.0, 0.0);
        for (d, off, w) in streets {
            let n = DVec2::new(d.y, -d.x);
            if round == 1 && (t.dot(n) - off).abs() > 1.8 {
                continue;
            }
            let w = w.min(200.0) / 100.0;
            xx += w * n.x * n.x;
            xy += w * n.x * n.y;
            yy += w * n.y * n.y;
            x += w * n.x * off;
            y += w * n.y * off;
        }
        let det = xx * yy - xy * xy;
        if det.abs() > 1e-9 {
            t = DVec2::new((x * yy - y * xy) / det, (y * xx - x * xy) / det);
        }
    }
    t
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A street along x: earth and grass beside it, a roadway from `a` to `b` right of the line.
    fn picture(bands: &[(f64, f64, [u8; 3])]) -> impl Fn(DVec2) -> Option<[u8; 3]> + '_ {
        move |p: DVec2| {
            let x = -p.y;
            // (a car every thirty metres, a tree's shadow over a kerb)
            if p.x.rem_euclid(30.0) < 5.0 && (1.0..3.0).contains(&x) {
                return Some([235, 238, 240]);
            }
            if p.x.rem_euclid(47.0) < 9.0 && x < -1.0 {
                return Some([22, 28, 17]);
            }
            Some(bands.iter().find(|b| x >= b.0 && x < b.1).map(|b| b.2).unwrap_or([96, 104, 62]))
        }
    }

    const LINE: [DVec2; 2] = [DVec2::new(0.0, 0.0), DVec2::new(160.0, 0.0)];

    #[test]
    fn a_roadway_is_measured_past_its_cars_and_shadows() {
        for (c, p) in [([82, 79, 68], Paved::Asphalt), ([168, 152, 127], Paved::Concrete), ([164, 138, 100], Paved::Earth)] {
            let s = see(&LINE, 4.0, 20.0, true, &picture(&[(-3.0, 5.0, c)])).unwrap();
            assert!((s.width - 8.0).abs() < 0.8 && (s.offset - 1.0).abs() < 0.5 && s.boulevard.is_none(), "{s:?}");
            assert_eq!(s.paved, p);
        }
    }

    #[test]
    fn a_boulevard_parts_two_roadways() {
        let a = [82, 79, 68];
        let s = see(&LINE, 6.0, 30.0, true, &picture(&[(-9.5, -1.5, a), (-1.5, 1.5, [158, 138, 114]), (1.5, 9.5, a)])).unwrap();
        assert!((s.boulevard.unwrap() - 3.0).abs() < 0.8 && (s.width - 16.0).abs() < 1.2, "{s:?}");
    }

    #[test]
    fn a_street_under_trees_says_nothing() {
        assert!(see(&LINE, 4.0, 20.0, true, &|_| Some([24, 30, 18])).is_none());
        assert!(see(&LINE, 4.0, 20.0, true, &|_| None).is_none());
    }

    #[test]
    fn the_pictures_shift_comes_out_of_all_the_streets() {
        let t = DVec2::new(2.0, -1.5);
        let v: Vec<_> = (0..8).map(|i| { let d = DVec2::from_angle(i as f64 * 0.7); (d, t.dot(DVec2::new(d.y, -d.x)), 100.0) }).chain([(DVec2::X, 5.5, 80.0)]).collect();
        assert!((shift(&v) - t).length() < 0.35, "{:?}", shift(&v));
    }

    /// Real streets of Morón on pictures kept apart (`SIGHT=dir`): said, not checked.
    #[test]
    fn real_streets() {
        let Ok(dir) = std::env::var("SIGHT") else { return };
        let list: Vec<(String, String, Vec<(f64, f64)>)> = serde_json::from_str(&std::fs::read_to_string(format!("{dir}/calles.json")).unwrap()).unwrap();
        for (name, pic, pts) in list {
            let img = image::open(format!("{dir}/{pic}.png")).unwrap().to_rgb8();
            let m = 0.247;
            let colour = |p: DVec2| {
                let (x, y) = (p.x / m, -p.y / m);
                (x >= 22.0 && y >= 0.0 && x < img.width() as f64 && y < img.height() as f64).then(|| img.get_pixel(x as u32, y as u32).0)
            };
            let l: Vec<DVec2> = pts.iter().map(|p| DVec2::new(p.0, -p.1) * m).collect();
            println!("SHOW {name}: {:?}", see(&l, 4.0, 26.0, true, &colour));
        }
    }
}
