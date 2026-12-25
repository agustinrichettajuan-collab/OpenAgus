//! Real streets (OpenStreetMap, © its contributors, ODbL; traced by eye) along bus line 236
//! from Morón to Laferrere, drawn one after the other in several orders: whatever the order,
//! every street stays joined, whole and where it was drawn.

use super::tests::pocket_fixture;
use super::*;

type Line = &'static [(f64, f64)];

/// The roundabout Crucero General Belgrano (Eva Perón and Callao), 0.2374 m to a unit.
const RING: &[Line] = &[
    &[(555., 0.), (500., 130.), (430., 310.), (350., 480.), (300., 570.), (215., 690.), (130., 800.), (0., 940.)],
    &[(510., 968.), (535., 830.), (540., 700.), (550., 600.), (560., 520.), (578., 440.), (585., 340.), (600., 170.), (617., 0.)],
    &[(350., 480.), (356., 540.), (385., 585.), (425., 604.), (460., 606.), (505., 590.), (540., 555.), (560., 520.)],
    &[(1190., 0.), (960., 145.), (700., 300.), (650., 335.), (585., 350.), (530., 345.), (480., 335.), (440., 340.), (410., 355.)],
    &[(130., 800.), (285., 705.), (425., 604.)],
    &[(572., 485.), (640., 437.), (800., 330.), (1241., 30.)],
    &[(463., 606.), (490., 660.), (503., 720.), (503., 780.), (475., 968.)],
    &[(0., 12.), (497., 118.)],
    &[(0., 638.), (215., 690.)],
    &[(545., 675.), (1045., 727.)],
];

/// Rafael Castillo: Casares and Polledo, two grids meeting at a slant, 0.95 m to a unit.
pub(super) const CASTILLO: &[Line] = &[
    &[(395., 0.), (845., 405.), (1135., 650.), (1241., 750.)],
    &[(1241., 45.), (1035., 240.), (845., 405.), (670., 520.), (520., 625.), (385., 710.), (255., 820.), (130., 925.), (80., 968.)],
    &[(0., 30.), (310., 72.), (345., 85.), (500., 220.), (620., 330.), (770., 465.), (960., 640.), (1075., 745.), (1241., 900.)],
    &[(0., 175.), (290., 213.), (345., 222.), (490., 350.), (665., 510.), (780., 610.), (900., 725.), (1040., 850.)],
    &[(0., 318.), (230., 352.), (465., 383.)],
    &[(0., 462.), (245., 493.), (445., 520.), (540., 538.), (600., 590.), (720., 690.), (850., 800.), (960., 900.)],
    &[(0., 603.), (220., 637.), (330., 652.), (385., 710.), (450., 800.), (520., 910.)],
    &[(65., 30.), (10., 420.)],
    &[(185., 50.), (165., 185.), (120., 470.), (95., 620.), (65., 895.)],
    &[(320., 0.), (290., 213.), (245., 493.), (205., 770.), (255., 820.)],
    &[(400., 270.), (375., 370.), (350., 510.), (330., 652.)],
    &[(640., 190.), (465., 383.), (445., 520.), (520., 640.)],
    &[(850., 60.), (690., 260.), (555., 405.), (540., 538.)],
    &[(740., 320.), (605., 460.)],
    &[(350., 510.), (430., 680.)],
    &[(220., 637.), (320., 760.)],
    &[(480., 0.), (300., 190.)],
    &[(690., 0.), (430., 300.)],
    &[(1120., 10.), (905., 230.), (790., 355.)],
    &[(905., 455.), (710., 680.), (520., 895.)],
    &[(975., 515.), (830., 660.), (640., 870.)],
];

/// Laferrere station: six and seven streets at one place, 0.95 m to a unit.
pub(super) const LAFERRERE: &[Line] = &[
    &[(0., 680.), (345., 560.), (500., 500.), (610., 435.), (780., 325.), (890., 255.), (1080., 135.), (1241., 30.)],
    &[(0., 725.), (430., 580.), (530., 605.), (600., 570.), (680., 520.), (790., 455.), (870., 395.), (1060., 270.), (1150., 215.), (1160., 160.), (1241., 90.)],
    &[(0., 200.), (240., 230.), (415., 260.), (600., 290.), (780., 325.)],
    &[(870., 395.), (1241., 415.)],
    &[(470., 0.), (570., 95.), (680., 205.), (780., 325.)],
    &[(270., 0.), (600., 290.), (700., 377.)],
    &[(740., 135.), (780., 325.)],
    &[(700., 0.), (740., 135.), (870., 235.), (890., 255.)],
    &[(640., 10.), (415., 260.), (250., 410.), (30., 650.)],
    &[(480., 0.), (240., 230.), (0., 450.)],
    &[(880., 0.), (600., 290.), (470., 430.), (345., 560.)],
    &[(230., 0.), (40., 205.)],
    &[(110., 110.), (240., 230.), (370., 380.), (490., 504.)],
    &[(160., 0.), (300., 150.), (415., 260.), (525., 365.), (605., 438.)],
    &[(40., 205.), (260., 410.), (345., 560.)],
    &[(870., 395.), (880., 600.), (885., 830.), (890., 968.)],
    &[(870., 395.), (1090., 610.)],
    &[(870., 395.), (540., 700.), (420., 830.)],
    &[(1130., 350.), (880., 600.), (620., 870.)],
    &[(1241., 480.), (1090., 610.), (885., 830.), (760., 968.)],
    &[(780., 478.), (880., 600.), (1130., 790.)],
    &[(690., 514.), (840., 650.), (1050., 870.)],
    &[(580., 580.), (730., 725.), (885., 830.)],
];

