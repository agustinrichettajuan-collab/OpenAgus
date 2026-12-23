//! A road's median (a boulevard's green strip) carried on through a junction, as at the many
//! side streets of an avenue where it is not open: the strip runs from the one arm to the other
//! with the road type's own grass and kerbs, and no way through the junction crosses it. A side
//! street is then left with its turn onto the near half of the avenue, and the far half goes
//! past. Asked for by the heading of one of the two arms ([`Options::median`]); a joint junction
//! keeps it with the road itself ([`merged::Line::median`]).

use super::*;

/// How far two arms may be from lying in line for a median to run from one to the other.
const IN_LINE: f64 = 50.0;
/// A level strip lies this much over the roadway, clear of its paint (m).
const LEVEL_LIFT: f64 = 0.03;
/// Half the length a zebra crossing leaves open in it, and how far in it is from the arm's end (m).
const ZEBRA_GAP: f64 = 1.75;
const ZEBRA_IN: f64 = 2.0;

/// A corner of the strip's cross-section: across, height, the texture's u.
type Corner = (f64, f64, f64);

#[derive(Debug, Clone)]
struct Piece {
    texture: Option<PathBuf>,
    a: Corner,
    b: Corner,
    per_m: f64,
}

/// The median of a road type: its parts from one edge to the other, seen along the spline.
#[derive(Debug, Clone)]
pub(super) struct Strip {
    pieces: Vec<Piece>,
    lo: f64,
    hi: f64,
    road_z: f64,
}

