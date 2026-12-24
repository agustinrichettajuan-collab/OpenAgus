//! A bus corridor through a junction (see [`crate::busway`]): its lanes lead straight on into
//! those beyond, for buses alone, and no car lane leads into them. The cars beside it do not
//! turn across it - on its side of theirs, left where traffic keeps right - unless the ways
//! are chosen by hand. Where the avenue goes on without a corridor its buses join the cars'
//! inner lane, and those of an avenue where one begins come into it from there.

use super::*;
use omsi_map::MapRule;

/// How far from straight on a bus lane may lead (degrees).
const ON: f64 = 50.0;

/// A way as the junction has it: lane in, lane out, blinker, arm in.
type WayOf<'a> = (&'a LaneEnd, &'a LaneEnd, i32, usize);

/// The cars' lanes of an arm coming in (going out), the one next to the corridor first.
fn inner<'a>(lanes: &'a [LaneEnd], arm: usize, incoming: bool, right: bool) -> Vec<&'a LaneEnd> {
    // (from the right as their traffic goes; the corridor lies left of them where `right`)
    let mut v = lanes_conn::lanes_of(lanes, arm, incoming);
    v.retain(|l| !l.bus);
    if right { v.reverse() }
    v
}

/// The bus lanes of an arm coming in (going out), the one next to the corridor's middle first.
fn buses<'a>(lanes: &'a [LaneEnd], arm: usize, incoming: bool, right: bool) -> Vec<&'a LaneEnd> {
    let mut v = lanes_conn::lanes_of(lanes, arm, incoming);
    v.retain(|l| l.bus);
    if right { v.reverse() }
    v
}

/// Whether the corridor lies left of the cars going its way on this arm (they keep right).
fn keeps_right(lanes: &[LaneEnd], arm: usize) -> Option<bool> {
    let of = |incoming: bool| {
        let v = lanes_conn::lanes_of(lanes, arm, incoming);
        let at = v.iter().position(|l| l.bus)?;
        (v.len() > 1).then_some(at > 0)
    };
    of(true).or_else(|| of(false))
}

/// The ways through a junction with a corridor on some of its arms.
pub(super) fn ways(lanes: &[LaneEnd], arm_count: usize, fork: bool) -> Vec<WayOf<'_>> {
    let arms = lanes.iter().map(|l| l.arm).max().map_or(0, |m| m + 1);
    let cars: Vec<&LaneEnd> = lanes.iter().filter(|l| !l.bus).collect();
    let side: Vec<Option<bool>> = (0..arms).map(|i| keeps_right(lanes, i)).collect();
    let right = side.iter().flatten().next().copied().unwrap_or(true);
    let mut out = cars_ways(&cars, arm_count, fork);
    if arm_count > 2 {
        // (across the corridor beside them)
        out.retain(|w| side[w.3].is_none_or(|r| w.2 != if r { 2 } else { 3 }));
    }
    for i in 0..arms {
        // (the lanes buses come in by, that next to the middle first: a station has two)
        let lanes_in = buses(lanes, i, true, right);
        let bus = !lanes_in.is_empty();
        let from = if bus { lanes_in } else { inner(lanes, i, true, right).into_iter().take(1).collect() };
        let Some(first) = from.first().copied() else { continue };
        let turn = |j: usize| lanes.iter().find(|l| l.arm == j && l.kind == 0 && !l.incoming).map(|l| signed_turn(first.flow, l.flow));
        let mut ahead: Vec<(usize, f64)> = (0..arms).filter(|j| *j != i).filter_map(|j| turn(j).map(|t| (j, t))).filter(|t| arm_count == 2 || t.1.abs() < ON).collect();
        ahead.sort_by(|p, q| p.1.abs().total_cmp(&q.1.abs()));
        // (into the corridor beyond, else beside its middle; no cars into either)
        let to = |j: usize| -> Vec<&LaneEnd> {
            let v = buses(lanes, j, false, right);
            if v.is_empty() && bus { inner(lanes, j, false, right).into_iter().take(1).collect() } else { v }
        };
        let on: Vec<(usize, i32)> = match ahead.first() {
            Some((j, _)) => vec![(*j, 0)],
            // (the avenue ends here: they turn off as the cars do)
            None if bus => (0..arms).filter(|j| *j != i).filter_map(|j| turn(j).filter(|t| t.abs() < 150.0).map(|t| (j, blinker_of(t)))).collect(),
            None => Vec::new(),
        };
        for (j, blinker) in on {
            let to = to(j);
            if to.is_empty() {
                continue;
            }
            for k in 0..from.len().max(to.len()) {
                out.push((from[k.min(from.len() - 1)], to[k.min(to.len() - 1)], blinker, i));
            }
        }
    }
    out
}

