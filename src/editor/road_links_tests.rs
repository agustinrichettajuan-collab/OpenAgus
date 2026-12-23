//! Roads already on the map joined where they meet ([`Editor::auto_junctions_on_map`]).

use super::tests::pocket_fixture;
use crate::selection::tests::flat_map;
use super::*;

/// `roads`: (x, y, heading, length) of straight splines, `links`: pairs run on into each other.
fn laid(tag: &str, roads: &[(f64, f64, f64, f64)], links: &[(usize, usize)]) -> (Editor, Assets, std::path::PathBuf) {
    let (assets, dir, plain, _) = pocket_fixture(tag);
    let mut doc = flat_map(1);
    doc.dir = dir.join("content").join("maps").join("Links");
    let t = &mut doc.tiles.get_mut(&(0, 0)).unwrap().tile;
    for (i, r) in roads.iter().enumerate() {
        t.splines.push(MapSpline { file: plain.clone(), id: i as i64 + 1, pos: [r.0, r.1, 0.0], heading: r.2, length: r.3, ..Default::default() });
    }
    for (a, b) in links {
        t.splines[*a].next_id = *b as i64 + 1;
        t.splines[*b].prev_id = *a as i64 + 1;
    }
    let mut ed = Editor::default();
    ed.content_dir = Some(dir.join("content"));
    ed.open(doc);
    (ed, assets, dir)
}

