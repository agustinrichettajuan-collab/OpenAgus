//! Level crossings laid with the tool: the road and the tracks whole through them, the
//! barriers where they belong, and everything as before once one is taken away.

use super::aim_tests::{net, ready};
use super::median_tests::settle;
use super::*;
use crate::level_crossing::{self as lc, Kind};

/// A track with rails on a bed, its path along their tops.
const TRACK: &str = "[friendlyname]\nVia\n\n[texture]\nbed.bmp\n\n[texture]\nrail.bmp\n\n[profile]\n0\n\n[profilepnt]\n-2.4\n-0.3\n0\n0.2\n\n[profilepnt]\n-1.5\n0.1\n0.2\n0.2\n\n[profilepnt]\n1.5\n0.1\n0.8\n0.2\n\n[profilepnt]\n2.4\n-0.3\n1\n0.2\n\n[profile]\n1\n\n[profilepnt]\n-0.87\n0.1\n0\n0.2\n\n[profilepnt]\n-0.87\n0.28\n0.3\n0.2\n\n[profilepnt]\n-0.80\n0.28\n0.7\n0.2\n\n[profilepnt]\n-0.80\n0.1\n1\n0.2\n\n[profile]\n1\n\n[profilepnt]\n0.80\n0.1\n0\n0.2\n\n[profilepnt]\n0.80\n0.28\n0.3\n0.2\n\n[profilepnt]\n0.87\n0.28\n0.7\n0.2\n\n[profilepnt]\n0.87\n0.1\n1\n0.2\n\n[path]\n2\n0\n0.28\n1.435\n2\n";
const VIA: &str = "Splines\\Rail\\Via.sli";

pub(super) fn track(ed: &mut Editor, a: &mut Assets, d: &std::path::Path, from: (f64, f64), heading: f64, length: f64, radius: f64) {
    let p = omsi_cfg::resolve_path(&d.join("content"), VIA);
    if !p.is_file() {
        std::fs::create_dir_all(p.parent().unwrap().join("texture")).unwrap();
        std::fs::write(&p, omsi_cfg::encode_text(TRACK)).unwrap();
        for (n, c) in [("bed", [96, 88, 80, 255]), ("rail", [120, 92, 74, 255])] {
            image::RgbaImage::from_fn(64, 64, |x, y| { let g = ((x * 7 + y * 13) % 17) as i32 - 8; image::Rgba([0, 1, 2, 3].map(|i| if i == 3 { 255 } else { (c[i] + g) as u8 })) }).save(p.parent().unwrap().join("texture").join(format!("{n}.bmp"))).unwrap();
        }
    }
    assert!(a.spline_wait(VIA, 5000).unwrap().is_track());
    // (in pieces of 60 m, as a track is laid)
    let whole = roads::Seg { start: DVec2::new(from.0, from.1), heading, length, radius };
    let doc = ed.doc.as_mut().unwrap();
    let mut prev = 0;
    for g in roads::split(&[whole], 60.0) {
        let k = tile_of(g.start);
        let id = doc.new_id();
        let org = tile_origin(k);
        for t in doc.tiles.values_mut() { if let Some(s) = t.tile.splines.iter_mut().find(|s| s.id == prev && prev != 0) { s.next_id = id } }
        doc.tiles.get_mut(&k).unwrap().tile.splines.push(MapSpline { file: VIA.into(), id, prev_id: prev, pos: [g.start.x - org.x, g.start.y - org.y, 0.0], heading: g.heading, length: g.length, radius: g.radius, delta_h: Some(0.0), is_h: true, ..Default::default() });
        prev = id;
    }
}

pub(super) fn press(ed: &mut Editor, a: &mut Assets, p: (f64, f64)) {
    ed.level.on = true;
    ed.cursor = Some(DVec3::new(p.0, p.1, 0.0));
    ed.plan_road(a);
    ed.level_crossing_click(a);
    ed.level.on = false;
    settle(ed, a);
}

type Ends = Vec<(DVec3, DVec3, i32)>;

