//! Roads over the ground, drawn and lifted as the tools do it.

use super::aim_tests::{click, net, ready};
use super::median_tests::settle;
use super::*;
use crate::bridge::{self, Style};

fn supports(ed: &Editor, what: &str) -> Vec<DVec3> {
    let mut v: Vec<DVec3> = ed.doc.as_ref().unwrap().tiles.iter().flat_map(|(k, t)| t.tile.objects.iter().filter(|o| o.file.contains(what)).map(move |o| tile_origin(*k).extend(0.0) + DVec3::from(o.pos))).collect();
    v.sort_by(|a, b| a.x.total_cmp(&b.x));
    v
}

/// The road's pieces along y = `y` from west to east: (from, to, height at both, has a deck).
fn along(ed: &Editor, d: &std::path::Path, y: f64) -> Vec<(f64, f64, f64, f64, bool)> {
    let doc = ed.doc.as_ref().unwrap();
    let mut v: Vec<(f64, f64, f64, f64, bool)> = doc.tiles.iter().flat_map(|(k, t)| t.tile.splines.iter().filter(|s| !s.deleted).map(move |s| (*k, s))).filter_map(|(k, s)| {
        let c = omsi_geometry::SplineCurve::from_map(s, tile_origin(k));
        let (a, b) = (c.point_at(0.0), c.end_point());
        ((a.y - y).abs() < 0.1 && (b.y - y).abs() < 0.1).then(|| (a.x, b.x, a.z, b.z, bridge::info(&d.join("content"), &s.file).is_some()))
    }).collect();
    v.sort_by(|a, b| a.0.total_cmp(&b.0));
    v
}

/// Up over a street and down again: no junction with it, a deck where the road is high, piers
/// beside the street, an abutment at each end, earth under the ramps; and all of it undone.
fn over_a_street(tag: &str, style: Style) -> (Editor, Assets, std::path::PathBuf) {
    // (a street from south to north, met in the middle)
    let (mut ed, mut a, d) = net(tag, &[(true, [(300., 40.), (300., 260.)])]);
    ed.bridges.style = style;
    ed.keep_drawing = true;
    ed.bridges.raise = 0.0;
    click(&mut ed, &mut a, (60., 150.));
    ed.raise_road(3.0);
    assert_eq!(ed.bridges.raise, 7.5);
    click(&mut ed, &mut a, (240., 150.));
    let f = { ed.cursor = Some(DVec3::new(360., 150., 0.)); ed.plan_road(&mut a); ed.raise_facts.unwrap() };
    assert!((f.height - 7.5).abs() < 0.01 && (f.clear.unwrap() - (7.5 - style.depth())).abs() < 0.8, "{f:?}");
    click(&mut ed, &mut a, (360., 150.));
    ed.raise_road(-3.0);
    click(&mut ed, &mut a, (540., 150.));
    ed.right_click();
    settle(&mut ed, &mut a);
    ready(&mut ed, &mut a);
    (ed, a, d)
}

#[test]
fn a_road_goes_over_another_on_a_bridge() {
    for style in Style::ALL {
        let (mut ed, mut a, d) = over_a_street(&format!("bridge{style:?}"), style);
        assert!(ed.own_plates().is_empty(), "no junction with the street under it");
        let v = along(&ed, &d, 150.0);
        assert!((v[0].0 - 60.0).abs() < 0.1 && (v.last().unwrap().1 - 540.0).abs() < 0.1);
        for w in v.windows(2) {
            assert!((w[0].1 - w[1].0).abs() < 0.01 && (w[0].3 - w[1].2).abs() < 0.01, "{w:?}");
        }
        // (one deck, from 3 m up to 3 m down)
        let deck: Vec<&(f64, f64, f64, f64, bool)> = v.iter().filter(|p| p.4).collect();
        let (from, to) = (deck[0].0, deck.last().unwrap().1);
        assert!(v.iter().filter(|p| p.0 > from - 0.1 && p.1 < to + 0.1).all(|p| p.4) && from > 90.0 && to < 510.0 && (deck[0].2 - 3.0).abs() < 0.6, "{v:?}");
        let (ends, piers) = (supports(&ed, "abutment"), supports(&ed, "pier"));
        assert_eq!(ends.len(), 2, "{ends:?}");
        assert!((ends[0].x - from).abs() < 0.1 && (ends[1].x - to).abs() < 0.1);
        assert!(piers.len() >= 8, "{piers:?}");
        assert!(piers.iter().all(|p| (p.x - 300.0).abs() > 4.0), "on the street: {piers:?}");
        assert!(piers.windows(2).all(|w| w[1].x - w[0].x < 40.0));
        // the ground: under the ramps up to the road, by the street as it was
        let doc = ed.doc.as_ref().unwrap();
        let g = |x: f64, y: f64| doc.ground(DVec2::new(x, y));
        assert!(g(300.0, 150.0).abs() < 0.13 && g(300.0, 120.0).abs() < 0.13 && g(200.0, 150.0).abs() < 0.01);
        assert!(g(from - 10.0, 150.0) > 1.0, "{}", g(from - 10.0, 150.0));
        // moved, its piers go with it
        let street = ed.road_at(DVec2::new(300.0, 100.0)).unwrap();
        ed.doc.as_mut().unwrap().delete_spline(street.0, street.1);
        ed.stand_all();
        settle(&mut ed, &mut a);
        assert!(supports(&ed, "pier").iter().any(|p| (p.x - 300.0).abs() < 14.0));
        for _ in 0..12 { ed.undo(); settle(&mut ed, &mut a); }
        assert!(supports(&ed, "Bridges").is_empty());
        assert!(ed.doc.as_ref().unwrap().ground(DVec2::new(from - 10.0, 150.0)).abs() < 0.01);
        let _ = std::fs::remove_dir_all(d);
    }
}