fn settle(ed: &mut Editor, a: &mut Assets) {
    for _ in 0..30 {
        a.poll();
        ed.tick(a, 0.0, false);
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
}

/// (plates, arms: road ends at a plate's connectors, loose: other road ends within 45 m of the
/// place, bent pieces of road)
fn tally(ed: &Editor, a: &mut Assets, at: DVec2) -> (usize, usize, usize, usize) {
    let doc = ed.doc.as_ref().unwrap();
    let t = &doc.tiles[&(0, 0)].tile;
    let plates: Vec<_> = t.objects.iter().filter(|o| is_own_junction(&o.file)).collect();
    let mut arms: Vec<(i64, bool)> = Vec::new();
    for o in &plates {
        let (abs, h) = plate_helpers(ed.content_dir.as_deref().unwrap(), a, &o.file).expect("the plate's file");
        for x in selection::arms_of(doc, &selection::helper_points(doc, (0, 0), o.id, abs, &h)) {
            let (_, id, end) = selection::free_end_at(doc, x.pos.truncate()).unwrap();
            if !arms.contains(&(id, end)) {
                arms.push((id, end));
            }
        }
    }
    let ends = crate::selection::tests::free_ends_near(doc, at, 45.0);
    let bent = t.splines.iter().filter(|s| !s.deleted && s.radius.abs() > 1e-6).count();
    (plates.len(), arms.len(), ends.saturating_sub(arms.len()), bent)
}

const AT: DVec2 = DVec2::new(150.0, 150.0);
const MAIN: (f64, f64, f64, f64) = (60.0, 150.0, 90.0, 190.0);

/// The roads laid, and joined round the click at `AT` ("Make a junction here") or everywhere.
fn joined(tag: &str, roads: &[(f64, f64, f64, f64)], links: &[(usize, usize)], click: bool) -> (Editor, (usize, usize, usize, usize)) {
    let (mut ed, mut a, d) = laid(tag, roads, links);
    ed.auto_junctions_on_map(&mut a, click.then_some((AT, 25.0)));
    settle(&mut ed, &mut a);
    let n = tally(&ed, &mut a, AT);
    println!("{tag} {click} {roads:?}: {n:?}");
    let _ = std::fs::remove_dir_all(d);
    (ed, n)
}

/// Streets that do not lie quite opposite each other: one junction of four roads, or two of
/// three with a proper road between them. One of them used to be left lying under the plate
/// (a few metres apart), or both junctions were made into bends (14 to 20 m).
#[test]
fn streets_a_little_offset_are_all_joined() {
    for click in [false, true] {
        for dx in [0.0, 1.0, 2.0, 4.0, 6.0, 8.0, 10.0, 11.0, 11.5, 12.0, 13.0, 14.0, 17.0, 20.0] {
            let (_, n) = joined("offset", &[MAIN, (150.0, 260.0, 180.0, 110.0), (150.0 + dx, 40.0, 0.0, 110.0)], &[], click);
            assert_eq!(n, (1, 4, 0, 0), "{dx} m apart, at a click: {click}");
        }
    }
    let (_, n) = joined("offset-far", &[MAIN, (150.0, 260.0, 180.0, 110.0), (190.0, 40.0, 0.0, 110.0)], &[], false);
    assert_eq!((n.0, n.1, n.3), (2, 6, 0));
}

/// "Make a junction here" on long roads: they are found by where they pass, not by where their
/// splines start, and only the meeting asked for is made.
#[test]
fn a_junction_is_made_where_long_roads_meet_and_only_there() {
    let (_, n) = joined("long", &[MAIN, (150.0, 260.0, 180.0, 200.0), (230.0, 260.0, 180.0, 200.0)], &[], true);
    assert_eq!((n.0, n.1, n.3), (1, 4, 0));
}

/// A road that stops short of the one it leads to is carried on to it where a junction is asked
/// for; over the whole map it is left.
#[test]
fn a_road_that_stops_short_is_carried_on_at_a_click() {
    for gap in [0.0, 3.0, 8.0, 12.0, 15.0] {
        // (out of its end, and out of its start)
        for branch in [(150.0, 260.0, 180.0, 110.0 - gap), (150.0, 150.0 + gap, 0.0, 110.0 - gap)] {
            let (_, n) = joined("short", &[MAIN, branch], &[], true);
            assert_eq!(n, (1, 3, 0, 0), "{gap} m short");
        }
    }
    let (_, n) = joined("short-map", &[MAIN, (150.0, 260.0, 180.0, 98.0)], &[], false);
    assert_eq!(n.0, 0);
    let (_, n) = joined("too-short", &[MAIN, (150.0, 260.0, 180.0, 80.0)], &[], true);
    assert_eq!(n.0, 0);
}

/// Three and four roads that end at one place, with none running on through it.
#[test]
fn roads_that_end_at_one_place_are_joined() {
    for gap in [0.0, 1.0, 2.0, 4.0] {
        let three = [(60.0, 150.0, 90.0, 90.0 - gap), (150.0 + gap, 150.0, 90.0, 90.0), (150.0, 260.0, 180.0, 110.0 - gap)];
        let (_, n) = joined("node", &three, &[], true);
        assert_eq!(n, (1, 3, 0, 0), "three, {gap} m from the place");
        let four = [three[0], three[1], three[2], (150.0, 40.0, 0.0, 110.0 - gap)];
        let (_, n) = joined("node4", &four, &[], true);
        assert_eq!(n, (1, 4, 0, 0), "four, {gap} m from the place");
    }
}

/// The reason is told where a junction asked for is not made, and undo takes one away.
#[test]
fn a_place_left_alone_says_why_and_one_undo_takes_a_junction_back() {
    let d = roads::dir(110.0);
    let s = AT - d * 80.0;
    // (asked for, it is made of the roads run together; over the whole map it is left)
    let (_, n) = joined("sharp-asked", &[MAIN, (s.x, s.y, 110.0, 160.0)], &[], true);
    assert_eq!((n.0, n.1, n.3), (1, 4, 0));
    let (ed, n) = joined("sharp", &[MAIN, (s.x, s.y, 110.0, 160.0)], &[], false);
    assert_eq!(n.0, 0);
    assert!(matches!(ed.aj_left, Some(AjLeft::Sharp(a)) if (a - 20.0).abs() < 0.5), "{:?}", ed.aj_left);
    let (mut ed, mut a, dir) = laid("bridge", &[MAIN, (150.0, 260.0, 180.0, 200.0)], &[]);
    ed.doc.as_mut().unwrap().tiles.get_mut(&(0, 0)).unwrap().tile.splines[1].pos[2] = 6.0;
    assert_eq!(ed.auto_junctions_on_map(&mut a, Some((AT, 25.0))).1, 0);
    assert!(matches!(ed.aj_left, Some(AjLeft::Bridge(m)) if (m - 6.0).abs() < 0.1), "{:?}", ed.aj_left);
    let _ = std::fs::remove_dir_all(dir);
    let (mut ed, n) = joined("undo", &[MAIN, (150.0, 260.0, 180.0, 110.0), (156.0, 40.0, 0.0, 110.0)], &[], true);
    assert_eq!(n.0, 1);
    ed.undo();
    let t = &ed.doc.as_ref().unwrap().tiles[&(0, 0)].tile;
    let mut len: Vec<f64> = t.splines.iter().filter(|s| !s.deleted).map(|s| s.length).collect();
    len.sort_by(f64::total_cmp);
    assert_eq!((t.objects.len(), len), (0, vec![110.0, 110.0, 190.0]));
}

/// A junction just drawn is left as it was made: its own roads are no loose ends.
#[test]
fn a_junction_just_made_is_not_made_again() {
    let (mut ed, mut a, d) = laid("again", &[MAIN, (150.0, 260.0, 180.0, 110.0)], &[]);
    ed.auto_junctions_on_map(&mut a, Some((AT, 25.0)));
    let ids = ed.own_plates();
    ed.aj_area = Some((AT, 40.0));
    assert_eq!(ed.take_in_loose_ends(&mut a, None), 0);
    assert_eq!(ed.own_plates(), ids);
    let _ = std::fs::remove_dir_all(d);
}

/// The main road drawn with the mouse over two side streets `dx` apart.
fn drawn_over(dx: f64) -> (Editor, std::path::PathBuf) {
    let (mut ed, mut a, d) = laid("drawn", &[(150.0, 260.0, 180.0, 110.0), (150.0 + dx, 40.0, 0.0, 110.0)], &[]);
    let file = ed.doc.as_ref().unwrap().tiles[&(0, 0)].tile.splines[0].file.clone();
    ed.set_tool(Tool::Roads);
    ed.road_type = Some(file);
    ed.snap_angle = false;
    for x in [60.0, 270.0] {
        ed.cursor = Some(DVec3::new(x, 150.0, 0.0));
        ed.plan_road(&mut a);
        ed.road_click(&mut a, &Library::default());
        ed.tick(&mut a, 0.0, false);
    }
    ed.right_click();
    settle(&mut ed, &mut a);
    (ed, d)
}

/// A road drawn across two streets a little offset from each other.
#[test]
fn a_road_drawn_over_offset_streets_joins_both() {
    for dx in [0.0, 2.0, 4.0, 8.0, 10.0, 11.0, 11.5, 12.0, 13.0, 14.0, 17.0, 20.0, 25.0, 30.0, 45.0] {
        let (mut ed, d) = drawn_over(dx);
        let mut a = Assets::new(d.join("omsi"), d.join("content"));
        let n = tally(&ed, &mut a, DVec2::new(150.0 + dx * 0.5, 150.0));
        println!("drawn over {dx}: {n:?}");
        assert!(n == (1, 4, 0, 0) || (dx >= 30.0 && n.0 == 2 && n.1 == 6 && n.3 == 0), "{dx} m apart: {n:?}");
        ed.undo();
        let t = &ed.doc.as_ref().unwrap().tiles[&(0, 0)].tile;
        assert_eq!((t.objects.len(), t.splines.iter().filter(|s| !s.deleted).map(|s| s.length.round()).collect::<Vec<_>>()), (0, vec![110.0, 110.0]), "undone");
        let _ = std::fs::remove_dir_all(d);
    }
}

/// An oval roundabout with the roads of a real one (Moron, Buenos Aires): two streets run by
/// its sides, others come in at a slant. The ring stays whole and every road joins it.
#[test]
fn an_oval_roundabout_takes_in_the_roads_beside_it() {
    let line = |a: (f64, f64), b: (f64, f64)| {
        let d = DVec2::new(b.0 - a.0, b.1 - a.1);
        (150.0 + a.0, 150.0 + a.1, roads::heading_of(d), d.length())
    };
    // the street down the west side, the one down the east, one from the north east, one from the south west
    let roads = [line((-30.0, 130.0), (-32.0, -130.0)), line((-42.0, 135.0), (66.0, -120.0)), line((90.0, 130.0), (22.0, 50.0)), line((-52.0, -125.0), (-14.0, -48.0))];
    let (mut ed, mut a, d) = laid("oval", &roads, &[]);
    ed.set_tool(Tool::Roads);
    ed.road_type = Some(ed.doc.as_ref().unwrap().tiles[&(0, 0)].tile.splines[0].file.clone());
    (ed.roundabout, ed.ring_oval) = (true, true);
    for p in [(150.0, 150.0), (150.0, 184.0), (177.0, 155.0)] {
        ed.cursor = Some(DVec3::new(p.0, p.1, 0.0));
        ed.ring_click(&mut a);
    }
    settle(&mut ed, &mut a);
    let n = tally(&ed, &mut a, AT);
    println!("{n:?} {:?}", ed.toasts.iter().map(|t| &t.text).collect::<Vec<_>>());
    if let Ok(out) = std::env::var("RING_DUMP") {
        std::fs::create_dir_all(&out).unwrap();
        let mut txt = String::new();
        let doc = ed.doc.as_ref().unwrap();
        for o in &doc.tiles[&(0, 0)].tile.objects {
            let f = omsi_cfg::resolve_path(&d.join("content"), &o.file);
            let x = f.with_file_name("model").join(f.file_name().unwrap()).with_extension("x");
            std::fs::copy(&f, format!("{out}/{}.sco", o.id)).unwrap();
            std::fs::copy(&x, format!("{out}/{}.x", o.id)).unwrap();
            txt += &format!("O {} {} {} {}\n", o.id, o.pos[0], o.pos[1], o.rot[0]);
        }
        for s in doc.tiles[&(0, 0)].tile.splines.iter().filter(|s| !s.deleted) {
            txt += &format!("S {} {} {} {} {}\n", s.pos[0], s.pos[1], s.heading, s.length, s.radius);
        }
        std::fs::write(format!("{out}/map.txt"), txt).unwrap();
    }
    let _ = std::fs::remove_dir_all(d);
    // (the roads brought in keep clear of each other near the ring)
    let doc = ed.doc.as_ref().unwrap();
    let curves: Vec<_> = doc.tiles[&(0, 0)].tile.splines.iter().filter(|s| !s.deleted).map(|s| (s, crate::junction::polyline(&omsi_geometry::SplineCurve::from_map(s, DVec2::ZERO)))).collect();
    for (i, a) in curves.iter().enumerate() {
        for b in &curves[i + 1..] {
            let linked = a.0.next_id == b.0.id || a.0.prev_id == b.0.id;
            assert!(linked || crate::junction::crossings(&a.1, &b.1).iter().all(|x| (x.0 - AT).length() > 75.0), "{} crosses {}", a.0.id, b.0.id);
        }
    }
    assert_eq!((n.0, n.1), (6, 18), "each road joins the ring: {n:?}");
}
