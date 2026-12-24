//! Garage entrances: a ramp over the kerb and a strip of concrete across the footway, one
//! object for each width, kerb and footway. Put where the user clicks on a road, or before
//! every garage gate of the buildings openMapper made.

use std::path::Path;

use glam::{DVec2, DVec3, Vec2, Vec3};
use omsi_map::MapObject;
use openmapper_mesh::{Material, Mesh, Model, Part};

use crate::assets::Assets;
use crate::doc::{tile_of, tile_origin, TileKey};
use crate::editable::Source;
use crate::editor::Editor;
use crate::i18n::tr;
use crate::install::Roots;
use crate::roads;

const FOLDER: &str = "Sceneryobjects\\openMapper\\Driveways";
const TEXTURE: &str = "om_driveway.png";
/// How far the ramp comes out over the roadway (m).
const OUT: f32 = 0.32;

/// One size of them, in whole steps so that a street of them shares a few files.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Size {
    /// The gate's width and the footway's depth (dm), the kerb's height (cm).
    pub wide: u16,
    pub deep: u16,
    pub kerb: u16,
}

impl Size {
    pub fn of(wide: f64, deep: f64, kerb: f64) -> Size {
        Size { wide: ((wide * 5.0).round() * 2.0).clamp(20.0, 80.0) as u16, deep: ((deep * 5.0).round() * 2.0).clamp(4.0, 80.0) as u16, kerb: (kerb * 100.0).round().clamp(2.0, 40.0) as u16 }
    }

    fn stem(&self) -> String {
        format!("driveway-{}-{}-{}", self.wide, self.deep, self.kerb)
    }

    /// The object's file, made the first time.
    pub fn file(&self, content: &Path) -> anyhow::Result<String> {
        let stem = self.stem();
        let rel = format!("{FOLDER}\\{stem}.sco");
        let path = omsi_cfg::resolve_path(content, &rel);
        if !path.is_file() {
            let dir = path.parent().unwrap_or(content).join("texture");
            std::fs::create_dir_all(&dir)?;
            let tex = dir.join(TEXTURE);
            if !tex.is_file() {
                picture().save(&tex)?;
            }
            let roots = Roots { omsi: content.to_path_buf(), content: content.to_path_buf() };
            crate::editable::save(&roots, &rel, &self.source())?;
        }
        Ok(rel)
    }

    /// The model: its middle on the kerb line at the roadway's height, x along the road, y
    /// away from it.
    pub fn source(&self) -> Source {
        let (w, d, k) = (self.wide as f32 / 20.0, self.deep as f32 / 10.0, self.kerb as f32 / 100.0);
        let mut m = Mesh::default();
        let mut face = |p: &[Vec3], uv: &dyn Fn(Vec3) -> Vec2| {
            let v: Vec<u32> = p.iter().map(|p| m.add_vertex(*p)).collect();
            m.add_face(v, p.iter().map(|p| uv(*p)).collect(), 0);
        };
        // (2 m of concrete to the picture's upper part, the ramp's ribs in its lower quarter)
        let top = k + 0.012;
        // the strip across the footway, in lengths of the picture's own
        let mut y = 0.0;
        while y < d - 0.01 {
            let e = (y + 2.0).min(d);
            face(&[Vec3::new(-w, y, top), Vec3::new(w, y, top), Vec3::new(w, e, top), Vec3::new(-w, e, top)], &|p| Vec2::new((p.x + w) / 2.0, 0.01 + (p.y - y) / 2.0 * 0.6));
            y = e;
        }
        // its edges, for where the footway lies a little lower
        let low = k - 0.02;
        let edge = |p: Vec3| Vec2::new((p.x + p.y) / 2.0, if p.z > low + 0.01 { 0.63 } else { 0.66 });
        face(&[Vec3::new(-w, d, low), Vec3::new(-w, 0.0, low), Vec3::new(-w, 0.0, top), Vec3::new(-w, d, top)], &edge);
        face(&[Vec3::new(w, 0.0, low), Vec3::new(w, d, low), Vec3::new(w, d, top), Vec3::new(w, 0.0, top)], &edge);
        face(&[Vec3::new(w, d, low), Vec3::new(-w, d, low), Vec3::new(-w, d, top), Vec3::new(w, d, top)], &edge);
        // the ramp, wider at its foot, and its two slanted sides
        let (f, g) = (w + 0.18, 0.006);
        let ramp = |p: Vec3| Vec2::new((p.x + w) / 2.0, 0.72 + (1.0 - (p.y + OUT) / OUT) * 0.26);
        face(&[Vec3::new(-w, -OUT, g), Vec3::new(w, -OUT, g), Vec3::new(w, 0.0, top), Vec3::new(-w, 0.0, top)], &ramp);
        face(&[Vec3::new(-f, 0.0, g), Vec3::new(-w, -OUT, g), Vec3::new(-w, 0.0, top)], &ramp);
        face(&[Vec3::new(w, -OUT, g), Vec3::new(f, 0.0, g), Vec3::new(w, 0.0, top)], &ramp);
        let material = Material { name: "Concrete".into(), color: [1.0; 4], texture: Some(TEXTURE.into()), specular: [0.02; 3], ..Default::default() };
        Source { name: format!("Garage entrance {:.1} m", self.wide as f32 / 10.0), model: Model { parts: vec![Part::new("Body", m)], materials: vec![material] }, abs_height: true, ..Default::default() }
    }
}

