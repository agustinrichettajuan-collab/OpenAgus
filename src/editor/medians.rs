//! Medians that run on through junctions (see `crate::junction::median`): which roads of a
//! junction could have theirs run on, turning it on and off, and keeping it when a junction is
//! taken apart and made again.

use super::*;
use crate::junction::median::{self, MedianRoad};
use crate::junction::merged;
use crate::signal_kit::Look;

/// What new junctions are made with: what is known of medians, and the look of their lights.
#[derive(Debug, Clone, Default)]
pub struct Medians {
    /// New junctions leave the median of the road through them whole.
    pub keep: bool,
    /// Where one ran on through junctions just taken apart (kept until the next tick).
    pub(super) were: Vec<(DVec2, f64)>,
    /// Street corners cut off, and how far (m; 0: rounded).
    pub chamfer: f64,
    pub(super) chamfers: Vec<(DVec2, f64)>,
    pub(super) asked_chamfer: std::collections::HashMap<i64, f64>,
    /// How the lights of junctions given them look: as those last set.
    pub look: Look,
    /// How those of junctions just taken apart looked, and where (kept until the next tick).
    pub(super) looks: Vec<(DVec2, Look)>,
    /// Those of joint junctions about to be made again: the road's place, on or off.
    pub(super) asked: std::collections::HashMap<i64, Vec<(usize, bool)>>,
    /// The roads of the junction selected, for its properties (with the file they were read for).
    pub view: Option<(i64, String, Vec<MedianRoad>)>,
}

/// A road's middle inside a joint junction, about where its median lies.
fn middle(l: &merged::Line) -> Vec<DVec2> {
    let mut v: Vec<DVec2> = l.segs.first().map(|s| s.start).into_iter().collect();
    for s in &l.segs {
        let n = (s.length / 3.0).ceil().max(1.0) as usize;
        v.extend((1..=n).map(|i| s.point(s.length * i as f64 / n as f64)));
    }
    v
}

impl Medians {
    /// How far its corners are cut off, of a junction made here.
    pub(super) fn chamfer_at(&self, at: DVec2) -> f64 {
        self.chamfers.iter().filter(|l| (l.0 - at).length() < 25.0).min_by(|a, b| (a.0 - at).length().total_cmp(&(b.0 - at).length())).map_or(self.chamfer, |l| l.1)
    }

    /// The look of the lights of a junction made here.
    pub(super) fn look_at(&self, at: DVec2) -> Look {
        self.looks.iter().filter(|l| (l.0 - at).length() < 15.0).min_by(|a, b| (a.0 - at).length().total_cmp(&(b.0 - at).length())).map_or(&self.look, |l| &l.1).clone()
    }

    /// The roads of a joint junction about to be made: whose medians run on.
    pub(super) fn set(&self, assets: &mut Assets, lines: &mut [merged::Line]) {
        if let Some(p) = lines.first().map(middle).and_then(|m| m.get(m.len() / 2).copied()) {
            let leg = self.chamfer_at(p);
            lines.iter_mut().for_each(|l| l.chamfer = leg);
        }
        let has: Vec<usize> = (0..lines.len()).filter(|i| lines[*i].open == [true; 2] && assets.spline(&lines[*i].file).is_some_and(|m| median::has(&m))).collect();
        for &i in &has {
            lines[i].median = median::was_there(&middle(&lines[i]), &self.were);
        }
        if self.keep && has.len() == 1 {
            lines[has[0]].median = true;
        }
    }
}

