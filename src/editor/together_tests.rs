//! Two friends on one map, each on a computer of his own: what one makes with the tools the
//! other has too, the same (and with `LOOK_OUT=dir`, drawn from both).

use super::photo_street_tests::{blocks, built};
use super::*;
use crate::collab::together::{joined, same, settle, Friend};
use crate::install::Roots;
use openmapper_roadnet as rn;

/// A house of the program's with a photograph on its front.
fn house(roots: &Roots, rel: &str, c: [u8; 4]) {
    use crate::zone::look::{House, Kind, Side};
    if !crate::editable::is_editable(roots, rel) {
        let h = House { rings: vec![vec![DVec2::ZERO, DVec2::new(8.0, 0.0), DVec2::new(8.0, 12.0), DVec2::new(0.0, 12.0)]], sides: vec![Side::Front; 4], kind: Kind::House, floors: 1, height: 3.4, seed: 5 };
        let src = crate::editable::Source { model: openmapper_mesh::Model { parts: vec![openmapper_mesh::Part::new("B", h.build())], materials: vec![Default::default()] }, ..Default::default() };
        crate::editable::save(roots, rel, &src).unwrap();
    }
    let mut f = crate::facade::Facade::open(roots, rel).unwrap();
    let w = crate::facade::walls(&f.before.model);
    let (file, img) = crate::facade::take_picture(roots, rel, image::DynamicImage::ImageRgba8(image::RgbaImage::from_pixel(64, 48, image::Rgba(c)))).unwrap();
    let mut p = crate::facade::Photo::new(file, [90, 90, 90]);
    p.lay(&w[0], img.dimensions());
    f.photos.insert(crate::facade::key(&w[0]), vec![p]);
    f.apply(roots, rel, &w).unwrap();
}

fn n_roads(f: &Friend) -> usize {
    f.ed.doc.as_ref().unwrap().tiles.values().map(|t| t.tile.splines.len()).sum()
}

fn place(f: &mut Friend, file: &str, x: f64, y: f64) {
    let doc = f.ed.doc.as_mut().unwrap();
    f.ed.history.begin("place");
    f.ed.history.touch_tile(doc, (0, 0));
    let id = doc.new_id();
    let t = doc.tiles.get_mut(&(0, 0)).unwrap();
    t.tile.objects.push(omsi_map::MapObject { file: file.into(), id, pos: [x, y, 0.0], ..Default::default() });
    t.touch_content();
    f.ed.history.commit();
}