/// A road that is there already lifted in its middle, and laid down again.
#[test]
fn a_stretch_of_a_road_is_lifted_and_laid_down() {
    let (mut ed, mut a, d) = net("lift", &[(true, [(40., 150.), (560., 150.)])]);
    let at = |ed: &Editor, x: f64| { let (k, id, _) = ed.road_at(DVec2::new(x, 150.0)).unwrap(); Sel::Spline(k, id) };
    ed.select(Some(at(&ed, 300.0)));
    assert!(ed.lift_road(&mut a, 6.0, 6.0));
    settle(&mut ed, &mut a);
    let v = along(&ed, &d, 150.0);
    assert!(v.windows(2).all(|w| (w[0].3 - w[1].2).abs() < 0.01) && v[0].2.abs() < 0.3 && v.last().unwrap().3.abs() < 0.3, "{v:?}");
    assert!(v.iter().any(|p| p.4 && (p.2 - 6.0).abs() < 0.3));
    assert_eq!(supports(&ed, "abutment").len(), 2);
    // no steeper than asked
    let doc = ed.doc.as_ref().unwrap();
    let steep = doc.tiles.iter().flat_map(|(k, t)| t.tile.splines.iter().map(move |s| omsi_geometry::SplineCurve::from_map(s, tile_origin(*k)))).flat_map(|c| (0..=20).map(move |i| c.slope_at(c.length * i as f64 / 20.0).abs())).fold(0.0, f64::max);
    assert!((0.03..0.065).contains(&steep), "{steep}");
    ed.select(Some(at(&ed, 300.0)));
    assert!(ed.lift_road(&mut a, 0.0, 6.0));
    settle(&mut ed, &mut a);
    let v = along(&ed, &d, 150.0);
    assert!((v.iter().find(|p| p.0 < 300.0 && p.1 > 300.0).unwrap().2).abs() < 0.3, "{v:?}");
    // (too near its end for so long a ramp)
    ed.select(Some(at(&ed, 80.0)));
    ed.lift_road(&mut a, 12.0, 4.0);
    let _ = std::fs::remove_dir_all(d);
}

/// `BRIDGE_OUT=dir`: a bridge of each kind, to look at.
#[test]
fn bridges_to_look_at() {
    let Ok(out) = std::env::var("BRIDGE_OUT") else { return };
    for style in Style::ALL {
        let (ed, _a, d) = over_a_street(&format!("bridgelook{style:?}"), style);
        dump3(&ed, &d, &out, &format!("{style:?}"));
        let _ = std::fs::remove_dir_all(d);
    }
}

/// Everything as triangles with their pictures: `T texture x y z u v (three times)`.
pub(super) fn dump3(ed: &Editor, d: &std::path::Path, out: &str, name: &str) {
    let doc = ed.doc.as_ref().unwrap();
    let mut s = String::new();
    let pic = |dir: &std::path::Path, n: &str| dir.join("texture").join(n).display().to_string();
    for (k, t) in &doc.tiles {
        let org = tile_origin(*k);
        for sp in t.tile.splines.iter().filter(|s| !s.deleted) {
            let f = omsi_cfg::resolve_path(&d.join("content"), &sp.file);
            let f = if f.is_file() { f } else { omsi_cfg::resolve_path(&d.join("omsi"), &sp.file) };
            let Ok(b) = std::fs::read(&f) else { continue };
            let sli = crate::sli::Sli::from_bytes(&b);
            let c = omsi_geometry::SplineCurve::from_map(sp, org);
            let n = (sp.length / 4.0).ceil().max(1.0) as usize;
            for p in &sli.profiles {
                let tex = pic(f.parent().unwrap(), sli.textures[p.tex].name());
                for w in p.pts.windows(2) {
                    for i in 0..n {
                        let (a, b) = (sp.length * i as f64 / n as f64, sp.length * (i + 1) as f64 / n as f64);
                        let q = |s: f64, x: &crate::sli::Pnt| { let p = c.point_at(s); let r = roads::right(c.heading_at(s)); format!("{:.3} {:.3} {:.3} {:.3} {:.3}", p.x + r.x * x.x, p.y + r.y * x.x, p.z + x.h, x.u, x.v * s) };
                        let (p0, p1, p2, p3) = (q(a, &w[0]), q(a, &w[1]), q(b, &w[1]), q(b, &w[0]));
                        s += &format!("T {tex} {p0} {p1} {p2}\nT {tex} {p0} {p2} {p3}\n");
                    }
                }
            }
        }
        for o in t.tile.objects.iter().filter(|o| o.file.contains("Bridges") || o.file.contains("LevelCrossings") || o.file.contains("\\Stops\\") || o.file.contains("\\Poles\\") || o.file.contains("\\Busway\\") || o.file.contains("\\Signals\\")) {
            let roots = crate::install::Roots { omsi: d.join("omsi"), content: d.join("content") };
            let src = crate::editable::load(&roots, &o.file).unwrap();
            let f = omsi_cfg::resolve_path(&d.join("content"), &o.file);
            let m = object_matrix(DVec3::ZERO, o.rot);
            for (mesh, face) in src.model.parts.iter().flat_map(|p| p.mesh.faces.iter().map(move |f| (&p.mesh, f))) {
                let mat = &src.model.materials[face.material as usize];
                let own = pic(f.parent().unwrap(), mat.texture.as_deref().unwrap());
                let writing = src.writings.iter().find(|w| Some(&w.picture) == mat.texture.as_ref());
                // (a tinted picture, a name written: drawn as the game shows them)
                let tex = if mat.color[..3] == [1.0; 3] && writing.is_none() { own } else {
                    let label = writing.map(|w| o.extra[w.label].clone()).unwrap_or_default();
                    let to = std::path::Path::new(out).join(format!("tint_{}_{}.png", mat.color[..3].iter().map(|c| ((c * 255.0) as u8).to_string()).collect::<Vec<_>>().join("_"), crate::editable::safe_name(&label)));
                    if !to.is_file() {
                        let _ = std::fs::create_dir_all(out);
                        let img = match writing {
                            Some(w) => {
                                let tt = omsi_model::TextTexture { variable: w.label.to_string(), font: w.font.clone(), width: w.size[0] as i32, height: w.size[1] as i32, full_color: false, color: w.color.map(|c| c as f32), orientation: 0, grid: 1 };
                                let c = d.join("content");
                                let i = crate::texts::draw(&crate::texts::path(&tt, &label), &c, &c).unwrap();
                                image::RgbaImage::from_raw(i.width as u32, i.height as u32, i.rgba.to_vec()).unwrap()
                            }
                            None => image::open(&own).unwrap().to_rgba8(),
                        };
                        let c = if writing.is_some() { [1.0; 4] } else { mat.color };
                        image::RgbaImage::from_fn(img.width(), img.height(), |x, y| { let p = img.get_pixel(x, y).0; image::Rgba([0, 1, 2, 3].map(|i| if i == 3 { p[3] } else { (p[i] as f32 * c[i]) as u8 })) }).save(&to).unwrap();
                    }
                    to.display().to_string()
                };
                let q = |i: usize| { let p = m.transform_point3(mesh.positions[face.verts[i] as usize]).as_dvec3() + org.extend(0.0) + DVec3::from(o.pos); format!("{:.3} {:.3} {:.3} {:.3} {:.3}", p.x, p.y, p.z, face.uvs[i].x, face.uvs[i].y) };
                for i in 1..face.verts.len() - 1 {
                    s += &format!("T {tex} {} {} {}\n", q(0), q(i), q(i + 1));
                }
            }
        }
    }
    // (the junctions' models beside it, with their pictures: put in by the script that draws)
    let mut plates = String::new();
    for (k, t) in &doc.tiles {
        for o in t.tile.objects.iter().filter(|o| is_own_junction(&o.file)) {
            let f = omsi_cfg::resolve_path(&d.join("content"), &o.file);
            let to = std::path::Path::new(out).join(format!("plate_{name}_{}", o.id));
            let _ = std::fs::create_dir_all(&to);
            let _ = std::fs::copy(f.with_file_name("model").join(f.file_name().unwrap()).with_extension("x"), to.join("plate.x"));
            for e in std::fs::read_dir(f.with_file_name("texture")).into_iter().flatten().flatten() {
                let _ = std::fs::copy(e.path(), to.join(e.file_name()));
            }
            let at = tile_origin(*k);
            plates += &format!("{} {} {} {} {}\n", to.display(), at.x + o.pos[0], at.y + o.pos[1], o.pos[2], o.rot[0]);
        }
    }
    let _ = std::fs::create_dir_all(out);
    std::fs::write(format!("{out}/{name}.plates"), plates).unwrap();
    // the ground, open where a road cuts it
    let holes: Vec<Vec<DVec2>> = doc.tiles.iter().flat_map(|(k, t)| t.tile.splines.iter().filter(|s| !s.deleted && s.terrain_align_flag).map(move |s| (*k, s))).flat_map(|(k, s)| {
        let def = omsi_scenery::Spline::load(&omsi_cfg::resolve_path(&d.join("content"), &s.file)).unwrap();
        omsi_geometry::spline_hole_outlines(&def, &omsi_geometry::SplineCurve::from_map(s, tile_origin(k)), s.mirror, 1)
    }).collect();
    let inside = |p: DVec2| holes.iter().any(|h| { let mut c = false; for i in 0..h.len() { let (a, b) = (h[i], h[(i + 1) % h.len()]); if (a.y > p.y) != (b.y > p.y) && p.x < (b.x - a.x) * (p.y - a.y) / (b.y - a.y) + a.x { c = !c } } c });
    for x in 0..120 {
        for y in 20..40 {
            let mid = DVec2::new(x as f64 * 5.0 + 2.5, y as f64 * 5.0 + 2.5);
            if holes.iter().flatten().any(|q| (*q - mid).length() < 60.0) && (mid.y - 150.0).abs() < 20.0 {
                for i in 0..20 { for j in 0..20 {
                    let g = |a: i32, b: i32| { let p = DVec2::new(x as f64 * 5.0 + (i + a) as f64 * 0.25, y as f64 * 5.0 + (j + b) as f64 * 0.25); format!("{:.3} {:.3} {:.3} {:.3} {:.3}", p.x, p.y, doc.ground(p), p.x / 5.0, p.y / 5.0) };
                    if !inside(DVec2::new(x as f64 * 5.0 + i as f64 * 0.25 + 0.125, y as f64 * 5.0 + j as f64 * 0.25 + 0.125)) { s += &format!("T ground {} {} {}\nT ground {} {} {}\n", g(0, 0), g(1, 0), g(1, 1), g(0, 0), g(1, 1), g(0, 1)); }
                } }
                continue;
            }
            let g = |i: i32, j: i32| { let p = DVec2::new((x + i) as f64 * 5.0, (y + j) as f64 * 5.0); format!("{:.3} {:.3} {:.3} {:.3} {:.3}", p.x, p.y, doc.ground(p), p.x / 5.0, p.y / 5.0) };
            s += &format!("T ground {} {} {}\nT ground {} {} {}\n", g(0, 0), g(1, 0), g(1, 1), g(0, 0), g(1, 1), g(0, 1));
        }
    }
    let _ = std::fs::create_dir_all(out);
    let tex = std::path::Path::new(out).join(format!("tex_{name}"));
    let _ = std::fs::create_dir_all(&tex);
    // (its pictures kept: the folder of the test goes)
    let names: std::collections::HashSet<String> = s.lines().map(|l| l.split(' ').nth(1).unwrap().to_string()).collect();
    for n in names {
        if n != "ground" {
            let to = tex.join(std::path::Path::new(&n).file_name().unwrap());
            let _ = std::fs::copy(&n, &to);
            s = s.replace(&format!("T {n} "), &format!("T {} ", to.display()));
        }
    }
    std::fs::write(format!("{out}/{name}.tris"), s).unwrap();
}