/// Smoothed concrete with its joints and tyre marks, and the ribbed ramp below it.
fn picture() -> image::RgbaImage {
    let noise = |x: i32, y: i32| { let n = (x.wrapping_mul(374_761_393) ^ y.wrapping_mul(668_265_263)).wrapping_mul(1_274_126_177); ((n ^ (n >> 15)) & 0xff) as f32 / 255.0 };
    let soft = |x: f32, y: f32, step: f32| {
        let (u, v) = (x / step, y / step);
        let (i, j) = (u.floor(), v.floor());
        let (a, b) = (u - i, v - j);
        // (wrapping round the picture, 512 across)
        let n = (512.0 / step) as i32;
        let at = |di: i32, dj: i32| noise((i as i32 + di).rem_euclid(n), (j as i32 + dj).rem_euclid(n));
        (at(0, 0) * (1.0 - a) + at(1, 0) * a) * (1.0 - b) + (at(0, 1) * (1.0 - a) + at(1, 1) * a) * b
    };
    image::RgbaImage::from_fn(512, 512, |x, y| {
        let (fx, fy) = (x as f32, y as f32);
        let mut c = 0.60 + (soft(fx, fy, 64.0) - 0.5) * 0.12 + (soft(fx, fy, 16.0) - 0.5) * 0.06 + (noise(x as i32, y as i32) - 0.5) * 0.05;
        if y < 320 {
            // a joint across every metre, darker tracks where wheels go
            if y % 154 < 2 || x % 256 < 2 {
                c -= 0.16;
            }
            c -= ((fx / 512.0 * std::f32::consts::TAU).cos() * 0.5 + 0.5) * 0.05;
        } else if y >= 365 {
            // the ribs of the ramp, slanted
            let r = ((fx + (fy - 365.0) * 0.8) / 32.0).rem_euclid(1.0);
            c += if r < 0.18 { -0.15 } else if r < 0.3 { 0.05 } else { 0.0 } - 0.05;
            // (dirt in the gutter)
            c -= ((fy - 470.0) / 42.0).clamp(0.0, 1.0) * 0.12;
        }
        let px = |k: f32| ((c * k).clamp(0.0, 1.0) * 255.0) as u8;
        image::Rgba([px(1.0), px(0.985), px(0.95), 255])
    })
}

