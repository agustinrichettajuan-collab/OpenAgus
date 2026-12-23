//! A junction's roads and corners moved by their handles.

use super::line236_tests::{begin, draw, report};
use super::nodes::{Grip, Nodes};
use super::*;

type Net = &'static [&'static [(f64, f64)]];
const CROSS: Net = &[&[(150.0, 60.0), (150.0, 240.0)], &[(60.0, 150.0), (240.0, 150.0)]];
const TEE: Net = &[&[(150.0, 60.0), (150.0, 240.0)], &[(150.0, 150.0), (250.0, 160.0)]];
const FIVE: Net = &[&[(150.0, 60.0), (150.0, 240.0)], &[(60.0, 150.0), (240.0, 150.0)], &[(150.0, 150.0), (230.0, 235.0)]];
/// Two streets into one, as where a motorway's ways part.
const MERGE: Net = &[&[(60.0, 150.0), (240.0, 150.0)], &[(150.0, 150.0), (240.0, 185.0)]];

fn settle(ed: &mut Editor, a: &mut Assets) {
    for _ in 0..8 {
        a.poll();
        ed.tick(a, 0.0, false);
        std::thread::sleep(std::time::Duration::from_millis(3));
    }
}

/// The streets drawn, and their one junction selected.
fn made(tag: &str, net: Net) -> (Editor, Assets, std::path::PathBuf, Vec<Vec<DVec2>>) {
    let (mut ed, mut a, d) = begin(tag);
    let streets: Vec<Vec<DVec2>> = net.iter().map(|l| l.iter().map(|p| DVec2::new(p.0, p.1)).collect()).collect();
    for s in &streets {
        draw(&mut ed, &mut a, s);
    }
    ed.set_tool(Tool::Select);
    settle(&mut ed, &mut a);
    pick(&mut ed);
    settle(&mut ed, &mut a);
    (ed, a, d, streets)
}

fn pick(ed: &mut Editor) {
    let v: Vec<Sel> = ed.doc.as_ref().unwrap().tiles.iter().flat_map(|(k, t)| t.tile.objects.iter().filter(|o| is_own_junction(&o.file)).map(|o| Sel::Object(*k, o.id))).collect();
    assert_eq!(v.len(), 1, "one junction");
    ed.select(Some(v[0]));
}

fn state(ed: &Editor) -> Vec<String> {
    let mut v: Vec<String> = ed.doc.as_ref().unwrap().tiles.iter().flat_map(|(k, t)| t.tile.splines.iter().filter(|s| !s.deleted).map(move |s| format!("{k:?} {} {:.3} {:.3} {:.3}", s.id, s.pos[0], s.pos[1], s.length)).chain(t.tile.objects.iter().map(move |o| format!("{k:?} o{} {}", o.id, o.file)))).collect();
    v.sort();
    v
}

fn dump(ed: &Editor, name: &str) {
    let Ok(out) = std::env::var("NODE_DUMP") else { return };
    let _ = std::fs::create_dir_all(&out);
    let doc = ed.doc.as_ref().unwrap();
    let mut txt = String::new();
    for (k, t) in &doc.tiles {
        for o in t.tile.objects.iter().filter(|o| is_own_junction(&o.file)) {
            let f = omsi_cfg::resolve_path(ed.content_dir.as_ref().unwrap(), &o.file);
            let at = tile_origin(*k) + DVec2::new(o.pos[0], o.pos[1]);
            let x = format!("{name}_{}.x", o.id);
            std::fs::copy(f.with_file_name("model").join(f.file_name().unwrap()).with_extension("x"), format!("{out}/{x}")).unwrap();
            txt += &format!("O {} {} {} {x}\n", at.x, at.y, o.rot[0]);
            for p in omsi_scenery::SceneryObject::load(&f).unwrap().paths {
                let s = Seg { start: DVec2::new(p.start[0] as f64, p.start[1] as f64), heading: p.end[0] as f64, length: p.end[2] as f64, radius: p.end[1] as f64 };
                for i in 0..8 {
                    let q = [i, i + 1].map(|i| at + roads::turn_cw(s.point(s.length * i as f64 / 8.0), o.rot[0]));
                    txt += &format!("P {} {} {} {} {}\n", p.kind, q[0].x, q[0].y, q[1].x, q[1].y);
                }
            }
        }
        for s in t.tile.splines.iter().filter(|s| !s.deleted) {
            let c = omsi_geometry::SplineCurve::from_map(s, tile_origin(*k));
            let n = (s.length / 2.0).ceil().max(1.0) as usize;
            for i in 0..n {
                let q = [i, i + 1].map(|i| c.point_at(s.length * i as f64 / n as f64));
                txt += &format!("C {} {} {} {}\n", q[0].x, q[0].y, q[1].x, q[1].y);
            }
        }
    }
    std::fs::write(format!("{out}/{name}.txt"), txt).unwrap();
}