impl Editor {
    /// The roads through one of openMapper's junctions that have a median.
    pub fn median_roads(&self, assets: &mut Assets, k: TileKey, id: i64) -> Vec<MedianRoad> {
        let (Some(doc), Some(content)) = (self.doc.as_ref(), self.content_dir.as_deref()) else { return Vec::new() };
        let Some(o) = doc.object(k, id).filter(|o| is_own_junction(&o.file)) else { return Vec::new() };
        let path = omsi_cfg::resolve_path(content, &o.file);
        let Some((abs, helpers)) = plate_helpers(content, assets, &o.file) else { return Vec::new() };
        let lines = merged::read(&path, doc.object_world(k, o, abs), o.rot[0]);
        if !lines.is_empty() {
            return lines
                .iter()
                .enumerate()
                .filter(|(_, l)| l.open == [true; 2] && assets.spline(&l.file).is_some_and(|m| median::has(&m)))
                .map(|(i, l)| {
                    let (a, b) = (l.segs[0], l.segs[l.segs.len() - 1]);
                    MedianRoad { outs: (roads::norm_deg(a.heading + 180.0), roads::norm_deg(b.end_heading())), ends: (a.start, b.end()), file: l.file.clone(), whole: true, line: Some(i), on: l.median }
                })
                .collect();
        }
        let opts = crate::junction::Options::read(&path);
        if opts.fork || opts.mid_crossing {
            return Vec::new();
        }
        let mut arms: Vec<crate::junction::Arm> = Vec::new();
        for a in selection::arms_of(doc, &selection::helper_points(doc, k, id, abs, &helpers)) {
            if let Some((key, sid, at_end)) = selection::free_end_at(doc, a.pos.truncate()) {
                if !arms.iter().any(|x| x.id == sid && x.at_end == at_end) {
                    arms.push(crate::junction::Arm { key, id: sid, at_end });
                }
            }
        }
        if arms.len() < 3 {
            return Vec::new();
        }
        median::roads_with_median(doc, assets, &arms, opts.median.map(|h| roads::norm_deg(h + o.rot[0])))
    }

    /// The median of a road run on through the junction, or cut there: it is made again (one
    /// undo step, at the next tick).
    pub fn set_median(&mut self, k: TileKey, id: i64, road: &MedianRoad, on: bool) {
        if !road.whole {
            self.error(median::one_sided());
            return;
        }
        if let Some(line) = road.line {
            let Some(doc) = self.doc.as_ref() else { return };
            let mut ask = vec![(line, on)];
            // (two medians cannot cross: the other one gives way)
            if let (true, Some(o), Some(content)) = (on, doc.object(k, id), self.content_dir.as_deref()) {
                let lines = merged::read(&omsi_cfg::resolve_path(content, &o.file), doc.object_world(k, o, true), o.rot[0]);
                let run = |l: &merged::Line| middle(l).into_iter().map(|p| (p, 0.0)).collect::<Vec<_>>();
                if let Some(me) = lines.get(line).map(run) {
                    ask.extend((0..lines.len()).filter(|i| *i != line && lines[*i].median && !crate::junction::crossings(&me, &run(&lines[*i])).is_empty()).map(|i| (i, false)));
                }
            }
            self.history.begin(tr("Edit junction", "Изменение перекрёстка"));
            self.medians.asked.insert(id, ask);
            self.pending_rebuild.push(id);
            return;
        }
        let turned = self.doc.as_ref().and_then(|d| d.object(k, id)).map(|o| o.rot[0]).unwrap_or(0.0);
        let mut opts = self.junction_options_of(k, id);
        opts.median = on.then(|| roads::norm_deg(road.outs.0 - turned));
        if on {
            // (a turning lane or an island on either side is its own end of the median)
            opts.turns.retain(|t| [road.outs.0, road.outs.1].iter().all(|h| roads::signed_deg(t.out - h).abs() >= 25.0));
        }
        self.set_junction_options(id, opts);
    }

    /// How far a junction's street corners are cut off (m; 0: rounded).
    pub fn chamfer_of(&mut self, k: TileKey, id: i64) -> f64 {
        let joint = self.doc.as_ref().and_then(|d| d.object(k, id).map(|o| (o.file.clone(), d.object_world(k, o, true), o.rot[0]))).zip(self.content_dir.as_deref()).map(|((f, at, turn), c)| merged::read(&omsi_cfg::resolve_path(c, &f), at, turn)).unwrap_or_default();
        if joint.is_empty() { self.junction_options_of(k, id).chamfer } else { joint.iter().map(|l| l.chamfer).fold(0.0, f64::max) }
    }

    /// Junctions' street corners cut off (0: rounded again); one undo step, at the next tick.
    /// `all`: every junction of the map. How many change.
    pub fn set_chamfer(&mut self, at: Option<(TileKey, i64)>, leg: f64) -> usize {
        let ids = self.own_plates();
        let which: Vec<(TileKey, i64)> = match at {
            Some(a) => vec![a],
            None => self.doc.iter().flat_map(|d| d.tiles.iter()).flat_map(|(k, t)| t.tile.objects.iter().map(|o| (*k, o.id))).filter(|o| ids.contains(&o.1)).collect(),
        };
        let mut todo = Vec::new();
        for (k, id) in which {
            let mut o = self.junction_options_of(k, id);
            if (self.chamfer_of(k, id) - leg).abs() < 0.05 || o.fork || o.mid_crossing {
                continue;
            }
            o.chamfer = leg;
            todo.push((k, id, o));
        }
        if !todo.is_empty() {
            self.history.begin(tr("Street corners", "Углы улиц"));
        }
        for (_, id, o) in &todo {
            self.junction_options.insert(*id, o.clone());
            self.pending_options.insert(*id, o.clone());
            self.medians.asked_chamfer.insert(*id, leg);
            self.pending_rebuild.push(*id);
        }
        todo.len()
    }

