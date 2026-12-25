//! Buildings the user has: the objects of a folder of his (and of the folders in it) put where
//! the buildings of a zone stand, in place of houses made for them. Nothing else is taken.
//! Each building's place gets the object that comes nearest to it in width, depth and height,
//! its front to the street and on its line, wall to wall with the one before; a long front gets
//! several. What is no building (a bench, a tree, a wall) is left out.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use glam::DVec2;

use super::look::Side;
use super::plan::{Lot, Object, Options};
use super::site::{Site, LOW};
use crate::assets::{Assets, ObjectModel};
use crate::building_gen::poly;
use crate::install::Roots;

/// The most objects of a folder that are looked at: they are all read first.
pub const MOST: usize = 1000;
/// How deep into folders within the folder.
const DEEP: usize = 8;
/// Smaller or lower than this is no building (m), and larger is a backdrop.
const LEAST: (f64, f64) = (2.4, 2.1);
const LARGEST: f64 = 160.0;
/// The widest gap to the building before that is closed (m).
const CLOSE: f64 = 3.0;

/// The side of the objects that goes to the street.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Front {
    /// The one with doors, windows and signs, as far as the model tells.
    #[default]
    Seen,
    /// Always the same of the object's own: ahead (+y), behind, right, left.
    Ahead,
    Behind,
    Right,
    Left,
}

impl Front {
    fn dir(self) -> Option<DVec2> {
        match self {
            Front::Seen => None,
            Front::Ahead => Some(DVec2::Y),
            Front::Behind => Some(-DVec2::Y),
            Front::Right => Some(DVec2::X),
            Front::Left => Some(-DVec2::X),
        }
    }
}

/// What a map calls a folder on the disk; None: it is not one of the `Sceneryobjects` the editor
/// reads. OMSI's own folder and openOMSI's content may both have one of that name: only the one
/// chosen is meant (`files`).
pub fn named(roots: &Roots, dir: &Path) -> Option<String> {
    let real = |p: &Path| std::fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf());
    let ways = [(roots.omsi.clone(), dir.to_path_buf()), (roots.content.clone(), dir.to_path_buf()), (real(&roots.omsi), real(dir)), (real(&roots.content), real(dir))];
    ways.iter().filter_map(|(r, d)| below(r, d)).find(|rel| rel.split('\\').next().is_some_and(|f| f.eq_ignore_ascii_case("sceneryobjects")))
}

/// A folder as 0.7.7 kept it, by its name on a map alone: OMSI's own, else openOMSI's.
pub fn found_again(roots: &Roots, rel: &str) -> Option<PathBuf> {
    let parts: Vec<&str> = rel.split(['\\', '/']).filter(|p| !p.is_empty()).collect();
    [&roots.omsi, &roots.content].into_iter().map(|r| parts.iter().fold(r.clone(), |p, x| p.join(x))).find(|p| p.is_dir())
}

/// `dir` as seen from `root`, with OMSI's backslashes.
fn below(root: &Path, dir: &Path) -> Option<String> {
    let text = |p: &Path| p.to_string_lossy().replace('/', "\\").trim_end_matches('\\').to_string();
    let (r, d) = (text(root) + "\\", text(dir));
    (d.len() > r.len() && d.is_char_boundary(r.len()) && d[..r.len()].to_lowercase() == r.to_lowercase()).then(|| d[r.len()..].to_string())
}

/// The objects in that very folder and in those in it, as a map names them.
pub fn files(roots: &Roots, dir: &Path) -> Vec<String> {
    fn walk(dir: &Path, rel: &str, deep: usize, out: &mut Vec<String>) {
        let Ok(d) = std::fs::read_dir(dir) else { return };
        for e in d.flatten() {
            let name = e.file_name().to_string_lossy().to_string();
            let path = e.path();
            if path.is_dir() {
                if deep > 0 {
                    walk(&path, &format!("{rel}\\{name}"), deep - 1, out);
                }
            } else if name.to_lowercase().ends_with(".sco") {
                out.push(format!("{rel}\\{name}"));
            }
        }
    }
    let mut out = Vec::new();
    if let Some(rel) = named(roots, dir) {
        walk(dir, &rel, DEEP, &mut out);
    }
    out.sort_by_key(|f| f.to_lowercase());
    // (too many: some of all of them, not the first letters of the alphabet)
    if out.len() > MOST {
        let n = out.len();
        out = (0..MOST).map(|i| std::mem::take(&mut out[i * n / MOST])).collect();
    }
    out
}

