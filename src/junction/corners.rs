//! The corners of a junction moved by hand. Each road ends at the junction in two corners, its
//! kerbs' ends; one of them can be drawn on into the junction, or out to the side, and the kerb
//! runs from the road's edge to it, and on from there round to the next road's.

use super::*;

/// How far a corner was moved from the road's edge (m): on into the junction, and out to the
/// side, away from the road.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Shift {
    pub along: f64,
    pub across: f64,
}

impl Shift {
    pub fn is_none(&self) -> bool {
        self.along.abs() < 0.02 && self.across.abs() < 0.02
    }
}

/// A corner moved: of the road going out along `out` (degrees), its right one as seen looking
/// out from the junction, or its left one.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Pull {
    pub out: f64,
    pub right: bool,
    pub by: Shift,
}

pub(super) fn words(p: &[Pull]) -> String {
    let v: Vec<String> = p.iter().filter(|p| !p.by.is_none()).map(|p| format!("{:.2}:{}:{:.2}:{:.2}", p.out, if p.right { 'r' } else { 'l' }, p.by.along, p.by.across)).collect();
    if v.is_empty() { String::new() } else { format!(" pulls={}", v.join(";")) }
}

pub(super) fn read(s: &str) -> Vec<Pull> {
    s.split(';')
        .filter_map(|p| match p.split(':').collect::<Vec<_>>()[..] {
            [out, side, along, across] => Some(Pull { out: out.parse().ok()?, right: side == "r", by: Shift { along: along.parse().ok()?, across: across.parse().ok()? } }),
            _ => None,
        })
        .collect()
}

/// The corners moved, road by road (`outs`: the headings out): the right one and the left one.
/// Each goes to the road that lies nearest the heading it was kept under.
pub fn by_arm(outs: &[f64], pulls: &[Pull]) -> Vec<[Option<Shift>; 2]> {
    let mut v = vec![[None; 2]; outs.len()];
    for p in pulls.iter().filter(|p| !p.by.is_none()) {
        let off = |i: &usize| roads::signed_deg(outs[*i] - p.out).abs();
        if let Some(i) = (0..outs.len()).filter(|i| off(i) < 20.0).min_by(|a, b| off(a).total_cmp(&off(b))) {
            v[i][usize::from(!p.right)] = Some(p.by);
        }
    }
    v
}

/// Give a plate's arms their corners; the pulls as they are kept with it.
pub(super) fn set(plate: &mut PlateFrame, pulls: &[Pull]) -> Vec<Pull> {
    let outs: Vec<f64> = plate.arms.iter().map(|g| roads::norm_deg(g.out + plate.turn)).collect();
    let mut kept = Vec::new();
    for ((g, v), out) in plate.arms.iter_mut().zip(by_arm(&outs, pulls)).zip(&outs) {
        for (n, by) in v.into_iter().enumerate() {
            if let Some(by) = by {
                g.pull[n] = by;
                kept.push(Pull { out: *out, right: n == 0, by });
            }
        }
    }
    kept
}

/// Where a corner lies: `right` (looking out along `out`) or left of the road's end `end`, the
/// roadway reaching `w` to that side.
pub fn place(end: DVec2, out: f64, right: bool, w: f64, by: Shift) -> DVec2 {
    let side = roads::right(out) * if right { 1.0 } else { -1.0 };
    end + side * (w + by.across) - roads::dir(out) * by.along
}

/// The shift that puts it at `p`.
pub fn shift_to(end: DVec2, out: f64, right: bool, w: f64, p: DVec2) -> Shift {
    let side = roads::right(out) * if right { 1.0 } else { -1.0 };
    Shift { along: -(p - end).dot(roads::dir(out)), across: (p - end).dot(side) - w }
}

/// How far a kerb needs (m) to come out `across` to the side in two bends its footway, `reach`
/// wide, can follow.
pub fn lead(across: f64, reach: f64) -> f64 {
    let (w, r) = (across.abs(), (reach + 0.7).max(3.0));
    if w < 0.02 { 0.0 } else { (4.0 * r * w - w * w).max(w * w).sqrt() }
}

/// The kerb round a corner, by way of the places its ends were moved to.
pub(super) fn kerb(from: DVec2, a: &ArmGeo, to: DVec2, b: &ArmGeo) -> Vec<Seg> {
    let (pa, pb) = (a.pull[1], b.pull[0]);
    if pa.is_none() && pb.is_none() {
        return kerb_round(from, a.out, to, b.out);
    }
    let (p, q) = (place(a.end.truncate(), a.out, false, a.left_w, pa), place(b.end.truncate(), b.out, true, b.right_w, pb));
    let run = |x: DVec2, y: DVec2, h: f64| -> Vec<Seg> {
        if (y - x).length() < 0.02 {
            return Vec::new();
        }
        let line = || vec![Seg { start: x, heading: roads::heading_of(y - x), length: (y - x).length(), radius: 0.0 }];
        sideways(x, y, roads::norm_deg(h)).unwrap_or_else(line)
    };
    let mut segs = run(from, p, a.out + 180.0);
    let mut turn = kerb_round(p, a.out, q, b.out);
    if sharp(&turn) {
        // (tighter than a road may bend, but a kerb can)
        if let Some(t) = round(p, roads::norm_deg(a.out + 180.0), q, b.out).filter(|t| !sharp(t)) {
            turn = t;
        }
    }
    segs.extend(turn);
    segs.extend(run(q, to, b.out));
    segs
}

