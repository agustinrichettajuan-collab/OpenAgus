//! A junction's handles on the map: each of its roads can be taken by its end and moved as it
//! is, and each of the two corners there by itself.

use super::replan::run_from;
use super::*;
use crate::junction::corners::{self, Mouth};
use crate::junction::{merged, Shift};

/// A road ending at the selected junction.
#[derive(Debug, Clone)]
pub(crate) struct Node {
    pub road: crate::junction::Arm,
    pub mouth: Mouth,
    /// Its corners, the right one and the left one looking out: how far they were moved.
    pub by: [Shift; 2],
    /// They can be (a turning lane before the junction, a joint of two roads: not).
    pub corners: bool,
}

impl Node {
    pub fn corner(&self, right: bool) -> DVec2 {
        let s = usize::from(!right);
        corners::place(self.mouth.end.truncate(), self.mouth.out, right, self.mouth.wide[s], self.by[s])
    }

    /// Where that corner lies when it was not moved: at the edge of the road.
    pub fn home(&self, right: bool) -> DVec2 {
        corners::place(self.mouth.end.truncate(), self.mouth.out, right, self.mouth.wide[usize::from(!right)], Shift::default())
    }

    /// The turn that has the road leave towards `to` (degrees).
    pub fn turn_to(&self, to: DVec2) -> f64 {
        let v = to - self.mouth.end.truncate();
        if v.length() < 0.5 { 0.0 } else { roads::signed_deg(roads::heading_of(v) - self.mouth.out).clamp(-MOST_TURN, MOST_TURN) }
    }

    /// The corner taken to `to`: how far the road is cut back for its kerb to get there (m),
    /// and both corners as they are then, seen from the road's new end.
    fn pulled(&self, right: bool, to: DVec2) -> (f64, [DVec2; 2]) {
        let m = &self.mouth;
        let s = usize::from(!right);
        let mut by = corners::shift_to(m.end.truncate(), m.out, right, m.wide[s], to);
        // (never into its lanes; and near where the road's edge ends, on it)
        by.across = by.across.clamp(m.lanes[s] - m.wide[s], 12.0);
        by.along = by.along.min(40.0);
        if by.across.abs() < 0.4 {
            by.across = 0.0;
            if by.along.abs() < 0.4 {
                by.along = 0.0;
            }
        }
        let cut = corners::lead(by.across, m.reach[s]) - by.along;
        let mut at = [self.corner(true), self.corner(false)];
        at[s] = corners::place(m.end.truncate(), m.out, right, m.wide[s], by);
        (if cut < 0.02 { 0.0 } else { cut.max(0.55) }, at)
    }

    /// The corners' shifts for these places, its road ending as `m`.
    fn shifts(m: &Mouth, at: [DVec2; 2]) -> [Shift; 2] {
        [true, false].map(|right| {
            let s = usize::from(!right);
            let by = corners::shift_to(m.end.truncate(), m.out, right, m.wide[s], at[s]);
            let near = |v: f64| if v.abs() < 0.02 { 0.0 } else { v };
            Shift { along: near(by.along), across: near(by.across) }
        })
    }
}

/// The selected junction's roads.
#[derive(Debug, Clone)]
pub(crate) struct Nodes {
    pub id: i64,
    /// Made of roads run together (see [`merged`]).
    pub merged: bool,
    turn: f64,
    fork: bool,
    pub list: Vec<Node>,
}

/// How far a road's end can be turned at once (degrees).
const MOST_TURN: f64 = 60.0;

/// What is taken hold of: a road by its end, to be moved or turned, or one of its corners (its right one or not).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Grip {
    Road,
    /// The heading the road leaves with, turned about its end.
    Turn,
    Corner(bool),
}

fn no_room() -> String {
    tr("There is no room for that: the kerbs or the lanes would run over each other", "Там нет места: бордюры или полосы наедут друг на друга").into()
}

fn no_road() -> String {
    tr("Could not reconnect the junction", "Не удалось соединить дороги с перекрёстком").into()
}

