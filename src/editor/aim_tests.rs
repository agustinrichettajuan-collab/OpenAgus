//! A road drawn from or into a junction goes to the place clicked, not to its middle.

use super::line236_tests::{begin, draw};
use super::median_tests::{settle, ways, T, X};
use super::*;

pub(super) fn net(tag: &str, streets: &[(bool, [(f64, f64); 2])]) -> (Editor, Assets, std::path::PathBuf) {
    let (mut ed, mut a, d) = begin(tag);
    for (_, p) in streets {
        draw(&mut ed, &mut a, &p.map(|p| DVec2::new(p.0, p.1)));
    }
    settle(&mut ed, &mut a);
    ed.snap_angle = false;
    ready(&mut ed, &mut a);
    (ed, a, d)
}

/// The junctions' models read (a click is on them only then).
pub(super) fn ready(ed: &mut Editor, a: &mut Assets) {
    for _ in 0..500 {
        settle(ed, a);
        let files: Vec<String> = ed.doc.as_ref().unwrap().tiles.values().flat_map(|t| t.tile.objects.iter().filter(|o| is_own_junction(&o.file)).map(|o| o.file.clone())).collect();
        if files.iter().all(|f| a.object(f).is_some()) {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
}

pub(super) fn click(ed: &mut Editor, a: &mut Assets, p: (f64, f64)) {
    ed.cursor = Some(DVec3::new(p.0, p.1, 0.0));
    ed.plan_road(a);
    ed.road_click(a, &Library::default());
    ed.tick(a, 0.0, false);
}

fn road(ed: &mut Editor, a: &mut Assets, from: (f64, f64), to: (f64, f64)) {
    click(ed, a, from);
    click(ed, a, to);
    ed.right_click();
    ready(ed, a);
}

/// The map as it is, to draw it: `O` a junction with its model, `W` the cars' ways, `S` strips.
pub(super) fn dump(ed: &Editor, d: &std::path::Path, out: &str, name: &str) {
    let doc = ed.doc.as_ref().unwrap();
    let mut s = String::new();
    for (k, t) in &doc.tiles {
        for o in t.tile.objects.iter().filter(|o| o.file.contains("openMapper")) {
            let f = omsi_cfg::resolve_path(&d.join("content"), &o.file);
            let model = f.with_file_name("model").join(f.file_name().unwrap()).with_extension("x");
            let x = format!("{out}/{name}_{}.x", o.id);
            if std::fs::copy(model, &x).is_err() { continue; }
            let at = tile_origin(*k);
            s += &format!("O {} {} {} {x}\n", at.x + o.pos[0], at.y + o.pos[1], o.rot[0]);
            for w in ways(ed, d, (*k, o.id)) {
                s += &format!("W {}\n", w.iter().map(|p| format!("{:.3},{:.3}", p.x, p.y)).collect::<Vec<_>>().join(" "));
            }
        }
        for sp in t.tile.splines.iter().filter(|s| !s.deleted) {
            let Ok(b) = std::fs::read(omsi_cfg::resolve_path(&d.join("content"), &sp.file)).or_else(|_| std::fs::read(omsi_cfg::resolve_path(&d.join("omsi"), &sp.file))) else { continue };
            let t = crate::sli::Sli::from_bytes(&b);
            let c = omsi_geometry::SplineCurve::from_map(sp, tile_origin(*k));
            for p in &t.profiles {
                let (l, r) = (p.pts.first().unwrap().x, p.pts.last().unwrap().x);
                if (r - l).abs() > 0.05 {
                    let q = |s: f64, x: f64| { let v = c.point_at(s).truncate() + roads::right(c.heading_at(s)) * x; format!("{:.3},{:.3}", v.x, v.y) };
                    let n = (sp.length / 4.0).ceil().max(1.0) as usize;
                    for i in 0..n {
                        let (a, b) = (sp.length * i as f64 / n as f64, sp.length * (i + 1) as f64 / n as f64);
                        s += &format!("S {} {} {} {} {}\n", t.textures[p.tex].name(), q(a, l), q(a, r), q(b, r), q(b, l));
                    }
                }
            }
        }
    }
    std::fs::write(format!("{out}/{name}.txt"), s).unwrap();
}

const AIMS: &[(&str, (f64, f64), (f64, f64))] = &[
    ("diag4", (220., 230.), (154., 151.)), ("diag8", (220., 230.), (158., 151.)), ("diag12", (220., 230.), (162., 151.)),
    ("up6", (157., 45.), (157., 148.)), ("corner", (220., 230.), (155., 156.)), ("start", (158., 149.), (230., 60.)),
];

/// `AIM_OUT=dir`: roads run into a junction beside its middle, to look at.
#[test]
fn aims_to_look_at() {
    let Ok(out) = std::env::var("AIM_OUT") else { return };
    for (n, s) in [("x", X), ("t", T)] {
        for (name, from, to) in AIMS {
            let (mut ed, mut a, d) = net(&format!("aim{n}{name}"), s);
            road(&mut ed, &mut a, *from, *to);
            println!("SHOW {n} {name}: {} plates", ed.own_plates().len());
            dump(&ed, &d, &out, &format!("{n}_{name}"));
            let _ = std::fs::remove_dir_all(d);
        }
    }
}

/// Aimed beside the middle, the road goes there and every way through the junction is smooth
/// and leads from a road to a road; aimed at the middle, it goes to the middle.
#[test]
fn a_road_joins_a_junction_where_it_is_aimed() {
    for (n, s) in [("x", X), ("t", T)] {
        for (name, from, to) in AIMS {
            if n == "x" && *name == "up6" {
                continue;
            }
            let (mut ed, mut a, d) = net(&format!("aims{n}{name}"), s);
            let before = ed.own_plates().len();
            road(&mut ed, &mut a, *from, *to);
            assert_eq!((before, ed.own_plates().len()), (1, 1), "{n} {name}");
            // (the new road's line passes by the place aimed at)
            let doc = ed.doc.as_ref().unwrap();
            let far = if *name == "start" { *to } else { *from };
            let aim = if *name == "start" { *from } else { *to };
            let (k, id, _) = crate::switches::spline_at(doc, DVec2::new(far.0, far.1).lerp(DVec2::new(aim.0, aim.1), 0.3), 4.0).unwrap();
            let c = omsi_geometry::SplineCurve::from_map(doc.spline(k, id).unwrap(), tile_origin(k));
            let (p, h) = (c.point_at(0.0).truncate(), roads::dir(c.heading_at(0.0)));
            let off = (DVec2::new(aim.0, aim.1) - p).perp_dot(h).abs();
            assert!(off < 4.5, "{n} {name}: {off:.1} m beside the place aimed at");
            assert!((DVec2::new(150.0, 150.0) - p).perp_dot(h).abs() > 1.4, "{n} {name}: run to the middle");
            let j = *ed.own_plates().iter().next().unwrap();
            let k = *doc.tiles.iter().find(|(_, t)| t.tile.objects.iter().any(|o| o.id == j)).unwrap().0;
            for w in ways(&ed, &d, (k, j)) {
                let dirs: Vec<DVec2> = w.windows(2).map(|p| p[1] - p[0]).filter(|d| d.length() > 0.02).map(|d| d.normalize()).collect();
                assert!(dirs.windows(2).all(|d| d[0].dot(d[1]) > 0.95), "{n} {name}: a corner in {:?} -> {:?}", w[0], w.last());
            }
            ed.undo();
            settle(&mut ed, &mut a);
            assert_eq!(ed.own_plates().len(), 1, "{n} {name}: undone");
            let _ = std::fs::remove_dir_all(d);
        }
    }
    let (mut ed, mut a, d) = net("aimmid", X);
    road(&mut ed, &mut a, (230.0, 230.0), (151.0, 151.5));
    let j = *ed.own_plates().iter().next().unwrap();
    let o = ed.doc.as_ref().unwrap().tiles.values().find_map(|t| t.tile.objects.iter().find(|o| o.id == j)).unwrap();
    assert!((DVec2::new(o.pos[0], o.pos[1]) - DVec2::new(150.0, 150.0)).length() < 0.1);
    let _ = std::fs::remove_dir_all(d);
}