/// Whether a kerb goes round an angle instead of a bend.
fn sharp(segs: &[Seg]) -> bool {
    segs.windows(2).any(|w| roads::signed_deg(w[1].heading - w[0].end_heading()).abs() > 20.0)
}

/// Two bends from `p`, heading `hp`, to `q`, arriving along `hq`, as tight as they come.
fn round(p: DVec2, hp: f64, q: DVec2, hq: f64) -> Option<Vec<Seg>> {
    let (t1, t2, v) = (roads::dir(hp), roads::dir(hq), q - p);
    let (t, denom) = (t1 + t2, 2.0 * (1.0 - t1.dot(t2)));
    let d = if denom < 1e-6 { v.dot(v) / (4.0 * v.dot(t2)) } else { (-v.dot(t) + (v.dot(t).powi(2) + denom * v.dot(v)).sqrt()) / denom };
    if !(d > 0.0) || !d.is_finite() {
        return None;
    }
    let mid = (p + t1 * d + q - t2 * d) * 0.5;
    let a = roads::arc_to_any(p, hp, mid)?;
    let b = roads::arc_to_any(mid, a.end_heading(), q)?;
    (roads::signed_deg(b.end_heading() - hq).abs() < 2.0).then(|| vec![a, b])
}

/// From `x` to `y` in two like bends, setting out and arriving along `h`.
fn sideways(x: DVec2, y: DVec2, h: f64) -> Option<Vec<Seg>> {
    let (l, w) = ((y - x).dot(roads::dir(h)), (y - x).dot(roads::right(h)));
    if l < 0.05 || w.abs() < 0.02 {
        return None;
    }
    let r = (l * l + w * w) / (4.0 * w);
    let turn = 2.0 * (w.abs() / l).atan();
    let length = r.abs() * turn;
    Some(vec![Seg { start: x, heading: h, length, radius: r }, Seg { start: (x + y) * 0.5, heading: roads::norm_deg(h + turn.to_degrees() * w.signum()), length, radius: -r }])
}

/// A road's end at a junction, as its handles need it.
#[derive(Debug, Clone, Copy)]
pub struct Mouth {
    pub end: DVec3,
    pub out: f64,
    /// The roadway to the right and left of the way out (m).
    pub wide: [f64; 2],
    /// How far its lanes reach to the right and left.
    pub lanes: [f64; 2],
    /// How far its footways reach beyond the roadway.
    pub reach: [f64; 2],
}

pub fn mouth(doc: &Document, assets: &mut Assets, arm: &Arm) -> Option<Mouth> {
    let g = arm_geometry(doc, assets, arm)?;
    let (_, lanes) = arm_ends(doc, assets, &[*arm])?;
    let (mut r, mut l) = (0.0f64, 0.0f64);
    for q in lanes.iter().filter(|q| q.kind == 0) {
        r = r.max(-q.side + q.width * 0.5);
        l = l.max(q.side + q.width * 0.5);
    }
    let far = |v: &[SideProfile]| v.iter().flat_map(|p| p.points.iter()).map(|q| q.0).fold(0.0, f64::max);
    Some(Mouth { end: g.end, out: g.out, wide: [g.right_w, g.left_w], lanes: [r.min(g.right_w), l.min(g.left_w)], reach: [far(&g.right), far(&g.left)] })
}

/// The outline of a plate before it is made, and whether it can be.
pub struct Outline {
    pub kerbs: Vec<Vec<DVec2>>,
    pub good: bool,
}

