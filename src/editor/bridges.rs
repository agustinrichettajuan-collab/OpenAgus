//! Roads over and under the ground: a road drawn at a height (Page Up / Page Down), its low
//! stretches on an embankment and its high ones on a bridge, or down in a cutting between walls
//! and, deeper, in a tunnel; a stretch of a road there is lifted or sunk with ramps to it. What
//! stands with them - piers and abutments, a cutting's walls, a tunnel's front and its lamps, the
//! slab a road needs that passes over a cutting - is kept in step with them as they move or as
//! other roads cross them.

use super::*;
use crate::bridge::{self, Style, Support};
use crate::pocket;

/// What a road over the ground is put on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Build {
    /// An embankment while it is low, a bridge above; a cutting with walls below, a tunnel where
    /// it is deep.
    #[default]
    Auto,
    /// Earth only: an embankment, a cutting with slopes.
    Embankment,
    Bridge,
    /// Nothing: the road alone.
    Bare,
}

/// The Roads tool's settings for heights and bridges.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Settings {
    /// How high over the ground the road being drawn ends, and by how much a key changes it (m).
    pub raise: f64,
    pub step: f64,
    pub build: Build,
    pub style: Style,
    /// From how high up a bridge is built.
    pub from: f64,
    /// From how deep down a tunnel is.
    pub deep: f64,
    /// Between two piers.
    pub span: f64,
    /// The room a bus needs under a bridge, and the steepest a road should climb (%).
    pub clear: f64,
    pub steep: f64,
}

impl Default for Settings {
    fn default() -> Self {
        Settings { raise: 0.0, step: 2.5, build: Build::Auto, style: Style::Beams, from: 3.0, deep: 6.4, span: 25.0, clear: 5.1, steep: 6.0 }
    }
}

pub const HIGHEST: f64 = 40.0;
pub const DEEPEST: f64 = -25.0;
/// How deep a road lies before it is in a cutting (m).
const SUNK: f64 = 0.35;
/// Between two lamps in a tunnel (m).
const LAMPS: f64 = 12.0;
/// A junction this far over the ground is one of bridges (m).
pub(super) const IN_THE_AIR: f64 = 3.0;

/// The road being drawn, over the ground and over other roads.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Facts {
    /// Its end over the ground (m), its steepest place (%).
    pub height: f64,
    pub steep: f64,
    /// The least room it leaves over a road it passes over (m).
    pub clear: Option<f64>,
}

/// A bridge as it stood when its piers were put: what it was, and its line.
#[derive(Debug, Clone, Default)]
pub(super) struct Stood {
    hash: u64,
    line: Vec<DVec3>,
    wide: f64,
    kind: u8,
}

/// One bridge, one cutting or one tunnel: the road's pieces of that kind, on end.
struct Run {
    pieces: Vec<(omsi_geometry::SplineCurve, bridge::Info, bool, i64)>,
    len: f64,
    /// Whether the road goes on past its start and end as something else: an abutment there, or a
    /// tunnel's front.
    lands: [bool; 2],
    /// It goes on there as a tunnel.
    into: [bool; 2],
    /// Whether it ends at a junction there.
    open: [bool; 2],
}

/// 0 a bridge, 1 a cutting, 2 a tunnel.
fn kind(i: &bridge::Info) -> u8 {
    match i.style {
        Style::Trench => 1,
        Style::Tunnel => 2,
        _ => 0,
    }
}

impl Run {
    fn kind(&self) -> u8 {
        kind(&self.pieces[0].1)
    }

    /// (the road's line there, its heading, the deck's middle and half width across it, right of
    /// the line, its surface over the line, its style)
    fn at(&self, s: f64) -> (DVec3, f64, f64, f64, f64, Style) {
        let mut left = s.clamp(0.0, self.len);
        for (n, (c, i, mirror, _)) in self.pieces.iter().enumerate() {
            if left <= c.length || n + 1 == self.pieces.len() {
                let t = left.min(c.length);
                let mid = (i.lo + i.hi) * 0.5 * if *mirror { -1.0 } else { 1.0 };
                return (c.point_at(t), c.heading_at(t), mid, (i.hi - i.lo) * 0.5, i.top, i.style);
            }
            left -= c.length;
        }
        unreachable!()
    }
}

/// A road's height between two places with the slopes (m per m) it has there.
fn hermite(z0: f64, g0: f64, z1: f64, g1: f64, len: f64, s: f64) -> (f64, f64) {
    let l = len.max(1e-6);
    let t = (s / l).clamp(0.0, 1.0);
    let (t2, t3) = (t * t, t * t * t);
    let z = (2.0 * t3 - 3.0 * t2 + 1.0) * z0 + (t3 - 2.0 * t2 + t) * l * g0 + (3.0 * t2 - 2.0 * t3) * z1 + (t3 - t2) * l * g1;
    let g = ((6.0 * t2 - 6.0 * t) * z0 + (3.0 * t2 - 4.0 * t + 1.0) * l * g0 + (6.0 * t - 6.0 * t2) * z1 + (3.0 * t2 - 2.0 * t) * l * g1) / l;
    (z, g)
}

/// `even_profile` with the slopes at its ends given: (height, slope in %) at every joint.
pub(super) fn smooth_profile(pieces: &[Seg], z0: f64, z1: f64, ends: (f64, f64)) -> Vec<(f64, f64)> {
    let total = roads::total_length(pieces).max(0.1);
    let mut at = 0.0;
    std::iter::once(0.0).chain(pieces.iter().map(|p| p.length)).map(|l| { at += l; let (z, g) = hermite(z0, ends.0, z1, ends.1, total, at); (z, g * 100.0) }).collect()
}

/// Where roads laid from OpenStreetMap leave the ground: a place every couple of metres, and
/// whether on a bridge there.
#[derive(Debug, Default)]
pub(super) struct Lifted {
    line: Vec<(DVec3, bool)>,
}

impl Lifted {
    pub(super) fn push(&mut self, p: DVec3) {
        self.line.push((p, false));
    }

    fn at(&self, p: DVec3) -> Option<bool> {
        let near = |q: &&(DVec3, bool)| (q.0.truncate() - p.truncate()).length() < 2.0 && (q.0.z - p.z).abs() < 2.5;
        self.line.iter().filter(near).map(|q| q.1).reduce(|a, b| a || b)
    }
}