/// One of them as it stands: its box round its walls, in its own frame.
#[derive(Debug, Clone, PartialEq)]
pub struct Item {
    pub rel: String,
    /// The box's middle, the way its front looks, how wide it is across that and how deep.
    pub mid: DVec2,
    pub front: DVec2,
    pub wide: f64,
    pub deep: f64,
    pub high: f64,
}

/// What a folder has to put.
#[derive(Debug, Clone, Default)]
pub struct Shelf {
    pub items: Vec<Item>,
}

/// How much there is to see in the pictures of the objects, each read once and small.
#[derive(Default)]
struct Pictures(std::collections::HashMap<PathBuf, Option<(u32, u32, Vec<f32>)>>);

impl Pictures {
    /// The brightness of a picture (0..1) where a wall shows it.
    fn at(&mut self, file: &Path, uv: glam::Vec2) -> Option<f32> {
        let p = self.0.entry(file.to_path_buf()).or_insert_with(|| {
            let i = crate::models::picture(None, Some(file))?;
            let (w, h) = i.dimensions();
            let k = (w.max(h) as f32 / 1024.0).max(1.0);
            let i = image::imageops::thumbnail(&i, ((w as f32 / k) as u32).max(1), ((h as f32 / k) as u32).max(1));
            Some((i.width(), i.height(), i.pixels().map(|p| if p[3] < 40 { 0.3 } else { (p[0] as f32 * 0.3 + p[1] as f32 * 0.59 + p[2] as f32 * 0.11) / 255.0 }).collect()))
        });
        let (w, h, v) = p.as_ref()?;
        let on = |x: f32, n: u32| ((x.rem_euclid(1.0) * n as f32) as u32).min(n - 1);
        v.get((on(uv.y, *h) * w + on(uv.x, *w)) as usize).copied()
    }
}

/// A wall of an object: which way it looks, its area, its corners, its picture and where on it.
type Wall<'a> = (DVec2, f64, [glam::DVec3; 3], Option<(&'a Path, [glam::Vec2; 3])>);

/// How unlike itself a side is, as a door and windows make it: a blind wall is one colour.
fn busy<'a>(walls: impl Iterator<Item = &'a Wall<'a>>, pictures: &mut Pictures) -> f64 {
    let mut seen: Vec<f64> = Vec::new();
    for w in walls {
        let Some((file, uv)) = w.3 else { continue };
        // (a place on the wall for each fifth of a square metre)
        let n = ((w.1 * 5.0).sqrt().ceil() as usize).clamp(2, 24);
        for i in 0..n {
            for j in 0..n - i {
                let (a, b) = ((i as f32 + 0.33) / n as f32, (j as f32 + 0.33) / n as f32);
                if let Some(v) = pictures.at(file, uv[0] + (uv[1] - uv[0]) * a + (uv[2] - uv[0]) * b) {
                    seen.push(v as f64);
                }
            }
        }
    }
    if seen.len() < 6 {
        return 0.0;
    }
    let mean = seen.iter().sum::<f64>() / seen.len() as f64;
    (seen.iter().map(|v| (v - mean).powi(2)).sum::<f64>() / seen.len() as f64).sqrt()
}