/// How a plate of these roads would lie, their corners at `pulls`, one of the roads shifted and
/// turned about its end by `moved`; its lanes may cut a kerb by `slack` metres. None: a road is not loaded, or there are too few.
pub fn outline(doc: &Document, assets: &mut Assets, arms: &[Arm], pulls: &[[Shift; 2]], moved: Option<(usize, DVec2, f64)>, fork: bool, slack: f64) -> Option<Outline> {
    let mut geo: Vec<ArmGeo> = arms.iter().map(|a| arm_geometry(doc, assets, a)).collect::<Option<_>>()?;
    let (was, (_, lanes0)) = (geo.clone(), arm_ends(doc, assets, arms)?);
    let (_, mut lanes) = arm_ends(doc, assets, arms)?;
    if geo.len() < 2 {
        return None;
    }
    if let Some((i, by, deg)) = moved {
        let g = geo.get_mut(i)?;
        let e = g.end.truncate();
        for l in lanes.iter_mut().filter(|l| l.arm == i) {
            l.pos = (crate::selection::turn_point(l.pos.truncate(), e, deg) + by).extend(l.pos.z);
            l.flow = roads::norm_deg(l.flow + deg);
        }
        g.end += by.extend(0.0);
        g.out = roads::norm_deg(g.out + deg);
    }
    let centre = geo.iter().map(|g| g.end).sum::<DVec3>() / geo.len() as f64;
    // (what is wrong with it as it is, is not the move's)
    struct Look {
        kerbs: Vec<Vec<DVec2>>,
        crossed: bool,
        /// Corner by corner: the tightest bend round its footway, less how wide that is (at most
        /// 0; an angle: the worst there is).
        tight: std::collections::HashMap<(usize, usize), f64>,
        /// How far a lane runs over a kerb.
        lost: f64,
    }
    let look = |geo: &[ArmGeo], lanes: &[LaneEnd]| -> Look {
        let mesh = junction_mesh(geo, centre, None, 8.0, 0.0, 0.0, None);
        let far = |v: &[SideProfile]| v.iter().flat_map(|p| p.points.iter()).map(|q| q.0).fold(0.0, f64::max);
        let tight = mesh
            .corners
            .iter()
            .map(|c| {
                let foot = far(&geo[c.from].left).max(far(&geo[c.to].right));
                // (the footway lies right of the kerb's way round: it folds inside a bend
                // tighter than it is wide)
                let bend = c.kerb.iter().filter(|s| s.radius > 0.0 && s.length > 0.3).map(|s| s.radius - foot).fold(0.0, f64::min);
                ((c.from, c.to), if sharp(&c.kerb) { -99.0 } else { bend })
            })
            .collect();
        let kerbs: Vec<Vec<DVec2>> = mesh.corners.iter().map(|c| c.kerb.iter().flat_map(|s| { let n = if s.radius == 0.0 { 1 } else { (s.length / 0.75).ceil().max(1.0) as usize }; (0..=n).map(move |i| s.point(s.length * i as f64 / n as f64)) }).collect()).collect();
        let ring: Vec<DVec2> = kerbs.iter().flatten().copied().collect();
        let lost = paths_of(centre, &vec![None; geo.len()], auto_ways(lanes, geo.len(), fork))
            .iter()
            .flat_map(|p| (1..8).map(|i| p.seg.point(p.seg.length * i as f64 / 8.0)))
            .filter(|p| mesh.roadway_z(*p).is_none())
            .map(|p| kerbs.iter().flat_map(|k| k.windows(2)).map(|w| roads::dist_to_segment(p + centre.truncate(), w[0], w[1])).fold(f64::MAX, f64::min))
            .fold(0.0, f64::max);
        Look { crossed: crosses_itself(&ring), kerbs, tight, lost }
    };
    let before = look(&was, &lanes0);
    for (g, p) in geo.iter_mut().zip(pulls) {
        g.pull = *p;
    }
    let after = look(&geo, &lanes);
    // (a corner nobody touched is made as ever)
    let folded = after.tight.iter().any(|((a, b), t)| !(pulls[*a][1].is_none() && pulls[*b][0].is_none()) && *t < before.tight.get(&(*a, *b)).copied().unwrap_or(0.0) - 0.05);
    Some(Outline { good: !folded && (!after.crossed || before.crossed) && after.lost <= slack.max(before.lost + 0.1), kerbs: after.kerbs })
}

fn crosses_itself(ring: &[DVec2]) -> bool {
    let n = ring.len();
    let side = |a: DVec2, b: DVec2, p: DVec2| (b - a).perp_dot(p - a);
    for i in 0..n {
        let (a, b) = (ring[i], ring[(i + 1) % n]);
        for j in i + 2..n {
            if i == 0 && j == n - 1 {
                continue;
            }
            let (c, d) = (ring[j], ring[(j + 1) % n]);
            if side(a, b, c) * side(a, b, d) < -1e-6 && side(c, d, a) * side(c, d, b) < -1e-6 {
                return true;
            }
        }
    }
    false
}

/// What a junction's file says of its options, read once: a file is named after what is in it.
pub fn options_of(path: &Path) -> std::sync::Arc<Options> {
    type Known = std::collections::HashMap<PathBuf, std::sync::Arc<Options>>;
    static KNOWN: std::sync::Mutex<Option<Known>> = std::sync::Mutex::new(None);
    if let Some(o) = KNOWN.lock().ok().and_then(|k| k.as_ref()?.get(path).cloned()) {
        return o;
    }
    let o = std::sync::Arc::new(Options::read(path));
    if path.is_file() {
        if let Ok(mut k) = KNOWN.lock() {
            k.get_or_insert_with(Default::default).insert(path.to_path_buf(), o.clone());
        }
    }
    o
}
