//! Building footprints from the Overture Maps Foundation: OpenStreetMap's, Google Open
//! Buildings', Microsoft's and Esri's joined into one set, published every month as one big
//! file of map tiles that is read a few kilobytes at a time. No account and no key.
//!
//! The data is under the ODbL: © OpenStreetMap contributors, Overture Maps Foundation.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};

use super::mvt;
use super::pmtiles::Archive;
use crate::geo::{fetch, lat_lon_of_merc, merc_of};

const BUCKET: &str = "https://overturemaps-extras-us-west-2.s3.us-west-2.amazonaws.com";
/// The zoom whose tiles carry every building with all it is known by.
const ZOOM: u8 = 14;

/// Who made the data, as its licence asks to be said.
pub const CREDIT: &str = "© OpenStreetMap contributors, Overture Maps Foundation, Microsoft, Google Open Buildings, Esri";

/// A building as the data has it, its rings in latitude and longitude.
#[derive(Debug, Clone, Default)]
pub struct Footprint {
    pub id: String,
    pub outer: Vec<(f64, f64)>,
    pub holes: Vec<Vec<(f64, f64)>>,
    /// Its height (m) and storeys, where somebody measured or tagged them.
    pub height: Option<f64>,
    pub floors: Option<u32>,
    /// `class` (house, retail, warehouse...) and the broader `subtype`.
    pub class: String,
    pub subtype: String,
}

/// The releases a listing of the bucket names, the newest last.
fn releases(listing: &str) -> Vec<String> {
    let mut v: Vec<String> = listing
        .split("<Prefix>tiles/")
        .skip(1)
        .filter_map(|s| s.split("/</Prefix>").next())
        .filter(|s| s.len() >= 10 && s.as_bytes()[0].is_ascii_digit() && s.bytes().all(|b| b.is_ascii_digit() || b == b'-' || b == b'.'))
        .map(str::to_string)
        .collect();
    v.sort();
    v
}

fn cache() -> PathBuf {
    fetch::cache_root().parent().map(|p| p.join("overture")).unwrap_or_else(|| PathBuf::from("overture"))
}

/// The tiles over a box (south, west, north, east).
fn tiles_over(b: [f64; 4]) -> Vec<(u32, u32)> {
    let n = (1u32 << ZOOM) as f64;
    let (a, c) = (merc_of(b[2], b[1]) * n, merc_of(b[0], b[3]) * n);
    let at = |v: f64| v.floor().clamp(0.0, n - 1.0) as u32;
    (at(a.y)..=at(c.y)).flat_map(|y| (at(a.x)..=at(c.x)).map(move |x| (x, y))).collect()
}

/// Every building reaching into the box (south, west, north, east).
pub fn buildings(bbox: [f64; 4], stop: &AtomicBool) -> Result<Vec<Footprint>, String> {
    let tiles = tiles_over(bbox);
    if tiles.len() > 60 {
        return Err("too large an area".into());
    }
    let listing = fetch::open_data(&format!("{BUCKET}/?list-type=2&prefix=tiles/&delimiter=/"), None);
    let release = match &listing {
        Ok(b) => releases(&String::from_utf8_lossy(b)).pop().ok_or("Overture: no release found")?,
        // (no answer: the newest release kept from an earlier time, if any)
        Err(e) => std::fs::read_dir(cache()).ok().into_iter().flatten().flatten().map(|d| d.file_name().to_string_lossy().to_string()).max().ok_or_else(|| e.clone())?,
    };
    let url = format!("{BUCKET}/tiles/{release}/buildings.pmtiles");
    let dir = cache().join(&release);
    let mut get = |from: u64, len: u64| fetch::open_data(&url, Some((from, len)));
    let mut archive: Option<Archive> = None;
    let mut read = Vec::new();
    for (x, y) in tiles {
        if stop.load(Ordering::Relaxed) {
            return Ok(Vec::new());
        }
        let file = dir.join(format!("{ZOOM}-{x}-{y}.mvt"));
        let bytes = match std::fs::read(&file) {
            Ok(b) => b,
            Err(_) => {
                if archive.is_none() {
                    archive = Some(Archive::open(&mut get)?);
                }
                let a = archive.as_mut().unwrap();
                if a.head.max_zoom < ZOOM {
                    return Err("Overture: the tiles changed their zooms".into());
                }
                let b = a.tile(&mut get, ZOOM, x, y)?.unwrap_or_default();
                if std::fs::create_dir_all(&dir).is_ok() {
                    let _ = std::fs::write(&file, &b);
                }
                b
            }
        };
        read.push(((x, y), mvt::read(&bytes)));
    }
    Ok(join(&read))
}