/// The garage gates of a made building: the middle of each at the ground (in the object's own
/// frame), the way out of it, its width.
pub fn gates(src: &Source) -> Vec<(DVec2, DVec2, f64)> {
    use crate::zone::look::paint::{gate_of, Cell};
    let mut out: Vec<(DVec2, DVec2, f64)> = Vec::new();
    for part in &src.model.parts {
        for (n, f) in part.mesh.faces.iter().enumerate() {
            let normal = part.mesh.face_normal(n);
            // (only what is painted as made: a wall given a photo since has no gate known)
            let painted = src.model.materials.get(f.material as usize).and_then(|m| m.texture.as_deref()).is_some_and(|t| t.to_lowercase().starts_with("barrio"));
            if !painted || normal.z.abs() > 0.1 || f.uvs.len() < 3 {
                continue;
            }
            let mid = f.uvs.iter().copied().sum::<Vec2>() / f.uvs.len() as f32;
            let Some((cell, x, w, across)) = gate_of(mid) else { continue };
            let (o, s): ([f32; 2], [f32; 2]) = Cell::uv(cell);
            // (where along the wall a place across the cell lies)
            let pts: Vec<(f32, Vec3)> = f.verts.iter().zip(&f.uvs).map(|(v, t)| ((t.x - o[0]) / s[0], part.mesh.positions[*v as usize])).collect();
            let (a, b) = (pts.iter().min_by(|p, q| p.0.total_cmp(&q.0)).unwrap(), pts.iter().max_by(|p, q| p.0.total_cmp(&q.0)).unwrap());
            if b.0 - a.0 < 0.5 {
                continue;
            }
            let at = |u: f32| a.1.lerp(b.1, (u - a.0) / (b.0 - a.0));
            let (l, r) = (at((x / across) as f32).truncate().as_dvec2(), at(((x + w) / across) as f32).truncate().as_dvec2());
            let c = (l + r) * 0.5;
            if !out.iter().any(|g| (g.0 - c).length() < 0.5) {
                out.push((c, normal.truncate().as_dvec2().normalize_or_zero(), (r - l).length()));
            }
        }
    }
    out
}

/// A place on a kerb: the point on the kerb line at the roadway's height, the way away from
/// the road, the footway's depth, the kerb's height, and the road's own slope there.
struct Kerb {
    at: DVec3,
    out: DVec2,
    deep: f64,
    kerb: f64,
    along: DVec2,
    slope: f64,
}

/// The kerbs of road types, read once each.
struct Types<'a> {
    roots: &'a Roots,
    known: std::collections::HashMap<(String, bool), Option<(f64, f64, f64, f64)>>,
}

impl Types<'_> {
    fn of(roots: &Roots) -> Types<'_> {
        Types { roots, known: Default::default() }
    }

    /// On the side `hand` (1 right, -1 left) of a road type: how far out its kerb is, the
    /// roadway's height there, the kerb's, and the footway's depth. None: no kerb and footway.
    fn kerb(&mut self, file: &str, hand: f64) -> Option<(f64, f64, f64, f64)> {
        let roots = self.roots;
        *self.known.entry((file.to_lowercase(), hand > 0.0)).or_insert_with(|| {
            let path = [&roots.content, &roots.omsi].iter().map(|r| omsi_cfg::resolve_path(r, file)).find(|p| p.is_file())?;
            let sli = crate::sli::Sli::from_bytes(&std::fs::read(path).ok()?);
            let z = |x: f64| crate::sli::edit::surface_at(&sli, x * hand);
            let lane = sli.paths.iter().filter(|p| p.kind == 0).map(|p| p.x * hand).fold(f64::MIN, f64::max);
            if lane < -50.0 {
                return None;
            }
            // (out from the outer lane to where the surface steps up)
            let road = z(lane);
            let edge = (0..200).map(|i| lane + i as f64 * 0.05).find(|x| z(*x + 0.05) - z(*x) > 0.02 && z(*x + 0.05) - road > 0.03)? + 0.05;
            let (low, walk) = (z(edge - 0.12), z(edge + 0.35));
            let far = sli.profiles.iter().flat_map(|p| &p.pts).filter(|q| (q.h - walk).abs() < 0.06).map(|q| q.x * hand).fold(edge, f64::max);
            (walk - low < 0.45 && far - edge > 0.4).then_some((edge, low, walk - low, far - edge))
        })
    }
}

