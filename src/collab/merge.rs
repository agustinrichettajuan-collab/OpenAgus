//! Two people's edits of one part of the map put together: what each changed since both had
//! it the same. Different roads, objects, spots of ground and of paint of one tile are both
//! kept; the same road or object changed by both is a clash, and nothing is mixed then.

use std::collections::{HashMap, HashSet};

use omsi_map::{GlobalCfg, MapObject, MapSpline, SplineAttachment, Tile};

use super::codec;
use crate::doc::{next_rev, TileDoc};
use crate::mapgroups::MapGroup;

/// The same one changed by both.
#[derive(Debug, Clone, PartialEq)]
pub struct Clash(pub String);

fn one<T: PartialEq + Clone + std::fmt::Debug>(base: &T, mine: &T, theirs: &T) -> Result<T, Clash> {
    if mine == base || mine == theirs {
        Ok(theirs.clone())
    } else if theirs == base {
        Ok(mine.clone())
    } else {
        Err(Clash(format!("{base:?} / {mine:?} / {theirs:?}").chars().take(1500).collect()))
    }
}

/// A list of things with a name each: theirs with what I changed, then what I added.
fn list<T: PartialEq + Clone + std::fmt::Debug, K: std::hash::Hash + Eq + std::fmt::Debug>(base: &[T], mine: &[T], theirs: &[T], id: impl Fn(&T) -> K) -> Result<Vec<T>, Clash> {
    if theirs == base || mine == theirs {
        return Ok(mine.to_vec());
    }
    if mine == base {
        return Ok(theirs.to_vec());
    }
    fn by<'a, T, K: std::hash::Hash + Eq>(v: &'a [T], id: &impl Fn(&T) -> K) -> Result<HashMap<K, &'a T>, Clash> {
        let m: HashMap<K, &T> = v.iter().map(|x| (id(x), x)).collect();
        // (two of one name: nobody can say which is which)
        if m.len() == v.len() { Ok(m) } else { Err(Clash("two of one name".into())) }
    }
    let (b, m, t) = (by(base, &id)?, by(mine, &id)?, by(theirs, &id)?);
    let mut out = Vec::with_capacity(theirs.len() + 8);
    for x in theirs {
        let k = id(x);
        match (b.get(&k), m.get(&k)) {
            (None, None) => out.push(x.clone()),
            (Some(b), None) if *b == x => {}
            (Some(b), Some(m)) => out.push(one(*b, *m, x)?),
            (None, Some(m)) if *m == x => out.push(x.clone()),
            _ => return Err(Clash(format!("{k:?} taken away by one, changed by the other: {:?} / {x:?}", b.get(&k)))),
        }
    }
    for x in mine {
        let k = id(x);
        if t.contains_key(&k) {
            continue;
        }
        match b.get(&k) {
            None => out.push(x.clone()),
            Some(b) if *b == x => {}
            Some(_) => return Err(Clash(format!("{k:?} changed by one, taken away by the other"))),
        }
    }
    Ok(out)
}

/// Whether both took the same one away and both put something new there: a road each split, a
/// junction each made again. Both kept, they would lie on top of each other.
fn both_made_again<T>(base: &[T], mine: &[T], theirs: &[T], id: impl Fn(&T) -> i64, counts: impl Fn(&T) -> bool) -> bool {
    let ids = |v: &[T]| v.iter().filter(|x| counts(x)).map(&id).collect::<HashSet<i64>>();
    let (b, m, t) = (ids(base), ids(mine), ids(theirs));
    b.iter().any(|x| !m.contains(x) && !t.contains(x)) && m.iter().any(|x| !b.contains(x) && !t.contains(x)) && t.iter().any(|x| !b.contains(x) && !m.contains(x))
}

/// The attachments with the road each hangs on by its IDCode (the file has its place in the
/// list, which moves).
fn hung(t: &Tile) -> Vec<(i64, SplineAttachment)> {
    t.spline_attachments.iter().map(|a| (t.splines.get(a.spline_index.max(0) as usize).map(|s| s.id).unwrap_or(-1), SplineAttachment { spline_index: 0, ..a.clone() })).collect()
}

