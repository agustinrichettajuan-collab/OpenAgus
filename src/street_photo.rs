//! The road types' pictures made from photographs of real surfaces
//! (`openmapper_streetphoto`), written as compressed textures beside the road types that use
//! them. One picture for each look: road types that differ elsewhere share it.

use std::path::{Path, PathBuf};

use openmapper_streetphoto as sp;
pub use sp::{Road, Walk};

use crate::road_maker::RoadSpec;

/// What the file names of these pictures start with.
const MARK: &str = "oa_";
/// Metres one repeat of a junction's surface covers (as `cjunction` lays its asphalt).
pub const PLAIN_M: f64 = 6.0;

fn hash(key: &str) -> u32 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in key.bytes() {
        h = (h ^ b as u64).wrapping_mul(0x100_0000_01b3);
    }
    (h ^ (h >> 32)) as u32
}

/// The picture a road type's roadway needs.
fn roadway_of(spec: &RoadSpec) -> Option<sp::Roadway> {
    let surface = spec.photo_of()?;
    let (xl, xr) = spec.edges();
    let len = spec.mark_period();
    // (a strip of its own picture in the middle takes no part of the roadway's)
    let width = if spec.median_width() > 0.0 && !spec.median_tex.as_os_str().is_empty() { spec.roadway_width() - spec.median_width() } else { xr - xl };
    let place = |x: f32| spec.roadway_u(x) * width;
    let lw = spec.lane_width;
    let (c, half) = (spec.centerline(), spec.median_width() / 2.0);
    let mut lanes = Vec::new();
    if spec.lanes_fwd > 0 && spec.lanes_back > 0 {
        lanes.extend((0..spec.lanes_back).map(|i| c - half - (i as f32 + 0.5) * lw));
        lanes.extend((0..spec.lanes_fwd).map(|i| c + half + (i as f32 + 0.5) * lw));
    } else {
        lanes.extend((0..spec.lanes_fwd + spec.lanes_back).map(|i| xl + spec.shoulder[0] + (i as f32 + 0.5) * lw));
    }
    let lanes = lanes.into_iter().map(|x| sp::Lane { x: place(x), width: lw }).collect();
    let mut paint = Vec::new();
    for m in if spec.marked { spec.markings.as_slice() } else { &[] } {
        let period = spec.dash_period(m);
        for (x, dashed) in m.lines_at() {
            paint.push(sp::Paint { x: place(x), width: m.width, color: m.color.map(|v| (v as f32 * 0.92) as u8), dash: dashed.then(|| (m.dash.min(period), period)) });
        }
    }
    let seed = hash(&format!("{:?}{:.2}{:.2}{}{}", surface, width, lw, spec.lanes_fwd, spec.lanes_back)) % 9973;
    let px = (1024, if width > 9.0 { 2048 } else { 1024 });
    Some(sp::Roadway { surface, width, len, lanes, paint, wear: if surface == Road::Asphalt { 0.3 } else { 0.42 }, seed, px })
}

/// The file name of a road type's roadway picture.
pub fn roadway_name(spec: &RoadSpec) -> String {
    let r = roadway_of(spec).expect("a surface with photographs");
    format!("{MARK}{}_{:08x}.dds", r.surface.code(), hash(&format!("{r:?}")))
}

fn save(path: &Path, img: impl FnOnce() -> sp::RgbImage) -> anyhow::Result<()> {
    if path.is_file() {
        return Ok(());
    }
    let img = image::DynamicImage::ImageRgb8(img()).to_rgba8();
    crate::doc::safe::write_atomic(path, &crate::import3d::textures::dds_dxt(&img, 0))?;
    Ok(())
}

/// Write a road type's roadway picture, and the surface alone for the junctions it runs into,
/// with the settings and the sound of the installation's picture of the same surface.
pub fn write_roadway(spec: &RoadSpec, dir: &Path) -> anyhow::Result<()> {
    let r = roadway_of(spec).ok_or_else(|| anyhow::anyhow!("no such surface"))?;
    let name = roadway_name(spec);
    save(&dir.join(&name), || sp::roadway(&r))?;
    let plain = plain_name(r.surface);
    save(&dir.join(&plain), || sp::plain(r.surface, PLAIN_M as f32, 1024))?;
    for (i, n) in ISLANDS.iter().enumerate() {
        save(&dir.join(n), || if i == 0 { sp::cement_square(4.0, 512) } else { sp::verge(4.0, 4.0, (512, 512)) })?;
    }
    for ext in ["cfg", "surf"] {
        let side = PathBuf::from(format!("{}.{ext}", spec.roadway_tex.display()));
        if side.is_file() {
            for n in [&name, &plain] {
                std::fs::copy(&side, dir.join(format!("{n}.{ext}")))?;
            }
        }
    }
    Ok(())
}