/// The heights and slopes (%) at the joints of a road that rises and sinks as told, over the
/// ground, level with its ends on a bridge; `ends`: the ground its two ends are reckoned from.
/// Where it leaves the ground is put down in `lifted`.
pub(super) fn risen_profile(doc: &Document, pieces: &[Seg], rises: &[crate::osm_heights::Rise], ends: (f64, f64), lifted: &mut Lifted) -> Vec<(f64, f64)> {
    let total = roads::total_length(pieces).max(0.1);
    // (the ground along it, a bridge's from bank to bank)
    let mut along: Vec<(f64, DVec2, f64, f64, bool)> = Vec::new();
    let mut s0 = 0.0;
    for g in pieces {
        let n = (g.length / 2.0).ceil().max(1.0) as usize;
        for i in usize::from(!along.is_empty())..=n {
            let t = g.length * i as f64 / n as f64;
            let p = g.point(t);
            let (up, deck) = crate::osm_heights::rise_at(rises, p, s0 + t);
            along.push((s0 + t, p, doc.ground(p), up, deck));
        }
        s0 += g.length;
    }
    let mut i = 0;
    while i < along.len() {
        let n = along[i..].iter().take_while(|a| a.4).count();
        if n > 1 {
            let (a, b) = (i.saturating_sub(2), (i + n + 1).min(along.len() - 1));
            let ((s0, z0), (s1, z1)) = ((along[a].0, along[a].2), (along[b].0, along[b].2));
            for x in &mut along[a..=b] {
                x.2 = z0 + (z1 - z0) * (x.0 - s0) / (s1 - s0).max(0.1);
            }
        }
        i += n.max(1);
    }
    let ground = |s: f64, w: f64| {
        let near: Vec<f64> = along.iter().filter(|a| (a.0 - s).abs() <= w).map(|a| a.2).collect();
        near.iter().sum::<f64>() / near.len().max(1) as f64
    };
    // (its ends' own ground eased into over the first metres)
    let off = (ends.0 - ground(0.0, 1.5), ends.1 - ground(total, 1.5));
    let z = |s: f64| {
        let w = 15.0f64.min(s).min(total - s).max(1.5);
        let up = along.iter().min_by(|a, b| (a.0 - s).abs().total_cmp(&(b.0 - s).abs())).map_or(0.0, |a| a.3);
        ground(s, w) + up + off.0 * (1.0 - s / 30.0).max(0.0) + off.1 * (1.0 - (total - s) / 30.0).max(0.0)
    };
    for a in along.iter().filter(|a| a.4 || a.3.abs() > 0.05) {
        lifted.line.push((a.1.extend(z(a.0)), a.4));
    }
    let mut s = 0.0;
    std::iter::once(0.0).chain(pieces.iter().map(|p| p.length)).map(|l| {
        s = (s + l).min(total);
        let (a, b) = ((s - 4.0).max(0.0), (s + 4.0).min(total));
        (z(s), (z(b) - z(a)) / (b - a).max(0.1) * 100.0)
    }).collect()
}

impl Editor {
    /// What the roads just laid from OpenStreetMap stand on where they leave the ground: bridges
    /// where it has them, cuttings and tunnels, earth under the ramps.
    pub(super) fn dress_lifted(&mut self, assets: &mut Assets, lifted: &Lifted) {
        if lifted.line.is_empty() {
            return;
        }
        let Some(doc) = self.doc.as_ref() else { return };
        let mut ids: std::collections::HashSet<i64> = Default::default();
        for (k, t) in &doc.tiles {
            for s in t.tile.splines.iter().filter(|s| !s.deleted && assets.spline(&s.file).is_some_and(|m| m.joinable() && !m.is_track())) {
                let c = omsi_geometry::SplineCurve::from_map(s, tile_origin(*k));
                if [0.25, 0.5, 0.75].iter().any(|t| lifted.at(c.point_at(s.length * t)).is_some()) {
                    ids.insert(s.id);
                }
            }
        }
        let was = std::mem::replace(&mut self.bridges.build, Build::Auto);
        self.dress_with(assets, &ids, &|p| lifted.at(p) == Some(true));
        self.bridges.build = was;
        // (a level bridge stands clear of what is under it)
        let Some(doc) = self.doc.as_mut() else { return };
        let content = assets.roots().content;
        let decks: Vec<(omsi_geometry::SplineCurve, f64)> = doc.tiles.iter().flat_map(|(k, t)| t.tile.splines.iter().filter(|s| !s.deleted).map(move |s| (*k, s))).filter_map(|(k, s)| {
            let i = bridge::info(&content, &s.file).filter(|i| i.style.is_bridge())?;
            // (a long one was cut where the bridge begins: its pieces are told by where they lie)
            let c = omsi_geometry::SplineCurve::from_map(s, tile_origin(k));
            lifted.at(c.point_at(s.length * 0.5)).map(|_| (c, i.hi.max(-i.lo)))
        }).collect();
        super::terrain_tools::clear_ground_under(doc, &decks, 0.9 + self.bridges.style.depth() * 0.5);
    }

    /// The road being drawn keeps to heights of its own instead of the ground's.
    pub(super) fn holds(&self) -> bool {
        self.keep_height || self.raised
    }

    /// The road's end `steps` steps higher (lower).
    pub fn raise_road(&mut self, steps: f64) {
        let b = &mut self.bridges;
        b.raise = ((b.raise + steps * b.step) * 100.0).round() / 100.0;
        b.raise = b.raise.clamp(DEEPEST, HIGHEST);
        self.replan = true;
    }

    /// Where a road that holds its height ends, at `end`.
    pub(super) fn end_height(&self, z0: f64, end: DVec2) -> f64 {
        if self.keep_height { z0 + self.typed_rise() } else { self.doc.as_ref().map(|d| d.ground(end)).unwrap_or(z0) + self.bridges.raise }
    }

    fn over_ground(&self, p: DVec3) -> f64 {
        self.doc.as_ref().map(|d| p.z - d.ground(p.truncate())).unwrap_or(0.0)
    }

    /// The slope (m per m) of a road's end, going on out of it.
    fn slope_out(&self, a: &Anchor) -> Option<f64> {
        let (k, id, at_end) = a.spline?;
        let s = self.doc.as_ref()?.spline(k, id)?;
        let c = omsi_geometry::SplineCurve::from_map(s, tile_origin(k));
        Some(if at_end { c.slope_at(s.length) } else { -c.slope_at(0.0) })
    }

    /// Whether what a road would join there lies on another level than the road's end.
    pub(super) fn other_level(&self, z: f64, p: DVec2) -> bool {
        self.bridges.raise.abs() > 0.05 && !self.keep_height && (z - self.end_height(z, p)).abs() > 2.0
    }

    /// A road drawn from `start` is one over (or under) the ground: it is to end there, or begins
    /// there.
    pub(super) fn is_raised(&self, assets: &mut Assets, start: Option<DVec3>) -> bool {
        !self.keep_height && self.auto_terrain && !self.snap_surface && !self.drawing_paths() && !self.drawing_track(assets) && self.road_type.as_deref().and_then(|r| assets.spline(r)).map(|m| m.joinable()).unwrap_or(false) && (self.bridges.raise.abs() > 0.05 || start.is_some_and(|p| self.over_ground(p).abs() > 0.8))
    }

    /// The slopes at the ends of the road planned, and what is told of it while it is drawn.
    pub(super) fn plan_heights(&mut self, assets: &mut Assets) {
        self.raise_facts = None;
        self.raise_ends = (0.0, 0.0);
        let Some((segs, z0, z1, end)) = self.road_plan.clone().filter(|_| self.raised) else { return };
        let len = roads::total_length(&segs).max(0.1);
        let even = (z1 - z0) / len;
        let start = self.road_start.map(|s| s.0);
        // (on from a road in the air: the bend in height is shared by the two; on from one on the
        // ground: all of it is the new one's)
        let g0 = match start.and_then(|a| self.slope_out(&a).map(|g| (a, g))) {
            Some((a, g)) if self.over_ground(a.pos).abs() > 0.8 => (g + even) * 0.5,
            Some((_, g)) => g,
            None if start.is_some_and(|a| self.over_ground(a.pos).abs() > 0.8) => even,
            None => 0.0,
        };
        let g1 = match end.and_then(|a| self.slope_out(&a)) {
            Some(g) => -g,
            None if self.bridges.raise.abs() > 0.05 => even,
            None => 0.0,
        };
        self.raise_ends = (g0, g1);
        let n = (len / 2.0).ceil() as usize;
        let steep = (0..=n).map(|i| hermite(z0, g0, z1, g1, len, len * i as f64 / n as f64).1.abs()).fold(0.0, f64::max) * 100.0;
        let last = segs.last().unwrap().end();
        let height = self.over_ground(last.extend(z1));
        let clear = self.room_under(assets, &segs, &|s| hermite(z0, g0, z1, g1, len, s).0);
        self.raise_facts = Some(Facts { height, steep, clear });
    }