impl Editor {
    /// The kerb nearest `p`, no farther than `reach`; `seen`: only one that lies that way.
    fn kerb_near(&self, assets: &mut Assets, types: &mut Types, p: DVec2, reach: f64, seen: Option<DVec2>) -> Option<Kerb> {
        let doc = self.doc.as_ref()?;
        let mut best: Option<(f64, Kerb)> = None;
        let c = tile_of(p);
        for k in (-1..=1).flat_map(|x| (-1..=1).map(move |y| (c.0 + x, c.1 + y))) {
            let Some(t) = doc.tiles.get(&k) else { continue };
            for s in t.tile.splines.iter().filter(|s| !s.deleted && s.length > 1.0) {
                let curve = omsi_geometry::SplineCurve::from_map(s, tile_origin(k));
                if (curve.point_at(s.length * 0.5).truncate() - p).length() > s.length * 0.5 + 40.0 {
                    continue;
                }
                let Some(m) = assets.spline(&s.file) else { continue };
                if !m.joinable() || m.is_track() {
                    continue;
                }
                let n = (s.length / 0.5).ceil() as usize;
                let (d, at) = (0..=n).map(|i| s.length * i as f64 / n as f64).map(|at| ((curve.point_at(at).truncate() - p).length(), at)).min_by(|a, b| a.0.total_cmp(&b.0)).unwrap();
                if d > 30.0 {
                    continue;
                }
                let (h, on) = (curve.heading_at(at), curve.point_at(at));
                let x = (p - on.truncate()).dot(roads::right(h));
                let side = if x >= 0.0 { 1.0 } else { -1.0 };
                let hand = side * if s.mirror { -1.0 } else { 1.0 };
                let Some((edge, road, kerb, deep)) = types.kerb(&s.file, hand) else { continue };
                let out = roads::right(h) * side;
                let q = on.truncate() + out * edge;
                let off = (q - p).length();
                if off > reach || seen.is_some_and(|w| (q - p).dot(w) < off * 0.7) || best.as_ref().is_some_and(|b| b.0 <= off) {
                    continue;
                }
                let slope = (curve.point_at((at + 1.0).min(s.length)).z - curve.point_at((at - 1.0).max(0.0)).z) / ((at + 1.0).min(s.length) - (at - 1.0).max(0.0)).max(0.1);
                best = Some((off, Kerb { at: q.extend(on.z + road), out, deep, kerb, along: roads::dir(h), slope }));
            }
        }
        best.map(|b| b.1)
    }

    /// The entrance's object put at a kerb, inside an open history step. False: one is there
    /// already, or it could not be made.
    fn put_driveway(&mut self, content: &Path, k: &Kerb, wide: f64, taken: &mut Vec<DVec2>) -> bool {
        let p = k.at.truncate();
        if taken.iter().any(|t| (*t - p).length() < 1.8) {
            return false;
        }
        let rel = match Size::of(wide, k.deep, k.kerb).file(content) {
            Ok(r) => r,
            Err(e) => {
                log::warn!("garage entrance: {e}");
                return false;
            }
        };
        let Some(doc) = self.doc.as_mut() else { return false };
        let tk: TileKey = tile_of(p);
        if !doc.tiles.contains_key(&tk) {
            return false;
        }
        self.history.touch_tile(doc, tk);
        // (as steep as the road along it; level across)
        let rot = crate::editor::lean_rotation(roads::heading_of(k.out), &|q| k.slope * (q - p).dot(k.along), p);
        let org = tile_origin(tk);
        let id = doc.new_id();
        let t = doc.tiles.get_mut(&tk).unwrap();
        t.tile.objects.push(MapObject { file: rel, id, pos: [p.x - org.x, p.y - org.y, k.at.z], rot, ..Default::default() });
        t.touch_content();
        taken.push(p);
        true
    }

