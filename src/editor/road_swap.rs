//! A road replaced by another with a click: the whole of it, from junction to junction, on
//! through them, or only the stretch under the cursor. It keeps its line, its heights, its
//! bridges and the way a one-way street goes; what stands on its footways moves with the kerb,
//! its traffic rules go to the lanes that take the old ones' places, and its junctions are made
//! again as wide.

use super::lane_buttons::{Piece, Span, Work};
use super::*;
use crate::lane_count::{self, Flow, Moved};

/// How much of a road a click replaces.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Reach {
    /// From junction to junction.
    #[default]
    Block,
    /// And on through the junctions, as long as the road ahead is of the same type.
    Avenue,
    /// The stretch under the cursor alone, the road widening into it.
    Stretch,
}

/// How long a road takes to come to the width of a stretch replaced by itself (m).
const TAPER: f64 = 24.0;

impl Reach {
    fn span(self) -> Span {
        match self {
            Reach::Block => Span::Road,
            Reach::Avenue => Span::Through,
            Reach::Stretch => Span::Selected(TAPER),
        }
    }
}

#[derive(Default)]
pub struct Tool {
    pub reach: Reach,
    /// The tool to go back to.
    back: Option<super::Tool>,
    /// The road a click would replace.
    pub(super) seen: Option<Seen>,
    /// The kerbs and the outer edges of the road types looked at (m across, from left to right).
    edges: std::collections::HashMap<String, Edges>,
}

pub(super) struct Seen {
    pub pieces: Vec<(TileKey, i64)>,
    /// What the road was looked up for.
    of: (u64, Reach, String),
    note: String,
}

#[derive(Debug, Clone, Copy)]
struct Edges {
    kerbs: [f64; 2],
    outer: [f64; 2],
}

impl Edges {
    fn wide(&self) -> f64 {
        self.kerbs[1] - self.kerbs[0]
    }
}

/// A type roads are given: its file, its lanes, and the way its cars go.
pub(super) struct Target {
    base: String,
    lanes: Vec<(i32, i32, f64)>,
    flow: Option<Flow>,
}

/// What moves across a road from one type to another: what stands behind each kerb, with the
/// kerb; and how much farther the road reaches (from where nothing stands on it), for the
/// streets that come out on that side.
fn moved(from: Edges, to: Edges) -> Vec<(f64, Moved)> {
    let mut out = Vec::new();
    for (sign, i) in [(1.0, 1), (-1.0, 0)] {
        let by = (to.kerbs[i] - from.kerbs[i]) * sign;
        if by.abs() > 1e-3 {
            out.push((sign, Moved { by, from: from.kerbs[i] * sign - 0.4, gone: None }));
        }
        let far = (to.outer[i] - from.outer[i]) * sign;
        if far > by.max(0.0) + 1e-3 {
            out.push((sign, Moved { by: far, from: 1e6, gone: None }));
        }
    }
    out
}

/// The rules of a road's lanes as the lanes of the type it becomes have them: each new lane those
/// of the old one of its kind and way nearest to it. `own`: old lanes whose rules are the type's
/// own (a corridor's bus lanes) and stay behind.
fn rules_for(rules: &[omsi_map::MapRule], old: &[(i32, i32, f64)], new: &[(i32, i32, f64)], own: &[usize]) -> Vec<omsi_map::MapRule> {
    let mut out = Vec::new();
    for (n, lane) in new.iter().enumerate() {
        let near = |way: bool| {
            old.iter().enumerate().filter(|(i, o)| !own.contains(i) && o.0 == lane.0 && (!way || o.1 == lane.1)).min_by(|a, b| (a.1.2 - lane.2).abs().total_cmp(&(b.1.2 - lane.2).abs())).map(|o| o.0)
        };
        let Some(from) = near(true).or_else(|| near(false)) else { continue };
        out.extend(rules.iter().filter(|r| r.path_index == from as i32).map(|r| omsi_map::MapRule { path_index: n as i32, ..r.clone() }));
    }
    out
}

fn lanes_of(m: &crate::assets::SplineModel) -> Vec<(i32, i32, f64)> {
    m.def.paths.iter().map(|p| (p.kind, p.direction, (p.start[0] as f64 + p.end[0] as f64) / 2.0)).collect()
}