/// What lies between a road type's lanes that is no roadway: a raised strip, or a level one with
/// a texture of its own (grass, paving). None where the lanes lie side by side.
pub(super) fn strip(model: &SplineModel, mirror: bool) -> Option<Strip> {
    let m = if mirror { -1.0 } else { 1.0 };
    if model.def.paths.iter().any(|p| p.kind == 2) {
        return None;
    }
    let mut lanes: Vec<(f64, f64, i32)> = model.def.paths.iter().filter(|p| p.kind == 0).map(|p| (p.start[0] as f64 * m, p.width as f64, p.direction)).collect();
    if lanes.len() < 2 {
        return None;
    }
    lanes.sort_by(|a, b| a.0.total_cmp(&b.0));
    let road_z = model.def.paths.iter().filter(|p| p.kind == 0).map(|p| p.start[2] as f64).sum::<f64>() / lanes.len() as f64;
    // (between the lanes each way; where the type does not tell them apart, the widest room)
    let room = |w: &[(f64, f64, i32)]| (w[1].0 - w[1].1 * 0.5) - (w[0].0 + w[0].1 * 0.5);
    let turns: Vec<usize> = (0..lanes.len() - 1).filter(|i| lanes[*i].2 != lanes[i + 1].2).collect();
    let at = match turns[..] {
        [i] => i,
        _ => (0..lanes.len() - 1).max_by(|a, b| room(&lanes[*a..a + 2]).total_cmp(&room(&lanes[*b..b + 2])))?,
    };
    let (l, r) = (lanes[at], lanes[at + 1]);
    // (a lane's path may be drawn wider or narrower than the lane)
    let (from, to) = (l.0 + (l.1 * 0.5 - 0.35).max(0.6), r.0 - (r.1 * 0.5 - 0.35).max(0.6));
    if to - from < 0.4 {
        return None;
    }
    let seg = |p: &omsi_scenery::sli::SplineProfile| -> Vec<Piece> {
        let texture = model.materials.get(p.texture).and_then(|m| m.texture.clone());
        let pts: Vec<(Corner, f64)> = p.points.iter().map(|q| ((q.x as f64 * m, q.z as f64, q.u as f64), q.v_scale as f64)).collect();
        // (from left to right, so that a kerb's face is known from its back)
        let back = pts.first().zip(pts.last()).is_some_and(|(a, b)| a.0 .0 > b.0 .0);
        let mut v: Vec<Piece> = pts.windows(2).map(|w| if back { Piece { texture: texture.clone(), a: w[1].0, b: w[0].0, per_m: w[0].1 } } else { Piece { texture: texture.clone(), a: w[0].0, b: w[1].0, per_m: w[0].1 } }).collect();
        if back {
            v.reverse();
        }
        v
    };
    // what the lanes run on
    let mut asphalt: Vec<Option<PathBuf>> = Vec::new();
    let mut between: Vec<Piece> = Vec::new();
    for p in model.def.profiles.iter().filter(|p| p.points.len() >= 2) {
        for s in seg(p) {
            let (x0, x1) = (s.a.0.min(s.b.0), s.a.0.max(s.b.0));
            if lanes.iter().any(|l| l.0 > x0 && l.0 < x1) && (s.a.1.min(s.b.1) - road_z).abs() < 0.2 {
                asphalt.push(s.texture.clone());
            }
            if x0 >= from - 1e-6 && x1 <= to + 1e-6 {
                between.push(s);
            }
        }
    }
    let raised = |s: &Piece| s.a.1.max(s.b.1) > road_z + 0.05;
    let width = |s: &Piece| (s.b.0 - s.a.0).abs();
    let other = |s: &Piece| !asphalt.contains(&s.texture);
    let mut pieces: Vec<Piece> = between.iter().filter(|s| raised(s)).cloned().collect();
    let edges = |v: &[Piece]| v.iter().flat_map(|s| [s.a.0, s.b.0]).fold((f64::MAX, f64::MIN), |e, x| (e.0.min(x), e.1.max(x)));
    let (mut lo, mut hi) = edges(&pieces);
    if hi - lo >= 0.3 {
        // (and what lies level between its kerbs)
        pieces.extend(between.iter().filter(|s| !raised(s) && other(s) && s.a.0.min(s.b.0) >= lo - 1e-6 && s.a.0.max(s.b.0) <= hi + 1e-6).cloned());
        // a side with no kerb of its own is closed down to the roadway
        for (x, left) in [(lo, true), (hi, false)] {
            let ends = pieces.iter().flat_map(|s| [(s.a, s), (s.b, s)]).filter(|(c, _)| (c.0 - x).abs() < 0.02);
            let Some((c, s)) = ends.min_by(|p, q| p.0 .1.total_cmp(&q.0 .1)) else { continue };
            if c.1 > road_z + 0.03 {
                let down = (x, road_z, c.2);
                let face = Piece { texture: s.texture.clone(), a: if left { down } else { c }, b: if left { c } else { down }, per_m: s.per_m };
                pieces.push(face);
            }
        }
    } else {
        // (a painted line is no strip)
        pieces = between.iter().filter(|s| other(s) && width(s) >= 0.6).cloned().collect();
        (lo, hi) = edges(&pieces);
        if hi - lo < 0.6 {
            return None;
        }
    }
    Some(Strip { pieces, lo, hi, road_z })
}

/// Whether a road type has a median.
pub fn has(model: &SplineModel) -> bool {
    strip(model, false).is_some()
}

/// Why a median that is there on one side only does not run on.
pub fn one_sided() -> &'static str {
    crate::i18n::tr("The road on the other side of the junction has no median for it to run on into", "У дороги по другую сторону перекрёстка нет разделительной полосы, в которую она могла бы перейти")
}

/// The strip as it runs through a plate (in the plate's frame).
#[derive(Debug, Clone)]
pub(super) struct Median {
    centre: Vec<Seg>,
    /// Its half width at its start and end.
    half: (f64, f64),
    /// Its cross-section, across from -1 (left) to 1.
    pieces: Vec<Piece>,
    road_z: f64,
    /// The height of the roads' lines at its start and end.
    z: (f64, f64),
    /// The arms it runs from and to.
    pub arms: (usize, usize),
}