impl Item {
    fn of(rel: &str, m: &ObjectModel, front: Front, pictures: &mut Pictures) -> Option<Item> {
        if m.tree.is_some() || m.is_tree || m.technical || m.surface || m.abs_height || !m.paths.is_empty() || !m.lights.is_empty() || m.light_head {
            return None;
        }
        // the triangles of what stands: a corner of them higher than a kerb or a low wall
        let mut tris: Vec<([glam::DVec3; 3], Option<(&Path, [glam::Vec2; 3])>)> = Vec::new();
        for part in &m.parts {
            for (from, n, slot) in &part.mesh.ranges {
                let file = part.materials.get(*slot as usize).and_then(|m| m.texture.as_deref());
                for t in part.mesh.indices.get(*from as usize..(from + n) as usize).unwrap_or(&[]).chunks_exact(3) {
                    let v = [0, 1, 2].map(|i| part.mesh.positions[t[i] as usize].as_dvec3());
                    if v.iter().any(|p| p.z >= LOW as f64) {
                        let uv = [0, 1, 2].map(|i| part.mesh.uvs.get(t[i] as usize).copied().unwrap_or_default());
                        tris.push((v, file.map(|f| (f, uv))));
                    }
                }
            }
        }
        // the way its walls run, and its box that way
        let steep: Vec<Wall> = tris
            .iter()
            .filter_map(|(t, on)| {
                let n = (t[1] - t[0]).cross(t[2] - t[0]);
                let flat = n.truncate();
                (n.length() > 1e-4 && flat.length() > 0.9 * n.length()).then(|| (flat.normalize(), n.length() * 0.5, *t, *on))
            })
            .collect();
        let s: DVec2 = steep.iter().map(|(n, a, ..)| DVec2::from_angle(n.to_angle() * 4.0) * *a).sum();
        let turn = if s.length() > 0.3 * steep.iter().map(|w| w.1).sum::<f64>() { s.to_angle() / 4.0 } else { 0.0 };
        // (a degree is a model not quite square, not one that stands askew)
        let x = if turn.abs() < 0.02 { DVec2::X } else { DVec2::from_angle(turn) };
        let y = x.perp();
        let (mut lo, mut hi, mut top) = (DVec2::splat(f64::MAX), DVec2::splat(f64::MIN), 0.0f64);
        for p in tris.iter().flat_map(|t| t.0.iter()) {
            let q = DVec2::new(p.truncate().dot(x), p.truncate().dot(y));
            (lo, hi, top) = (lo.min(q), hi.max(q), top.max(p.z));
        }
        let size = hi - lo;
        if tris.is_empty() || size.min_element() < LEAST.0 || top < LEAST.1 || size.max_element() > LARGEST {
            return None;
        }
        let c = (lo + hi) * 0.5;
        let mid = x * c.x + y * c.y;
        if mid.length() > LARGEST * 0.5 {
            return None;
        }
        let sides = [x, y, -x, -y];
        let half = |d: DVec2| if d.dot(x).abs() > 0.5 { size.x * 0.5 } else { size.y * 0.5 };
        let front = match front.dir() {
            Some(d) => sides.into_iter().max_by(|a, b| a.dot(d).total_cmp(&b.dot(d)))?,
            None => {
                // the side with the most on it; of two alike, the one its origin is on, and then
                // the way the editor has always taken for an object's front
                let mut score = |d: DVec2| {
                    let near = |p: glam::DVec3| (p.truncate() - mid).dot(d) > half(d) - 2.0;
                    let on = || steep.iter().filter(|w| w.0.dot(d).abs() > 0.8 && near((w.2[0] + w.2[1] + w.2[2]) / 3.0));
                    let busy = busy(on(), pictures);
                    let mut heights: Vec<i64> = Vec::new();
                    let mut n = 0;
                    for w in on() {
                        n += 1;
                        heights.extend(w.2.iter().map(|p| (p.z * 10.0).round() as i64));
                    }
                    heights.sort_unstable();
                    heights.dedup();
                    let origin = (-mid).dot(d) - half(d);
                    let there = origin.abs() < 0.12 * half(d) + 0.3 && half(d) > 1.5;
                    14.0 * busy + 0.5 * (1.0 + n as f64).ln() + 0.3 * (1.0 + heights.len() as f64).ln() + if there { 0.6 } else { 0.0 } + 0.15 * d.dot(DVec2::Y)
                };
                sides.map(|d| (score(d), d)).into_iter().max_by(|a, b| a.0.total_cmp(&b.0))?.1
            }
        };
        let deep = half(front) * 2.0;
        let wide = half(front.perp()) * 2.0;
        Some(Item { rel: rel.to_string(), mid, front, wide, deep, high: top })
    }