/// A road that others are put in place of: with lanes, and not a track nor an AI path.
fn is_road(m: &crate::assets::SplineModel) -> bool {
    m.joinable() && !m.is_track() && !m.is_ai_path()
}

impl Editor {
    /// Whether the Roads tool replaces roads.
    pub fn swapping(&self) -> bool {
        self.tool == super::Tool::Roads && self.drawing_mode() == RoadMode::Replace
    }

    /// The replacing of roads on or off, from anywhere.
    pub fn toggle_swapping(&mut self) {
        if self.swapping() {
            self.set_road_mode(RoadMode::Auto);
            if let Some(t) = self.swap.back.take() {
                self.set_tool(t);
            }
        } else {
            self.swap.back = Some(self.tool).filter(|t| *t != super::Tool::Roads);
            self.set_tool(super::Tool::Roads);
            self.select(None);
            self.set_road_mode(RoadMode::Replace);
        }
        self.swap.seen = None;
        self.replan = true;
    }

    /// A road type's kerbs and outer edges, read once.
    fn edges_of(&mut self, assets: &mut Assets, rel: &str) -> Option<Edges> {
        let key = rel.to_lowercase();
        if let Some(e) = self.swap.edges.get(&key) {
            return Some(*e);
        }
        let m = assets.spline(rel)?;
        let (lo, hi) = crate::pocket::extent(&m).unwrap_or((-m.half_width, m.half_width));
        let outer = [lo as f64, hi as f64];
        let text = std::fs::read(assets.roots().resolve(rel)).ok().map(|b| crate::sli::Sli::from_bytes(&b).to_text());
        let kerbs = text.and_then(|t| crate::bay::roadway(&t)).map(|r| [r.0 as f64, r.1 as f64]).unwrap_or(outer);
        let e = Edges { kerbs, outer };
        self.swap.edges.insert(key, e);
        Some(e)
    }

    /// The road under the cursor that a click would replace, and what it says of it.
    pub(super) fn plan_swap(&mut self, assets: &mut Assets) {
        let reach = if self.shift_held { Reach::Avenue } else { self.swap.reach };
        let under = self.doc.as_ref().zip(self.cursor).and_then(|(doc, c)| crate::switches::spline_at(doc, c.truncate(), 8.0)).map(|s| (s.0, s.1));
        let Some((k, id)) = under else { return self.swap.seen = None };
        let of = (self.history.count(), reach, self.road_type.clone().unwrap_or_default());
        if self.swap.seen.as_ref().is_some_and(|s| s.of == of && s.pieces.iter().any(|p| p.1 == id) && (reach != Reach::Stretch || s.pieces[0].1 == id)) {
            return;
        }
        self.swap.seen = None;
        let Some(s) = self.doc.as_ref().and_then(|d| d.spline(k, id)) else { return };
        let file = s.file.clone();
        if !assets.spline(&file).is_some_and(|m| is_road(&m)) {
            return;
        }
        let pieces: Vec<(TileKey, i64)> = self.pieces_of(assets, &[(k, id)], reach.span()).iter().map(|p| (p.key, p.id)).collect();
        let long: f64 = pieces.iter().filter_map(|p| self.doc.as_ref()?.spline(p.0, p.1)).map(|s| s.length).sum();
        let was = self.edges_of(assets, &file).map(|e| e.wide());
        let will = self.road_type.clone().and_then(|r| self.edges_of(assets, &r)).map(|e| e.wide());
        let note = match (was, will) {
            (Some(a), Some(b)) if (a - b).abs() > 0.05 => format!("{} {a:.1} m → {b:.1} m · {long:.0} m", tr("Roadway", "Roadway")),
            _ => format!("{long:.0} m"),
        };
        self.swap.seen = Some(Seen { pieces, of, note });
    }

    /// What the road under the cursor is and would be, for the status bar.
    pub fn swap_note(&self) -> Option<&str> {
        self.swap.seen.as_ref().filter(|_| self.swapping() && self.cursor_in_view).map(|s| s.note.as_str())
    }

