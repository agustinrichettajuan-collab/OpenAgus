//! Buildings for a rectangle marked on the map: their footprints from open data
//! (`overture`), their heights (`heights`), what stands or runs there already left alone
//! (`site`), and houses as a town of the Buenos Aires suburbs has them (`look`).

pub mod align;
pub mod heights;
mod mvt;
pub mod overture;
mod pmtiles;
pub mod shelf;
pub mod site;
pub mod look;
pub mod plan;

use std::collections::HashSet;

use glam::DVec2;
use omsi_map::MapObject;

use crate::assets::Assets;
use crate::doc::{tile_of, tile_origin};
use crate::editor::Editor;
use crate::i18n::tr;
use crate::install::Roots;
use plan::{Lot, Progress};

/// The files of the zone's houses made, on a few threads; None for one that could not be.
pub fn make_all(roots: &Roots, map: &str, lots: &[Lot], p: &Progress) -> anyhow::Result<Vec<Option<String>>> {
    use std::sync::atomic::{AtomicUsize, Ordering};
    look::write_pictures(roots, map)?;
    // (no two alike side by side)
    let mut houses: Vec<look::House> = lots.iter().map(|l| l.house.clone()).collect();
    look::unlike_neighbours(&mut houses, &lots.iter().map(|l| l.at).collect::<Vec<_>>());
    let next = AtomicUsize::new(0);
    let out: Vec<std::sync::Mutex<Option<String>>> = lots.iter().map(|_| Default::default()).collect();
    std::thread::scope(|s| {
        for _ in 0..std::thread::available_parallelism().map_or(4, |n| n.get()).clamp(1, 8) {
            s.spawn(|| {
                loop {
                    let i = next.fetch_add(1, Ordering::Relaxed);
                    let Some(h) = houses.get(i) else { break };
                    if p.stop.load(Ordering::Relaxed) {
                        break;
                    }
                    match look::make(roots, map, h) {
                        Ok(rel) => *out[i].lock().unwrap_or_else(|e| e.into_inner()) = Some(rel),
                        Err(e) => log::warn!("house {}: {e}", h.key()),
                    }
                    p.done.fetch_add(1, Ordering::Relaxed);
                }
            });
        }
    });
    Ok(out.into_iter().map(|m| m.into_inner().unwrap_or_else(|e| e.into_inner())).collect())
}

/// The buildings of openMapper's making on a map: their files and where they stand.
pub fn made_on(doc: &crate::doc::Document) -> Vec<(String, DVec2)> {
    let mut seen = std::collections::HashSet::new();
    let mut out: Vec<(String, DVec2)> = doc.tiles.iter().flat_map(|(k, t)| { let org = tile_origin(*k); t.tile.objects.iter().filter(|o| crate::building_gen::is_generated(&o.file)).map(move |o| (o.file.clone(), org + DVec2::new(o.pos[0], o.pos[1]))) }).filter(|o| seen.insert(o.0.clone())).collect();
    // (the same way every time)
    out.sort_by(|a, b| a.0.cmp(&b.0));
    out
}

/// Put the houses on the map, one undo step; the map is looked at once more first, so that
/// nothing put there since they were worked out gets one on top. How many were put.
pub fn put(ed: &mut Editor, site: &mut site::Site, lots: &[Lot], files: &[Option<String>]) -> usize {
    let Some(doc) = ed.doc.as_mut() else { return 0 };
    ed.history.begin(tr("Buildings of a zone…", "Здания участка…").trim_end_matches('…'));
    let mut n = 0;
    for (l, file) in lots.iter().zip(files) {
        let Some(file) = file else { continue };
        let k = tile_of(l.at);
        let rings = l.rings();
        if !doc.tiles.contains_key(&k) || site.fit(&rings) == Err(site::Out::Taken) {
            continue;
        }
        site.add_building(&rings);
        if n == 0 {
            ed.history.touch_global(doc);
        }
        ed.history.touch_tile(doc, k);
        let id = doc.new_id();
        let p: DVec2 = l.at - tile_origin(k);
        if let Some(t) = doc.tiles.get_mut(&k) {
            t.tile.objects.push(MapObject { file: file.clone(), id, pos: [p.x, p.y, 0.0], rot: [l.object.as_ref().map_or(0.0, |o| o.turn), 0.0, 0.0], ..Default::default() });
            t.touch_content();
            n += 1;
        }
    }
    if n == 0 {
        ed.history.cancel();
    } else {
        ed.history.commit();
    }
    n
}