/// What came of a net of streets.
#[derive(Debug, Default)]
pub(super) struct Report {
    pub plates: usize,
    /// Road ends that lie neither at a plate nor where a street was drawn to end.
    pub loose: usize,
    /// Metres of street gone: no road and no plate over them.
    pub gone: f64,
    /// Metres of road that lie off the way they were drawn.
    pub astray: f64,
    /// Square metres of plate away from every street (more than a corner's rounding).
    pub spill: f64,
    /// Plates made of roads run together, and lanes in them that stop short or are missing.
    pub merged: usize,
    pub broken: usize,
    /// Metres of road that run on over a plate, crossed without being joined.
    pub over: f64,
    /// Parts the net fell into.
    pub parts: usize,
}

fn along(pts: &[DVec2]) -> Vec<DVec2> {
    crate::osm::segments(pts, crate::osm::Class::Street).iter().flat_map(|s| { let n = s.length.ceil().max(1.0) as usize; (0..=n).map(|i| s.point(s.length * i as f64 / n as f64)).collect::<Vec<_>>() }).collect()
}

/// The streets in metres; an end traced beside another street put onto it, as the tool's
/// snapping does (the corners of a street are rounded, so its line runs inside them).
pub(super) fn world(net: &[Line], scale: f64) -> Vec<Vec<DVec2>> {
    let mut out: Vec<Vec<DVec2>> = net.iter().map(|l| l.iter().map(|p| DVec2::new(20.0 + p.0 * scale, 20.0 + (970.0 - p.1) * scale)).collect()).collect();
    for i in 0..out.len() {
        for end in [0, out[i].len() - 1] {
            let p = out[i][end];
            // (the map's edge: the street goes on)
            let (x, y) = net[i][end];
            if x <= 0.0 || x >= 1241.0 || y <= 0.0 || y >= 968.0 {
                continue;
            }
            let near = (0..out.len()).filter(|j| *j != i).flat_map(|j| along(&out[j])).min_by(|a, b| (*a - p).length().total_cmp(&(*b - p).length())).unwrap();
            if (near - p).length() < 14.0 {
                out[i][end] = near;
            }
        }
    }
    out
}

pub(crate) fn begin(tag: &str) -> (Editor, Assets, std::path::PathBuf) {
    let (mut assets, dir, plain, _) = pocket_fixture(tag);
    let mut doc = crate::selection::tests::flat_map(1);
    let tile = doc.tiles[&(0, 0)].clone();
    for x in 0..5 {
        for y in 0..4 {
            doc.tiles.insert((x, y), tile.clone());
        }
    }
    doc.dir = dir.join("content").join("maps").join("Line236");
    let mut ed = Editor::default();
    ed.content_dir = Some(dir.join("content"));
    ed.open(doc);
    ed.set_tool(Tool::Roads);
    ed.road_type = Some(plain.clone());
    assets.spline_wait(&plain, 5000);
    (ed, assets, dir)
}

/// The street as the Roads tool lays it: its pieces through the points, joined as a click does.
pub(crate) fn draw(ed: &mut Editor, a: &mut Assets, pts: &[DVec2]) {
    let rel = ed.road_type.clone().unwrap();
    let half = a.spline(&rel).unwrap().half_width as f64;
    let segs = crate::osm::segments(pts, crate::osm::Class::Street);
    ed.lay_drawn(a, &rel, &segs, half);
    ed.tick(a, 0.0, false);
}