    /// Every junction of the map with lights given this look (one undo step, at the next tick).
    /// How many.
    pub fn looks_to_all(&mut self, look: &Look) -> usize {
        self.medians.look = look.clone();
        let ids = self.own_plates();
        let all: Vec<(TileKey, i64)> = self.doc.iter().flat_map(|d| d.tiles.iter()).flat_map(|(k, t)| t.tile.objects.iter().map(|o| (*k, o.id))).filter(|o| ids.contains(&o.1)).collect();
        let todo: Vec<(i64, crate::junction::Options)> = all.into_iter().map(|(k, id)| (id, self.junction_options_of(k, id))).filter(|(_, o)| o.lights && o.look != *look).collect();
        if !todo.is_empty() {
            self.history.begin(tr("Traffic lights", "Светофоры"));
        }
        for (id, mut o) in todo.iter().cloned() {
            o.look = look.clone();
            self.junction_options.insert(id, o.clone());
            self.pending_options.insert(id, o);
            self.pending_rebuild.push(id);
        }
        todo.len()
    }

    /// The median of the road through this junction turned on or off, where only one could be;
    /// else the junction is selected, for its properties to say which.
    pub fn toggle_median(&mut self, assets: &mut Assets, k: TileKey, id: i64) {
        let roads = self.median_roads(assets, k, id);
        let whole: Vec<&MedianRoad> = roads.iter().filter(|r| r.whole).collect();
        match whole[..] {
            [r] => self.set_median(k, id, r, !r.on),
            [] if roads.is_empty() => self.error(tr("None of the roads through this junction has a median", "Ни у одной из дорог через этот перекрёсток нет разделительной полосы")),
            [] => self.error(median::one_sided()),
            _ => {
                self.select(Some(Sel::Object(k, id)));
                self.toast(tr("Two roads with a median meet here: choose in the junction's properties which one runs on", "Здесь встречаются две дороги с разделительной полосой: выберите в свойствах перекрёстка, какая продолжается"));
            }
        }
    }

    /// What the properties show of the junction selected, read when it changes.
    pub(super) fn medians_tick(&mut self, assets: &mut Assets) {
        self.medians.were.clear();
        self.medians.looks.clear();
        self.medians.chamfers.clear();
        let Some(Sel::Object(k, id)) = self.selected else {
            self.medians.view = None;
            return;
        };
        let Some(file) = self.doc.as_ref().and_then(|d| d.object(k, id)).map(|o| o.file.clone()).filter(|f| is_own_junction(f)) else {
            self.medians.view = None;
            return;
        };
        if self.medians.view.as_ref().is_some_and(|v| v.0 == id && v.1 == file && !v.2.is_empty()) {
            return;
        }
        let roads = self.median_roads(assets, k, id);
        self.medians.view = Some((id, file, roads));
    }

    /// Before a junction is taken apart: where medians run on through it.
    pub(super) fn note_medians(&mut self, assets: &mut Assets, k: TileKey, id: i64) {
        let at = self.doc.as_ref().and_then(|d| d.object(k, id)).map(|o| tile_origin(k) + DVec2::new(o.pos[0], o.pos[1]));
        let opts = self.junction_options_of(k, id);
        let leg = self.chamfer_of(k, id);
        if let Some(at) = at {
            self.medians.chamfers.push((at, leg));
        }
        if let Some(at) = at.filter(|_| opts.lights) {
            self.medians.looks.push((at, opts.look));
        }
        let Some(doc) = self.doc.as_ref() else { return };
        let mut found = Vec::new();
        for r in self.median_roads(assets, k, id).iter().filter(|r| r.on) {
            let line = match (r.line, doc.object(k, id), self.content_dir.as_deref()) {
                (Some(i), Some(o), Some(c)) => merged::read(&omsi_cfg::resolve_path(c, &o.file), doc.object_world(k, o, true), o.rot[0]).get(i).map(middle).unwrap_or_default(),
                _ => vec![r.ends.0, r.ends.1],
            };
            found.extend(median::places(&line));
        }
        self.medians.were.extend(found);
    }
}
