//! Keeping one editor's map and the host's the same: what this editor changed goes to the
//! host one edit at a time; what the others changed comes in and is put in.
//!
//! Edits are made at once on this editor's map and sent after; one is on its way at a time,
//! and what is changed meanwhile goes with the next (with the versions the host gave the one
//! before). When somebody changed one of its parts first the two edits are put together
//! (`merge`): different roads, objects and spots of one tile are both kept. When both changed
//! the same one, the first there keeps it and the other is put back, with a copy kept. The
//! steps undo has take the others' work in, so undoing one takes back only what it did; one
//! that changed what somebody else changed since is forgotten.

use std::collections::{BTreeSet, HashMap};

use openmapper_collab::{Msg, Part, State, Why};

use super::{codec, merge};
use crate::doc::{Document, TileDoc};
use crate::history::{Changed, History};
use crate::mapgroups::MapGroup;

/// What the editor tells the person after a message.
#[derive(Debug, Clone, PartialEq)]
pub enum Note {
    /// An edit of theirs was turned down, and why (`tiles` tiles put back as the host has
    /// them).
    TurnedDown { tiles: usize, why: Why },
    /// Somebody's edit replaced changes of theirs not sent yet.
    Replaced { by: u32, parts: usize },
    /// A guest changed the timetable, the traffic or the descriptions: put back.
    HostOnly,
    /// A part could not be read (an editor of another version?): left as it was.
    Unreadable(Part),
    Recovered(std::path::PathBuf),
    RecoveryFailed(String),
}

/// What a part was where this editor's changes of it started: the host's state of it.
enum Base {
    Tile(Box<Option<TileDoc>>),
    /// `global.cfg` text.
    Global(String),
    Groups(Vec<MapGroup>),
}

/// An edit on its way.
struct Flight {
    seq: u64,
    /// Its parts as they went out.
    parts: Vec<(Part, Option<Base>)>,
    /// Somebody changed the same thing meanwhile: the host turns it down, and it is given up.
    lost: bool,
}

pub struct Sync {
    /// The version of each part as the host last said.
    known: HashMap<Part, u64>,
    /// Changed here, not sent yet.
    dirty: BTreeSet<Part>,
    /// The host's state of the parts changed here (sent or not).
    base: HashMap<Part, Base>,
    /// The edit on its way.
    flight: Option<Flight>,
    seq: u64,
    /// This editor hosts (the timetable, the traffic and the descriptions are its own).
    host: bool,
    /// The IDCodes this editor hands out now, and the next block once it came.
    ids: (i64, i64),
    spare: Option<(i64, i64)>,
    asked: bool,
}

/// The most parts an edit is on that is put back whole.
const ONE_THING: usize = 4;

/// What putting two people's changes of a part together gave.
enum Put {
    /// Nobody touched it meanwhile: it stays as it is here.
    Mine,
    Tile(Box<TileDoc>),
    Global(Box<omsi_map::GlobalCfg>),
    Groups(Vec<MapGroup>),
}

impl Sync {
    pub fn new(states: &[State], ids: (i64, i64), host: bool, doc: &mut Document) -> Sync {
        doc.global.next_id_code = ids.0;
        Document::own_ids(ids);
        Sync { known: states.iter().map(|s| (s.part, s.version)).collect(), dirty: BTreeSet::new(), base: HashMap::new(), flight: None, seq: 0, host, ids, spare: None, asked: false }
    }

    /// Whether everything of this editor's has reached the host.
    pub fn settled(&self) -> bool {
        self.dirty.is_empty() && self.flight.is_none()
    }

    /// What the history says was changed here (`History::take_changed`).
    pub fn edited(&mut self, ch: Changed, doc: &mut Document, history: &mut History) -> Option<Note> {
        self.mark(&ch, doc, history);
        if !self.host && (ch.timetable || ch.traffic || ch.descriptions) {
            // (those are kept by the host alone: a guest's change would never reach it)
            history.undo(doc);
            let back = history.take_changed(doc);
            self.mark(&back, doc, history);
            return Some(Note::HostOnly);
        }
        None
    }

    fn mark(&mut self, ch: &Changed, doc: &Document, history: &mut History) {
        let mut before = history.take_before();
        for k in &ch.tiles {
            let p = Part::Tile(k.0, k.1);
            self.dirty.insert(p);
            if let (false, Some(t)) = (self.base.contains_key(&p), before.tiles.remove(k)) {
                self.base.insert(p, Base::Tile(Box::new(t)));
            }
        }
        if ch.global {
            self.dirty.insert(Part::Global);
            if let (false, Some((g, order))) = (self.base.contains_key(&Part::Global), before.global) {
                self.base.insert(Part::Global, Base::Global(settings_text(doc, g, order)));
            }
        }
        if ch.groups {
            self.dirty.insert(Part::Groups);
            if let (false, Some(g)) = (self.base.contains_key(&Part::Groups), before.groups) {
                self.base.insert(Part::Groups, Base::Groups(g));
            }
        }
    }

