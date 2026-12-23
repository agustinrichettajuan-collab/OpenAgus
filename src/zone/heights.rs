//! How high buildings are where nobody measured them: Google's Open Buildings 2.5D Temporal
//! data (Africa, Asia, Latin America; CC BY 4.0 or ODbL), heights guessed from Sentinel-2
//! pictures of 2023. Public GeoTIFFs, 12.5 km a side with a value every half metre, in a
//! folder for each S2 cell of level 7; a tile of 256 m at a time is read out of them.
//!
//! The heights are good to a metre and a half on the whole, and blur over about four metres.

use std::collections::HashMap;
use std::io::{Read, Seek, SeekFrom};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Mutex;

use glam::DVec2;
use serde::{Deserialize, Serialize};
use tiff::decoder::{Decoder, DecodingResult, Limits};
use tiff::tags::Tag;

use crate::geo::fetch;
use crate::lidar::utm;

const BUCKET: &str = "open-buildings-temporal-data";
const YEAR: &str = "2023_06_30";

/// The S2 cell of `level` a place is in, as its token (http://s2geometry.io).
pub fn s2_token(lat: f64, lon: f64, level: u32) -> String {
    let (la, lo) = (lat.to_radians(), lon.to_radians());
    let p = [la.cos() * lo.cos(), la.cos() * lo.sin(), la.sin()];
    let axis = (0..3).max_by(|a, b| p[*a].abs().total_cmp(&p[*b].abs())).unwrap();
    let face = if p[axis] < 0.0 { axis + 3 } else { axis };
    let (u, v) = match face {
        0 => (p[1] / p[0], p[2] / p[0]),
        1 => (-p[0] / p[1], p[2] / p[1]),
        2 => (-p[0] / p[2], -p[1] / p[2]),
        3 => (p[2] / p[0], p[1] / p[0]),
        4 => (p[2] / p[1], -p[0] / p[1]),
        _ => (-p[1] / p[2], -p[0] / p[2]),
    };
    let st = |w: f64| if w >= 0.0 { 0.5 * (1.0 + 3.0 * w).sqrt() } else { 1.0 - 0.5 * (1.0 - 3.0 * w).sqrt() };
    let ij = |w: f64| ((st(w) * (1u64 << 30) as f64).floor() as i64).clamp(0, (1 << 30) - 1) as u64;
    let (i, j) = (ij(u), ij(v));
    // (where each quadrant comes along the curve, by how the curve is turned there)
    const POS: [[u64; 4]; 4] = [[0, 1, 3, 2], [0, 3, 1, 2], [2, 3, 1, 0], [2, 1, 3, 0]];
    const TURN: [usize; 4] = [1, 0, 0, 3];
    let mut turn = face & 1;
    let mut id = face as u64;
    for l in 0..level {
        let bit = 29 - l;
        let quad = (((i >> bit) & 1) << 1 | ((j >> bit) & 1)) as usize;
        let pos = POS[turn][quad];
        id = id << 2 | pos;
        turn ^= TURN[pos as usize];
    }
    // (then a one, and zeros to the end)
    let id = (id << 1 | 1) << (60 - 2 * level);
    let hex = format!("{id:016x}");
    hex.trim_end_matches('0').to_string()
}

/// One of the files: where it is and what it covers (UTM metres, `y1` its north edge).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
struct File {
    name: String,
    size: u64,
    x0: f64,
    y1: f64,
    step: f64,
    w: u32,
    h: u32,
    /// Its EPSG code: 326 or 327 and the UTM zone.
    epsg: u16,
}

/// A file on a server read as if it lay here: blocks asked for as they are wanted.
struct Remote<F: FnMut(u64, u64) -> Result<Vec<u8>, String>> {
    get: F,
    size: u64,
    at: u64,
    blocks: HashMap<u64, Vec<u8>>,
}

const BLOCK: u64 = 96 * 1024;

impl<F: FnMut(u64, u64) -> Result<Vec<u8>, String>> Read for Remote<F> {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        if self.at >= self.size || buf.is_empty() {
            return Ok(0);
        }
        let b = self.at / BLOCK;
        if !self.blocks.contains_key(&b) {
            let from = b * BLOCK;
            let got = (self.get)(from, BLOCK.min(self.size - from)).map_err(std::io::Error::other)?;
            self.blocks.insert(b, got);
        }
        let block = &self.blocks[&b];
        let from = (self.at - b * BLOCK) as usize;
        let n = buf.len().min(block.len().saturating_sub(from));
        buf[..n].copy_from_slice(&block[from..from + n]);
        self.at += n as u64;
        Ok(n)
    }
}