    /// A click with the replacing on: the road under the cursor becomes one of the type chosen.
    /// With Ctrl, or with none chosen yet, its type is the one chosen from then on.
    pub(super) fn swap_click(&mut self, assets: &mut Assets) {
        self.plan_swap(assets);
        let Some(seen) = self.swap.seen.as_ref() else {
            return self.toast(tr("Click on a road", "Click on a road"));
        };
        let (first, reach) = (seen.pieces[0], seen.of.1);
        let file = self.doc.as_ref().and_then(|d| d.spline(first.0, first.1)).map(|s| s.file.clone()).unwrap_or_default();
        let Some(rel) = self.road_type.clone().filter(|_| !self.ctrl_held) else {
            // (off a bridge: the road without its deck)
            let plain = if crate::bridge::info(&assets.roots().content, &file).is_some() { crate::bridge::made(&assets.roots(), &file, None).unwrap_or(file) } else { file };
            self.took(plain, true);
            self.toast(tr("This is the new road now: click the ones it goes in place of", "This is the new road now: click the ones it goes in place of"));
            self.replan = true;
            return;
        };
        let picked = [first];
        if self.swap_roads(assets, &picked, &rel, reach.span()) {
            self.select(None);
        }
        self.swap.seen = None;
        self.replan = true;
    }

    /// The selected roads replaced, and no more than what is selected. What is no road (a fence, a
    /// track), or becomes none, only gets the other type.
    pub fn swap_selected(&mut self, assets: &mut Assets, rel: &str) {
        let picked: Vec<(TileKey, i64)> = self.selection().into_iter().filter_map(|s| if let Sel::Spline(k, id) = s { Some((k, id)) } else { None }).collect();
        let files: Vec<String> = picked.iter().filter_map(|(k, id)| self.doc.as_ref()?.spline(*k, *id).map(|s| s.file.clone())).collect();
        let roads = assets.spline_wait(rel, 5000).is_some_and(|m| is_road(&m)) && files.iter().all(|f| assets.spline(f).is_some_and(|m| is_road(&m)));
        if roads && !picked.is_empty() {
            self.swap_roads(assets, &picked, rel, Span::Selected(TAPER));
        } else {
            self.retype_splines(rel);
        }
    }

    /// The roads picked (as much of each as `span` says) given the type `rel`. Whether any was.
    pub(super) fn swap_roads(&mut self, assets: &mut Assets, picked: &[(TileKey, i64)], rel: &str, span: Span) -> bool {
        let roots = assets.roots();
        let new = match self.target(assets, &roots, rel) {
            Ok(t) => t,
            Err(e) => { self.error(e); return false }
        };
        self.swap_with(assets, picked, span, tr("Road replaced", "Road replaced"), Some(new), &|_, _| unreachable!())
    }

    /// A type to put roads in place of others with; or why it is none.
    fn target(&self, assets: &mut Assets, roots: &crate::install::Roots, rel: &str) -> Result<Target, String> {
        if ["_bay_", "_station_"].iter().any(|x| rel.to_lowercase().starts_with("splines\\openmapper\\") && rel.to_lowercase().contains(x)) {
            return Err(tr("That is a piece made for one place (a bus bay, a station): choose a whole road", "That is a piece made for one place (a bus bay, a station): choose a whole road").into());
        }
        // (a type taken from a bridge: the road without its deck; those over the ground get theirs)
        let base = if crate::bridge::info(&roots.content, rel).is_some() { crate::bridge::made(roots, rel, None).unwrap_or_else(|_| rel.to_string()) } else { rel.to_string() };
        let Some(new) = assets.spline_wait(&base, 5000).filter(|m| is_road(m)) else {
            return Err(tr("Pick a road type in the catalogue first", "Сначала выберите тип дороги в каталоге").into());
        };
        Ok(Target { base, lanes: lanes_of(&new), flow: Flow::of(new.def.paths.iter().filter(|p| p.kind == 0).map(|p| p.direction).collect::<Vec<_>>().iter()) })
    }

