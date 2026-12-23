//! An avenue's median run on through its junctions, drawn and changed as the tool does it.

use super::line236_tests::{begin, draw};
use super::*;
use crate::junction::median::MedianRoad;

/// An avenue of two lanes each way with a kerbed grass strip between, and the plain street of
/// the fixture.
pub(super) fn avenue(dir: &std::path::Path, a: &mut Assets, median: f32, raised: bool) -> String {
    let tex = |n: &str, c: [u8; 3]| {
        let p = dir.join(n);
        image::RgbaImage::from_fn(16, 16, |x, y| { let k = if (x / 4 + y / 4) % 2 == 0 { 0 } else { 14 }; image::Rgba([c[0] + k, c[1] + k, c[2] + k, 255]) }).save(&p).unwrap();
        p
    };
    let spec = crate::road_maker::RoadSpec { name: format!("Avenue{median}{raised}"), lanes_fwd: 2, lanes_back: 2, median, median_raised: raised, roadway_tex: tex("road.png", [84, 86, 90]), footway_tex: tex("walk.png", [176, 172, 164]), median_tex: tex("grass.png", [96, 140, 60]), ..Default::default() };
    let rel = spec.write(&dir.join("content")).unwrap();
    assert!(a.spline_wait(&rel, 5000).is_some());
    rel
}

pub(super) fn settle(ed: &mut Editor, a: &mut Assets) {
    for _ in 0..4 {
        a.poll();
        ed.tick(a, 0.0, false);
    }
}

/// The only junction on the map.
pub(super) fn only(ed: &Editor) -> (TileKey, i64) {
    let v = ed.own_plates();
    assert_eq!(v.len(), 1, "one junction: {v:?}");
    let id = *v.iter().next().unwrap();
    (*ed.doc.as_ref().unwrap().tiles.iter().find(|(_, t)| t.tile.objects.iter().any(|o| o.id == id)).unwrap().0, id)
}

fn text(ed: &Editor, d: &std::path::Path, (k, id): (TileKey, i64)) -> String {
    let o = ed.doc.as_ref().unwrap().object(k, id).unwrap();
    String::from_utf8_lossy(&std::fs::read(omsi_cfg::resolve_path(&d.join("content"), &o.file)).unwrap()).to_string()
}

/// The ways cars take through it, on the map: joined up from their pieces.
pub(super) fn ways(ed: &Editor, d: &std::path::Path, at: (TileKey, i64)) -> Vec<Vec<DVec2>> {
    let o = ed.doc.as_ref().unwrap().object(at.0, at.1).unwrap();
    let (mid, turn) = (tile_origin(at.0) + DVec2::new(o.pos[0], o.pos[1]), o.rot[0]);
    let text = text(ed, d, at);
    let mut out: Vec<Vec<DVec2>> = Vec::new();
    for b in text.split("[path]").skip(1) {
        let v: Vec<f64> = b.lines().skip(1).take(12).filter_map(|l| l.trim().parse().ok()).collect();
        if v.len() < 12 || v[8] != 0.0 {
            continue;
        }
        let s = Seg { start: DVec2::new(v[0], v[1]), heading: v[3], radius: v[4], length: v[5] };
        let n = (s.length / 0.25).ceil().max(1.0) as usize;
        let p: Vec<DVec2> = (0..=n).map(|i| mid + roads::turn_cw(s.point(s.length * i as f64 / n as f64), turn)).collect();
        match out.last_mut().filter(|w| (*w.last().unwrap() - p[0]).length() < 0.02) {
            Some(w) => w.extend(&p[1..]),
            None => out.push(p),
        }
    }
    out
}

/// How many of the ways cross the line from `a` to `b`.
fn across(ways: &[Vec<DVec2>], a: DVec2, b: DVec2) -> usize {
    let n = (b - a).perp().normalize();
    ways.iter().filter(|w| w.windows(2).any(|p| { let (s, t) = ((p[0] - a).dot(n), (p[1] - a).dot(n)); s * t < 0.0 && { let q = p[0].lerp(p[1], s / (s - t)); (q - a).dot(b - a) > 0.0 && (q - b).dot(a - b) > 0.0 } })).count()
}