#[test]
fn what_one_friend_makes_the_other_has() {
    let (mut ed, a, d, rep) = built("juntos", &blocks(rn::Region::Argentina), true);
    assert!(rep.problems.is_empty(), "{:?}", rep.problems);
    drop(a);
    let ra = Roots { omsi: d.join("omsi"), content: d.join("content") };
    let far = d.join("friend");
    let rb = Roots { omsi: d.join("omsi"), content: far.join("content") };
    std::fs::create_dir_all(&rb.content).unwrap();
    // one street type has a look of its own, a house has a photograph
    let street = ed.doc.as_ref().unwrap().tiles.values().flat_map(|t| &t.tile.splines).find(|s| s.file.contains("openMapper")).unwrap().file.clone();
    ed.road_styles.set(&street, crate::road_maker::JunctionStyle { corner: 3.0, lights: true, crossings: true, junctions: true });
    house(&ra, "Sceneryobjects\\openMapper\\Buildings\\Mapa\\Casa.sco", [200, 40, 40, 255]);
    let mut ana = Friend::new("Ana", ed, ra.clone());
    place(&mut ana, "Sceneryobjects\\openMapper\\Buildings\\Mapa\\Casa.sco", 130.0, 110.0);
    // an object of somebody's mod
    std::fs::create_dir_all(ra.content.join("Sceneryobjects/Mod")).unwrap();
    std::fs::write(ra.content.join("Sceneryobjects/Mod/Banco.sco"), "[friendlyname]\r\nBanco\r\n").unwrap();
    place(&mut ana, "Sceneryobjects\\Mod\\Banco.sco", 140.0, 110.0);
    // (and the map has its place on the Earth)
    let moron = crate::geo::Anchor { tile: [0, 0], lat: -34.65, lon: -58.62, rotation: 0.0, scale: 1.0 };
    let map = ana.ed.doc.as_ref().unwrap().dir.clone();
    crate::geo::GeoFile { anchor: Some(moron), ..Default::default() }.save(&map).unwrap();
    let t = std::time::Instant::now();
    let (mut ana, mut bruno) = joined(ana, rb.clone());
    settle(&mut ana, &mut bruno);
    ana.ed.doc.as_mut().unwrap().tiles.values_mut().for_each(|t| t.tile.objects.retain(|o| !o.file.contains("Mod")));
    bruno.ed.doc.as_mut().unwrap().tiles.values_mut().for_each(|t| t.tile.objects.retain(|o| !o.file.contains("Mod")));
    let n = same(&ana, &bruno);
    let status = |f: &Friend| f.c.live().unwrap().share.as_ref().unwrap().status.clone();
    println!("LOOK joined: {n} files in {:.1} s, {:?}", t.elapsed().as_secs_f32(), status(&bruno));
    assert!(n > 40, "{n}");
    assert!(status(&bruno).missing.is_empty() && status(&ana).missing.is_empty());
    assert_eq!(crate::geo::GeoFile::load(&bruno.ed.doc.as_ref().unwrap().dir).anchor, Some(moron));
    assert!(rb.content.join("Sceneryobjects/Mod/Banco.sco").is_file());
    assert_eq!(bruno.ed.road_styles.get(&street).corner, 3.0);
    // every street and junction loads where Bruno sits
    for f in bruno.behind().keys().filter(|f| f.ends_with(".sli")) {
        assert!(bruno.a.spline_wait(f, 5000).is_some(), "{f}");
    }

    // Bruno draws a street of a type of his own across one of Ana's, and puts a stop and a post
    let own = crate::road_maker::RoadSpec { name: "De Bruno".into(), lane_width: 4.4, roadway_tex: d.join("a.png"), footway_tex: d.join("p.png"), ..Default::default() }.write(&rb.content).unwrap();
    assert!(bruno.a.spline_wait(&own, 5000).is_some());
    bruno.ed.set_tool(Tool::Roads);
    bruno.ed.road_type = Some(own.clone());
    let plates = bruno.ed.own_plates().len();
    super::line236_tests::draw(&mut bruno.ed, &mut bruno.a, &[DVec2::new(20.0, 200.0), DVec2::new(170.0, 200.0)]);
    super::median_tests::settle(&mut bruno.ed, &mut bruno.a);
    assert!(bruno.ed.own_plates().len() > plates, "a junction with Polledo");
    let post = crate::pole_model::Look { kind: crate::pole_model::Kind::Arm, tall: 9.0, arm: 1.8, glow: Default::default(), lamp: false, transformer: false }.file(&rb.content).unwrap();
    place(&mut bruno, &post, 100.0, 205.0);
    // while Ana paints another front on the house, nothing of the map changed
    house(&ra, "Sceneryobjects\\openMapper\\Buildings\\Mapa\\Casa.sco", [40, 40, 200, 255]);
    settle(&mut ana, &mut bruno);
    let n2 = same(&ana, &bruno);
    println!("LOOK after both worked: {n2} files, Ana {:?}, Bruno {:?}", status(&ana), status(&bruno));
    assert!(n2 > n + 3);
    assert!(ana.a.spline_wait(&own, 5000).is_some());

    // both draw at the same moment, streets of the same block: everything of both is there
    let (pa, pb) = (ana.ed.own_plates().len(), n_roads(&ana));
    ana.ed.set_tool(Tool::Roads);
    ana.ed.road_type = Some(own.clone());
    super::line236_tests::draw(&mut ana.ed, &mut ana.a, &[DVec2::new(255.0, 175.0), DVec2::new(255.0, 235.0)]);
    super::line236_tests::draw(&mut bruno.ed, &mut bruno.a, &[DVec2::new(20.0, 105.0), DVec2::new(170.0, 105.0)]);
    settle(&mut ana, &mut bruno);
    let n3 = same(&ana, &bruno);
    println!("LOOK after both drew at once: {n3} files, {} junctions of {pa}, {} roads of {pb}, said: {:?}", ana.ed.own_plates().len(), n_roads(&ana), [&ana, &bruno].map(|f| f.ed.toasts.iter().map(|t| t.text.clone()).collect::<Vec<_>>()));
    assert!(ana.ed.own_plates().len() > pa && n_roads(&ana) >= pb + 4);
    let near = |f: &Friend, p: DVec2| f.ed.doc.as_ref().unwrap().tiles.iter().flat_map(|(k, t)| t.tile.splines.iter().map(move |s| (tile_origin(*k) + DVec2::new(s.pos[0], s.pos[1]), s.file.clone()))).any(|(at, file)| file.contains("De_Bruno") && (at - p).length() < 40.0);
    for f in [&ana, &bruno] {
        assert!(near(f, DVec2::new(255.0, 200.0)) && near(f, DVec2::new(60.0, 105.0)));
    }
    if let Ok(out) = std::env::var("LOOK_OUT") {
        for f in [&mut ana, &mut bruno] {
            f.ed.set_tool(Tool::Select);
            f.ed.selected = None;
            f.ed.also.clear();
            f.ed.cursor = None;
        }
        super::look_tests::look(&mut ana.ed, &mut ana.a, &d, &format!("{out}/juntos_ana.png"), DVec3::new(120.0, 150.0, 0.0), 150.0, 20.0, 42.0, 12.0);
        super::look_tests::look(&mut bruno.ed, &mut bruno.a, &far, &format!("{out}/juntos_bruno.png"), DVec3::new(120.0, 150.0, 0.0), 150.0, 20.0, 42.0, 12.0);
        crate::i18n::set(crate::i18n::from_code("es"));
        ana.c.open = true;
        ana.c.live_mut().unwrap().chat = vec![(1, "Yo hago Polledo y vos Pola".into()), (2, "Dale, ya puse las paradas".into())];
        super::look_tests::look_ui(&format!("{out}/juntos_ventana.png"), 760, 500, |ctx| crate::ui_collab::window(ctx, &mut ana.c, &mut ana.ed, Some(&ra)));
    }
    assert!(ana.c.live().is_some() && bruno.c.live().is_some());
    let told = |f: &Friend| (f.ed.history.is_open(), f.c.error.clone());
    assert_eq!((told(&ana), told(&bruno)), ((false, None), (false, None)));
    let _ = std::fs::remove_dir_all(d);
}