    /// The least room over a road that a line of the given heights passes over, or over that line
    /// where it passes under one.
    fn room_under(&self, assets: &mut Assets, segs: &[Seg], z: &dyn Fn(f64) -> f64) -> Option<f64> {
        let doc = self.doc.as_ref()?;
        let depth = self.bridges.style.depth();
        let mut line: Vec<(DVec2, f64)> = Vec::new();
        let mut at = 0.0;
        for g in segs {
            let n = (g.length / 5.0).ceil().max(1.0) as usize;
            for i in usize::from(!line.is_empty())..=n {
                let t = g.length * i as f64 / n as f64;
                line.push((g.point(t), at + t));
            }
            at += g.length;
        }
        let (mut lo, mut hi) = (DVec2::splat(f64::MAX), DVec2::splat(f64::MIN));
        for p in &line {
            (lo, hi) = (lo.min(p.0), hi.max(p.0));
        }
        let mut best: Option<f64> = None;
        for (k, t) in &doc.tiles {
            let org = tile_origin(*k);
            if org.x > hi.x + 60.0 || org.y > hi.y + 60.0 || org.x + tile_size() < lo.x - 60.0 || org.y + tile_size() < lo.y - 60.0 {
                continue;
            }
            for s in t.tile.splines.iter().filter(|s| !s.deleted) {
                let p = org + DVec2::new(s.pos[0], s.pos[1]);
                if p.x < lo.x - s.length || p.y < lo.y - s.length || p.x > hi.x + s.length || p.y > hi.y + s.length || !assets.spline(&s.file).is_some_and(|m| m.joinable()) {
                    continue;
                }
                let c = omsi_geometry::SplineCurve::from_map(s, org);
                for (_, a, b) in crate::junction::crossings(&line, &crate::junction::polyline(&c)) {
                    let gap = z(a) - c.point_at(b).z;
                    // (at one level they make a junction)
                    let room = if gap > 2.5 { gap - depth } else if gap < -2.5 { -gap - bridge::SLAB } else { continue };
                    best = Some(best.unwrap_or(f64::MAX).min(room));
                }
            }
        }
        best
    }

    /// The road met by the start of the one just drawn takes its slope there, in the air.
    pub(super) fn ease_joint(&mut self, start: Option<((i32, i32), i64, bool)>, slope: f64) {
        let Some((k, id, at_end)) = start else { return };
        let Some(doc) = self.doc.as_mut() else { return };
        let Some(s) = doc.spline(k, id).cloned() else { return };
        let c = omsi_geometry::SplineCurve::from_map(&s, tile_origin(k));
        let p = if at_end { c.end_point() } else { c.point_at(0.0) };
        if (p.z - doc.ground(p.truncate())).abs() < 0.8 {
            return;
        }
        let rise = c.end_point().z - c.point_at(0.0).z;
        let Some(t) = doc.tiles.get_mut(&k) else { return };
        if let Some(s) = t.tile.splines.iter_mut().find(|s| s.id == id) {
            (s.is_h, s.delta_h) = (true, Some(rise));
            if at_end { s.grad_end = slope * 100.0 } else { s.grad_start = -slope * 100.0 }
        }
        t.touch_content();
    }

    /// The ids of every spline on the map.
    pub(super) fn spline_ids(&self) -> std::collections::HashSet<i64> {
        self.doc.iter().flat_map(|d| d.tiles.values()).flat_map(|t| t.tile.splines.iter().map(|s| s.id)).collect()
    }

    /// The pieces of road `ids` put on what holds them up: a deck where they run high, walls where
    /// they run low and a tunnel where they run deep, the ground brought to them between. Inside an open step that keeps every tile. False:
    /// the bridge's road type could not be made.
    pub(super) fn dress(&mut self, assets: &mut Assets, ids: &std::collections::HashSet<i64>) -> bool {
        self.dress_with(assets, ids, &|_| false)
    }