    /// The next edit to send, when none is on its way.
    pub fn next_edit(&mut self, doc: &Document) -> Option<Msg> {
        if self.flight.is_some() || self.dirty.is_empty() {
            return None;
        }
        let parts: Vec<Part> = std::mem::take(&mut self.dirty).into_iter().collect();
        let states = parts.iter().map(|&part| State { part, version: 0, data: bytes_of(doc, part) }).collect();
        let base = parts.iter().map(|p| (*p, self.known.get(p).copied().unwrap_or(0))).collect();
        self.seq += 1;
        let as_sent = |p: Part| match p {
            Part::Tile(x, y) => Some(Base::Tile(Box::new(doc.tiles.get(&(x, y)).cloned()))),
            Part::Global => Some(Base::Global(crate::doc::global_text(doc))),
            Part::Groups => Some(Base::Groups(doc.groups.clone())),
            _ => None,
        };
        self.flight = Some(Flight { seq: self.seq, parts: parts.iter().map(|p| (*p, as_sent(*p))).collect(), lost: false });
        Some(Msg::Edit { seq: self.seq, base, states })
    }

    fn flies(&self, p: &Part) -> bool {
        self.flight.as_ref().is_some_and(|f| f.parts.iter().any(|q| q.0 == *p))
    }

    /// A message from the host (the ones about the map; the rest are the window's).
    pub fn received(&mut self, m: Msg, doc: &mut Document, history: &mut History) -> Vec<Note> {
        let mut notes = Vec::new();
        match m {
            Msg::Applied { seq: Some(seq), states, .. } => {
                if let Some(f) = self.flight.take_if(|f| f.seq == seq) {
                    // (what was changed since goes from what was sent)
                    for (p, sent) in f.parts {
                        match sent {
                            Some(b) if self.dirty.contains(&p) => self.base.insert(p, b),
                            _ => self.base.remove(&p),
                        };
                    }
                }
                for s in states {
                    self.known.insert(s.part, s.version);
                }
            }
            Msg::Applied { author, seq: None, states } => {
                // (one the host has not answered yet: it will turn it down, as this came first)
                let sent = states.iter().filter(|s| self.flies(&s.part)).count();
                let replaced = self.take(states, false, doc, history, &mut notes);
                if replaced > 0 {
                    if sent > 0 && let Some(f) = &mut self.flight {
                        f.lost = true;
                    } else {
                        notes.push(Note::Replaced { by: author, parts: replaced });
                    }
                }
            }
            Msg::Rejected { seq, why, states } => {
                let tiles = states.iter().filter(|s| matches!(s.part, Part::Tile(..))).count();
                let f = self.flight.take_if(|f| f.seq == seq);
                if let (Some(f), Why::Stale) = (&f, why) && !f.lost {
                    // (somebody was first: what both did is put together, and sent again)
                    self.dirty.extend(f.parts.iter().map(|p| p.0));
                    if self.take(states, true, doc, history, &mut notes) > 0 {
                        notes.push(Note::TurnedDown { tiles, why });
                    }
                    return notes;
                }
                notes.push(Note::TurnedDown { tiles, why });
                self.dirty.extend(f.iter().flat_map(|f| f.parts.iter().map(|p| p.0)));
                self.put_back(states, doc, history, &mut notes);
            }
            Msg::Ids(a, b) => {
                self.spare = Some((a, b));
                self.asked = false;
            }
            _ => {}
        }
        notes
    }

