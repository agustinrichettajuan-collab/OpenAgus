//! Humps, raised crossings and dips cut into a road.

use super::median_tests::{drawn, only, settle};
use super::*;
use crate::junction::hump::{Hump, Shape};

fn text(ed: &Editor, d: &std::path::Path) -> (String, String) {
    let j = only(ed);
    let o = ed.doc.as_ref().unwrap().object(j.0, j.1).unwrap();
    let f = omsi_cfg::resolve_path(&d.join("content"), &o.file);
    (String::from_utf8_lossy(&std::fs::read(&f).unwrap()).to_string(), std::fs::read_to_string(f.with_file_name("model").join(f.file_name().unwrap()).with_extension("x")).unwrap())
}

/// The heights (least, most) of the vertices over the roadway's middle, and of the car lanes'
/// ends.
fn heights(t: &(String, String)) -> ((f64, f64), (f64, f64)) {
    let body = &t.1[t.1.find("Mesh {").unwrap() + 6..];
    let mut n = body.split(|c: char| !(c.is_ascii_digit() || c == '.' || c == '-')).filter(|s| !s.is_empty()).map(|s| s.parse::<f64>().unwrap_or(0.0));
    let count = n.next().unwrap() as usize;
    let v: Vec<[f64; 3]> = (0..count).map(|_| [n.next().unwrap(), n.next().unwrap(), n.next().unwrap()]).collect();
    let mid: Vec<f64> = v.iter().filter(|p| p[0].hypot(p[2]) < 1.0).map(|p| p[1]).collect();
    let lanes: Vec<f64> = t.0.split("[path]").skip(1).filter_map(|b| { let v: Vec<f64> = b.lines().skip(1).take(9).filter_map(|l| l.trim().parse().ok()).collect(); (v[8] == 0.0).then_some(v[2]) }).collect();
    let range = |v: &[f64]| (v.iter().copied().fold(f64::MAX, f64::min), v.iter().copied().fold(f64::MIN, f64::max));
    (range(&mid), range(&lanes))
}

#[test]
fn the_roadway_rises_and_sinks() {
    let (mut ed, mut a, d) = drawn("hump", 2.0, true, &[(false, [(40., 150.), (220., 150.)])], false);
    let (k, id, _) = crate::switches::spline_at(ed.doc.as_ref().unwrap(), DVec2::new(100.0, 150.0), 3.0).unwrap();
    let (_, _, at) = ed.road_at(DVec2::new(120.0, 150.0)).unwrap();
    ed.insert_piece_at(&mut a, k, id, at, Some(Hump::new(Shape::Hump))).expect("put in");
    settle(&mut ed, &mut a);
    let road = {
        let t = text(&ed, &d);
        assert!(t.0.contains("hump=hump:0.070") && t.0.contains("[surface]"), "{}", &t.0[..200]);
        let (mid, lanes) = heights(&t);
        assert!(lanes.1 - lanes.0 > 0.06 && lanes.1 - lanes.0 < 0.075, "the lanes go up over it: {lanes:?}");
        assert!(mid.1 > lanes.1 - 0.02, "{mid:?} {lanes:?}");
        lanes.0
    };
    let j = only(&ed);
    for (shape, up) in [(Shape::Table, 1.0), (Shape::Dip, -1.0)] {
        let j = only(&ed);
        let mut o = ed.junction_options_of(j.0, j.1);
        o.hump = Some(Hump { shape, high: 0.1 });
        o.crossings = if shape == Shape::Table { vec![90.0] } else { vec![] };
        ed.set_junction_options(j.1, o);
        settle(&mut ed, &mut a);
        let t = text(&ed, &d);
        let (_, lanes) = heights(&t);
        assert!((lanes.1 - lanes.0 - 0.1).abs() < 0.004, "{shape:?} {lanes:?}");
        assert!(if up > 0.0 { (lanes.0 - road).abs() < 0.004 } else { (lanes.1 - road).abs() < 0.004 }, "{shape:?}: its ends level with the road: {lanes:?} {road}");
        assert_eq!(t.1.contains("om_zebra_white"), shape == Shape::Table);
    }
    // taken out: the road is whole again
    let _ = j;
    let j = only(&ed);
    ed.set_junction_options(j.1, Default::default());
    settle(&mut ed, &mut a);
    assert!(ed.own_plates().is_empty());
    assert!(ed.road_at(DVec2::new(120.0, 150.0)).is_some(), "joined across");
    let _ = std::fs::remove_dir_all(d);
}

/// `HUMP_OUT=dir`: each, to draw it.
#[test]
fn humps_to_look_at() {
    let Ok(out) = std::env::var("HUMP_OUT") else { return };
    for (name, shape) in [("hump", Shape::Hump), ("table", Shape::Table), ("dip", Shape::Dip)] {
        let (mut ed, mut a, d) = drawn(&format!("humplook{name}"), 2.0, true, &[(false, [(40., 150.), (220., 150.)])], false);
        let (k, id, at) = ed.road_at(DVec2::new(120.0, 150.0)).unwrap();
        ed.insert_piece_at(&mut a, k, id, at, Some(Hump::new(shape))).unwrap();
        settle(&mut ed, &mut a);
        let t = text(&ed, &d);
        let j = only(&ed);
        let o = ed.doc.as_ref().unwrap().object(j.0, j.1).unwrap();
        std::fs::write(format!("{out}/{name}.x"), t.1).unwrap();
        std::fs::write(format!("{out}/{name}.rot"), format!("{} {}", o.rot[0], o.pos[2])).unwrap();
        std::fs::write(format!("{out}/{name}.tri"), b"").unwrap();
    }
}
