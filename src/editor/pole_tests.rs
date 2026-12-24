//! Street lights and cable posts along roads: set out, over a junction, moved, taken away.

use super::aim_tests::net;
use super::median_tests::settle;
use super::pole_tool::Side;
use super::*;
use crate::pole_model::{self, Kind, Own};

fn press(ed: &mut Editor, a: &mut Assets, p: (f64, f64)) {
    ed.poles.on = true;
    ed.cursor = Some(DVec3::new(p.0, p.1, 0.0));
    ed.plan_road(a);
    ed.pole_click(a);
    ed.poles.on = false;
    settle(ed, a);
}

/// Everything of them: what, where, its heading, its number.
fn all(ed: &Editor) -> Vec<(Own, DVec3, f64, i64)> {
    let mut v: Vec<_> = ed.doc.as_ref().unwrap().tiles.iter().flat_map(|(k, t)| t.tile.objects.iter().filter_map(move |o| pole_model::own(&o.file).map(|w| (w, DVec3::new(tile_origin(*k).x + o.pos[0], tile_origin(*k).y + o.pos[1], o.pos[2]), o.rot[0], o.id)))).collect();
    v.sort_by(|a, b| a.1.x.total_cmp(&b.1.x));
    v
}

fn posts(ed: &Editor) -> Vec<(DVec3, f64, i64)> {
    all(ed).into_iter().filter(|p| !matches!(p.0, Own::Cables(_))).map(|p| (p.1, p.2, p.3)).collect()
}

/// Each length of cable: from where to where.
fn cables(ed: &Editor) -> Vec<(DVec2, DVec2)> {
    all(ed).into_iter().filter_map(|p| match p.0 { Own::Cables(l) => Some((p.1.truncate(), p.1.truncate() + roads::dir(p.2) * l)), _ => None }).collect()
}

/// Every cable ends at a post, and `n` of them.
fn hung(ed: &Editor, n: usize) {
    let (c, p) = (cables(ed), posts(ed));
    assert_eq!(c.len(), n, "{c:?}\n{p:?}");
    for (a, b) in &c {
        for q in [a, b] { assert!(p.iter().any(|p| (p.0.truncate() - *q).length() < 0.03), "{q:?} {p:?}") }
    }
}

