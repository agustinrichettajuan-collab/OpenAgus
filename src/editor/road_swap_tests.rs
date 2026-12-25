//! Roads replaced with a click, by clicks as a person makes them.

use super::lane_buttons::Span;
use super::lane_tests::streets;
use super::median_tests::{settle, X};
use super::road_swap::Reach;
use super::*;
use crate::lane_count::{self, Flow};

const K: TileKey = (0, 0);

/// An avenue of two lanes each way and a one-way street, beside the streets of the net.
fn types(ed: &Editor, a: &mut Assets, d: &std::path::Path, rel: &str) -> (String, String) {
    let roots = a.roots();
    let mut spec = crate::road_maker::RoadSpec { name: "Avenida".into(), lanes_fwd: 2, lanes_back: 2, roadway_tex: d.join("road.png"), footway_tex: d.join("walk.png"), marked: true, ..Default::default() };
    spec.markings = spec.standard_markings();
    let avenue = spec.write(&d.join("content")).unwrap();
    let one = lane_count::flowed(&roots, rel, Flow::Along, ed.doc.as_ref().unwrap().global.left_hand_traffic).unwrap();
    for r in [&avenue, &one] {
        assert!(a.spline_wait(r, 5000).is_some());
    }
    (avenue, one)
}

fn name(ed: &Editor, x: f64, y: f64) -> String {
    let doc = ed.doc.as_ref().unwrap();
    let (k, id, _) = crate::switches::spline_at(doc, DVec2::new(x, y), 3.0).unwrap_or_else(|| panic!("no road at {x} {y}"));
    doc.spline(k, id).unwrap().file.rsplit('\\').next().unwrap().to_string()
}

fn click(ed: &mut Editor, a: &mut Assets, x: f64, y: f64) {
    let z = ed.doc.as_ref().unwrap().ground(DVec2::new(x, y));
    ed.hover_point(a, &Library::default(), DVec3::new(x, y, z));
    ed.left_press(a, &Library::default(), false);
    ed.left_release(a, &Library::default(), false);
    settle(ed, a);
}

fn put(ed: &mut Editor, x: f64, y: f64) -> i64 {
    let doc = ed.doc.as_mut().unwrap();
    let id = doc.new_id();
    doc.tiles.get_mut(&K).unwrap().tile.objects.push(MapObject { file: "Sceneryobjects\\x\\lamp.sco".into(), id, pos: [x, y, 0.0], ..Default::default() });
    id
}

fn place(ed: &Editor, id: i64) -> DVec2 {
    let o = ed.doc.as_ref().unwrap().object(K, id).unwrap();
    DVec2::new(o.pos[0], o.pos[1])
}

fn all(ed: &Editor) -> String {
    let t = &ed.doc.as_ref().unwrap().tiles[&K].tile;
    format!("{:?}", t.splines)
}