    /// Where it goes to stand with the middle of its front at `at`, looking the way `out` does:
    /// its origin and its heading.
    fn stand(&self, at: DVec2, out: DVec2) -> (DVec2, f64) {
        let turn = out.to_angle() - self.front.to_angle();
        let mid = at - out * (self.deep * 0.5);
        (mid - DVec2::from_angle(turn).rotate(self.mid), (-turn.to_degrees()).rem_euclid(360.0))
    }

    /// The ground it then takes.
    fn ground(&self, at: DVec2, out: DVec2) -> Vec<DVec2> {
        let along = out.perp() * (self.wide * 0.5);
        let back = at - out * self.deep;
        vec![back - along, at - along, at + along, back + along]
    }
}

/// A place's front: where it begins (left as one looks out of the house is its end), the way
/// it runs and looks, how long and how deep the place is.
#[derive(Debug, Clone, Copy)]
struct Place {
    from: DVec2,
    along: DVec2,
    out: DVec2,
    wide: f64,
    deep: f64,
    street: bool,
}

fn place_of(l: &Lot) -> Option<Place> {
    let r = l.rings().into_iter().next()?;
    let n = r.len();
    let edge = |k: usize| (r[k], r[(k + 1) % n]);
    let long = |k: &usize| { let (a, b) = edge(*k); a.distance(b) };
    let on: Vec<usize> = (0..n).filter(|k| l.house.sides.get(*k) == Some(&Side::Front)).collect();
    let k = on.iter().copied().max_by(|a, b| long(a).total_cmp(&long(b))).or_else(|| (0..n).max_by(|a, b| long(a).total_cmp(&long(b))))?;
    let (a, b) = edge(k);
    let along = (b - a).normalize_or_zero();
    if along == DVec2::ZERO {
        return None;
    }
    // (its corners run counter-clockwise)
    let out = DVec2::new(along.y, -along.x);
    let span = |d: DVec2| r.iter().map(|p| p.dot(d)).fold((f64::MAX, f64::MIN), |s, v| (s.0.min(v), s.1.max(v)));
    let ((x0, x1), (y0, _)) = (span(along), span(out));
    let line = a.dot(out);
    Some(Place { from: along * x0 + out * line, along, out, wide: x1 - x0, deep: line - y0, street: !on.is_empty() })
}

impl Shelf {
    /// The buildings among the objects (their pictures are looked at: not on the drawing thread).
    pub fn read(models: &[(String, Arc<ObjectModel>)], front: Front, stop: &AtomicBool) -> Shelf {
        let mut pictures = Pictures::default();
        Shelf { items: models.iter().take_while(|_| !stop.load(Ordering::Relaxed)).filter_map(|(f, m)| Item::of(f, m, front, &mut pictures)).collect() }
    }

    /// The objects' models, once they are there (see `unread`).
    pub fn models(assets: &mut Assets, files: &[String]) -> Vec<(String, Arc<ObjectModel>)> {
        files.iter().filter_map(|f| assets.object(f).map(|m| (f.clone(), m))).collect()
    }

    /// How many of the objects are still being read, each asked for.
    pub fn unread(assets: &mut Assets, files: &[String]) -> usize {
        files.iter().filter(|f| assets.object(f).is_none() && !assets.object_failed(f)).count()
    }