fn plain_name(surface: Road) -> String {
    format!("{MARK}{}_cruce.dds", surface.code())
}

/// The surface alone of a roadway picture made here (for a junction's middle), by the
/// picture's file.
pub fn plain_of(roadway: &Path) -> Option<PathBuf> {
    let name = roadway.file_name()?.to_string_lossy().to_lowercase();
    let code = name.strip_prefix(MARK)?.strip_suffix(".dds")?;
    let code = code.rsplit_once('_')?.0;
    let surface = Road::ALL.into_iter().find(|r| r.code() == code)?;
    let file = roadway.with_file_name(plain_name(surface));
    file.is_file().then_some(file)
}

/// An island's cement and its grass.
const ISLANDS: [&str; 2] = ["oa_cemento_isla.dds", "oa_pasto_isla.dds"];

/// What an island in a road is topped with, beside a footway's picture made here.
pub fn island(footway: &Path, grass: bool) -> Option<PathBuf> {
    let f = footway.with_file_name(ISLANDS[grass as usize]);
    f.is_file().then_some(f)
}

/// The surface alone, and the islands' pictures, whether a road type needed them or not.
pub fn plain(dir: &Path, surface: Road) -> Option<PathBuf> {
    std::fs::create_dir_all(dir).ok()?;
    let f = dir.join(plain_name(surface));
    save(&f, || sp::plain(surface, PLAIN_M as f32, 1024)).ok()?;
    Some(f)
}

/// The cement of an island, or of a narrow raised strip along a road's middle.
pub fn cement(dir: &Path) -> Option<PathBuf> {
    std::fs::create_dir_all(dir).ok()?;
    let f = dir.join(ISLANDS[0]);
    save(&f, || sp::cement_square(4.0, 512)).ok()?;
    Some(f)
}

/// The grass of a roundabout's island.
pub fn lawn(dir: &Path) -> Option<PathBuf> {
    std::fs::create_dir_all(dir).ok()?;
    let f = dir.join(ISLANDS[1]);
    save(&f, || sp::verge(4.0, 4.0, (512, 512))).ok()?;
    Some(f)
}

/// A footway's picture, written into `dir`: its file.
pub fn footway(dir: &Path, paving: Walk, width: f32, verge: bool, granite: bool, seed: u32) -> Option<PathBuf> {
    // (widths half a metre apart share one: a tile a few centimetres off its size is not seen)
    let width = ((width * 2.0).round() / 2.0).max(1.0);
    let seed = if paving == Walk::Mixed { seed % 4 } else { 1 };
    let name = format!("{MARK}vereda_{}_{:02}{}{}{seed}.dds", paving.code(), (width * 10.0) as u32, if verge { "p" } else { "" }, if granite { "g" } else { "" });
    let file = dir.join(name);
    std::fs::create_dir_all(dir).ok()?;
    let f = sp::Footway { paving, width, verge, gutter: 0.5, granite, seed, px: (512, 2048) };
    save(&file, || sp::footway(&f)).ok()?;
    Some(file)
}

/// The grass of a verge or a boulevard.
pub fn verge(dir: &Path) -> Option<PathBuf> {
    let file = dir.join(format!("{MARK}pasto.dds"));
    std::fs::create_dir_all(dir).ok()?;
    save(&file, || sp::verge(2.0, 5.0, (512, 1024))).ok()?;
    Some(file)
}

/// The footways' pictures cover this much of a road (per metre: how often they come again).
pub fn footway_v() -> f32 {
    1.0 / sp::WALK_LEN
}

/// Whether a picture is the grass of a verge made here.
pub fn is_grass(file: &Path) -> bool {
    file.file_name().is_some_and(|f| f.to_string_lossy().to_lowercase().starts_with(&format!("{MARK}pasto")))
}

/// Whether a footway's picture is one of these (it holds a gutter).
pub fn is_footway(file: &Path) -> bool {
    file.file_name().is_some_and(|f| f.to_string_lossy().to_lowercase().starts_with(&format!("{MARK}vereda_")))
}