/// Numbers put together one by one; how many both changed (theirs are kept).
fn each<T: PartialEq + Copy>(base: &[T], mine: &[T], theirs: &[T]) -> Option<(Vec<T>, usize)> {
    if base.len() != mine.len() || base.len() != theirs.len() {
        return None;
    }
    let mut both = 0;
    let v = base.iter().zip(mine).zip(theirs).map(|((b, m), t)| if m == b || m == t { *t } else if t == b { *m } else { both += 1; *t }).collect();
    Some((v, both))
}

fn mask(base: &Option<Vec<u8>>, mine: &Option<Vec<u8>>, theirs: &Option<Vec<u8>>, both: &mut usize) -> Result<Option<Vec<u8>>, Clash> {
    if let Ok(v) = one(base, mine, theirs) {
        return Ok(v);
    }
    let n = [base, mine, theirs].iter().filter_map(|v| v.as_ref().map(|v| v.len())).max().unwrap_or(0);
    let full = |v: &Option<Vec<u8>>| v.clone().unwrap_or_else(|| vec![0; n]);
    let (v, k) = each(&full(base), &full(mine), &full(theirs)).ok_or_else(|| Clash("of another size".into()))?;
    *both += k;
    Ok(Some(v))
}

/// My tile and theirs put together, from the one both had; and how many spots of ground or
/// paint both changed (theirs are kept). Its patches stay mine.
pub fn tile(base: &TileDoc, mine: &TileDoc, theirs: &TileDoc) -> Result<(TileDoc, usize), Clash> {
    let (b, m, t) = (&base.tile, &mine.tile, &theirs.tile);
    let mut both = 0;
    if both_made_again(&b.splines, &m.splines, &t.splines, |s| s.id, |_| true) || both_made_again(&b.objects, &m.objects, &t.objects, |o| o.id, |o| crate::editor::is_own_junction(&o.file)) {
        return Err(Clash("both made the same again".into()));
    }
    let splines = list(&b.splines, &m.splines, &t.splines, |s: &MapSpline| s.id)?;
    let places: HashMap<i64, usize> = splines.iter().enumerate().map(|(i, s)| (s.id, i)).collect();
    let mut attached = Vec::new();
    for (on, a) in list(&hung(b), &hung(m), &hung(t), |a| a.1.id)? {
        let Some(i) = places.get(&on) else { return Err(Clash("on a road that is gone".into())) };
        attached.push(SplineAttachment { spline_index: *i as i32, ..a });
    }
    let (heights, k) = each(&base.terrain.heights, &mine.terrain.heights, &theirs.terrain.heights).ok_or_else(|| Clash("of another size".into()))?;
    both += k;
    let mut masks = Vec::new();
    for i in 0..theirs.masks.len().max(mine.masks.len()) {
        let of = |t: &TileDoc| t.masks.get(i).cloned().flatten();
        masks.push(mask(&of(base), &of(mine), &of(theirs), &mut both)?);
    }
    let id = |o: &MapObject| o.id;
    let tile = Tile {
        version: one(&b.version, &m.version, &t.version)?,
        has_terrain: one(&b.has_terrain, &m.has_terrain, &t.has_terrain)?,
        has_water: one(&b.has_water, &m.has_water, &t.has_water)?,
        variable_terrain: one(&b.variable_terrain, &m.variable_terrain, &t.variable_terrain)?,
        variable_terrain_lightmap: one(&b.variable_terrain_lightmap, &m.variable_terrain_lightmap, &t.variable_terrain_lightmap)?,
        objects: list(&b.objects, &m.objects, &t.objects, id)?,
        attach_objects: list(&b.attach_objects, &m.attach_objects, &t.attach_objects, id)?,
        splines,
        spline_attachments: attached,
        ..m.clone()
    };
    let terrain = omsi_map::Terrain { heights, ..theirs.terrain.clone() };
    let out = TileDoc { tile, terrain, masks, chrono: mine.chrono.clone(), water: one(&base.water, &mine.water, &theirs.water)?, terrain_rev: next_rev(), mask_rev: next_rev(), content_rev: next_rev(), dirty: true };
    Ok((out, both))
}