fn grass(d: &std::path::Path, ed: &Editor, (k, id): (TileKey, i64)) -> bool {
    let o = ed.doc.as_ref().unwrap().object(k, id).unwrap();
    let f = omsi_cfg::resolve_path(&d.join("content"), &o.file);
    let x = std::fs::read_to_string(f.with_file_name("model").join(f.file_name().unwrap()).with_extension("x")).unwrap();
    x.contains("grass")
}

pub(super) fn drawn(tag: &str, median: f32, raised: bool, streets: &[(bool, [(f64, f64); 2])], keep: bool) -> (Editor, Assets, std::path::PathBuf) {
    let (mut ed, mut a, d) = begin(tag);
    let (plain, av) = (ed.road_type.clone().unwrap(), avenue(&d, &mut a, median, raised));
    ed.medians.keep = keep;
    for (wide, p) in streets {
        ed.road_type = Some(if *wide { av.clone() } else { plain.clone() });
        draw(&mut ed, &mut a, &p.map(|p| DVec2::new(p.0, p.1)));
    }
    settle(&mut ed, &mut a);
    (ed, a, d)
}

pub(super) const T: &[(bool, [(f64, f64); 2])] = &[(true, [(40., 150.), (260., 150.)]), (false, [(150., 260.), (150., 150.)])];
pub(super) const X: &[(bool, [(f64, f64); 2])] = &[(true, [(40., 150.), (260., 150.)]), (false, [(150., 260.), (150., 40.)])];
/// Two streets, one from each side, too close together for a junction each: Oro and the next.
pub(super) const NEAR: &[(bool, [(f64, f64); 2])] = &[(true, [(40., 150.), (260., 150.)]), (false, [(130., 260.), (130., 150.)]), (false, [(152., 40.), (152., 150.)])];

fn one(ed: &Editor, a: &mut Assets, at: (TileKey, i64)) -> MedianRoad {
    // (the models are read on other threads: on a busy machine a while passes)
    let mut v = ed.median_roads(a, at.0, at.1);
    for _ in 0..500 {
        if !v.is_empty() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
        a.poll();
        v = ed.median_roads(a, at.0, at.1);
    }
    assert_eq!(v.len(), 1, "{v:?}");
    v[0].clone()
}

#[test]
fn a_median_is_turned_on_and_off_at_a_side_street() {
    for (name, net, raised, all, open) in [("t", T, true, 8, 3), ("x", X, true, 14, 8), ("level", T, false, 8, 3)] {
        let (mut ed, mut a, d) = drawn(&format!("median{name}"), 2.5, raised, net, false);
        let at = only(&ed);
        let r = one(&ed, &mut a, at);
        assert!(r.whole && !r.on && r.file.contains("Avenue"), "{name}: {r:?}");
        let (p, q) = r.ends;
        let before = ways(&ed, &d, at);
        assert!(across(&before, p, q) >= open.min(2) && !grass(&d, &ed, at), "{name}: {} ways, {} across", before.len(), across(&before, p, q));
        let _ = all;

        ed.set_median(at.0, at.1, &r, true);
        settle(&mut ed, &mut a);
        let at = only(&ed);
        let now = ways(&ed, &d, at);
        assert_eq!(across(&now, p, q), 0, "{name}: nobody crosses it");
        assert!(grass(&d, &ed, at), "{name}: its grass is in the plate");
        assert!(one(&ed, &mut a, at).on);
        // every lane that comes in still leads somewhere: from the avenue's straight on, from the
        // side street's to the right
        let starts = |w: &[Vec<DVec2>]| { let mut v: Vec<(i64, i64)> = w.iter().map(|w| ((w[0].x * 10.0).round() as i64, (w[0].y * 10.0).round() as i64)).collect(); v.sort(); v.dedup(); v };
        assert_eq!(starts(&now), starts(&before), "{name}: a lane was left without a way");
        assert!(now.len() < before.len());

        // kept when it is made again, by itself and with everything round it
        ed.remake_junction(at.1);
        settle(&mut ed, &mut a);
        assert!(one(&ed, &mut a, only(&ed)).on, "{name}: kept when built again");
        ed.remake_junctions(&mut a, DVec2::new(150.0, 150.0), 60.0);
        settle(&mut ed, &mut a);
        assert!(one(&ed, &mut a, only(&ed)).on, "{name}: kept when taken apart and joined again");

        // and off again: as it was
        let at = only(&ed);
        ed.toggle_median(&mut a, at.0, at.1);
        settle(&mut ed, &mut a);
        let at = only(&ed);
        assert!(!one(&ed, &mut a, at).on && !grass(&d, &ed, at));
        assert_eq!(ways(&ed, &d, at).len(), before.len(), "{name}");
        ed.undo();
        settle(&mut ed, &mut a);
        assert!(one(&ed, &mut a, only(&ed)).on, "{name}: one undo step");
        let _ = std::fs::remove_dir_all(d);
    }
}