    /// As `dress`; `deck`: where a bridge is wanted however low the road lies.
    fn dress_with(&mut self, assets: &mut Assets, ids: &std::collections::HashSet<i64>, deck: &dyn Fn(DVec3) -> bool) -> bool {
        let set = self.bridges;
        let roots = assets.roots();
        let from = match set.build { Build::Bare => return true, Build::Embankment => f64::MAX, Build::Bridge => 0.8, Build::Auto => set.from.max(0.8) };
        // (with earth only, a road that lies low has slopes beside it)
        let (sunk, deep) = if set.build == Build::Embankment { (f64::MAX, f64::MAX) } else { (SUNK, set.deep.max(bridge::CEILING + 0.6)) };
        let Some(doc) = self.doc.as_mut() else { return true };
        let road = |assets: &mut Assets, file: &str| assets.spline(file).is_some_and(|m| m.joinable() && !m.is_track());
        // each road of them once, cut where the bridge begins and ends
        let mut done: std::collections::HashSet<i64> = Default::default();
        let mut high: std::collections::HashMap<i64, Style> = Default::default();
        let mut all: Vec<(TileKey, i64)> = Vec::new();
        let firsts: Vec<(TileKey, i64)> = doc.tiles.iter().flat_map(|(k, t)| t.tile.splines.iter().filter(|s| !s.deleted && ids.contains(&s.id)).map(move |s| (*k, s.id))).collect();
        for (k, id) in firsts {
            if done.contains(&id) || !doc.spline(k, id).is_some_and(|s| road(assets, &s.file)) {
                continue;
            }
            let chain = pocket::chain_of(doc, k, id);
            done.extend(chain.iter().map(|c| c.1));
            // (place along the road, how far over the ground)
            let mut at: Vec<(f64, f64)> = Vec::new();
            for (k, id, s0) in chain.iter().filter(|c| ids.contains(&c.1)) {
                let Some(s) = doc.spline(*k, *id) else { continue };
                let c = omsi_geometry::SplineCurve::from_map(s, tile_origin(*k));
                let n = s.length.ceil().max(1.0) as usize;
                at.extend((0..=n).map(|i| { let t = s.length * i as f64 / n as f64; let p = c.point_at(t); let over = p.z - doc.ground(p.truncate()); (s0 + t, if deck(p) { over.max(from + 0.1) } else { over }) }));
            }
            // (short gaps are taken in, and what is too short for its kind is none)
            let runs_of = |is: &dyn Fn(f64) -> bool, gap: f64, least: f64| -> Vec<(f64, f64)> {
                let mut runs: Vec<(f64, f64)> = Vec::new();
                for (s, over) in at.iter().filter(|a| is(a.1)) {
                    let _ = over;
                    match runs.last_mut() {
                        Some(r) if s - r.1 < gap => r.1 = *s,
                        _ => runs.push((*s, *s)),
                    }
                }
                runs.retain(|r| r.1 - r.0 >= least);
                runs
            };
            let runs = runs_of(&|o| o > from, 12.0, 6.0);
            let tunnels = runs_of(&|o| o < -deep, 14.0, 10.0);
            let low = runs_of(&|o| o < -sunk, 6.0, 4.0);
            let mut cuts: Vec<f64> = runs.iter().chain(&tunnels).chain(&low).flat_map(|r| [r.0, r.1]).collect();
            cuts.sort_by(f64::total_cmp);
            cuts.dedup_by(|a, b| *a - *b < 1.5);
            // (from the far end back, so that the places before a cut hold)
            for c in cuts.iter().rev() {
                if let Some((k, id, s0)) = chain.iter().rev().find(|x| x.2 <= *c) {
                    let len = doc.spline(*k, *id).map(|s| s.length).unwrap_or(0.0);
                    if c - s0 > 1.5 && s0 + len - c > 1.5 && ids.contains(id) {
                        doc.split_spline(*k, *id, c - s0);
                    }
                }
            }
            for (k, id, s0) in pocket::chain_of(doc, k, id) {
                let Some(s) = doc.spline(k, id) else { continue };
                let mid = s0 + s.length * 0.5;
                // (one of those cut just now has a number of its own)
                if !ids.contains(&id) && !at.iter().any(|a| (a.0 - mid).abs() < 1.0) {
                    continue;
                }
                let within = |v: &[(f64, f64)]| v.iter().any(|r| r.0 <= mid && mid <= r.1);
                if within(&runs) {
                    high.insert(id, set.style);
                } else if within(&tunnels) {
                    high.insert(id, Style::Tunnel);
                } else if within(&low) {
                    high.insert(id, Style::Trench);
                }
                done.insert(id);
                all.push((k, id));
            }
        }
        // their road types
        let mut fine = true;
        let mut types: std::collections::HashMap<(String, Option<Style>), String> = Default::default();
        let mut retyped: Vec<i64> = Vec::new();
        for (k, id) in &all {
            let Some(file) = doc.spline(*k, *id).map(|s| s.file.clone()) else { continue };
            let up = high.get(id).copied();
            // (the ground is open over a cutting, and only there)
            let hole = up == Some(Style::Trench);
            if doc.spline(*k, *id).is_some_and(|s| s.terrain_align_flag != hole && (hole || bridge::info(&roots.content, &file).is_some())) && let Some(t) = doc.tiles.get_mut(k) {
                if let Some(s) = t.tile.splines.iter_mut().find(|s| s.id == *id) { s.terrain_align_flag = hole }
                t.touch_content();
            }
            // (a deck there already keeps its style)
            if up.is_some_and(Style::is_bridge) && bridge::info(&roots.content, &file).is_some_and(|i| i.style.is_bridge()) {
                continue;
            }
            let new = types.entry((file.to_lowercase(), up)).or_insert_with(|| match bridge::made(&roots, &file, up) {
                Ok(r) if assets.spline_wait(&r, 5000).is_some() => r,
                Ok(_) => { fine = false; file.clone() }
                Err(e) => { log::warn!("bridge: {e}"); fine = false; file.clone() }
            });
            if !new.eq_ignore_ascii_case(&file) {
                let new = new.clone();
                if let Some(t) = doc.tiles.get_mut(k) {
                    if let Some(s) = t.tile.splines.iter_mut().find(|s| s.id == *id) { s.file = new }
                    t.touch_content();
                }
                retyped.push(*id);
            }
        }
        let made: Vec<(String, String)> = types.into_iter().filter(|(k, v)| !k.0.eq_ignore_ascii_case(v)).map(|(k, v)| (k.0, v)).collect();
        for (old, new) in &made {
            self.like(assets, old, new);
        }
        self.junctions_follow(assets, &retyped);
        let Some(doc) = self.doc.as_mut() else { return fine };
        // the ground up to the low stretches, never over a road beside them
        let mut by_width: std::collections::BTreeMap<i64, Vec<omsi_geometry::SplineCurve>> = Default::default();
        for (k, id) in all.iter().filter(|x| !high.contains_key(&x.1)) {
            let Some(s) = doc.spline(*k, *id) else { continue };
            let half = assets.spline(&s.file).map(|m| m.half_width).unwrap_or(4.0);
            by_width.entry((half * 100.0) as i64).or_default().push(omsi_geometry::SplineCurve::from_map(s, tile_origin(*k)));
        }
        for (half, curves) in by_width {
            let mine: std::collections::HashSet<i64> = all.iter().map(|a| a.1).collect();
            let near = others_near(doc, assets, &curves, &mine, 30.0);
            let cell = tile_size() / (TERRAIN_SAMPLES - 1) as f64;
            super::terrain_tools::embank_ground_under(doc, &curves, half as f64 / 100.0, 1.0 / 1.5, &|p| ground_cap(&near, p, cell));
        }
        fine
    }

    /// The deck put on the selected roads, or taken off them, as they lie.
    pub fn set_deck(&mut self, assets: &mut Assets, style: Option<Style>) {
        let roots = assets.roots();
        let picked: Vec<(TileKey, i64)> = self.selection().into_iter().filter_map(|s| if let Sel::Spline(k, id) = s { Some((k, id)) } else { None }).collect();
        let Some(doc) = self.doc.as_mut() else { return };
        self.history.begin(tr("Bridge", "Мост"));
        let (mut made, mut ids): (Vec<(String, String)>, Vec<i64>) = Default::default();
        for (k, id) in picked {
            let Some(file) = doc.spline(k, id).map(|s| s.file.clone()) else { continue };
            if !assets.spline(&file).is_some_and(|m| m.joinable() && !m.is_track()) {
                continue;
            }
            match bridge::made(&roots, &file, style) {
                Ok(new) if !new.eq_ignore_ascii_case(&file) && assets.spline_wait(&new, 5000).is_some() => {
                    self.history.touch_tile(doc, k);
                    if let Some(t) = doc.tiles.get_mut(&k) {
                        if let Some(s) = t.tile.splines.iter_mut().find(|s| s.id == id) {
                            s.file = new.clone();
                            // (a hole in the ground goes with the cutting)
                            if bridge::info(&roots.content, &file).is_some_and(|i| i.style == Style::Trench) { s.terrain_align_flag = false }
                        }
                        t.touch_content();
                    }
                    made.push((file, new));
                    ids.push(id);
                }
                Ok(_) => {}
                Err(e) => log::warn!("bridge: {e}"),
            }
        }
        self.junctions_follow(assets, &ids);
        if made.is_empty() { self.history.cancel() } else { self.finish_step() }
        for (old, new) in made {
            self.like(assets, &old, &new);
        }
    }

