//! A lane more or a lane less on the selected roads, with a button: each road, from junction to
//! junction (or on through them), gets its type with the lane (see `crate::lane_count`), what
//! stands on its footways moves with the kerb, and its junctions are made again as wide.

use super::*;
use crate::junction::merged;
use crate::lane_count::{self, Side as Edge};

/// A piece of the road being changed: whether it runs against the first one picked, and what
/// changes across it (outward from its line on a side: from where, how far).
pub(super) struct Piece {
    pub key: TileKey,
    pub id: i64,
    pub flip: bool,
}

/// A piece given another type: whether it is laid mirrored, the type, and what moves across it
/// (on which side of its line: 1 right, -1 left).
pub(super) type Work = (TileKey, i64, bool, String, Vec<(f64, lane_count::Moved)>);

/// What a click on the buttons asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Which {
    Right,
    Left,
    Both,
}

/// How much of the selected roads a change of lanes goes for.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Span {
    /// Each whole, from junction to junction.
    Road,
    /// And on through the junctions, as long as the road ahead is of the same type.
    Through,
    /// Only the pieces selected, the road widening into them over this many metres.
    Selected(f64),
}

impl Editor {
    /// The roads through one junction of openMapper's, as its arms.
    pub(crate) fn arms_of_plate(&self, assets: &mut Assets, id: i64) -> Vec<crate::junction::Arm> {
        let (Some(doc), Some(content)) = (self.doc.as_ref(), self.content_dir.as_deref()) else { return Vec::new() };
        let Some((k, o)) = doc.tiles.iter().find_map(|(k, t)| t.tile.objects.iter().find(|o| o.id == id).map(|o| (*k, o))) else { return Vec::new() };
        let Some((abs, helpers)) = plate_helpers(content, assets, &o.file) else { return Vec::new() };
        let mut arms: Vec<crate::junction::Arm> = Vec::new();
        for a in selection::arms_of(doc, &selection::helper_points(doc, k, id, abs, &helpers)) {
            if let Some((key, sid, at_end)) = selection::free_end_at(doc, a.pos.truncate()) {
                if !arms.iter().any(|x| x.id == sid && x.at_end == at_end) {
                    arms.push(crate::junction::Arm { key, id: sid, at_end });
                }
            }
        }
        arms
    }

    /// The road a piece is of, up to its junctions, each piece with whether it runs against it.
    fn same_road(&self, key: TileKey, id: i64, flip: bool) -> Vec<Piece> {
        let Some(doc) = self.doc.as_ref() else { return Vec::new() };
        let mut out = vec![Piece { key, id, flip }];
        let mut i = 0;
        while i < out.len() && out.len() < 400 {
            let (me, flip) = (out[i].id, out[i].flip);
            let Some(s) = doc.spline(out[i].key, me) else { break };
            for (n, ahead) in [(s.next_id, true), (s.prev_id, false)] {
                if n == 0 || out.iter().any(|p| p.id == n) {
                    continue;
                }
                let Some((k, o)) = doc.find_spline(n) else { continue };
                // (it goes on the same way when it starts where this one ends)
                let turned = if ahead { o.prev_id != me } else { o.next_id != me };
                out.push(Piece { key: k, id: n, flip: flip != turned });
            }
            i += 1;
        }
        out
    }

    /// The pieces a change to the roads `picked` goes for, each once.
    pub(super) fn pieces_of(&self, assets: &mut Assets, picked: &[(TileKey, i64)], span: Span) -> Vec<Piece> {
        // the pieces, each road once
        let mut pieces: Vec<Piece> = Vec::new();
        for (k, id) in picked.iter().copied() {
            if pieces.iter().any(|p| p.id == id) {
                continue;
            }
            let mut road = self.same_road(k, id, false);
            match span {
                Span::Through => self.on_through(assets, &mut road),
                Span::Selected(_) => road.retain(|p| picked.iter().any(|q| q.1 == p.id)),
                Span::Road => {}
            }
            road.retain(|p| !pieces.iter().any(|q| q.id == p.id));
            pieces.extend(road);
        }
        pieces
    }