    /// The roads picked given the type `one`; or, where there is none, each the one `each` makes
    /// of its own (its file without a bridge's deck, and whether cars drive on its left half).
    #[allow(clippy::type_complexity)]
    pub(super) fn swap_with(&mut self, assets: &mut Assets, picked: &[(TileKey, i64)], span: Span, what: &'static str, one: Option<Target>, each: &dyn Fn(&str, bool) -> anyhow::Result<String>) -> bool {
        let roots = assets.roots();
        let mut made_of: std::collections::HashMap<(String, bool), Result<Target, String>> = Default::default();
        let made = roots.content.join("Splines").join("openMapper");
        let count = || std::fs::read_dir(&made).map(|d| d.count()).unwrap_or(0);
        let types_before = count();
        let mut done: std::collections::HashSet<i64> = Default::default();
        let mut todo: Vec<(TileKey, i64, bool, String, String)> = Vec::new();
        let mut types: Vec<(String, String)> = one.iter().map(|t| (t.base.to_lowercase(), t.base.clone())).collect();
        let mut rules: std::collections::HashMap<i64, Vec<omsi_map::MapRule>> = Default::default();
        let mut why: Option<String> = None;
        let mut same = false;
        for road in picked {
            if done.contains(&road.1) {
                continue;
            }
            let pieces: Vec<Piece> = self.pieces_of(assets, &[*road], span);
            // (a one-way street in place of another goes the way that one went)
            let now = self.flow_of(assets, &pieces);
            let new_flow = one.as_ref().and_then(|t| t.flow);
            let way = match (new_flow, now) {
                (Some(Flow::Both) | None, _) => None,
                (Some(_), Some(n)) if n != Flow::Both => Some(n),
                (f, _) => f,
            };
            // (each kind of road there, and what is made of it)
            if one.is_none() {
                let Some(doc) = self.doc.as_ref() else { return false };
                let left = doc.global.left_hand_traffic;
                let kinds: std::collections::HashSet<(String, bool)> = pieces.iter().filter_map(|p| doc.spline(p.key, p.id)).map(|s| (s.file.clone(), left != s.mirror)).collect();
                for (file, left) in kinds {
                    let key = (file.to_lowercase(), left);
                    if made_of.contains_key(&key) || !assets.spline(&file).is_some_and(|m| is_road(&m)) { continue }
                    let plain = if crate::bridge::info(&roots.content, &file).is_some() { crate::bridge::made(&roots, &file, None).unwrap_or(file) } else { file };
                    let t = each(&plain, left).map_err(|e| e.to_string()).and_then(|rel| self.target(assets, &roots, &rel));
                    made_of.insert(key, t);
                }
            }
            let Some(doc) = self.doc.as_ref() else { return false };
            let left = doc.global.left_hand_traffic;
            for p in &pieces {
                if !done.insert(p.id) {
                    continue;
                }
                let Some(s) = doc.spline(p.key, p.id) else { continue };
                let low = s.file.to_lowercase();
                let own = low.starts_with("splines\\openmapper\\");
                if crate::busway::made(&roots, &s.file).is_some_and(|m| m.part != crate::busway::Part::Whole) {
                    self.error(tr("Take the stations off this road first", "Сначала уберите станции с этой дороги"));
                    return false;
                }
                if own && low.contains("_bay_") {
                    why = Some(tr("The road's bus bay stays as it was: delete it and make it again on the new road", "The road's bus bay stays as it was: delete it and make it again on the new road").into());
                    continue;
                }
                let Some(old) = assets.spline(&s.file).filter(|m| is_road(m)) else { continue };
                let new = match &one {
                    Some(t) => t,
                    None => match made_of.get(&(low.clone(), left != s.mirror)) {
                        Some(Ok(t)) => t,
                        Some(Err(e)) => { why = Some(e.clone()); continue }
                        None => continue,
                    },
                };
                let mut to = new.base.clone();
                if let Some(w) = way {
                    let w = if p.flip != s.mirror { w.turned() } else { w };
                    if Some(w) != new_flow {
                        match lane_count::flowed(&roots, &to, w, left != s.mirror) {
                            Ok(r) => to = r,
                            Err(e) => why = Some(e.to_string()),
                        }
                    }
                }
                if let Some(i) = crate::bridge::info(&roots.content, &s.file) {
                    match crate::bridge::made(&roots, &to, Some(i.style)) {
                        Ok(r) => to = r,
                        Err(e) => why = Some(e.to_string()),
                    }
                }
                if to.eq_ignore_ascii_case(&s.file) {
                    same = true;
                    continue;
                }
                // (the looks its junctions have are the new road's, whatever is under it)
                let t = (if one.is_some() { new.base.to_lowercase() } else { low.clone() }, to.clone());
                if !types.contains(&t) {
                    types.push(t);
                }
                rules.insert(p.id, rules_for(&s.rules, &lanes_of(&old), &new.lanes, &crate::busway::bus_lanes(&s.file)));
                todo.push((p.key, p.id, s.mirror, s.file.clone(), to));
            }
        }
        if todo.is_empty() {
            match why {
                Some(e) => self.error(e),
                None if same => self.toast(tr("That road is of this type already", "That road is of this type already")),
                None => self.error(tr("Select a road first", "Сначала выделите дорогу")),
            }
            return false;
        }
        for (_, _, _, _, to) in &todo {
            assets.spline_wait(to, 5000);
        }
        let mut long = 0.0;
        let work: Vec<Work> = todo.into_iter().map(|(k, id, mirror, from, to)| {
            long += self.doc.as_ref().and_then(|d| d.spline(k, id)).map(|s| s.length).unwrap_or(0.0);
            let across = self.edges_of(assets, &from).zip(self.edges_of(assets, &to)).map(|(a, b)| moved(a, b)).unwrap_or_default();
            (k, id, mirror, to, across)
        }).collect();
        let (told, step) = (why.is_some(), self.history.count());
        self.retype_roads(assets, &roots, what, types, work, span, why, &rules);
        // (a type made for it, one on a bridge or turned the other way, goes into the catalogue)
        self.new_types |= count() != types_before;
        if self.history.count() == step {
            return false;
        }
        if !told {
            self.toast(format!("{what} · {long:.0} m"));
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rules_go_to_the_lanes_in_the_old_ones_places() {
        // (a street of a lane each way, footways beside them; an avenue of two)
        let street = [(0, 1, -2.0), (0, 0, 2.0), (1, 2, -5.0), (1, 2, 5.0)];
        let avenue = [(1, 2, -8.0), (0, 1, -5.0), (0, 1, -2.0), (0, 0, 2.0), (0, 0, 5.0), (1, 2, 8.0)];
        let r = |n: i32| omsi_map::MapRule { path_index: n, ..Default::default() };
        let at = |v: Vec<omsi_map::MapRule>| v.iter().map(|r| r.path_index).collect::<Vec<_>>();
        assert_eq!(at(rules_for(&[r(1)], &street, &avenue, &[])), [3, 4]);
        assert_eq!(at(rules_for(&[r(0), r(2)], &street, &avenue, &[])), [0, 1, 2]);
        assert_eq!(at(rules_for(&[r(4)], &avenue, &street, &[])), Vec::<i32>::new(), "the lane beside the middle was free");
        assert_eq!(at(rules_for(&[r(0), r(1), r(2), r(3)], &street, &street, &[])), [0, 1, 2, 3]);
        assert_eq!(at(rules_for(&[r(1)], &street, &avenue, &[1])), Vec::<i32>::new(), "a corridor keeps its own");
    }

    #[test]
    fn what_stands_behind_the_kerb_goes_with_it() {
        let e = |k: f64, o: f64| Edges { kerbs: [-k, k], outer: [-o, o] };
        assert_eq!(moved(e(4.0, 6.0), e(7.0, 9.0)), vec![(1.0, Moved { by: 3.0, from: 3.6, gone: None }), (-1.0, Moved { by: 3.0, from: 3.6, gone: None })]);
        assert!(moved(e(4.0, 6.0), e(4.0, 6.0)).is_empty());
        // (only its footways wider: nothing on them moves, the streets beside are cut back)
        assert_eq!(moved(e(4.0, 6.0), e(4.0, 8.0)).iter().map(|m| (m.1.by, m.1.from > 1e5)).collect::<Vec<_>>(), [(2.0, true), (2.0, true)]);
    }
}
