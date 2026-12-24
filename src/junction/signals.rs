//! A junction with a signal plan of its own ([`Options::plan`], see [`crate::signal_plan`]):
//! each way through it waits at the light of its movement's group, the pedestrians on a zebra
//! crossing at theirs, and the signal heads stand where each group's traffic comes in - an
//! arrow head for a protected turn - with pedestrian heads on both kerbs of each crossing.
//!
//! And a crossing piece ([`Options::mid_crossing`]): a plate of two arms of one road cut in
//! where a pedestrian crossing goes into it (see [`crate::crossing_insert`]), its footways
//! carried on along both sides and its kerbs lowered where the crossing meets them.

use super::*;
use crate::signal_kit::{Face, Kind, Look, Mount, Piece};
use crate::signal_plan::{GroupKind, Layout, Plan};

/// The vehicle head of a protected left turn (an arrow), and the pedestrians' head: OMSI 2's
/// own, in the same folder as [`LIGHT_HEAD`]. Their scripts show red for phases 0..5 and green
/// for 6..8, as the vehicle head's does.
pub const LIGHT_HEAD_LEFT: &str = "Sceneryobjects\\Verkehrszeichen_MC\\Ampel_KfzL_1.sco";
pub const LIGHT_HEAD_WALK: &str = "Sceneryobjects\\Verkehrszeichen_MC\\Ampel_Mensch_1.sco";

/// How high a vehicle head and a pedestrian head are put on their poles (m).
const HEAD_Z: f64 = 2.55;
const WALK_HEAD_Z: f64 = 2.1;

/// The plan of a junction with lights and a plan, laid on its arms as the plate has them.
pub(super) fn plan_of(opts: &Options, plate: &PlateFrame, chosen: &Option<Vec<lanes_conn::Way>>, left_hand: bool) -> Option<Plan> {
    let choice = opts.plan.as_ref().filter(|_| opts.lights)?;
    let layout = Layout {
        outs: plate.arms.iter().map(|g| roads::norm_deg(g.out + plate.turn)).collect(),
        ways: chosen.as_ref().map(|w| w.iter().map(|&(i, k, j, _)| (i, k, j)).collect()),
        walks: plate.arms.iter().enumerate().filter(|(_, g)| opts.crossing_at(roads::norm_deg(g.out + plate.turn))).map(|(n, g)| (n, g.left_w + g.right_w + 1.0)).collect(),
        left_hand,
    };
    crate::signal_plan::build(choice, &layout)
}

/// The vehicle paths through the junction, each waiting at its movement's light.
pub(super) fn paths(plan: &Plan, ways: Vec<(&LaneEnd, &LaneEnd, i32, usize)>) -> Vec<PathRec> {
    ways.into_iter().flat_map(|(a, b, blinker, i)| way(a, b, DVec3::ZERO, blinker, plan.light_of(i, b.arm))).collect()
}

/// The light of the pedestrians crossing arm `arm` on the piece of their footpath that crosses
/// the carriageway (the one nearest its middle `mid`).
pub(super) fn walk_light(recs: &mut [PathRec], plan: &Plan, arm: usize, mid: DVec2) {
    let Some(l) = plan.walk_light(arm) else { return };
    let mid_of = |p: &PathRec| p.seg.point(p.seg.length * 0.5);
    if let Some(p) = recs.iter_mut().min_by(|a, b| (mid_of(a) - mid).length().total_cmp(&(mid_of(b) - mid).length())) {
        p.light = Some(l);
    }
}

/// How far along the road the kerb is lowered each side of a crossing's middle, and how long
/// it takes to come back up (m).
const DROP_HALF: f64 = 1.75;
const DROP_RAMP: f64 = 1.0;
/// How far out from the kerb line the footway comes down with it (m), and how high the kerb
/// stays over the roadway (m).
const DROP_REACH: f64 = 0.8;
const DROP_LEFT: f64 = 0.03;

/// How much of the kerb's height is taken off at `along` m from the crossing's middle.
fn drop_at(along: f64) -> f64 {
    let a = along.abs();
    if a <= DROP_HALF {
        1.0
    } else {
        (1.0 - (a - DROP_HALF) / DROP_RAMP).max(0.0)
    }
}

/// One corner of a polygon being cut: place, normal, texture place.
pub(super) type Corner = (DVec3, DVec3, DVec2);

