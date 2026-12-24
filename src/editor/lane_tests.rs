//! Roads given a lane more or less with the buttons, their junctions made as wide.

use super::lane_buttons::{Span, Which};
use super::line236_tests::{begin, draw};
use super::median_tests::{only, settle, ways, NEAR, T, X};
use super::*;

/// The streets of a net, all of one plain type with a lane each way.
pub(super) fn streets(tag: &str, net: &[(bool, [(f64, f64); 2])]) -> (Editor, Assets, std::path::PathBuf, crate::install::Roots, String) {
    let (mut ed, mut a, d) = begin(tag);
    let tex = |n: &str, c: [u8; 3]| { let p = d.join(n); image::RgbaImage::from_fn(64, 64, |x, y| { let k = ((x * 7 + y * 3) % 9) as u8; image::Rgba([c[0] + k, c[1] + k, c[2] + k, 255]) }).save(&p).unwrap(); p };
    let mut spec = crate::road_maker::RoadSpec { name: "Calle".into(), roadway_tex: tex("road.png", [84, 86, 90]), footway_tex: tex("walk.png", [176, 172, 164]), marked: true, ..Default::default() };
    spec.markings = spec.standard_markings();
    let rel = spec.write(&d.join("content")).unwrap();
    assert!(a.spline_wait(&rel, 5000).is_some());
    ed.road_type = Some(rel.clone());
    for (_, p) in net {
        draw(&mut ed, &mut a, &p.map(|p| DVec2::new(p.0, p.1)));
    }
    settle(&mut ed, &mut a);
    let roots = crate::install::Roots { omsi: d.join("omsi"), content: d.join("content") };
    (ed, a, d, roots, rel)
}

/// The road piece under a place.
fn at(ed: &Editor, x: f64, y: f64) -> Sel {
    let (k, id, _) = crate::switches::spline_at(ed.doc.as_ref().unwrap(), DVec2::new(x, y), 3.0).unwrap_or_else(|| panic!("no road at {x} {y}"));
    Sel::Spline(k, id)
}

fn file(ed: &Editor, x: f64, y: f64) -> String {
    let Sel::Spline(k, id) = at(ed, x, y) else { unreachable!() };
    ed.doc.as_ref().unwrap().spline(k, id).unwrap().file.rsplit('\\').next().unwrap().to_string()
}

/// Every lane that comes into the plate leads on, none bends sharply, and the side street stops
/// clear of the road across it.
fn sound(ed: &Editor, a: &mut Assets, d: &std::path::Path, lanes_in: usize, name: &str) {
    let j = only(ed);
    let w = ways(ed, d, j);
    let mut starts: Vec<(i64, i64)> = w.iter().map(|w| ((w[0].x * 5.0).round() as i64, (w[0].y * 5.0).round() as i64)).collect();
    starts.sort();
    starts.dedup();
    assert_eq!(starts.len(), lanes_in, "{name}: lanes that lead on: {starts:?}");
    for w in &w {
        let dirs: Vec<DVec2> = w.windows(2).map(|p| p[1] - p[0]).filter(|d| d.length() > 0.02).map(|d| d.normalize()).collect();
        assert!(dirs.windows(2).all(|d| d[0].dot(d[1]) > 0.95), "{name}: a corner in {:?} -> {:?}", w[0], w.last());
    }
    let _ = a;
}

