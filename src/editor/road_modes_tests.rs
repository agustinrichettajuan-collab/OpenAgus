//! The Roads tool's drawing modes, by clicks as a person makes them.

use super::road_modes::{beside, through};
use super::tests::pocket_fixture;
use super::*;
use crate::selection::tests::flat_map;

fn begin(tag: &str, mode: RoadMode) -> (Editor, Assets, std::path::PathBuf, String, String) {
    let (assets, dir, plain, other) = pocket_fixture(tag);
    let mut doc = flat_map(2);
    doc.dir = dir.join("content").join("maps").join("Modes");
    let mut ed = Editor::default();
    ed.content_dir = Some(dir.join("content"));
    ed.open(doc);
    ed.set_tool(Tool::Roads);
    ed.road_type = Some(plain.clone());
    ed.snap_angle = false;
    ed.set_road_mode(mode);
    (ed, assets, dir, plain, other)
}

fn click(ed: &mut Editor, a: &mut Assets, pts: &[(f64, f64)]) {
    for p in pts {
        ed.hover_point(a, &Library::default(), DVec3::new(p.0, p.1, 0.0));
        ed.left_press(a, &Library::default(), false);
        ed.left_release(a, &Library::default(), false);
        ed.tick(a, 0.0, false);
    }
    for _ in 0..20 {
        a.poll();
        ed.tick(a, 0.0, false);
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
}

fn roads_of(ed: &Editor) -> Vec<(TileKey, MapSpline)> {
    ed.doc.as_ref().unwrap().tiles.iter().flat_map(|(k, t)| t.tile.splines.iter().filter(|s| !s.deleted).map(|s| (*k, s.clone()))).collect()
}

fn plates(ed: &Editor) -> usize {
    ed.own_plates().len()
}

fn ends(r: &[(TileKey, MapSpline)]) -> Vec<DVec2> {
    r.iter()
        .flat_map(|(k, s)| {
            let c = omsi_geometry::SplineCurve::from_map(s, tile_origin(*k));
            [(s.prev_id == 0).then(|| c.point_at(0.0).truncate()), (s.next_id == 0).then(|| c.end_point().truncate())]
        })
        .flatten()
        .collect()
}

fn smooth(segs: &[Seg]) {
    for w in segs.windows(2) {
        assert!((w[0].end() - w[1].start).length() < 1e-6, "a gap: {segs:?}");
        assert!(roads::signed_deg(w[0].end_heading() - w[1].heading).abs() < 0.05, "a kink: {segs:?}");
    }
}

#[test]
fn curves_run_through_their_corners_without_kinks() {
    let v = |x: f64, y: f64| DVec2::new(x, y);
    for pts in [vec![v(0., 0.), v(0., 80.), v(60., 80.)], vec![v(0., 0.), v(0., 40.), v(100., 90.)], vec![v(0., 0.), v(0., 60.), v(80., 60.), v(80., 140.)], vec![v(0., 0.), v(0., 60.), v(80., 60.), v(80., -30.)]] {
        let s = through(&pts).expect("a curve");
        smooth(&s);
        assert!((s[0].start - pts[0]).length() < 1e-6 && (s.last().unwrap().end() - *pts.last().unwrap()).length() < 1e-6, "{s:?}");
        let n = pts.len();
        assert!(roads::signed_deg(s[0].heading - roads::heading_of(pts[1] - pts[0])).abs() < 0.05);
        assert!(roads::signed_deg(s.last().unwrap().end_heading() - roads::heading_of(pts[n - 1] - pts[n - 2])).abs() < 0.05);
        for lat in [-12.0, 12.0] {
            let b = beside(&s, lat).expect("a road beside");
            smooth(&b);
            assert!(((b[0].start - s[0].start).length() - 12.0).abs() < 1e-6 && ((b.last().unwrap().end() - s.last().unwrap().end()).length() - 12.0).abs() < 1e-6);
        }
    }
    assert!(through(&[v(0., 0.), v(0., 80.), v(1., 0.)]).is_none(), "straight back on itself");
}

#[test]
fn curves_are_drawn_in_three_and_four_clicks_and_undone_in_one() {
    for (mode, pts) in [(RoadMode::Straight, vec![(40., 40.), (40., 200.)]), (RoadMode::Curve, vec![(40., 40.), (40., 140.), (160., 140.)]), (RoadMode::Complex, vec![(40., 40.), (40., 120.), (140., 120.), (140., 240.)])] {
        let (mut ed, mut a, d, ..) = begin("curves", mode);
        click(&mut ed, &mut a, &pts[..pts.len() - 1]);
        assert!(roads_of(&ed).is_empty(), "{mode:?}: nothing before the last click");
        click(&mut ed, &mut a, &pts[pts.len() - 1..]);
        let e = ends(&roads_of(&ed));
        let (p, q) = (pts[0], pts[pts.len() - 1]);
        assert!(e.len() == 2 && e.iter().any(|x| (*x - DVec2::new(p.0, p.1)).length() < 0.01) && e.iter().any(|x| (*x - DVec2::new(q.0, q.1)).length() < 0.01), "{mode:?}: {e:?}");
        ed.undo();
        assert!(roads_of(&ed).is_empty(), "{mode:?}");
        let _ = std::fs::remove_dir_all(d);
    }
}

/// A curve on from a road's end leaves it in line and is linked; one onto a road's middle makes
/// a junction there; a right click takes one corner back.
#[test]
fn a_curve_joins_what_it_meets() {
    let (mut ed, mut a, d, ..) = begin("joins", RoadMode::Straight);
    click(&mut ed, &mut a, &[(40., 40.), (40., 120.)]);
    click(&mut ed, &mut a, &[(20., 250.), (280., 250.)]);
    ed.set_road_mode(RoadMode::Curve);
    click(&mut ed, &mut a, &[(40., 120.), (44., 170.)]);
    ed.right_click();
    assert!(ed.road_start.is_some() && ed.road_bends.is_empty());
    click(&mut ed, &mut a, &[(44., 170.), (150., 250.)]);
    let r = roads_of(&ed);
    assert_eq!(plates(&ed), 1, "a T junction");
    let first = r.iter().find(|s| s.1.id == 1 || (s.1.pos[1] - 40.0).abs() < 0.01).unwrap();
    let mut last = first.clone();
    while let Some(n) = r.iter().find(|s| s.1.id == last.1.next_id) {
        let c = omsi_geometry::SplineCurve::from_map(&last.1, tile_origin(last.0));
        let e = omsi_geometry::SplineCurve::from_map(&n.1, tile_origin(n.0));
        assert!((c.end_point() - e.point_at(0.0)).length() < 0.02 && roads::signed_deg(c.heading_at(last.1.length) - e.heading_at(0.0)).abs() < 0.1, "a kink");
        last = n.clone();
    }
    assert!(last.1.pos[0] > 60.0, "it runs on through the link");
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn blocks_are_streets_with_a_junction_at_every_corner() {
    let (mut ed, mut a, d, ..) = begin("blocks", RoadMode::Grid);
    ed.grid_block = [80.0, 100.0];
    click(&mut ed, &mut a, &[(40., 40.), (205., 42.), (120., 235.)]);
    let r = roads_of(&ed);
    // 2 x 2 blocks: 9 corners, the 4 outer ones bends of two roads
    println!("blocks: {} plates, {} roads, free ends {}", plates(&ed), r.len(), ends(&r).len());
    assert_eq!(plates(&ed), 5, "one in the middle, one on each side");
    assert_eq!(ends(&r).len(), 4 * 3 + 4, "each road ends at a junction, none is loose");
    ed.undo();
    assert!(roads_of(&ed).is_empty() && plates(&ed) == 0, "one step");
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn a_click_gives_a_road_another_type_and_keeps_its_junction() {
    let (mut ed, mut a, d, plain, other) = begin("replace", RoadMode::Straight);
    click(&mut ed, &mut a, &[(40., 150.), (260., 150.)]);
    click(&mut ed, &mut a, &[(150., 40.), (150., 150.)]);
    assert_eq!(plates(&ed), 1);
    ed.set_road_mode(RoadMode::Replace);
    ed.road_type = Some(other.clone());
    click(&mut ed, &mut a, &[(150., 80.)]);
    let r = roads_of(&ed);
    let of = |f: &str| r.iter().filter(|s| s.1.file.eq_ignore_ascii_case(f)).map(|s| s.1.length).sum::<f64>();
    println!("replace: {other} {:.1} m, {plain} {:.1} m", of(&other), of(&plain));
    assert!(of(&other) > 60.0 && of(&other) < 110.0 && of(&plain) > 150.0);
    assert_eq!((plates(&ed), ends(&r).len()), (1, 6));
    ed.undo();
    assert!(roads_of(&ed).iter().all(|s| s.1.file.eq_ignore_ascii_case(&plain)));
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn a_parallel_road_is_drawn_with_the_first_and_goes_on_with_it() {
    let (mut ed, mut a, d, ..) = begin("parallel", RoadMode::Curve);
    (ed.parallel, ed.parallel_gap, ed.keep_drawing) = (true, 6.0, true);
    let half = a.spline(ed.road_type.as_deref().unwrap()).unwrap().half_width as f64;
    click(&mut ed, &mut a, &[(100., 40.), (100., 120.), (200., 120.)]);
    let e = ends(&roads_of(&ed));
    let off = 2.0 * half + 6.0;
    assert_eq!(e.len(), 4);
    assert!(e.iter().any(|p| (*p - DVec2::new(100.0 - off, 40.0)).length() < 0.02) && e.iter().any(|p| (*p - DVec2::new(200.0, 120.0 + off)).length() < 0.02), "on the left, {off} m off: {e:?}");
    // on from its end: both go on, linked
    click(&mut ed, &mut a, &[(250., 121.), (250., 60.)]);
    let e = ends(&roads_of(&ed));
    assert_eq!(e.len(), 4, "still two roads: {e:?}");
    ed.undo();
    ed.undo();
    assert!(roads_of(&ed).is_empty());
    let _ = std::fs::remove_dir_all(d);
}

/// Two streets drawn into a ring a little apart: each has a junction of its own and the ring
/// goes on round between them. Made one, the junction cut across the island.
#[test]
fn streets_close_together_on_a_ring_keep_the_ring() {
    let c = DVec2::new(150.0, 150.0);
    let core = crate::roundabout::Core::oval(c, 0.0, 14.0);
    let mut seen = Vec::new();
    for (i, (from, to)) in [((-60.0, -115.0), (-17.0, -110.0)), ((-75.0, -100.0), (-30.0, -115.0)), ((-40.0, -110.0), (0.0, -110.0))].into_iter().enumerate() {
        for apart in [20.0, 24.0, 28.0, 34.0] {
            let (mut ed, mut a, d, plain, _) = begin("ringclose", RoadMode::Auto);
            ed.build_ring(&mut a, c.extend(0.0), core, 26.0);
            click(&mut ed, &mut a, &[]);
            // (the places on the ring: `apart` metres round it, about its south west)
            let round = std::f64::consts::TAU * core.even_radius(26.0);
            let on = |s: f64| { let (q, u) = core.place(core.turn(c + DVec2::new(-20.0, -40.0), 26.0) + s / round * 360.0, 26.0); q + u * 26.0 };
            let (p1, p2) = (on(apart * 0.5), on(-apart * 0.5));
            ed.road_type = Some(plain);
            ed.set_road_mode(RoadMode::Straight);
            click(&mut ed, &mut a, &[(c.x + from.0, c.y + from.1), (p1.x, p1.y)]);
            click(&mut ed, &mut a, &[(c.x + to.0, c.y + to.1), (p2.x, p2.y)]);
            let r = roads_of(&ed);
            // the most a plate reaches in over the island
            let mut inside: f64 = 0.0;
            for (k, t) in &ed.doc.as_ref().unwrap().tiles {
                for o in t.tile.objects.iter().filter(|o| is_own_junction(&o.file)) {
                    let f = omsi_cfg::resolve_path(&d.join("content"), &o.file);
                    let x = std::fs::read_to_string(f.with_file_name("model").join(f.file_name().unwrap()).with_extension("x")).unwrap();
                    let body = &x[x.find("Mesh {").unwrap() + 6..];
                    let n: usize = body.trim_start().split(';').next().unwrap().trim().parse().unwrap();
                    let m = object_matrix(DVec3::ZERO, o.rot);
                    for l in body.trim_start().lines().skip(1).take(n) {
                        let v: Vec<f32> = l.trim().trim_end_matches([',', ';']).split(';').filter_map(|v| v.trim().parse().ok()).collect();
                        let q = m.transform_point3(Vec3::new(v[0], v[2], v[1])).as_dvec3().truncate() + tile_origin(*k) + DVec2::new(o.pos[0], o.pos[1]);
                        inside = inside.max(26.0 - core.dist(q));
                    }
                }
            }
            println!("ring {i} {apart}: {} plates, {} ends, {inside:.1} m in", plates(&ed), ends(&r).len());
            seen.push((i, apart, plates(&ed), ends(&r).len(), inside));
            if let Ok(out) = std::env::var("RING_DUMP") {
                let out = format!("{out}/{i}_{apart}");
                std::fs::create_dir_all(&out).unwrap();
                let mut txt = String::new();
                for (k, t) in &ed.doc.as_ref().unwrap().tiles {
                    let g = tile_origin(*k);
                    for o in &t.tile.objects {
                        let f = omsi_cfg::resolve_path(&d.join("content"), &o.file);
                        std::fs::copy(&f, format!("{out}/{}.sco", o.id)).unwrap();
                        std::fs::copy(f.with_file_name("model").join(f.file_name().unwrap()).with_extension("x"), format!("{out}/{}.x", o.id)).unwrap();
                        txt += &format!("O {} {} {} {}\n", o.id, o.pos[0] + g.x, o.pos[1] + g.y, o.rot[0]);
                    }
                    for s in t.tile.splines.iter().filter(|s| !s.deleted) {
                        txt += &format!("S {} {} {} {} {}\n", s.pos[0] + g.x, s.pos[1] + g.y, s.heading, s.length, s.radius);
                    }
                }
                std::fs::write(format!("{out}/map.txt"), txt).unwrap();
            }
            let _ = std::fs::remove_dir_all(d);
        }
    }
    for (i, apart, n, e, inside) in seen {
        // (one of both where they would touch: the ring's two ends and the streets' four)
        assert!((n == 2 && e == 8 || n == 1 && e == 6) && inside < 9.0, "{i}, {apart} m apart: {n} plates, {e} ends, {inside:.1} m in");
    }
}

/// With the mouse: two streets too close for a junction each make one with the road across them;
/// a road drawn from it or into it is one more arm, and each click one undo step.
#[test]
fn a_road_clicked_on_a_junction_of_several_roads_joins_it() {
    for (tag, a4, b4) in [("from", (112.0, 101.0), (170.0, 170.0)), ("into", (30.0, 40.0), (99.0, 99.0)), ("across", (60.0, 60.0), (160.0, 145.0))] {
        let (mut ed, mut a, d, _, _) = begin(&format!("several{tag}"), RoadMode::Straight);
        for x in [100.0, 118.0] {
            click(&mut ed, &mut a, &[(x, 30.0), (x, 180.0)]);
        }
        click(&mut ed, &mut a, &[(30.0, 100.0), (200.0, 100.0)]);
        let n = (plates(&ed), ends(&roads_of(&ed)).len());
        assert_eq!(n.0, 1, "{tag}: one of both");
        click(&mut ed, &mut a, &[a4, b4]);
        let m = (plates(&ed), ends(&roads_of(&ed)).len());
        println!("{tag}: {n:?} then {m:?}");
        // (an arm more: its end at the junction and its far one)
        assert_eq!(m, (1, n.1 + if tag == "across" { 4 } else { 2 }), "{tag}");
        ed.undo();
        assert_eq!((plates(&ed), ends(&roads_of(&ed)).len()), n, "{tag}: undone in one step");
        let _ = std::fs::remove_dir_all(d);
    }
}