/// The part of a polygon on the side of `cut` (along `d` from `mid`) that `keep_above` says.
pub(super) fn clip(poly: &[Corner], mid: DVec2, d: DVec2, cut: f64, keep_above: bool) -> Vec<Corner> {
    let f = |c: &Corner| ((c.0.truncate() - mid).dot(d) - cut) * if keep_above { 1.0 } else { -1.0 };
    let mut out = Vec::with_capacity(poly.len() + 1);
    for k in 0..poly.len() {
        let (a, b) = (poly[k], poly[(k + 1) % poly.len()]);
        let (fa, fb) = (f(&a), f(&b));
        if fa >= 0.0 {
            out.push(a);
        }
        if (fa >= 0.0) != (fb >= 0.0) {
            let t = fa / (fa - fb);
            out.push((a.0 + (b.0 - a.0) * t, (a.1 + (b.1 - a.1) * t).normalize_or_zero(), a.2 + (b.2 - a.2) * t));
        }
    }
    out
}

/// A crossing piece's kerbs and footways lowered where its crossings (`zebras`: middle, the
/// arm's heading out, the roadway's width left and right of it) meet them: the kerb's top
/// comes down to a few centimetres over the roadway, the footway sloping down to it, along
/// the crossing's width and a ramp either side. The kerbs' triangles are cut where the
/// lowering starts and ends first, so it comes down there and not over a whole triangle.
pub(super) fn lower_kerbs(mesh: &mut Mesh, zebras: &[(DVec2, f64, f64, f64)]) {
    for (mid, out, lw, rw) in zebras {
        let (d, r) = (roads::dir(*out), roads::right(*out));
        let cuts = [-DROP_HALF - DROP_RAMP, -DROP_HALF, DROP_HALF, DROP_HALF + DROP_RAMP];
        let along = |p: DVec3| (p.truncate() - *mid).dot(d);
        // (the roadway's own triangles are left whole: the kerbs and footways are cut)
        let tris = std::mem::take(&mut mesh.tris);
        for (idx, mat) in tris {
            let corners: Vec<Corner> = idx.iter().map(|i| { let v = mesh.verts[*i]; (DVec3::from(v.0), DVec3::from(v.1), DVec2::from(v.2)) }).collect();
            let slab = |a: f64| cuts.iter().filter(|c| a > **c).count();
            let whole = mat == 0 || corners.iter().all(|c| slab(along(c.0)) == slab(along(corners[0].0)));
            if whole {
                mesh.tris.push((idx, mat));
                continue;
            }
            for k in 0..=cuts.len() {
                let mut poly = corners.clone();
                if k > 0 {
                    poly = clip(&poly, *mid, d, cuts[k - 1], true);
                }
                if k < cuts.len() && poly.len() >= 3 {
                    poly = clip(&poly, *mid, d, cuts[k], false);
                }
                if poly.len() < 3 {
                    continue;
                }
                let base = mesh.verts.len();
                for c in &poly {
                    mesh.verts.push((c.0.to_array(), c.1.to_array(), c.2.to_array()));
                }
                for n in 1..poly.len() - 1 {
                    mesh.tris.push(([base, base + n, base + n + 1], mat));
                }
            }
        }
        // the kerb's top and the footway's edge brought down
        let side: Vec<usize> = mesh.tris.iter().filter(|t| t.1 != 0).flat_map(|t| t.0).collect();
        for i in side {
            let p = DVec3::from(mesh.verts[i].0);
            let f = drop_at(along(p));
            let x = (p.truncate() - *mid).dot(r);
            let past = if x >= 0.0 { x - rw } else { -lw - x };
            if f <= 0.0 || !(-0.05..=DROP_REACH).contains(&past) {
                continue;
            }
            // (the roadway beside it, a step in from the kerb line)
            let inward = if x >= 0.0 { -r } else { r };
            let Some(road) = mesh.roadway_z(p.truncate() + inward * (past.max(0.0) + 0.2)) else { continue };
            let over = p.z - road - DROP_LEFT;
            if over > 0.0 {
                mesh.verts[i].0[2] = p.z - over * f;
            }
        }
    }
}

/// One head to stand up: where its column's foot is and the way it is seen (on the map), the
/// column's lamps.
struct Stand {
    file: String,
    at: DVec2,
    /// The heading of those it is for.
    seen: f64,
    z: f64,
    light: Option<usize>,
}

/// Where traffic comes in on an arm (in the frame of its geometry), and its lights: that of
/// its traffic, then those of its protected turns.
pub(super) struct Mouth<'a> {
    pub arm: usize,
    pub geo: &'a ArmGeo,
    /// In from the road's end by an approach (m).
    pub inward: f64,
    pub lights: Vec<(usize, bool)>,
}