/// Every lane and rail of the map: where it starts and ends; the crossings' own apart.
fn lanes(ed: &Editor, a: &mut Assets, d: &std::path::Path) -> (Ends, Ends) {
    let doc = ed.doc.as_ref().unwrap();
    let (mut out, mut own) = (Vec::new(), Vec::new());
    for (k, t) in &doc.tiles {
        for s in t.tile.splines.iter().filter(|s| !s.deleted) {
            let c = omsi_geometry::SplineCurve::from_map(s, tile_origin(*k));
            let Some(m) = a.spline_wait(&s.file, 3000) else { continue };
            for p in &m.def.paths {
                let at = |l: f64| { let q = c.point_at(l); let r = roads::right(c.heading_at(l)) * p.start[0] as f64; DVec3::new(q.x + r.x, q.y + r.y, q.z + p.start[1] as f64) };
                out.push((at(0.0), at(s.length), p.kind));
            }
        }
        for o in t.tile.objects.iter().filter(|o| lc::is_crossing(&o.file) || is_own_junction(&o.file)) {
            // (a junction beside it: its lanes are where the crossing's go on)
            let into = if lc::is_crossing(&o.file) { &mut own } else { &mut out };
            let sco = omsi_scenery::sco::SceneryObject::load(&omsi_cfg::resolve_path(&d.join("content"), &o.file)).unwrap();
            let base = tile_origin(*k) + DVec2::new(o.pos[0], o.pos[1]);
            for p in &sco.paths {
                let v = &p.params;
                let g = roads::Seg { start: DVec2::new(v[0] as f64, v[1] as f64), heading: v[3] as f64, radius: v[4] as f64, length: v[5] as f64 };
                let w = |q: DVec2, z: f64| (base + selection::turn_point(q, DVec2::ZERO, o.rot[0])).extend(o.pos[2] + z);
                into.push((w(g.start, v[2] as f64), w(g.end(), v[2] as f64 + v[6] as f64 * v[5] as f64), p.kind));
            }
        }
    }
    (out, own)
}

/// Every way through the crossings goes on at both ends in another of its kind.
fn whole(ed: &Editor, a: &mut Assets, d: &std::path::Path) -> usize {
    let (out, own) = lanes(ed, a, d);
    for (i, w) in own.iter().enumerate() {
        for e in [w.0, w.1] {
// (a junction's footways have their paths on the paving, a road type's may lie under it)
            let on = |q: DVec3| (q - e).truncate().length() < 0.06 && (q.z - e.z).abs() < 0.27;
            let met = out.iter().filter(|o| o.2 == w.2).any(|o| on(o.0) || on(o.1)) || own.iter().enumerate().any(|(j, o)| j != i && o.2 == w.2 && (o.0.distance(e) < 0.06 || o.1.distance(e) < 0.06));
            assert!(met, "a way of kind {} ends in nothing at {e:?} ({w:?}); near: {:?}", w.2, out.iter().filter(|o| o.2 == w.2 && (o.0.distance(e) < 3.0 || o.1.distance(e) < 3.0)).collect::<Vec<_>>());
        }
    }
    own.len()
}

fn objects(ed: &Editor, name: &str) -> Vec<(DVec3, f64, String)> {
    ed.doc.as_ref().unwrap().tiles.iter().flat_map(|(k, t)| t.tile.objects.iter().filter(|o| o.file.contains(name)).map(move |o| (DVec3::new(tile_origin(*k).x + o.pos[0], tile_origin(*k).y + o.pos[1], o.pos[2]), o.rot[0], o.file.clone()))).collect()
}

fn splines(ed: &Editor) -> Vec<(String, [f64; 3])> {
    let mut v: Vec<_> = ed.doc.as_ref().unwrap().tiles.values().flat_map(|t| t.tile.splines.iter().filter(|s| !s.deleted).map(|s| (s.file.to_lowercase(), s.pos))).collect();
    v.sort_by(|a, b| a.0.cmp(&b.0).then(a.1[0].total_cmp(&b.1[0])));
    v
}

