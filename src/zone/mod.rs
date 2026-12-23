//! Buildings for a rectangle marked on the map: their footprints from open data
//! (`overture`), their heights (`heights`), what stands or runs there already left alone
//! (`site`), and houses as a town of the Buenos Aires suburbs has them (`look`).

pub mod heights;
mod mvt;
pub mod overture;
mod pmtiles;
pub mod site;
pub mod look;
pub mod plan;

use glam::DVec2;
use omsi_map::MapObject;

use crate::doc::{tile_of, tile_origin};
use crate::editor::Editor;
use crate::i18n::tr;
use crate::install::Roots;
use plan::{Lot, Progress};

/// The files of the zone's houses made, on a few threads; None for one that could not be.
pub fn make_all(roots: &Roots, map: &str, lots: &[Lot], p: &Progress) -> anyhow::Result<Vec<Option<String>>> {
    use std::sync::atomic::{AtomicUsize, Ordering};
    look::write_pictures(roots, map)?;
    let next = AtomicUsize::new(0);
    let out: Vec<std::sync::Mutex<Option<String>>> = lots.iter().map(|_| Default::default()).collect();
    std::thread::scope(|s| {
        for _ in 0..std::thread::available_parallelism().map_or(4, |n| n.get()).clamp(1, 8) {
            s.spawn(|| {
                loop {
                    let i = next.fetch_add(1, Ordering::Relaxed);
                    let Some(l) = lots.get(i) else { break };
                    if p.stop.load(Ordering::Relaxed) {
                        break;
                    }
                    match look::make(roots, map, &l.house) {
                        Ok(rel) => *out[i].lock().unwrap_or_else(|e| e.into_inner()) = Some(rel),
                        Err(e) => log::warn!("house {}: {e}", l.house.key()),
                    }
                    p.done.fetch_add(1, Ordering::Relaxed);
                }
            });
        }
    });
    Ok(out.into_iter().map(|m| m.into_inner().unwrap_or_else(|e| e.into_inner())).collect())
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
            t.tile.objects.push(MapObject { file: file.clone(), id, pos: [p.x, p.y, 0.0], rot: [0.0; 3], ..Default::default() });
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
            let f = plan::work(&g, z, Default::default(), &Default::default(), &Default::default()).unwrap();
            println!("SHOW {name}: {} buildings, heights known {} estimated {} guessed {}, {:?}", f.lots.len(), f.known, f.estimated, f.guessed, f.no_heights);
            assert!(f.lots.len() > 100 && f.no_heights.is_none());
        }
    }
}