pub(super) fn report(ed: &Editor, d: &std::path::Path, streets: &[Vec<DVec2>], half: f64) -> Report {
    let doc = ed.doc.as_ref().unwrap();
    let lines: Vec<Vec<DVec2>> = streets.iter().map(|p| crate::osm::segments(p, crate::osm::Class::Street).iter().flat_map(|s| { let n = (s.length / 2.0).ceil().max(1.0) as usize; (0..=n).map(|i| s.point(s.length * i as f64 / n as f64)).collect::<Vec<_>>() }).collect()).collect();
    let off = |p: DVec2| lines.iter().flat_map(|l| l.windows(2)).map(|w| roads::dist_to_segment(p, w[0], w[1])).fold(f64::MAX, f64::min);
    let mut r = Report::default();
    let mut tris: Vec<[DVec2; 3]> = Vec::new();
    let mut joints: Vec<(usize, DVec2)> = Vec::new();
    for (k, t) in &doc.tiles {
        for o in t.tile.objects.iter().filter(|o| is_own_junction(&o.file)) {
            let f = omsi_cfg::resolve_path(&d.join("content"), &o.file);
            let x = std::fs::read_to_string(f.with_file_name("model").join(f.file_name().unwrap()).with_extension("x")).unwrap();
            let body = x[x.find("Mesh {").unwrap() + 6..].trim_start();
            let mut l = body.lines();
            let n: usize = l.next().unwrap().trim().trim_end_matches(';').parse().unwrap();
            let m = object_matrix(DVec3::ZERO, o.rot);
            let at = tile_origin(*k) + DVec2::new(o.pos[0], o.pos[1]);
            let v: Vec<DVec2> = l.by_ref().take(n).map(|l| { let v: Vec<f32> = l.trim().trim_end_matches([',', ';']).split(';').filter_map(|v| v.trim().parse().ok()).collect(); m.transform_point3(Vec3::new(v[0], v[2], 0.0)).as_dvec3().truncate() + at }).collect();
            let nf: usize = l.next().unwrap().trim().trim_end_matches(';').parse().unwrap();
            for l in l.take(nf) {
                let q: Vec<usize> = l.trim().trim_end_matches([',', ';']).split(';').nth(1).unwrap().split(',').filter_map(|v| v.trim().parse().ok()).collect();
                tris.push([v[q[0]], v[q[1]], v[q[2]]]);
            }
            let sco = omsi_scenery::SceneryObject::load(&f).unwrap();
            // (the lanes through one made of roads run together: each from one road's end to
            // another's without a break, and out of every road's end)
            if crate::junction::merged::is_merged(&f) {
                let ends: Vec<DVec2> = sco.spline_helpers.iter().map(|h| DVec2::new(h.x as f64, h.z as f64)).collect();
                let at_end = |p: DVec2| (0..ends.len()).min_by(|a, b| (ends[*a] - p).length().total_cmp(&(ends[*b] - p).length())).filter(|e| (ends[*e] - p).length() < half);
                let mut from: std::collections::HashSet<usize> = Default::default();
                let mut at: Option<DVec2> = None;
                for p in sco.paths.iter().filter(|p| p.kind == 0) {
                    let s = Seg { start: DVec2::new(p.start[0] as f64, p.start[1] as f64), heading: p.end[0] as f64, length: p.end[2] as f64, radius: p.end[1] as f64 };
                    if at.is_none_or(|a| (a - s.start).length() > 0.1) {
                        r.broken += usize::from(at.is_some_and(|a| at_end(a).is_none())) + usize::from(at_end(s.start).is_none());
                        from.extend(at_end(s.start));
                    }
                    at = Some(s.end());
                }
                r.broken += usize::from(at.is_none_or(|a| at_end(a).is_none())) + (ends.len() - from.len());
                r.merged += 1;
                if r.broken > 0 && std::env::var("RING_DUMP").is_ok() { println!("   lanes {} at {:.0?} ends {:.0?} from {from:?}", r.broken, tile_origin(*k) + DVec2::new(o.pos[0], o.pos[1]), ends); }
            }
            for h in &sco.spline_helpers {
                joints.push((r.plates, m.transform_point3(Vec3::new(h.x, h.z, 0.0)).as_dvec3().truncate() + at));
            }
            r.plates += 1;
        }
    }
    let spill = |t: &[DVec2; 3]| ((t[1] - t[0]).perp_dot(t[2] - t[0]) * 0.5).abs();
    // (kerb faces stand upright: from above they are lines, that hold nothing)
    tris.retain(|t| spill(t) > 1e-3);
    r.spill = tris.iter().filter(|t| off((t[0] + t[1] + t[2]) / 3.0) > half + 7.0).map(spill).sum();
    let mut cover: Vec<(DVec2, DVec2)> = Vec::new();
    let mut ends: Vec<(usize, DVec2)> = Vec::new();
    let all: Vec<(TileKey, &MapSpline)> = doc.tiles.iter().flat_map(|(k, t)| t.tile.splines.iter().filter(|s| !s.deleted).map(|s| (*k, s))).collect();
    let mut up: Vec<usize> = (0..all.len() + r.plates).collect();
    fn root(up: &mut [usize], mut i: usize) -> usize { while up[i] != i { up[i] = up[up[i]]; i = up[i]; } i }
    // (where a street was drawn to end by itself, on no other)
    let ends_drawn: Vec<DVec2> = (0..lines.len()).flat_map(|i| [lines[i][0], *lines[i].last().unwrap()].map(|p| (i, p))).filter(|(i, p)| !lines.iter().enumerate().any(|(j, l)| j != *i && l.windows(2).any(|w| roads::dist_to_segment(*p, w[0], w[1]) < 3.0))).map(|x| x.1).collect();
    for (i, (k, s)) in all.iter().enumerate() {
        let c = omsi_geometry::SplineCurve::from_map(s, tile_origin(*k));
        let n = (s.length / 2.0).ceil().max(1.0) as usize;
        let p: Vec<DVec2> = (0..=n).map(|i| c.point_at(s.length * i as f64 / n as f64).truncate()).collect();
        r.astray += p.windows(2).filter(|w| off((w[0] + w[1]) * 0.5) > 1.5).map(|w| (w[1] - w[0]).length()).sum::<f64>();
        for (id, q) in [(s.prev_id, p[0]), (s.next_id, p[n])] {
            if let Some(j) = all.iter().position(|x| x.1.id == id) {
                let (a, b) = (root(&mut up, i), root(&mut up, j));
                up[a] = b;
            }
            if id == 0 { ends.push((i, q)); }
        }
        cover.extend(p.windows(2).map(|w| (w[0], w[1])));
    }
    for (i, q) in ends {
        let mut held = false;
        for (j, h) in &joints {
            if (*h - q).length() < 0.6 {
                let (a, b) = (root(&mut up, i), root(&mut up, all.len() + j));
                up[a] = b;
                held = true;
            }
        }
        if !held && !ends_drawn.iter().any(|e| (*e - q).length() < 2.0) {
            r.loose += 1;
            if std::env::var("RING_DUMP").is_ok() { println!("   loose at {:.0} {:.0}", q.x, q.y); }
        }
    }
    r.parts = (0..up.len()).map(|i| root(&mut up, i)).collect::<std::collections::HashSet<_>>().len();
    let inside = |p: DVec2, t: &[DVec2; 3]| { let s = |a: DVec2, b: DVec2| (b - a).perp_dot(p - a); let (x, y, z) = (s(t[0], t[1]), s(t[1], t[2]), s(t[2], t[0])); (x >= -1e-6 && y >= -1e-6 && z >= -1e-6) || (x <= 1e-6 && y <= 1e-6 && z <= 1e-6) };
    for c in &cover {
        let m = (c.0 + c.1) * 0.5;
        if tris.iter().any(|t| inside(m, t)) {
            r.over += (c.1 - c.0).length();
            if std::env::var("RING_DUMP").is_ok() { println!("   over at {:.0} {:.0}", m.x, m.y); }
        }
    }
    for l in &lines {
        for w in l.windows(2) {
            let m = (w[0] + w[1]) * 0.5;
            if !cover.iter().any(|c| (c.0 - m).length() < 8.0 && roads::dist_to_segment(m, c.0, c.1) < 1.5) && !tris.iter().any(|t| inside(m, t)) {
                r.gone += (w[1] - w[0]).length();
            }
        }
    }
    if let Ok(out) = std::env::var("RING_DUMP") {
        let _ = std::fs::create_dir_all(&out);
        let tag = d.file_name().unwrap().to_string_lossy().split('-').skip(2).take(1).collect::<String>();
        let mut txt = String::new();
        for t in &tris { txt += &format!("T {} {} {} {} {} {}\n", t[0].x, t[0].y, t[1].x, t[1].y, t[2].x, t[2].y); }
        for c in &cover { txt += &format!("C {} {} {} {}\n", c.0.x, c.0.y, c.1.x, c.1.y); }
        for l in &lines { for w in l.windows(2) { txt += &format!("L {} {} {} {}\n", w[0].x, w[0].y, w[1].x, w[1].y); } }
        std::fs::write(format!("{out}/{tag}.txt"), txt).unwrap();
    }
    r
}