impl Editor {
    /// The roads of the junction selected, when it is one of openMapper's own.
    pub(crate) fn road_nodes(&self, assets: &mut Assets) -> Option<Nodes> {
        let Some(Sel::Object(k, id)) = self.selected else { return None };
        let (doc, content) = (self.doc.as_ref()?, self.content_dir.as_deref()?);
        let o = doc.object(k, id)?;
        if !is_own_junction(&o.file) {
            return None;
        }
        let path = omsi_cfg::resolve_path(content, &o.file);
        let (abs, helpers) = plate_helpers(content, assets, &o.file)?;
        let opts = corners::options_of(&path);
        let lines = merged::read(&path, doc.object_world(k, o, abs), o.rot[0]);
        let mut list: Vec<Node> = Vec::new();
        for a in selection::arms_of(doc, &selection::helper_points(doc, k, id, abs, &helpers)) {
            let Some((key, sid, at_end)) = selection::free_end_at(doc, a.pos.truncate()) else { continue };
            let road = crate::junction::Arm { key, id: sid, at_end };
            let Some(mouth) = corners::mouth(doc, assets, &road) else { continue };
            list.push(Node { road, mouth, by: Default::default(), corners: false });
        }
        let outs: Vec<f64> = list.iter().map(|n| roads::norm_deg(n.mouth.out - o.rot[0])).collect();
        let kept = corners::by_arm(&outs, &opts.pulls);
        let plain = lines.is_empty() && list.len() >= 3 && !opts.mid_crossing;
        for (i, n) in list.iter_mut().enumerate() {
            if let Some((l, e)) = line_at(&lines, n.mouth.end.truncate()) {
                (n.by, n.corners) = (lines[l].pulls[e], true);
            } else if plain {
                n.by = kept[i].map(|b| b.unwrap_or_default());
                n.corners = !opts.turns.iter().any(|t| roads::signed_deg(t.out - outs[i]).abs() < 20.0);
            }
        }
        Some(Nodes { id, merged: !lines.is_empty(), turn: o.rot[0], fork: opts.fork, list })
    }

    /// The edges of a node's road from the junction out, its right one and its left one.
    pub(crate) fn node_edges(&self, n: &Node, len: f64) -> [Vec<DVec3>; 2] {
        let Some(doc) = self.doc.as_ref() else { return Default::default() };
        let segs = run_from(doc, (n.road.key, n.road.id, n.road.at_end), len);
        [1.0, -1.0].map(|side| {
            let w = n.mouth.wide[usize::from(side < 0.0)] * side;
            segs.iter().flat_map(|s| { let k = if s.radius == 0.0 { 1 } else { (s.length / 2.0).ceil().max(1.0) as usize }; (0..=k).map(move |i| { let t = s.length * i as f64 / k as f64; (s.point(t) + roads::right(s.heading_at(t)) * w).extend(n.mouth.end.z) }) }).collect()
        })
    }

    /// How the junction would lie with a node's grip taken to `to`: its kerbs, and whether it
    /// can be made so. None for one of roads run together, whose shape is only known when made.
    pub(crate) fn node_preview(&self, assets: &mut Assets, nodes: &Nodes, i: usize, grip: Grip, to: DVec2) -> Option<corners::Outline> {
        if nodes.merged || nodes.list.len() < 3 {
            return None;
        }
        let n = nodes.list.get(i)?;
        let mut pulls: Vec<[Shift; 2]> = nodes.list.iter().map(|n| n.by).collect();
        let mut deg = 0.0;
        let by = match grip {
            Grip::Road => to - n.mouth.end.truncate(),
            Grip::Turn => {
                deg = n.turn_to(to);
                DVec2::ZERO
            }
            Grip::Corner(right) => {
                let (cut, at) = n.pulled(right, to);
                let by = roads::dir(n.mouth.out) * cut;
                pulls[i] = Node::shifts(&Mouth { end: n.mouth.end + by.extend(0.0), ..n.mouth }, at);
                by
            }
        };
        let arms: Vec<crate::junction::Arm> = nodes.list.iter().map(|n| n.road).collect();
        corners::outline(self.doc.as_ref()?, assets, &arms, &pulls, Some((i, by, deg)), nodes.fork, if matches!(grip, Grip::Corner(_)) { 0.8 } else { 2.0 })
    }