/// A tile that came as bytes, with what is the same in one this editor has kept as it has it:
/// the file rounds its numbers, and a road nobody touched would else look changed.
pub fn as_here(mut came: TileDoc, here: &TileDoc) -> TileDoc {
    let Some(round) = codec::tile_from(&codec::tile_bytes(here), Vec::new()) else { return came };
    fn keep<T: PartialEq + Clone>(came: &mut [T], round: &[T], here: &[T], id: impl Fn(&T) -> i64) {
        if round.len() != here.len() {
            return;
        }
        let at: HashMap<i64, usize> = round.iter().enumerate().map(|(i, r)| (id(r), i)).collect();
        for c in came {
            if let Some(i) = at.get(&id(c)).filter(|i| round[**i] == *c) {
                *c = here[*i].clone();
            }
        }
    }
    keep(&mut came.tile.objects, &round.tile.objects, &here.tile.objects, |o| o.id);
    keep(&mut came.tile.attach_objects, &round.tile.attach_objects, &here.tile.attach_objects, |o| o.id);
    keep(&mut came.tile.splines, &round.tile.splines, &here.tile.splines, |s| s.id);
    keep(&mut came.tile.spline_attachments, &round.tile.spline_attachments, &here.tile.spline_attachments, |a| a.id);
    let t = &mut came.tile;
    let (r, h) = (&round.tile, &here.tile);
    if t.version == r.version { t.version = h.version }
    if t.has_terrain == r.has_terrain { t.has_terrain = h.has_terrain }
    if t.has_water == r.has_water { t.has_water = h.has_water }
    if t.variable_terrain == r.variable_terrain { t.variable_terrain = h.variable_terrain }
    if t.variable_terrain_lightmap == r.variable_terrain_lightmap { t.variable_terrain_lightmap = h.variable_terrain_lightmap }
    came
}

/// The map's settings and tile list put together (each as `global.cfg` text).
pub fn global(base: &str, mine: &str, theirs: &str) -> Result<GlobalCfg, Clash> {
    let read = |t: &str| GlobalCfg::parse(&omsi_cfg::CfgFile::from_str("global.cfg", t));
    let (b, m, t) = (read(base), read(mine), read(theirs));
    // (the rest compared with what is put together apart left out)
    let rest = |g: &GlobalCfg| format!("{:?}", GlobalCfg { tiles: Vec::new(), raw_tiles: Vec::new(), ground_textures: Vec::new(), next_id_code: 0, map_cam: Vec::new(), unknown_keywords: Vec::new(), ..g.clone() });
    let (rb, rm, rt) = (rest(&b), rest(&m), rest(&t));
    let mut out = if rm == rb || rm == rt {
        t.clone()
    } else if rt == rb {
        m.clone()
    } else {
        return Err(Clash("the settings".into()));
    };
    out.ground_textures = one(&b.ground_textures, &m.ground_textures, &t.ground_textures)?;
    // (where the map opens: follows its ground by itself)
    out.map_cam = one(&b.map_cam, &m.map_cam, &t.map_cam).unwrap_or_else(|_| t.map_cam.clone());
    let file = |g: &GlobalCfg| g.tiles.iter().map(|x| ((x.x, x.y), x.clone())).collect::<HashMap<_, _>>();
    let (fm, ft) = (file(&m), file(&t));
    out.raw_tiles = list(&b.raw_tiles, &m.raw_tiles, &t.raw_tiles, |k| *k)?;
    out.tiles = out.raw_tiles.iter().filter_map(|k| ft.get(k).or_else(|| fm.get(k)).cloned()).enumerate().map(|(i, x)| omsi_map::MapTileRef { index: i, ..x }).collect();
    Ok(out)
}

pub fn groups(base: &[MapGroup], mine: &[MapGroup], theirs: &[MapGroup]) -> Result<Vec<MapGroup>, Clash> {
    list(base, mine, theirs, |g| g.name.clone())
}