/// Put up the signal heads of a junction (`parent`), bound to their lights by `[varparent]`:
/// where each arm's traffic comes in, on its kerb, facing it (its protected turns on arrow
/// heads by it), and a pedestrian head on each kerb of each crossing with a light (`walks`: the
/// crossing's middle, the arm's heading out, the roadway's width left and right, the light),
/// facing the other kerb. `on_map`: from the frame they are given in to the map, `turn` its
/// heading there. A head faces -y, so it is turned as those it is for go.
#[allow(clippy::too_many_arguments)]
pub(super) fn stand(doc: &mut Document, content: &Path, parent: i64, look: &Look, mouths: &[Mouth], arms: &[ArmGeo], lanes: &[LaneEnd], walks: &[(DVec2, f64, f64, f64, usize)], on_map: &dyn Fn(DVec2) -> DVec2, turn: f64, left_hand: bool) {
    let heading = |h: f64| roads::norm_deg(h + turn);
    let mut put: Vec<Stand> = Vec::new();
    // (the columns that stand by the traffic, for the pedestrians' heads to share)
    let mut columns: Vec<DVec2> = Vec::new();
    let piece = |mount: Mount, face: Face| Piece { mount, face, shell: look.shell, board: look.board && face != Face::Walk, left_hand };
    let made = |p: Piece| p.file(content).map_err(|e| log::warn!("signal head: {e}")).ok();
    for m in mouths {
        let g = m.geo;
        let seen = g.out + 180.0;
        // (traffic coming in keeps to the left of the way out where it keeps right)
        let kerb = if left_hand { roads::right(g.out) * g.right_w } else { -roads::right(g.out) * g.left_w };
        let out = kerb.normalize_or_zero();
        let mouth = g.end.truncate() - roads::dir(g.out) * (1.0 + m.inward);
        match &look.kind {
            Kind::Omsi => {
                for (k, (light, turning)) in m.lights.iter().enumerate() {
                    let at = mouth + kerb + out * 1.2 + roads::dir(g.out) * (1.5 * k as f64);
                    let file = if *turning && !left_hand { LIGHT_HEAD_LEFT } else { LIGHT_HEAD };
                    put.push(Stand { file: LIGHT_POLE.into(), at, seen, z: 0.0, light: None });
                    put.push(Stand { file: file.into(), at, seen, z: HEAD_Z, light: Some(*light) });
                }
            }
            Kind::Own(file, z) => {
                for (k, (light, _)) in m.lights.iter().enumerate() {
                    let at = mouth + kerb + out * 0.9 + roads::dir(g.out) * (1.5 * k as f64);
                    if *z > 0.05 {
                        put.extend(made(piece(Mount::Bare, Face::Round)).map(|file| Stand { file, at, seen, z: 0.0, light: None }));
                    }
                    put.push(Stand { file: file.clone(), at, seen, z: *z, light: Some(*light) });
                }
            }
            Kind::Auto | Kind::Post | Kind::Arm => {
                let at = mouth + kerb + out * 0.8;
                // (the arm reaches over the middle of the lanes coming in)
                let over: Vec<f64> = lanes.iter().filter(|l| l.arm == m.arm && l.kind == 0 && l.incoming).map(|l| (at - l.pos.truncate()).dot(out)).collect();
                let far = over.iter().sum::<f64>() / over.len().max(1) as f64;
                let arm = look.kind == Kind::Arm || look.kind == Kind::Auto && over.len() >= 2;
                let turning = m.lights.iter().filter(|l| l.1).count() > 0;
                let reach = ((far + if turning { 0.35 } else { 0.0 }) * 2.0).round().clamp(5.0, 18.0) as u8;
                let mut first = true;
                for (light, turning_one) in &m.lights {
                    let files: Vec<Piece> = match (first && !turning_one, arm) {
                        (true, true) => vec![piece(Mount::Arm { reach, room: turning }, Face::Round)],
                        (true, false) => vec![piece(Mount::Post, Face::Round)],
                        (false, true) => vec![piece(Mount::Beside, Face::Arrow), piece(Mount::Tip { reach }, Face::Arrow)],
                        (false, false) => vec![piece(Mount::Beside, Face::Arrow)],
                    };
                    first = false;
                    put.extend(files.into_iter().filter_map(made).map(|file| Stand { file, at, seen, z: 0.0, light: Some(*light) }));
                }
                columns.push(at);
            }
        }
        // a bus corridor's own, on the kerb beside its lane
        if let (Some(at), Some((light, _))) = (corridor::light_place(lanes, m.arm, g.out), m.lights.iter().find(|l| !l.1)) {
            match &look.kind {
                Kind::Omsi => {
                    put.push(Stand { file: LIGHT_POLE.into(), at, seen, z: 0.0, light: None });
                    put.push(Stand { file: LIGHT_HEAD.into(), at, seen, z: HEAD_Z, light: Some(*light) });
                }
                _ => put.extend(made(piece(Mount::Post, Face::Round)).map(|file| Stand { file, at, seen, z: 0.0, light: Some(*light) })),
            }
        }
        // the same beyond the junction, on the kerb of the road they go on into
        if look.far && look.kind != Kind::Omsi {
            let on = arms.iter().filter(|a| signed_turn(seen, a.out).abs() < 40.0).min_by(|a, b| signed_turn(seen, a.out).abs().total_cmp(&signed_turn(seen, b.out).abs()));
            if let (Some(a), Some((light, _))) = (on, m.lights.iter().find(|l| !l.1)) {
                let side = if left_hand { -roads::right(a.out) * (a.left_w + 0.8) } else { roads::right(a.out) * (a.right_w + 0.8) };
                let at = a.end.truncate() - roads::dir(a.out) * 0.4 + side;
                match &look.kind {
                    Kind::Own(file, z) => {
                        if *z > 0.05 {
                            put.extend(made(piece(Mount::Bare, Face::Round)).map(|file| Stand { file, at, seen, z: 0.0, light: None }));
                        }
                        put.push(Stand { file: file.clone(), at, seen, z: *z, light: Some(*light) });
                    }
                    _ => {
                        put.extend(made(piece(Mount::Post, Face::Round)).map(|file| Stand { file, at, seen, z: 0.0, light: Some(*light) }));
                        columns.push(at);
                    }
                }
            }
        }
    }
    for (mid, out, lw, rw, light) in walks {
        let (d, r) = (roads::dir(*out), roads::right(*out));
        // (each seen from the kerb across, by those who come over to it)
        for (at, seen) in [(*mid - r * (lw + 0.6) + d * 1.8, out + 270.0), (*mid + r * (rw + 0.6) + d * 1.8, out + 90.0)] {
            if look.kind == Kind::Omsi {
                put.push(Stand { file: LIGHT_POLE.into(), at, seen, z: 0.0, light: None });
                put.push(Stand { file: LIGHT_HEAD_WALK.into(), at, seen, z: WALK_HEAD_Z, light: Some(*light) });
                continue;
            }
            let shared = columns.iter().copied().filter(|c| (*c - at).length() < 2.5).min_by(|a, b| (*a - at).length().total_cmp(&(*b - at).length()));
            let mount = if shared.is_some() { Mount::Front } else { Mount::Post };
            put.extend(made(piece(mount, Face::Walk)).map(|file| Stand { file, at: shared.unwrap_or(at), seen, z: 0.0, light: Some(*light) }));
        }
    }
    for s in put {
        let p = on_map(s.at);
        let hk = tile_of(p);
        if !doc.tiles.contains_key(&hk) {
            continue;
        }
        let org = tile_origin(hk);
        let extra: Vec<String> = s.light.iter().map(|l| l.to_string()).collect();
        let oid = doc.new_id();
        let t = doc.tiles.get_mut(&hk).unwrap();
        t.tile.objects.push(MapObject { file: s.file, id: oid, pos: [p.x - org.x, p.y - org.y, s.z], rot: [heading(s.seen), 0.0, 0.0], flag: extra.len() as i32, extra, var_parent: Some(parent), ..Default::default() });
        t.touch_content();
    }
}

/// The mouths of a junction with a plan, by its groups.
pub(super) fn mouths_of<'a>(plate: &'a PlateFrame, plan: &Plan) -> Vec<Mouth<'a>> {
    (0..plate.arms.len()).filter(|n| plate.lanes.iter().any(|l| l.arm == *n && l.kind == 0 && l.incoming)).map(|n| Mouth { arm: n, geo: &plate.arms[n], inward: 0.0, lights: plan.groups_at(n).into_iter().map(|gi| (gi, plan.groups[gi].kind == GroupKind::Turn)).collect() }).collect()
}

/// The crossings of a junction with a plan that have a light.
pub(super) fn walks_of(plate: &PlateFrame, plan: &Plan, zebras: &[(DVec2, f64, f64, f64)]) -> Vec<(DVec2, f64, f64, f64, usize)> {
    zebras.iter().filter_map(|z| { let arm = plate.arms.iter().position(|g| (g.out - z.1).abs() < 1e-9)?; Some((z.0, z.1, z.2, z.3, plan.walk_light(arm)?)) }).collect()
}