    /// The buildings' places filled with the objects. Those left empty, as nothing here is of
    /// their size, are counted.
    pub fn fill(&self, lots: Vec<Lot>, site: &Site, opt: &Options) -> (Vec<Lot>, usize) {
        let mut now = site.clone();
        let mut out: Vec<Lot> = Vec::new();
        let mut empty = 0;
        let mut row: Vec<(Lot, Place)> = lots.into_iter().filter_map(|l| place_of(&l).map(|p| (l, p))).collect();
        // (along each street, one after the other; those behind last)
        let key = |p: &Place| {
            let a = (p.along.to_angle().to_degrees() / 10.0).round() as i64;
            (!p.street, a.rem_euclid(36), (p.from.dot(p.out) / 4.0).round() as i64, (p.from.dot(p.along) * 100.0) as i64)
        };
        row.sort_by_key(|x| key(&x.1));
        let narrowest = self.items.iter().map(|i| i.wide).fold(f64::MAX, f64::min);
        for (l, mut p) in row {
            let mut n = 0;
            if p.street {
                // from the wall of the one before: a gap is closed, what it took is left to it
                let deep = |s: f64| [0.8, 2.5].iter().any(|d| now.taken(p.from + p.along * s - p.out * *d));
                let step = 0.1;
                if deep(0.05) {
                    let k = (1..=(p.wide / step) as usize).find(|k| !deep(*k as f64 * step));
                    let by = k.map_or(p.wide, |k| k as f64 * step);
                    (p.from, p.wide) = (p.from + p.along * by, p.wide - by);
                } else if let Some(k) = (1..=(CLOSE / step) as usize).find(|k| deep(-(*k as f64) * step)) {
                    let by = (k as f64 - 1.0) * step;
                    (p.from, p.wide) = (p.from - p.along * by, p.wide + by);
                }
            }
            while p.wide > 1.5 && n < 12 && !self.items.is_empty() {
                let salt = l.house.seed.wrapping_add(n * 7919);
                let Some(i) = self.best(&p, &l, &now, &out, salt, opt) else { break };
                let item = &self.items[i];
                let at = p.from + p.along * if p.street { item.wide * 0.5 } else { p.wide * 0.5 };
                let ring = item.ground(at, p.out);
                now.add_building(std::slice::from_ref(&ring));
                let (origin, turn) = item.stand(at, p.out);
                let mut house = l.house.clone();
                house.rings = vec![ring.iter().map(|q| *q - origin).collect()];
                out.push(Lot { at: origin, house, object: Some(Object { file: item.rel.clone(), turn }) });
                n += 1;
                // (what is left of a long front: another beside it, if one can be)
                p.from += p.along * item.wide;
                p.wide -= item.wide;
                if !p.street || p.wide < narrowest * 0.85 {
                    break;
                }
            }
            // (one that a wider neighbour stands on is not empty)
            empty += usize::from(n == 0 && !now.mostly_taken(&l.rings()));
        }
        (out, empty)
    }

