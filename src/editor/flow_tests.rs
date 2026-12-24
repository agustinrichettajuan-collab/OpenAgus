//! The way the cars go, turned a section at a time.

use super::lane_tests::streets;
use super::median_tests::{settle, X};
use super::*;
use crate::lane_count::Flow;

fn press(ed: &mut Editor, a: &mut Assets, p: (f64, f64)) {
    ed.flows.on = true;
    ed.cursor = Some(DVec3::new(p.0, p.1, 0.0));
    ed.flow_click(a);
    ed.flows.on = false;
    settle(ed, a);
}

/// The way the cars go on the road at a place: along +x or +y (Along), against it, or both.
fn way(ed: &Editor, a: &mut Assets, x: f64, y: f64) -> Flow {
    let doc = ed.doc.as_ref().unwrap();
    let (k, id, at) = crate::switches::spline_at(doc, DVec2::new(x, y), 3.0).unwrap();
    let s = doc.spline(k, id).unwrap();
    let h = roads::dir(omsi_geometry::SplineCurve::from_map(s, tile_origin(k)).heading_at(at));
    let m = a.spline_wait(&s.file, 5000).unwrap();
    let f = Flow::of(m.def.paths.iter().filter(|p| p.kind == 0).map(|p| &p.direction)).unwrap();
    if h.x + h.y > 0.0 { f } else { f.turned() }
}

/// How many lanes of the only junction come out of the arm towards `d` and how many go into it.
fn at_arm(ed: &Editor, d: &std::path::Path, out: DVec2) -> (usize, usize) {
    let j = super::median_tests::only(ed);
    let w = super::median_tests::ways(ed, d, j);
    let c = DVec2::new(150.0, 150.0);
    let on = |p: DVec2| (p - c).normalize_or_zero().dot(out) > 0.8 && (p - c).length() > 3.0;
    let ends: Vec<(DVec2, DVec2)> = w.iter().map(|l| (*l.first().unwrap(), *l.last().unwrap())).collect();
    (ends.iter().filter(|e| on(e.0)).count(), ends.iter().filter(|e| on(e.1)).count())
}

#[test]
fn a_click_turns_a_section_and_its_junction() {
    let (mut ed, mut a, d, _, rel) = streets("flow", X);
    assert_eq!([way(&ed, &mut a, 80., 150.), way(&ed, &mut a, 220., 150.)], [Flow::Both; 2]);
    let west = DVec2::new(-1.0, 0.0);
    let was = at_arm(&ed, &d, west);
    assert!(was.0 > 0 && was.1 > 0, "{was:?}");
    let mut got = Vec::new();
    for i in 0..3 {
        press(&mut ed, &mut a, (80., 150.));
        let f = way(&ed, &mut a, 80., 150.);
        got.push(f);
        // only that section; the lanes over the junction as it goes
        assert_eq!([way(&ed, &mut a, 220., 150.), way(&ed, &mut a, 150., 60.)], [Flow::Both; 2], "{i}");
        let (from, to) = at_arm(&ed, &d, west);
        match f {
            Flow::Along => assert!(from > 0 && to == 0, "{from} {to}"),
            Flow::Against => assert!(from == 0 && to > 0, "{from} {to}"),
            Flow::Both => assert_eq!((from, to), was),
        }
    }
    assert!(got[2] == Flow::Both && got.contains(&Flow::Along) && got.contains(&Flow::Against), "{got:?}");
    let doc = ed.doc.as_ref().unwrap();
    let (k, id, _) = crate::switches::spline_at(doc, DVec2::new(80., 150.), 3.0).unwrap();
    assert!(doc.spline(k, id).unwrap().file.eq_ignore_ascii_case(&rel), "its own type again");
    // three clicks, three steps; the whole street in one
    for _ in 0..3 { ed.undo() }
    settle(&mut ed, &mut a);
    assert_eq!(way(&ed, &mut a, 80., 150.), Flow::Both);
    ed.flows.on_through = true;
    press(&mut ed, &mut a, (80., 150.));
    let f = way(&ed, &mut a, 80., 150.);
    assert!(f != Flow::Both && way(&ed, &mut a, 220., 150.) == f && way(&ed, &mut a, 150., 60.) == Flow::Both, "one way right through");
    ed.undo();
    settle(&mut ed, &mut a);
    assert_eq!([way(&ed, &mut a, 80., 150.), way(&ed, &mut a, 220., 150.)], [Flow::Both; 2]);
    let _ = std::fs::remove_dir_all(d);
}