type Ring = Vec<(i32, i32)>;

fn area2(r: &[(i32, i32)]) -> i64 {
    (0..r.len()).map(|i| (r[i], r[(i + 1) % r.len()])).map(|(a, b)| a.0 as i64 * b.1 as i64 - b.0 as i64 * a.1 as i64).sum()
}

/// A ring cut to the tile's own square (what lies beyond is the neighbour tile's).
fn cut(r: &[(i32, i32)], extent: i32) -> Ring {
    let mut p: Vec<(f64, f64)> = r.iter().map(|q| (q.0 as f64, q.1 as f64)).collect();
    let e = extent as f64;
    // (how far inside each side a point is)
    let sides: [fn((f64, f64), f64) -> f64; 4] = [|q, _| q.0, |q, e| e - q.0, |q, _| q.1, |q, e| e - q.1];
    for d in sides {
        let mut out = Vec::with_capacity(p.len() + 2);
        for i in 0..p.len() {
            let (a, b) = (p[i], p[(i + 1) % p.len()]);
            let (da, db) = (d(a, e), d(b, e));
            if da >= 0.0 {
                out.push(a);
            }
            if (da >= 0.0) != (db >= 0.0) {
                let t = da / (da - db);
                out.push((a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t));
            }
        }
        p = out;
    }
    p.into_iter().map(|q| (q.0.round() as i32, q.1.round() as i32)).collect()
}