    /// A node's grip taken to `to`: the road's end moved with the road and its corners as they
    /// are, or one corner by itself. One undo step.
    pub(crate) fn move_node(&mut self, assets: &mut Assets, nodes: &Nodes, i: usize, grip: Grip, to: DVec2) -> Result<(), String> {
        let n = nodes.list.get(i).ok_or_else(no_road)?.clone();
        if self.node_preview(assets, nodes, i, grip, to).is_some_and(|o| !o.good) {
            return Err(no_room());
        }
        let was = self.selected;
        self.history.begin(match grip {
            Grip::Road => tr("Move junction node", "Перемещение узла перекрёстка"),
            Grip::Turn => tr("Turn a road at the junction", "Поворот дороги у перекрёстка"),
            Grip::Corner(_) => tr("Move a corner of the junction", "Перемещение угла перекрёстка"),
        });
        if let Some(doc) = self.doc.as_ref().filter(|_| nodes.merged) {
            let keys: Vec<TileKey> = doc.tiles.keys().copied().collect();
            for k in keys {
                self.history.touch_tile(doc, k);
            }
            self.history.touch_global(doc);
        }
        let done = match (nodes.merged, grip) {
            (false, Grip::Road) => self.move_road(&n, to, 0.0).and_then(|road| self.plate_again(assets, nodes, road, None)),
            (false, Grip::Turn) => {
                let deg = n.turn_to(to);
                self.move_road(&n, n.mouth.end.truncate(), deg).and_then(|road| self.plate_again(assets, nodes, road, Some((i, n.by, roads::norm_deg(n.mouth.out + deg)))))
            }
            (false, Grip::Corner(right)) => self.cut_for(assets, &n, right, to).and_then(|(road, by, out)| self.plate_again(assets, nodes, road, Some((i, by, out)))),
            (true, _) => self.merged_node(assets, nodes, &n, grip, to),
        };
        match done {
            Ok(()) => {
                self.history.commit();
                Ok(())
            }
            Err(e) => {
                (self.pending_arms.remove(&nodes.id), self.pending_options.remove(&nodes.id));
                if let Some(doc) = self.doc.as_mut() {
                    self.history.rollback(doc);
                }
                self.select(was);
                Err(e)
            }
        }
    }

    /// The road's end carried to `to` and turned by `deg`, the road bending after it.
    fn move_road(&mut self, n: &Node, to: DVec2, deg: f64) -> Result<crate::junction::Arm, String> {
        let doc = self.doc.as_ref().ok_or_else(no_road)?;
        let arrive = roads::norm_deg(n.mouth.out + deg + 180.0);
        let plan = reshape::carry_end(doc, n.road.key, n.road.id, n.road.at_end, to, arrive, 0.0, &|_| false)?;
        // (a bend tighter than the road is wide folds it over)
        let half = n.mouth.wide[0].max(n.mouth.wide[1]);
        if plan.pieces.iter().flat_map(|p| &p.segs).any(|s| s.radius != 0.0 && s.radius.abs() < half + 0.5) {
            return Err(tr("That bend is too sharp", "Слишком крутой поворот").into());
        }
        self.apply_plan(&plan);
        self.doc.as_ref().and_then(|d| selection::free_end_at(d, to)).map(|(key, id, at_end)| crate::junction::Arm { key, id, at_end }).ok_or_else(no_road)
    }

    /// The road cut back as far as its corner's kerb needs; its end then, both corners' shifts
    /// from there, and the heading out.
    fn cut_for(&mut self, assets: &mut Assets, n: &Node, right: bool, to: DVec2) -> Result<(crate::junction::Arm, [Shift; 2], f64), String> {
        let (cut, at) = n.pulled(right, to);
        let doc = self.doc.as_mut().ok_or_else(no_road)?;
        let mut road = n.road;
        if cut > 0.0 {
            if cut > reach_along(doc, road.key, road.id, road.at_end) - 3.0 {
                return Err(tr("The road is too short to be cut back for that corner", "Дорога слишком короткая, чтобы укоротить её под этот угол").into());
            }
            let (a, b) = (n.mouth.end.truncate(), n.mouth.end.truncate() + roads::dir(n.mouth.out) * cut);
            for p in [a, (a + b) * 0.5, b] {
                for k in [tile_of(p), road.key] {
                    if doc.tiles.contains_key(&k) {
                        self.history.touch_tile(doc, k);
                    }
                }
            }
            self.history.touch_global(doc);
            let (key, id, at_end) = doc.trim(road.key, road.id, road.at_end, cut).ok_or_else(no_road)?;
            road = crate::junction::Arm { key, id, at_end };
        }
        let m = corners::mouth(doc, assets, &road).ok_or_else(no_road)?;
        Ok((road, Node::shifts(&m, at), m.out))
    }