/// A strip seen the way it is driven: `along` its spline or against it.
fn seen(s: &Strip, along: bool) -> (f64, f64, Vec<Piece>) {
    let (mid, half) = ((s.lo + s.hi) * 0.5, (s.hi - s.lo) * 0.5);
    let to = |c: Corner| ((c.0 - mid) / half.max(1e-6), c.1, c.2);
    let mut v: Vec<Piece> = s.pieces.iter().map(|p| Piece { a: to(p.a), b: to(p.b), ..p.clone() }).collect();
    if along {
        return (mid, half, v);
    }
    let turn = |c: Corner| (-c.0, c.1, c.2);
    for p in &mut v {
        (p.a, p.b) = (turn(p.b), turn(p.a));
    }
    (-mid, half, v)
}

/// Where an arm's median meets the plate: the middle of it, looking in.
fn mouth(end: DVec2, out: f64, mid: f64) -> DVec2 {
    end + roads::right(out + 180.0) * mid
}

impl Median {
    /// Through a joint junction, along a road's own line there.
    pub(super) fn along(line: &[Seg], s: &Strip, z: (f64, f64)) -> Option<Median> {
        let (mid, half, pieces) = seen(s, true);
        let centre = merged::beside(line, mid);
        (!centre.is_empty()).then_some(Median { centre, half: (half, half), pieces, road_z: s.road_z, z, arms: (0, 0) })
    }

    pub(super) fn length(&self) -> f64 {
        roads::total_length(&self.centre)
    }

    /// Its middle as a line, run on a little at both ends: what crosses the median crosses it.
    fn spine(&self) -> Vec<DVec2> {
        let (Some(a), Some(b)) = (self.centre.first(), self.centre.last()) else { return Vec::new() };
        let mut v = vec![a.start - roads::dir(a.heading) * 2.0];
        v.extend(points(&self.centre));
        v.push(b.end() + roads::dir(b.end_heading()) * 2.0);
        v
    }

    /// Whether a way through runs over it.
    pub(super) fn crossed(&self, way: &[Seg]) -> bool {
        let (w, s) = (points(way), self.spine());
        w.windows(2).any(|p| s.windows(2).any(|q| over(p[0], p[1], q[0], q[1])))
    }

    fn at(&self, s: f64) -> (DVec2, f64) {
        merged::station(&self.centre, s)
    }