fn with_length(l: &[DVec2]) -> Vec<(DVec2, f64)> {
    let mut at = 0.0;
    l.iter().enumerate().map(|(i, p)| { if i > 0 { at += (*p - l[i - 1]).length(); } (*p, at) }).collect()
}

#[test]
fn line_236_is_joined_whatever_the_order() {
    let mut bad = Vec::new();
    for (name, net, scale) in [("ring", RING, 0.2374), ("castillo", CASTILLO, 0.95), ("laferrere", LAFERRERE, 0.95)] {
        let streets = world(net, scale);
        // (as many separate nets as were drawn: a street across a railway is one by itself)
        let islands = {
            let mut up: Vec<usize> = (0..streets.len()).collect();
            for i in 0..streets.len() {
                for j in 0..streets.len() {
                    let touch = i != j && (streets[i].iter().any(|p| streets[j].windows(2).any(|w| roads::dist_to_segment(*p, w[0], w[1]) < 3.0)) || !crate::junction::crossings(&with_length(&streets[i]), &with_length(&streets[j])).is_empty());
                    if touch {
                        let (a, b) = (up[i], up[j]);
                        up.iter_mut().filter(|u| **u == a).for_each(|u| *u = b);
                    }
                }
            }
            up.into_iter().collect::<std::collections::HashSet<_>>().len()
        };
        for order in 0..3 {
            let mut o: Vec<usize> = (0..streets.len()).collect();
            match order {
                1 => o.reverse(),
                2 => o.sort_by_key(|i| (i * 7 + 3) % streets.len().max(8)),
                _ => {}
            }
            let (mut ed, mut a, d) = begin(&format!("{name}{order}"));
            for i in o {
                draw(&mut ed, &mut a, &streets[i]);
            }
            for _ in 0..5 { a.poll(); ed.tick(&mut a, 0.0, false); }
            let half = a.spline(ed.road_type.as_deref().unwrap()).unwrap().half_width as f64;
            let r = report(&ed, &d, &streets, half);
            println!("236 {name} {order}: {} plates ({} merged, {} lanes broken), {} loose, {:.0} m gone, {:.0} m astray, {:.0} m2 spill, {:.0} m over, {} parts", r.plates, r.merged, r.broken, r.loose, r.gone, r.astray, r.spill, r.over, r.parts);
            // (gone: one street drawn a dozen metres past another, too short for a junction,
            // comes out as a bend)
            if r.loose > 0 || r.broken > 0 || r.over > 4.0 || r.gone > 30.0 || r.astray > 10.0 || r.spill > 30.0 || r.parts > islands { bad.push(format!("{name}{order}")); }
            let _ = std::fs::remove_dir_all(d);
        }
    }
    assert!(bad.is_empty(), "{bad:?}");
}