    /// The object that goes best at the beginning of a place, and can stand there.
    fn best(&self, p: &Place, l: &Lot, now: &Site, put: &[Lot], salt: u64, opt: &Options) -> Option<usize> {
        let near: Vec<(&str, f64)> = put.iter().rev().take(400).filter_map(|o| Some((o.object.as_ref()?.file.as_str(), o.at.distance(p.from)))).filter(|o| o.1 < 90.0).collect();
        let mut all: Vec<(f64, usize)> = self
            .items
            .iter()
            .enumerate()
            .filter_map(|(k, i)| {
                let (w, d, h) = (i.wide / p.wide, i.deep / p.deep.max(1.0), i.high / l.house.height.max(2.5));
                // (behind the others there is only the room of what stood there)
                if (!p.street && (w > 1.1 || d > 1.1 || w < 0.4 || d < 0.4)) || w > 4.0 {
                    return None;
                }
                let over = |r: f64, much: f64| if r > 1.03 { much } else { 0.0 };
                let again = near.iter().filter(|o| o.0 == i.rel).map(|o| if o.1 < 35.0 { 0.45 } else { 0.15 }).fold(0.0, |a: f64, b| (a + b).min(1.2));
                let luck = crate::mapgen::buildings::chance(salt as i64, opt.seed, k as u64 + 50) * 0.2;
                Some((w.ln().abs() + over(w, 0.35) + 0.45 * d.ln().abs() + over(d, 0.15) + 0.3 * h.ln().abs() + again + luck, k))
            })
            .collect();
        all.sort_by(|a, b| a.0.total_cmp(&b.0));
        all.into_iter().take(40).map(|x| x.1).find(|k| {
            let i = &self.items[*k];
            let at = p.from + p.along * if p.street { i.wide * 0.5 } else { p.wide * 0.5 };
            let ring = vec![i.ground(at, p.out)];
            poly::area(&ring[0]) > 0.0 && !now.mostly_taken(&ring) && !now.mostly_paved(&ring)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::zone::plan::{lay_out, Ground};

    fn item(rel: &str, wide: f64, deep: f64) -> Item {
        Item { rel: rel.into(), mid: DVec2::new(1.0, -2.0), front: -DVec2::Y, wide, deep, high: 3.5 }
    }

    fn ground(x: f64, w: f64, d: f64, seed: u64) -> Ground {
        Ground { rings: vec![vec![DVec2::new(x, 6.0), DVec2::new(x + w, 6.0), DVec2::new(x + w, 6.0 + d), DVec2::new(x, 6.0 + d)]], seed, height: None, estimate: None, floors: None, class: String::new(), subtype: String::new() }
    }

    fn opt() -> Options {
        Options { to_street: false, ..Default::default() }
    }

    #[test]
    fn a_row_is_filled_with_the_folders_houses_wall_to_wall() {
        let site = Site::street(6.0);
        let lots = lay_out((0..8).map(|i| ground(-40.0 + i as f64 * 8.7, 8.66, 15.0, i + 1)).collect(), site.clone(), &opt()).lots;
        let shelf = Shelf { items: vec![item("a", 8.6, 14.0), item("b", 8.0, 16.0), item("c", 7.5, 12.0), item("d", 30.0, 30.0), item("tiny", 3.0, 3.0)] };
        let (put, empty) = shelf.fill(lots, &site, &opt());
        let names: Vec<&str> = put.iter().map(|l| l.object.as_ref().unwrap().file.as_str()).collect();
        println!("SHOW {names:?} empty {empty}");
        assert!(empty == 0 && put.len() >= 8);
        assert!(names.windows(2).filter(|w| w[0] == w[1]).count() <= 1, "not the same one after another");
        let mut spans: Vec<(f64, f64)> = put.iter().map(|l| { let r = &l.rings()[0]; (r.iter().map(|p| p.x).fold(f64::MAX, f64::min), r.iter().map(|p| p.x).fold(f64::MIN, f64::max)) }).collect();
        spans.sort_by(|a, b| a.0.total_cmp(&b.0));
        for w in spans.windows(2) {
            assert!((w[1].0 - w[0].1).abs() < 0.12, "a gap or one in the other: {w:?}");
        }
        for l in &put {
            let r = &l.rings()[0];
            assert!((r.iter().map(|p| p.y).fold(f64::MAX, f64::min) - 6.0).abs() < 1e-6, "on the street's line");
            // (its front, its own -y, looks at the street: as the object is, not turned)
            assert!(l.object.as_ref().unwrap().turn.min(360.0 - l.object.as_ref().unwrap().turn) < 1e-6);
        }
    }

    #[test]
    fn a_long_front_gets_several_and_what_stands_there_is_kept() {
        let mut site = Site::street(6.0);
        site.add_building(&[vec![DVec2::new(10.0, 6.0), DVec2::new(20.0, 6.0), DVec2::new(20.0, 20.0), DVec2::new(10.0, 20.0)]]);
        let lots = lay_out(vec![ground(-30.0, 39.0, 20.0, 5)], site.clone(), &opt()).lots;
        assert_eq!(lots.len(), 1);
        let shelf = Shelf { items: vec![item("a", 9.0, 14.0), item("b", 8.0, 12.0)] };
        let (put, _) = shelf.fill(lots, &site, &opt());
        assert_eq!(put.len(), 4, "{put:?}");
        assert!(put.iter().all(|l| l.rings()[0].iter().all(|p| p.x < 10.1)));
        // nothing of its size: the place stays empty and is told of
        let lots = lay_out(vec![ground(-30.0, 8.0, 12.0, 5)], site.clone(), &opt()).lots;
        assert_eq!(Shelf { items: vec![item("hall", 60.0, 60.0)] }.fill(lots, &site, &opt()).1, 1);
    }

    /// The user's report: OMSI's own folder chosen, and openOMSI's of the same name read.
    #[test]
    fn the_very_folder_chosen_is_read() {
        let d = std::env::temp_dir().join(format!("om-shelf-two-{}", std::process::id()));
        let roots = Roots { omsi: d.join("OMSI 2"), content: d.join("openOMSI").join("content") };
        let put = |root: &Path, rel: &str| { let f = root.join("Sceneryobjects").join(rel); std::fs::create_dir_all(f.parent().unwrap()).unwrap(); std::fs::write(f, "").unwrap(); };
        put(&roots.omsi, "Casas/a.sco");
        put(&roots.omsi, "Casas/Altas/b.SCO");
        put(&roots.omsi, "Otros/z.sco");
        put(&roots.content, "Casas/c.sco");
        // (as the program has them: openOMSI's before OMSI's own wherever both have a file)
        omsi_cfg::add_content_root(roots.content.clone());
        omsi_cfg::add_content_root(roots.omsi.clone());
        let casas = roots.omsi.join("Sceneryobjects").join("Casas");
        assert_eq!(files(&roots, &casas), ["Sceneryobjects\\Casas\\a.sco", "Sceneryobjects\\Casas\\Altas\\b.SCO"]);
        assert_eq!(files(&roots, &roots.omsi.join("Sceneryobjects")).len(), 3, "all of OMSI's own");
        assert_eq!(files(&roots, &roots.content.join("Sceneryobjects").join("Casas")), ["Sceneryobjects\\Casas\\c.sco"]);
        assert!(files(&roots, &casas).iter().all(|f| roots.resolve(f).is_file()), "the map finds them");
        assert_eq!(found_again(&roots, "Sceneryobjects\\Casas"), Some(casas));
        let _ = std::fs::remove_dir_all(d);
    }

    /// How many of many different houses, shops and sheds are told their front from.
    #[test]
    fn the_front_is_told_from_the_back() {
        use crate::zone::look::{self, House, Kind};
        let (mut a, d, ..) = crate::editor::tests::pocket_fixture("shelffront");
        let roots = Roots { omsi: d.join("omsi"), content: d.join("content") };
        look::write_pictures(&roots, "Front").unwrap();
        let files: Vec<(String, Kind)> = (0..90u64)
            .map(|i| {
                let (w, h) = (6.0 + (i % 9) as f64, 10.0 + (i % 7) as f64);
                let kind = [Kind::House, Kind::Shop, Kind::Shed][(i % 3) as usize];
                let ring = vec![DVec2::ZERO, DVec2::new(w, 0.0), DVec2::new(w, h), DVec2::new(0.0, h)];
                let floors = 1 + (i % 2) as u32;
                (look::make(&roots, "Front", &House { rings: vec![ring], sides: vec![Side::Front, Side::Party, Side::Back, Side::Party], kind, floors, height: floors as f64 * 3.2, seed: i * 977 + 5 }).unwrap(), kind)
            })
            .collect();
        let names: Vec<String> = files.iter().map(|f| f.0.clone()).collect();
        while Shelf::unread(&mut a, &names) > 0 {
            a.poll();
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        let t0 = std::time::Instant::now();
        let shelf = Shelf::read(&Shelf::models(&mut a, &names), Front::Seen, &Default::default());
        let good = |k: Option<Kind>| shelf.items.iter().filter(|i| files.iter().any(|f| f.0 == i.rel && k.is_none_or(|k| k == f.1))).map(|i| i.front.y < -0.9).fold((0, 0), |s, g| (s.0 + g as usize, s.1 + 1));
        println!("SHOW fronts told: {:?}; houses {:?}, shops {:?}, sheds {:?}; {:.1?}", good(None), good(Some(Kind::House)), good(Some(Kind::Shop)), good(Some(Kind::Shed)), t0.elapsed());
        let (n, of) = good(None);
        assert!(of == 90 && n * 10 >= of * 8);
        let _ = std::fs::remove_dir_all(d);
    }

    /// Real objects, made by the editor itself, read from a folder and stood along a street:
    /// their doors to it.
    #[test]
    fn a_folder_of_objects_is_read_and_each_looks_at_the_street() {
        use crate::zone::look::{self, House, Kind};
        let (mut a, d, ..) = crate::editor::tests::pocket_fixture("shelf");
        let roots = Roots { omsi: d.join("omsi"), content: d.join("content") };
        look::write_pictures(&roots, "Shelf").unwrap();
        // (houses drawn turned in their own files, so that the front is another side of each)
        let mut fronts: std::collections::HashMap<String, DVec2> = Default::default();
        for (i, deg) in [0.0f64, 90.0, 180.0, 270.0, 30.0].into_iter().enumerate() {
            let t = DVec2::from_angle(deg.to_radians());
            let ring: Vec<DVec2> = [(0.0, 0.0), (8.0 + i as f64 * 0.3, 0.0), (8.0 + i as f64 * 0.3, 13.0), (0.0, 13.0)].iter().map(|p| t.rotate(DVec2::new(p.0, p.1))).collect();
            let h = House { rings: vec![ring], sides: vec![Side::Front, Side::Party, Side::Back, Side::Party], kind: if i % 2 == 0 { Kind::House } else { Kind::Shop }, floors: 1, height: 3.4, seed: 40 + i as u64 };
            fronts.insert(look::make(&roots, "Shelf", &h).unwrap().to_lowercase(), t.rotate(-DVec2::Y));
        }
        let some = fronts.keys().next().unwrap().clone();
        let dir = roots.resolve(&some).parent().unwrap().to_path_buf();
        let (rel, files) = (named(&roots, &dir).expect("a folder of Sceneryobjects"), files(&roots, &dir));
        println!("SHOW {rel}: {} files", files.len());
        assert_eq!(files.len(), 5);
        assert!(named(&roots, &d).is_none() && named(&roots, &roots.content.join("Splines")).is_none());
        let t0 = std::time::Instant::now();
        while Shelf::unread(&mut a, &files) > 0 && t0.elapsed().as_secs() < 30 {
            a.poll();
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        let models = Shelf::models(&mut a, &files);
        let shelf = Shelf::read(&models, Front::Seen, &Default::default());
        assert_eq!(shelf.items.len(), 5);
        for i in &shelf.items {
            let real = fronts[&i.rel.to_lowercase()];
            println!("SHOW {} front {:.2?} is {real:.2?}, {:.1} x {:.1} x {:.1}", i.rel, i.front, i.wide, i.deep, i.high);
            assert!(i.front.dot(real) > 0.99, "{} looks {:?}, not {real:?}", i.rel, i.front);
        }
        let site = Site::street(6.0);
        let lots = lay_out((0..5).map(|i| ground(-20.0 + i as f64 * 9.0, 9.0, 14.0, i + 1)).collect(), site.clone(), &opt()).lots;
        let (put, empty) = shelf.fill(lots, &site, &opt());
        assert_eq!((put.len(), empty), (5, 0));
        for l in &put {
            // (as the map draws it: the front's own way, turned by its heading, is to the street)
            let o = l.object.as_ref().unwrap();
            let real = fronts[&o.file.to_lowercase()];
            let to = crate::zone::site::plan_of(glam::DVec3::ZERO, [o.turn, 0.0, 0.0], glam::Vec3::new(real.x as f32, real.y as f32, 0.0));
            assert!(to.y < -0.99, "{} looks {to:?}", o.file);
            // and its walls are inside the ground kept for it
            let m = a.object(&o.file).unwrap();
            let ring = &l.rings()[0];
            let (lo, hi) = ring.iter().fold((DVec2::splat(f64::MAX), DVec2::splat(f64::MIN)), |s, p| (s.0.min(*p), s.1.max(*p)));
            for p in m.parts.iter().flat_map(|p| p.mesh.positions.iter()).filter(|p| p.z > 2.0) {
                let q = crate::zone::site::plan_of(l.at.extend(0.0), [o.turn, 0.0, 0.0], *p);
                assert!(q.x > lo.x - 0.05 && q.x < hi.x + 0.05 && q.y > lo.y - 0.05 && q.y < hi.y + 0.05, "{q:?} outside {lo:?} {hi:?}");
            }
        }
        let _ = std::fs::remove_dir_all(d);
    }
}