    /// The host's state of these parts into the map, with what was changed of them here put
    /// together with it; how many of them had to be put back instead (`whole`: all of them
    /// when one has to, if they are few).
    fn take(&mut self, states: Vec<State>, whole: bool, doc: &mut Document, history: &mut History, notes: &mut Vec<Note>) -> usize {
        let (mut plain, mut mixed, mut clash) = (Vec::new(), Vec::new(), Vec::new());
        for s in states {
            if !self.dirty.contains(&s.part) && !self.flies(&s.part) {
                plain.push(s);
                continue;
            }
            match self.mix(&s, doc) {
                Some(m) => mixed.push((s, m)),
                None => clash.push(s),
            }
        }
        // (a small edit is one thing, half of it is no use; of a whole zone laid at once only the
        // tiles where both did the same are)
        if whole && !clash.is_empty() && clash.len() + mixed.len() <= ONE_THING {
            clash.extend(mixed.drain(..).map(|m| m.0));
        }
        let n = clash.len();
        // (the settings first: the tiles' masks are made to fit the ground layers)
        plain.sort_by_key(|s| s.part != Part::Global);
        mixed.sort_by_key(|m| m.0.part != Part::Global);
        self.put_back(clash, doc, history, notes);
        self.put_back(plain, doc, history, notes);
        for (s, m) in mixed {
            let base = match (&s.part, s.data.as_deref()) {
                (Part::Tile(..), Some(b)) => codec::tile_from(b, Vec::new()).map(|t| {
                    // (its numbers as they are here: see `merge::as_here`)
                    let t = if let Put::Tile(m) = &m { merge::as_here(t, m) } else { t };
                    Base::Tile(Box::new(Some(t)))
                }),
                (Part::Global, Some(b)) => Some(Base::Global(String::from_utf8_lossy(b).into_owned())),
                (Part::Groups, Some(b)) => serde_json::from_slice(b).ok().map(Base::Groups),
                _ => None,
            };
            let mut left = true;
            match m {
                Put::Mine => continue,
                Put::Tile(t) => {
                    let Part::Tile(x, y) = s.part else { continue };
                    let was = doc.tiles.insert((x, y), *t);
                    codec::fit_masks(doc, (x, y));
                    let now = doc.tiles.get(&(x, y));
                    history.rebase((x, y), was.as_ref(), now, keep_step);
                    // (all of it was there already: nothing to send)
                    left = now.map(codec::tile_bytes) != s.data;
                }
                Put::Global(g) => {
                    codec::put_global(doc, *g);
                    history.forget(&Changed { global: true, ..Default::default() });
                }
                Put::Groups(g) => {
                    doc.groups = g;
                    history.forget(&Changed { groups: true, ..Default::default() });
                }
            }
            doc.global_dirty = true;
            self.known.insert(s.part, s.version);
            match base {
                Some(b) => self.base.insert(s.part, b),
                None => self.base.remove(&s.part),
            };
            if !left && !self.flies(&s.part) {
                self.dirty.remove(&s.part);
                self.base.remove(&s.part);
            }
        }
        n
    }

    /// This editor's changes of a part and the host's state of it put together. None: both
    /// changed the same thing, or nothing of this editor's would be left.
    fn mix(&self, s: &State, doc: &Document) -> Option<Put> {
        if self.known.get(&s.part).copied().unwrap_or(0) == s.version {
            return Some(Put::Mine);
        }
        let bytes = s.data.as_deref()?;
        match (s.part, self.base.get(&s.part)?) {
            (Part::Tile(x, y), Base::Tile(base)) => {
                let (base, mine) = ((**base).as_ref()?, doc.tiles.get(&(x, y))?);
                let theirs = merge::as_here(codec::tile_from(bytes, Vec::new())?, base);
                let (t, both) = merge::tile(base, mine, &theirs).inspect_err(|c| said(s.part, c)).ok()?;
                // (the same spot and nothing else: the first one there keeps it)
                if both > 0 && codec::tile_bytes(&t) == bytes {
                    return None;
                }
                Some(Put::Tile(Box::new(t)))
            }
            (Part::Global, Base::Global(base)) => {
                let theirs = std::str::from_utf8(bytes).ok()?;
                Some(Put::Global(Box::new(merge::global(base, &crate::doc::global_text(doc), theirs).inspect_err(|c| said(s.part, c)).ok()?)))
            }
            (Part::Groups, Base::Groups(base)) => {
                let theirs: Vec<MapGroup> = serde_json::from_slice(bytes).ok()?;
                Some(Put::Groups(merge::groups(base, &doc.groups, &theirs).ok()?))
            }
            _ => None,
        }
    }