impl<F: FnMut(u64, u64) -> Result<Vec<u8>, String>> Seek for Remote<F> {
    fn seek(&mut self, to: SeekFrom) -> std::io::Result<u64> {
        let v = match to {
            SeekFrom::Start(v) => v as i64,
            SeekFrom::End(v) => self.size as i64 + v,
            SeekFrom::Current(v) => self.at as i64 + v,
        };
        if v < 0 {
            return Err(std::io::Error::from(std::io::ErrorKind::InvalidInput));
        }
        self.at = v as u64;
        Ok(self.at)
    }
}

fn opened<R: Read + Seek>(r: R) -> Result<Decoder<R>, String> {
    Decoder::new(r).map(|d| d.with_limits(Limits::unlimited())).map_err(|e| e.to_string())
}

fn describe<R: Read + Seek>(name: &str, size: u64, r: R) -> Result<File, String> {
    let mut d = opened(r)?;
    let (w, h) = d.dimensions().map_err(|e| e.to_string())?;
    let scale = d.get_tag_f64_vec(Tag::ModelPixelScaleTag).map_err(|e| e.to_string())?;
    let tie = d.get_tag_f64_vec(Tag::ModelTiepointTag).map_err(|e| e.to_string())?;
    let keys = d.get_tag_u16_vec(Tag::GeoKeyDirectoryTag).map_err(|e| e.to_string())?;
    // (3072: the projected system's EPSG code)
    let epsg = keys.get(4..).and_then(|k| k.chunks_exact(4).find(|e| e[0] == 3072 && e[1] == 0)).map(|e| e[3]).unwrap_or(0);
    if scale.is_empty() || tie.len() < 6 || !(32601..=32760).contains(&epsg) {
        return Err(format!("{name}: not placed on the Earth"));
    }
    Ok(File { name: name.into(), size, x0: tie[3] - tie[0] * scale[0], y1: tie[4] + tie[1] * scale[0], step: scale[0], w, h, epsg })
}

/// The heights of one 512-value tile (metres; NaN where no building is seen): the second band
/// where the third, how sure it is that a building stands there, is a third at least.
fn read_tile<R: Read + Seek>(d: &mut Decoder<R>, tx: u32, ty: u32) -> Result<Vec<f32>, String> {
    let (w, h) = d.dimensions().map_err(|e| e.to_string())?;
    let (cw, ch) = d.chunk_dimensions();
    let (cols, rows) = (w.div_ceil(cw), h.div_ceil(ch));
    let mut band = |b: u32| -> Result<Vec<f32>, String> {
        let i = b * cols * rows + ty * cols + tx;
        let (dw, dh) = d.chunk_data_dimensions(i % (cols * rows));
        let v = match d.read_chunk(i).map_err(|e| e.to_string())? {
            DecodingResult::F32(v) => v,
            DecodingResult::F64(v) => v.into_iter().map(|x| x as f32).collect(),
            DecodingResult::U8(v) => v.into_iter().map(|x| x as f32).collect(),
            DecodingResult::U16(v) => v.into_iter().map(|x| x as f32).collect(),
            _ => return Err("heights in a form that is not read".into()),
        };
        // (a tile over the file's edge comes with what is inside only)
        let mut out = vec![f32::NAN; (cw * ch) as usize];
        for y in 0..dh.min(ch) {
            for x in 0..dw.min(cw) {
                if let Some(s) = v.get((y * dw + x) as usize) {
                    out[(y * cw + x) as usize] = *s;
                }
            }
        }
        Ok(out)
    };
    let (mut high, sure) = (band(1)?, band(2)?);
    for (h, s) in high.iter_mut().zip(sure) {
        if !(s >= 0.33) || !(*h > 0.0 && *h <= 100.0) {
            *h = f32::NAN;
        }
    }
    Ok(high)
}

/// The heights over an area.
pub struct Heights {
    files: Vec<File>,
    /// By file and tile: 512 × 512 values from the north west corner.
    tiles: HashMap<(usize, u32, u32), Vec<f32>>,
}

const SIDE: u32 = 512;

fn cache() -> PathBuf {
    fetch::cache_root().parent().map(|p| p.join("gheights")).unwrap_or_else(|| PathBuf::from("gheights"))
}

fn url(name: &str) -> String {
    format!("https://storage.googleapis.com/{BUCKET}/{name}")
}

fn in_utm(f: &File, lat: f64, lon: f64) -> DVec2 {
    let (e, n) = utm::forward(lat, lon, (f.epsg % 100) as u8, f.epsg / 100 == 326);
    DVec2::new(e, n)
}

