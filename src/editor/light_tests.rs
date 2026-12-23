//! The traffic lights of junctions: where they stand, which way they face, how they look.

use super::median_tests::{drawn, only, settle, T, X};
use super::*;
use crate::signal_kit::{Kind, Look, Shell};

/// The heads of the junction: file, place on the map, heading, light.
fn heads(ed: &Editor, id: i64) -> Vec<(String, DVec2, f64, Option<usize>)> {
    let mut v: Vec<_> = ed.doc.as_ref().unwrap().tiles.iter().flat_map(|(k, t)| t.tile.objects.iter().map(move |o| (*k, o))).filter(|(_, o)| o.var_parent == Some(id)).map(|(k, o)| (o.file.rsplit('\\').next().unwrap().to_string(), tile_origin(k) + DVec2::new(o.pos[0], o.pos[1]), o.rot[0], o.extra.first().and_then(|e| e.parse().ok()))).collect();
    v.sort_by(|a, b| (a.0.clone(), a.1.x as i64, a.1.y as i64).cmp(&(b.0.clone(), b.1.x as i64, b.1.y as i64)));
    v
}

fn lit(ed: &mut Editor, a: &mut Assets, change: &dyn Fn(&mut crate::junction::Options)) -> i64 {
    let at = only(ed);
    let mut o = ed.junction_options_of(at.0, at.1);
    o.lights = true;
    change(&mut o);
    ed.set_junction_options(at.1, o);
    settle(ed, a);
    only(ed).1
}

#[test]
fn heads_stand_on_the_right_kerb_and_face_those_coming() {
    for look in [Look::default(), Look::new_ones(), Look { kind: Kind::Post, shell: Shell::Yellow, board: false, far: false }] {
        let (mut ed, mut a, d) = drawn("lights", 2.5, true, X, false);
        let l = look.clone();
        let id = lit(&mut ed, &mut a, &move |o| o.look = l.clone());
        let v: Vec<_> = heads(&ed, id).into_iter().filter(|h| h.3.is_some()).collect();
        assert_eq!(v.len(), 4, "{v:?}");
        for (file, p, h, light) in &v {
            // (a head faces -y, so its heading is the way those it is for go: they come toward
            // the middle, it is on their right, short of it)
            let way = roads::dir(*h);
            let from = *p - DVec2::new(150.0, 150.0);
            assert!(from.dot(way) < -8.0 && from.dot(roads::right(*h)) > 2.0, "{file} at {from} turned {h}");
            assert_eq!(light.unwrap(), if way.x.abs() > 0.9 { 0 } else { 1 });
            match look.kind {
                Kind::Omsi => assert_eq!(file, "Ampel_Kfz_1.sco"),
                Kind::Auto => assert_eq!(file.starts_with("arm"), way.x.abs() > 0.9, "an arm over the avenue, columns in the street: {file}"),
                _ => assert_eq!(file, "post-yellow.sco"),
            }
        }
        let _ = std::fs::remove_dir_all(d);
    }
}

#[test]
fn a_look_is_kept_and_given_to_all() {
    let (mut ed, mut a, d) = drawn("looks", 2.5, true, T, false);
    let look = Look { kind: Kind::Arm, shell: Shell::Yellow, board: true, far: true };
    let l = look.clone();
    lit(&mut ed, &mut a, &move |o| o.look = l.clone());
    let of = |ed: &mut Editor| { let at = only(ed); (heads(ed, at.1), ed.junction_options_of(at.0, at.1).look) };
    let (v, got) = of(&mut ed);
    assert_eq!(got, look);
    // (three mouths, and the avenue both ways beyond the junction)
    assert_eq!(v.iter().filter(|h| h.0.starts_with("arm")).count(), 3, "{v:?}");
    assert_eq!(v.iter().filter(|h| h.0 == "post-yellow-board.sco").count(), 2, "{v:?}");
    ed.junction_options.clear();
    ed.remake_junctions(&mut a, DVec2::new(150.0, 150.0), 60.0);
    settle(&mut ed, &mut a);
    let other = Look { kind: Kind::Post, ..Default::default() };
    let at = only(&ed);
    if ed.junction_options_of(at.0, at.1).lights {
        assert_eq!(of(&mut ed).1, look, "kept when made again");
    } else {
        lit(&mut ed, &mut a, &|o| o.look = Look::default());
    }
    assert_eq!(ed.looks_to_all(&other), 1);
    settle(&mut ed, &mut a);
    let (v, got) = of(&mut ed);
    assert!(got == other && v.len() == 3 && v.iter().all(|h| h.0 == "post-black.sco"), "{v:?}");
    assert_eq!(ed.looks_to_all(&other), 0);
    let _ = std::fs::remove_dir_all(d);
}

