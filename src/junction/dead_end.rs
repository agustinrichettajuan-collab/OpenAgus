//! The end of a street that goes nowhere: a plate of one road, its kerb and footway carried
//! round the end - straight across it, or round a bulb wide enough to turn in, with a lane for
//! the traffic round it.

use super::*;

/// How wide a bulb may be asked for: the radius of its kerb (m).
pub const RADII: std::ops::RangeInclusive<f64> = 5.0..=20.0;
/// The kerb's bend from the road out into the bulb (m).
const NECK: f64 = 5.0;
/// How far past the road's end one closed straight across goes (m).
const SHORT: f64 = 2.2;

/// Where the plate's middle is, from the road's end on along it: the bulb's own, or that of the
/// short piece. `half`: the roadway's half width.
fn past(radius: f64, half: f64) -> f64 {
    if radius <= 0.0 {
        return SHORT * 0.5;
    }
    let r = radius.max(half + 0.6);
    ((r + NECK).powi(2) - (half + NECK).powi(2)).max(1.0).sqrt()
}

/// The middle of the plate at a road's end.
pub fn centre(doc: &Document, assets: &mut Assets, arm: &Arm, radius: f64) -> Option<DVec3> {
    let g = arm_geometry(doc, assets, arm)?;
    let mid = g.end.truncate() + roads::right(g.out) * ((g.right_w - g.left_w) * 0.5);
    Some((mid - roads::dir(g.out) * past(radius, (g.right_w + g.left_w) * 0.5)).extend(g.end.z))
}

/// The kerb from the road's left kerb line (seen looking out of the plate) round to its right.
pub(super) fn kerb(g: &ArmGeo, radius: f64) -> Vec<Seg> {
    let from = g.end.truncate() - roads::right(g.out) * g.left_w;
    let half = (g.left_w + g.right_w) * 0.5;
    let into = roads::norm_deg(g.out + 180.0);
    let mut segs: Vec<Seg> = Vec::new();
    let mut add = |length: f64, radius: f64| {
        let (start, heading) = segs.last().map_or((from, into), |s: &Seg| (s.end(), roads::norm_deg(s.end_heading())));
        if length > 0.01 {
            segs.push(Seg { start, heading, length, radius });
        }
    };
    if radius <= 0.0 {
        let c = 1.2f64.min(half * 0.5);
        add(SHORT - c, 0.0);
        add(c * std::f64::consts::FRAC_PI_2, -c);
        add(half * 2.0 - c * 2.0, 0.0);
        add(c * std::f64::consts::FRAC_PI_2, -c);
        add(SHORT - c, 0.0);
        return segs;
    }
    let r = radius.max(half + 0.6);
    let turn = (past(radius, half) / (r + NECK)).clamp(0.0, 1.0).asin();
    add(turn * NECK, NECK);
    // (in two halves: no arc is longer than half a circle and a little)
    add((std::f64::consts::FRAC_PI_2 + turn) * r, -r);
    add((std::f64::consts::FRAC_PI_2 + turn) * r, -r);
    add(turn * NECK, NECK);
    segs
}

/// The way round the bulb: from each lane coming in round to one going out.
pub(super) fn ways(g: &ArmGeo, lanes: &[LaneEnd], radius: f64, left_hand: bool) -> Vec<PathRec> {
    if radius <= 0.0 {
        return Vec::new();
    }
    let half = (g.left_w + g.right_w) * 0.5;
    let r = radius.max(half + 0.6);
    let into = roads::norm_deg(g.out + 180.0);
    let (d, right) = (roads::dir(into), roads::right(into));
    let mid = g.end.truncate() + roads::right(g.out) * ((g.right_w - g.left_w) * 0.5) + d * past(radius, half);
    let pick = |incoming: bool| -> Vec<&LaneEnd> {
        let mut v: Vec<&LaneEnd> = lanes.iter().filter(|l| l.kind == 0 && l.incoming == incoming).collect();
        // (from the kerb in)
        v.sort_by(|a, b| (b.pos.truncate() - mid).dot(right).abs().total_cmp(&(a.pos.truncate() - mid).dot(right).abs()));
        v
    };
    let (ins, outs) = (pick(true), pick(false));
    if outs.is_empty() {
        return Vec::new();
    }
    let hand = if left_hand { -1.0 } else { 1.0 };
    let mut recs = Vec::new();
    for (n, a) in ins.iter().enumerate() {
        let b = outs[n.min(outs.len() - 1)];
        let round = (r - 2.0 - 3.2 * n as f64).max(2.5);
        let (e, w) = (mid + right * round * hand, mid - right * round * hand);
        let mut segs = roads::biarc(a.pos.truncate(), into, e, into).unwrap_or_default();
        let half_turn = Seg { start: e, heading: into, length: round * std::f64::consts::FRAC_PI_2, radius: -round * hand };
        segs.push(half_turn);
        segs.push(Seg { start: half_turn.end(), heading: roads::norm_deg(half_turn.end_heading()), ..half_turn });
        segs.extend(roads::biarc(w, roads::norm_deg(g.out), b.pos.truncate(), roads::norm_deg(g.out)).unwrap_or_default());
        for seg in segs {
            recs.push(PathRec { seg, z0: a.pos.z, z1: a.pos.z, kind: 0, width: a.width, direction: 0, blinker: 0, light: None, from: Some(0) });
        }
    }
    recs
}
