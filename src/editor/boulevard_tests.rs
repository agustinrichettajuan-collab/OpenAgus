use super::boulevard_tool::Does;
use super::lane_tests::streets;
use super::median_tests::settle;
use super::*;
use crate::boulevard::{self, Look, Paint, Top};

fn click(ed: &mut Editor, a: &mut Assets, x: f64, y: f64) {
    ed.cursor = Some(DVec3::new(x, y, 0.0));
    ed.boulevard_click(a, &Library::default());
    for _ in 0..3 { settle(ed, a) }
}

fn file_at(ed: &Editor, x: f64, y: f64) -> String {
    let doc = ed.doc.as_ref().unwrap();
    let (k, id, _) = crate::switches::spline_at(doc, DVec2::new(x, y), 6.0).unwrap_or_else(|| panic!("no road at {x} {y}"));
    doc.spline(k, id).unwrap().file.clone()
}

fn town(tag: &str) -> (Editor, Assets, std::path::PathBuf, crate::install::Roots, String) {
    let (mut ed, a, d, r, rel) = streets(tag, &[(true, [(20., 150.), (580., 150.)]), (true, [(200., 30.), (200., 270.)]), (true, [(400., 30.), (400., 270.)])]);
    ed.set_tool(Tool::Roads);
    ed.boulevard.on = true;
    (ed, a, d, r, rel)
}