    fn driveways(&self) -> Vec<DVec2> {
        self.doc.iter().flat_map(|d| d.tiles.iter()).flat_map(|(k, t)| t.tile.objects.iter().filter(|o| o.file.to_lowercase().starts_with(&FOLDER.to_lowercase())).map(move |o| tile_origin(*k) + DVec2::new(o.pos[0], o.pos[1]))).collect()
    }

    /// The entrances before the gates of these buildings taken away (they are to be moved).
    /// How many there were.
    pub fn take_driveways_of(&mut self, roots: &Roots, ids: &[i64]) -> usize {
        let Some(doc) = self.doc.as_mut() else { return 0 };
        let ids: std::collections::HashSet<i64> = ids.iter().copied().collect();
        let is_one = |f: &str| f.to_lowercase().starts_with(&FOLDER.to_lowercase());
        if !doc.tiles.values().any(|t| t.tile.objects.iter().any(|o| is_one(&o.file))) {
            return 0;
        }
        let mut known: std::collections::HashMap<String, Vec<(DVec2, DVec2, f64)>> = Default::default();
        let mut before = Vec::new();
        for (k, t) in &doc.tiles {
            for o in t.tile.objects.iter().filter(|o| ids.contains(&o.id)) {
                let g = known.entry(o.file.to_lowercase()).or_insert_with(|| if crate::editable::is_editable(roots, &o.file) { crate::editable::load(roots, &o.file).map(|s| gates(&s)).unwrap_or_default() } else { Vec::new() });
                let at = tile_origin(*k) + DVec2::new(o.pos[0], o.pos[1]);
                before.extend(g.iter().map(|(p, n, _)| (at + roads::turn_cw(*p, o.rot[0]), roads::turn_cw(*n, o.rot[0]))));
            }
        }
        // (straight out from the gate, as far as they are put)
        let of_these = |p: DVec2| before.iter().any(|(g, out)| { let d = p - *g; (-0.5..13.0).contains(&d.dot(*out)) && d.perp_dot(*out).abs() < 1.0 });
        self.history.begin(driveway_name());
        let mut n = 0;
        for k in doc.tiles.keys().copied().collect::<Vec<_>>() {
            let gone = |o: &MapObject| is_one(&o.file) && of_these(tile_origin(k) + DVec2::new(o.pos[0], o.pos[1]));
            if !doc.tiles[&k].tile.objects.iter().any(&gone) {
                continue;
            }
            self.history.touch_tile(doc, k);
            if let Some(t) = doc.tiles.get_mut(&k) {
                let was = t.tile.objects.len();
                t.tile.objects.retain(|o| !gone(o));
                n += was - t.tile.objects.len();
                t.touch_content();
            }
        }
        if n > 0 { self.history.commit() } else { self.history.cancel() }
        n
    }

    /// An entrance `wide` m across at the kerb nearest a click.
    pub fn driveway_at(&mut self, assets: &mut Assets, roots: &Roots, p: DVec2, wide: f64) -> bool {
        let Some(k) = self.kerb_near(assets, &mut Types::of(roots), p, 6.0, None) else {
            self.error(tr("No kerb with a footway here", "Здесь нет бордюра с тротуаром"));
            return false;
        };
        let mut taken = self.driveways();
        self.history.begin(driveway_name());
        let done = self.put_driveway(&roots.content, &k, wide, &mut taken);
        if done { self.history.commit() } else { self.history.cancel() }
        if !done {
            self.error(tr("There is one here already", "Здесь уже есть такой"));
        }
        done
    }