/// The value's column and row at a place.
fn cell(f: &File, lat: f64, lon: f64) -> Option<(u32, u32)> {
    let p = in_utm(f, lat, lon);
    let (c, r) = ((p.x - f.x0) / f.step, (f.y1 - p.y) / f.step);
    (c >= 0.0 && r >= 0.0 && c < f.w as f64 && r < f.h as f64).then_some((c as u32, r as u32))
}

/// The files of a cell's folder: listed, and each one's place read out of its head (once;
/// kept on disk).
fn files_of(token: &str, stop: &AtomicBool) -> Result<Vec<File>, String> {
    let kept = cache().join(format!("{token}_{YEAR}.json"));
    if let Some(v) = std::fs::read(&kept).ok().and_then(|b| serde_json::from_slice::<Vec<File>>(&b).ok()) {
        return Ok(v);
    }
    let list = fetch::open_data(&format!("https://storage.googleapis.com/storage/v1/b/{BUCKET}/o?prefix=v1/geotiffs/{token}_{YEAR}/&maxResults=1000&fields=items(name,size)"), None)?;
    let v: serde_json::Value = serde_json::from_slice(&list).map_err(|e| e.to_string())?;
    let names: Vec<(String, u64)> = v["items"].as_array().into_iter().flatten().filter_map(|i| Some((i["name"].as_str()?.to_string(), i["size"].as_str()?.parse().ok()?))).filter(|n| n.0.ends_with(".tif")).collect();
    let next = AtomicUsize::new(0);
    let got: Mutex<Vec<Result<File, String>>> = Mutex::new(Vec::new());
    std::thread::scope(|s| {
        for _ in 0..4 {
            s.spawn(|| loop {
                let i = next.fetch_add(1, Ordering::Relaxed);
                let Some((name, size)) = names.get(i).filter(|_| !stop.load(Ordering::Relaxed)) else { break };
                let u = url(name);
                let r = describe(name, *size, Remote { get: |a, n| fetch::open_data(&u, Some((a, n))), size: *size, at: 0, blocks: HashMap::new() });
                got.lock().unwrap_or_else(|e| e.into_inner()).push(r);
            });
        }
    });
    let files: Vec<File> = got.into_inner().unwrap_or_else(|e| e.into_inner()).into_iter().collect::<Result<_, _>>()?;
    if files.len() == names.len() && std::fs::create_dir_all(cache()).is_ok() {
        let _ = serde_json::to_vec(&files).map(|b| std::fs::write(&kept, b));
    }
    Ok(files)
}

impl Heights {
    /// The heights over a box (south, west, north, east) of a few hundred metres to a few
    /// kilometres. An error where the data has nothing there or does not answer.
    pub fn load(b: [f64; 4], stop: &AtomicBool) -> Result<Heights, String> {
        // (the places looked at: every 100 m or so, the corners with them)
        let n = |span: f64, per: f64| (span / per).ceil().clamp(1.0, 80.0) as usize;
        let (ny, nx) = (n(b[2] - b[0], 0.0009), n(b[3] - b[1], 0.0009));
        let places: Vec<(f64, f64)> = (0..=ny).flat_map(|j| (0..=nx).map(move |i| (j, i))).map(|(j, i)| (b[0] + (b[2] - b[0]) * j as f64 / ny as f64, b[1] + (b[3] - b[1]) * i as f64 / nx as f64)).collect();
        let mut tokens: Vec<String> = places.iter().map(|p| s2_token(p.0, p.1, 7)).collect();
        tokens.sort();
        tokens.dedup();
        let mut files = Vec::new();
        for t in &tokens {
            files.extend(files_of(t, stop)?);
        }
        let mut out = Heights { files, tiles: HashMap::new() };
        let mut want: Vec<(usize, u32, u32)> = Vec::new();
        for (la, lo) in &places {
            for (i, f) in out.files.iter().enumerate() {
                if let Some((c, r)) = cell(f, *la, *lo) {
                    want.push((i, c / SIDE, r / SIDE));
                }
            }
        }
        want.sort_unstable();
        want.dedup();
        if want.is_empty() {
            return Err("no heights there".into());
        }
        for w in want {
            if stop.load(Ordering::Relaxed) {
                break;
            }
            let t = out.fetch(w)?;
            out.tiles.insert(w, t);
        }
        Ok(out)
    }