#[test]
fn a_level_crossing_is_laid_and_taken_away() {
    let (mut ed, mut a, d) = net("lcone", &[(true, [(20., 150.), (580., 150.)])]);
    track(&mut ed, &mut a, &d, (300., 20.), 0.0, 260.0, 0.0);
    let before = splines(&ed);
    press(&mut ed, &mut a, (302., 153.));
    assert_eq!(objects(&ed, "Crossings\\crossing").len(), 1, "{:?}", ed.level_crossing_problem());
    let posts = objects(&ed, "\\Barriers\\");
    assert_eq!(posts.len(), 2, "{posts:?}");
    // (each on the right of those who come, clear of the train, its lamps to them)
    for p in &posts {
        let along = (p.0.x - 300.0) * if (p.1 - 90.0).abs() < 1.0 { 1.0 } else { -1.0 };
        let side = (p.0.y - 150.0) * if (p.1 - 90.0).abs() < 1.0 { 1.0 } else { -1.0 };
        assert!(along < -2.5 && along > -9.0 && side < -3.0, "{p:?}");
    }
    assert!(whole(&ed, &mut a, &d) >= 3);
    // the road comes up to the rails and is back down a little further on, without a leap
    let doc = ed.doc.as_ref().unwrap();
    let mut z: Vec<(f64, f64)> = doc.tiles.iter().flat_map(|(k, t)| t.tile.splines.iter().filter(|s| !s.deleted && !s.file.contains("Via")).map(move |s| omsi_geometry::SplineCurve::from_map(s, tile_origin(*k)))).flat_map(|c| (0..=40).map(move |i| c.point_at(c.length * i as f64 / 40.0)).map(|p| (p.x, p.z))).collect();
    z.sort_by(|a, b| a.0.total_cmp(&b.0));
    assert!(z.windows(2).all(|w| (w[1].1 - w[0].1).abs() <= (w[1].0 - w[0].0) * 0.07 + 0.003), "a leap");
    let at = |x: f64| z.iter().min_by(|a, b| (a.0 - x).abs().total_cmp(&(b.0 - x).abs())).unwrap().1;
    assert!((0.15..0.35).contains(&at(300.0)) && at(270.0).abs() < 0.02 && at(330.0).abs() < 0.02, "{} {} {}", at(270.), at(300.), at(330.));
    // (the track's own piece on the road gives way to the panels)
    assert!(splines(&ed).iter().any(|s| s.0.contains("via_crossing")));
    // once more on it, with other settings: one crossing still
    ed.level.settings.kind = Kind::Full;
    press(&mut ed, &mut a, (300., 150.));
    assert_eq!((objects(&ed, "Crossings\\crossing").len(), objects(&ed, "\\Barriers\\").len(), objects(&ed, "\\Quiet\\").len()), (1, 2, 2));
    whole(&ed, &mut a, &d);
    // deleted: road and track as they were, but for the road's height; and undone
    let (k, id) = ed.level_crossing_at(DVec2::new(300., 150.), 5.0).unwrap();
    ed.select(Some(Sel::Object(k, id)));
    ed.delete_selected();
    assert!(objects(&ed, "LevelCrossings").is_empty() && splines(&ed).iter().all(|s| !s.0.contains("_crossing")));
    ed.undo();
    assert_eq!((objects(&ed, "LevelCrossings").len(), objects(&ed, "\\Walkers\\railings").len()), (9, 4), "the railings on both footways, either side");
    ed.undo();
    ed.undo();
    assert_eq!(splines(&ed), before);
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn level_crossings_on_two_tracks_on_a_slant_and_everywhere() {
    // two tracks 4 m apart across a street, on a slant and in a bend; another street with one
    let (mut ed, mut a, d) = net("lcmany", &[(true, [(20., 150.), (580., 150.)]), (true, [(20., 230.), (580., 230.)])]);
    track(&mut ed, &mut a, &d, (200., 5.), 15.0, 285.0, 900.0);
    track(&mut ed, &mut a, &d, (204.3, 5.), 15.0, 285.0, 900.0);
    let before = splines(&ed);
    assert_eq!(ed.level_crossings_everywhere(&mut a), (2, 0));
    settle(&mut ed, &mut a);
    assert_eq!(objects(&ed, "Crossings\\crossing").len(), 2);
    assert_eq!(objects(&ed, "\\Barriers\\").len(), 4);
    assert!(whole(&ed, &mut a, &d) >= 8);
    assert_eq!(ed.level_crossings_everywhere(&mut a).0, 0, "none twice");
    // one taken away leaves the other whole
    let (k, id) = ed.level_crossing_at(DVec2::new(270., 150.), 40.0).unwrap();
    ed.select(Some(Sel::Object(k, id)));
    ed.delete_selected();
    assert_eq!(objects(&ed, "LevelCrossings").len(), 7);
    whole(&ed, &mut a, &d);
    ed.undo();
    ed.undo();
    assert_eq!(splines(&ed), before, "one step");
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn where_a_level_crossing_cannot_be() {
    // a track that ends on the road, one along it, and no track at all
    let (mut ed, mut a, d) = net("lcnone", &[(true, [(20., 150.), (580., 150.)])]);
    let steps = splines(&ed);
    press(&mut ed, &mut a, (300., 150.));
    track(&mut ed, &mut a, &d, (100., 150.5), 180.0, 100.0, 0.0);
    track(&mut ed, &mut a, &d, (300., 130.), 75.0, 200.0, 0.0);
    for x in [100., 374.6] {
        let had = splines(&ed);
        press(&mut ed, &mut a, (x, 150.));
        assert_eq!(splines(&ed), had);
        assert!(objects(&ed, "LevelCrossings").is_empty());
    }
    assert!(splines(&ed).len() > steps.len());
    let _ = std::fs::remove_dir_all(d);
}

/// A track right beside a junction: the crossing goes up to it, and every barrier stands clear of
/// the train, whatever its kind.
#[test]
fn level_crossings_beside_a_junction() {
    for (n, (x, slant, kind)) in [(316., 0., Kind::Half), (313., 0., Kind::Half), (311., 0., Kind::One), (316., 0., Kind::One), (318., 20., Kind::One), (318., -20., Kind::Full), (322., 0., Kind::Half), (314., 15., Kind::Half), (289., 0., Kind::One), (309.5, 0., Kind::One)].into_iter().enumerate() {
        let (mut ed, mut a, d) = net(&format!("lcnear{n}"), &[(true, [(20., 150.), (580., 150.)]), (true, [(300., 20.), (300., 280.)])]);
        assert_eq!(ed.own_plates().len(), 1);
        let dir = roads::dir(slant);
        let from = DVec2::new(x, 150.) - dir * 125.0;
        track(&mut ed, &mut a, &d, (from.x, from.y), slant, 250.0, 0.0);
        let before = splines(&ed);
        ed.level.settings.kind = kind;
        press(&mut ed, &mut a, (x, 150.));
        assert_eq!(objects(&ed, "Crossings\\crossing").len(), 1, "{x} {slant} {kind:?}: {:?} {:?}", ed.level_crossing_problem(), ed.toasts.iter().map(|t| t.text.clone()).collect::<Vec<_>>());
        whole(&ed, &mut a, &d);
        let posts: Vec<_> = objects(&ed, "\\Barriers\\").into_iter().chain(objects(&ed, "\\Quiet\\")).collect();
        let want = if kind == Kind::Full { 4 } else { 2 };
        println!("SHOW {x} {slant} {kind:?}: {} posts {:?}", posts.len(), posts.iter().map(|p| (((p.0.x - x) * 10.0).round() / 10.0, ((p.0.y - 150.0) * 10.0).round() / 10.0, p.2.rsplit('\\').next().unwrap().to_string())).collect::<Vec<_>>());
        assert_eq!(posts.len(), want, "{x} {slant} {kind:?}");
        for p in &posts {
            let reach: f64 = p.2.split("barrier_").nth(1).unwrap()[..2].parse::<f64>().unwrap() * 0.5;
            let side = if p.2.contains("_r") { 1.0 } else { -1.0 };
            for t in [0.0, 0.5, 1.0] {
                let q = p.0.truncate() + roads::right(p.1) * side * reach * t;
                let off = (q - DVec2::new(x, 150.)).dot(roads::right(slant)).abs();
                assert!(off > 2.1, "{x} {slant} {kind:?}: {off:.2} m from the track at {q:?}");
            }
            // (one arm over all of the road)
            if kind == Kind::One {
                let tip = p.0.truncate() + roads::right(p.1) * side * reach;
                assert!((tip.y - 150.0) * (p.0.y - 150.0) < 0.0 && (tip.y - 150.0).abs() > 3.0, "{tip:?}");
            }
        }
        // away again: as it was
        let (k, id) = ed.level_crossing_at(DVec2::new(x, 150.), 9.0).unwrap();
        ed.select(Some(Sel::Object(k, id)));
        ed.delete_selected();
        assert!(objects(&ed, "LevelCrossings").is_empty());
        ed.undo();
        ed.undo();
        assert_eq!(splines(&ed), before);
        let _ = std::fs::remove_dir_all(d);
    }
}

/// A one-way street has a barrier where its cars come out too, unless that is not wanted.
#[test]
fn a_one_way_street_is_shut_on_both_sides() {
    let (mut ed, mut a, d, roots, rel) = super::lane_tests::streets("lcone1", &[(true, [(20., 150.), (580., 150.)])]);
    let one = crate::lane_count::flowed(&roots, &rel, crate::lane_count::Flow::Along, false).unwrap();
    ed.toggle_swapping();
    ed.road_type = Some(one);
    ed.cursor = Some(DVec3::new(300., 150., 0.));
    assert!(a.spline_wait(ed.road_type.as_deref().unwrap(), 5000).is_some());
    ed.swap_click(&mut a);
    ed.toggle_swapping();
    ed.set_tool(crate::editor::Tool::Roads);
    settle(&mut ed, &mut a);
    track(&mut ed, &mut a, &d, (300., 20.), 0.0, 260.0, 0.0);
    for (kind, both, n) in [(Kind::Half, true, 4), (Kind::Half, false, 2), (Kind::One, true, 2), (Kind::One, false, 1)] {
        (ed.level.settings.kind, ed.level.settings.both) = (kind, both);
        press(&mut ed, &mut a, (300., 150.));
        assert_eq!(objects(&ed, "\\Barriers\\").len() + objects(&ed, "\\Quiet\\").len(), n, "{kind:?} {both}");
    }
    let _ = std::fs::remove_dir_all(d);
}

/// `BRIDGE_OUT=dir`: to look at.
#[test]
fn level_crossings_to_look_at() {
    let Ok(out) = std::env::var("BRIDGE_OUT") else { return };
    for (name, kind, double) in [("lchalf", Kind::Half, false), ("lcfull", Kind::Full, true)] {
        let (mut ed, mut a, d) = net(name, &[(true, [(20., 150.), (580., 150.)])]);
        track(&mut ed, &mut a, &d, (300. - if double { 40. } else { 0. }, 20.), if double { 20.0 } else { 0.0 }, 260.0, 0.0);
        if double { track(&mut ed, &mut a, &d, (264.6, 20.), 20.0, 260.0, 0.0) }
        ed.level.settings.kind = kind;
        press(&mut ed, &mut a, (if double { 308. } else { 300. }, 150.));
        ready(&mut ed, &mut a);
        assert_eq!(objects(&ed, "Crossings\\crossing").len(), 1, "{:?}", ed.toasts.iter().map(|t| t.text.clone()).collect::<Vec<_>>());
        super::bridge_tests::dump3(&ed, &d, &out, name);
        let _ = std::fs::remove_dir_all(d);
    }
}

/// Who walks goes to and fro through the railings: the footway's paths join end to end, and
/// none runs through a fence.
#[test]
fn the_footways_lead_through_the_railings() {
    for left in [false, true] {
        for wide in [6u8, 8, 14] {
            let m = lc::Maze { wide, left };
            let half = wide as f64 * 0.125;
            let way = m.walk();
            // (each fence across: where the way crosses it, it is in the gap)
            let at = |y: f64| way.windows(2).find(|w| w[0].1 <= y && w[1].1 >= y).map(|w| w[0].0 + (w[1].0 - w[0].0) * (y - w[0].1) / (w[1].1 - w[0].1)).unwrap();
            let s = if left { -1.0 } else { 1.0 };
            assert!(at(0.0) * s > half - 0.9 + 0.2 && at(0.0) * s < half - 0.2, "{wide} {left}: in at {}", at(0.0));
            assert!(at(lc::MAZE) * s < -(half - 0.9 + 0.2) && at(lc::MAZE) * s > -half + 0.2, "{wide} {left}: out at {}", at(lc::MAZE));
        }
    }
    let (mut ed, mut a, d) = net("lcwalk", &[(true, [(20., 150.), (580., 150.)])]);
    track(&mut ed, &mut a, &d, (300., 20.), 0.0, 260.0, 0.0);
    ed.level.settings.hut = true;
    press(&mut ed, &mut a, (300., 150.));
    assert_eq!((objects(&ed, "railings").len(), objects(&ed, "guards_hut").len()), (4, 1));
    // (clear of a train: a metre and a half either side of the rails' middle, and some)
    for m in objects(&ed, "railings") {
        assert!((m.0.x - 300.0).abs() > 4.5 && (m.0.y - 150.0).abs() > 4.0, "{m:?}");
    }
    whole(&ed, &mut a, &d);
    ed.level.settings.walkers = false;
    press(&mut ed, &mut a, (300., 150.));
    assert!(objects(&ed, "Walkers").is_empty());
    let _ = std::fs::remove_dir_all(d);
}