/// The junctions of a zone made again, all at once: as good as when drawn, whether they know
/// their roads or were made before junctions kept them; and one undo takes it back.
#[test]
fn the_junctions_of_a_zone_are_made_again() {
    let mut bad = Vec::new();
    for (name, net, scale, at, r) in [("ring", RING, 0.2374, DVec2::new(150.0, 140.0), 90.0), ("castillo", CASTILLO, 0.95, DVec2::new(450.0, 450.0), 150.0), ("laferrere", LAFERRERE, 0.95, DVec2::new(820.0, 600.0), 150.0)] {
        for forget in [false, true] {
            let streets = world(net, scale);
            let (mut ed, mut a, d) = begin(&format!("again{name}{forget}"));
            for s in &streets {
                draw(&mut ed, &mut a, s);
            }
            for _ in 0..5 { a.poll(); ed.tick(&mut a, 0.0, false); }
            if forget {
                // (the ordinary ones only: the others are new with the roads they keep)
                for f in std::fs::read_dir(d.join("content/Sceneryobjects/openMapper/Line236")).unwrap().flatten().map(|f| f.path()).filter(|f| f.extension().is_some_and(|e| e == "sco")) {
                    let t = std::fs::read(&f).unwrap();
                    let t: Vec<u8> = t.split_inclusive(|b| *b == b'\n').filter(|l| !String::from_utf8_lossy(l).contains("openMapper drawn:")).flatten().copied().collect();
                    std::fs::write(&f, t).unwrap();
                }
            }
            let state = |ed: &Editor| { let mut v: Vec<String> = ed.doc.as_ref().unwrap().tiles.iter().flat_map(|(k, t)| t.tile.splines.iter().filter(|s| !s.deleted).map(move |s| format!("{k:?} {} {:.2} {:.2}", s.id, s.pos[0], s.length)).chain(t.tile.objects.iter().map(move |o| format!("{k:?} o{} {}", o.id, o.file)))).collect(); v.sort(); v };
            let was = state(&ed);
            let half = a.spline(ed.road_type.as_deref().unwrap()).unwrap().half_width as f64;
            let before = report(&ed, &d, &streets, half);
            let made = ed.remake_junctions(&mut a, at, r);
            for _ in 0..5 { a.poll(); ed.tick(&mut a, 0.0, false); }
            let now = report(&ed, &d, &streets, half);
            println!("again {name} forget {forget}: {made} made; before {before:?}; now {now:?}");
            // (roads guessed from the arms alone: one that ran into another at a sharp angle may be
            // left short of it)
            if made == 0 || now.loose > before.loose + usize::from(forget) || now.gone > before.gone + 4.0 || now.astray > before.astray + 8.0 || now.spill > 30.0 || now.over > before.over + 4.0 || now.parts > before.parts {
                bad.push(format!("{name} {forget}"));
            }
            ed.undo();
            if state(&ed) != was { bad.push(format!("{name} {forget} undone")); }
            let _ = std::fs::remove_dir_all(d);
        }
    }
    assert!(bad.is_empty(), "{bad:?}");
}

/// The guide shows a junction where the road being drawn crosses one, and one of both where two
/// streets are too close for one each; and the click makes as many.
#[test]
fn the_guide_shows_the_junctions_a_click_makes() {
    for (apart, groups) in [(60.0, 2), (18.0, 1)] {
        let (mut ed, mut a, d) = begin(&format!("guide{apart}"));
        for x in [100.0, 100.0 + apart] {
            draw(&mut ed, &mut a, &[DVec2::new(x, 40.0), DVec2::new(x, 200.0)]);
        }
        let pts = [DVec2::new(40.0, 120.0), DVec2::new(240.0, 120.0)];
        ed.road_plan = Some((crate::osm::segments(&pts, crate::osm::Class::Street), 0.0, 0.0, None));
        let seen = ed.junctions_ahead(&mut a);
        assert_eq!((seen.len(), seen.iter().map(|g| g.len()).sum::<usize>()), (groups, 2), "{apart} m apart: {seen:?}");
        ed.road_plan = None;
        draw(&mut ed, &mut a, &pts);
        assert_eq!(ed.own_plates().len(), groups, "{apart} m apart");
        let _ = std::fs::remove_dir_all(d);
    }
}