/// With a plan: turns on arrow heads, the pedestrians' heads facing the other kerb.
#[test]
fn a_plan_has_its_arrows_and_pedestrians() {
    let (mut ed, mut a, d) = drawn("lightplan", 2.5, true, X, false);
    lit(&mut ed, &mut a, &|o| {
        o.look = Look::new_ones();
        o.crossings = vec![0.0, 90.0, 180.0, 270.0];
        o.plan = crate::signal_plan::Choice::read("turn/3/2/2/30,10,20");
    });
    let id = only(&ed).1;
    let v = heads(&ed, id);
    let n = |s: &str| v.iter().filter(|h| h.0.starts_with(s)).count();
    assert_eq!(n("arm"), 2, "{v:?}");
    assert!(n("tip") == 2 && n("beside") >= 2, "{v:?}");
    let walks: Vec<_> = v.iter().filter(|h| h.0.contains("walk")).collect();
    assert_eq!(walks.len(), 8, "{v:?}");
    for w in walks {
        // (seen by those who come over the road toward it: the road is on the side it faces)
        let back = w.1 - roads::dir(w.2) * 6.0 - DVec2::new(150.0, 150.0);
        assert!(back.x.abs().min(back.y.abs()) < 9.0, "{w:?}");
    }
    let _ = std::fs::remove_dir_all(d);
}

/// `LIGHTS_OUT=dir`: a lit junction's plate and heads, to draw them.
#[test]
fn lights_to_look_at() {
    let Ok(out) = std::env::var("LIGHTS_OUT") else { return };
    for (name, look, plan) in [("omsi", Look::default(), false), ("auto", Look::new_ones(), false), ("plan", Look { shell: Shell::Yellow, far: true, ..Look::new_ones() }, true)] {
        let (mut ed, mut a, d) = drawn(&format!("lightlook{name}"), 2.5, true, X, false);
        let id = lit(&mut ed, &mut a, &move |o| {
            o.look = look.clone();
            o.crossings = vec![0.0, 90.0, 180.0, 270.0];
            if plan {
                o.plan = crate::signal_plan::Choice::read("turn/3/2/2/30,10,20");
            }
        });
        let doc = ed.doc.as_ref().unwrap();
        let mut b: Vec<u8> = Vec::new();
        let roots = crate::install::Roots { omsi: d.join("content"), content: d.join("content") };
        for (k, o) in doc.tiles.iter().flat_map(|(k, t)| t.tile.objects.iter().map(move |o| (*k, o))).filter(|(_, o)| o.var_parent == Some(id)) {
            let Some(src) = crate::editable::load(&roots, &o.file) else { continue };
            let at = tile_origin(k) + DVec2::new(o.pos[0], o.pos[1]) - DVec2::new(150.0, 150.0);
            for part in src.model.parts.iter().filter(|p| !p.name.ends_with("Lit") || p.name == if o.extra[0] == "0" { "GreenLit" } else { "RedLit" }) {
                let t = part.mesh.triangles(45.0);
                for i in &t.indices {
                    let (p, u) = (t.positions[*i as usize], t.uvs[*i as usize]);
                    let q = at + roads::turn_cw(DVec2::new(p.x as f64, p.y as f64), o.rot[0]);
                    for v in [q.x as f32, q.y as f32, p.z + o.pos[2] as f32 + 0.25, u.x, u.y] {
                        b.extend(v.to_le_bytes());
                    }
                }
            }
        }
        std::fs::write(format!("{out}/{name}.tri"), b).unwrap();
        let o = doc.object(only(&ed).0, id).unwrap();
        let f = omsi_cfg::resolve_path(&d.join("content"), &o.file);
        std::fs::copy(f.with_file_name("model").join(f.file_name().unwrap()).with_extension("x"), format!("{out}/{name}.x")).unwrap();
        std::fs::write(format!("{out}/{name}.rot"), format!("{} {}", o.rot[0], o.pos[2])).unwrap();
    }
}
