//! Photos on a building's walls: each wall (its faces that lie in one plane) can show a
//! picture of its own, stretched and moved as one likes. The building as it was is kept
//! beside it with the photos and where they lie, so every wall can be changed or put back
//! at any time.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use glam::{Vec2, Vec3};
use image::{imageops, Rgba, RgbaImage};
use openmapper_mesh::{Material, Model};
use serde::{Deserialize, Serialize};

use crate::editable::{self, Source};
use crate::i18n::tr;
use crate::install::Roots;

/// The largest side of a photo kept, and of a wall's picture (texels).
const PHOTO: u32 = 2048;
const PICTURE: u32 = 1024;
/// Texels a metre of wall gets, where that fits.
const FINE: f32 = 110.0;

/// A wall: where its picture lies, in the object's own metres.
#[derive(Debug, Clone)]
pub struct Wall {
    /// Its faces (part, face).
    pub faces: Vec<(usize, usize)>,
    /// Its lower left corner seen from outside, and the unit way to its right.
    pub origin: Vec3,
    pub right: Vec3,
    pub out: Vec3,
    pub size: Vec2,
    /// Its faces' outlines, in metres from the corner.
    pub outline: Vec<Vec<Vec2>>,
}

impl Wall {
    pub fn at(&self, p: Vec3) -> Vec2 {
        Vec2::new((p - self.origin).dot(self.right), p.z - self.origin.z)
    }

    pub fn middle(&self) -> Vec3 {
        self.origin + self.right * self.size.x * 0.5 + Vec3::Z * self.size.y * 0.5
    }
}

/// The walls of a model, going round it: upright, a metre high and a little more across at
/// least (a water tank on a roof has none).
pub fn walls(model: &Model) -> Vec<Wall> {
    struct F {
        id: (usize, usize),
        n: Vec3,
        pts: Vec<Vec3>,
        area: f32,
    }
    let mut left: Vec<F> = Vec::new();
    for (pi, part) in model.parts.iter().enumerate() {
        for fi in 0..part.mesh.faces.len() {
            let n = part.mesh.face_normal(fi);
            let pts: Vec<Vec3> = part.mesh.faces[fi].verts.iter().map(|v| part.mesh.positions[*v as usize]).collect();
            // (a footing below the ground is no part of a wall)
            if n.z.abs() < 0.25 && n.length_squared() > 0.5 && pts.iter().any(|p| p.z > 0.02) {
                left.push(F { id: (pi, fi), n: Vec3::new(n.x, n.y, 0.0).normalize(), area: part.mesh.face_area(fi), pts });
            }
        }
    }
    left.sort_by(|a, b| b.area.total_cmp(&a.area).then(a.id.cmp(&b.id)));
    let mut out: Vec<Wall> = Vec::new();
    while !left.is_empty() {
        let seed = left.remove(0);
        let n = seed.n;
        let right = Vec3::new(-n.y, n.x, 0.0);
        let plane = seed.pts[0].dot(n);
        let span = |f: &F| f.pts.iter().map(|p| p.dot(right)).fold((f32::MAX, f32::MIN), |a, v| (a.0.min(v), a.1.max(v)));
        let mut reach = span(&seed);
        let mut got = vec![seed];
        // (what lies in the same plane, give or take a window's reveal, and touches it)
        loop {
            let next = left.iter().position(|f| {
                let s = span(f);
                f.n.dot(n) > 0.94 && f.pts.iter().all(|p| (p.dot(n) - plane).abs() < 0.5) && s.0 <= reach.1 + 0.05 && s.1 >= reach.0 - 0.05
            });
            let Some(i) = next else { break };
            let f = left.remove(i);
            let s = span(&f);
            reach = (reach.0.min(s.0), reach.1.max(s.1));
            got.push(f);
        }
        let (z0, z1) = got.iter().flat_map(|f| f.pts.iter()).fold((f32::MAX, f32::MIN), |a, p| (a.0.min(p.z), a.1.max(p.z)));
        let z0 = if z1 > 1.0 { z0.max(0.0) } else { z0 };
        let size = Vec2::new(reach.1 - reach.0, z1 - z0);
        if size.x < 1.3 || size.y < 1.0 {
            continue;
        }
        let origin = right * reach.0 + n * plane + Vec3::Z * z0;
        let mut w = Wall { faces: got.iter().map(|f| f.id).collect(), origin, right, out: n, size, outline: Vec::new() };
        w.faces.sort_unstable();
        w.outline = got.iter().map(|f| f.pts.iter().map(|p| w.at(*p).max(Vec2::ZERO)).collect()).collect();
        out.push(w);
    }
    // round the building, from the largest wall on
    let c = out.iter().map(|w| w.middle()).sum::<Vec3>() / out.len().max(1) as f32;
    let turn = |w: &Wall| (w.middle() - c).y.atan2((w.middle() - c).x);
    let first = out.first().map(turn).unwrap_or(0.0);
    out.sort_by(|a, b| (turn(a) - first + 1e-3).rem_euclid(std::f32::consts::TAU).total_cmp(&(turn(b) - first + 1e-3).rem_euclid(std::f32::consts::TAU)));
    out
}