/// A house of somebody's mod, as mods have them: one folder for all, the models and pictures in
/// folders of their own (`plain`: its wall's picture, else a real front).
fn mod_house(root: &std::path::Path, folder: &str, name: &str, wide: f64, kind: crate::zone::look::Kind, seed: u64) {
    use crate::zone::look::{House, Side};
    let dir = root.join("Sceneryobjects").join(folder);
    for d in ["model", "texture/WinterSnow"] {
        std::fs::create_dir_all(dir.join(d)).unwrap();
    }
    let h = House { rings: vec![vec![DVec2::ZERO, DVec2::new(wide, 0.0), DVec2::new(wide, 12.0), DVec2::new(0.0, 12.0)]], sides: vec![Side::Front; 4], kind, floors: 2, height: 6.4, seed };
    let picture = format!("{name}_frente.png");
    let (x, _) = openmapper_mesh::export::to_x(&h.build(), &[openmapper_mesh::Material { texture: Some(picture.clone()), ..Default::default() }]);
    std::fs::write(dir.join(format!("model/{name}.x")), x).unwrap();
    std::fs::write(dir.join(format!("model/{name}.cfg")), format!("[mesh]\r\n{name}.x\r\n")).unwrap();
    std::fs::write(dir.join(format!("{name}.sco")), format!("[friendlyname]\r\n{name}\r\n\r\n[model]\r\nmodel\\{name}.cfg\r\n")).unwrap();
    let sheet = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("assets/barrio/barrio_{}.jpg", (b'a' + h.sheet() as u8) as char));
    let img = image::open(sheet).unwrap().resize_exact(1024, 1024, image::imageops::FilterType::Triangle).to_rgb8();
    img.save(dir.join("texture").join(&picture)).unwrap();
    img.save(dir.join("texture/WinterSnow").join(&picture)).unwrap();
    std::fs::write(dir.join("texture").join(format!("{picture}.cfg")), "[terrainmapping]\r\n").unwrap();
}

fn copy_dir(from: &std::path::Path, to: &std::path::Path) {
    std::fs::create_dir_all(to).unwrap();
    for e in std::fs::read_dir(from).unwrap().flatten() {
        let p = to.join(e.file_name());
        if e.path().is_dir() { copy_dir(&e.path(), &p) } else { std::fs::copy(e.path(), p).map(|_| ()).unwrap() }
    }
}