#[test]
fn a_click_replaces_a_block_and_shift_the_avenue() {
    let (mut ed, mut a, d, _, rel) = streets("swapx", X);
    let (avenue, _) = types(&ed, &mut a, &d, &rel);
    let (lamp, tree) = (put(&mut ed, 80.0, 155.0), put(&mut ed, 80.0, 165.0));
    let before = all(&ed);
    ed.toggle_swapping();
    assert!(ed.swapping());
    ed.road_type = Some(avenue.clone());
    click(&mut ed, &mut a, 80.0, 151.0);
    assert_eq!((name(&ed, 80.0, 150.0).as_str(), name(&ed, 220.0, 150.0).as_str(), name(&ed, 150.0, 200.0).as_str()), ("Avenida.sli", "Calle.sli", "Calle.sli"));
    assert_eq!(ed.own_plates().len(), 1);
    println!("SHOW lamp {:?} note {:?}", place(&ed, lamp), ed.swap_note());
    assert!((place(&ed, lamp) - DVec2::new(80.0, 158.5)).length() < 0.3 && place(&ed, tree) == DVec2::new(80.0, 165.0), "{}", place(&ed, lamp));
    assert!(ed.selection().is_empty() && ed.swapping(), "on to the next one");
    // the same again: nothing to do, no step
    let n = ed.history.count();
    click(&mut ed, &mut a, 80.0, 151.0);
    assert_eq!(ed.history.count(), n);
    ed.undo();
    settle(&mut ed, &mut a);
    assert_eq!(all(&ed), before, "one step");
    assert!((place(&ed, lamp) - DVec2::new(80.0, 155.0)).length() < 1e-9);
    // the whole of it
    ed.shift_held = true;
    click(&mut ed, &mut a, 80.0, 151.0);
    ed.shift_held = false;
    assert_eq!((name(&ed, 80.0, 150.0).as_str(), name(&ed, 220.0, 150.0).as_str(), name(&ed, 150.0, 200.0).as_str()), ("Avenida.sli", "Avenida.sli", "Calle.sli"));
    // and back to a street, taken off the map with Ctrl
    ed.ctrl_held = true;
    click(&mut ed, &mut a, 150.0, 200.0);
    ed.ctrl_held = false;
    assert_eq!(ed.road_type.as_deref(), Some(rel.as_str()));
    ed.swap.reach = Reach::Avenue;
    click(&mut ed, &mut a, 220.0, 150.0);
    assert_eq!((name(&ed, 80.0, 150.0).as_str(), name(&ed, 220.0, 150.0).as_str()), ("Calle.sli", "Calle.sli"));
    assert!((place(&ed, lamp) - DVec2::new(80.0, 155.0)).length() < 0.05, "the lamp back: {}", place(&ed, lamp));
    // a right click ends it
    ed.right_click();
    assert!(!ed.swapping());
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn a_stretch_alone_widens_into_it() {
    let (mut ed, mut a, d, _, rel) = streets("swapone", &[(true, [(20., 150.), (280., 150.)])]);
    let (avenue, _) = types(&ed, &mut a, &d, &rel);
    let long = |ed: &Editor, f: &str| ed.doc.as_ref().unwrap().tiles[&K].tile.splines.iter().filter(|s| !s.deleted && s.file.eq_ignore_ascii_case(f)).map(|s| s.length).sum::<f64>();
    let total = long(&ed, &rel);
    let n = ed.doc.as_ref().unwrap().tiles[&K].tile.splines.iter().filter(|s| !s.deleted).count();
    ed.toggle_swapping();
    ed.road_type = Some(avenue.clone());
    ed.swap.reach = Reach::Stretch;
    click(&mut ed, &mut a, 150.0, 150.0);
    let every: f64 = ed.doc.as_ref().unwrap().tiles[&K].tile.splines.iter().filter(|s| !s.deleted).map(|s| s.length).sum();
    println!("SHOW {n} pieces, {total:.1} m: avenue {:.1}, street {:.1}, all {every:.1}", long(&ed, &avenue), long(&ed, &rel));
    // (where it widens, from the street and back to it, a piece of its own stands at each end)
    let objects = |ed: &Editor| ed.doc.as_ref().unwrap().tiles[&K].tile.objects.len();
    println!("SHOW {} objects", objects(&ed));
    assert!(long(&ed, &avenue) > 10.0 && objects(&ed) == 2 && total - every < 60.0, "widened at both ends");
    assert!(long(&ed, &rel) > 10.0);
    ed.undo();
    settle(&mut ed, &mut a);
    assert!((long(&ed, &rel) - total).abs() < 0.01 && objects(&ed) == 0, "one step");
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn one_way_streets_and_bridges_stay_what_they_are() {
    let (mut ed, mut a, d, roots, rel) = streets("swapway", &[(true, [(20., 60.), (280., 60.)]), (true, [(280., 200.), (20., 200.)])]);
    let (avenue, one) = types(&ed, &mut a, &d, &rel);
    // (a second one-way type, the avenue's, to put in place of the first)
    let wide = lane_count::flowed(&roots, &avenue, Flow::Along, false).unwrap();
    assert!(a.spline_wait(&wide, 5000).is_some());
    let way = |ed: &Editor, a: &mut Assets, y: f64| {
        let (k, id, _) = crate::switches::spline_at(ed.doc.as_ref().unwrap(), DVec2::new(150.0, y), 3.0).unwrap();
        let p = ed.pieces_of(a, &[(k, id)], Span::Road);
        ed.flow_of(a, &p)
    };
    ed.toggle_swapping();
    ed.road_type = Some(one.clone());
    click(&mut ed, &mut a, 150.0, 60.0);
    assert_eq!(way(&ed, &mut a, 60.0), Some(Flow::Along));
    // turned the other way, and then replaced
    let (k, id, _) = crate::switches::spline_at(ed.doc.as_ref().unwrap(), DVec2::new(150.0, 60.0), 3.0).unwrap();
    ed.select(Some(Sel::Spline(k, id)));
    ed.set_flow(&mut a, &roots, &[(k, id)], Span::Road, |_| Flow::Against);
    settle(&mut ed, &mut a);
    assert_eq!(way(&ed, &mut a, 60.0), Some(Flow::Against));
    ed.road_type = Some(wide.clone());
    click(&mut ed, &mut a, 150.0, 60.0);
    println!("SHOW {}", name(&ed, 150.0, 60.0));
    assert_eq!(way(&ed, &mut a, 60.0), Some(Flow::Against), "the way it went");
    assert!(a.spline(&format!("Splines\\openMapper\\{}", name(&ed, 150.0, 60.0))).unwrap().half_width > 6.0);
    // a bridge: the new road on a deck of the same style
    let style = crate::bridge::Style::default();
    let deck = crate::bridge::made(&roots, &rel, Some(style)).unwrap();
    assert!(a.spline_wait(&deck, 5000).is_some());
    let (k, id, _) = crate::switches::spline_at(ed.doc.as_ref().unwrap(), DVec2::new(150.0, 200.0), 3.0).unwrap();
    ed.doc.as_mut().unwrap().tiles.get_mut(&k).unwrap().tile.splines.iter_mut().find(|s| s.id == id).unwrap().file = deck.clone();
    ed.road_type = Some(avenue.clone());
    click(&mut ed, &mut a, 150.0, 200.0);
    let now = format!("Splines\\openMapper\\{}", name(&ed, 150.0, 200.0));
    let info = crate::bridge::info(&roots.content, &now).expect("still a bridge");
    assert_eq!(info.style, style);
    assert!(now.contains("Avenida"), "{now}");
    // (its type taken from the map: the road without the deck)
    ed.ctrl_held = true;
    click(&mut ed, &mut a, 150.0, 200.0);
    assert_eq!(ed.road_type.as_deref().map(|r| r.to_lowercase()), Some(avenue.to_lowercase()));
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn the_selection_is_replaced_and_no_more() {
    let (mut ed, mut a, d, _, rel) = streets("swapsel", X);
    let (avenue, _) = types(&ed, &mut a, &d, &rel);
    let (k, id, _) = crate::switches::spline_at(ed.doc.as_ref().unwrap(), DVec2::new(150.0, 200.0), 3.0).unwrap();
    ed.set_selection(vec![Sel::Spline(k, id)]);
    ed.swap_selected(&mut a, &avenue);
    settle(&mut ed, &mut a);
    assert_eq!((name(&ed, 150.0, 200.0).as_str(), name(&ed, 80.0, 150.0).as_str(), name(&ed, 150.0, 100.0).as_str()), ("Avenida.sli", "Calle.sli", "Calle.sli"));
    let _ = std::fs::remove_dir_all(d);
}
