//! The generator's Argentine streets, made from photographs: they lay, join and load, and
//! (`LOOK_OUT=dir`) are drawn to look at beside what was made before.

use super::median_tests::settle;
use super::*;
use openmapper_roadnet as rn;

fn way(id: i64, nodes: &[i64], pts: &[(f64, f64)], tags: &[(&str, &str)]) -> rn::Way {
    rn::Way { id, nodes: nodes.to_vec(), pts: pts.iter().map(|p| DVec2::new(p.0, p.1)).collect(), tags: tags.iter().map(|t| (t.0.to_string(), t.1.to_string())).collect() }
}

/// A few blocks of a neighbourhood: an avenue, a street of asphalt, one of concrete, one of
/// earth, a boulevard.
pub(crate) fn blocks(region: rn::Region) -> rn::Input {
    let ys = [("Avenida Eva Peron", 60.0), ("Los Alamos", 160.0), ("Carlos Casares", 250.0)];
    let xs = [("Polledo", 90.0), ("Pola", 200.0), ("Conde", 310.0), ("Boulevard", 440.0)];
    let mut ways = Vec::new();
    let node = |i: usize, j: usize| (i * 10 + j + 100) as i64;
    for (j, (name, y)) in ys.iter().enumerate() {
        let mut nodes = vec![1 + j as i64];
        let mut pts = vec![(5.0, *y)];
        for (i, (_, x)) in xs.iter().enumerate() {
            nodes.push(node(i, j));
            pts.push((*x, *y));
        }
        nodes.push(11 + j as i64);
        pts.push((595.0, *y));
        let tags: &[(&str, &str)] = match j {
            0 => &[("highway", "primary"), ("lanes", "4")],
            1 => &[("highway", "residential"), ("surface", "asphalt")],
            _ => &[("highway", "residential"), ("surface", "concrete:plates")],
        };
        ways.push(way(1 + j as i64, &nodes, &pts, &[tags, &[("name", name)]].concat()));
    }
    for (i, (name, x)) in xs.iter().enumerate() {
        let nodes: Vec<i64> = std::iter::once(21 + i as i64).chain((0..3).map(|j| node(i, j))).chain([31 + i as i64]).collect();
        let pts: Vec<(f64, f64)> = std::iter::once((*x, 5.0)).chain(ys.iter().map(|y| (*x, y.1))).chain([(*x, 295.0)]).collect();
        let tags: &[(&str, &str)] = match i {
            0 => &[("highway", "residential"), ("surface", "dirt")],
            1 => &[("highway", "residential"), ("surface", "asphalt"), ("oneway", "yes")],
            2 => &[("highway", "residential"), ("surface", "sett")],
            _ => &[("highway", "secondary"), ("lanes", "4"), ("oa:median", "4")],
        };
        ways.push(way(20 + i as i64, &nodes, &pts, &[tags, &[("name", name)]].concat()));
    }
    rn::Input { ways, clip: rn::geom::Bbox { min: DVec2::ZERO, max: DVec2::new(600., 300.) }, region, ..Default::default() }
}

pub(super) fn built(tag: &str, input: &rn::Input, photos: bool) -> (Editor, Assets, std::path::PathBuf, DesignReport) {
    let (mut ed, mut a, d) = super::aim_tests::net(tag, &[]);
    let pic = |n: &str, c: [u8; 3], cell: u32| {
        let p = d.join(n);
        image::RgbImage::from_fn(256, 256, |x, y| {
            let k = ((x * 7919 + y * 104729) % 23) as i32 - 11;
            let line = cell > 0 && (x % cell < 2 || y % cell < 2);
            image::Rgb(c.map(|v| (v as i32 + k - if line { 40 } else { 0 }).clamp(0, 255) as u8))
        })
        .save(&p)
        .unwrap();
        p
    };
    let looks = DesignLooks { asphalt: pic("a.png", [74, 74, 78], 0), paving: pic("p.png", [128, 126, 124], 32), grass: Some(pic("g.png", [78, 98, 52], 0)), sett: Some(pic("s.png", [104, 100, 96], 16)), gravel: None, concrete: None, path: String::new(), photos, own: Vec::new() };
    let design = rn::design(input, &rn::Options { paths: false, props: false });
    let roots = a.roots();
    let t = std::time::Instant::now();
    let rep = ed.build_design(&mut a, &roots, &design, &looks);
    println!("LOOK {tag}: {} types in {:.1} s", rep.types, t.elapsed().as_secs_f32());
    settle(&mut ed, &mut a);
    settle(&mut ed, &mut a);
    (ed, a, d, rep)
}

