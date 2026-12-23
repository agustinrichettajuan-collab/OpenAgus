//! Street corners cut off, at ordinary junctions and joint ones.

use super::median_tests::{drawn, only, settle, ways, NEAR, T, X};
use super::*;

/// The plate's triangles that face up, on the map.
fn tops(ed: &Editor, d: &std::path::Path) -> Vec<[DVec3; 3]> {
    let (k, id) = only(ed);
    let doc = ed.doc.as_ref().unwrap();
    let o = doc.object(k, id).unwrap();
    let f = omsi_cfg::resolve_path(&d.join("content"), &o.file);
    let x = std::fs::read_to_string(f.with_file_name("model").join(f.file_name().unwrap()).with_extension("x")).unwrap();
    let body = &x[x.find("Mesh {").unwrap() + 6..];
    let mut n = body.split(|c: char| !(c.is_ascii_digit() || c == '.' || c == '-')).filter(|s| !s.is_empty()).map(|s| s.parse::<f64>().unwrap_or(0.0));
    let count = n.next().unwrap() as usize;
    let mid = tile_origin(k) + DVec2::new(o.pos[0], o.pos[1]);
    let v: Vec<DVec3> = (0..count).map(|_| { let (x, z, y) = (n.next().unwrap(), n.next().unwrap(), n.next().unwrap()); (mid + roads::turn_cw(DVec2::new(x, y), o.rot[0])).extend(z) }).collect();
    let faces = n.next().unwrap() as usize;
    (0..faces).map(|_| { n.next(); [0, 1, 2].map(|_| v[n.next().unwrap() as usize]) }).filter(|t| (t[1] - t[0]).cross(t[2] - t[0]).z.abs() > 1e-6).collect()
}

fn height(t: &[[DVec3; 3]], p: DVec2) -> Option<f64> {
    t.iter().filter_map(|t| {
        let (a, b, c) = (t[0].truncate(), t[1].truncate(), t[2].truncate());
        let den = (b - a).perp_dot(c - a);
        let (u, v) = ((p - a).perp_dot(c - a) / den, (b - a).perp_dot(p - a) / den);
        (u > -1e-6 && v > -1e-6 && u + v < 1.0 + 1e-6).then(|| t[0].z + (t[1].z - t[0].z) * u + (t[2].z - t[0].z) * v)
    }).max_by(f64::total_cmp)
}

#[test]
fn corners_are_cut_off_and_rounded_again() {
    for (name, net, corners) in [("t", T, vec![(1.0, 1.0), (-1.0, 1.0)]), ("x", X, vec![(1.0, 1.0), (-1.0, 1.0), (1.0, -1.0), (-1.0, -1.0)])] {
        let (mut ed, mut a, d) = drawn(&format!("chamfer{name}"), 2.0, true, net, false);
        let at = only(&ed);
        let (doc, plain) = (ed.doc.as_ref().unwrap(), ed.road_type.clone().unwrap());
        let _ = doc;
        let half = |a: &mut Assets, f: &str| { let m = a.spline_wait(f, 5000).unwrap(); crate::pocket::extent(&m).map(|e| e.1 as f64).unwrap_or(m.half_width as f64) };
        let avenue = ed.doc.as_ref().unwrap().tiles[&(0, 0)].tile.splines.iter().find(|s| s.file.contains("Avenue")).unwrap().file.clone();
        let (hx, hy) = (half(&mut a, &plain), half(&mut a, &avenue));
        let before = tops(&ed, &d);
        assert_eq!(ed.set_chamfer(Some(at), 5.0), 1);
        settle(&mut ed, &mut a);
        let now = tops(&ed, &d);
        for (sx, sy) in &corners {
            // (on the cut's middle, just inside it and just past it)
            let p = |leg: f64| DVec2::new(150.0 + sx * (hx + leg / 2.0), 150.0 + sy * (hy + leg / 2.0));
            assert!(height(&before, p(4.8)).is_none(), "{name}: rounded, there is nothing there");
            let z = height(&now, p(4.8)).unwrap_or_else(|| panic!("{name}: no paving at {:?}", p(4.8)));
            assert!((z - 0.23).abs() < 0.05, "{name}: at the footway's height: {z}");
            assert!(height(&now, p(5.4)).is_none(), "{name}: past the cut");
        }
        assert!(ed.chamfer_of(only(&ed).0, only(&ed).1) == 5.0);
        // kept when made again; rounded again it is as it was
        ed.remake_junctions(&mut a, DVec2::new(150.0, 150.0), 60.0);
        settle(&mut ed, &mut a);
        let at = only(&ed);
        assert_eq!(ed.chamfer_of(at.0, at.1), 5.0, "{name}");
        assert_eq!(ed.set_chamfer(None, 0.0), 1);
        settle(&mut ed, &mut a);
        assert_eq!(tops(&ed, &d).len(), before.len(), "{name}");
        let _ = std::fs::remove_dir_all(d);
    }
}

#[test]
fn joint_junctions_have_them_too() {
    let (mut ed, mut a, d) = drawn("chamfernear", 2.0, true, NEAR, false);
    let before = tops(&ed, &d);
    assert_eq!(ed.set_chamfer(None, 5.0), 1);
    settle(&mut ed, &mut a);
    let at = only(&ed);
    assert_eq!(ed.chamfer_of(at.0, at.1), 5.0);
    let now = tops(&ed, &d);
    let area = |t: &[[DVec3; 3]]| t.iter().map(|t| (t[1] - t[0]).truncate().perp_dot((t[2] - t[0]).truncate()).abs() / 2.0).sum::<f64>();
    // four corners, each filled by a few square metres
    let more = area(&now) - area(&before);
    assert!((8.0..80.0).contains(&more), "{more}");
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn new_junctions_have_them_when_asked() {
    let (mut ed, mut a, d) = drawn("chamfernew", 2.0, true, &[], false);
    ed.medians.chamfer = 4.0;
    for p in [[(40., 150.), (260., 150.)], [(150., 260.), (150., 40.)]] {
        super::line236_tests::draw(&mut ed, &mut a, &p.map(|p: (f64, f64)| DVec2::new(p.0, p.1)));
    }
    settle(&mut ed, &mut a);
    let at = only(&ed);
    assert_eq!(ed.chamfer_of(at.0, at.1), 4.0);
    let _ = std::fs::remove_dir_all(d);
}

/// `CHAMFER_OUT=dir`: the plates, to draw them.
#[test]
fn corners_to_look_at() {
    let Ok(out) = std::env::var("CHAMFER_OUT") else { return };
    for (name, net) in [("t", T), ("x", X), ("near", NEAR)] {
        for on in [false, true] {
            let (mut ed, mut a, d) = drawn(&format!("chamferlook{name}{on}"), 2.5, true, net, false);
            if on {
                ed.set_chamfer(None, 5.0);
                settle(&mut ed, &mut a);
            }
            let j = only(&ed);
            let o = ed.doc.as_ref().unwrap().object(j.0, j.1).unwrap();
            let f = omsi_cfg::resolve_path(&d.join("content"), &o.file);
            let mut s = format!("O {} {} {} {}\n", o.pos[0], o.pos[1], o.rot[0], f.with_file_name("model").join(f.file_name().unwrap()).with_extension("x").display());
            for w in ways(&ed, &d, j) {
                s += &format!("W {}\n", w.iter().map(|p| format!("{:.3},{:.3}", p.x, p.y)).collect::<Vec<_>>().join(" "));
            }
            std::fs::write(format!("{out}/median_{name}_{on}.txt"), s).unwrap();
        }
    }
}