    /// The host's state of these parts into the map as it is; what was changed of them here is
    /// kept beside the map first.
    fn put_back(&mut self, mut states: Vec<State>, doc: &mut Document, history: &mut History, notes: &mut Vec<Note>) {
        if states.is_empty() {
            return;
        }
        let conflicts: Vec<Part> = states.iter().map(|s| s.part).filter(|p| self.dirty.contains(p) || self.flies(p)).collect();
        if !conflicts.is_empty() {
            match super::recovery::keep(doc, &conflicts) {
                Ok(path) => notes.push(Note::Recovered(path)),
                Err(error) => {
                    notes.push(Note::RecoveryFailed(error.to_string()));
                    return;
                }
            }
        }
        // (the global settings first: the tiles' masks are made to fit its ground layers)
        states.sort_by_key(|s| s.part != Part::Global);
        let mut forget = Changed::default();
        for s in states {
            let ok = match s.part {
                Part::Tile(x, y) => {
                    let k = (x, y);
                    let was = doc.tiles.get(&k).filter(|_| history.holds(k)).cloned();
                    let came = s.data.as_deref().map(|b| codec::tile_from(b, doc.tiles.get(&k).map(|t| t.chrono.clone()).unwrap_or_default()));
                    match came {
                        Some(None) => false,
                        came => {
                            match came.flatten() {
                                Some(t) => {
                                    let t = if let Some(w) = &was { merge::as_here(t, w) } else { t };
                                    doc.tiles.insert(k, t);
                                    codec::fit_masks(doc, k);
                                }
                                None => {
                                    doc.tiles.remove(&k);
                                }
                            }
                            doc.global_dirty = true;
                            if history.holds(k) {
                                history.rebase(k, was.as_ref(), doc.tiles.get(&k), keep_step);
                            }
                            true
                        }
                    }
                }
                Part::Global => {
                    forget.global = true;
                    s.data.as_deref().map(|b| codec::apply_global(doc, b)).unwrap_or(false)
                }
                Part::Groups => {
                    forget.groups = true;
                    s.data.as_deref().map(|b| codec::apply_groups(doc, b)).unwrap_or(false)
                }
                // (not passed on in this version)
                Part::Timetable | Part::Traffic | Part::Descriptions => true,
            };
            if !ok {
                notes.push(Note::Unreadable(s.part));
            }
            self.known.insert(s.part, s.version);
            self.dirty.remove(&s.part);
            self.base.remove(&s.part);
        }
        history.forget(&forget);
    }

    /// The block of IDCodes kept going: the next one taken when this one is used up, a new
    /// one asked for when half of it is (the message to send).
    pub fn keep_ids(&mut self, doc: &mut Document) -> Option<Msg> {
        let next = &mut doc.global.next_id_code;
        if *next < self.ids.0 {
            *next = self.ids.0;
        }
        if *next >= self.ids.1 {
            match self.spare.take() {
                Some(b) => {
                    self.ids = b;
                    *next = b.0;
                }
                // (cannot be: a block lasts long after the next is asked for)
                None => log::error!("multiplayer: the IDCodes of this editor ran out before the next block came"),
            }
        }
        Document::own_ids(self.ids);
        let next = doc.global.next_id_code;
        if self.spare.is_none() && !self.asked && next >= self.ids.0 + (self.ids.1 - self.ids.0) / 2 {
            self.asked = true;
            return Some(Msg::NeedIds);
        }
        None
    }
}

/// The settings as they were before an edit, as the file has them.
fn settings_text(doc: &Document, g: omsi_map::GlobalCfg, order: Vec<crate::doc::TileKey>) -> String {
    let mut was = super::placeholder();
    (was.global, was.order, was.global_extra) = (g, order, doc.global_extra.clone());
    crate::doc::global_text_known(&was, &|_| true)
}

fn said(p: Part, c: &merge::Clash) {
    log::info!("multiplayer: both changed the same in {p:?}: {}", c.0);
    #[cfg(test)]
    println!("LOOK clash {p:?}: {}", c.0.chars().take(90).collect::<String>());
}

/// A step's tile with what somebody else changed of the tile (from `was` to `now`) taken in;
/// None when it changed the same thing.
fn keep_step(was: &TileDoc, step: &TileDoc, now: &TileDoc) -> Option<TileDoc> {
    merge::tile(was, step, now).ok().filter(|r| r.1 == 0).map(|r| r.0)
}

/// A part's bytes as the map has it now (None: a tile not there).
pub fn bytes_of(doc: &Document, part: Part) -> Option<Vec<u8>> {
    match part {
        Part::Tile(x, y) => doc.tiles.get(&(x, y)).map(codec::tile_bytes),
        Part::Global => Some(codec::global_bytes(doc)),
        Part::Groups => Some(codec::groups_bytes(doc)),
        Part::Timetable | Part::Traffic | Part::Descriptions => None,
    }
}

/// Every part of the map, for a host to start with.
pub fn all_states(doc: &Document) -> Vec<State> {
    let mut parts: Vec<Part> = doc.tiles.keys().map(|k| Part::Tile(k.0, k.1)).collect();
    parts.push(Part::Global);
    parts.push(Part::Groups);
    parts.into_iter().map(|part| State { part, version: 1, data: bytes_of(doc, part) }).collect()
}