    /// Laid on the plate, left open where `gaps` (from, to: m along it) say.
    pub(super) fn lay(&self, mesh: &mut Mesh, gaps: &[(f64, f64)]) {
        let len = self.length();
        if len < 0.05 {
            return;
        }
        let mut at: Vec<f64> = Vec::new();
        let mut run = 0.0;
        for g in &self.centre {
            // (short enough steps to follow a bend, and the folds of the plate under it)
            let step: f64 = if g.radius == 0.0 { 2.0 } else { 1.0 };
            let n = (g.length / step).ceil().max(1.0) as usize;
            at.extend((0..=n).map(|i| run + g.length * i as f64 / n as f64));
            run += g.length;
        }
        at.extend(gaps.iter().flat_map(|g| [g.0, g.1]).map(|s| s.clamp(0.0, len)));
        at.sort_by(f64::total_cmp);
        at.dedup_by(|a, b| (*a - *b).abs() < 1e-3);
        let shut = |s: f64| gaps.iter().any(|g| s > g.0 && s < g.1);
        // (a corner of it on the map: over the roadway where the plate has it, else between the
        // heights the roads come in at)
        let place = |mesh: &Mesh, s: f64, c: Corner| -> DVec3 {
            let (p, h) = self.at(s);
            let half = self.half.0 + (self.half.1 - self.half.0) * s / len;
            let q = p + roads::right(h) * (c.0 * half);
            let ground = mesh.roadway_z(q).unwrap_or(self.z.0 + (self.z.1 - self.z.0) * s / len + self.road_z);
            let up = c.1 - self.road_z;
            DVec3::new(q.x, q.y, ground + if up.abs() < 0.02 { LEVEL_LIFT } else { up })
        };
        let mats: Vec<usize> = self.pieces.iter().map(|p| mesh.material(p.texture.clone())).collect();
        for w in at.windows(2) {
            if shut((w[0] + w[1]) * 0.5) {
                continue;
            }
            let right = roads::right(self.at((w[0] + w[1]) * 0.5).1);
            for (p, mat) in self.pieces.iter().zip(&mats) {
                let v = [place(mesh, w[0], p.a), place(mesh, w[0], p.b), place(mesh, w[1], p.a), place(mesh, w[1], p.b)];
                let d = v[1] - v[0];
                let across = d.truncate().dot(right);
                // (up for what is level, away from the strip for its kerbs)
                let n = DVec3::new(right.x * -d.z, right.y * -d.z, across);
                let uv = [[p.a.2, p.per_m * w[0]], [p.b.2, p.per_m * w[0]], [p.a.2, p.per_m * w[1]], [p.b.2, p.per_m * w[1]]];
                mesh.tri([v[0], v[1], v[2]], [uv[0], uv[1], uv[2]], n, *mat);
                mesh.tri([v[1], v[3], v[2]], [uv[1], uv[3], uv[2]], n, *mat);
            }
        }
        // the ends a crossing leaves: closed from the top down to the roadway
        for g in gaps {
            for (s, way) in [(g.0, 1.0), (g.1, -1.0)] {
                let s = s.clamp(0.0, len);
                if gaps.iter().any(|o| o != g && s > o.0 && s < o.1) || (way < 0.0 && s >= len - 1e-3) || (way > 0.0 && s <= 1e-3 && g.0 < -1e-3) {
                    continue;
                }
                let n = (roads::dir(self.at(s).1) * way).extend(0.0);
                for (p, mat) in self.pieces.iter().zip(&mats) {
                    if (p.b.0 - p.a.0).abs() < 1e-3 {
                        continue;
                    }
                    let foot = |c: Corner| (c.0, self.road_z, c.2);
                    let v = [place(mesh, s, p.a), place(mesh, s, p.b), place(mesh, s, foot(p.a)), place(mesh, s, foot(p.b))];
                    let v0 = p.per_m * (p.a.1 - self.road_z);
                    let uv = [[p.a.2, v0], [p.b.2, v0], [p.a.2, 0.0], [p.b.2, 0.0]];
                    mesh.tri([v[0], v[1], v[2]], [uv[0], uv[1], uv[2]], n, *mat);
                    mesh.tri([v[1], v[3], v[2]], [uv[1], uv[3], uv[2]], n, *mat);
                }
            }
        }
    }

    /// Where the zebra crossings on its own two arms (`over`: whether an arm has one) leave it open.
    pub(super) fn gaps(&self, over: impl Fn(usize) -> bool) -> Vec<(f64, f64)> {
        let len = self.length();
        let mut v = Vec::new();
        // (from the arm's end on: what would be left before the crossing is a stub)
        if over(self.arms.0) {
            v.push((0.0, ZEBRA_IN + ZEBRA_GAP));
        }
        if over(self.arms.1) {
            v.push((len - ZEBRA_IN - ZEBRA_GAP, len));
        }
        v
    }

    /// The ways through that do not cross it. A lane left with none goes the way its neighbours
    /// still can.
    pub(super) fn keep<'a>(&self, lanes: &'a [LaneEnd], ways: Vec<(&'a LaneEnd, &'a LaneEnd, i32, usize)>) -> Vec<(&'a LaneEnd, &'a LaneEnd, i32, usize)> {
        let open = |a: &LaneEnd, b: &LaneEnd| !self.crossed(&way_segs(a.pos.truncate(), a.flow, b.pos.truncate(), b.flow).unwrap_or_default());
        let mut out: Vec<_> = ways.iter().copied().filter(|w| open(w.0, w.1)).collect();
        for (a, _, _, arm) in &ways {
            if a.turn.is_some() || out.iter().any(|w| std::ptr::eq(w.0, *a)) {
                continue;
            }
            let k = lanes_conn::lanes_of(lanes, *arm, true).iter().position(|x| std::ptr::eq(*x, *a)).unwrap_or(0);
            let near = out.iter().filter(|w| w.3 == *arm).min_by(|p, q| (p.0.side - a.side).abs().total_cmp(&(q.0.side - a.side).abs())).map(|w| (w.1.arm, w.2));
            let Some((to, blinker)) = near else { continue };
            let outs = lanes_conn::lanes_of(lanes, to, false);
            if let Some(b) = outs.get(k.min(outs.len().saturating_sub(1))).filter(|b| open(a, b)) {
                out.push((*a, *b, blinker, *arm));
            }
        }
        out
    }
}