    /// The selected stretch of a road brought `to` metres over the ground (0: back onto it),
    /// with ramps no steeper than `grade` % from the road before and after it, and what holds it
    /// up.
    pub fn lift_road(&mut self, assets: &mut Assets, to: f64, grade: f64) -> bool {
        let picked: Vec<(TileKey, i64)> = self.selection().into_iter().filter_map(|s| if let Sel::Spline(k, id) = s { Some((k, id)) } else { None }).collect();
        let Some(&(k, id)) = picked.first() else { return false };
        let Some(doc) = self.doc.as_ref() else { return false };
        let chain = pocket::chain_of(doc, k, id);
        let len = |doc: &Document, c: &(TileKey, i64, f64)| doc.spline(c.0, c.1).map(|s| s.length).unwrap_or(0.0);
        let mine: Vec<&(TileKey, i64, f64)> = chain.iter().filter(|c| picked.iter().any(|p| p.1 == c.1)).collect();
        let (Some(first), Some(last)) = (mine.first(), mine.last()) else { return false };
        let (a, b) = (first.2, last.2 + len(doc, last));
        let total = chain.last().map(|c| c.2 + len(doc, c)).unwrap_or(b);
        let on = |doc: &Document, chain: &pocket::Chain, s: f64| -> (DVec3, f64) {
            let c = chain.iter().rev().find(|c| c.2 <= s + 1e-6).unwrap_or(&chain[0]);
            let sp = doc.spline(c.0, c.1).unwrap();
            let curve = omsi_geometry::SplineCurve::from_map(sp, tile_origin(c.0));
            let t = (s - c.2).clamp(0.0, sp.length);
            (curve.point_at(t), curve.slope_at(t))
        };
        let (pa, pb) = (on(doc, &chain, a).0, on(doc, &chain, b).0);
        let (za, zb) = (doc.ground(pa.truncate()) + to, doc.ground(pb.truncate()) + to);
        let flat = (zb - za) / (b - a).max(1.0);
        // (how long each ramp is: the curve that eases in and out of it is half as steep again at
        // its middle)
        let junction = |end: DVec3| self.known_joint(end.truncate());
        let mut ramp = [0.0f64; 2];
        for (n, (s, z, room, from)) in [(a, za, a, 0.0), (b, zb, total - b, total)].into_iter().enumerate() {
            let need = |at: f64| (z - on(doc, &chain, at).0.z).abs() * 1.5 / (grade / 100.0).max(0.005);
            let mut l = need(s).max(10.0);
            for _ in 0..6 {
                l = need(if n == 0 { (s - l).max(0.0) } else { (s + l).min(total) }).max(10.0);
            }
            if l > room {
                // (a free end stays up in the air; one at a junction cannot)
                let end = on(doc, &chain, from).0;
                if room > 0.5 || junction(end) {
                    self.error(tr("The ramp needs {} m of road before the next junction", "Для подъёма нужно {} м дороги до следующего перекрёстка").replace("{}", &format!("{l:.0}")));
                    return false;
                }
                l = 0.0;
            }
            ramp[n] = l;
        }
        let (s0, s1) = (a - ramp[0], b + ramp[1]);
        let (z0, g0) = { let x = on(doc, &chain, s0); (x.0.z, x.1) };
        let (z1, g1) = { let x = on(doc, &chain, s1); (x.0.z, x.1) };
        let height = |s: f64| -> (f64, f64) {
            if s < a && ramp[0] > 0.0 { hermite(z0, g0, za, flat, ramp[0], s - s0) } else if s > b && ramp[1] > 0.0 { hermite(zb, flat, z1, g1, ramp[1], s - b) } else { (za + flat * (s - a), flat) }
        };
        self.history.begin(tr("Height of a road", "Высота дороги"));
        let Some(doc) = self.doc.as_mut() else { return false };
        for k in doc.tiles.keys().copied().collect::<Vec<_>>() {
            self.history.touch_tile(doc, k);
        }
        self.history.touch_global(doc);
        for c in [s1, s0] {
            if let Some((k, id, at)) = chain.iter().rev().find(|x| x.2 <= c) {
                doc.split_spline(*k, *id, c - at);
            }
        }
        let mut ids: std::collections::HashSet<i64> = Default::default();
        for (k, id, at) in pocket::chain_of(doc, k, id) {
            let Some(l) = doc.spline(k, id).map(|s| s.length) else { continue };
            if at + l * 0.5 < s0 || at + l * 0.5 > s1 {
                continue;
            }
            let ((h0, m0), (h1, m1)) = (height(at), height(at + l));
            if let Some(t) = doc.tiles.get_mut(&k) {
                if let Some(s) = t.tile.splines.iter_mut().find(|s| s.id == id) {
                    s.pos[2] = h0;
                    (s.is_h, s.delta_h, s.grad_start, s.grad_end) = (true, Some(h1 - h0), m0 * 100.0, m1 * 100.0);
                }
                t.touch_content();
            }
            ids.insert(id);
        }
        // (long pieces bend in height with the ramps' curve only where they are cut at its ends)
        let fine = self.dress(assets, &ids);
        self.finish_step();
        if !fine {
            self.error(tr("The bridge could not be made for this road type", "Для этого типа дороги мост построить не удалось"));
        }
        self.set_selection(picked.into_iter().filter(|p| self.doc.as_ref().is_some_and(|d| d.spline(p.0, p.1).is_some())).map(|p| Sel::Spline(p.0, p.1)).collect());
        true
    }

    /// Whether one of the junctions' connectors lies at `p`.
    fn known_joint(&self, p: DVec2) -> bool {
        let Some(doc) = self.doc.as_ref() else { return false };
        doc.tiles.iter().any(|(k, t)| t.tile.objects.iter().any(|o| self.known_helpers.get(&o.file.to_lowercase()).is_some_and(|(abs, h)| selection::helper_points(doc, *k, o.id, *abs, h).iter().any(|q| (q.0.truncate() - p).length() < 1.0)))) || self.own_plates_at(p)
    }

    fn own_plates_at(&self, p: DVec2) -> bool {
        let (Some(doc), Some(content)) = (self.doc.as_ref(), self.content_dir.as_deref()) else { return false };
        doc.tiles.iter().any(|(k, t)| t.tile.objects.iter().filter(|o| is_own_junction(&o.file) && (tile_origin(*k) + DVec2::new(o.pos[0], o.pos[1]) - p).length() < 80.0).any(|o| {
            let Ok(sco) = omsi_scenery::SceneryObject::load(&omsi_cfg::resolve_path(content, &o.file)) else { return false };
            let h: Vec<[f32; 4]> = sco.spline_helpers.iter().map(|h| [h.x, h.z, 0.0, 0.0]).collect();
            h.iter().any(|h| (tile_origin(*k) + DVec2::new(o.pos[0], o.pos[1]) + roads::turn_cw(DVec2::new(h[0] as f64, h[1] as f64), o.rot[0]) - p).length() < 1.0)
        }))
    }

    /// The junctions of the roads that were given a deck, or lost it, made again to match.
    fn junctions_follow(&mut self, assets: &mut Assets, roads: &[i64]) {
        if roads.is_empty() {
            return;
        }
        for id in self.own_plates() {
            if self.arms_of_plate(assets, id).iter().any(|a| roads.contains(&a.id)) && !self.pending_rebuild.contains(&id) {
                self.pending_rebuild.push(id);
            }
        }
    }

    /// A bridge's road type is new in the catalogue, and treated at junctions as its road is.
    fn like(&mut self, assets: &Assets, old: &str, new: &str) {
        self.new_types = true;
        let style = self.road_styles.get(old);
        if style != self.road_styles.get(new) {
            self.road_styles.set(new, style);
            if let Err(e) = self.road_styles.save(&assets.roots().content) {
                log::warn!("road styles: {e}");
            }
        }
    }

    // ------------------------------------------------------------ piers

    /// Every bridge on the map.
    fn bridge_runs(&self) -> Vec<Run> {
        let (Some(doc), Some(content)) = (self.doc.as_ref(), self.content_dir.as_deref()) else { return Vec::new() };
        let mut seen: std::collections::HashSet<i64> = Default::default();
        let mut out = Vec::new();
        for (k, t) in &doc.tiles {
            for s in t.tile.splines.iter().filter(|s| !s.deleted) {
                if seen.contains(&s.id) || bridge::info(content, &s.file).is_none() {
                    continue;
                }
                let chain = pocket::chain_of(doc, *k, s.id);
                let ends = [chain.first(), chain.last()].map(|c| c.map(|c| c.1));
                let mut run: Option<Run> = None;
                // (what the piece before was: a kind, or a plain road)
                let mut before: Option<Option<u8>> = None;
                for (k, id, _) in &chain {
                    let Some(s) = doc.spline(*k, *id) else { continue };
                    let i = bridge::info(content, &s.file);
                    let now = i.as_ref().map(kind);
                    if run.as_ref().is_some_and(|r| Some(r.kind()) != now) {
                        let mut r = run.take().unwrap();
                        r.lands[1] = true;
                        r.into[1] = now == Some(2);
                        out.push(r);
                    }
                    if let Some(i) = i {
                        seen.insert(*id);
                        let c = omsi_geometry::SplineCurve::from_map(s, tile_origin(*k));
                        let r = run.get_or_insert(Run { pieces: Vec::new(), len: 0.0, lands: [before.is_some(), false], into: [before == Some(Some(2)), false], open: [false; 2] });
                        r.len += c.length;
                        r.pieces.push((c, i, s.mirror, *id));
                    }
                    before = Some(now);
                }
                if let Some(r) = run {
                    out.push(r);
                }
                for r in out.iter_mut() {
                    for (n, end) in [r.pieces.first().map(|p| p.3), r.pieces.last().map(|p| p.3)].into_iter().enumerate() {
                        r.open[n] = !r.lands[n] && ends.contains(&end);
                    }
                }
            }
        }
        out
    }