    /// An entrance before every garage gate of the buildings openMapper made (`only`: those
    /// objects; else all on the map) that has a kerb in front. How many were put.
    pub fn driveways_at_gates(&mut self, assets: &mut Assets, roots: &Roots, only: Option<&[i64]>) -> usize {
        let Some(doc) = self.doc.as_ref() else { return 0 };
        let mut known: std::collections::HashMap<String, Vec<(DVec2, DVec2, f64)>> = Default::default();
        let mut wanted = Vec::new();
        for (k, t) in &doc.tiles {
            for o in &t.tile.objects {
                if only.is_some_and(|v| !v.contains(&o.id)) || !o.file.to_lowercase().starts_with("sceneryobjects\\openmapper\\") {
                    continue;
                }
                let g = known.entry(o.file.to_lowercase()).or_insert_with(|| if crate::editable::is_editable(roots, &o.file) { crate::editable::load(roots, &o.file).map(|s| gates(&s)).unwrap_or_default() } else { Vec::new() });
                let at = tile_origin(*k) + DVec2::new(o.pos[0], o.pos[1]);
                wanted.extend(g.iter().map(|(p, n, w)| (at + roads::turn_cw(*p, o.rot[0]), roads::turn_cw(*n, o.rot[0]), *w)));
            }
        }
        let mut taken = self.driveways();
        let mut types = Types::of(roots);
        self.history.begin(driveway_name());
        let mut n = 0;
        for (p, out, w) in wanted {
            if let Some(k) = self.kerb_near(assets, &mut types, p, 12.0, Some(out)) {
                n += self.put_driveway(&roots.content, &k, w + 0.3, &mut taken) as usize;
            }
        }
        if n > 0 { self.history.commit() } else { self.history.cancel() }
        n
    }
}

pub fn driveway_name() -> &'static str {
    tr("Garage entrance", "Въезд в гараж")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::zone::look::{House, Kind, Side};

    fn house(seed: u64, w: f64) -> House {
        House { rings: vec![vec![DVec2::ZERO, DVec2::new(w, 0.0), DVec2::new(w, 12.0), DVec2::new(0.0, 12.0)]], sides: vec![Side::Front, Side::Party, Side::Back, Side::Party], kind: Kind::House, floors: 1, height: 3.2, seed }
    }

    fn source(h: &House) -> Source {
        Source { model: Model { parts: vec![Part::new("Building", h.build())], materials: vec![Material { texture: Some("barrio_v1.dds".into()), ..Default::default() }] }, ..Default::default() }
    }

    #[test]
    fn the_gates_of_made_houses_are_found() {
        let mut found = 0;
        for seed in 0..60 {
            let g = gates(&source(&house(seed, 8.0)));
            assert!(g.len() <= 1);
            for (p, out, w) in g {
                assert!(p.y.abs() < 1e-3 && (0.8..7.2).contains(&p.x) && out.y < -0.99 && (2.2..2.8).contains(&w), "{p} {out} {w}");
                found += 1;
            }
        }
        assert!((25..60).contains(&found), "{found} of 60");
    }

    #[test]
    fn an_entrance_lies_over_the_kerb() {
        let s = Size::of(2.9, 3.0, 0.15);
        let m = &s.source().model.parts[0].mesh;
        let (lo, hi) = m.bounds().unwrap();
        assert!((lo.y + 0.32).abs() < 1e-4 && (hi.y - 3.0).abs() < 1e-4 && hi.z > 0.15 && hi.z < 0.18 && lo.z >= 0.0, "{lo} {hi}");
        assert!((0..m.faces.len()).all(|f| m.face_normal(f).z > -1e-3), "nothing faces down");
        assert!(m.faces.iter().all(|f| f.uvs.iter().all(|u| u.y > 0.0 && u.y < 1.0)));
    }
}

#[cfg(test)]
mod on_a_map {
    use super::*;
    use crate::editor::line236_tests::{begin, draw};
    use crate::zone::look::{House, Kind, Side};