/// The tiles' buildings, each once: one on the edge of two tiles is in both, whole in one of
/// them as the tiles overlap a little; a hall too large for that is taken in pieces, each
/// tile's own.
fn join(tiles: &[((u32, u32), Vec<mvt::Layer>)]) -> Vec<Footprint> {
    struct Piece<'a> {
        tile: (u32, u32),
        extent: u32,
        f: &'a mvt::Feature,
        whole: bool,
    }
    let mut order: Vec<String> = Vec::new();
    let mut by_id: HashMap<String, Vec<Piece>> = HashMap::new();
    for (tile, layers) in tiles {
        for l in layers.iter().filter(|l| l.name == "building") {
            // (how far the tile's data reaches past its edges)
            let reach = l.features.iter().flat_map(|f| f.rings.iter().flatten()).map(|p| (-p.0).max(-p.1).max(p.0 - l.extent as i32).max(p.1 - l.extent as i32)).max().unwrap_or(0).max(1);
            for f in &l.features {
                let whole = f.rings.iter().flatten().all(|p| p.0 > -reach && p.1 > -reach && p.0 < l.extent as i32 + reach && p.1 < l.extent as i32 + reach);
                let id = f.tags.get("id").cloned().unwrap_or_else(|| format!("{}/{}/{}", tile.0, tile.1, f.id));
                if !by_id.contains_key(&id) {
                    order.push(id.clone());
                }
                by_id.entry(id).or_default().push(Piece { tile: *tile, extent: l.extent, f, whole });
            }
        }
    }
    let mut out = Vec::new();
    for id in order {
        let pieces = &by_id[&id];
        let one = pieces.iter().find(|p| p.whole);
        let several = one.is_none();
        for (n, p) in one.into_iter().chain(pieces.iter().filter(|_| several)).enumerate() {
            let rings: Vec<Ring> = if several { p.f.rings.iter().map(|r| cut(r, p.extent as i32)).filter(|r| r.len() >= 3).collect() } else { p.f.rings.clone() };
            // (an outer ring runs clockwise on the screen, y down: a positive area; the rings
            // after it that run the other way are its holes)
            let mut polys: Vec<(Ring, Vec<Ring>)> = Vec::new();
            for r in rings {
                match area2(&r) {
                    a if a > 0 => polys.push((r, Vec::new())),
                    a if a < 0 => {
                        if let Some(l) = polys.last_mut() {
                            l.1.push(r);
                        }
                    }
                    _ => {}
                }
            }
            let place = |r: &Ring| -> Vec<(f64, f64)> {
                let z = (1u64 << ZOOM) as f64;
                r.iter().map(|q| lat_lon_of_merc(glam::DVec2::new((p.tile.0 as f64 + q.0 as f64 / p.extent as f64) / z, (p.tile.1 as f64 + q.1 as f64 / p.extent as f64) / z))).collect()
            };
            let tag = |k: &str| p.f.tags.get(k).cloned().unwrap_or_default();
            let number = |k: &str| p.f.tags.get(k).and_then(|v| v.trim().parse::<f64>().ok()).filter(|v| v.is_finite() && *v > 0.0);
            let of = polys.len();
            for (m, (outer, holes)) in polys.iter().enumerate() {
                out.push(Footprint {
                    id: if several || of > 1 { format!("{id}#{n}.{m}") } else { id.clone() },
                    outer: place(outer),
                    holes: holes.iter().map(place).collect(),
                    height: number("height"),
                    floors: number("num_floors").map(|v| v.round().max(1.0) as u32),
                    class: tag("class"),
                    subtype: tag("subtype"),
                });
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_newest_release_is_found_in_the_listing() {
        let l = "<R><Prefix>tiles/</Prefix><CommonPrefixes><Prefix>tiles/2026-11-18.0/</Prefix></CommonPrefixes><CommonPrefixes><Prefix>tiles/2026-12-16.0/</Prefix></CommonPrefixes><CommonPrefixes><Prefix>tiles/latest/</Prefix></CommonPrefixes></R>";
        assert_eq!(releases(l), ["2026-11-18.0", "2026-12-16.0"]);
    }

    #[test]
    fn the_236s_places_lie_in_the_tiles_looked_at() {
        assert_eq!(tiles_over([-34.711, -58.612, -34.710, -58.611]), [(5524, 9878)]);
    }

    fn tile(name: &str, rings: Vec<Ring>, id: &str) -> mvt::Layer {
        mvt::Layer { name: name.into(), extent: 4096, features: vec![mvt::Feature { id: 1, tags: [("id".to_string(), id.to_string()), ("height".to_string(), "4.5".to_string())].into(), rings }] }
    }

    #[test]
    fn a_building_on_two_tiles_comes_once_and_whole() {
        // whole in the left tile (which reaches 64 past its edge), cut in the right one
        let left = tile("building", vec![vec![(4080, 100), (4110, 100), (4110, 130), (4080, 130)], vec![(4160, 0), (4160, 1), (4159, 1)]], "a");
        let right = tile("building", vec![vec![(-16, 100), (14, 100), (14, 130), (-16, 130)], vec![(-64, 0), (-63, 0), (-64, 1)]], "b");
        let mut l2 = left.clone();
        l2.features[0].rings.truncate(1);
        let mut r2 = right.clone();
        r2.features[0].rings.truncate(1);
        r2.features[0].tags.insert("id".into(), "a".into());
        // (the second features only say how far the tiles reach)
        l2.features.push(left.features[0].clone());
        l2.features[1].tags.insert("id".into(), "far".into());
        r2.features.push(right.features[0].clone());
        let got = join(&[((5524, 9878), vec![l2]), ((5525, 9878), vec![r2])]);
        let a: Vec<_> = got.iter().filter(|f| f.id == "a").collect();
        assert_eq!(a.len(), 1);
        assert_eq!(a[0].height, Some(4.5));
        assert_eq!(a[0].outer.len(), 4);
        // (30 units of about 0.49 m)
        let w = (a[0].outer[1].1 - a[0].outer[0].1) * 111_320.0 * a[0].outer[0].0.to_radians().cos();
        assert!((w - 14.7).abs() < 0.3, "{w}");
    }

    #[test]
    fn a_ring_is_cut_to_its_tile() {
        let r = cut(&[(-50, 10), (50, 10), (50, 60), (-50, 60)], 4096);
        assert_eq!(area2(&r).abs(), 2 * 50 * 50);
    }
}