    /// The selected roads (each whole, from junction to junction; `through`: and on through
    /// them, as long as the road ahead is of the same type) with a lane more or less.
    pub fn change_lanes(&mut self, assets: &mut Assets, roots: &crate::install::Roots, which: Which, add: bool, span: Span) {
        let picked: Vec<(TileKey, i64)> = self.selection().into_iter().filter_map(|s| if let Sel::Spline(k, id) = s { Some((k, id)) } else { None }).collect();
        let pieces = self.pieces_of(assets, &picked, span);
        let Some(doc) = self.doc.as_ref() else { return };
        // each type as it will be, for the side it is changed on
        type Done = Result<(String, Vec<(f64, lane_count::Moved)>), String>;
        let mut types: std::collections::HashMap<(String, bool), Done> = Default::default();
        let mut work: Vec<Work> = Vec::new();
        let mut why = None;
        for p in &pieces {
            let Some(s) = doc.spline(p.key, p.id) else { continue };
            if !assets.spline(&s.file).is_some_and(|m| m.joinable() && !m.is_track()) {
                continue;
            }
            let turned = p.flip != s.mirror;
            let done = types.entry((s.file.to_lowercase(), turned)).or_insert_with(|| {
                let sides = match which {
                    Which::Right => vec![Edge::Right],
                    Which::Left => vec![Edge::Left],
                    Which::Both => vec![Edge::Right, Edge::Left],
                };
                let (mut rel, mut moved) = (s.file.clone(), Vec::new());
                for side in sides {
                    let side = if turned { side.other() } else { side };
                    let (next, m) = lane_count::changed(roots, &rel, side, add).map_err(|e| e.to_string())?;
                    rel = next;
                    moved.push((if side == Edge::Right { 1.0 } else { -1.0 }, m));
                }
                Ok((rel, moved))
            });
            match done {
                Ok((rel, moved)) => work.push((p.key, p.id, s.mirror, rel.clone(), moved.clone())),
                Err(e) => why = Some(e.clone()),
            }
        }
        if work.is_empty() {
            self.error(why.unwrap_or_else(|| tr("Select a road first", "Сначала выделите дорогу").into()));
            return;
        }
        let types: Vec<(String, String)> = types.iter().filter_map(|(k, v)| v.as_ref().ok().map(|v| (k.0.clone(), v.0.clone()))).collect();
        self.retype_roads(assets, roots, tr("Lanes of a road", "Полосы дороги"), types, work, span, why, &Default::default());
    }