/// The whole of "Buildings of a zone" on the streets of Rafael Castillo: houses along both
/// sides of every street, traced a metre too far into it. None stands in a street or on
/// another, the zone done again adds none, a building put by hand is left alone, and one
/// undo takes them all away. (`BARRIO_OUT=dir`: a plan of it to look at.)
#[test]
fn a_zones_buildings_keep_off_the_streets_and_each_other() {
    use crate::building_gen::poly;
    use crate::zone::plan::{lay_out, Ground, Options};
    use crate::zone::{self, site::Site};
    let streets = world(CASTILLO, 0.95);
    let (mut ed, mut a, d) = begin("zone");
    for s in &streets {
        draw(&mut ed, &mut a, s);
    }
    for _ in 0..5 { a.poll(); ed.tick(&mut a, 0.0, false); }
    let half = a.spline(ed.road_type.as_ref().unwrap()).unwrap().half_width as f64;
    let mut lots = Vec::new();
    for s in &streets {
        for w in s.windows(2) {
            let u = (w[1] - w[0]).normalize();
            let n = ((w[1] - w[0]).length() / 8.7) as usize;
            for side in [1.0, -1.0] {
                for i in 0..n {
                    let v = u.perp() * side;
                    let (p, deep) = (w[0] + u * (i as f64 * 8.7), 14.0 + (i * 5 % 7) as f64);
                    let mut r = vec![p + v * (half - 1.0), p + u * 8.6 + v * (half - 1.0), p + u * 8.6 + v * (half + deep), p + v * (half + deep)];
                    if side < 0.0 {
                        r.reverse();
                    }
                    lots.push(r);
                }
            }
        }
    }
    let ground = |r: &Vec<Vec<DVec2>>| r.iter().enumerate().map(|(i, r)| Ground { rings: vec![r.clone()], seed: i as u64 + 1, height: None, estimate: None, floors: None, class: String::new(), subtype: String::new() }).collect::<Vec<_>>();
    let (lo, hi) = (DVec2::ZERO, DVec2::new(1200.0, 950.0));
    let roots = crate::install::Roots { omsi: d.join("omsi"), content: d.join("content") };
    let count = |ed: &Editor| ed.doc.as_ref().unwrap().tiles.values().flat_map(|t| &t.tile.objects).filter(|o| crate::building_gen::is_generated(&o.file)).count();

    let site = Site::read(ed.doc.as_ref().unwrap(), &mut a, lo, hi);
    assert!(site.has_roads());
    let first = lay_out(ground(&lots), site.clone(), &Options { to_street: false, ..Default::default() });
    assert!(first.lots.len() * 10 > lots.len() * 5, "{} of {} find a place", first.lots.len(), lots.len());
    assert_eq!(first.taken, 0, "the map has no building yet");
    let fronts = first.lots.iter().filter(|l| l.house.sides.contains(&zone::look::Side::Front)).count();
    assert!(fronts * 100 > first.lots.len() * 95, "{fronts} of {} face a street", first.lots.len());
    // on the ground they take: no street under them, each a little way in from its edge
    for l in &first.lots {
        let r = l.rings();
        let c = poly::centroid(&r[0]);
        let on = zone::site::samples(&r, 300).into_iter().filter(|p| site.paved(c + (*p - c) * 0.98)).count();
        assert!(on <= 12, "a house at {c} stands in a street: {on} of 300");
    }
    // made and put
    let p = Default::default();
    let files = zone::make_all(&roots, "Line236", &first.lots, &p).unwrap();
    assert!(files.iter().all(|f| f.is_some()));
    let mut again = site.clone();
    assert_eq!(zone::put(&mut ed, &mut again, &first.lots, &files), first.lots.len());
    assert_eq!(count(&ed), first.lots.len());

    // the same zone once more, the map read anew: nothing to put, whichever way it is tried
    let site = Site::read(ed.doc.as_ref().unwrap(), &mut a, lo, hi);
    let second = lay_out(ground(&lots), site.clone(), &Options { to_street: false, ..Default::default() });
    let doubled = second.lots.iter().filter(|l| { let r = l.rings(); zone::site::samples(&r, 200).iter().filter(|p| first.lots.iter().any(|f| poly::inside_shape(&f.rings(), **p))).count() > 24 }).count();
    assert_eq!(doubled, 0, "no building on another");
    assert!(second.taken >= first.lots.len());
    let mut site = site;
    assert_eq!(zone::put(&mut ed, &mut site, &first.lots, &files), 0, "pressed twice");
    assert_eq!(count(&ed), first.lots.len());

    if let Ok(out) = std::env::var("BARRIO_OUT") {
        let mut s = String::from("<svg xmlns='http://www.w3.org/2000/svg' viewBox='150 -800 700 600' width='1400' height='1200'><rect x='150' y='-800' width='700' height='600' fill='#7d9160'/>");
        let grid = Site::read(ed.doc.as_ref().unwrap(), &mut a, lo, hi);
        for y in 200..800 {
            let mut x = 150;
            while x < 850 {
                let from = x;
                while x < 850 && grid.paved(DVec2::new(x as f64 + 0.5, y as f64 + 0.5)) { x += 1; }
                if x > from { s += &format!("<rect x='{from}' y='{}' width='{}' height='1.05' fill='#55585d'/>", -y - 1, x - from); }
                x += 1;
            }
        }
        for l in &first.lots {
            let r = &l.rings()[0];
            s += &format!("<polygon points='{}' fill='{}' stroke='#222' stroke-width='.4'/>", r.iter().map(|p| format!("{:.2},{:.2}", p.x, -p.y)).collect::<Vec<_>>().join(" "), if l.house.kind == zone::look::Kind::Shop { "#d9534f" } else { "#e8dcc4" });
            for i in 0..r.len() {
                if l.house.sides[i] == zone::look::Side::Front {
                    let (p, q) = (r[i], r[(i + 1) % r.len()]);
                    s += &format!("<line x1='{:.2}' y1='{:.2}' x2='{:.2}' y2='{:.2}' stroke='#1f6feb' stroke-width='1.2'/>", p.x, -p.y, q.x, -q.y);
                }
            }
        }
        std::fs::write(format!("{out}/zona.svg"), s + "</svg>").unwrap();
    }
    // one step takes them all back
    ed.undo();
    assert_eq!(count(&ed), 0);
    let _ = std::fs::remove_dir_all(d);
}

