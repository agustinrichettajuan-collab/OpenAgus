//! Bus corridors in the middle of avenues: given and taken with the button, through junctions,
//! and their stations.

use super::busway_tool::Place;
use super::lane_buttons::Span;
use super::median_tests::{drawn, only, settle, ways, X};
use super::*;
use crate::busway;

fn roots(d: &std::path::Path) -> crate::install::Roots {
    crate::install::Roots { omsi: d.join("omsi"), content: d.join("content") }
}

fn at(ed: &Editor, x: f64, y: f64) -> Sel {
    let (k, id, _) = crate::switches::spline_at(ed.doc.as_ref().unwrap(), DVec2::new(x, y), 6.0).unwrap_or_else(|| panic!("no road at {x} {y}"));
    Sel::Spline(k, id)
}

fn corridor(ed: &mut Editor, a: &mut Assets, d: &std::path::Path, x: f64, on: bool) {
    let s = at(ed, x, 150.0);
    ed.set_selection(vec![s]);
    ed.set_busway(a, &roots(d), on, Span::Through);
    settle(ed, a);
}

fn files(ed: &Editor) -> Vec<String> {
    let mut v: Vec<String> = ed.doc.as_ref().unwrap().tiles.values().flat_map(|t| t.tile.splines.iter().filter(|s| !s.deleted).map(|s| s.file.rsplit('\\').next().unwrap().to_string())).collect();
    v.sort();
    v.dedup();
    v
}

fn toasts(ed: &Editor) -> Vec<String> {
    ed.toasts.iter().map(|t| t.text.clone()).collect()
}

const LONG: &[(bool, [(f64, f64); 2])] = &[(true, [(20., 150.), (580., 150.)])];

fn buses_only(r: &[omsi_map::MapRule], i: usize) -> bool {
    r.iter().any(|r| r.path_index == i as i32 && r.kind.eq_ignore_ascii_case("no_cars"))
}

#[test]
fn an_avenue_gets_a_corridor_and_is_itself_again() {
    for (tag, median) in [("bwplain", 0.0), ("bwgreen", 5.0)] {
        let (mut ed, mut a, d) = drawn(tag, median, median > 0.0, X, false);
        let was = files(&ed);
        let j = only(&ed);
        let mut o = ed.junction_options_of(j.0, j.1);
        o.lights = true;
        ed.set_junction_options(j.1, o);
        settle(&mut ed, &mut a);
        let heads = |ed: &Editor| -> Vec<DVec2> { ed.doc.as_ref().unwrap().tiles.iter().flat_map(|(k, t)| t.tile.objects.iter().filter(|o| o.var_parent.is_some()).map(move |o| tile_origin(*k) + DVec2::new(o.pos[0], o.pos[1]))).collect() };
        let lights = heads(&ed).len();
        corridor(&mut ed, &mut a, &d, 80.0, true);
        // (a light of its own for each bus lane, on the kerb beside it)
        let h = heads(&ed);
        assert!(h.len() == lights + 4 && h.iter().filter(|p| ((p.y - 150.0).abs() - 3.45).abs() < 0.4).count() == 4, "{lights} {h:?}");
        let doc = ed.doc.as_ref().unwrap();
        let bw: Vec<&MapSpline> = doc.tiles.values().flat_map(|t| &t.tile.splines).filter(|s| busway::is_busway(&s.file)).collect();
        assert!(bw.len() >= 2 && toasts(&ed).is_empty(), "{tag}: {:?}", toasts(&ed));
        for s in &bw {
            assert!(busway::bus_lanes(&s.file).iter().all(|b| buses_only(&s.rules, *b)), "buses alone: {:?}", s.rules);
        }
        // through the junction: each bus lane straight on, for buses alone, and no car turns
        // across it
        let j = only(&ed);
        let o = doc.object(j.0, j.1).unwrap();
        let w = ways(&ed, &d, j);
        let on: Vec<&Vec<DVec2>> = w.iter().filter(|w| (w[0].y - 150.0).abs() < 2.5 && (w[0].x - 150.0).abs() > 5.0).collect();
        assert_eq!(on.len(), 2, "{tag}: {:?}", w.iter().map(|w| (w[0], w[w.len() - 1])).collect::<Vec<_>>());
        assert!(on.iter().all(|w| (w[w.len() - 1].y - w[0].y).abs() < 0.1 && (w[w.len() - 1].x - w[0].x).abs() > 10.0));
        assert!(o.rules.iter().any(|r| r.kind.eq_ignore_ascii_case("no_cars")));
        for w in &w {
            let (p, q) = (w[0], w[w.len() - 1]);
            let from_avenue = (p.x - 150.0).abs() > (p.y - 150.0).abs();
            assert!(!from_avenue || (p.y - 150.0) * (q.y - 150.0) > 0.0 || (q.x - p.x).abs() > 12.0 && (q.y - p.y).abs() < 0.2, "{tag}: across the corridor {p:?} {q:?}");
        }
        corridor(&mut ed, &mut a, &d, 80.0, false);
        assert!(!ed.doc.as_ref().unwrap().tiles.values().flat_map(|t| &t.tile.splines).any(|s| busway::is_busway(&s.file) || s.rules.iter().any(|r| r.kind.eq_ignore_ascii_case("no_cars"))));
        assert_eq!(files(&ed), was, "{tag}");
        let _ = std::fs::remove_dir_all(d);
    }
}