#[test]
fn argentine_streets_are_made_from_photographs() {
    let look = std::env::var("LOOK_OUT").ok();
    for (tag, region, photos) in [("antes", rn::Region::Generic, false), ("ahora", rn::Region::Argentina, true)] {
        if look.is_none() && !photos {
            continue;
        }
        let (mut ed, mut a, d, rep) = built(&format!("photost{tag}"), &blocks(region), photos);
        assert!(rep.problems.is_empty(), "{:?}", rep.problems);
        assert_eq!(rep.junctions, 12, "{tag}");
        if photos {
            // every picture a road or a junction names is there, and is one of ours
            let tex = d.join("content/Splines/openMapper/texture");
            let mut n = 0;
            for f in std::fs::read_dir(d.join("content/Splines/openMapper")).unwrap().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "sli")) {
                let t = String::from_utf8_lossy(&std::fs::read(&f).unwrap()).to_string();
                for w in t.lines().zip(t.lines().skip(1)).filter(|(k, _)| k.trim() == "[texture]").map(|w| w.1.trim().to_string()) {
                    if w.starts_with("oa_") {
                        assert!(omsi_texture::decode_file(&tex.join(&w)).is_ok(), "{w}");
                        n += 1;
                    }
                }
            }
            assert!(n > 8, "{n}");
            let made: std::collections::HashSet<String> = std::fs::read_dir(&tex).unwrap().flatten().map(|e| e.file_name().to_string_lossy().to_string()).collect();
            for s in ["asfalto_viejo", "hormigon", "adoquin", "tierra"] {
                assert!(made.iter().any(|m| m.starts_with(&format!("oa_{s}_"))), "{s}: {made:?}");
            }
        }
        if let Some(out) = &look {
            let to = |n: &str| format!("{out}/calle_{n}_{tag}.png");
            let mut see = |n: &str, at: DVec3, far, yaw, pitch| super::look_tests::look(&mut ed, &mut a, &d, &to(n), at, far, yaw, pitch, 12.0);
            see("arriba", DVec3::new(270., 150., 0.), 260.0, 0.0, 60.0);
            see("asfalto", DVec3::new(222., 160., 1.0), 26.0, 75.0, 14.0);
            see("avenida", DVec3::new(330., 60., 1.0), 34.0, 78.0, 16.0);
            see("hormigon", DVec3::new(250., 250., 1.0), 26.0, 80.0, 14.0);
            see("tierra", DVec3::new(90., 110., 1.0), 28.0, 5.0, 16.0);
            see("adoquin", DVec3::new(310., 205., 1.0), 26.0, 5.0, 16.0);
            see("boulevard", DVec3::new(440., 110., 1.0), 40.0, 8.0, 18.0);
            see("cruce", DVec3::new(200., 160., 0.0), 45.0, 40.0, 35.0);
        }
        let _ = std::fs::remove_dir_all(d);
    }
}