    /// The piers and abutments of every bridge that changed since they were put (or that other
    /// roads came under), put anew: part of the step that changed it.
    pub(super) fn bridges_tick(&mut self, assets: &mut Assets) {
        if self.history.is_open() || self.drag != Drag::None || !self.pending_rebuild.is_empty() {
            return;
        }
        let now = self.history.count();
        if self.bridges_at == Some(now) {
            return;
        }
        let first = self.bridges_at.is_none();
        self.bridges_at = Some(now);
        let runs = self.bridge_runs();
        // (a road over a cutting gets a slab of its own there: a change of its own first)
        if !first && self.slabs_over(assets, &runs, now) {
            self.bridges_at = Some(u64::MAX);
            return;
        }
        if runs.is_empty() && self.bridges_stood.is_empty() {
            return;
        }
        let mut stood: std::collections::HashMap<i64, Stood> = Default::default();
        let mut work: Vec<(Run, Vec<(DVec2, f64, f64)>)> = Vec::new();
        let mut old: Vec<Stood> = Vec::new();
        for r in runs {
            let Some(doc) = self.doc.as_ref() else { return };
            let curves: Vec<omsi_geometry::SplineCurve> = r.pieces.iter().map(|p| p.0.clone()).collect();
            let mine: std::collections::HashSet<i64> = r.pieces.iter().map(|p| p.3).collect();
            let under: Vec<(DVec2, f64, f64)> = others_near(doc, assets, &curves, &mine, 12.0);
            let n = (r.len / 3.0).ceil().max(1.0) as usize;
            let line: Vec<DVec3> = (0..=n).map(|i| r.at(r.len * i as f64 / n as f64).0).collect();
            let hash = {
                use std::hash::{Hash, Hasher};
                let mut h = std::collections::hash_map::DefaultHasher::new();
                let mut put = |v: f64| ((v * 50.0).round() as i64).hash(&mut h);
                for p in &line {
                    put(p.x); put(p.y); put(p.z);
                }
                for u in &under {
                    put(u.0.x); put(u.0.y); put(u.1);
                }
                for p in &r.pieces {
                    put(p.1.lo); put(p.1.hi); put(p.1.style.depth());
                }
                put(r.lands[0] as i32 as f64); put(r.lands[1] as i32 as f64); put(r.open[0] as i32 as f64); put(r.open[1] as i32 as f64); put(r.into[0] as i32 as f64); put(r.into[1] as i32 as f64); put(r.kind() as f64);
                h.finish()
            };
            let key = r.pieces.iter().map(|p| p.3).min().unwrap();
            let is = Stood { hash, kind: r.kind(), line, wide: r.pieces[0].1.hi - r.pieces[0].1.lo };
            let was = self.bridges_stood.remove(&key);
            if was.as_ref().map(|w| w.hash) != Some(hash) {
                old.extend(was);
                old.push(is.clone());
                work.push((r, under));
            }
            stood.insert(key, is);
        }
        // (and those that are bridges no more)
        old.extend(std::mem::take(&mut self.bridges_stood).into_values());
        self.bridges_stood = stood;
        if first || (work.is_empty() && old.is_empty()) {
            return;
        }
        let label = self.history.undo_label().unwrap_or(tr("Bridge", "Мост")).to_string();
        self.history.begin(&label);
        let changed = self.stand(assets, &work, &old);
        if !changed {
            self.history.cancel();
            return;
        }
        self.history.commit();
        self.history.merge_since(now.saturating_sub(1), &label);
        self.bridges_at = Some(self.history.count());
    }

    /// The roads that pass over a cutting given a slab where they do, in a step made one with the
    /// last. Whether there were any.
    fn slabs_over(&mut self, assets: &mut Assets, runs: &[Run], now: u64) -> bool {
        let Some(doc) = self.doc.as_ref() else { return false };
        let roots = assets.roots();
        let mut todo: Vec<(TileKey, i64, f64, f64, String)> = Vec::new();
        for r in runs.iter().filter(|r| r.kind() == 1) {
            let mine: std::collections::HashSet<i64> = r.pieces.iter().map(|p| p.3).collect();
            let n = r.len.ceil().max(1.0) as usize;
            let line: Vec<(DVec3, f64)> = (0..=n).map(|i| { let (p, h, mid, half, ..) = r.at(r.len * i as f64 / n as f64); ((p.truncate() + roads::right(h) * mid).extend(p.z), half) }).collect();
            let (lo, hi) = line.iter().fold((DVec2::splat(f64::MAX), DVec2::splat(f64::MIN)), |a, p| (a.0.min(p.0.truncate()), a.1.max(p.0.truncate())));
            for (k, t) in &doc.tiles {
                let org = tile_origin(*k);
                for s in t.tile.splines.iter().filter(|s| !s.deleted && !mine.contains(&s.id)) {
                    let p = org + DVec2::new(s.pos[0], s.pos[1]);
                    let far = s.length + 20.0;
                    if p.x < lo.x - far || p.y < lo.y - far || p.x > hi.x + far || p.y > hi.y + far || todo.iter().any(|t| t.1 == s.id) {
                        continue;
                    }
                    if bridge::info(&roots.content, &s.file).is_some() || !assets.spline(&s.file).is_some_and(|m| m.joinable()) {
                        continue;
                    }
                    let c = omsi_geometry::SplineCurve::from_map(s, org);
                    let n = (s.length / 0.5).ceil().max(1.0) as usize;
                    let half = assets.spline(&s.file).map(|m| m.half_width as f64).unwrap_or(3.0);
                    // (as wide as its outer edges need, on a road that crosses at a slant)
                    let mut span: Option<(f64, f64)> = None;
                    for i in 0..=n {
                        let at = s.length * i as f64 / n as f64;
                        let (q, side) = (c.point_at(at), roads::right(c.heading_at(at)));
                        let over = [-half, 0.0, half].iter().any(|x| { let e = q.truncate() + side * *x; line.windows(2).any(|w| q.z - w[0].0.z > 2.0 && roads::dist_to_segment(e, w[0].0.truncate(), w[1].0.truncate()) < w[0].1 + 0.6) });
                        if over {
                            span = Some((span.map_or(at, |s| s.0), at));
                        }
                    }
                    // (one that only touches it with its end lies beside a slab there already)
                    if let Some((a, b)) = span.filter(|x| x.1 - x.0 > 1.0) {
                        todo.push((*k, s.id, a - 0.6, b + 0.6, s.file.clone()));
                    }
                }
            }
        }
        let mut made: Vec<(TileKey, i64, f64, f64, String, String)> = Vec::new();
        for (k, id, a, b, file) in todo {
            match bridge::made(&roots, &file, Some(Style::Slab)) {
                Ok(new) if assets.spline_wait(&new, 5000).is_some() => made.push((k, id, a, b, file, new)),
                Ok(_) => {}
                Err(e) => log::warn!("slab over a cutting: {e}"),
            }
        }
        if made.is_empty() {
            return false;
        }
        let label = self.history.undo_label().unwrap_or(tr("Bridge", "Мост")).to_string();
        self.history.begin(&label);
        let mut roads_: Vec<i64> = Vec::new();
        for (k, id, a, b, old, new) in made {
            let Some(doc) = self.doc.as_mut() else { break };
            self.history.touch_tile(doc, k);
            self.history.touch_global(doc);
            // (its next piece may lie on another tile)
            for n in doc.spline(k, id).map(|s| [s.prev_id, s.next_id]).into_iter().flatten() {
                if let Some((nk, _)) = doc.find_spline(n) { self.history.touch_tile(doc, nk) }
            }
            let len = doc.spline(k, id).map(|s| s.length).unwrap_or(0.0);
            let (a, b) = (if a < 1.5 { 0.0 } else { a }, if b > len - 1.5 { len } else { b });
            let c = doc.spline(k, id).map(|s| omsi_geometry::SplineCurve::from_map(s, tile_origin(k)));
            if b < len { doc.split_spline(k, id, b); }
            let mut mid = (k, id);
            if a > 0.0 && let Some(n) = doc.split_spline(k, id, a) {
                mid = doc.find_spline(n).map(|x| (x.0, n)).unwrap_or((k, n));
            }
            let _ = c;
            self.history.touch_tile(doc, mid.0);
            if let Some(t) = doc.tiles.get_mut(&mid.0) {
                if let Some(s) = t.tile.splines.iter_mut().find(|s| s.id == mid.1) { s.file = new.clone() }
                t.touch_content();
            }
            roads_.push(mid.1);
            self.like(assets, &old, &new);
        }
        self.history.commit();
        self.history.merge_since(now.saturating_sub(1), &label);
        self.junctions_follow(assets, &roads_);
        if !self.pending_rebuild.is_empty() {
            // (made again in a step of their own at the next tick)
            self.history.begin(&label);
        }
        true
    }