fn press(ed: &mut Editor, a: &mut Assets, p: (f64, f64)) {
    ed.busway.on = true;
    ed.cursor = Some(DVec3::new(p.0, p.1, 0.0));
    ed.plan_road(a);
    ed.station_click(a);
    ed.busway.on = false;
    settle(ed, a);
}

/// The stops: place, whether buses at them go east, and whether they lie left of them.
fn stops(ed: &Editor) -> Vec<(DVec2, bool, bool)> {
    let mut v: Vec<_> = ed.doc.as_ref().unwrap().tiles.iter().flat_map(|(k, t)| t.tile.objects.iter().filter(|o| crate::stop_model::is_own(&o.file)).map(move |o| (tile_origin(*k) + DVec2::new(o.pos[0], o.pos[1]), (o.rot[0].rem_euclid(360.0) - 90.0).abs() < 2.0, crate::stops::StopSettings::read(&o.extra).side == crate::stops::Side::Left))).collect();
    v.sort_by(|a, b| a.0.x.total_cmp(&b.0.x));
    v
}

/// Every bus lane's end within the road meets the start of another way for buses.
fn joined(ed: &Editor, a: &mut Assets, d: &std::path::Path, when: &str) {
    let (from, to) = (25.0, 575.0);
    let doc = ed.doc.as_ref().unwrap();
    let mut ends: Vec<(DVec2, bool)> = Vec::new();
    let mut mine: Vec<(DVec2, bool)> = Vec::new();
    for (k, t) in &doc.tiles {
        for s in t.tile.splines.iter().filter(|s| !s.deleted) {
            let m = a.spline_wait(&s.file, 5000).unwrap();
            let c = omsi_geometry::SplineCurve::from_map(s, tile_origin(*k));
            for b in busway::bus_lanes(&s.file) {
                assert!(buses_only(&s.rules, b), "{when}: {} at {:?}, {} m: {:?}", s.file, c.point_at(0.0), s.length, s.rules);
                let p = &m.def.paths[b];
                let e = |at: f64| c.offset_point(at, p.start[0] as f64 * if s.mirror { -1.0 } else { 1.0 }, 0.0).truncate();
                let back = (p.direction == 1) != s.mirror;
                let (i, o) = if back { (s.length, 0.0) } else { (0.0, s.length) };
                ends.extend([(e(i), true), (e(o), false)]);
                mine.extend([(e(i), true), (e(o), false)]);
            }
        }
        for o in t.tile.objects.iter().filter(|o| is_own_junction(&o.file)) {
            for w in ways(ed, d, (*k, o.id)) {
                ends.extend([(w[0], true), (w[w.len() - 1], false)]);
            }
        }
    }
    for (p, starts) in mine.iter().filter(|e| e.0.x > from && e.0.x < to) {
        assert!(ends.iter().any(|q| q.1 != *starts && (q.0 - *p).length() < 0.06), "a bus lane {} at {p:?}", if *starts { "starts from nothing" } else { "leads nowhere" });
    }
}