fn sound(ed: &Editor, d: &std::path::Path, streets: &[Vec<DVec2>], half: f64) -> bool {
    let r = report(ed, d, streets, half);
    r.loose == 0 && r.broken == 0 && r.over < 1.0 && r.parts == 1 && r.plates == 1
}

#[test]
fn a_road_is_moved_whole_and_a_corner_by_itself() {
    let mut bad = Vec::new();
    for (tag, net) in [("cross", CROSS), ("tee", TEE), ("five", FIVE), ("merge", MERGE)] {
        let (mut ed, mut a, d, streets) = made(&format!("node{tag}"), net);
        let half = a.spline(ed.road_type.as_deref().unwrap()).unwrap().half_width as f64;
        let start = state(&ed);
        let nodes = ed.road_nodes(&mut a).unwrap();
        println!("{tag}: merged {} {} roads", nodes.merged, nodes.list.len());
        assert!(nodes.list.iter().all(|n| n.corners), "{tag}");
        dump(&ed, &format!("{tag}_0"));
        for i in 0..nodes.list.len() {
            let m = nodes.list[i].mouth;
            let (out, right) = (roads::dir(m.out), roads::right(m.out));
            let e = m.end.truncate();
            let drags: Vec<(&str, Grip, DVec2)> = vec![
                ("away", Grip::Road, e + out * 8.0),
                ("beside", Grip::Road, e + out * 6.0 + right * 4.0),
                ("turn", Grip::Turn, e + roads::dir(m.out + 15.0) * 9.0),
                ("turn back", Grip::Turn, e + roads::dir(m.out - 15.0) * 9.0),
                ("out", Grip::Corner(true), nodes.list[i].corner(true) + right * 3.0),
                ("back", Grip::Corner(false), nodes.list[i].corner(false) + out * 5.0),
                ("in", Grip::Corner(true), nodes.list[i].corner(true) - out * 1.5),
                ("wide", Grip::Corner(false), nodes.list[i].corner(false) + out * 2.0 - right * 6.0),
            ];
            for (n, (what, grip, to)) in drags.into_iter().enumerate() {
                let good = ed.node_preview(&mut a, &nodes, i, grip, to).is_none_or(|o| o.good);
                let done = ed.move_node(&mut a, &nodes, i, grip, to);
                settle(&mut ed, &mut a);
                if done.is_err() {
                    println!("{tag} {i} {what}: {done:?} (guide {good})");
                    // (refused: nothing changed; and only what the guide showed red)
                    // (five roads: two leave at 45 degrees, with little room between them)
                    if state(&ed) != start || (good && !nodes.merged) || (matches!(what, "away" | "back" | "out" | "turn" | "turn back") && !(tag == "five" && matches!(grip, Grip::Corner(_)))) {
                        bad.push(format!("{tag} {i} {what} refused"));
                    }
                    continue;
                }
                let now = ed.road_nodes(&mut a).unwrap();
                dump(&ed, &format!("{tag}_{i}{n}"));
                let there = match grip {
                    Grip::Road => now.list.iter().map(|n| (n.mouth.end.truncate() - to).length()).fold(f64::MAX, f64::min),
                    Grip::Turn => now.list.iter().map(|n| (n.mouth.end.truncate() + roads::dir(n.mouth.out) * 9.0 - to).length()).fold(f64::MAX, f64::min),
                    Grip::Corner(right) => now.list.iter().map(|n| (n.corner(right) - to).length()).fold(f64::MAX, f64::min),
                };
                // the other corners stay where they were
                let mut kept = 0.0f64;
                for (j, n) in nodes.list.iter().enumerate() {
                    for r in [true, false] {
                        let mut p = n.corner(r);
                        if j == i {
                            match grip {
                                Grip::Road => p += to - e,
                                Grip::Turn => p = selection::turn_point(p, e, nodes.list[i].turn_to(to)),
                                Grip::Corner(x) if x == r => continue,
                                _ => {}
                            }
                        }
                        kept = kept.max(now.list.iter().map(|n| (n.corner(r) - p).length()).fold(f64::MAX, f64::min));
                    }
                }
                let ok = sound(&ed, &d, &streets, half);
                if there > 0.1 || !ok || (kept > 0.1 && matches!(grip, Grip::Corner(_))) {
                    bad.push(format!("{tag} {i} {what}: {there:.2} off, others {kept:.2}, sound {ok} {:?}", report(&ed, &d, &streets, half)));
                }
                ed.undo();
                settle(&mut ed, &mut a);
                if state(&ed) != start {
                    bad.push(format!("{tag} {i} {what} undone"));
                }
                pick(&mut ed);
            }
        }
        let _ = std::fs::remove_dir_all(d);
    }
    assert!(bad.is_empty(), "{bad:#?}");
}