/// A photo on a wall: its lower left corner and size, in metres on the wall.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Photo {
    /// Its file in the building's `fotos` folder.
    pub file: String,
    pub x: f32,
    pub z: f32,
    pub w: f32,
    pub h: f32,
    /// Quarter turns clockwise, and mirrored.
    #[serde(default)]
    pub turns: u8,
    #[serde(default)]
    pub mirror: bool,
    /// Repeated over the whole wall; else what it does not cover is of this colour.
    #[serde(default)]
    pub repeat: bool,
    pub back: [u8; 3],
}

impl Photo {
    /// Stretched over the whole wall.
    pub fn fill(&mut self, wall: &Wall) {
        (self.x, self.z, self.w, self.h) = (0.0, 0.0, wall.size.x, wall.size.y);
    }

    /// As wide as the wall in its own proportions, from the ground up.
    pub fn fit(&mut self, wall: &Wall, size: (u32, u32)) {
        let (w, h) = if self.turns % 2 == 1 { (size.1, size.0) } else { size };
        (self.x, self.z, self.w, self.h) = (0.0, 0.0, wall.size.x, wall.size.x * h as f32 / w.max(1) as f32);
    }
}

/// A building's photos: what it was before them, and each wall's (by its first face).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Facade {
    pub before: Source,
    pub photos: BTreeMap<String, Photo>,
}

/// A wall's name in the file.
pub fn key(w: &Wall) -> String {
    w.faces.first().map(|f| format!("{}.{}", f.0, f.1)).unwrap_or_default()
}

fn file_of(roots: &Roots, rel: &str) -> PathBuf {
    let (dir, stem) = editable::folder_of(roots, rel);
    dir.join(format!("{stem}_fachada.json"))
}

pub fn photo_dir(roots: &Roots, rel: &str) -> PathBuf {
    editable::folder_of(roots, rel).0.join("fotos")
}

impl Facade {
    /// The building's photos as they were left, or none yet.
    pub fn open(roots: &Roots, rel: &str) -> anyhow::Result<Facade> {
        if let Some(f) = std::fs::read(file_of(roots, rel)).ok().and_then(|b| serde_json::from_slice(&b).ok()) {
            return Ok(f);
        }
        let before = editable::load(roots, rel).ok_or_else(|| anyhow::anyhow!("{}", tr("cannot read the object", "объект не читается")))?;
        Ok(Facade { before, photos: BTreeMap::new() })
    }