/// The rules that keep the ways from and into bus lanes (`buses`: where such a lane comes in or
/// goes out) for buses, on the paths they are made of.
pub(super) fn rules_at(buses: &[(DVec2, bool)], recs: &[PathRec], rules: &mut Vec<MapRule>) {
    let near = |p: DVec2, incoming: bool| buses.iter().any(|b| b.1 == incoming && (b.0 - p).length() < 0.05);
    let mut i = 0;
    while i < recs.len() {
        let mut n = i;
        while n + 1 < recs.len() && recs[n + 1].kind == 0 && recs[n + 1].from == recs[i].from && (recs[n + 1].seg.start - recs[n].seg.end()).length() < 0.02 {
            n += 1;
        }
        if recs[i].kind == 0 && recs[i].from.is_some() && (near(recs[i].seg.start, true) || near(recs[n].seg.end(), false)) {
            for k in i..=n {
                rules.extend(crate::road_rules::buses_only(k as i32));
            }
        }
        i = n + 1;
    }
}

pub(super) fn rules(lanes: &[LaneEnd], recs: &[PathRec], rules: &mut Vec<MapRule>) {
    let buses: Vec<(DVec2, bool)> = lanes.iter().filter(|l| l.bus).map(|l| (l.pos.truncate(), l.incoming)).collect();
    if !buses.is_empty() {
        rules_at(&buses, recs, rules);
    }
}

/// Where the light of an arm's bus lane stands: on the kerb between it and the cars.
pub(super) fn light_place(lanes: &[LaneEnd], arm: usize, out: f64) -> Option<DVec2> {
    let car = lanes.iter().find(|l| l.arm == arm && l.kind == 0 && !l.bus && l.incoming)?;
    // (that nearest to the cars)
    let bus = lanes.iter().filter(|l| l.arm == arm && l.bus && l.incoming).min_by(|a, b| (a.pos - car.pos).length().total_cmp(&(b.pos - car.pos).length()))?;
    let d = (car.pos - bus.pos).truncate().normalize_or_zero();
    Some(bus.pos.truncate() + d * 1.95 + roads::dir(out) * 0.4)
}

/// The ends of a corridor's kerbs and islands closed where the roads meet the plate (`arms`, the
/// roads they are, whether each ends there or begins).
pub(super) fn close_ends(mesh: &mut Mesh, roots: &crate::install::Roots, tex_dir: &Path, arms: &[(&ArmGeo, &str, bool, bool)]) {
    for (g, file, at_end, mirror) in arms {
        let Some(m) = crate::busway::made(roots, file) else { continue };
        let Ok(t) = crate::busway::make(roots, &m.of, &m.look, m.left_hand, m.part) else { continue };
        let png = tex_dir.join("om_kerb.png");
        if crate::surfaces::keep(tex_dir, "om_kerb.png", || crate::surfaces::kerbstone(12)).is_err() {
            continue;
        }
        let mat = mesh.material(Some(png));
        let sg = if *at_end != *mirror { -1.0 } else { 1.0 };
        let (r, d) = (roads::right(g.out), roads::dir(g.out));
        for (a, b) in [t.frame.left, t.frame.middle, t.frame.right].into_iter().flatten() {
            let p = |x: f64, z: f64| (g.end.truncate() + r * (x * sg)).extend(g.end.z + t.frame.road + z);
            let (lo, hi) = (-0.05, crate::busway::KERB_HIGH);
            let n = -d.extend(0.0);
            let u = (b - a) / 2.0;
            mesh.tri([p(a, lo), p(b, lo), p(b, hi)], [[0.0, 0.0], [0.0, u], [0.4, u]], n, mat);
            mesh.tri([p(a, lo), p(b, hi), p(a, hi)], [[0.0, 0.0], [0.4, u], [0.4, 0.0]], n, mat);
        }
    }
}