    /// The pieces of roads given other types (`types`: each old one's, in small letters, with its
    /// new one), in one step: what stands on their footways moves with the kerb, and their
    /// junctions are made again as wide. `rules`: those of pieces whose lanes are numbered anew.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn retype_roads(&mut self, assets: &mut Assets, roots: &crate::install::Roots, what: &'static str, types: Vec<(String, String)>, work: Vec<Work>, span: Span, why: Option<String>, rules: &std::collections::HashMap<i64, Vec<omsi_map::MapRule>>) {
        for (old, new) in types {
            if assets.spline_wait(&new, 5000).is_none() {
                self.error(tr("The road with that lane could not be read", "Дорогу с такой полосой не удалось прочитать"));
                return;
            }
            let style = self.road_styles.get(&old);
            if style != self.road_styles.get(&new) {
                self.road_styles.set(&new, style);
                if let Err(e) = self.road_styles.save(&roots.content) {
                    log::warn!("road styles: {e}");
                }
            }
        }
        let mut plates: Vec<i64> = self.own_plates().into_iter().filter(|id| self.arms_of_plate(assets, *id).iter().any(|a| work.iter().any(|w| w.1 == a.id))).collect();
        plates.sort();
        self.history.begin(what);
        let doc = self.doc.as_mut().unwrap();
        for k in doc.tiles.keys().copied().collect::<Vec<_>>() {
            self.history.touch_tile(doc, k);
        }
        self.history.touch_global(doc);
        let shifts = beside(doc, assets, &work);
        for (k, id, _, rel, moved) in &work {
            let Some(t) = doc.tiles.get_mut(k) else { continue };
            let Some(n) = t.tile.splines.iter().position(|s| s.id == *id) else { continue };
            let s = &mut t.tile.splines[n];
            let old = std::mem::replace(&mut s.file, rel.clone());
            let buses = crate::busway::bus_lanes(&old);
            match rules.get(id) {
                Some(r) => s.rules = r.clone(),
                None => s.rules.retain(|r| !buses.iter().any(|b| *b as i32 == r.path_index)),
            }
            for gone in moved.iter().filter_map(|m| m.1.gone) {
                s.rules.retain(|r| r.path_index != gone as i32);
                for r in s.rules.iter_mut().filter(|r| r.path_index > gone as i32) {
                    r.path_index -= 1;
                }
            }
            crate::busway::renew_rules("", rel, &mut s.rules);
            // (rows of lamps and trees along it: out with the kerb)
            for a in t.tile.spline_attachments.iter_mut().filter(|a| a.spline_index == n as i32) {
                for (sign, m) in moved {
                    if a.offset[0] * sign > m.from + 0.3 {
                        a.offset[0] += m.by * sign;
                    }
                }
            }
            t.touch_content();
        }
        for (k, id, to) in shifts {
            let Some(doc) = self.doc.as_mut() else { return };
            let Some(o) = selection::origin_of(doc, Sel::Object(k, id)) else { continue };
            selection::transform(doc, &mut self.history, &[o], DVec2::ZERO, 0.0, to - o.pos);
        }
        // the junctions: the other roads cut back by what this one widened, else made anew
        let mut anew = Vec::new();
        for id in plates {
            if !self.widen_plate(assets, id, &work) {
                anew.push(id);
            }
        }
        for id in anew {
            self.remake_plate(assets, id);
        }
        // (where the road goes on as it was: widened little by little)
        if let Span::Selected(taper) = span {
            let ends: Vec<(TileKey, i64, bool)> = {
                let Some(doc) = self.doc.as_ref() else { return };
                let on = |id: i64| id != 0 && !work.iter().any(|w| w.1 == id);
                work.iter().filter_map(|w| doc.spline(w.0, w.1).map(|s| (w, s))).flat_map(|(w, s)| [(on(s.prev_id), false), (on(s.next_id), true)].into_iter().filter(|e| e.0).map(|e| (w.0, w.1, e.1)).collect::<Vec<_>>()).collect()
            };
            self.adapt_joints_over(assets, ends, taper);
        }
        self.finish_step();
        self.set_selection(work.iter().map(|w| Sel::Spline(w.0, w.1)).filter(|s| matches!(s, Sel::Spline(k, id) if self.doc.as_ref().is_some_and(|d| d.spline(*k, *id).is_some()))).collect());
        if let Some(e) = why {
            self.toast(e);
        }
    }

    /// A road carried on through its junctions, by the arm straight ahead, while it is the same
    /// road type.
    fn on_through(&self, assets: &mut Assets, road: &mut Vec<Piece>) {
        let plates: Vec<(i64, Vec<crate::junction::Arm>)> = self.own_plates().into_iter().map(|id| (id, self.arms_of_plate(assets, id))).collect();
        let Some(doc) = self.doc.as_ref() else { return };
        let end = |a: &crate::junction::Arm| -> Option<(DVec2, f64, String)> {
            let s = doc.spline(a.key, a.id)?;
            let c = omsi_geometry::SplineCurve::from_map(s, tile_origin(a.key));
            let l = if a.at_end { s.length } else { 0.0 };
            // (the heading out of the road, into the junction)
            Some((c.point_at(l).truncate(), if a.at_end { c.heading_at(l) } else { c.heading_at(l) + 180.0 }, s.file.to_lowercase()))
        };
        let mut i = 0;
        while i < road.len() {
            for at_end in [false, true] {
                let (key, id, flip) = (road[i].key, road[i].id, road[i].flip);
                let Some((_, arms)) = plates.iter().find(|p| p.1.iter().any(|a| a.id == id && a.at_end == at_end)) else { continue };
                let Some((p, h, file)) = end(&crate::junction::Arm { key, id, at_end }) else { continue };
                let ahead = arms.iter().filter(|a| a.id != id).filter_map(|a| end(a).map(|e| (a, e))).filter(|(_, e)| e.2 == file && roads::signed_deg(e.1 + 180.0 - h).abs() < 35.0 && (e.0 - p).perp_dot(roads::dir(h)).abs() < 3.0 + (e.0 - p).length() * 0.35).min_by(|a, b| (a.1.0 - p).length().total_cmp(&(b.1.0 - p).length()));
                let Some((a, _)) = ahead else { continue };
                if road.iter().any(|r| r.id == a.id) {
                    continue;
                }
                let forward = at_end != flip;
                let turned = if forward { a.at_end } else { !a.at_end };
                let more = self.same_road(a.key, a.id, turned);
                road.extend(more);
            }
            i += 1;
        }
    }

    /// An ordinary junction made again for a road wider than it was: the roads that come out on
    /// the side it grew on cut back as far first. Whether that was possible.
    fn widen_plate(&mut self, assets: &mut Assets, id: i64, work: &[Work]) -> bool {
        let Some(content) = self.content_dir.clone() else { return false };
        let file = self.doc.as_ref().and_then(|d| d.tiles.values().find_map(|t| t.tile.objects.iter().find(|o| o.id == id)).map(|o| o.file.clone()));
        if file.is_none_or(|f| merged::is_merged(&omsi_cfg::resolve_path(&content, &f))) {
            return false;
        }
        let arms = self.arms_of_plate(assets, id);
        let Some(doc) = self.doc.as_mut() else { return false };
        let out_of = |doc: &Document, a: &crate::junction::Arm| -> Option<(f64, f64)> {
            let s = doc.spline(a.key, a.id)?;
            let c = omsi_geometry::SplineCurve::from_map(s, tile_origin(a.key));
            Some(if a.at_end { (c.heading_at(s.length) + 180.0, c.heading_at(s.length)) } else { (c.heading_at(0.0), c.heading_at(0.0)) })
        };
        // (which way, on the map, each changed road grew, and how far)
        let mut grew: Vec<(DVec2, f64)> = Vec::new();
        for a in &arms {
            let Some(w) = work.iter().find(|w| w.1 == a.id) else { continue };
            let Some((_, own)) = out_of(doc, a) else { continue };
            let hand = if w.2 { -1.0 } else { 1.0 };
            grew.extend(w.4.iter().filter(|m| m.1.by > 0.0).map(|(sign, m)| (roads::right(own) * sign * hand, m.by)));
        }
        let mut cut = Vec::new();
        for a in &arms {
            if work.iter().any(|w| w.1 == a.id) {
                continue;
            }
            let Some((out, _)) = out_of(doc, a) else { return false };
            let by = grew.iter().filter(|g| g.0.dot(roads::dir(out)) > 0.35).map(|g| g.1).fold(0.0, f64::max);
            if by > 0.0 {
                // (a street too short for that: the junctions round it are made anew)
                let mut room = 0.0;
                let mut cur = doc.find_spline(a.id).map(|(k, s)| (k, s.clone()));
                let mut n = 0;
                while let Some((_, s)) = cur.take() {
                    room += s.length;
                    n += 1;
                    let next = if a.at_end { s.prev_id } else { s.next_id };
                    if room < 40.0 && next != 0 && n < 50 {
                        cur = doc.find_spline(next).map(|(k, s)| (k, s.clone()));
                    }
                }
                if room < by + 3.0 {
                    return false;
                }
                cut.push((a.clone(), by));
            }
        }
        for (a, by) in cut {
            if let Some((key, id2, at_end)) = doc.trim(a.key, a.id, a.at_end, by) {
                self.pending_arms.entry(id).or_default().push(crate::junction::Arm { key, id: id2, at_end });
            }
        }
        self.rebuild_junction(assets, id);
        true
    }

    /// One junction taken apart and its roads joined again, inside an open history step that
    /// keeps every tile.
    fn remake_plate(&mut self, assets: &mut Assets, id: i64) {
        let at = self.doc.as_ref().and_then(|d| d.tiles.iter().find_map(|(k, t)| t.tile.objects.iter().find(|o| o.id == id).map(|o| tile_origin(*k) + DVec2::new(o.pos[0], o.pos[1]))));
        let Some(at) = at else { return };
        let keep = self.authors_places(assets);
        let Some(p) = self.plates_near(assets, &[(at, 0.0), (at, 0.0)], 5.0).into_iter().find(|p| p.0 == id) else { return };
        if !self.dissolve(assets, id) {
            return;
        }
        let mut places = vec![p.1];
        places.extend((0..8).map(|i| p.1 + roads::dir(i as f64 * 45.0) * p.2 * 0.6));
        places.extend(p.3.iter().flat_map(|l| l.segs.iter().map(|s| s.start)));
        self.aj_keep = Some(keep);
        self.aj_area = Some((at, p.2 + 10.0));
        self.join_together(assets, &places, 18.0);
        self.aj_keep = None;
        self.aj_area = None;
        for id in self.orphaned_junctions(assets) {
            self.rebuild_junction(assets, id);
        }
    }
}