#[test]
fn street_lights_stand_along_a_road_on_the_side_clicked() {
    let (mut ed, mut a, d) = net("lights", &[(true, [(20., 150.), (580., 150.)])]);
    for (y, heading) in [(144.0, 90.0), (156.0, 270.0)] {
        press(&mut ed, &mut a, (300., y));
        let v = posts(&ed);
        assert_eq!(v.len(), 21, "{:?} {v:?}", ed.toasts.iter().map(|t| &t.text).collect::<Vec<_>>());
        assert!(v.iter().all(|p| (p.1.rem_euclid(360.0) - heading).abs() < 0.1 && (p.0.y - 150.0) * (y - 150.0) > 0.0 && (3.0..6.0).contains(&(p.0.y - 150.0).abs()) && p.0.z > -0.05 && p.0.z < 0.35), "{v:?}");
        assert!(v.windows(2).all(|w| (w[1].0.x - w[0].0.x - 27.5).abs() < 0.1), "{v:?}");
        ed.undo();
        assert!(posts(&ed).is_empty());
    }
    // both sides, taking turns, in the middle; a row set out again takes the old one's place
    for (side, n) in [(Side::Both, 42), (Side::Turns, 21), (Side::Middle, 21)] {
        ed.poles.settings.side = side;
        press(&mut ed, &mut a, (300., 145.));
        assert_eq!(posts(&ed).len(), n, "{side:?}");
        press(&mut ed, &mut a, (300., 145.));
        assert_eq!(posts(&ed).len(), n, "{side:?} again");
        ed.undo();
        ed.undo();
    }
    ed.poles.settings.side = Side::Both;
    press(&mut ed, &mut a, (300., 145.));
    ed.poles.settings.remove = true;
    press(&mut ed, &mut a, (300., 145.));
    assert!(all(&ed).is_empty());
    // the game reads one, with its light
    let f = crate::pole_model::Look { kind: Kind::Arm, tall: 9.0, arm: 1.8, glow: Default::default(), lamp: false, transformer: false }.file(&d.join("content")).unwrap();
    assert!(omsi_scenery::sco::SceneryObject::load(&omsi_cfg::resolve_path(&d.join("content"), &f)).is_ok());
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn cables_hang_from_post_to_post_and_follow_them() {
    // two streets that cross: rows from junction to junction, joined over it
    let (mut ed, mut a, d) = net("cables", &[(true, [(20., 150.), (580., 150.)]), (true, [(300., 30.), (300., 270.)])]);
    ed.poles.settings.choose(Kind::Wood);
    press(&mut ed, &mut a, (150., 144.));
    let west = posts(&ed).len();
    assert!((8..=11).contains(&west));
    hung(&ed, west - 1);
    assert!(posts(&ed).iter().all(|p| p.0.x < 296.0));
    press(&mut ed, &mut a, (450., 144.));
    let n = posts(&ed).len();
    assert!((n - west).abs_diff(west) <= 1, "{west} {n}");
    hung(&ed, n - 1);
    // in one go, through the junction
    ed.undo();
    ed.undo();
    assert!(all(&ed).is_empty());
    ed.poles.settings.on_through = true;
    press(&mut ed, &mut a, (150., 144.));
    let n = posts(&ed).len();
    assert!(posts(&ed).iter().all(|p| p.0.y < 150.0) && posts(&ed).last().unwrap().0.x > 560.0, "{:?}", posts(&ed));
    hung(&ed, n - 1);
    ed.tick(&mut a, 0.1, false);
    // one moved: its cables go along, in the same step
    let (p, _, id) = posts(&ed)[3];
    let k = tile_of(p.truncate());
    let before = cables(&ed);
    ed.select(Some(Sel::Object(k, id)));
    ed.move_selection_by(DVec2::new(4.0, -2.0));
    ed.tick(&mut a, 0.1, false);
    assert!(posts(&ed).iter().any(|q| (q.0.truncate() - p.truncate() - DVec2::new(4.0, -2.0)).length() < 0.05));
    hung(&ed, n - 1);
    ed.undo();
    ed.tick(&mut a, 0.1, false);
    assert_eq!(cables(&ed), before, "one step");
    hung(&ed, n - 1);
    ed.redo();
    ed.tick(&mut a, 0.1, false);
    hung(&ed, n - 1);
    // one taken away: its neighbours are joined
    ed.select(Some(Sel::Object(k, id)));
    ed.delete_selected();
    ed.tick(&mut a, 0.1, false);
    assert_eq!(posts(&ed).len(), n - 1);
    hung(&ed, n - 2);
    // and all of them by a click, cables and all
    ed.poles.settings.remove = true;
    press(&mut ed, &mut a, (150., 144.));
    assert!(all(&ed).is_empty(), "{:?}", all(&ed));
    let _ = std::fs::remove_dir_all(d);
}

/// The ends of the cables are where the insulators are, whichever way the posts look.
#[test]
fn cables_end_at_the_insulators() {
    let d = std::env::temp_dir().join(format!("om-cables-{}", std::process::id()));
    for turned in [0.0, 180.0, 40.0] {
        let held = |at: DVec3, heading: f64| pole_model::Held { at, heading, kind: Kind::Wood, tall: 8.5 };
        let (a, b) = (held(DVec3::new(10., 20., 1.), 0.0), held(DVec3::new(14., 50., 2.), turned));
        let (file, h) = pole_model::cables(&d, &a, &b).unwrap();
        let roots = crate::install::Roots { omsi: d.clone(), content: d.clone() };
        let src = crate::editable::load(&roots, &file).unwrap();
        let m = object_matrix(a.at, [h, 0.0, 0.0]);
        let v: Vec<Vec3> = src.model.parts.iter().flat_map(|p| p.mesh.positions.iter().map(|v| m.transform_point3(*v)).collect::<Vec<_>>()).collect();
        for p in [&a, &b] {
            // (the outermost insulator on each side)
            for x in [-0.82, 0.82] {
                let q = p.at.truncate() + roads::right(p.heading) * x + roads::dir(p.heading) * 0.135;
                let near = v.iter().map(|v| (v.as_dvec3() - q.extend(p.at.z + 8.38)).length()).fold(f64::MAX, f64::min);
                assert!(near < 0.09, "{turned} {near}");
            }
        }
        assert!(v.iter().all(|v| v.z > 1.0 + 8.5 - 2.55 - 1.6));
    }
    let _ = std::fs::remove_dir_all(d);
}

/// `BRIDGE_OUT=dir`: to look at.
#[test]
fn posts_to_look_at() {
    let Ok(out) = std::env::var("BRIDGE_OUT") else { return };
    for (name, kind, side, tall) in [("poarm", Kind::Arm, Side::Both, 9.0), ("potwin", Kind::Twin, Side::Middle, 10.0), ("polant", Kind::Lantern, Side::Both, 4.2), ("powood", Kind::Wood, Side::Clicked, 8.5), ("poconc", Kind::Concrete, Side::Clicked, 9.5)] {
        let (mut ed, mut a, d) = net(name, &[(true, [(20., 150.), (580., 150.)]), (true, [(330., 30.), (330., 270.)])]);
        ed.poles.settings.choose(kind);
        (ed.poles.settings.side, ed.poles.settings.tall, ed.poles.settings.on_through) = (side, tall, true);
        press(&mut ed, &mut a, (200., 144.));
        super::bridge_tests::dump3(&ed, &d, &out, name);
        let _ = std::fs::remove_dir_all(d);
    }
}