    /// An ordinary junction made again with this road's new end, and its corners when given.
    fn plate_again(&mut self, assets: &mut Assets, nodes: &Nodes, road: crate::junction::Arm, corners: Option<(usize, [Shift; 2], f64)>) -> Result<(), String> {
        let id = nodes.id;
        if let Some((i, by, out)) = corners {
            let (Some(doc), Some(content), Some(Sel::Object(k, _))) = (self.doc.as_ref(), self.content_dir.as_ref(), self.selected) else { return Err(no_road()) };
            let file = doc.object(k, id).map(|o| o.file.clone()).ok_or_else(no_road)?;
            let mut opts = (*corners::options_of(&omsi_cfg::resolve_path(content, &file))).clone();
            // (written anew for every road, under its heading before the junction was turned)
            opts.pulls = nodes
                .list
                .iter()
                .enumerate()
                .flat_map(|(j, n)| { let (by, out) = if j == i { (by, out) } else { (n.by, n.mouth.out) }; [true, false].map(|right| crate::junction::Pull { out: roads::norm_deg(out - nodes.turn), right, by: by[usize::from(!right)] }) })
                .filter(|p| !p.by.is_none())
                .collect();
            // (what is kept under the road's heading goes with it when it is turned)
            let was = nodes.list[i].mouth.out;
            let turned = |h: &mut f64| if roads::signed_deg(*h - was).abs() < 20.0 { *h = roads::norm_deg(*h + out - was) };
            opts.crossings.iter_mut().for_each(turned);
            opts.signs.iter_mut().for_each(|s| turned(&mut s.0));
            opts.turns.iter_mut().for_each(|t| turned(&mut t.out));
            self.pending_options.insert(id, opts);
        }
        self.pending_arms.entry(id).or_default().push(road);
        self.rebuild_junction(assets, id);
        self.pending_arms.remove(&id);
        match self.selected {
            Some(Sel::Object(_, new)) if new != id => {
                self.level_under(assets);
                Ok(())
            }
            _ => Err(no_road()),
        }
    }

    /// The ground brought to the selected junction, out to its corners.
    fn level_under(&mut self, assets: &mut Assets) {
        if !self.follow_ground {
            return;
        }
        let Some(nodes) = self.road_nodes(assets).filter(|n| !n.list.is_empty()) else { return };
        let ends: Vec<DVec3> = nodes.list.iter().map(|n| n.mouth.end).collect();
        let centre = ends.iter().sum::<DVec3>() / ends.len() as f64;
        let reach = nodes.list.iter().flat_map(|n| [true, false].map(|r| (n.corner(r) - centre.truncate()).length() + n.mouth.reach[usize::from(!r)])).fold(3.0, f64::max);
        self.touch_around(&[centre.truncate()], reach + 9.0);
        if let Some(doc) = self.doc.as_mut() {
            conform_disc(doc, centre, reach, &ends);
        }
    }