/// The buildings openMapper made that stand in the zone (their ids).
fn made_in(ed: &Editor, z: &plan::Zone) -> HashSet<i64> {
    let Some(doc) = ed.doc.as_ref() else { return HashSet::new() };
    doc.tiles.iter().flat_map(|(k, t)| { let org = tile_origin(*k); t.tile.objects.iter().filter(move |o| z.holds(org + DVec2::new(o.pos[0], o.pos[1])) && crate::building_gen::is_generated(&o.file)) }).map(|o| o.id).collect()
}

/// The buildings in the zone that openMapper made turned square to their streets and brought
/// up to them, one undo step; their garage entrances put anew. How many were moved.
pub fn to_streets(ed: &mut Editor, assets: &mut Assets, roots: &Roots, z: &plan::Zone, reach: f64) -> usize {
    let mine = made_in(ed, z);
    let Some(doc) = ed.doc.as_ref().filter(|_| !mine.is_empty()) else { return 0 };
    let (lo, hi) = z.bounds();
    let site = site::Site::read_without(doc, assets, lo, hi, &mine);
    let mut which = Vec::new();
    let mut pieces = Vec::new();
    for (k, t) in &doc.tiles {
        for o in t.tile.objects.iter().filter(|o| mine.contains(&o.id)) {
            let at = tile_origin(*k) + DVec2::new(o.pos[0], o.pos[1]);
            if let Some(p) = assets.object(&o.file).and_then(|m| align::Piece::of_model(&m, at, o.rot)) {
                which.push((*k, o.id, at));
                pieces.push(p);
            }
        }
    }
    let to = align::to_streets(&site, &pieces, reach, false);
    let moves: Vec<_> = which.into_iter().zip(to).filter_map(|(w, p)| Some((w, p.to?))).filter(|((_, _, at), m)| doc.tiles.contains_key(&tile_of(m.of(*at)))).collect();
    if moves.is_empty() {
        return 0;
    }
    let ids: Vec<i64> = moves.iter().map(|m| m.0.1).collect();
    let name = tr("Buildings brought up to the street", "Buildings brought up to the street");
    let mark = ed.history.mark();
    let entrances = ed.take_driveways_of(roots, &ids);
    ed.history.begin(name);
    let Some(doc) = ed.doc.as_mut() else { return 0 };
    for ((k, id, at), m) in &moves {
        let p = m.of(*at);
        let into = tile_of(p);
        for k in [*k, into] {
            ed.history.touch_tile(doc, k);
        }
        let Some(t) = doc.tiles.get_mut(k) else { continue };
        let Some(i) = t.tile.objects.iter().position(|o| o.id == *id) else { continue };
        let mut o = t.tile.objects.remove(i);
        t.touch_content();
        let q = p - tile_origin(into);
        (o.pos[0], o.pos[1]) = (q.x, q.y);
        o.rot[0] = (o.rot[0] - m.turn.to_degrees()).rem_euclid(360.0);
        if let Some(t) = doc.tiles.get_mut(&into) {
            t.tile.objects.push(o);
            t.touch_content();
        }
    }
    ed.history.commit();
    if entrances > 0 {
        ed.driveways_at_gates(assets, roots, Some(&ids));
    }
    ed.history.merge_since(mark, name);
    ids.len()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The real data, asked for over the network (`cargo test -- --ignored the_real_data`):
    /// the places of bus line 236.
    #[test]
    #[ignore = "asks the network"]
    fn the_real_data_has_the_236s_neighbourhoods() {
        for (name, la, lo) in [("Morón", -34.6530, -58.6190), ("Rafael Castillo", -34.7160, -58.6180), ("Laferrere", -34.7470, -58.5920)] {
            let g = crate::geo::Georef::Local { at: DVec2::ZERO, lat: la, lon: lo, rot: 0.0 };
            let z = plan::Zone::new(DVec2::splat(-200.0), DVec2::splat(200.0), DVec2::X);
            let f = plan::work(&g, z, Default::default(), &Default::default(), None, &Default::default()).unwrap();
            println!("SHOW {name}: {} buildings, heights known {} estimated {} guessed {}, {:?}", f.lots.len(), f.known, f.estimated, f.guessed, f.no_heights);
            assert!(f.lots.len() > 100 && f.no_heights.is_none());
        }
    }
}