#[test]
fn stations_along_a_corridor() {
    let (mut ed, mut a, d) = drawn("bwstation", 5.0, true, LONG, false);
    let put = |ed: &mut Editor, x: f64, y: f64| { let k = tile_of(DVec2::new(x, y)); let d = ed.doc.as_mut().unwrap(); let id = d.new_id(); let o = tile_origin(k); d.tiles.get_mut(&k).unwrap().tile.objects.push(MapObject { file: "Sceneryobjects\\x.sco".into(), id, pos: [x - o.x, y - o.y, 0.0], ..Default::default() }); id };
    let find = |ed: &Editor, id: i64| ed.doc.as_ref().unwrap().tiles.iter().find_map(|(k, t)| t.tile.objects.iter().find(|o| o.id == id).map(|o| tile_origin(*k).y + o.pos[1]));
    let (lamp, tree) = (put(&mut ed, 300.0, 139.0), put(&mut ed, 200.0, 150.0));
    corridor(&mut ed, &mut a, &d, 300.0, true);
    assert!(find(&ed, tree).is_none(), "the tree on the green strip");
    assert_eq!(find(&ed, lamp), Some(139.0), "the footway stays where it is");
    let whole = files(&ed);
    for (place, n) in [(Place::One, 2), (Place::Facing, 4), (Place::Central, 4)] {
        for pass in [false, true] {
            ed.busway.settings.place = place;
            ed.busway.settings.pass = pass;
            press(&mut ed, &mut a, (300.0, 144.0));
            let s = stops(&ed);
            assert_eq!(s.len(), n, "{place:?}: {:?}", toasts(&ed));
            assert!(files(&ed).iter().any(|f| f.contains("_station_")) && ed.own_plates().len() == 2, "{:?}", files(&ed));
            joined(&ed, &mut a, &d, "laid");
            for (p, east, left) in &s {
                assert_eq!(*left, place == Place::Central);
                assert_eq!(*east, p.y < 150.0, "{place:?} {p:?}");
            }
            // taken away: the corridor whole again
            let r = at(&ed, 300.0, 150.0);
            ed.set_selection(vec![r]);
            assert_eq!(ed.has_busway(), (true, true));
            ed.take_stations(&mut a, &roots(&d));
            settle(&mut ed, &mut a);
            assert!(stops(&ed).is_empty() && ed.own_plates().is_empty(), "{place:?} {pass}: {:?}", toasts(&ed));
            assert_eq!(files(&ed), whole);
            joined(&ed, &mut a, &d, "taken");
            ed.undo();
            assert_eq!(stops(&ed).len(), n);
            ed.undo();
            assert_eq!((stops(&ed).len(), files(&ed)), (0, whole.clone()));
            settle(&mut ed, &mut a);
        }
    }
    // with a station on it the corridor stays
    press(&mut ed, &mut a, (300.0, 144.0));
    let before = files(&ed);
    corridor(&mut ed, &mut a, &d, 60.0, false);
    assert_eq!(files(&ed), before);
    let _ = std::fs::remove_dir_all(d);
}