#[test]
fn new_junctions_keep_it_when_asked() {
    for (name, net) in [("t", T), ("x", X), ("near", NEAR)] {
        let (ed, mut a, d) = drawn(&format!("keepmedian{name}"), 2.0, true, net, true);
        let at = only(&ed);
        let r = one(&ed, &mut a, at);
        assert!(r.on && grass(&d, &ed, at), "{name}: {r:?}");
        assert_eq!(across(&ways(&ed, &d, at), r.ends.0, r.ends.1), 0, "{name}");
        let _ = std::fs::remove_dir_all(d);
    }
    // two avenues: neither, as nobody could cross
    let (ed, mut a, d) = drawn("keepmediantwo", 2.0, true, &[(true, [(40., 150.), (260., 150.)]), (true, [(150., 260.), (150., 40.)])], true);
    let at = only(&ed);
    let v = ed.median_roads(&mut a, at.0, at.1);
    assert!(v.len() == 2 && v.iter().all(|r| r.whole && !r.on), "{v:?}");
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn a_joint_junction_has_it_too() {
    let (mut ed, mut a, d) = drawn("mediannear", 2.0, true, NEAR, false);
    let at = only(&ed);
    let r = one(&ed, &mut a, at);
    assert!(r.line.is_some() && !r.on, "it is one of roads run together: {r:?}");
    let before = ways(&ed, &d, at);
    assert!(across(&before, r.ends.0, r.ends.1) > 0);
    for again in 0..3 {
        if again == 0 {
            ed.toggle_median(&mut a, at.0, at.1);
        } else if again == 1 {
            let at = only(&ed);
            ed.remake_junction(at.1);
        } else {
            ed.remake_junctions(&mut a, DVec2::new(141.0, 150.0), 60.0);
        }
        settle(&mut ed, &mut a);
        let at = only(&ed);
        let now = ways(&ed, &d, at);
        assert!(one(&ed, &mut a, at).on && grass(&d, &ed, at), "{again}");
        assert_eq!(across(&now, r.ends.0, r.ends.1), 0, "{again}");
        // the avenue both ways, and in and out of each street on its own side
        assert!(now.len() >= 4 + 2 + 2, "{again}: {} ways", now.len());
    }
    let at = only(&ed);
    ed.toggle_median(&mut a, at.0, at.1);
    settle(&mut ed, &mut a);
    assert!(!grass(&d, &ed, only(&ed)));
    let _ = std::fs::remove_dir_all(d);
}

/// The bends of roads run together are bends, from wide roads too, and one lane turns into one.
#[test]
fn turns_of_a_joint_junction_have_no_corners() {
    let (ed, _a, d) = drawn("medianbends", 2.0, true, NEAR, false);
    let w = ways(&ed, &d, only(&ed));
    for w in &w {
        let dirs: Vec<DVec2> = w.windows(2).map(|p| p[1] - p[0]).filter(|d| d.length() > 0.02).map(|d| d.normalize()).collect();
        assert!(dirs.windows(2).all(|d| d[0].dot(d[1]) > 0.97), "a corner in {:?} -> {:?}", w[0], w.last());
    }
    // right out of the avenue into each street: from the kerb lane alone
    for (from, to) in [(156.5, 130.0), (143.5, 152.0)] {
        let right = |w: &&Vec<DVec2>| (w.last().unwrap().x - to).abs() < 3.0 && (w[0].y - 150.0).signum() == (w.last().unwrap().y - 150.0).signum() && (w[0].x - to).abs() > 5.0;
        let v: Vec<f64> = w.iter().filter(right).map(|w| w[0].y).collect();
        assert!(v.len() == 1 && (v[0] - from).abs() < 0.3, "{v:?}");
    }
    let _ = std::fs::remove_dir_all(d);
}

/// Two avenues: the one chosen runs on, and the other gives way when it is chosen.
#[test]
fn of_two_avenues_one_runs_on() {
    let (mut ed, mut a, d) = drawn("mediantwo", 2.0, true, &[(true, [(40., 150.), (260., 150.)]), (true, [(150., 260.), (150., 40.)])], false);
    for n in [0, 1] {
        let at = only(&ed);
        let v = ed.median_roads(&mut a, at.0, at.1);
        ed.set_median(at.0, at.1, &v[n], true);
        settle(&mut ed, &mut a);
        let at = only(&ed);
        let v = ed.median_roads(&mut a, at.0, at.1);
        assert_eq!(v.iter().filter(|r| r.on).count(), 1);
        let r = v.iter().find(|r| r.on).unwrap();
        assert_eq!(across(&ways(&ed, &d, at), r.ends.0, r.ends.1), 0);
    }
    let _ = std::fs::remove_dir_all(d);
}

/// A side street without a median on the way straight on: said why, and nothing changes.
#[test]
fn a_median_needs_one_on_the_other_side() {
    let net: &[(bool, [(f64, f64); 2])] = &[(true, [(40., 150.), (150., 150.)]), (false, [(150., 150.), (260., 150.)]), (false, [(150., 260.), (150., 150.)])];
    let (mut ed, mut a, d) = drawn("medianside", 2.0, true, net, true);
    let at = only(&ed);
    let r = one(&ed, &mut a, at);
    assert!(!r.whole && !r.on, "{r:?}");
    ed.toggle_median(&mut a, at.0, at.1);
    settle(&mut ed, &mut a);
    assert_eq!(only(&ed), at, "left as it is");
    let _ = std::fs::remove_dir_all(d);
}

/// `MEDIAN_OUT=dir` keeps the maps made there, to draw them.
#[test]
fn medians_to_look_at() {
    let Ok(out) = std::env::var("MEDIAN_OUT") else { return };
    let bend: &[(bool, [(f64, f64); 2])] = &[(true, [(40., 130.), (150., 150.)]), (true, [(150., 150.), (260., 200.)]), (false, [(150., 260.), (150., 150.)])];
    for (name, net, median, zebra) in [("t", T, 2.5, false), ("x", X, 2.5, false), ("near", NEAR, 2.5, false), ("bend", bend, 2.5, false), ("zebra", T, 2.5, true)] {
        for on in [false, true] {
            let (mut ed, mut a, d) = drawn(&format!("look{name}{on}"), median, true, net, on);
            let mut at = only(&ed);
            if zebra {
                let mut o = ed.junction_options_of(at.0, at.1);
                o.crossings = vec![90.0, 270.0];
                ed.set_junction_options(at.1, o);
                settle(&mut ed, &mut a);
                at = only(&ed);
            }
            let doc = ed.doc.as_ref().unwrap();
            let mut s = String::new();
            let o = doc.object(at.0, at.1).unwrap();
            let f = omsi_cfg::resolve_path(&d.join("content"), &o.file);
            let org = tile_origin(at.0);
            s += &format!("O {} {} {} {}\n", org.x + o.pos[0], org.y + o.pos[1], o.rot[0], f.with_file_name("model").join(f.file_name().unwrap()).with_extension("x").display());
            for w in ways(&ed, &d, at) {
                s += &format!("W {}\n", w.iter().map(|p| format!("{:.3},{:.3}", p.x, p.y)).collect::<Vec<_>>().join(" "));
            }
            std::fs::write(format!("{out}/median_{name}_{on}.txt"), s).unwrap();
        }
    }
}