/// New streets run into one the map has already: they are joined to it, nothing is laid over
/// it, and one undo takes all of them away.
#[test]
fn new_streets_join_the_one_the_map_has() {
    use crate::mapgen::streets::Found;
    let (mut ed, mut a, d) = super::aim_tests::net("photojoin", &[(true, [(20., 160.), (580., 160.)])]);
    let count = |ed: &Editor| ed.doc.as_ref().unwrap().tiles.values().map(|t| t.tile.splines.iter().filter(|s| !s.deleted).count()).sum::<usize>();
    let before = count(&ed);
    // (the map's own street is Los Alamos: way 2 left out, its corners the joins)
    let mut i = blocks(rn::Region::Argentina);
    i.ways.retain(|w| w.id != 2);
    let f = Found { joins: vec![DVec2::new(90., 160.), DVec2::new(200., 160.), DVec2::new(310., 160.), DVec2::new(440., 160.)], ways: i.ways.clone(), clip: (i.clip.min, i.clip.max), region: i.region, ..Default::default() };
    let (design, _) = crate::mapgen::streets::design(&f, &Default::default(), 1);
    let pic = d.join("asph.png");
    let looks = DesignLooks { asphalt: pic.clone(), paving: pic, grass: None, sett: None, gravel: None, concrete: None, path: String::new(), photos: true, own: Vec::new() };
    let roots = a.roots();
    let rep = crate::ui_streets::build(&mut ed, &mut a, &roots, &f, &design, &looks);
    settle(&mut ed, &mut a);
    settle(&mut ed, &mut a);
    assert!(rep.junctions >= 12, "{} {:?}", rep.junctions, rep.problems);
    if let Ok(out) = std::env::var("LOOK_OUT") {
        ed.right_click();
        ed.set_tool(Tool::Select);
        super::look_tests::look(&mut ed, &mut a, &d, &format!("{out}/calle_union.png"), DVec3::new(200., 160., 0.0), 48.0, 40.0, 35.0, 12.0);
        super::look_tests::look(&mut ed, &mut a, &d, &format!("{out}/calle_union2.png"), DVec3::new(270., 150., 0.), 260.0, 0.0, 60.0, 12.0);
    }
    // the map's street is there from end to end still, cut only at its corners
    for x in [40., 150., 260., 370., 520.] {
        let n = ed.doc.as_ref().unwrap().tiles.iter().flat_map(|(k, t)| t.tile.splines.iter().filter(|s| !s.deleted).map(move |s| (k, s))).filter(|(k, s)| {
            let c = omsi_geometry::SplineCurve::from_map(s, tile_origin(**k));
            (0..=40).any(|i| (c.point_at(s.length * i as f64 / 40.0).truncate() - DVec2::new(x, 160.)).length() < 3.0)
        }).count();
        assert_eq!(n, 1, "at {x}");
    }
    ed.undo();
    assert_eq!(count(&ed), before, "one step");
    let _ = std::fs::remove_dir_all(d);
}

/// A street gets the person's own road type of its lanes nearest to its width.
#[test]
fn own_road_types_are_used_where_they_fit() {
    let (mut ed, mut a, d, _) = built("photoown", &rn::Input { ways: Vec::new(), ..blocks(rn::Region::Argentina) }, true);
    let p = d.join("p.png");
    let mut rel = Vec::new();
    for (n, w, l) in [("Mi calle", 3.4f32, 1u8), ("Mi avenida", 3.4, 2), ("Mi autopista", 3.75, 3)] {
        let s = crate::road_maker::RoadSpec { name: n.into(), lanes_fwd: l, lanes_back: l, lane_width: w, footway: 2.0, roadway_tex: p.clone(), footway_tex: p.clone(), ..Default::default() };
        let r = s.write(&d.join("content")).unwrap();
        rel.push(OwnType::of(&r, &a.spline_wait(&r, 5000).unwrap()).unwrap());
    }
    assert_eq!(rel[1].lanes, (2, 2));
    assert!((rel[1].width - 13.6).abs() < 0.1, "{:?}", rel[1]);
    let design = rn::design(&blocks(rn::Region::Argentina), &rn::Options { paths: false, props: false });
    let looks = DesignLooks { asphalt: p.clone(), paving: p, photos: true, own: rel, ..Default::default() };
    let roots = a.roots();
    let rep = ed.build_design(&mut a, &roots, &design, &looks);
    assert!(rep.own > 10 && rep.types > 0, "{} own, {} made", rep.own, rep.types);
    let _ = std::fs::remove_dir_all(d);
}