/// Two roads in the air at one height make a junction up there, the ground left where it is;
/// a street drawn under a bridge afterwards has the piers step aside, in the same step.
#[test]
fn a_junction_in_the_air_and_a_street_put_under_a_bridge() {
    let (mut ed, mut a, d) = net("bridgecross", &[]);
    ed.raise_road(3.0);
    for (p, q) in [((60., 150.), (460., 150.)), ((150., 60.), (150., 240.))] {
        click(&mut ed, &mut a, p);
        click(&mut ed, &mut a, q);
        ed.right_click();
        settle(&mut ed, &mut a);
        ready(&mut ed, &mut a);
    }
    assert_eq!(ed.own_plates().len(), 1);
    let doc = ed.doc.as_ref().unwrap();
    let plate = doc.tiles.values().flat_map(|t| &t.tile.objects).find(|o| is_own_junction(&o.file)).unwrap();
    assert!((plate.pos[2] - 7.5).abs() < 0.2, "{}", plate.pos[2]);
    if let Ok(out) = std::env::var("BRIDGE_OUT") {
        dump3(&ed, &d, &out, "cross");
        super::aim_tests::dump(&ed, &d, &out, "cross");
    }
    assert!(doc.ground(DVec2::new(150.0, 150.0)).abs() < 0.01);
    assert!(along(&ed, &d, 150.0).iter().all(|p| p.4));
    // (a parapet round each of its corners, and closed from below)
    let f = omsi_cfg::resolve_path(&d.join("content"), &plate.file);
    let x = std::fs::read_to_string(f.with_file_name("model").join(f.file_name().unwrap()).with_extension("x")).unwrap();
    let body = x[x.find("Mesh {").unwrap() + 6..].trim_start();
    let mut l = body.lines();
    let n: usize = l.next().unwrap().trim().trim_end_matches(';').parse().unwrap();
    let mut quarters = [0; 4];
    let mut under = 0;
    for l in l.take(n) {
        let v: Vec<f64> = l.trim().trim_end_matches([',', ';']).split(';').filter_map(|v| v.trim().parse().ok()).collect();
        if v[1] > 0.8 { quarters[usize::from(v[0] > 0.0) + 2 * usize::from(v[2] > 0.0)] += 1 }
        if v[1] < -0.3 && v[0].hypot(v[2]) < 1.0 { under += 1 }
    }
    assert!(quarters.iter().all(|q| *q > 10) && under > 0, "{quarters:?} {under}");
    let before = supports(&ed, "pier");
    let hit = before.iter().filter(|p| (p.y - 150.0).abs() < 1.0 && p.x > 200.0).min_by(|p, q| (p.x - 330.0).abs().total_cmp(&(q.x - 330.0).abs())).unwrap().x;
    ed.raise_road(-3.0);
    assert_eq!(ed.bridges.raise, 0.0);
    click(&mut ed, &mut a, (hit, 100.));
    click(&mut ed, &mut a, (hit, 200.));
    ed.right_click();
    settle(&mut ed, &mut a);
    ready(&mut ed, &mut a);
    assert_eq!(ed.own_plates().len(), 1, "it passes under");
    let after = supports(&ed, "pier");
    assert!(after.iter().filter(|p| (p.y - 150.0).abs() < 1.0).all(|p| (p.x - hit).abs() > 4.0), "{hit} {after:?}");
    ed.undo();
    settle(&mut ed, &mut a);
    assert_eq!(supports(&ed, "pier"), before);
    let _ = std::fs::remove_dir_all(d);
}

