use super::*;

fn way(id: i64, nodes: &[i64], pts: &[(f64, f64)], tags: &[(&str, &str)]) -> rn::Way {
    rn::Way { id, nodes: nodes.to_vec(), pts: pts.iter().map(|p| DVec2::new(p.0, p.1)).collect(), tags: tags.iter().map(|t| (t.0.to_string(), t.1.to_string())).collect() }
}

/// An avenue and two streets across it, 200 m by 200 m.
fn found() -> Found {
    let ways = vec![
        way(1, &[1, 2, 3, 4], &[(0., 100.), (60., 100.), (140., 100.), (200., 100.)], &[("highway", "secondary"), ("name", "Avenida Callao")]),
        way(2, &[5, 2, 6], &[(60., 0.), (60., 100.), (60., 200.)], &[("highway", "residential"), ("name", "Stevenson")]),
        way(3, &[7, 3, 8], &[(140., 0.), (140., 100.), (140., 200.)], &[("highway", "residential"), ("name", "Vinara"), ("surface", "asphalt")]),
    ];
    Found { ways, clip: (DVec2::ZERO, DVec2::splat(200.0)), region: rn::Region::Argentina, ..Default::default() }
}

fn row<'a>(rows: &'a [Row], name: &str) -> &'a Row {
    rows.iter().find(|r| r.name == name).unwrap_or_else(|| panic!("no {name}"))
}

#[test]
fn what_is_seen_and_what_is_set_by_hand_goes_into_the_streets() {
    let mut f = found();
    // Stevenson of earth, five metres and a half wide; the avenue with a boulevard
    let colour = |p: DVec2| -> Option<[u8; 3]> {
        Some(if (p.y - 100.0).abs() < 1.6 { [158, 138, 114] } else if (p.y - 100.0).abs() < 9.5 { [80, 77, 67] } else if (p.x - 60.0).abs() < 2.75 { [164, 138, 100] } else if (p.x - 140.0).abs() < 4.0 { [82, 80, 70] } else { [96, 104, 62] })
    };
    look(&mut f, &colour, &|_| true);
    assert_eq!(f.seen.len(), 3);
    let (d, rows) = design(&f, &Default::default(), 1);
    assert_eq!(d.layout.junctions.len(), 2);
    let a = row(&rows, "Avenida Callao");
    assert!(a.from == From::Picture && (a.boulevard - 3.2).abs() < 1.0 && (a.width - 15.8).abs() < 1.6, "{a:?}");
    let s = row(&rows, "Stevenson");
    assert!(s.paved == Paving::Earth && s.walk > 1.0, "{s:?}");
    assert!((row(&rows, "Vinara").width - 8.0).abs() < 0.9, "{:?}", row(&rows, "Vinara"));
    // put right by hand
    let mut edits: BTreeMap<String, Edit> = BTreeMap::new();
    edits.insert(s.key.clone(), Edit { ways: s.ways.clone(), width: Some(7.5), paved: Some(Paving::Concrete), walk: Some(2.5), tiles: Some(Tiles::Cement), ..Default::default() });
    let v = row(&rows, "Vinara");
    edits.insert(v.key.clone(), Edit { ways: v.ways.clone(), off: true, ..Default::default() });
    let (d, rows) = design(&f, &edits, 1);
    let s = row(&rows, "Stevenson");
    assert!(s.from == From::Hand && s.paved == Paving::Concrete && s.tiles == Tiles::Cement && (s.walk - 2.5).abs() < 0.1 && (s.width - 7.5).abs() < 0.3, "{s:?}");
    assert!(!rows.iter().any(|r| r.name == "Vinara") && d.layout.junctions.len() == 1);
}

#[test]
fn a_zone_cuts_the_streets_and_leaves_those_the_map_has() {
    let zone = Zone::new(DVec2::new(20.0, 40.0), DVec2::new(180.0, 160.0), DVec2::X);
    let mut next = -10;
    let pts = [DVec2::new(0.0, 100.0), DVec2::new(100.0, 100.0), DVec2::new(200.0, 100.0)];
    let p = parts(&[1, 2, 3], &pts, &|p| zone.holds(p), None, &mut next);
    assert_eq!(p.kept.len(), 1);
    assert_eq!(p.kept[0].0, vec![-11, 2, -12]);
    assert!((p.kept[0].1[0].x - 20.0).abs() < 2.1 && (p.kept[0].1[2].x - 180.0).abs() < 2.1 && p.edge.len() == 2);
    // the map has the first half of it, and a street across it, which takes nothing
    let have = Grid::new(&[vec![DVec2::new(-5.0, 101.5), DVec2::new(90.0, 101.5)], vec![DVec2::new(150.0, 0.0), DVec2::new(150.0, 200.0)]]);
    let p = parts(&[1, 2, 3], &pts, &|_| true, Some(&have), &mut next);
    assert!(p.covered && p.kept.len() == 1 && p.met.len() == 1, "{:?} {:?}", p.kept, p.met);
    assert!((p.kept[0].1[0].x - 92.0).abs() < 7.5, "{:?}", p.kept);
    // all of it
    let have = Grid::new(&[pts.to_vec()]);
    assert!(parts(&[1, 2, 3], &pts, &|_| true, Some(&have), &mut next).kept.is_empty());
}