    /// Those of all the map's bridges put anew.
    pub fn stand_all(&mut self) {
        for s in self.bridges_stood.values_mut() {
            s.hash = 0;
        }
        self.bridges_at = Some(u64::MAX);
    }

    fn stand(&mut self, _assets: &mut Assets, work: &[(Run, Vec<(DVec2, f64, f64)>)], old: &[Stood]) -> bool {
        let (Some(doc), Some(content)) = (self.doc.as_mut(), self.content_dir.clone()) else { return false };
        let folder = bridge::FOLDER.to_lowercase();
        let walls = bridge::WALL.to_lowercase();
        // what stood under them
        let mut gone: Vec<(TileKey, i64)> = Vec::new();
        for (k, t) in &doc.tiles {
            for o in t.tile.objects.iter().filter(|o| o.file.to_lowercase().starts_with(&folder)) {
                let p = tile_origin(*k) + DVec2::new(o.pos[0], o.pos[1]);
                let name = o.file.to_lowercase();
                let of = if name.contains("portal") { 1 } else if name.contains("lamp") { 2 } else { 0 };
                if old.iter().any(|s| s.kind == of && s.line.windows(2).any(|w| (w[0].z - o.pos[2]).abs() < 3.0 && roads::dist_to_segment(p, w[0].truncate(), w[1].truncate()) < 1.0 + s.wide * 0.25)) {
                    gone.push((*k, o.id));
                }
            }
        }
        // (a cutting's walls, beside it)
        let old_walls: Vec<(TileKey, i64)> = doc.tiles.iter().flat_map(|(k, t)| t.tile.splines.iter().filter(|s| !s.deleted && s.file.to_lowercase().starts_with(&walls)).map(move |s| (*k, s))).filter(|(k, s)| {
            let c = omsi_geometry::SplineCurve::from_map(s, tile_origin(*k));
            let p = c.point_at(s.length * 0.5);
            old.iter().any(|o| o.kind == 1 && o.line.windows(2).any(|w| (w[0].z - p.z).abs() < 14.0 && roads::dist_to_segment(p.truncate(), w[0].truncate(), w[1].truncate()) < 1.0 + o.wide * 0.5 + 0.5))
        }).map(|(k, s)| (k, s.id)).collect();
        let mut new_walls: Vec<(TileKey, MapSpline)> = Vec::new();
        // what is to stand there
        let mut new: Vec<(TileKey, String, DVec3, f64)> = Vec::new();
        for (r, under) in work {
            if r.kind() > 0 {
                stand_low(doc, &content, r, under, &mut new, &mut new_walls);
                continue;
            }
            let mut put = |doc: &Document, s: f64, end: Option<bool>| {
                let (p, h, mid, half, top, style) = r.at(s);
                let at = p.truncate() + roads::right(h) * mid;
                let what = Support::of(style, half * 2.0, end.is_some());
                let k = tile_of(at);
                if !doc.tiles.contains_key(&k) {
                    return;
                }
                match what.file(&content) {
                    // (an abutment looks away from its bridge)
                    Ok(f) => new.push((k, f, at.extend(p.z + top), if end == Some(false) { h + 180.0 } else { h })),
                    Err(e) => log::warn!("bridge pier: {e}"),
                }
            };
            for (n, s) in [0.0, r.len].into_iter().enumerate() {
                // (a slab over a cutting lies on the cutting's walls)
                let mid = r.at(r.len * 0.5).0;
                if r.lands[n] && !(r.len < 60.0 && mid.z - doc.ground(mid.truncate()) < 0.6) {
                    put(doc, s, Some(n == 1));
                }
            }
            // (piers evenly, each moved along to where its columns stand on no road)
            let free = |doc: &Document, s: f64| -> bool {
                let (p, h, mid, half, top, style) = r.at(s);
                let at = p.truncate() + roads::right(h) * mid;
                let low = p.z + top - style.depth();
                if low - doc.ground(at) < 0.6 {
                    return false;
                }
                let (cols, thick) = Support::of(style, half * 2.0, false).columns();
                cols.iter().map(|x| at + roads::right(h) * *x).all(|c| !under.iter().any(|(q, z, hw)| *z < low - 1.0 && (*q - c).length() < hw + thick + 0.4))
            };
            let span = self.bridges.span.max(6.0);
            // (one near an end that lies at a junction, or up in the air)
            let mut places: Vec<f64> = Vec::new();
            let (from, to) = (if r.open[0] { 2.0 } else { 0.0 }, if r.open[1] { r.len - 2.0 } else { r.len });
            if r.open[0] { places.push(from) }
            let n = ((to - from) / span).ceil().max(1.0) as usize;
            places.extend((1..n).map(|i| from + (to - from) * i as f64 / n as f64));
            if r.open[1] { places.push(to) }
            let step = (to - from) / n as f64;
            let mut last = f64::MIN;
            for s in places {
                let tries = (step * 0.45).floor() as i32;
                let at = (0..=tries).flat_map(|d| if d == 0 { vec![0.0] } else { vec![d as f64, -d as f64] }).map(|d| s + d).find(|s| *s > 1.5 && *s < r.len - 1.5 && *s - last > 3.0 && free(doc, *s));
                if let Some(s) = at {
                    last = s;
                    put(doc, s, None);
                }
            }
        }
        // (those that stand right already are left)
        let same = |o: &MapObject, k: TileKey, n: &(TileKey, String, DVec3, f64)| k == n.0 && o.file.eq_ignore_ascii_case(&n.1) && (tile_origin(k).extend(0.0) + DVec3::from(o.pos) - n.2).length() < 0.02 && roads::signed_deg(o.rot[0] - n.3).abs() < 0.1;
        gone.retain(|(k, id)| { let Some(o) = doc.object(*k, *id) else { return false }; match new.iter().position(|n| same(o, *k, n)) { Some(i) => { new.remove(i); false } None => true } });
        if gone.is_empty() && new.is_empty() && old_walls.is_empty() && new_walls.is_empty() {
            return false;
        }
        self.history.touch_global(doc);
        for (k, id) in old_walls {
            self.history.touch_tile(doc, k);
            doc.delete_spline(k, id);
        }
        for (k, s) in new_walls {
            self.history.touch_tile(doc, k);
            let t = doc.tiles.get_mut(&k).unwrap();
            t.tile.splines.push(s);
            t.touch_content();
        }
        for (k, id) in gone {
            self.history.touch_tile(doc, k);
            doc.delete_object(k, id);
        }
        for (k, file, p, h) in new {
            self.history.touch_tile(doc, k);
            let (org, id) = (tile_origin(k), doc.new_id());
            let t = doc.tiles.get_mut(&k).unwrap();
            t.tile.objects.push(MapObject { file, id, pos: [p.x - org.x, p.y - org.y, p.z], rot: [roads::norm_deg(h), 0.0, 0.0], ..Default::default() });
            t.touch_content();
        }
        true
    }
}