/// Down under a street and up again, `deep` metres.
pub(super) fn under_a_street(tag: &str, deep: f64) -> (Editor, Assets, std::path::PathBuf) {
    let (mut ed, mut a, d) = net(tag, &[(true, [(300., 40.), (300., 260.)])]);
    ed.keep_drawing = true;
    click(&mut ed, &mut a, (60., 150.));
    ed.bridges.raise = -deep;
    click(&mut ed, &mut a, (240., 150.));
    ed.cursor = Some(DVec3::new(360., 150., 0.));
    ed.plan_road(&mut a);
    let f = ed.raise_facts.unwrap();
    assert!((f.height + deep).abs() < 0.01 && (f.clear.unwrap() - (deep - bridge::SLAB)).abs() < 0.8, "{f:?}");
    click(&mut ed, &mut a, (360., 150.));
    ed.bridges.raise = 0.0;
    click(&mut ed, &mut a, (540., 150.));
    ed.right_click();
    settle(&mut ed, &mut a);
    ready(&mut ed, &mut a);
    settle(&mut ed, &mut a);
    (ed, a, d)
}

/// The view under the ground: cut over the road below the street, whose ends come up; the
/// pointer goes through the street and the slab to that road, and the place it points at is
/// over the road's own, however slanted the ray.
#[test]
fn seen_under_the_ground_the_pointer_reaches_the_tunnel() {
    let (mut ed, mut a, d) = under_a_street("undersee", 6.0);
    ed.set_tool(crate::editor::Tool::Select);
    let eye = DVec3::new(302.0, 110.0, 40.0);
    let to = DVec3::new(302.0, 150.0, -6.0);
    let ray = (to - eye).normalize();
    let height = |ed: &Editor, s: Option<Sel>| match s { Some(Sel::Spline(k, id)) => { let s = ed.doc.as_ref().unwrap().spline(k, id).unwrap(); omsi_geometry::SplineCurve::from_map(s, tile_origin(k)).point_at(s.length * 0.5).z } _ => f64::MAX };
    let above = ed.ground_hit(eye, ray);
    let s = ed.pick(&mut a, eye, ray, above);
    assert!(height(&ed, s) > -1.0, "{s:?}");
    ed.see_under(true);
    ed.aim_under(DVec2::new(300., 150.));
    let cut = ed.under_cut().unwrap();
    assert!((cut + 6.0 - 3.2).abs() < 0.5, "{cut}");
    let g = ed.ground_hit(eye, ray).unwrap();
    assert!((g.truncate() - to.truncate()).length() < 0.6 && g.z.abs() < 0.3, "{g:?}");
    let s = ed.pick(&mut a, eye, ray, Some(g));
    assert!(height(&ed, s) < -3.0, "{s:?} {}", height(&ed, s));
    // drawing deeper: it goes there; a depth typed: cut there
    ed.set_tool(crate::editor::Tool::Roads);
    ed.bridges.raise = -10.0;
    ed.see_under(true);
    ed.aim_under(DVec2::new(300., 150.));
    assert!((ed.under_cut().unwrap() + 6.8).abs() < 0.3);
    ed.under.depth = Some(2.0);
    ed.see_under(true);
    ed.aim_under(DVec2::new(300., 150.));
    assert!((ed.under_cut().unwrap() + 2.0).abs() < 0.3);
    ed.see_under(false);
    assert!(ed.under_cut().is_none() && ed.under_reach() == 0.0);
    let _ = std::fs::remove_dir_all(d);
}

fn styles(ed: &Editor, d: &std::path::Path, file: &str) -> Vec<(DVec3, DVec3, Option<Style>, bool)> {
    let doc = ed.doc.as_ref().unwrap();
    doc.tiles.iter().flat_map(|(k, t)| t.tile.splines.iter().filter(|s| !s.deleted && s.file.contains(file)).map(move |s| (*k, s))).map(|(k, s)| { let c = omsi_geometry::SplineCurve::from_map(s, tile_origin(k)); (c.point_at(0.0), c.end_point(), bridge::info(&d.join("content"), &s.file).map(|i| i.style), s.terrain_align_flag) }).collect()
}