/// The objects standing past the lanes that change, on the roads' footways, and where they go:
/// out (or in) with the kerb. Junctions, their lights and what is far off stay.
#[allow(clippy::type_complexity)]
pub(super) fn beside(doc: &Document, assets: &mut Assets, work: &[Work]) -> Vec<(TileKey, i64, DVec2)> {
    let mut roads_: Vec<(omsi_geometry::SplineCurve, f64, f64, f64, f64, f64)> = Vec::new();
    for (k, id, mirror, _, moved) in work {
        let Some(s) = doc.spline(*k, *id) else { continue };
        let Some(m) = assets.spline(&s.file) else { continue };
        let (lo, hi) = crate::pocket::extent(&m).map(|(a, b)| (a as f64, b as f64)).unwrap_or((-m.half_width as f64, m.half_width as f64));
        for (sign, mv) in moved {
            let edge = if *sign > 0.0 { hi } else { -lo };
            // (on the map, a mirrored road has its sides the other way round)
            roads_.push((omsi_geometry::SplineCurve::from_map(s, tile_origin(*k)), s.length, if *mirror { -sign } else { *sign }, mv.from, edge, mv.by));
        }
    }
    let mut out = Vec::new();
    for (k, t) in &doc.tiles {
        for o in &t.tile.objects {
            if is_own_junction(&o.file) || o.var_parent.is_some_and(|p| doc.tiles.values().any(|t| t.tile.objects.iter().any(|x| x.id == p && is_own_junction(&x.file)))) {
                continue;
            }
            let p = tile_origin(*k) + DVec2::new(o.pos[0], o.pos[1]);
            let mut best: Option<(f64, DVec2)> = None;
            for (c, len, sign, from, edge, by) in &roads_ {
                if (c.point_at(len * 0.5).truncate() - p).length() > len * 0.5 + edge + 2.0 {
                    continue;
                }
                let n = (len / 1.0).ceil().max(1.0) as usize;
                let (d, at) = (0..=n).map(|i| len * i as f64 / n as f64).map(|s| ((c.point_at(s).truncate() - p).length(), s)).min_by(|a, b| a.0.total_cmp(&b.0)).unwrap();
                let side = roads::right(c.heading_at(at)) * *sign;
                let x = (p - c.point_at(at).truncate()).dot(side);
                if x > from + 0.5 && x < edge + 0.4 && d < x + 1.5 && best.is_none_or(|b| d < b.0) {
                    best = Some((d, side * *by));
                }
            }
            if let Some((_, by)) = best {
                out.push((*k, o.id, p + by));
            }
        }
    }
    out
}