/// A line's points, every half metre round a bend.
fn points(segs: &[Seg]) -> Vec<DVec2> {
    let mut v: Vec<DVec2> = segs.first().map(|s| s.start).into_iter().collect();
    for s in segs {
        let n = if s.radius == 0.0 { 1 } else { (s.length / 0.5).ceil().max(1.0) as usize };
        v.extend((1..=n).map(|i| s.point(s.length * i as f64 / n as f64)));
    }
    v
}

fn over(a: DVec2, b: DVec2, c: DVec2, d: DVec2) -> bool {
    let side = |p: DVec2, q: DVec2, r: DVec2| (q - p).perp_dot(r - p);
    side(a, b, c) * side(a, b, d) < 0.0 && side(c, d, a) * side(c, d, b) < 0.0
}

fn apart(a: f64, b: f64) -> f64 {
    roads::signed_deg(a - b).abs()
}

/// The arms that lie in line, each with the one most nearly opposite.
fn in_line(outs: &[f64]) -> Vec<(usize, usize)> {
    let across = |i: usize| (0..outs.len()).filter(|j| *j != i).min_by(|a, b| apart(outs[*a] + 180.0, outs[i]).total_cmp(&apart(outs[*b] + 180.0, outs[i])));
    (0..outs.len()).filter_map(|i| across(i).filter(|j| i < *j && across(*j) == Some(i) && apart(outs[*j] + 180.0, outs[i]) < IN_LINE).map(|j| (i, j))).collect()
}

/// A road through a junction whose median could run on, for the properties and the menu.
#[derive(Debug, Clone, PartialEq)]
pub struct MedianRoad {
    /// Its two arms' headings out of the junction on the map.
    pub outs: (f64, f64),
    /// Where its median meets the junction either side.
    pub ends: (DVec2, DVec2),
    /// Its road type.
    pub file: String,
    /// It has a median on both sides.
    pub whole: bool,
    /// In a joint junction: the road's place among its roads.
    pub line: Option<usize>,
    /// The median runs through now.
    pub on: bool,
}

fn strip_of(doc: &Document, assets: &mut Assets, a: &Arm) -> Option<Strip> {
    let s = doc.spline(a.key, a.id)?;
    strip(&*assets.spline(&s.file)?, s.mirror)
}

/// The roads through a junction of `arms` with a median on one side or both; `asked`: the
/// heading its options name.
pub fn roads_with_median(doc: &Document, assets: &mut Assets, arms: &[Arm], asked: Option<f64>) -> Vec<MedianRoad> {
    let geo: Vec<Option<ArmGeo>> = arms.iter().map(|a| arm_geometry(doc, assets, a)).collect();
    let Some(geo) = geo.into_iter().collect::<Option<Vec<_>>>() else { return Vec::new() };
    let outs: Vec<f64> = geo.iter().map(|g| g.out).collect();
    let on = asked.and_then(|h| lanes_conn::arm_along(&outs, h));
    let mut found = Vec::new();
    for (i, j) in in_line(&outs) {
        let s = [i, j].map(|n| strip_of(doc, assets, &arms[n]));
        if s.iter().all(|s| s.is_none()) {
            continue;
        }
        let end = |n: usize, s: &Option<Strip>| s.as_ref().map(|s| mouth(geo[n].end.truncate(), geo[n].out, seen(s, arms[n].at_end).0)).unwrap_or(geo[n].end.truncate());
        let whole = s.iter().all(|s| s.is_some());
        let file = arms[if s[0].is_some() { i } else { j }];
        found.push(MedianRoad { outs: (outs[i], outs[j]), ends: (end(i, &s[0]), end(j, &s[1])), file: doc.spline(file.key, file.id).map(|s| s.file.clone()).unwrap_or_default(), whole, line: None, on: whole && on.is_some_and(|n| n == i || n == j) });
    }
    found
}