/// An underpass: walls to the ground on both sides, the street on a slab over it, the ground
/// open where the road lies low and nowhere else; moved ground and all undone.
#[test]
fn a_road_goes_under_a_street() {
    let (mut ed, mut a, d) = under_a_street("under", 6.0);
    assert!(ed.own_plates().is_empty());
    let v: Vec<_> = styles(&ed, &d, "").into_iter().filter(|p| (p.0.y - 150.0).abs() < 0.1 && (p.1.y - 150.0).abs() < 0.1).collect();
    assert!(v.iter().any(|p| p.2 == Some(Style::Trench)) && !v.iter().any(|p| p.2 == Some(Style::Tunnel)));
    assert!(v.iter().all(|p| p.3 == (p.2 == Some(Style::Trench))), "the hole goes with the cutting");
    assert!(v.iter().filter(|p| p.2.is_none()).all(|p| p.0.z > -0.6 && p.1.z > -0.6), "{v:?}");
    // the street: whole, with a slab over the cutting
    let mut st: Vec<_> = styles(&ed, &d, "").into_iter().filter(|p| (p.0.x - 300.0).abs() < 0.1 && (p.1.x - 300.0).abs() < 0.1).map(|p| (p.0.y.min(p.1.y), p.0.y.max(p.1.y), p.2)).collect();
    st.sort_by(|a, b| a.0.total_cmp(&b.0));
    assert!((st[0].0 - 40.0).abs() < 0.1 && (st.last().unwrap().1 - 260.0).abs() < 0.1 && st.windows(2).all(|w| (w[0].1 - w[1].0).abs() < 0.01), "{st:?}");
    let slab: Vec<_> = st.iter().filter(|s| s.2.is_some()).collect();
    assert!(slab.len() == 1 && slab[0].2 == Some(Style::Slab) && slab[0].0 < 144.5 && slab[0].1 > 155.5 && slab[0].1 - slab[0].0 < 20.0, "{st:?}");
    assert!(supports(&ed, "Bridges").is_empty(), "nothing but walls: {:?}", supports(&ed, "Bridges"));
    // the walls: at the ground's height, both sides, low under the street
    let walls = styles(&ed, &d, "om_cutting_wall");
    let low = styles(&ed, &d, "om_cutting_wall_low");
    let cut: f64 = v.iter().filter(|p| p.2.is_some()).map(|p| (p.1 - p.0).truncate().length()).sum();
    let len: f64 = walls.iter().map(|p| (p.1 - p.0).truncate().length()).sum();
    assert!((len - cut * 2.0).abs() < 1.0, "{len} {cut}");
    assert!(walls.iter().all(|p| p.0.z.abs() < 0.6 && (p.0.y - 150.0).abs() > 3.0), "{walls:?}");
    assert!(!low.is_empty() && low.iter().all(|p| (p.0.x - 300.0).abs() < 9.0));
    let n = ed.history.steps().0.len();
    for _ in 0..3 { ed.undo(); settle(&mut ed, &mut a); }
    assert_eq!(n, ed.history.steps().0.len() + 3, "one step a click");
    assert!(styles(&ed, &d, "om_cutting_wall").is_empty());
    let _ = std::fs::remove_dir_all(d);
}

/// Deeper: a tunnel in the middle, a front at both ends of it, lamps; the street untouched.
#[test]
fn a_road_goes_through_a_tunnel() {
    let (mut ed, mut a, d) = under_a_street("tunnel", 9.0);
    assert!(ed.own_plates().is_empty());
    let v: Vec<_> = styles(&ed, &d, "").into_iter().filter(|p| (p.0.y - 150.0).abs() < 0.1 && (p.1.y - 150.0).abs() < 0.1).collect();
    let deep: Vec<_> = v.iter().filter(|p| p.2 == Some(Style::Tunnel)).collect();
    assert!(!deep.is_empty() && deep.iter().all(|p| p.0.z < -5.5 && p.1.z < -5.5 && !p.3), "{v:?}");
    let (x0, x1) = (deep.iter().map(|p| p.0.x.min(p.1.x)).fold(f64::MAX, f64::min), deep.iter().map(|p| p.0.x.max(p.1.x)).fold(f64::MIN, f64::max));
    assert!(x0 < 260.0 && x1 > 340.0);
    let fronts = supports(&ed, "portal");
    assert!(fronts.len() == 2 && (fronts[0].x - x0).abs() < 0.1 && (fronts[1].x - x1).abs() < 0.1, "{fronts:?}");
    assert!((supports(&ed, "tunnel-lamp").len() as f64 - (x1 - x0) / 12.0).abs() < 4.0);
    assert!(styles(&ed, &d, "").iter().filter(|p| (p.0.x - 300.0).abs() < 0.1 && (p.1.x - 300.0).abs() < 0.1).all(|p| p.2.is_none()));
    // moved up to the ground again: nothing of it is left
    let at = ed.road_at(DVec2::new(300.0, 150.0)).unwrap();
    let ids: Vec<Sel> = v.iter().filter_map(|p| ed.road_at(((p.0 + p.1) * 0.5).truncate())).map(|r| Sel::Spline(r.0, r.1)).collect();
    let _ = at;
    ed.set_selection(ids);
    assert!(ed.lift_road(&mut a, 0.0, 6.0));
    settle(&mut ed, &mut a);
    assert!(supports(&ed, "Bridges").is_empty() && styles(&ed, &d, "om_cutting_wall").is_empty());
    assert!(styles(&ed, &d, "").iter().all(|p| p.2.is_none() && !p.3), "{:?}", styles(&ed, &d, ""));
    let _ = std::fs::remove_dir_all(d);
}

/// A bridge bent leaves the ground under it alone.
#[test]
fn the_ground_stays_under_a_bridge_that_is_moved() {
    let (mut ed, mut a, d) = over_a_street("moved", Style::Beams);
    let g = |ed: &Editor| ed.doc.as_ref().unwrap().ground(DVec2::new(330.0, 150.0));
    let before = g(&ed);
    ed.follow_ground = true;
    let (k, id, _) = ed.road_at(DVec2::new(330.0, 150.0)).unwrap();
    ed.known_half.insert(ed.doc.as_ref().unwrap().spline(k, id).unwrap().file.to_lowercase(), 5.0);
    ed.history.begin("x");
    let half = |_: &str| 5.0;
    ed.ground_to(&[(k, id)], &half);
    ed.history.commit();
    assert_eq!(before, g(&ed));
    let _ = (std::fs::remove_dir_all(d), &mut a);
}

/// `BRIDGE_OUT=dir`: under a street, and through a tunnel, to look at.
#[test]
fn tunnels_to_look_at() {
    let Ok(out) = std::env::var("BRIDGE_OUT") else { return };
    for (name, deep) in [("under", 6.0), ("tunnel", 9.0)] {
        let (ed, _a, d) = under_a_street(&format!("look{name}"), deep);
        dump3(&ed, &d, &out, name);
        let _ = std::fs::remove_dir_all(d);
    }
}

