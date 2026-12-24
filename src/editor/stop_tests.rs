//! Bus stops of openMapper's own beside roads: with the tool, in a bay, from OpenStreetMap.

use super::aim_tests::net;
use super::median_tests::settle;
use super::*;
use crate::stop_model::{Kind, Tint};
use crate::stops::StopSettings;

fn press(ed: &mut Editor, a: &mut Assets, p: (f64, f64)) {
    ed.stops.on = true;
    ed.cursor = Some(DVec3::new(p.0, p.1, 0.0));
    ed.plan_road(a);
    ed.stop_click(a, &Library::default());
    ed.stops.on = false;
    settle(ed, a);
}

fn stops(ed: &Editor) -> Vec<(DVec3, f64, StopSettings, String)> {
    let mut v: Vec<_> = ed.doc.as_ref().unwrap().tiles.iter().flat_map(|(k, t)| t.tile.objects.iter().filter(|o| crate::stop_model::is_own(&o.file)).map(move |o| (DVec3::new(tile_origin(*k).x + o.pos[0], tile_origin(*k).y + o.pos[1], o.pos[2]), o.rot[0], StopSettings::read(&o.extra), o.file.clone()))).collect();
    v.sort_by(|a, b| a.2.name.cmp(&b.2.name));
    v
}

fn road(tag: &str) -> (Editor, Assets, std::path::PathBuf) {
    net(tag, &[(true, [(20., 150.), (580., 150.)])])
}