/// The median asked for (by an arm's heading on the map) laid out on the plate, and the heading
/// as the arm runs now. An arm with a turning lane or an island of its own keeps that instead.
pub(super) fn find(doc: &Document, assets: &mut Assets, arms: &[Arm], plate: &PlateFrame, asked: Option<f64>, taken: &[usize]) -> (Option<Median>, Option<f64>) {
    let outs: Vec<f64> = plate.arms.iter().map(|g| roads::norm_deg(g.out + plate.turn)).collect();
    let Some(n) = asked.and_then(|h| lanes_conn::arm_along(&outs, h)) else { return (None, None) };
    // (still asked for where a road of another kind came in: it is back when that one goes)
    let kept = Some(outs[n]);
    let Some((i, j)) = in_line(&outs).into_iter().find(|p| p.0 == n || p.1 == n) else { return (None, kept) };
    if taken.contains(&i) || taken.contains(&j) {
        return (None, kept);
    }
    let strips = [i, j].map(|n| plate.order.get(n).and_then(|k| arms.get(*k)).and_then(|a| Some((strip_of(doc, assets, a)?, a.at_end))));
    let [Some((a, a_end)), Some((b, b_end))] = strips else { return (None, kept) };
    let ((mid_a, half_a, pieces), (mid_b, half_b, _)) = (seen(&a, a_end), seen(&b, b_end));
    let (g, h) = (&plate.arms[i], &plate.arms[j]);
    let (p, q) = (mouth(g.end.truncate(), g.out, mid_a), mouth(h.end.truncate(), h.out, mid_b));
    let Some(centre) = roads::biarc(p, roads::norm_deg(g.out + 180.0), q, h.out).or_else(|| roads::straight(p, q).map(|s| vec![s])) else { return (None, kept) };
    (Some(Median { centre, half: (half_a, half_b), pieces, road_z: a.road_z, z: (g.end.z, h.end.z), arms: (i, j) }), kept)
}

/// The heading to ask for at a junction being made of `arms`: where one was before (`were`:
/// places along it, the way it runs), or, where medians are to be kept (`keep`), that of its
/// one road with a median. Two such roads crossing: neither, as traffic could not cross either.
pub fn wanted(doc: &Document, assets: &mut Assets, arms: &[Arm], keep: bool, were: &[(DVec2, f64)]) -> Option<f64> {
    if arms.len() < 3 || (!keep && were.is_empty()) {
        return None;
    }
    let v: Vec<MedianRoad> = roads_with_median(doc, assets, arms, None).into_iter().filter(|r| r.whole).collect();
    let was = v.iter().find(|r| was_there(&[r.ends.0, r.ends.1], were));
    was.or(if keep && v.len() == 1 { v.first() } else { None }).map(|r| r.outs.0)
}

/// Whether a median ran along this line before.
pub fn was_there(line: &[DVec2], were: &[(DVec2, f64)]) -> bool {
    line.windows(2).any(|w| {
        let h = roads::heading_of(w[1] - w[0]);
        were.iter().any(|(p, g)| roads::dist_to_segment(*p, w[0], w[1]) < 3.0 && apart(h, *g).min(apart(h, g + 180.0)) < 25.0)
    })
}

/// Places along a line, every few metres, with the way it runs: what [`wanted`] knows it by.
pub fn places(line: &[DVec2]) -> Vec<(DVec2, f64)> {
    line.windows(2)
        .filter(|w| (w[1] - w[0]).length() > 1e-6)
        .flat_map(|w| {
            let n = ((w[1] - w[0]).length() / 3.0).ceil().max(1.0) as usize;
            let h = roads::heading_of(w[1] - w[0]);
            let (a, b) = (w[0], w[1]);
            (0..=n).map(move |i| (a.lerp(b, i as f64 / n as f64), h))
        })
        .collect()
}