#[track_caller]
fn again(ed: &mut Editor, a: &mut Assets) -> Nodes {
    settle(ed, a);
    let plates: Vec<String> = ed.doc.as_ref().unwrap().tiles.iter().flat_map(|(k, t)| t.tile.objects.iter().map(move |o| format!("{k:?} {} {}", o.id, o.file))).collect();
    ed.road_nodes(a).unwrap_or_else(|| panic!("selected {:?} of {plates:?} at {}", ed.selected, std::panic::Location::caller()))
}

/// Corners stay where they were put: when another is moved, when the junction is built again,
/// moved, and turned; and go back.
#[test]
fn corners_stay_when_the_junction_is_made_again() {
    for (tag, net) in [("cross", CROSS), ("merge", MERGE)] {
        let (mut ed, mut a, d, _) = made(&format!("stay{tag}"), net);
        let near = |n: &Nodes, r: bool, p: DVec2| n.list.iter().map(|n| (n.corner(r) - p).length()).fold(f64::MAX, f64::min);
        let n = ed.road_nodes(&mut a).unwrap();
        let p = n.list[0].corner(true) + roads::right(n.list[0].mouth.out) * 3.0;
        ed.move_node(&mut a, &n, 0, Grip::Corner(true), p).unwrap();
        let n = again(&mut ed, &mut a);
        let i = 1;
        let q = n.list[i].corner(false) + roads::dir(n.list[i].mouth.out) * 4.0;
        ed.move_node(&mut a, &n, i, Grip::Corner(false), q).unwrap();
        let n = again(&mut ed, &mut a);
        assert!(near(&n, true, p) < 0.1 && near(&n, false, q) < 0.1, "{tag}: {:.2} {:.2}", near(&n, true, p), near(&n, false, q));
        // built again
        ed.remake_junction(n.id);
        let n = again(&mut ed, &mut a);
        assert!(near(&n, true, p) < 0.1 && near(&n, false, q) < 0.1, "{tag} again");
        // turned and moved, with its roads
        let c = n.list.iter().map(|n| n.mouth.end.truncate()).sum::<DVec2>() / n.list.len() as f64;
        for (deg, by) in [(0.0, DVec2::new(3.0, 2.0)), (4.0, DVec2::ZERO), (12.0, DVec2::ZERO)].into_iter().take(if tag == "merge" { 3 } else { 2 }) {
            let was = again(&mut ed, &mut a);
            let (Some(Sel::Object(k, id)), sel) = (ed.selected, ed.selection()) else { panic!() };
            let arms = ed.arms_for(&sel);
            ed.history.begin("move");
            ed.history.touch_tile(ed.doc.as_ref().unwrap(), k);
            let o = ed.doc.as_mut().unwrap().tiles.get_mut(&k).unwrap().tile.objects.iter_mut().find(|o| o.id == id).unwrap();
            let at = selection::turn_point(tile_origin(k) + DVec2::new(o.pos[0], o.pos[1]), c, deg) + by - tile_origin(k);
            (o.pos[0], o.pos[1], o.rot[0]) = (at.x, at.y, roads::norm_deg(o.rot[0] + deg));
            ed.carry(&arms, c, deg, by, 0.0);
            ed.finish_step();
            let now = again(&mut ed, &mut a);
            assert_eq!(now.list.len(), was.list.len(), "{tag} {deg}: a road was lost");
            // (turned a lot, a short road may not follow all the way)
            for r in [true, false].into_iter().filter(|_| deg < 10.0) {
                for x in &was.list {
                    let to = selection::turn_point(x.corner(r), c, deg) + by;
                    assert!(near(&now, r, to) < 0.15, "{tag} {deg} {by:?}: {:.2}", near(&now, r, to));
                }
            }
        }
        // and put back
        let n = again(&mut ed, &mut a);
        let (i, r) = n.list.iter().enumerate().flat_map(|(i, n)| [(i, true, n.by[0]), (i, false, n.by[1])]).filter(|x| x.2.across.abs() > 1.0).map(|x| (x.0, x.1)).next().unwrap();
        ed.move_node(&mut a, &n, i, Grip::Corner(r), n.list[i].home(r)).unwrap();
        let n = again(&mut ed, &mut a);
        assert!(n.list.iter().all(|n| n.by.iter().all(|b| b.across.abs() < 0.05)), "{tag} put back");
        let _ = std::fs::remove_dir_all(d);
    }
}