/// Under a railway: the track runs on over the cutting on a slab, still a track.
#[test]
fn a_road_goes_under_a_track() {
    let (mut ed, mut a, d) = net("undertrack", &[]);
    let plain = ed.road_type.clone().unwrap();
    // (a track: the plain road's shape with rails for lanes)
    let from = [d.join("content"), d.join("omsi")].iter().map(|r| omsi_cfg::resolve_path(r, &plain)).find(|p| p.is_file()).unwrap();
    let mut s = crate::sli::Sli::from_bytes(&std::fs::read(&from).unwrap());
    for p in &mut s.paths { p.v.kind = 2 }
    let rel = "Splines\\openMapper\\Via.sli";
    std::fs::create_dir_all(d.join("content/Splines/openMapper")).unwrap();
    std::fs::write(omsi_cfg::resolve_path(&d.join("content"), rel), omsi_cfg::encode_text(&s.to_text())).unwrap();
    assert!(a.spline_wait(rel, 5000).unwrap().is_track());
    let doc = ed.doc.as_mut().unwrap();
    let id = doc.new_id();
    doc.tiles.get_mut(&(1, 0)).unwrap().tile.splines.push(MapSpline { file: rel.into(), id, pos: [30.0, 40.0, 0.0], heading: 0.0, length: 220.0, delta_h: Some(0.0), is_h: true, ..Default::default() });
    ed.keep_drawing = true;
    click(&mut ed, &mut a, (90., 150.));
    ed.bridges.raise = -6.0;
    click(&mut ed, &mut a, (270., 150.));
    click(&mut ed, &mut a, (390., 150.));
    ed.right_click();
    settle(&mut ed, &mut a);
    settle(&mut ed, &mut a);
    let mut st: Vec<_> = styles(&ed, &d, "Via").into_iter().map(|p| (p.0.y.min(p.1.y), p.0.y.max(p.1.y), p.2)).collect();
    st.sort_by(|a, b| a.0.total_cmp(&b.0));
    assert!(st.len() == 3 && st[1].2 == Some(Style::Slab) && st[0].2.is_none() && st[2].2.is_none(), "{st:?}");
    let over = ed.doc.as_ref().unwrap().tiles.values().flat_map(|t| &t.tile.splines).find(|s| s.file.contains("Via_bridge")).unwrap().file.clone();
    assert!(a.spline(&over).unwrap().is_track());
    let _ = std::fs::remove_dir_all(d);
}

/// What OpenStreetMap has, laid as its window lays it: the ways (class, level, nodes).
fn from_osm(tag: &str, ways: &[(crate::osm::Class, i8, &[i64])], at: &[(i64, f64, f64)]) -> (Editor, Assets, std::path::PathBuf) {
    let (mut ed, mut a, d) = net(tag, &[]);
    let of = |n: &i64| at.iter().find(|p| p.0 == *n).map(|p| (p.1, p.2)).unwrap();
    let ways: Vec<crate::osm::Way> = ways.iter().map(|(class, level, nodes)| crate::osm::Way { class: *class, oneway: false, level: *level, nodes: nodes.to_vec(), geometry: nodes.iter().map(of).collect() }).collect();
    let roads = crate::osm::roads(&ways, DVec2::new, |_| true);
    let rt = ed.road_type.clone().unwrap();
    ed.build_osm(&mut a, &roads, &[(crate::osm::Class::Street, rt)], None);
    settle(&mut ed, &mut a);
    ready(&mut ed, &mut a);
    settle(&mut ed, &mut a);
    (ed, a, d)
}

fn plates(ed: &Editor) -> Vec<DVec3> {
    ed.doc.as_ref().unwrap().tiles.iter().flat_map(|(k, t)| t.tile.objects.iter().filter(|o| is_own_junction(&o.file)).map(move |o| tile_origin(*k).extend(0.0) + DVec3::from(o.pos))).collect()
}

/// The height of the road along `y` (or `x`) at the other place given.
fn height(ed: &Editor, p: DVec2, east: bool) -> Option<f64> {
    ed.doc.as_ref().unwrap().tiles.iter().flat_map(|(k, t)| t.tile.splines.iter().filter(|s| !s.deleted).map(move |s| omsi_geometry::SplineCurve::from_map(s, tile_origin(*k)))).find_map(|c| {
        let ew = (c.heading_deg.to_radians().sin().abs() > 0.7) == east;
        let n = c.length.ceil() as usize;
        (0..=n).map(|i| c.point_at(c.length * i as f64 / n as f64)).find(|q| ew && (q.truncate() - p).length() < 0.8).map(|q| q.z)
    })
}

use crate::osm::Class::{Rail, Street};

#[test]
fn a_bridge_of_openstreetmap_passes_over_the_street_with_its_ramps() {
    let at = [(1, 10., 150.), (2, 275., 150.), (3, 325., 150.), (4, 400., 150.), (5, 590., 150.), (6, 300., 20.), (7, 300., 280.), (8, 400., 280.)];
    let (mut ed, mut a, d) = from_osm("osmup", &[(Street, 0, &[1, 2]), (Street, 1, &[2, 3]), (Street, 0, &[3, 4, 5]), (Street, 0, &[6, 7]), (Street, 0, &[4, 8])], &at);
    let _ = &mut a;
    let p = plates(&ed);
    assert!(p.len() == 1 && (p[0].truncate() - DVec2::new(400., 150.)).length() < 1.0, "only where the side street joins: {p:?}");
    let up = height(&ed, DVec2::new(300., 150.), true).unwrap();
    let low = height(&ed, DVec2::new(300., 150.), false).unwrap();
    assert!(low.abs() < 0.05 && (6.4..7.2).contains(&up), "{up} over {low}");
    // (the ramp passes the side street, which comes down from it to the ground)
    assert!(p[0].z > 1.5 && p[0].z < 4.0, "{p:?}");
    assert!((height(&ed, DVec2::new(400., 200.), false).unwrap()) < p[0].z && height(&ed, DVec2::new(400., 278.), false).unwrap().abs() < 0.3);
    assert!(height(&ed, DVec2::new(30., 150.), true).unwrap().abs() < 0.1 && height(&ed, DVec2::new(570., 150.), true).unwrap().abs() < 0.1);
    let v = along(&ed, &d, 150.0);
    assert!(v.iter().any(|p| p.4 && p.0 < 276.0 && p.1 > 276.0) && !v[0].4 && !v.last().unwrap().4);
    for w in v.windows(2).filter(|w| (w[0].1 - w[1].0).abs() < 0.1) {
        assert!((w[0].3 - w[1].2).abs() < 0.02, "{w:?}");
    }
    assert_eq!(supports(&ed, "abutment").len(), 2);
    assert!(supports(&ed, "pier").iter().all(|p| (p.x - 300.0).abs() > 4.0));
    let n = ed.doc.as_ref().unwrap().tiles.values().map(|t| t.tile.splines.len()).sum::<usize>();
    ed.undo();
    assert!(n > 0 && ed.doc.as_ref().unwrap().tiles.values().all(|t| t.tile.splines.iter().all(|s| s.deleted)), "one step");
    let _ = std::fs::remove_dir_all(d);
}