    /// The same for a junction made of roads run together: the line of the road inside it goes
    /// after the road's end, and it is made again of its lines.
    fn merged_node(&mut self, assets: &mut Assets, nodes: &Nodes, n: &Node, grip: Grip, to: DVec2) -> Result<(), String> {
        let (Some(content), Some(Sel::Object(k, id))) = (self.content_dir.clone(), self.selected) else { return Err(no_road()) };
        let doc = self.doc.as_ref().ok_or_else(no_road)?;
        let o = doc.object(k, id).cloned().ok_or_else(no_road)?;
        let (abs, _) = plate_helpers(&content, assets, &o.file).ok_or_else(no_road)?;
        let mut lines = merged::read(&omsi_cfg::resolve_path(&content, &o.file), doc.object_world(k, &o, abs), o.rot[0]);
        let end = n.mouth.end.truncate();
        let (l, e) = line_at(&lines, end).ok_or_else(no_road)?;
        let free = merged::free_run(assets, &lines, l, e).unwrap_or(0.0);
        // (looked at from its other end, so that the end in hand is the last)
        let flip = |v: &mut Vec<Seg>| if e == 0 { *v = v.iter().rev().map(roads::reverse).collect() };
        let half = n.mouth.wide[0].max(n.mouth.wide[1]);
        let road = match grip {
            Grip::Road | Grip::Turn => {
                let deg = if grip == Grip::Turn { n.turn_to(to) } else { 0.0 };
                let to = if grip == Grip::Turn { end } else { to };
                let by = to - end;
                let inward = (-by.dot(roads::dir(n.mouth.out))).max(0.0);
                let side = by.dot(roads::right(n.mouth.out)).abs();
                let room = free - inward - 1.0;
                if room < 3.0 {
                    return Err(no_room());
                }
                // (the last metres of the line are bent over to the new end)
                let back = inward + (side * 3.0 + 4.0 + deg.to_radians().abs() * (half + 1.0) * 2.0).min(room);
                flip(&mut lines[l].segs);
                lines[l].segs = bent(&lines[l].segs, back, to, roads::norm_deg(n.mouth.out + deg), half).ok_or_else(no_room)?;
                flip(&mut lines[l].segs);
                self.move_road(n, to, deg)?
            }
            Grip::Corner(right) => {
                let (road, by, _) = self.cut_for(assets, n, right, to)?;
                // (the piece of road taken away is the junction's now)
                let m = corners::mouth(self.doc.as_ref().ok_or_else(no_road)?, assets, &road).ok_or_else(no_road)?;
                if (m.end.truncate() - end).length() > 0.05 {
                    flip(&mut lines[l].segs);
                    let more = roads::biarc(end, n.mouth.out, m.end.truncate(), m.out).unwrap_or_else(|| vec![Seg { start: end, heading: n.mouth.out, length: (m.end.truncate() - end).length(), radius: 0.0 }]);
                    lines[l].segs.extend(more);
                    flip(&mut lines[l].segs);
                }
                lines[l].pulls[e] = by;
                road
            }
        };
        lines[l].arms[e] = Some(road);
        let at = self.lay_merged(assets, &content, (k, nodes.id), &mut lines, Some((l, e)))?;
        self.select(Some(at));
        self.level_under(assets);
        Ok(())
    }

    /// The junction taken away and made again of these lines, each open end on the road that
    /// ends there (`fixed`: the one end that has its road). Inside an open history step.
    fn lay_merged(&mut self, assets: &mut Assets, content: &std::path::Path, old: (TileKey, i64), lines: &mut [merged::Line], fixed: Option<(usize, usize)>) -> Result<Sel, String> {
        let asphalt = self.asphalt.clone();
        let doc = self.doc.as_mut().ok_or_else(no_road)?;
        for (i, line) in lines.iter_mut().enumerate() {
            let ends = [line.segs[0].start, line.segs[line.segs.len() - 1].end()];
            for x in 0..2 {
                if line.open[x] && Some((i, x)) != fixed {
                    let (key, id, at_end) = selection::free_end_at(doc, ends[x]).ok_or_else(no_road)?;
                    line.arms[x] = Some(crate::junction::Arm { key, id, at_end });
                }
            }
        }
        // (a road put on a bridge since, or taken off it: its line through the junction as well)
        for line in lines.iter_mut() {
            let files: Vec<String> = line.arms.iter().flatten().filter_map(|a| doc.spline(a.key, a.id)).map(|s| s.file.clone()).collect();
            let deck = |f: &str| crate::bridge::info(content, f).map(|i| i.style);
            if let Some(f) = files.first() && files.iter().all(|g| deck(g) == deck(f)) && deck(f) != deck(&line.file) {
                line.file = f.clone();
            }
        }
        let new = merged::make(doc, assets, content, asphalt.as_deref(), lines).map_err(|e| {
            log::warn!("junction: {e}");
            no_road()
        })?;
        doc.delete_object(old.0, old.1);
        doc.tiles.iter().find(|(_, t)| t.tile.objects.iter().any(|o| o.id == new)).map(|(k, _)| Sel::Object(*k, new)).ok_or_else(no_road)
    }