    /// The object made again with its photos on (its file and its walls' pictures written).
    pub fn apply(&self, roots: &Roots, rel: &str, walls: &[Wall]) -> anyhow::Result<()> {
        let (dir, stem) = editable::folder_of(roots, rel);
        let mut src = self.before.clone();
        std::fs::create_dir_all(dir.join("texture"))?;
        for (n, w) in walls.iter().enumerate() {
            let Some(p) = self.photos.get(&key(w)) else { continue };
            let photo = image::open(photo_dir(roots, rel).join(&p.file))?.to_rgba8();
            let pic = bake(w, p, &photo);
            let name = format!("{stem}_c{}.dds", n + 1);
            std::fs::write(dir.join("texture").join(&name), crate::import3d::textures::dds_dxt(&pic, 0))?;
            let m = src.model.materials.len() as u32;
            src.model.materials.push(Material { name: format!("Wall {}", n + 1), color: [1.0; 4], texture: Some(name), specular: [0.03; 3], ..Default::default() });
            // (half a texel in from the edges: the game repeats pictures, and the far edge
            // would show along this one)
            let (iw, ih) = (0.5 / pic.width() as f32, 0.5 / pic.height() as f32);
            for (pi, fi) in &w.faces {
                let mesh = &mut src.model.parts[*pi].mesh;
                let uvs = mesh.faces[*fi].verts.iter().map(|v| {
                    let q = w.at(mesh.positions[*v as usize]) / w.size;
                    Vec2::new(q.x.clamp(iw, 1.0 - iw), (1.0 - q.y).clamp(ih, 1.0 - ih))
                });
                let uvs: Vec<Vec2> = uvs.collect();
                mesh.faces[*fi].uvs = uvs;
                mesh.faces[*fi].material = m;
            }
        }
        for p in &mut src.model.parts {
            p.primitive = None;
        }
        editable::save(roots, rel, &src)?;
        let f = file_of(roots, rel);
        if self.photos.is_empty() {
            let _ = std::fs::remove_file(f);
        } else {
            std::fs::write(f, serde_json::to_vec(self)?)?;
        }
        Ok(())
    }
}

/// Take a photo in: turned as the camera held it, made smaller if it is huge, kept in the
/// building's own folder. Its file name and size.
pub fn take_in(roots: &Roots, rel: &str, from: &Path) -> anyhow::Result<(String, RgbaImage)> {
    use image::ImageDecoder;
    let mut d = image::ImageReader::open(from)?.with_guessed_format()?.into_decoder()?;
    let turned = d.orientation().unwrap_or(image::metadata::Orientation::NoTransforms);
    let mut img = image::DynamicImage::from_decoder(d)?;
    img.apply_orientation(turned);
    if img.width().max(img.height()) > PHOTO {
        img = img.resize(PHOTO, PHOTO, imageops::FilterType::Triangle);
    }
    let img = img.to_rgba8();
    let rgb = image::DynamicImage::ImageRgba8(img.clone()).to_rgb8();
    let dir = photo_dir(roots, rel);
    std::fs::create_dir_all(&dir)?;
    let name = format!("{:016x}.jpg", crate::geo::fetch::fnv(rgb.as_raw()));
    let mut out = std::io::BufWriter::new(std::fs::File::create(dir.join(&name))?);
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 92).encode_image(&rgb)?;
    Ok((name, img))
}

/// The usual colour along a photo's edges: what the wall round it is painted.
pub fn edge_colour(img: &RgbaImage) -> [u8; 3] {
    let (w, h) = img.dimensions();
    let mut v: Vec<[u8; 3]> = Vec::new();
    for y in (0..h).step_by((h / 40).max(1) as usize) {
        for x in [0, w - 1] {
            let p = img.get_pixel(x, y).0;
            v.push([p[0], p[1], p[2]]);
        }
    }
    std::array::from_fn(|c| {
        let mut k: Vec<u8> = v.iter().map(|p| p[c]).collect();
        k.sort_unstable();
        k[k.len() / 2]
    })
}

/// The photo turned and mirrored as it is shown.
pub fn oriented(img: &RgbaImage, turns: u8, mirror: bool) -> RgbaImage {
    let img = match turns % 4 {
        1 => imageops::rotate90(img),
        2 => imageops::rotate180(img),
        3 => imageops::rotate270(img),
        _ => img.clone(),
    };
    if mirror { imageops::flip_horizontal(&img) } else { img }
}

/// The texels a wall's picture gets: powers of two, as the game wants them.
fn picture_size(size: Vec2) -> (u32, u32) {
    let side = |m: f32| ((m * FINE) as u32).max(1).next_power_of_two().clamp(64, PICTURE);
    (side(size.x * 0.75), side(size.y * 0.75))
}