    /// A street with houses along its north side: an entrance before each gate, once; and one
    /// by a click on the other side.
    #[test]
    fn entrances_before_the_gates_of_a_street() {
        let (mut ed, mut a, d) = begin("driveways");
        let tex = |n: &str| { let p = d.join(n); image::RgbaImage::from_pixel(32, 32, image::Rgba([120, 120, 120, 255])).save(&p).unwrap(); p };
        let spec = crate::road_maker::RoadSpec { name: "Calle".into(), roadway_tex: tex("road.png"), footway_tex: tex("walk.png"), ..Default::default() };
        let rel = spec.write(&d.join("content")).unwrap();
        assert!(a.spline_wait(&rel, 5000).is_some());
        ed.road_type = Some(rel);
        draw(&mut ed, &mut a, &[DVec2::new(30., 100.), DVec2::new(200., 100.)]);
        let roots = Roots { omsi: d.join("omsi"), content: d.join("content") };
        let mut with_gate = 0;
        for i in 0..14u64 {
            let h = House { rings: vec![vec![DVec2::ZERO, DVec2::new(8.0, 0.0), DVec2::new(8.0, 12.0), DVec2::new(0.0, 12.0)]], sides: vec![Side::Front, Side::Party, Side::Back, Side::Party], kind: Kind::House, floors: 1, height: 3.2, seed: i };
            let rel = crate::zone::look::make(&roots, "M", &h).unwrap();
            with_gate += gates(&crate::editable::load(&roots, &rel).unwrap()).len();
            let doc = ed.doc.as_mut().unwrap();
            let id = doc.new_id();
            doc.tiles.get_mut(&(0, 0)).unwrap().tile.objects.push(MapObject { file: rel, id, pos: [45.0 + 9.0 * i as f64, 106.6, 0.0], ..Default::default() });
        }
        assert!(with_gate > 5);
        assert_eq!(ed.driveways_at_gates(&mut a, &roots, None), with_gate);
        assert_eq!(ed.driveways_at_gates(&mut a, &roots, None), 0, "not twice");
        assert!(ed.driveway_at(&mut a, &roots, DVec2::new(60.0, 95.0), 3.0));
        assert!(!ed.driveway_at(&mut a, &roots, DVec2::new(120.0, 40.0), 3.0), "no kerb there");
        let road = ed.doc.as_ref().unwrap().tiles[&(0, 0)].tile.splines[0].pos[2];
        let all: Vec<MapObject> = ed.doc.as_ref().unwrap().tiles[&(0, 0)].tile.objects.iter().filter(|o| o.file.contains("Driveways")).cloned().collect();
        assert_eq!(all.len(), with_gate + 1);
        for o in &all {
            let north = o.pos[1] > 100.0;
            assert!((o.pos[1] - if north { 103.5 } else { 96.5 }).abs() < 0.08, "on the kerb line: {:?}", o.pos);
            assert!(roads::signed_deg(o.rot[0] - if north { 0.0 } else { 180.0 }).abs() < 0.5, "away from the road: {:?}", o.rot);
            assert!((o.pos[2] - road - 0.1).abs() < 0.02 && o.file.contains("-30-15"), "{} {:?}", o.file, o.pos);
        }
        let _ = std::fs::remove_dir_all(d);
    }

    /// `KIT_OUT=dir`: one entrance's triangles and picture, to draw them.
    #[test]
    fn an_entrance_to_look_at() {
        let Ok(out) = std::env::var("KIT_OUT") else { return };
        picture().save(format!("{out}/drive.png")).unwrap();
        let src = Size::of(2.9, 3.0, 0.15).source();
        let t = src.model.parts[0].mesh.triangles(30.0);
        let b: Vec<u8> = t.indices.iter().flat_map(|i| { let (p, u) = (t.positions[*i as usize], t.uvs[*i as usize]); [p.x, p.y, p.z, u.x, u.y] }).flat_map(f32::to_le_bytes).collect();
        std::fs::write(format!("{out}/drive.tri"), b).unwrap();
    }
}