#[test]
fn a_click_lays_it_along_the_street_and_another_takes_it_out() {
    let (mut ed, mut a, d, roots, rel) = town("bvlay");
    ed.boulevard.look = Look { width: 4.0, ..Default::default() };
    click(&mut ed, &mut a, 300., 150.);
    for x in [60., 300., 540.] {
        assert_eq!(boulevard::made(&roots, &file_at(&ed, x, 152.0)).map(|m| m.of).as_deref(), Some(rel.as_str()), "{x}: {:?}", ed.toasts.iter().map(|t| t.text.clone()).collect::<Vec<_>>());
    }
    for (x, y) in [(200., 60.), (400., 240.)] { assert_eq!(file_at(&ed, x, y), rel, "the side streets stay") }
    assert_eq!(ed.own_plates().len(), 2);
    // another kind in its place, one section alone
    ed.boulevard.on_through = false;
    ed.boulevard.look = Look { width: 2.0, top: Top::Paving, paint: Paint::White, ..Default::default() };
    click(&mut ed, &mut a, 300., 152.);
    assert_eq!(boulevard::made(&roots, &file_at(&ed, 300., 151.0)).unwrap().look.top, Top::Paving);
    assert_eq!(boulevard::made(&roots, &file_at(&ed, 60., 152.0)).unwrap().look.top, Top::Grass);
    ed.boulevard.does = Does::Remove;
    click(&mut ed, &mut a, 300., 151.);
    assert_eq!(file_at(&ed, 300., 151.0), rel);
    ed.undo();
    settle(&mut ed, &mut a);
    assert!(boulevard::is_one(&file_at(&ed, 300., 151.0)));
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn a_lane_for_turning_left_is_cut_out_of_it_with_its_lights() {
    let (mut ed, mut a, d, _, _) = town("bvturn");
    ed.boulevard.look = Look { width: 4.0, ..Default::default() };
    ed.boulevard.on_through = false;
    click(&mut ed, &mut a, 300., 150.);
    ed.boulevard.does = Does::Turn;
    click(&mut ed, &mut a, 260., 152.);
    let said: Vec<String> = ed.toasts.iter().map(|t| t.text.clone()).collect();
    let opts = |ed: &Editor| -> Vec<crate::junction::Options> {
        let c = ed.content_dir.clone().unwrap();
        ed.doc.as_ref().unwrap().tiles.values().flat_map(|t| t.tile.objects.iter()).filter(|o| is_own_junction(&o.file)).map(|o| crate::junction::Options::read(&omsi_cfg::resolve_path(&c, &o.file))).collect()
    };
    let with: Vec<_> = opts(&ed).into_iter().filter(|o| o.turns.iter().any(|t| t.has_lane())).collect();
    assert_eq!(with.len(), 1, "{said:?}");
    assert!(with[0].lights && with[0].plan.as_ref().is_some_and(|p| p.template == crate::signal_plan::Template::ProtectedTurn));
    // the other end of the block has room for one too
    click(&mut ed, &mut a, 340., 152.);
    assert_eq!(opts(&ed).iter().filter(|o| o.turns.iter().any(|t| t.has_lane())).count(), 2, "{:?}", ed.toasts.iter().map(|t| t.text.clone()).collect::<Vec<_>>());
    // and clicked again it goes
    click(&mut ed, &mut a, 275., 152.);
    assert_eq!(opts(&ed).iter().filter(|o| o.turns.iter().any(|t| t.has_lane())).count(), 1);
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn a_stop_stands_on_a_wide_one_where_its_buses_have_their_doors() {
    let (mut ed, mut a, d, _, _) = town("bvstop");
    // (a one-way street of two lanes, as Morón's 9 de Julio)
    ed.boulevard.on = false;
    let roots = a.roots();
    let pick = |ed: &Editor| { let (k, id, _) = crate::switches::spline_at(ed.doc.as_ref().unwrap(), DVec2::new(300., 150.), 6.0).unwrap(); (k, id) };
    let p = pick(&ed);
    assert!(ed.set_flow(&mut a, &roots, &[p], super::lane_buttons::Span::Road, |_| crate::lane_count::Flow::Along));
    settle(&mut ed, &mut a);
    ed.boulevard.on = true;
    ed.boulevard.on_through = false;
    ed.boulevard.look = Look { width: 4.5, top: Top::Brick, paint: Paint::Yellow, ..Default::default() };
    click(&mut ed, &mut a, 300., 150.);
    ed.boulevard.on = false;
    ed.stops.on = true;
    for (kind, wants) in [(crate::stop_model::Kind::Sheet, true), (crate::stop_model::Kind::Cement, true), (crate::stop_model::Kind::Safe, true)] {
        ed.stops.settings = super::stop_tool::Settings { kind, name: "9 de Julio".into(), ..Default::default() };
        // (the street runs east: the strip's own kerbs lie 2.25 m north and south of its line)
        for y in [151.0, 149.0] {
            let spot = ed.stop_place(&mut a, DVec2::new(300., y), 16.0, 7.0, false);
            assert_eq!(spot.is_ok(), wants, "{y}: {:?}", spot.as_ref().err());
            let (o, h) = spot.unwrap().at(0.0);
            // (on the kerb whose lane has it on its right: the northern roadway's)
            assert!((o.y - 152.25).abs() < 0.3, "{o:?} {h}");
            assert!(roads::signed_deg(h - 90.0).abs() < 1.0);
        }
    }
    ed.stops.settings = super::stop_tool::Settings { kind: crate::stop_model::Kind::Platform, width: 6.0, ..Default::default() };
    assert!(ed.stop_place(&mut a, DVec2::new(300., 151.), 16.0, 20.0, false).is_err(), "no room for that one");
    let _ = std::fs::remove_dir_all(d);
}

/// An avenue from the west that parts into one road each way, 40 degrees apart.
fn fork(tag: &str) -> (Editor, Assets, std::path::PathBuf) {
    let (mut ed, mut a, d, _, _) = streets(tag, &[(true, [(60., 150.), (260., 150.)]), (true, [(260., 150.), (520., 245.)]), (true, [(260., 150.), (520., 55.)])]);
    let roots = a.roots();
    // (out along the southern one, in along the northern one)
    for (at, out) in [(DVec2::new(400., 201.), false), (DVec2::new(400., 99.), true)] {
        let (k, id, _) = crate::switches::spline_at(ed.doc.as_ref().unwrap(), at, 8.0).unwrap();
        assert!(ed.set_flow(&mut a, &roots, &[(k, id)], super::lane_buttons::Span::Road, |_| if out { crate::lane_count::Flow::Along } else { crate::lane_count::Flow::Against }));
        settle(&mut ed, &mut a);
    }
    ed.set_tool(Tool::Roads);
    ed.boulevard.on = true;
    (ed, a, d)
}

fn fills(ed: &Editor) -> Vec<String> {
    ed.doc.as_ref().unwrap().tiles.values().flat_map(|t| t.tile.objects.iter()).filter(|o| super::boulevard_fill::is_fill(&o.file)).map(|o| o.file.clone()).collect()
}

#[test]
fn where_the_avenue_parts_the_gap_is_filled_with_it() {
    let (mut ed, mut a, d) = fork("bvfork");
    assert_eq!(ed.own_plates().len(), 1);
    ed.boulevard.look = Look { width: 2.0, ..Default::default() };
    click(&mut ed, &mut a, 150., 151.);
    let said: Vec<String> = ed.toasts.iter().map(|t| t.text.clone()).collect();
    assert_eq!(fills(&ed).len(), 1, "{said:?}");
    // none of the cars drives over it, inside the junction or out along the roads
    let g = ed.gap_at(&mut a, DVec2::new(330., 150.), 70.0).unwrap();
    let ring: Vec<DVec2> = g.edge.iter().map(|p| p.truncate()).collect();
    let c = ed.content_dir.clone().unwrap();
    let doc = ed.doc.as_ref().unwrap();
    let (k, o) = doc.tiles.iter().find_map(|(k, t)| t.tile.objects.iter().find(|o| is_own_junction(&o.file)).map(|o| (*k, o))).unwrap();
    let text = std::fs::read(omsi_cfg::resolve_path(&c, &o.file)).unwrap();
    let text = omsi_cfg::decode_text(&text);
    let lines: Vec<&str> = text.lines().map(str::trim).collect();
    let mut seen = 0;
    for i in (0..lines.len()).filter(|i| lines[*i] == "[path]") {
        let v: Vec<f64> = lines[i + 1..i + 13].iter().map(|l| l.parse().unwrap()).collect();
        if v[8] != 0.0 { continue }
        let s = roads::Seg { start: DVec2::new(v[0], v[1]), heading: v[3], radius: v[4], length: v[5] };
        for n in 0..=8 {
            let p = s.point(s.length * n as f64 / 8.0);
            let p = tile_origin(k) + DVec2::new(o.pos[0], o.pos[1]) + roads::turn_cw(p, o.rot[0]);
            assert!(!crate::building_gen::poly::inside(&ring, p), "a car at {p}");
            let off = (0..ring.len()).map(|i| roads::dist_to_segment(p, ring[i], ring[(i + 1) % ring.len()])).fold(f64::MAX, f64::min);
            assert!(off > 1.1, "{off} m from a car at {p}");
            seen += 1;
        }
    }
    assert!(seen > 10);
    // another click makes it anew, not twice; the tool takes it away too
    ed.boulevard.does = Does::Fill;
    ed.boulevard.look.top = Top::Paving;
    let was = fills(&ed);
    click(&mut ed, &mut a, 330., 150.);
    assert!(fills(&ed).len() == 1 && fills(&ed) != was);
    ed.boulevard.does = Does::Remove;
    click(&mut ed, &mut a, 330., 150.);
    assert!(fills(&ed).is_empty());
    ed.undo();
    assert_eq!(fills(&ed).len(), 1);
    let _ = std::fs::remove_dir_all(d);
}

/// `LOOK_OUT=dir`: to look at.
#[test]
fn a_filled_gap_to_look_at() {
    let Ok(out) = std::env::var("LOOK_OUT") else { return };
    let to = |n: &str| format!("{out}/{n}.png");
    let (mut ed, mut a, d) = fork("bvforklook");
    ed.boulevard.look = Look { width: 1.2, border: 0.3, ..Default::default() };
    ed.cursor_in_view = true;
    ed.boulevard.does = Does::Fill;
    ed.cursor = Some(DVec3::new(330., 150., 0.0));
    ed.replan = true;
    ed.plan_road(&mut a);
    super::look_tests::look(&mut ed, &mut a, &d, &to("fill_plan"), DVec3::new(290., 150., 0.), 80.0, 90.0, 45.0, 13.0);
    // (without a boulevard: a point)
    click(&mut ed, &mut a, 330., 150.);
    ed.set_tool(Tool::Select);
    super::look_tests::look(&mut ed, &mut a, &d, &to("fill_point"), DVec3::new(270., 150., 0.), 50.0, 90.0, 35.0, 13.0);
    ed.set_tool(Tool::Roads);
    ed.boulevard.on = true;
    ed.boulevard.does = Does::Lay;
    click(&mut ed, &mut a, 150., 151.);
    ed.set_tool(Tool::Select);
    super::look_tests::look(&mut ed, &mut a, &d, &to("fill_one"), DVec3::new(280., 150., 0.), 80.0, 90.0, 35.0, 13.0);
    super::look_tests::look(&mut ed, &mut a, &d, &to("fill_near"), DVec3::new(258., 150., 0.), 22.0, 70.0, 20.0, 13.0);
    let _ = std::fs::remove_dir_all(d);
}

/// `LOOK_OUT=dir`: to look at.
#[test]
fn boulevards_to_look_at() {
    let Ok(out) = std::env::var("LOOK_OUT") else { return };
    std::fs::create_dir_all(&out).unwrap();
    let to = |n: &str| format!("{out}/{n}.png");
    let (mut ed, mut a, d, roots, _) = town("bvlook");
    ed.boulevard.look = Look { width: 4.0, ..Default::default() };
    click(&mut ed, &mut a, 300., 150.);
    ed.boulevard.on = false;
    ed.set_tool(Tool::Select);
    super::look_tests::look(&mut ed, &mut a, &d, &to("bv_grass"), DVec3::new(200., 150., 0.), 60.0, 65.0, 26.0, 13.0);
    super::look_tests::look(&mut ed, &mut a, &d, &to("bv_near"), DVec3::new(260., 150., 0.5), 13.0, 70.0, 14.0, 13.0);
    ed.set_tool(Tool::Roads);
    ed.boulevard.on = true;
    ed.boulevard.does = Does::Turn;
    ed.cursor_in_view = true;
    ed.cursor = Some(DVec3::new(250., 152., 0.0));
    super::look_tests::look(&mut ed, &mut a, &d, &to("bv_turn_plan"), DVec3::new(225., 150., 0.), 60.0, -60.0, 35.0, 13.0);
    click(&mut ed, &mut a, 250., 152.);
    ed.boulevard.on = false;
    ed.set_tool(Tool::Select);
    super::look_tests::look(&mut ed, &mut a, &d, &to("bv_turn"), DVec3::new(222., 150., 0.), 55.0, -80.0, 38.0, 13.0);
    let _ = std::fs::remove_dir_all(d);
    // Morón's 9 de Julio: one way, a wide strip of brick, a stop on it
    let (mut ed, mut a, d, _, _) = town("bvmoron");
    ed.boulevard.on = false;
    let (k, id, _) = crate::switches::spline_at(ed.doc.as_ref().unwrap(), DVec2::new(300., 150.), 6.0).unwrap();
    let r2 = a.roots();
    ed.set_flow(&mut a, &r2, &[(k, id)], super::lane_buttons::Span::Road, |_| crate::lane_count::Flow::Along);
    settle(&mut ed, &mut a);
    ed.set_tool(Tool::Roads);
    ed.boulevard.on = true;
    ed.boulevard.on_through = false;
    ed.boulevard.does = Does::Lay;
    ed.boulevard.look = Look { width: 4.5, top: Top::Brick, paint: Paint::Yellow, ..Default::default() };
    click(&mut ed, &mut a, 300., 150.);
    ed.boulevard.on = false;
    ed.stops.on = true;
    ed.stops.settings = super::stop_tool::Settings { kind: crate::stop_model::Kind::Sheet, tint: crate::stop_model::Tint::Blue, name: "9 de Julio".into(), ..Default::default() };
    ed.cursor = Some(DVec3::new(300., 151., 0.0));
    ed.plan_road(&mut a);
    ed.stop_click(&mut a, &Library::default());
    ed.stops.on = false;
    ed.poles.on = true;
    ed.poles.settings.choose(crate::pole_model::Kind::Fork);
    ed.poles.settings.on_through = false;
    ed.cursor = Some(DVec3::new(300., 151., 0.0));
    ed.pole_click(&mut a);
    ed.poles.on = false;
    ed.select(None);
    ed.set_tool(Tool::Select);
    settle(&mut ed, &mut a);
    super::look_tests::look(&mut ed, &mut a, &d, &to("bv_moron"), DVec3::new(302., 150.5, 1.5), 19.0, 75.0, 9.0, 13.0);
    let _ = (std::fs::remove_dir_all(d), roots);
    // the thin ones
    for (name, look) in [("bv_thin_grass", Look { width: 1.2, border: 0.3, ..Default::default() }), ("bv_thin_cement", Look { width: 0.6, top: Top::Concrete, ..Default::default() })] {
        let (mut ed, mut a, d, _, _) = town(name);
        ed.boulevard.look = look;
        click(&mut ed, &mut a, 300., 150.);
        ed.boulevard.on = false;
        ed.select(None);
        ed.set_tool(Tool::Select);
        super::look_tests::look(&mut ed, &mut a, &d, &to(name), DVec3::new(300., 150., 0.5), 15.0, 72.0, 16.0, 13.0);
        let _ = std::fs::remove_dir_all(d);
    }
}