/// Buildings as satellite pictures give them (crooked, at any distance, some behind others)
/// on the streets of Rafael Castillo: made as they are and then brought up to the street, and
/// made up against it at once. (`LOOK_OUT=dir`: pictures of the three.)
#[test]
fn crooked_buildings_are_brought_up_to_the_street() {
    use crate::zone::plan::{lay_out, Ground, Options, Zone};
    use crate::zone::{self, site::Site};
    let streets = world(CASTILLO, 0.95);
    let (mut ed, mut a, d) = begin("lineup");
    for s in &streets {
        draw(&mut ed, &mut a, s);
    }
    for _ in 0..5 { a.poll(); ed.tick(&mut a, 0.0, false); }
    let half = a.spline(ed.road_type.as_ref().unwrap()).unwrap().half_width as f64;
    let mut lots = Vec::new();
    let mut n = 0u64;
    let any = |n: u64, salt: u64| crate::mapgen::buildings::chance(n as i64, 7, salt);
    for s in &streets {
        for w in s.windows(2) {
            let u = (w[1] - w[0]).normalize();
            let long = (w[1] - w[0]).length();
            for side in [1.0, -1.0] {
                let v = u.perp() * side;
                let mut x = 9.0;
                while x < long - 9.0 {
                    n += 1;
                    let (wide, deep) = (7.0 + any(n, 1) * 6.0, 9.0 + any(n, 2) * 9.0);
                    let c = w[0] + u * (x + wide * 0.5) + v * (half + deep * 0.5 + any(n, 3) * 7.0);
                    let t = DVec2::from_angle((any(n, 4) - 0.5) * 0.6);
                    let at = |p: f64, q: f64| c + t.rotate(u * (p * wide * 0.5) + v * (q * deep * 0.5));
                    let mut r = vec![at(-1.0, -1.0), at(1.0, -1.0), at(1.0, 1.0), at(-1.0, 1.0)];
                    if side < 0.0 { r.reverse(); }
                    lots.push(r);
                    x += wide + 0.4 + any(n, 5) * 1.2;
                }
            }
        }
    }
    let ground = |r: &Vec<Vec<DVec2>>| r.iter().enumerate().map(|(i, r)| Ground { rings: vec![r.clone()], seed: i as u64 + 1, height: None, estimate: None, floors: None, class: String::new(), subtype: String::new() }).collect::<Vec<_>>();
    let (lo, hi) = (DVec2::ZERO, DVec2::new(1200.0, 950.0));
    let z = Zone::new(lo, hi, DVec2::X);
    let roots = crate::install::Roots { omsi: d.join("omsi"), content: d.join("content") };
    let made = |ed: &Editor| ed.doc.as_ref().unwrap().tiles.iter().flat_map(|(k, t)| t.tile.objects.iter().map(move |o| (*k, o.clone()))).filter(|o| crate::building_gen::is_generated(&o.1.file)).collect::<Vec<_>>();
    let site = Site::read(ed.doc.as_ref().unwrap(), &mut a, lo, hi);
    // how many of the buildings on the map stand with their front on a street's line, and how
    // many lie on another or in a street
    let count = |ed: &Editor, a: &mut Assets| {
        let mut p = Vec::new();
        for (k, o) in made(ed) {
            while a.object(&o.file).is_none() { a.poll(); std::thread::sleep(std::time::Duration::from_millis(1)); }
            let at = crate::doc::tile_origin(k) + DVec2::new(o.pos[0], o.pos[1]);
            p.push(zone::align::Piece::of_model(&a.object(&o.file).unwrap(), at, o.rot).unwrap());
        }
        let line = p.iter().filter(|p| site.street_of(p, p.middle(), 45.0, None).is_some_and(|s| s.gap.abs() < 0.1)).count();
        let bad = (0..p.len()).filter(|i| { let s = p[*i].samples(60); s.iter().filter(|q| site.paved(**q) || p.iter().enumerate().any(|(j, o)| j != *i && o.holds(**q))).count() * 100 > s.len() * 15 }).count();
        if std::env::var("LOOK_OUT").is_ok() {
            for i in (0..p.len()).filter(|i| { let s = p[*i].samples(60); s.iter().filter(|q| p.iter().enumerate().any(|(j, o)| j != *i && o.holds(**q))).count() * 100 > s.len() * 15 }).take(6) { println!("SHOW on another at {}", p[i].middle()); }
        }
        (p.len(), line, bad)
    };
    let shot = |ed: &mut Editor, a: &mut Assets, name: &str| if let Ok(out) = std::env::var("LOOK_OUT") {
        let c = streets.iter().flatten().copied().sum::<DVec2>() / streets.iter().map(|s| s.len()).sum::<usize>() as f64;
        super::look_tests::look(ed, a, &d, &format!("{out}/{name}.png"), c.extend(0.0), 170.0, 25.0, 48.0, 13.0);
    };

    let as_is = lay_out(ground(&lots), site.clone(), &Options { to_street: false, ..Default::default() });
    let files = zone::make_all(&roots, "Line236", &as_is.lots, &Default::default()).unwrap();
    zone::put(&mut ed, &mut site.clone(), &as_is.lots, &files);
    let before = count(&ed, &mut a);
    shot(&mut ed, &mut a, "houses_1_before");
    // (garage entrances before their gates: they go with the houses)
    let entrances = |ed: &Editor| ed.doc.as_ref().unwrap().tiles.values().flat_map(|t| &t.tile.objects).filter(|o| o.file.contains("Driveways")).count();
    let gates = ed.driveways_at_gates(&mut a, &roots, None);
    let was = made(&ed);
    let steps = ed.history.count();
    let t = std::time::Instant::now();
    let moved = zone::to_streets(&mut ed, &mut a, &roots, &z, 12.0);
    let took = t.elapsed();
    let after = count(&ed, &mut a);
    println!("SHOW entrances {gates}, then {}", entrances(&ed));
    assert!(gates > 50 && entrances(&ed) * 10 > gates * 8, "{gates} {}", entrances(&ed));
    shot(&mut ed, &mut a, "houses_2_brought");
    println!("SHOW {} lots; as they are {before:?}; brought up {after:?}, {moved} moved in {took:?}", lots.len());
    assert_eq!(after.0, before.0, "none added, none lost");
    assert!(before.1 * 3 < before.0 && after.1 * 100 > after.0 * 88, "{before:?} {after:?}");
    assert!(after.2 * 200 <= after.0, "{after:?}");
    // again: next to nothing to do; one undo for each
    assert_eq!(ed.history.count(), steps + 1);
    let again = zone::to_streets(&mut ed, &mut a, &roots, &z, 12.0);
    let settled = count(&ed, &mut a);
    println!("SHOW again {again} {settled:?}");
    assert!(again * 10 <= moved, "{again} of {moved}");
    if again > 0 { ed.undo(); }
    ed.undo();
    let back = made(&ed);
    assert!(back.len() == was.len() && back.iter().all(|b| was.iter().any(|w| w.1.id == b.1.id && w.1.pos == b.1.pos && w.1.rot == b.1.rot)));

    assert_eq!(entrances(&ed), gates);

    // made against the street at once
    ed.undo();
    ed.undo();
    assert!(made(&ed).is_empty());
    let new = lay_out(ground(&lots), site.clone(), &Options::default());
    let files = zone::make_all(&roots, "Line236", &new.lots, &Default::default()).unwrap();
    zone::put(&mut ed, &mut site.clone(), &new.lots, &files);
    let once = count(&ed, &mut a);
    shot(&mut ed, &mut a, "houses_3_new");
    if let Ok(out) = std::env::var("LOOK_OUT") {
        // down a street, as one sees it from a bus
        let w = streets.iter().flat_map(|s| s.windows(2)).max_by(|a, b| a[0].distance(a[1]).total_cmp(&b[0].distance(b[1]))).unwrap();
        let (u, m) = ((w[1] - w[0]).normalize(), w[0].lerp(w[1], 0.5));
        let along = u.x.atan2(u.y).to_degrees();
        let r = DVec2::new(u.y, -u.x);
        for (n, at, far, yaw, pitch, hour) in [("street_1", m + r * 5.0, 14.0, along + 45.0, 2.0, 13.0), ("street_2", m + u * 40.0 - r * 5.0, 14.0, along - 45.0, 2.0, 13.0), ("street_3", m + r * 5.0, 14.0, along + 45.0, 2.0, 22.0), ("street_4", m, 60.0, along + 30.0, 28.0, 11.0), ("street_5", m - u * 60.0 + r * 2.0, 16.0, along + 20.0, 5.0, 11.0)] {
            super::look_tests::look(&mut ed, &mut a, &d, &format!("{out}/{n}.png"), at.extend(1.5), far, yaw, pitch, hour);
        }
    }
    println!("SHOW made so {once:?}, taken {} road {}", new.taken, new.road);
    assert!(once.0 * 100 > before.0 * 96 && once.1 * 100 > once.0 * 88 && once.2 * 100 <= once.0 * 2, "{once:?}");
    // the zone asked for again puts none twice
    let site = Site::read(ed.doc.as_ref().unwrap(), &mut a, lo, hi);
    let second = lay_out(ground(&lots), site, &Options::default());
    println!("SHOW second {} {} {}", second.lots.len(), second.taken, second.road);
    assert!(second.lots.len() * 100 <= new.lots.len() * 3, "{} put again", second.lots.len());
    let _ = std::fs::remove_dir_all(d);
}