    fn fetch(&self, (i, tx, ty): (usize, u32, u32)) -> Result<Vec<f32>, String> {
        let f = &self.files[i];
        let stem = f.name.rsplit('/').next().unwrap_or("").trim_end_matches(".tif");
        let kept = cache().join(format!("{stem}_{tx}_{ty}.f32"));
        if let Ok(b) = std::fs::read(&kept) {
            if b.len() == (SIDE * SIDE * 4) as usize {
                return Ok(b.chunks_exact(4).map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]])).collect());
            }
        }
        let u = url(&f.name);
        let mut d = opened(Remote { get: |a, n| fetch::open_data(&u, Some((a, n))), size: f.size, at: 0, blocks: HashMap::new() })?;
        if d.chunk_dimensions() != (SIDE, SIDE) {
            return Err("heights cut in tiles of another size".into());
        }
        let v = read_tile(&mut d, tx, ty)?;
        if std::fs::create_dir_all(cache()).is_ok() {
            let _ = std::fs::write(&kept, v.iter().flat_map(|x| x.to_le_bytes()).collect::<Vec<u8>>());
        }
        Ok(v)
    }

    /// The height at a place, where a building is seen there.
    pub fn at(&self, lat: f64, lon: f64) -> Option<f64> {
        self.files.iter().enumerate().find_map(|(i, f)| {
            let (c, r) = cell(f, lat, lon)?;
            let t = self.tiles.get(&(i, c / SIDE, r / SIDE))?;
            let v = t[((r % SIDE) * SIDE + c % SIDE) as usize];
            v.is_finite().then_some(v as f64)
        })
    }

    /// The height of a building from places inside it: the upper part of what is seen there,
    /// as the edges blur down into the street. None where too little is seen.
    pub fn of(&self, inside: &[(f64, f64)]) -> Option<f64> {
        let mut v: Vec<f64> = inside.iter().filter_map(|p| self.at(p.0, p.1)).collect();
        if v.len() * 3 < inside.len() || v.is_empty() {
            return None;
        }
        v.sort_by(f64::total_cmp);
        Some(v[(v.len() - 1) * 3 / 4])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn s2_cells_are_named_as_googles_library_names_them() {
        // (from s2sphere: Morón, Rafael Castillo, Laferrere; then each face of the cube)
        for (la, lo, t) in [(-34.653, -58.619, "95bcc"), (-34.716, -58.624, "95bcc"), (-34.747, -58.592, "95bcc")] {
            assert_eq!(s2_token(la, lo, 7), t);
        }
        assert_eq!(s2_token(-34.747, -58.592, 10), "95bcc5");
        assert_eq!(s2_token(-34.653, -58.619, 6), "95bd");
        for (la, lo, t) in FACES {
            assert_eq!(s2_token(la, lo, 7), t, "{la} {lo}");
        }
    }

    const FACES: [(f64, f64, &str); 6] = include!("s2_faces.in");

    /// `testdata/gheights.tif` is written the way Google's are (three separate bands of
    /// floats, 512-value tiles, deflate with the floating point predictor, UTM 21S).
    #[test]
    fn a_file_written_as_googles_reads_back() {
        let bytes = include_bytes!("testdata/gheights.tif").to_vec();
        let size = bytes.len() as u64;
        let mut asked = 0;
        let remote = || Remote { get: |a: u64, n: u64| Ok(bytes[a as usize..(a + n) as usize].to_vec()), size, at: 0, blocks: HashMap::new() };
        let f = describe("t.tif", size, remote()).unwrap();
        assert_eq!((f.x0, f.y1, f.step, f.w, f.h, f.epsg), (351_000.0, 6_157_500.0, 0.5, 1100, 700, 32721));
        let mut d = opened(remote()).unwrap();
        assert_eq!(d.chunk_dimensions(), (SIDE, SIDE));
        let mut tiles = HashMap::new();
        for ty in 0..2 {
            for tx in 0..3 {
                tiles.insert((0, tx, ty), read_tile(&mut d, tx, ty).unwrap());
                asked += 1;
            }
        }
        assert_eq!(asked, 6);
        let h = Heights { files: vec![f], tiles };
        // the file: 3.5 m high in columns 200..240 of rows 100..130, 12 m at columns 1040..1080
        // of rows 600..640 (the last, partial tiles), nothing sure anywhere else
        let at = |c: f64, r: f64| {
            let (la, lo) = utm::inverse(351_000.0 + c * 0.5, 6_157_500.0 - r * 0.5, 21, false);
            (la, lo)
        };
        let see = |c: f64, r: f64| { let p = at(c, r); h.at(p.0, p.1) };
        assert_eq!(see(220.5, 110.5), Some(3.5));
        assert_eq!(see(1060.5, 620.5), Some(12.0));
        assert_eq!(see(300.5, 110.5), None);
        let row: Vec<_> = (0..8).map(|i| at(202.5 + i as f64 * 4.0, 115.5)).collect();
        assert_eq!(h.of(&row), Some(3.5));
        let mostly_out: Vec<_> = (0..12).map(|i| at(230.5 + i as f64 * 8.0, 115.5)).collect();
        assert_eq!(h.of(&mostly_out), None);
    }
}