/// `BRIDGE_OUT=dir`: the same to look at.
#[test]
fn a_bridge_of_openstreetmap_to_look_at() {
    let Ok(out) = std::env::var("BRIDGE_OUT") else { return };
    let at = [(1, 10., 150.), (2, 275., 150.), (3, 325., 150.), (5, 590., 150.), (6, 300., 20.), (7, 300., 280.)];
    let (ed, _a, d) = from_osm("osmlook", &[(Street, 0, &[1, 2]), (Street, 1, &[2, 3]), (Street, 0, &[3, 5]), (Street, 0, &[6, 7])], &at);
    dump3(&ed, &d, &out, "osm");
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn a_tunnel_of_openstreetmap_runs_under_the_street() {
    let at = [(1, 10., 150.), (2, 288., 150.), (3, 312., 150.), (5, 590., 150.), (6, 300., 20.), (7, 300., 280.)];
    let (ed, _a, d) = from_osm("osmdip", &[(Street, 0, &[1, 2]), (Street, -1, &[2, 3]), (Street, 0, &[3, 5]), (Street, 0, &[6, 7])], &at);
    assert!(plates(&ed).is_empty(), "{:?}", plates(&ed));
    let low = height(&ed, DVec2::new(300., 150.), true).unwrap();
    assert!((-6.6..-5.6).contains(&low) && height(&ed, DVec2::new(300., 150.), false).unwrap().abs() < 0.05, "{low}");
    let st = styles(&ed, &d, "_bridge_cutting");
    assert!(!st.is_empty() && st.iter().all(|s| s.3), "open to the sky: {st:?}");
    assert!(!styles(&ed, &d, "_slab").is_empty(), "the street on a slab");
    let _ = std::fs::remove_dir_all(d);
    // a long one is covered
    let at = [(1, 10., 150.), (2, 220., 150.), (3, 380., 150.), (5, 590., 150.), (6, 300., 20.), (7, 300., 280.)];
    let (ed, _a, d) = from_osm("osmtunnel", &[(Street, 0, &[1, 2]), (Street, -1, &[2, 3]), (Street, 0, &[3, 5]), (Street, 0, &[6, 7])], &at);
    assert!(plates(&ed).is_empty());
    let t = styles(&ed, &d, "_tunnel");
    let (from, to) = t.iter().fold((f64::MAX, f64::MIN), |b, p| (b.0.min(p.0.x.min(p.1.x)), b.1.max(p.0.x.max(p.1.x))));
    assert!((from - 220.0).abs() < 25.0 && (to - 380.0).abs() < 25.0, "{from} {to}");
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn a_level_bridge_and_a_road_under_a_railway_bridge() {
    // over a stream: level, on a bridge, the ground clear of it
    let at = [(1, 10., 150.), (2, 280., 150.), (3, 320., 150.), (5, 590., 150.)];
    let (ed, _a, d) = from_osm("osmlevel", &[(Street, 0, &[1, 2]), (Street, 1, &[2, 3]), (Street, 0, &[3, 5])], &at);
    let v = along(&ed, &d, 150.0);
    let deck: Vec<_> = v.iter().filter(|p| p.4).collect();
    assert!(!deck.is_empty() && (deck[0].0 - 280.0).abs() < 7.0 && (deck.last().unwrap().1 - 320.0).abs() < 7.0, "{v:?}");
    assert!(v.iter().all(|p| p.2.abs() < 0.05 && p.3.abs() < 0.05));
    let doc = ed.doc.as_ref().unwrap();
    let g = [260., 275., 285., 290., 300., 310.].map(|x| doc.ground(DVec2::new(x, 150.)));
    assert!(g[4] < -1.0 && g[0] > -0.3, "{g:?} {deck:?}");
    let _ = std::fs::remove_dir_all(d);
    // a railway on a short bridge: the track stays, the road dips; on a viaduct neither moves
    for (half, dips) in [(12.0, true), (100.0, false)] {
        let at = [(1, 10., 150.), (5, 590., 150.), (6, 300., 10.), (7, 300., 150. - half), (8, 300., 150. + half), (9, 300., 290.)];
        let ways = [(Rail, 0i8, &[6i64, 7][..]), (Rail, 1, &[7, 8]), (Rail, 0, &[8, 9]), (Street, 0, &[1, 5])];
        let (ed, _a, d) = from_osm(&format!("osmrail{dips}"), &ways, &at);
        let z = height(&ed, DVec2::new(300., 150.), true).unwrap();
        assert!(if dips { (-6.6..-5.6).contains(&z) } else { z.abs() < 0.05 }, "{z}");
        let _ = std::fs::remove_dir_all(d);
    }
}

/// Crossings too near each other to be junctions of their own, up in the air: the one they make
/// has its parapets and is closed underneath as well.
#[test]
fn crossings_joined_in_the_air_are_closed_below() {
    let (mut ed, mut a, d) = net("bridgejoined", &[]);
    ed.raise_road(3.0);
    for (p, q) in [((60., 142.), (460., 142.)), ((60., 158.), (460., 158.)), ((200., 60.), (200., 240.))] {
        click(&mut ed, &mut a, p);
        click(&mut ed, &mut a, q);
        ed.right_click();
        settle(&mut ed, &mut a);
        ready(&mut ed, &mut a);
    }
    let doc = ed.doc.as_ref().unwrap();
    let f: Vec<_> = doc.tiles.values().flat_map(|t| &t.tile.objects).filter(|o| is_own_junction(&o.file)).map(|o| omsi_cfg::resolve_path(&d.join("content"), &o.file)).collect();
    let f = f.iter().find(|f| crate::junction::merged::is_merged(f)).expect("joined");
    if let Ok(out) = std::env::var("BRIDGE_OUT") {
        dump3(&ed, &d, &out, "joined");
        super::aim_tests::dump(&ed, &d, &out, "joined");
    }
    assert!(crate::junction::merged::read(f, DVec3::ZERO, 0.0).iter().all(|l| bridge::info(&d.join("content"), &l.file).is_some()));
    let x = std::fs::read_to_string(f.with_file_name("model").join(f.file_name().unwrap()).with_extension("x")).unwrap();
    let body = x[x.find("Mesh {").unwrap() + 6..].trim_start();
    let mut l = body.lines();
    let n: usize = l.next().unwrap().trim().trim_end_matches(';').parse().unwrap();
    let v: Vec<Vec<f64>> = l.take(n).map(|l| l.trim().trim_end_matches([',', ';']).split(';').filter_map(|v| v.trim().parse().ok()).collect()).collect();
    assert!(v.iter().filter(|v| v[1] < -0.3).count() > 30, "its underside");
    assert!(v.iter().filter(|v| v[1] > 0.8).count() > 40, "its parapets");
    let _ = std::fs::remove_dir_all(d);
}

/// The map generator's raised streets stand on bridges, its sunk ones in cuttings and tunnels.
#[test]
fn the_generator_builds_its_bridges_and_tunnels() {
    use openmapper_roadnet as rn;
    for (tag, tags, up) in [("genup", [("bridge", "yes"), ("layer", "1")], true), ("gendown", [("tunnel", "yes"), ("layer", "-1")], false)] {
        let (mut ed, mut a, d) = net(tag, &[]);
        let way = |id: i64, nodes: &[i64], pts: &[(f64, f64)], more: &[(&str, &str)]| rn::Way {
            id,
            nodes: nodes.to_vec(),
            pts: pts.iter().map(|p| DVec2::new(p.0, p.1)).collect(),
            tags: [("highway", "secondary"), ("name", if id < 4 { "Avenida" } else { "Calle" })].iter().chain(more).map(|t| (t.0.to_string(), t.1.to_string())).collect(),
        };
        let input = rn::Input {
            ways: vec![way(1, &[1, 2], &[(5., 150.), (250., 150.)], &[]), way(2, &[2, 3], &[(250., 150.), (350., 150.)], &tags), way(3, &[3, 4], &[(350., 150.), (595., 150.)], &[]), way(4, &[5, 6], &[(300., 20.), (300., 280.)], &[])],
            clip: rn::geom::Bbox { min: DVec2::ZERO, max: DVec2::new(600., 300.) },
            ..Default::default()
        };
        let design = rn::design(&input, &rn::Options { paths: false, props: false });
        let pic = d.join("asph.png");
        let roots = a.roots();
        let looks = DesignLooks { asphalt: pic.clone(), paving: pic.clone(), grass: None, sett: None, gravel: None, concrete: None, path: String::new(), photos: up, own: Vec::new() };
        let rep = ed.build_design(&mut a, &roots, &design, &looks);
        settle(&mut ed, &mut a);
        settle(&mut ed, &mut a);
        assert!(rep.streets >= 2 && ed.own_plates().is_empty(), "{:?}", rep.problems);
        let z = height(&ed, DVec2::new(300., 150.), true).unwrap();
        if up {
            assert!(z > 6.0, "{z}");
            assert!(supports(&ed, "pier").len() > 4 && supports(&ed, "abutment").len() == 2, "{:?}", supports(&ed, "abutment"));
        } else {
            assert!(z < -5.5, "{z}");
            assert!(styles(&ed, &d, "_bridge_tunnel").iter().any(|s| s.2 == Some(Style::Tunnel)) && !styles(&ed, &d, "_bridge_cutting").is_empty());
        }
        ed.undo();
        assert!(supports(&ed, "Bridges").is_empty(), "one step");
        let _ = std::fs::remove_dir_all(d);
    }
}

/// The ground's walls down to the holes in it, as the view draws them (world): what hangs before
/// a road where it runs into a tunnel is among them.
fn soil(ed: &Editor, a: &mut Assets) -> Vec<[DVec3; 3]> {
    let doc = ed.doc.as_ref().unwrap();
    let all: Vec<(TileKey, MapSpline, std::sync::Arc<crate::assets::SplineModel>)> = doc.tiles.iter().flat_map(|(k, t)| t.tile.splines.iter().filter(|s| !s.deleted).map(move |s| (*k, s.clone()))).filter_map(|(k, s)| a.spline_wait(&s.file, 5000).map(|m| (k, s, m))).collect();
    doc.tiles.iter().flat_map(|(k, t)| crate::render::soil_walls(*k, &t.terrain, &all)).collect()
}

/// Nothing hangs before the mouth of a tunnel, whatever the road is like and however it runs.
#[test]
fn a_tunnels_mouth_is_open() {
    // (how high its left footway, its roadway and its right footway lie)
    for (name, turn, shape) in [("plain", 0.0, None), ("slant", 33.0, None), ("low", 33.0, Some([0.0, -0.15, 0.0])), ("uneven", 0.0, Some([0.3, 0.0, 0.1])), ("high", 61.0, Some([0.2, 0.05, 0.4])), ("deepgutter", 0.0, Some([0.0, -0.4, 0.0]))] {
        let (mut ed, mut a, d) = net(&format!("mouth{name}"), &[]);
        if let Some(h) = shape {
            let from = [d.join("content"), d.join("omsi")].iter().map(|r| omsi_cfg::resolve_path(r, ed.road_type.as_deref().unwrap())).find(|p| p.is_file()).unwrap();
            let mut s = crate::sli::Sli::from_bytes(&std::fs::read(&from).unwrap());
            let tex = s.profiles[0].tex;
            let strip = |x0: f64, x1: f64, h: f64| crate::sli::El::new(crate::sli::Profile { tex, pts: vec![crate::sli::Pnt { x: x0, h, u: 0.0, v: 0.2 }, crate::sli::Pnt { x: x1, h, u: 1.0, v: 0.2 }] });
            s.profiles = vec![strip(-6.0, -4.0, h[0]), strip(-4.0, 4.0, h[1]), strip(4.0, 6.0, h[2])];
            let rel = format!("Splines\\openMapper\\Rara_{name}.sli");
            std::fs::create_dir_all(d.join("content/Splines/openMapper")).unwrap();
            std::fs::write(omsi_cfg::resolve_path(&d.join("content"), &rel), omsi_cfg::encode_text(&s.to_text())).unwrap();
            assert!(a.spline_wait(&rel, 5000).is_some());
            ed.road_type = Some(rel);
        }
        let c = DVec2::new(300.0, 300.0);
        let at = |s: f64| { let p = c + DVec2::from_angle(f64::to_radians(turn)) * (s - 300.0); (p.x, p.y) };
        ed.keep_drawing = true;
        click(&mut ed, &mut a, at(60.));
        ed.bridges.raise = -9.0;
        click(&mut ed, &mut a, at(240.));
        click(&mut ed, &mut a, at(360.));
        ed.bridges.raise = 0.0;
        click(&mut ed, &mut a, at(540.));
        ed.right_click();
        settle(&mut ed, &mut a);
        ready(&mut ed, &mut a);
        settle(&mut ed, &mut a);
        let fronts = supports(&ed, "portal");
        assert_eq!(fronts.len(), 2, "{name}");
        let along = DVec2::from_angle(f64::to_radians(turn));
        let w = soil(&ed, &mut a);
        let mut hung = 0.0;
        for t in &w {
            let m = (t[0] + t[1] + t[2]) / 3.0;
            // (across the road, not beside it)
            if ((t[1] - t[0]).cross(t[2] - t[0]).truncate().normalize_or_zero().dot(along)).abs() > 0.7 && (m.truncate() - c).dot(along.perp()).abs() < 5.9 {
                hung += (t[1] - t[0]).cross(t[2] - t[0]).length() * 0.5;
            }
        }
        println!("SHOW {name}: {} soil faces, {hung:.1} m² before the mouths", w.len());
        assert!(w.len() > 100 && hung < 0.5, "{name}: {hung:.1} m² of soil across the road");
        let _ = std::fs::remove_dir_all(d);
    }
}