/// As on the avenue San Martín: a platform each side of the junction, beside the crossing.
#[test]
fn a_station_at_a_junction() {
    let (mut ed, mut a, d) = six("bwcorner");
    let j = only(&ed);
    let mut o = ed.junction_options_of(j.0, j.1);
    o.lights = true;
    ed.set_junction_options(j.1, o);
    settle(&mut ed, &mut a);
    corridor(&mut ed, &mut a, &d, 100.0, true);
    for after in [false, true] {
        ed.busway.settings.after = after;
        press(&mut ed, &mut a, (300.0, 150.0));
        let s = stops(&ed);
        assert_eq!(s.len(), 4, "{:?}", toasts(&ed));
        // (before the junction: those going east west of it, and the other way round)
        for (p, east, left) in &s {
            assert!(!left && *east == (p.y < 150.0) && ((p.x < 300.0) == *east) != after, "{after} {s:?}");
            assert!((p.x - 300.0).abs() < 55.0, "beside it: {p:?}");
        }
        joined(&ed, &mut a, &d, "corner");
        // the avenue keeps its six lanes, two of them the buses' now
        for (k, t) in &ed.doc.as_ref().unwrap().tiles {
            for q in t.tile.splines.iter().filter(|q| busway::is_busway(&q.file)) {
                let m = a.spline_wait(&q.file, 5000).unwrap();
                assert_eq!(m.def.paths.iter().filter(|p| p.kind == 0).count(), 6, "{} on {k:?}", q.file);
            }
        }
        // three plates: the junction, with a crossing on both arms, and a taper each way
        let plates = ed.own_plates();
        assert_eq!(plates.len(), 3);
        let j = plates.iter().copied().find(|id| ed.arms_of_plate(&mut a, *id).len() == 4).unwrap();
        let k = *ed.doc.as_ref().unwrap().tiles.iter().find(|(_, t)| t.tile.objects.iter().any(|o| o.id == j)).unwrap().0;
        let o = ed.junction_options_of(k, j);
        assert!(o.lights && o.crossing_at(90.0) && o.crossing_at(270.0), "{:?}", o.crossings);
        let heads: Vec<String> = ed.doc.as_ref().unwrap().tiles.values().flat_map(|t| t.tile.objects.iter().filter(|o| o.var_parent == Some(j)).map(|o| o.file.clone())).collect();
        assert!(heads.len() >= 6, "{heads:?}");
        ed.undo();
        assert!(stops(&ed).is_empty() && ed.own_plates().len() == 1);
        settle(&mut ed, &mut a);
    }
    let _ = std::fs::remove_dir_all(d);
}

/// An avenue of three lanes each way, crossed by a street: the six lanes of San Martín.
fn six(tag: &str) -> (Editor, Assets, std::path::PathBuf) {
    let (mut ed, mut a, d) = super::line236_tests::begin(tag);
    let plain = ed.road_type.clone().unwrap();
    super::median_tests::avenue(&d, &mut a, 0.0, false);
    let spec = crate::road_maker::RoadSpec { name: "San Martin".into(), lanes_fwd: 3, lanes_back: 3, roadway_tex: d.join("road.png"), footway_tex: d.join("walk.png"), median_tex: d.join("grass.png"), marked: true, ..Default::default() };
    let spec = crate::road_maker::RoadSpec { markings: spec.standard_markings(), ..spec };
    let av = spec.write(&d.join("content")).unwrap();
    assert!(a.spline_wait(&av, 5000).is_some());
    for (rel, p) in [(av, [(20., 150.), (580., 150.)]), (plain, [(300., 260.), (300., 40.)])] {
        ed.road_type = Some(rel);
        super::line236_tests::draw(&mut ed, &mut a, &p.map(|p| DVec2::new(p.0, p.1)));
    }
    settle(&mut ed, &mut a);
    (ed, a, d)
}

/// `BRIDGE_OUT=dir`: to look at.
#[test]
fn corridors_to_look_at() {
    let Ok(out) = std::env::var("BRIDGE_OUT") else { return };
    use crate::stop_model::Style;
    for (name, place, pass, style) in [("bwcorner", Place::Corner, false, Style::Arch), ("bwone", Place::One, true, Style::Umbrella), ("bwmid", Place::Central, false, Style::Straight)] {
        let (mut ed, mut a, d) = if place == Place::Corner { six(name) } else { drawn(name, 5.0, true, LONG, false) };
        if place == Place::Corner {
            let j = only(&ed);
            let mut o = ed.junction_options_of(j.0, j.1);
            (o.lights, o.look) = (true, crate::signal_kit::Look::new_ones());
            ed.set_junction_options(j.1, o);
            settle(&mut ed, &mut a);
        }
        corridor(&mut ed, &mut a, &d, 100.0, true);
        ed.busway.settings = super::busway_tool::Settings { place, pass, style, name: "Av. San Martín y Ladines".into(), ..Default::default() };
        press(&mut ed, &mut a, (300.0, 144.0));
        super::bridge_tests::dump3(&ed, &d, &out, name);
        let _ = std::fs::remove_dir_all(d);
    }
}