#[test]
fn a_platform_stands_at_the_kerb_the_way_its_buses_go() {
    let (mut ed, mut a, d) = road("stopone");
    ed.stops.settings.name = "Morón".into();
    for (y, heading) in [(144.0, 90.0), (156.0, 270.0)] {
        press(&mut ed, &mut a, (300., y));
        let s = stops(&ed);
        assert_eq!(s.len(), 1, "{:?}", ed.toasts.iter().map(|t| &t.text).collect::<Vec<_>>());
        assert!((s[0].1.rem_euclid(360.0) - heading).abs() < 0.1 && s[0].2.name == "Morón" && s[0].2.side == crate::stops::Side::Right, "{s:?}");
        assert!((s[0].0.y - 150.0) * (y - 150.0) > 0.0 && (2.5..5.0).contains(&(s[0].0.y - 150.0).abs()), "at the kerb: {:?}", s[0].0);
        // the game reads it as a stop, with places to wait on its top, off the roadway
        let f = omsi_cfg::resolve_path(&d.join("content"), &s[0].3);
        let sco = omsi_scenery::sco::SceneryObject::load(&f).unwrap();
        assert!(sco.is_bus_stop && sco.model.text_textures.len() == 2 && sco.passenger_cabin.is_some());
        let cabin = std::fs::read_to_string(f.with_file_name(sco.passenger_cabin.unwrap().replace('\\', "/"))).unwrap();
        let places: Vec<Vec<f64>> = cabin.split("[passpos]").skip(1).map(|b| b.split_whitespace().map(|v| v.parse().unwrap()).collect()).collect();
        assert!(places.len() > 20 && places.iter().all(|p| p[0] > 0.8 && p[0] < 3.0 && (p[2] - 0.28).abs() < 0.01 && p[4] == 270.0), "{places:?}");
        assert!(places.iter().filter(|p| p[3] > 0.4).count() >= 6, "some sit");
        ed.undo();
        assert!(stops(&ed).is_empty());
    }
    // left of a one-way road's buses; and both sides at once, three berths apart
    ed.stops.settings.apart = true;
    ed.stops.settings.buses = 3;
    ed.stops.settings.both = true;
    press(&mut ed, &mut a, (300., 145.));
    let s = stops(&ed);
    assert_eq!(s.len(), 6);
    assert!(s.iter().all(|s| s.2.length == 12.0) && s[0].2.name == "Morón A");
    // (A is the front one)
    let front = |c: &str, h: f64| s.iter().find(|s| s.2.name.ends_with(c) && (s.1.rem_euclid(360.0) - h).abs() < 1.0).unwrap().0.x;
    assert!(front("A", 90.0) > front("B", 90.0) && front("A", 270.0) < front("B", 270.0));
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn a_stop_in_a_bay_is_one_step() {
    let (mut ed, mut a, d) = road("stopbay");
    ed.stops.settings.bay = true;
    let was = (ed.pocket_len, ed.pocket_width, ed.pocket_stop);
    press(&mut ed, &mut a, (300., 145.));
    let s = stops(&ed);
    assert_eq!(s.len(), 1, "{:?}", ed.toasts.iter().map(|t| &t.text).collect::<Vec<_>>());
    assert!((s[0].0.y - 150.0).abs() > 6.0, "back at the bay's kerb: {:?}", s[0].0);
    assert!(ed.doc.as_ref().unwrap().tiles.values().any(|t| t.tile.splines.iter().any(|s| s.file.contains("_bay_"))));
    assert_eq!(was, (ed.pocket_len, ed.pocket_width, ed.pocket_stop));
    ed.undo();
    assert!(stops(&ed).is_empty() && ed.doc.as_ref().unwrap().tiles.values().all(|t| t.tile.splines.iter().all(|s| !s.file.contains("_bay_"))));
    let _ = std::fs::remove_dir_all(d);
}

/// The room out of the road: its outer lane ends at the platform, the footway stays.
#[test]
fn a_platform_in_the_outer_lane() {
    let (mut ed, mut a, d) = super::median_tests::drawn("stoproad", 0.0, false, &[(true, [(20., 150.), (580., 150.)])], false);
    let roots = crate::install::Roots { omsi: d.join("omsi"), content: d.join("content") };
    let was: Vec<String> = ed.doc.as_ref().unwrap().tiles.values().flat_map(|t| t.tile.splines.iter().map(|s| s.file.clone())).collect();
    for both in [false, true] {
        ed.stops.settings.road = true;
        ed.stops.settings.both = both;
        press(&mut ed, &mut a, (300., 145.));
        let s = stops(&ed);
        assert_eq!(s.len(), 1 + usize::from(both), "{:?}", ed.toasts.iter().map(|t| &t.text).collect::<Vec<_>>());
        for q in &s {
            assert!((3.0..4.5).contains(&(q.0.y - 150.0).abs()), "in the outer lane, not on the footway: {:?}", q.0);
            assert_eq!((q.1.rem_euclid(360.0) - 90.0).abs() < 1.0, q.0.y < 150.0);
            assert_eq!(q.2.side, crate::stops::Side::Right);
        }
        assert_eq!(ed.own_plates().len(), 2 * s.len());
        // (and the road its old self again)
        let r = |x: f64| { let (k, id, _) = crate::switches::spline_at(ed.doc.as_ref().unwrap(), DVec2::new(x, 150.0), 6.0).unwrap(); Sel::Spline(k, id) };
        let sel: Vec<Sel> = s.iter().map(|q| r(q.0.x)).collect();
        ed.set_selection(sel);
        ed.take_stations(&mut a, &roots);
        settle(&mut ed, &mut a);
        assert!(stops(&ed).is_empty() && ed.own_plates().is_empty() && ed.doc.as_ref().unwrap().tiles.values().flat_map(|t| &t.tile.splines).all(|q| was.contains(&q.file)));
        ed.undo();
        ed.undo();
        assert!(stops(&ed).is_empty());
        settle(&mut ed, &mut a);
    }
    // a street of one lane each way has none to give
    let (mut ed, mut a, e) = road("stoproad1");
    ed.stops.settings.road = true;
    press(&mut ed, &mut a, (300., 145.));
    assert!(stops(&ed).is_empty());
    for d in [d, e] { let _ = std::fs::remove_dir_all(d); }
}

#[test]
fn stops_of_openstreetmap_as_poles_and_shelters() {
    let (mut ed, mut a, d) = road("stoposm");
    let at = [(DVec2::new(200., 143.), "Cruce".to_string(), true), (DVec2::new(204., 143.), "Cruce".to_string(), false), (DVec2::new(400., 158.), String::new(), false), (DVec2::new(400., 230.), "Lejos".to_string(), false)];
    assert_eq!(ed.place_own_osm_stops(&mut a, &at, None), 2);
    let s = stops(&ed);
    assert!(s.iter().any(|s| s.2.name == "Cruce" && s.3.contains("shelter_") && s.0.y < 150.0) && s.iter().any(|s| s.3.contains("pole_") && s.0.y > 150.0), "{s:?}");
    ed.undo();
    assert_eq!(ed.place_own_osm_stops(&mut a, &at, Some(Kind::Platform)), 2);
    let _ = std::fs::remove_dir_all(d);
}

/// The post with the bus on it is there or not as asked, on every model; a berth's letter stays
/// without it.
#[test]
fn a_platform_with_and_without_its_totem() {
    use crate::stop_model::{straight, Look, Style};
    let d = std::env::temp_dir().join(format!("om-totem-{}", std::process::id()));
    for style in Style::ALL {
        let look = |totem: bool, letter: Option<char>| {
            let l = Look { kind: Kind::Platform, style, tint: Tint::Amber, length: 28.0, width: 2.0, height: 0.28, walk: 0.15, ramps: [true, true], letter, totem, left: false };
            let rel = l.file(&d, &straight).unwrap();
            let name = rel.rsplit('\\').next().unwrap().replace(".sco", "");
            let dir = omsi_cfg::resolve_path(&d, crate::stop_model::FOLDER);
            let sco = std::fs::read_to_string(dir.join(format!("{name}.sco"))).unwrap();
            let cfg = std::fs::read_dir(dir.join("model")).unwrap().flatten().filter(|e| e.file_name().to_string_lossy().starts_with(&name)).map(|e| String::from_utf8_lossy(&std::fs::read(e.path()).unwrap()).into_owned()).collect::<String>();
            (rel, sco + &cfg)
        };
        let (on, off, lettered) = (look(true, None), look(false, None), look(false, Some('B')));
        assert_ne!(on.0, off.0, "{style:?}");
        assert!(on.1.contains("om_bus.png"), "{style:?}");
        assert!(!off.1.contains("om_bus.png"), "{style:?}");
        assert!(lettered.1.contains("om_berth_b.png"), "{style:?}");
        assert_eq!(style.usual().1, !style.framed());
    }
    let _ = std::fs::remove_dir_all(d);
}

/// The colours are in the pictures (a picture is shown as it is, whatever its material's colour);
/// a stop built before that is mended where it lies.
#[test]
fn colours_are_in_the_pictures_and_old_stops_are_mended() {
    use crate::stop_model::{straight, Look, Style, FOLDER};
    let d = std::env::temp_dir().join(format!("om-dye-{}", std::process::id()));
    let roots = crate::install::Roots { omsi: d.clone(), content: d.clone() };
    let l = Look { kind: Kind::Platform, style: Style::Arch, tint: Tint::Red, length: 28.0, width: 2.0, height: 0.28, walk: 0.15, ramps: [true, true], letter: None, totem: true, left: false };
    let rel = l.file(&d, &straight).unwrap();
    let dir = omsi_cfg::resolve_path(&d, FOLDER);
    let src = crate::editable::load(&roots, &rel).unwrap();
    assert!(src.model.materials.iter().all(|m| m.texture.is_none() || m.color[..3] == [1.0; 3]));
    let red = src.model.materials.iter().find(|m| m.name == "Tint").unwrap().texture.clone().unwrap();
    let p = image::open(dir.join("texture").join(&red)).unwrap().to_rgba8();
    let mean = p.pixels().map(|p| p.0[0] as u64).sum::<u64>() / (p.width() * p.height()) as u64;
    assert!(mean > 140 && p.pixels().all(|p| p.0[1] < 60), "{red} {mean}");
    // as 0.6.5 wrote one: white pictures, the colours in the materials
    let old = format!("{FOLDER}\\platform_old.sco");
    let mut was = src.clone();
    for m in &mut was.model.materials {
        if m.name == "Tint" { m.texture = Some("om_coat_tint.png".into()); m.color = [0.76, 0.10, 0.10, 1.0] }
        if m.name == "Dark" { m.texture = Some("om_coat.png".into()); m.color = [0.17, 0.18, 0.20, 1.0] }
    }
    crate::editable::save(&roots, &old, &was).unwrap();
    let f = dir.join("platform_old.sco");
    std::fs::write(&f, std::fs::read_to_string(&f).unwrap().replace("\n64\n0\n", "\n64\n1\n").replace("\n64\r\n0\r\n", "\n64\r\n1\r\n")).unwrap();
    assert_eq!(crate::surfaces::mend_colours(&d), 1);
    assert_eq!(crate::surfaces::mend_colours(&d), 0, "once");
    let all: String = std::fs::read_dir(dir.join("model")).unwrap().flatten().filter(|e| e.file_name().to_string_lossy().starts_with("platform_old")).map(|e| std::fs::read_to_string(e.path()).unwrap()).collect();
    assert!(all.contains(&format!("\"{red}\"")) && !all.contains("\"om_coat_tint.png\"") && !all.contains("\"om_coat.png\""));
    let sco = omsi_scenery::sco::SceneryObject::load(&dir.join("platform_old.sco")).unwrap();
    assert!(sco.model.text_textures.iter().all(|t| !t.full_color), "names in their colour");
    let _ = std::fs::remove_dir_all(d);
}

/// `BRIDGE_OUT=dir`: to look at.
#[test]
fn stops_to_look_at() {
    let Ok(out) = std::env::var("BRIDGE_OUT") else { return };
    use crate::stop_model::Style;
    for (name, style, bay, tint) in [("starch", Style::Arch, false, Tint::Yellow), ("stumb", Style::Umbrella, true, Tint::Blue), ("stmod", Style::Modules, false, Tint::Red), ("stclosed", Style::Closed, false, Tint::Green), ("stroad", Style::Straight, false, Tint::Yellow), ("stamber", Style::Amber, false, Tint::Amber), ("stscreen", Style::Screened, false, Tint::Amber), ("stmesh", Style::Mesh, false, Tint::Amber), ("stgreen", Style::Green, false, Tint::Amber)] {
        let (mut ed, mut a, d) = if name == "stroad" { super::median_tests::drawn(name, 0.0, false, &[(true, [(20., 150.), (580., 150.)])], false) } else { road(name) };
        ed.stops.settings = super::stop_tool::Settings { kind: Kind::Platform, road: name == "stroad", style, bay, tint, totem: !style.framed(), apart: style.framed(), width: 2.0, name: "Av. Eva Perón y Oro".into(), ..Default::default() };
        press(&mut ed, &mut a, (300., 145.));
        super::bridge_tests::dump3(&ed, &d, &out, name);
        let _ = std::fs::remove_dir_all(d);
    }
}