    /// A merged junction moved or turned with its roads made again as it is, its corners where
    /// they were put; false when a road of it is no longer there.
    pub(super) fn merged_again(&mut self, assets: &mut Assets, k: TileKey, id: i64) -> bool {
        let (Some(content), Some(doc)) = (self.content_dir.clone(), self.doc.as_ref()) else { return false };
        let Some(o) = doc.object(k, id) else { return false };
        let Some((abs, _)) = plate_helpers(&content, assets, &o.file) else { return false };
        let mut lines = merged::read(&omsi_cfg::resolve_path(&content, &o.file), doc.object_world(k, o, abs), o.rot[0]);
        if let Some(leg) = self.medians.asked_chamfer.get(&id) {
            lines.iter_mut().for_each(|l| l.chamfer = *leg);
        }
        for (i, on) in self.medians.asked.get(&id).into_iter().flatten() {
            if let Some(l) = lines.get_mut(*i) {
                l.median = *on;
            }
        }
        let selected = self.selection().contains(&Sel::Object(k, id));
        // (a road that could not follow stands a little way off: its line goes to it)
        let mut held: Vec<(i64, bool)> = lines.iter().flat_map(|l| [(l.open[0], l.segs[0].start), (l.open[1], l.segs[l.segs.len() - 1].end())]).filter(|e| e.0).filter_map(|e| selection::free_end_at(doc, e.1)).map(|e| (e.1, e.2)).collect();
        for i in 0..lines.len() {
            for e in 0..2 {
                let p = if e == 0 { lines[i].segs[0].start } else { lines[i].segs[lines[i].segs.len() - 1].end() };
                if !lines[i].open[e] || selection::free_end_at(doc, p).is_some() {
                    continue;
                }
                let Some(end) = selection::free_end_within(doc, p, 8.0).filter(|e| !held.contains(&(e.1, e.2))) else { continue };
                let Some(m) = corners::mouth(doc, assets, &crate::junction::Arm { key: end.0, id: end.1, at_end: end.2 }) else { continue };
                let off = m.end.truncate() - p;
                let room = merged::free_run(assets, &lines, i, e).unwrap_or(0.0) - 1.0;
                let back = (off.length() * 3.0 + 4.0).min(room);
                if back < 3.0 {
                    continue;
                }
                let turned = |v: &[Seg]| if e == 0 { v.iter().rev().map(roads::reverse).collect::<Vec<_>>() } else { v.to_vec() };
                if let Some(v) = bent(&turned(&lines[i].segs), back, m.end.truncate(), m.out, 0.0) {
                    lines[i].segs = turned(&v);
                    held.push((end.1, end.2));
                }
            }
        }
        match self.lay_merged(assets, &content, (k, id), &mut lines, None) {
            Ok(new) => {
                if selected {
                    let v = self.selection().into_iter().map(|s| if s == Sel::Object(k, id) { new } else { s }).collect();
                    self.set_selection(v);
                }
                true
            }
            Err(_) => false,
        }
    }
}

/// The line that has an open end at `p`, and which of its ends.
fn line_at(lines: &[merged::Line], p: DVec2) -> Option<(usize, usize)> {
    lines
        .iter()
        .enumerate()
        .flat_map(|(i, l)| [(i, 0, l.segs[0].start), (i, 1, l.segs[l.segs.len() - 1].end())])
        .filter(|(i, e, q)| lines[*i].open[*e] && (*q - p).length() < 0.6)
        .min_by(|a, b| (a.2 - p).length().total_cmp(&(b.2 - p).length()))
        .map(|(i, e, _)| (i, e))
}

/// A line's last `back` metres bent over to end at `to`, heading `out`. None: too tight for a
/// road that reaches `half` to a side.
fn bent(segs: &[Seg], back: f64, to: DVec2, out: f64, half: f64) -> Option<Vec<Seg>> {
    let mut left = roads::total_length(segs) - back;
    let mut kept: Vec<Seg> = Vec::new();
    for s in segs {
        let t = left.min(s.length);
        if t > 0.02 {
            kept.push(s.piece(0.0, t));
        }
        left -= s.length;
    }
    let (p, h) = kept.last().map(|s| (s.end(), s.end_heading())).unwrap_or((segs[0].start, segs[0].heading));
    let bend = roads::biarc(p, roads::norm_deg(h), to, out).or_else(|| roads::straight(p, to).map(|s| vec![s]))?;
    if bend.iter().any(|s| s.radius != 0.0 && s.radius.abs() < half + 1.0) {
        return None;
    }
    kept.extend(bend);
    Some(kept)
}