/// With the mouse: a road and a corner dragged, a corner put back with a double click, and the
/// handles drawn.
#[test]
fn the_handles_are_dragged_with_the_mouse() {
    let (mut ed, mut a, d, _) = made("mouse", CROSS);
    let mut cam = crate::camera::Camera::default();
    cam.jump_to(DVec3::new(150.0, 150.0, 0.0), 75.0);
    (cam.pitch, cam.yaw) = (89.0, 0.0);
    let view = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(1000.0, 800.0));
    let mut cj = crate::ui_cjunction::ComplexJunctions::default();
    let paint = |cj: &crate::ui_cjunction::ComplexJunctions, ed: &Editor, a: &mut Assets, cam: &crate::camera::Camera, m: (f32, f32), name: &str| -> usize {
        let ctx = egui::Context::default();
        let out = ctx.run_ui(egui::RawInput { screen_rect: Some(view), ..Default::default() }, |ui| cj.paint_nodes(ui.ctx(), ed, Some(&mut *a), cam, view, m));
        let mut txt = String::new();
        for s in &out.shapes {
            match &s.shape {
                egui::Shape::Circle(c) => txt += &format!("O {} {} {} {} {} {}\n", c.center.x, c.center.y, c.radius, c.fill.to_hex(), c.stroke.width, c.stroke.color.to_hex()),
                egui::Shape::LineSegment { points, stroke } => txt += &format!("L {} {} {} {} {} {}\n", points[0].x, points[0].y, points[1].x, points[1].y, stroke.width, stroke.color.to_hex()),
                _ => {}
            }
        }
        // (the roads and the junction under them, for a picture)
        if let Ok(o) = std::env::var("NODE_DUMP") {
            dump(ed, name);
            let g = |p: DVec2| cam.project(p.extend(0.0), 1000.0, 800.0).unwrap();
            for p in [(120.0, 120.0), (180.0, 120.0), (180.0, 180.0), (120.0, 180.0)] {
                let q = g(DVec2::new(p.0, p.1));
                txt += &format!("M {} {} {} {}\n", p.0, p.1, q.0, q.1);
            }
            std::fs::write(format!("{o}/{name}.ui"), txt).unwrap();
        }
        out.shapes.len()
    };
    let at = |cam: &crate::camera::Camera, p: DVec2| cam.project(p.extend(0.0), view.width(), view.height()).unwrap();
    let n = ed.road_nodes(&mut a).unwrap();
    assert!(paint(&cj, &ed, &mut a, &cam, (5.0, 5.0), "ui_rest") > 30);
    // nothing taken where no handle is
    assert!(!cj.begin_node(&ed, Some(&mut a), &cam, view, at(&cam, DVec2::new(150.0, 150.0))));
    // a corner
    let i = n.list.iter().position(|n| (n.mouth.out - 90.0).abs() < 1.0).unwrap();
    let (from, to) = (n.list[i].corner(true), n.list[i].corner(true) + DVec2::new(-1.0, -3.0));
    assert!(cj.begin_node(&ed, Some(&mut a), &cam, view, at(&cam, from)));
    paint(&cj, &ed, &mut a, &cam, at(&cam, to), "ui_corner");
    assert!(cj.finish_node(&mut ed, &cam, view, at(&cam, to), None, Some(&mut a), (false, false)));
    let n = again(&mut ed, &mut a);
    let near = |n: &Nodes, p: DVec2| n.list.iter().enumerate().map(|(i, n)| (i, (n.corner(true) - p).length())).min_by(|a, b| a.1.total_cmp(&b.1)).unwrap();
    let (i, off) = near(&n, to);
    assert!(off < 0.1, "{off}");
    paint(&cj, &ed, &mut a, &cam, (5.0, 5.0), "ui_done");
    // put back by a double click
    for _ in 0..2 {
        let p = at(&cam, n.list[i].corner(true));
        assert!(cj.begin_node(&ed, Some(&mut a), &cam, view, p));
        assert!(cj.finish_node(&mut ed, &cam, view, p, None, Some(&mut a), (false, false)));
    }
    let n = again(&mut ed, &mut a);
    assert!(n.list.iter().all(|n| n.by[0].across.abs() < 0.05), "put back");
    // the road: only along it with Ctrl, only sideways with Shift
    for (keys, want) in [((true, false), DVec2::new(5.0, 0.0)), ((false, true), DVec2::new(0.0, 1.5)), ((false, false), DVec2::new(5.0, 1.5))] {
        let n = again(&mut ed, &mut a);
        let i = n.list.iter().position(|n| roads::signed_deg(n.mouth.out - 90.0).abs() < 2.0).unwrap();
        let e = n.list[i].mouth.end.truncate();
        assert!(cj.begin_node(&ed, Some(&mut a), &cam, view, at(&cam, e)));
        assert!(cj.finish_node(&mut ed, &cam, view, at(&cam, e + DVec2::new(5.0, 1.5)), None, Some(&mut a), keys));
        let n = again(&mut ed, &mut a);
        let off = n.list.iter().map(|n| (n.mouth.end.truncate() - e - want).length()).fold(f64::MAX, f64::min);
        assert!(off < 0.15, "{keys:?}: {off}");
        ed.undo();
        settle(&mut ed, &mut a);
        pick(&mut ed);
    }
    // and turned, by tens with Shift
    let n = again(&mut ed, &mut a);
    let i = n.list.iter().position(|n| roads::signed_deg(n.mouth.out - 90.0).abs() < 2.0).unwrap();
    let (e, out) = (n.list[i].mouth.end.truncate(), n.list[i].mouth.out);
    assert!(cj.begin_node(&ed, Some(&mut a), &cam, view, at(&cam, e + roads::dir(out) * 9.0)));
    let to = at(&cam, e + roads::dir(out + 13.0) * 9.0);
    paint(&cj, &ed, &mut a, &cam, to, "ui_turn");
    assert!(cj.finish_node(&mut ed, &cam, view, to, None, Some(&mut a), (false, true)));
    let n = again(&mut ed, &mut a);
    assert!(n.list.iter().any(|n| (n.mouth.end.truncate() - e).length() < 0.1 && roads::signed_deg(n.mouth.out - out - 10.0).abs() < 0.2), "{:?}", n.list.iter().map(|n| n.mouth.out).collect::<Vec<_>>());
    let _ = std::fs::remove_dir_all(d);
}