/// The wall's own picture, the photo laid on it as `p` says.
pub fn bake(wall: &Wall, p: &Photo, photo: &RgbaImage) -> RgbaImage {
    let (pw, ph) = picture_size(wall.size);
    let mut out = RgbaImage::from_pixel(pw, ph, Rgba([p.back[0], p.back[1], p.back[2], 255]));
    let photo = oriented(photo, p.turns, p.mirror);
    let (w, h) = (p.w.max(0.05), p.h.max(0.05));
    let scale = Vec2::new(pw as f32, ph as f32) / wall.size;
    let (nx, nz) = if p.repeat {
        // (which copies reach onto the wall, a few hundred at most)
        let r = |at: f32, side: f32, of: f32| (((-at) / side).floor().max(-200.0) as i32, ((of - at) / side).ceil().min(200.0) as i32);
        (r(p.x, w, wall.size.x), r(p.z, h, wall.size.y))
    } else {
        ((0, 1), (0, 1))
    };
    let mut kept: Option<((u32, u32, u32, u32, u32, u32), RgbaImage)> = None;
    for i in nx.0..nx.1 {
        for j in nz.0..nz.1 {
            let (x0, z0) = (p.x + i as f32 * w, p.z + j as f32 * h);
            // the part of it on the wall, in the picture's texels (y down)
            let left = (x0 * scale.x).round().max(0.0) as u32;
            let right = ((x0 + w) * scale.x).round().clamp(0.0, pw as f32) as u32;
            let top = ((wall.size.y - z0 - h) * scale.y).round().max(0.0) as u32;
            let low = ((wall.size.y - z0) * scale.y).round().clamp(0.0, ph as f32) as u32;
            if right <= left || low <= top {
                continue;
            }
            // and in the photo's
            let fx = |t: u32| ((t as f32 / scale.x - x0) / w * photo.width() as f32).clamp(0.0, photo.width() as f32);
            let fy = |t: u32| ((t as f32 / scale.y - (wall.size.y - z0 - h)) / h * photo.height() as f32).clamp(0.0, photo.height() as f32);
            let (cx, cy) = (fx(left).floor().min(photo.width() as f32 - 1.0) as u32, fy(top).floor().min(photo.height() as f32 - 1.0) as u32);
            let (cw, ch) = ((fx(right).ceil() as u32).max(cx + 1) - cx, (fy(low).ceil() as u32).max(cy + 1) - cy);
            let what = (cx, cy, cw, ch, right - left, low - top);
            if kept.as_ref().is_none_or(|k| k.0 != what) {
                let part = imageops::crop_imm(&photo, cx, cy, cw, ch).to_image();
                kept = Some((what, imageops::resize(&part, right - left, low - top, imageops::FilterType::Triangle)));
            }
            if let Some((_, img)) = &kept {
                imageops::overlay(&mut out, img, left as i64, top as i64);
            }
        }
    }
    for px in out.pixels_mut() {
        px.0[3] = 255;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::zone::look::{House, Kind, Side};
    use glam::DVec2;

    fn house() -> Source {
        let h = House { rings: vec![vec![DVec2::ZERO, DVec2::new(8.0, 0.0), DVec2::new(8.0, 12.0), DVec2::new(0.0, 12.0)]], sides: vec![Side::Front, Side::Party, Side::Back, Side::Party], kind: Kind::House, floors: 2, height: 6.0, seed: 5 };
        Source { model: Model { parts: vec![openmapper_mesh::Part::new("Building", h.build())], materials: vec![Material::default()] }, ..Default::default() }
    }

    /// Left red, right green, the lower half of both darker.
    fn photo() -> RgbaImage {
        RgbaImage::from_fn(400, 200, |x, y| {
            let v = if y < 100 { 240 } else { 120 };
            if x < 200 { Rgba([v, 0, 0, 255]) } else { Rgba([0, v, 0, 255]) }
        })
    }

    fn on(w: &Wall) -> Photo {
        let mut p = Photo { file: String::new(), x: 0.0, z: 0.0, w: 1.0, h: 1.0, turns: 0, mirror: false, repeat: false, back: [9, 9, 200] };
        p.fill(w);
        p
    }

    fn at(w: &Wall, img: &RgbaImage, x: f32, z: f32) -> [u8; 3] {
        let p = img.get_pixel((x / w.size.x * img.width() as f32) as u32, ((1.0 - z / w.size.y) * img.height() as f32) as u32).0;
        [p[0], p[1], p[2]]
    }

    #[test]
    fn a_house_has_its_four_walls_and_no_more() {
        let w = walls(&house().model);
        assert_eq!(w.len(), 4, "{:?}", w.iter().map(|w| (w.out, w.size)).collect::<Vec<_>>());
        for (i, a) in w.iter().enumerate() {
            // up to the top of the parapet, from the ground
            assert!((a.size.y - 6.45).abs() < 1e-3 && a.origin.z == 0.0);
            assert!(a.out.dot(w[(i + 1) % 4].out).abs() < 1e-3, "one after the other round it");
            // seen from outside its corner is on the left
            assert!(a.right.cross(Vec3::Z).dot(a.out) > 0.99);
        }
        assert!((w.iter().map(|w| w.size.x).sum::<f32>() - 40.0).abs() < 1e-3);
    }

    #[test]
    fn a_photo_is_stretched_and_moved_over_its_wall() {
        let w = &walls(&house().model).into_iter().find(|w| (w.size.x - 8.0).abs() < 0.01).unwrap();
        let mut p = on(w);
        let img = bake(w, &p, &photo());
        assert_eq!((at(w, &img, 1.0, 6.0), at(w, &img, 7.0, 6.0)), ([240, 0, 0], [0, 240, 0]));
        assert_eq!(at(w, &img, 1.0, 0.5), [120, 0, 0]);
        // half as wide, and up by a metre: the rest is the wall's own colour
        (p.w, p.z) = (4.0, 1.0);
        let img = bake(w, &p, &photo());
        assert_eq!((at(w, &img, 1.0, 6.0), at(w, &img, 3.0, 6.0), at(w, &img, 5.0, 6.0)), ([240, 0, 0], [0, 240, 0], [9, 9, 200]));
        assert_eq!(at(w, &img, 1.0, 0.5), [9, 9, 200]);
        // moved left past the edge, twice as wide: its right half only
        (p.x, p.w, p.z) = (-8.0, 16.0, 0.0);
        assert_eq!(at(w, &bake(w, &p, &photo()), 1.0, 6.0), [0, 240, 0]);
        // repeated: again from 4 m on
        (p.x, p.w, p.repeat) = (0.0, 4.0, true);
        let img = bake(w, &p, &photo());
        assert_eq!((at(w, &img, 5.0, 6.0), at(w, &img, 7.0, 6.0)), ([240, 0, 0], [0, 240, 0]));
        // mirrored; on its head
        (p.w, p.repeat, p.mirror) = (8.0, false, true);
        assert_eq!(at(w, &bake(w, &p, &photo()), 1.0, 6.0), [0, 240, 0]);
        (p.mirror, p.turns) = (false, 2);
        assert_eq!(at(w, &bake(w, &p, &photo()), 1.0, 6.0), [0, 120, 0]);
    }

    #[test]
    fn photos_go_on_come_back_and_come_off() {
        let dir = std::env::temp_dir().join(format!("openmapper-facade-{}", std::process::id()));
        let roots = Roots { omsi: dir.join("omsi"), content: dir.join("content") };
        let rel = "Sceneryobjects\\openMapper\\Buildings\\Mapa\\Bcasa.sco";
        editable::save(&roots, rel, &house()).unwrap();
        let was = editable::load(&roots, rel).unwrap();
        let from = dir.join("frente.png");
        photo().save(&from).unwrap();
        let mut f = Facade::open(&roots, rel).unwrap();
        let w = walls(&f.before.model);
        let (file, img) = take_in(&roots, rel, &from).unwrap();
        assert_eq!(img.dimensions(), (400, 200));
        f.photos.insert(key(&w[0]), Photo { file, ..on(&w[0]) });
        f.apply(&roots, rel, &w).unwrap();
        let now = editable::load(&roots, rel).unwrap();
        assert_eq!(now.model.materials.len(), 2);
        let (pi, fi) = w[0].faces[0];
        assert_eq!(now.model.parts[pi].mesh.faces[fi].material, 1);
        assert!(editable::folder_of(&roots, rel).0.join("texture").join("Bcasa_c1.dds").is_file());
        // the walls are the same ones when it is opened again, and it is put back whole
        let mut g = Facade::open(&roots, rel).unwrap();
        assert_eq!(g.photos, f.photos);
        assert_eq!(walls(&g.before.model).iter().map(key).collect::<Vec<_>>(), w.iter().map(key).collect::<Vec<_>>());
        g.photos.clear();
        g.apply(&roots, rel, &w).unwrap();
        assert_eq!(editable::load(&roots, rel).unwrap(), was);
        let _ = std::fs::remove_dir_all(dir);
    }
}