/// Two friends with mods of their own: each sees what the other places, once it is placed, and
/// only that; nothing installed is touched.
#[test]
fn a_house_only_one_of_them_has_installed() {
    use crate::zone::look::Kind;
    let (ed, a, d, _) = built("mods", &blocks(rn::Region::Argentina), true);
    drop(a);
    let ra = Roots { omsi: d.join("omsi"), content: d.join("content") };
    let far = d.join("friend");
    let rb = Roots { omsi: far.join("omsi"), content: far.join("content") };
    std::fs::create_dir_all(&rb.content).unwrap();
    std::fs::create_dir_all(&ra.omsi).unwrap();
    copy_dir(&ra.omsi, &rb.omsi);
    // Ana's mod is in her OMSI folder, with houses nobody places; Bruno's in his
    for (n, w) in [("casa1", 9.0), ("casa2", 12.0), ("casa3", 10.0)] {
        mod_house(&ra.omsi, "Casas del Oeste", n, w, Kind::House, 5);
    }
    mod_house(&rb.omsi, "Negocios", "local1", 14.0, Kind::Shop, 9);
    mod_house(&rb.omsi, "Negocios", "local2", 14.0, Kind::Shop, 3);
    // (Bruno has another picture of that name already: it stays his)
    let his = rb.omsi.join("Sceneryobjects/Casas del Oeste/texture");
    std::fs::create_dir_all(&his).unwrap();
    std::fs::write(his.join("casa1_frente.png.cfg"), "his").unwrap();
    let mut ana = Friend::new("Ana", ed, ra.clone());
    place(&mut ana, "Sceneryobjects\\Casas del Oeste\\casa1.sco", 100.0, 172.0);
    place(&mut ana, "Sceneryobjects\\Nadie\\nada.sco", 10.0, 10.0);
    let t = std::time::Instant::now();
    let (mut ana, mut bruno) = joined(ana, rb.clone());
    let status = |f: &Friend| f.c.live().unwrap().share.as_ref().unwrap().status.clone();
    settle(&mut ana, &mut bruno);
    println!("LOOK the first house came: {:.1} s with the streets, {:?}", t.elapsed().as_secs_f32(), status(&bruno));
    let there = |r: &Roots, f: &str| r.content.join("Sceneryobjects").join(f).is_file();
    for f in ["casa1.sco", "model/casa1.cfg", "model/casa1.x", "texture/casa1_frente.png", "texture/WinterSnow/casa1_frente.png"] {
        assert!(there(&rb, &format!("Casas del Oeste/{f}")), "{f}");
    }
    assert!(!there(&rb, "Casas del Oeste/texture/casa1_frente.png.cfg"));
    assert_eq!(std::fs::read_to_string(his.join("casa1_frente.png.cfg")).unwrap(), "his");
    let all = |r: &Roots, f: &str| std::fs::read_dir(r.content.join("Sceneryobjects").join(f)).map(|d| d.count()).unwrap_or(0);
    assert_eq!(all(&rb, "Casas del Oeste/model"), 2, "the houses nobody placed stay where they are");
    assert_eq!(status(&bruno).missing, ["Sceneryobjects\\Nadie\\nada.sco"]);
    assert_eq!((status(&ana).missing, status(&bruno).mods_came), (vec!["Sceneryobjects\\Nadie\\nada.sco".to_string()], 1));

    // Bruno places a shop of his, Ana another house: each comes to the other
    place(&mut bruno, "Sceneryobjects\\Negocios\\local1.sco", 115.0, 172.0);
    place(&mut ana, "Sceneryobjects\\Casas del Oeste\\casa2.sco", 134.0, 172.0);
    let t = std::time::Instant::now();
    settle(&mut ana, &mut bruno);
    println!("LOOK one of each: {:.1} s, Ana {:?}, Bruno {:?}", t.elapsed().as_secs_f32(), status(&ana), status(&bruno));
    assert!(there(&ra, "Negocios/local1.sco") && there(&ra, "Negocios/texture/local1_frente.png") && !there(&ra, "Negocios/local2.sco"));
    assert!(there(&rb, "Casas del Oeste/casa2.sco") && !there(&rb, "Casas del Oeste/casa3.sco"));
    // the same bytes as at whoever has it
    for f in ["Negocios/local1.sco", "Negocios/model/local1.x", "Negocios/texture/local1_frente.png"] {
        assert!(std::fs::read(ra.content.join("Sceneryobjects").join(f)).unwrap() == std::fs::read(rb.omsi.join("Sceneryobjects").join(f)).unwrap(), "{f}");
    }
    // and both are told to read them (the app draws them then)
    for (f, name) in [(&ana, "local1.sco"), (&bruno, "casa1.sco"), (&bruno, "casa2.sco")] {
        assert!(f.came.iter().any(|(p, new)| *new && p.ends_with(name)), "{name}");
    }
    for f in [&mut ana, &mut bruno] {
        for o in ["Sceneryobjects\\Negocios\\local1.sco", "Sceneryobjects\\Casas del Oeste\\casa1.sco", "Sceneryobjects\\Casas del Oeste\\casa2.sco"] {
            assert!(f.a.object_wait(o, 5000).is_some(), "{o}");
        }
    }
    if let Ok(out) = std::env::var("LOOK_OUT") {
        for (f, dir, name) in [(&mut ana, &d, "ana"), (&mut bruno, &far, "bruno")] {
            f.ed.set_tool(Tool::Select);
            super::look_tests::look(&mut f.ed, &mut f.a, dir, &format!("{out}/mods_{name}.png"), DVec3::new(123.0, 176.0, 3.0), 48.0, 8.0, 20.0, 12.0);
        }
        crate::i18n::set(crate::i18n::from_code("es"));
        bruno.c.open = true;
        super::look_tests::look_ui(&format!("{out}/mods_ventana.png"), 760, 420, |ctx| crate::ui_collab::window(ctx, &mut bruno.c, &mut bruno.ed, Some(&rb)));
    }
    let _ = std::fs::remove_dir_all(d);
}