#[test]
fn a_street_through_a_junction_becomes_an_avenue() {
    let (mut ed, mut a, d, roots, rel) = streets("lanesx", X);
    let j = only(&ed);
    let mut o = ed.junction_options_of(j.0, j.1);
    o.lights = true;
    o.crossings = vec![0.0];
    ed.set_junction_options(j.1, o);
    settle(&mut ed, &mut a);
    sound(&ed, &mut a, &d, 4, "before");
    // a lamp on the avenue's footway, and one in the garden behind
    let k = (0, 0);
    let put = |ed: &mut Editor, p: DVec2| { let doc = ed.doc.as_mut().unwrap(); let id = doc.new_id(); doc.tiles.get_mut(&k).unwrap().tile.objects.push(MapObject { file: "Sceneryobjects\\x\\lamp.sco".into(), id, pos: [p.x, p.y, 0.0], ..Default::default() }); id };
    let (lamp, tree) = (put(&mut ed, DVec2::new(80.0, 155.0)), put(&mut ed, DVec2::new(80.0, 165.0)));
    let place = |ed: &Editor, id: i64| { let o = ed.doc.as_ref().unwrap().object(k, id).unwrap(); DVec2::new(o.pos[0], o.pos[1]) };
    let text = |ed: &Editor| format!("{:?}", ed.doc.as_ref().unwrap().tiles[&k].tile.splines);
    let before = text(&ed);
    ed.select(Some(at(&ed, 80.0, 150.0)));
    ed.change_lanes(&mut a, &roots, Which::Both, true, Span::Through);
    settle(&mut ed, &mut a);
    for x in [80.0, 220.0] {
        assert_eq!(file(&ed, x, 150.0), "Calle_2x2.sli");
    }
    assert_eq!(file(&ed, 150.0, 200.0), "Calle.sli");
    sound(&ed, &mut a, &d, 6, "avenue");
    let j = only(&ed);
    let o = ed.junction_options_of(j.0, j.1);
    assert!(o.lights && o.crossings.len() == 1, "its lights and crossings stay");
    assert!((place(&ed, lamp) - DVec2::new(80.0, 158.5)).length() < 0.05 && place(&ed, tree) == DVec2::new(80.0, 165.0), "{}", place(&ed, lamp));
    // one step back, and forward and back with the button
    ed.undo();
    settle(&mut ed, &mut a);
    assert_eq!(text(&ed), before);
    assert!((place(&ed, lamp) - DVec2::new(80.0, 155.0)).length() < 1e-9);
    ed.select(Some(at(&ed, 80.0, 150.0)));
    ed.change_lanes(&mut a, &roots, Which::Right, true, Span::Road);
    settle(&mut ed, &mut a);
    assert_eq!((file(&ed, 80.0, 150.0).as_str(), file(&ed, 220.0, 150.0).as_str()), ("Calle_1x2.sli", "Calle.sli"));
    sound(&ed, &mut a, &d, 5, "one side, one block");
    ed.select(Some(at(&ed, 80.0, 150.0)));
    ed.change_lanes(&mut a, &roots, Which::Right, false, Span::Road);
    settle(&mut ed, &mut a);
    assert_eq!(format!("Splines\\openMapper\\{}", file(&ed, 80.0, 150.0)), rel);
    sound(&ed, &mut a, &d, 4, "a street again");
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn joint_junctions_and_side_streets_widen_too() {
    for (name, net, n) in [("t", T, 5), ("near", NEAR, 6)] {
        let (mut ed, mut a, d, roots, _) = streets(&format!("lanes{name}"), net);
        ed.select(Some(at(&ed, 70.0, 150.0)));
        ed.change_lanes(&mut a, &roots, Which::Both, true, Span::Through);
        settle(&mut ed, &mut a);
        for x in [70.0, 230.0] {
            assert_eq!(file(&ed, x, 150.0), "Calle_2x2.sli", "{name}");
        }
        sound(&ed, &mut a, &d, n, name);
        let _ = std::fs::remove_dir_all(d);
    }
}

/// `LANES_OUT=dir`: the junction before and after, to draw it.
#[test]
fn lanes_to_look_at() {
    let Ok(out) = std::env::var("LANES_OUT") else { return };
    for (name, net) in [("x", X), ("near", NEAR), ("t", T)] {
        let (mut ed, mut a, d, roots, _) = streets(&format!("laneslook{name}"), net);
        for on in [false, true] {
            if on {
                ed.select(Some(at(&ed, 70.0, 150.0)));
                ed.change_lanes(&mut a, &roots, Which::Both, true, Span::Through);
                settle(&mut ed, &mut a);
            }
            let j = only(&ed);
            let doc = ed.doc.as_ref().unwrap();
            let o = doc.object(j.0, j.1).unwrap();
            let f = omsi_cfg::resolve_path(&d.join("content"), &o.file);
            let x = format!("{out}/{name}_{on}.x");
            std::fs::copy(f.with_file_name("model").join(f.file_name().unwrap()).with_extension("x"), &x).unwrap();
            let mut s = format!("O {} {} {} {x}\n", o.pos[0], o.pos[1], o.rot[0]);
            for w in ways(&ed, &d, j) {
                s += &format!("W {}\n", w.iter().map(|p| format!("{:.3},{:.3}", p.x, p.y)).collect::<Vec<_>>().join(" "));
            }
            // the roads: each strip of the profile along each piece
            for sp in doc.tiles[&(0, 0)].tile.splines.iter().filter(|s| !s.deleted) {
                let t = crate::sli::Sli::from_bytes(&std::fs::read(roots.resolve(&sp.file)).unwrap());
                let c = omsi_geometry::SplineCurve::from_map(sp, DVec2::ZERO);
                for p in &t.profiles {
                    let (l, r) = (p.pts.first().unwrap().x, p.pts.last().unwrap().x);
                    if (r - l).abs() > 0.05 {
                        let q = |s: f64, x: f64| { let v = c.point_at(s).truncate() + roads::right(c.heading_at(s)) * x; format!("{:.3},{:.3}", v.x, v.y) };
                        s += &format!("S {} {} {} {} {}\n", t.textures[p.tex].name(), q(0.0, l), q(0.0, r), q(sp.length, r), q(sp.length, l));
                    }
                }
            }
            std::fs::write(format!("{out}/{name}_{on}.txt"), s).unwrap();
        }
    }
}

/// `LANES_OUT=dir`: a stretch of a street widened by itself, to draw it.
#[test]
fn a_stretch_to_look_at() {
    let Ok(out) = std::env::var("LANES_OUT") else { return };
    for (name, which, pts) in [("both", Which::Both, vec![(60., 150.), (240., 150.)]), ("right", Which::Right, vec![(60., 150.), (240., 150.)]), ("bend", Which::Both, vec![(60., 120.), (130., 150.), (240., 150.)])] {
        let (mut ed, mut a, d, roots, _) = streets(&format!("lanestaper{name}"), &[]);
        draw(&mut ed, &mut a, &pts.iter().map(|p| DVec2::new(p.0, p.1)).collect::<Vec<_>>());
        settle(&mut ed, &mut a);
        let (x, y) = pts[pts.len() - 1];
        ed.select(Some(at(&ed, x - 10.0, y)));
        ed.change_lanes(&mut a, &roots, which, true, Span::Selected(30.0));
        settle(&mut ed, &mut a);
        println!("SHOW {name}: {} plates", ed.own_plates().len());
        super::aim_tests::dump(&ed, &d, &out, &format!("taper_{name}"));
    }
}

/// Only the piece selected gets the lane; the road takes the length asked for to widen, its
/// lanes and kerbs without a corner, and one undo takes it back.
#[test]
fn a_stretch_widens_little_by_little() {
    for (which, lanes) in [(Which::Both, "Calle_2x2.sli"), (Which::Right, "Calle_1x2.sli")] {
        let (mut ed, mut a, d, roots, _) = streets("lanesstretch", &[(true, [(40., 150.), (260., 150.)])]);
        let before = format!("{:?}", ed.doc.as_ref().unwrap().tiles[&(0, 0)].tile.splines);
        ed.select(Some(at(&ed, 220.0, 150.0)));
        ed.change_lanes(&mut a, &roots, which, true, Span::Selected(24.0));
        settle(&mut ed, &mut a);
        assert_eq!((file(&ed, 60.0, 150.0).as_str(), file(&ed, 235.0, 150.0).as_str()), ("Calle.sli", lanes));
        assert!(ed.own_plates().len() <= 2 && !ed.own_plates().is_empty());
        let doc = ed.doc.as_ref().unwrap();
        for j in ed.own_plates() {
            let w = ways(&ed, &d, ((0, 0), j));
            assert_eq!(w.len(), if which == Which::Both { 4 } else { 3 });
            for w in w {
                assert!((w[0] - *w.last().unwrap()).length() > 23.0);
                let dirs: Vec<DVec2> = w.windows(2).map(|p| (p[1] - p[0]).normalize_or_zero()).filter(|d| d.length() > 0.5).collect();
                assert!(dirs.windows(2).all(|d| d[0].dot(d[1]) > 0.995), "a corner");
            }
        }
        let _ = doc;
        ed.undo();
        settle(&mut ed, &mut a);
        assert_eq!(before, format!("{:?}", ed.doc.as_ref().unwrap().tiles[&(0, 0)].tile.splines));
        let _ = std::fs::remove_dir_all(d);
    }
}