/// What stands with a cutting (its walls, the front of a tunnel it runs into) or a tunnel (lamps).
fn stand_low(doc: &mut Document, content: &std::path::Path, r: &Run, over: &[(DVec2, f64, f64)], new: &mut Vec<(TileKey, String, DVec3, f64)>, walls: &mut Vec<(TileKey, MapSpline)>) {
    let mut put = |doc: &Document, file: anyhow::Result<String>, at: DVec3, h: f64| {
        let k = tile_of(at.truncate());
        match file {
            Ok(f) if doc.tiles.contains_key(&k) => new.push((k, f, at, h)),
            Ok(_) => {}
            Err(e) => log::warn!("tunnel: {e}"),
        }
    };
    let middle = |s: f64| { let (p, h, mid, half, top, _) = r.at(s); ((p.truncate() + roads::right(h) * mid).extend(p.z + top), h, half) };
    if r.kind() == 2 {
        let n = (r.len / LAMPS).round().max(1.0) as usize;
        for i in 0..n {
            let (at, h, _) = middle(r.len * (i as f64 + 0.5) / n as f64);
            put(doc, bridge::lamp(content), at, h);
        }
        return;
    }
    for (n, s) in [0.0, r.len].into_iter().enumerate() {
        if r.into[n] {
            // (looking out of the tunnel, into the cutting)
            let (at, h, half) = middle(s);
            let up = doc.ground(at.truncate()) - at.z;
            put(doc, bridge::portal(content, half * 2.0, up), at, if n == 0 { h } else { h + 180.0 });
        }
    }
    // the walls: along the ground's edge on both sides, in pieces no longer than the ground needs
    let (Ok(full), Ok(low)) = (bridge::wall(content, false), bridge::wall(content, true)) else { return };
    for right in [true, false] {
        let mut line: Vec<(Seg, f64, f64, bool)> = Vec::new();
        for (c, i, mirror, _) in &r.pieces {
            // (how far right of the road's line the wall's face stands, as the road runs)
            let off = match (right, *mirror) { (true, false) => i.hi, (true, true) => -i.lo, (false, false) => i.lo, (false, true) => -i.hi };
            let out = if right { 0.3 } else { -0.3 };
            let n = c.length.ceil().max(1.0) as usize;
            let at = |s: f64| { let h = c.heading_at(s); (c.point_at(s).truncate() + roads::right(h) * off, h) };
            // (another road over it: its slab lies there)
            let covered = |s: f64| { let (p, _) = at(s); let z = c.point_at(s).z; over.iter().find(|(q, oz, hw)| *oz - z > 2.0 && (*q - p).length() < hw + 0.8).map(|o| o.1) };
            let mut from = 0usize;
            let mut was = covered(0.5 * c.length / n as f64).is_some();
            for j in 1..=n {
                let now = if j < n { covered((j as f64 + 0.5) * c.length / n as f64).is_some() } else { !was };
                if now == was && (j - from) < 8 {
                    continue;
                }
                let (a, b) = (c.length * from as f64 / n as f64, c.length * j as f64 / n as f64);
                let (p, h) = at(a);
                let radius = if c.radius == 0.0 { 0.0 } else { c.radius - off };
                let g = Seg { start: p, heading: roads::norm_deg(h), length: if c.radius == 0.0 { b - a } else { (b - a) * radius / c.radius }, radius };
                let top = |s: f64| { let (p, h) = at(s); let road = c.point_at(s).z; let ground = doc.ground(p + roads::right(h) * out); if was { covered((a + b) * 0.5).unwrap_or(ground).max(road) } else { ground.max(road + 0.1) } };
                line.push((g, top(a), top(b), was));
                (from, was) = (j, now);
            }
        }
        if !right {
            // (the road on its left: the other way along)
            line = line.iter().rev().map(|(g, a, b, u)| (roads::reverse(g), *b, *a, *u)).collect();
        }
        let ids: Vec<i64> = line.iter().map(|_| doc.new_id()).collect();
        for (i, (g, z0, z1, under)) in line.iter().enumerate() {
            let k = tile_of(g.start);
            if !doc.tiles.contains_key(&k) || g.length < 0.05 {
                continue;
            }
            let org = tile_origin(k);
            let slope = (z1 - z0) / g.length * 100.0;
            walls.push((k, MapSpline { file: if *under { low.clone() } else { full.clone() }, id: ids[i], prev_id: if i > 0 { ids[i - 1] } else { 0 }, next_id: ids.get(i + 1).copied().unwrap_or(0), pos: [g.start.x - org.x, g.start.y - org.y, *z0], heading: g.heading, length: g.length, radius: g.radius, grad_start: slope, grad_end: slope, delta_h: Some(z1 - z0), is_h: true, ..Default::default() }));
        }
    }
}

/// Points along the roads and tracks other than `mine` within `reach` of the curves: (point,
/// height, half width).
fn others_near(doc: &Document, assets: &mut Assets, curves: &[omsi_geometry::SplineCurve], mine: &std::collections::HashSet<i64>, reach: f64) -> Vec<(DVec2, f64, f64)> {
    let pts: Vec<DVec2> = curves.iter().flat_map(|c| { let n = (c.length / 6.0).ceil().max(1.0) as usize; (0..=n).map(move |i| c.point_at(c.length * i as f64 / n as f64).truncate()) }).collect();
    let (lo, hi) = pts.iter().fold((DVec2::splat(f64::MAX), DVec2::splat(f64::MIN)), |a, p| (a.0.min(*p), a.1.max(*p)));
    let mut out = Vec::new();
    for (k, t) in &doc.tiles {
        let org = tile_origin(*k);
        for s in t.tile.splines.iter().filter(|s| !s.deleted && !mine.contains(&s.id)) {
            let p = org + DVec2::new(s.pos[0], s.pos[1]);
            let far = s.length + reach;
            if p.x < lo.x - far || p.y < lo.y - far || p.x > hi.x + far || p.y > hi.y + far {
                continue;
            }
            let Some(m) = assets.spline(&s.file).filter(|m| m.joinable()) else { continue };
            let c = omsi_geometry::SplineCurve::from_map(s, org);
            let n = s.length.ceil().max(1.0) as usize;
            out.extend((0..=n).map(|i| c.point_at(s.length * i as f64 / n as f64)).filter(|q| pts.iter().any(|p| (q.truncate() - *p).length() < reach + 6.0)).map(|q| (q.truncate(), q.z, m.half_width as f64)));
        }
    }
    out
}
