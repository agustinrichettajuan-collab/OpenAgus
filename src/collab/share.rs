//! The files behind the map: the road types, junctions, buildings, stops and pictures the
//! editors make are files in each one's own content folder, which the map only names. While a
//! session runs, each editor gets those of the others and passes on its own, so everybody
//! sees the same streets. What other people made (mods, the installation) is not passed on:
//! what is missing of it is listed.
//!
//! A thread of its own does the reading, comparing and writing: the editor only tells it what
//! the map names, and picks up what came.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender, SyncSender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime};

use openmapper_collab::files::{self, allowed, key, CHUNK, LARGEST};
use openmapper_collab::{Client, File, FileStore, Msg};

use crate::doc::{Document, TileKey};
use crate::export::{bundle, in_content};
use crate::install::Roots;
use crate::road_maker::Styles;

/// How often the map is looked through for new names.
const LOOK: Duration = Duration::from_millis(400);
/// How often the files shared are looked at for changes.
const WATCH: Duration = Duration::from_millis(1000);
/// Objects and roads asked about at once (the host reads all their files to answer).
const AT_ONCE: usize = 24;

/// What a road type has besides its files (`road_styles.json`: its corners, its lights, its
/// traffic rules, its rows of trees and posts), written beside it to go with it.
const STYLE: &str = ".style.json";

#[derive(Clone, Copy, PartialEq, PartialOrd, Debug)]
struct Stamp(Option<SystemTime>, u64);

fn stamp(p: &Path) -> Option<Stamp> {
    std::fs::metadata(p).ok().filter(|m| m.is_file()).map(|m| Stamp(m.modified().ok(), m.len()))
}

/// What files come to, read again only when they changed.
#[derive(Default)]
struct Hashes(HashMap<PathBuf, (Stamp, u64)>);

impl Hashes {
    fn of(&mut self, p: &Path) -> Option<u64> {
        let s = stamp(p)?;
        if let Some((t, h)) = self.0.get(p) {
            if *t == s {
                return Some(*h);
            }
        }
        let h = files::hash(&std::fs::read(p).ok()?);
        self.0.insert(p.to_path_buf(), (s, h));
        Some(h)
    }
}

/// Written whole or not at all (a program reading it never sees half of it).
fn write(p: &Path, data: &[u8]) -> bool {
    let Some(dir) = p.parent() else { return false };
    let tmp = dir.join(format!(".{}.openmapper-new", p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()));
    let ok = std::fs::create_dir_all(dir).and_then(|_| std::fs::write(&tmp, data)).and_then(|_| std::fs::rename(&tmp, p));
    if let Err(e) = &ok {
        let _ = std::fs::remove_file(&tmp);
        log::warn!("multiplayer: {}: {e}", p.display());
    }
    crate::hot::own_change();
    ok.is_ok()
}

/// The host's own content folder, for its server.
pub struct Store {
    roots: Roots,
    hashes: Mutex<Hashes>,
}

impl Store {
    pub fn new(roots: Roots) -> Store {
        Store { roots, hashes: Default::default() }
    }
}

impl FileStore for Store {
    fn bundle(&self, path: &str) -> Vec<String> {
        bundle(&self.roots, path)
    }

    fn read(&self, path: &str) -> Option<Vec<u8>> {
        std::fs::read(in_content(&self.roots, path)?).ok()
    }

    fn hash(&self, path: &str) -> Option<u64> {
        self.hashes.lock().unwrap_or_else(|e| e.into_inner()).of(&in_content(&self.roots, path)?)
    }

    fn write(&self, path: &str, data: &[u8]) -> bool {
        write(&crate::doc::safe::own_path(&self.roots.content, path), data)
    }
}

/// How the files stand, for the window.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Status {
    /// Files still to come, and gone out or in so far.
    pub left: usize,
    pub came: usize,
    pub went: usize,
    /// Objects and roads still to be compared with the host's.
    pub asking: usize,
    /// Objects and roads the map uses that this computer has not and nobody passes on.
    pub missing: Vec<String>,
    /// Files of this editor's put aside for the host's, and where.
    pub aside: Option<(usize, PathBuf)>,
}

enum In {
    /// Every object and road the map names now, and the styles of the road types.
    Refs(Vec<String>, HashMap<String, String>),
    Host(Msg),
}

enum Out {
    Came(Vec<(PathBuf, bool)>),
    Status(Status),
}

/// The editor's end.
pub struct Share {
    tx: Sender<In>,
    out: Receiver<Msg>,
    news: Receiver<Out>,
    /// A message there was no room for yet.
    waiting: Option<Box<Msg>>,
    names: HashMap<TileKey, (u64, Vec<String>)>,
    looked: Option<Instant>,
    said: u64,
    styles: String,
    came: Vec<(PathBuf, bool)>,
    came_at: Instant,
    pub status: Status,
}

impl Share {
    pub fn start(roots: Roots, host: bool) -> Share {
        let (tx, rx) = mpsc::channel();
        // (few at a time: it waits for the line, not in memory)
        let (send, out) = mpsc::sync_channel(2);
        let (tell, news) = mpsc::channel();
        let w = Worker { roots, host, send, tell, refs: Default::default(), hashes: Default::default(), known: Default::default(), mine: Default::default(), seen: Default::default(), users: Default::default(), ask: Default::default(), asked: false, want: Default::default(), wanted: false, status: Default::default(), said: None, look_missing: false, fresh: Default::default(), folder: crate::doc::safe::stamp().to_string() };
        let _ = std::thread::Builder::new().name("collab files".into()).spawn(move || w.run(rx));
        Share { tx, out, news, waiting: None, names: HashMap::new(), looked: None, said: 0, styles: String::new(), came: Vec::new(), came_at: Instant::now(), status: Status::default() }
    }

    /// Whether this message is about files (it is not the map's then).
    pub fn takes(m: &Msg) -> bool {
        matches!(m, Msg::FileList { .. } | Msg::FilesChanged(_) | Msg::Files(_))
    }

    pub fn received(&self, m: Msg) {
        let _ = self.tx.send(In::Host(m));
    }

    /// Each frame: what the map names now, what goes out, what came.
    pub fn tick(&mut self, doc: &Document, styles: &Styles, client: &Client) {
        if self.looked.is_none_or(|t| t.elapsed() >= LOOK) {
            self.looked = Some(Instant::now());
            self.look(doc, styles);
        }
        loop {
            let m = match self.waiting.take() {
                Some(m) => m,
                None => match self.out.try_recv() {
                    Ok(m) => Box::new(m),
                    Err(_) => break,
                },
            };
            if let Err(m) = client.offer(*m) {
                self.waiting = Some(m);
                break;
            }
        }
        for n in self.news.try_iter() {
            match n {
                Out::Came(f) => self.came.extend(f),
                Out::Status(s) => self.status = s,
            }
        }
    }

    fn look(&mut self, doc: &Document, styles: &Styles) {
        // (the styles are few: compared as they are written)
        let all = serde_json::to_string(styles).unwrap_or_default();
        let rev = doc.tiles.len() as u64 ^ doc.content_rev();
        if rev == self.said && all == self.styles && self.said != 0 {
            return;
        }
        (self.said, self.styles) = (rev, all);
        self.names.retain(|k, _| doc.tiles.contains_key(k));
        for (k, t) in &doc.tiles {
            if self.names.get(k).is_some_and(|n| n.0 == t.content_rev) {
                continue;
            }
            let of = t.tile.objects.iter().chain(&t.tile.attach_objects).map(|o| &o.file);
            let of = of.chain(t.tile.splines.iter().filter(|s| !s.deleted).map(|s| &s.file)).chain(t.tile.spline_attachments.iter().map(|a| &a.file));
            let names: BTreeSet<&String> = of.collect();
            self.names.insert(*k, (t.content_rev, names.into_iter().cloned().collect()));
        }
        let mut each = BTreeMap::new();
        for n in self.names.values().flat_map(|n| &n.1).filter(|n| !n.trim().is_empty()) {
            each.entry(key(n)).or_insert_with(|| n.replace('/', "\\"));
        }
        let with = each.values().filter(|n| n.to_lowercase().ends_with(".sli") && allowed(n)).filter_map(|n| style_text(styles, n).map(|t| (n.clone(), t))).collect();
        let _ = self.tx.send(In::Refs(each.into_values().collect(), with));
    }

    /// The files that came since, for the editor to read (a moment's worth at once: each time
    /// the catalogue and the models follow).
    pub fn take_came(&mut self) -> Vec<(PathBuf, bool)> {
        if self.came.is_empty() || (self.came_at.elapsed() < Duration::from_millis(1200) && self.status.left > 0) {
            return Vec::new();
        }
        self.came_at = Instant::now();
        std::mem::take(&mut self.came)
    }
}

/// What the styles say of a road type (None: nothing).
fn style_text(s: &Styles, rel: &str) -> Option<String> {
    let k = rel.to_lowercase();
    let one = Styles {
        styles: s.styles.get(&k).map(|v| (k.clone(), *v)).into_iter().collect(),
        pieces: s.pieces.get(&k).map(|v| (k.clone(), v.clone())).into_iter().collect(),
        rules: s.rules.get(&k).map(|v| (k.clone(), v.clone())).into_iter().collect(),
        rows: s.rows.get(&k).map(|v| (k.clone(), v.clone())).into_iter().collect(),
    };
    let any = !one.styles.is_empty() || !one.pieces.is_empty() || !one.rules.is_empty() || !one.rows.is_empty();
    any.then(|| serde_json::to_string_pretty(&one).unwrap_or_default())
}

/// The styles that came with road types, into this editor's; whether there were any.
pub fn take_styles(came: &[(PathBuf, bool)], content: &Path, styles: &mut Styles) -> bool {
    let mut any = false;
    for (p, _) in came {
        let Some(rel) = p.strip_prefix(content).ok().map(|r| r.to_string_lossy().replace('/', "\\").to_lowercase()) else { continue };
        let Some(road) = rel.strip_suffix(STYLE) else { continue };
        let Some(s) = std::fs::read_to_string(p).ok().and_then(|t| serde_json::from_str::<Styles>(&t).ok()) else { continue };
        // (only its own road type's, whatever it says)
        fn put<T>(from: HashMap<String, T>, to: &mut HashMap<String, T>, road: &str) {
            match from.into_iter().find(|(k, _)| k == road) {
                Some((k, v)) => to.insert(k, v),
                None => to.remove(road),
            };
        }
        put(s.styles, &mut styles.styles, road);
        put(s.pieces, &mut styles.pieces, road);
        put(s.rules, &mut styles.rules, road);
        put(s.rows, &mut styles.rows, road);
        any = true;
    }
    any
}

struct Worker {
    roots: Roots,
    host: bool,
    send: SyncSender<Msg>,
    tell: Sender<Out>,
    /// What the map names, by key.
    refs: BTreeMap<String, String>,
    hashes: Hashes,
    /// The host's files as it last said.
    known: HashMap<String, u64>,
    /// Changed here last (the host's coming over one of them, it is put aside first).
    mine: HashSet<String>,
    /// Each file shared: its path, how it stood when last looked at, and whether that was
    /// passed on.
    seen: HashMap<String, (String, Option<Stamp>, bool)>,
    /// The objects and roads that need each file.
    users: HashMap<String, BTreeSet<String>>,
    /// To be compared with the host's.
    ask: BTreeMap<String, String>,
    asked: bool,
    /// Files to come, and what they come to at the host.
    want: BTreeMap<String, (String, u64)>,
    wanted: bool,
    status: Status,
    said: Option<Status>,
    /// What is missing is to be looked up again.
    look_missing: bool,
    /// Objects and roads whose own file came: what else they need is noted once all is here.
    fresh: BTreeSet<String>,
    /// The name of this session's folder of files put aside.
    folder: String,
}

/// The editor is gone.
struct Over;

impl Worker {
    fn run(mut self, rx: Receiver<In>) {
        let mut watched = Instant::now();
        loop {
            let got = match rx.recv_timeout(Duration::from_millis(100)) {
                Ok(m) => Some(m),
                Err(RecvTimeoutError::Timeout) => None,
                Err(RecvTimeoutError::Disconnected) => return,
            };
            let r = match got {
                Some(In::Refs(refs, styles)) => self.refs(refs, styles),
                Some(In::Host(m)) => self.host_said(m),
                None => Ok(()),
            };
            let r = r.and_then(|_| {
                if watched.elapsed() >= WATCH {
                    watched = Instant::now();
                    self.watch()?;
                }
                self.next()
            });
            if r.is_err() {
                return;
            }
            if self.want.is_empty() && self.ask.is_empty() {
                for k in std::mem::take(&mut self.fresh) {
                    if let Some(r) = self.refs.get(&k).cloned() {
                        for f in self.note(&k, &r) {
                            if let Some(h) = self.local(&f) {
                                self.known.entry(key(&f)).or_insert(h);
                            }
                        }
                    }
                }
                if std::mem::take(&mut self.look_missing) {
                    self.missing();
                }
            }
            self.status.left = self.want.len();
            self.status.asking = self.ask.len();
            if self.said.as_ref() != Some(&self.status) {
                self.said = Some(self.status.clone());
                if self.tell.send(Out::Status(self.status.clone())).is_err() {
                    return;
                }
            }
        }
    }

    fn send(&self, m: Msg) -> Result<(), Over> {
        self.send.send(m).map_err(|_| Over)
    }

    fn local(&mut self, path: &str) -> Option<u64> {
        self.hashes.of(&in_content(&self.roots, path)?)
    }

    fn refs(&mut self, refs: Vec<String>, styles: HashMap<String, String>) -> Result<(), Over> {
        for (road, text) in &styles {
            self.style(road, Some(text));
        }
        let now: BTreeMap<String, String> = refs.into_iter().map(|r| (key(&r), r)).collect();
        for (k, r) in &now {
            if allowed(r) && k.ends_with(".sli") && !styles.contains_key(r) {
                self.style(r, None);
            }
        }
        let new: Vec<(String, String)> = now.iter().filter(|(k, r)| !self.refs.contains_key(*k) && allowed(r)).map(|(k, r)| (k.clone(), r.clone())).collect();
        self.refs = now;
        if self.host {
            let mut told = Vec::new();
            for (k, r) in new {
                told.extend(self.note(&k, &r));
            }
            // (nobody waits for these: an editor the edit reaches asks for what it names)
            for f in told {
                if let Some(h) = self.local(&f) {
                    self.known.insert(key(&f), h);
                }
            }
        } else {
            self.ask.extend(new);
        }
        self.look_missing = true;
        Ok(())
    }

    /// A road type's style written beside it (None: it has none, and one there says so).
    fn style(&mut self, road: &str, text: Option<&str>) {
        let Some(p) = in_content(&self.roots, road) else { return };
        let beside = PathBuf::from(format!("{}{STYLE}", p.display()));
        let old = std::fs::read_to_string(&beside).ok();
        let none = "{}";
        let text = match (text, &old) {
            (Some(t), _) => t,
            (None, Some(_)) => none,
            (None, None) => return,
        };
        if old.as_deref() != Some(text) {
            write(&beside, text.as_bytes());
        }
    }

    /// The files of an object or a road looked after from now on; the ones not known before.
    fn note(&mut self, k: &str, rel: &str) -> Vec<String> {
        let mut new = Vec::new();
        for f in files::clean(bundle(&self.roots, rel)) {
            let fk = key(&f);
            self.users.entry(fk.clone()).or_default().insert(k.to_string());
            if !self.seen.contains_key(&fk) {
                let s = in_content(&self.roots, &f).and_then(|p| stamp(&p));
                self.seen.insert(fk, (f.clone(), s, true));
                new.push(f);
            }
        }
        new
    }

    fn missing(&mut self) {
        let there = |r: &String| omsi_cfg::vfs::exists(&self.roots.resolve(r));
        self.status.missing = self.refs.values().filter(|r| !there(r)).cloned().collect();
    }

    fn host_said(&mut self, m: Msg) -> Result<(), Over> {
        match m {
            Msg::FileList { of, files: list } => {
                self.asked = false;
                let mut at_host = HashSet::new();
                for (path, h) in list.into_iter().filter(|l| allowed(&l.0)) {
                    at_host.insert(key(&path));
                    self.compare(path, h);
                }
                // what they have here that the host has not
                let mut give = Vec::new();
                for r in of {
                    let k = key(&r);
                    self.ask.remove(&k);
                    for f in self.note(&k, &r) {
                        let fk = key(&f);
                        if !at_host.contains(&fk) && !self.known.contains_key(&fk) && !self.want.contains_key(&fk) {
                            give.push(f);
                        }
                    }
                }
                self.give(give)?;
                self.look_missing = true;
            }
            Msg::FilesChanged(list) => {
                let mut came = Vec::new();
                for (path, h) in list.into_iter().filter(|l| allowed(&l.0)) {
                    if self.host {
                        // (the server wrote it where this editor reads)
                        let fk = key(&path);
                        if let Some(p) = in_content(&self.roots, &path) {
                            self.seen.insert(fk.clone(), (path, stamp(&p), true));
                            self.fresh.insert(fk.clone());
                            self.status.came += 1;
                            came.push((p, true));
                        }
                        self.known.insert(fk, h);
                    } else {
                        self.compare(path, h);
                    }
                }
                self.came(came)?;
                self.look_missing = true;
            }
            Msg::Files(list) => {
                self.wanted = false;
                let mut came = Vec::new();
                if list.is_empty() {
                    // (nothing more of it to be had)
                    self.want.clear();
                }
                for f in list {
                    let k = key(&f.path);
                    let Some(data) = f.data.filter(|d| allowed(&f.path) && files::hash(d) == f.hash) else {
                        self.want.remove(&k);
                        continue;
                    };
                    self.want.remove(&k);
                    came.extend(self.take(f.path, f.hash, &data));
                }
                self.came(came)?;
                self.look_missing = true;
            }
            _ => {}
        }
        Ok(())
    }

    /// The host has this file, in this form.
    fn compare(&mut self, path: String, h: u64) {
        let k = key(&path);
        self.known.insert(k.clone(), h);
        if self.local(&path) == Some(h) {
            self.want.remove(&k);
            self.mine.remove(&k);
            let s = in_content(&self.roots, &path).and_then(|p| stamp(&p));
            self.seen.entry(k).or_insert((path, s, true));
        } else {
            self.want.insert(k, (path, h));
        }
    }

    fn came(&mut self, files: Vec<(PathBuf, bool)>) -> Result<(), Over> {
        if files.is_empty() {
            return Ok(());
        }
        self.tell.send(Out::Came(files)).map_err(|_| Over)
    }

    /// The host's file put in its place; one of this editor's own there is kept aside.
    fn take(&mut self, path: String, h: u64, data: &[u8]) -> Option<(PathBuf, bool)> {
        let k = key(&path);
        let here = in_content(&self.roots, &path);
        if let Some(p) = &here {
            let own = self.mine.contains(&k) || !self.seen.get(&k).is_some_and(|s| s.2);
            // (its look written beside a road type is in the styles too)
            if own && !k.ends_with(STYLE) && self.hashes.of(p) != Some(h) {
                let dir = self.roots.content.join("openMapper").join("replaced").join(&self.folder);
                let to = path.split(['\\', '/']).fold(dir.clone(), |d, part| d.join(part));
                let kept = to.parent().map(std::fs::create_dir_all).is_some_and(|r| r.is_ok()) && std::fs::copy(p, &to).is_ok();
                if !kept {
                    log::warn!("multiplayer: {} could not be put aside: left as it is", p.display());
                    return None;
                }
                let n = self.status.aside.as_ref().map(|a| a.0).unwrap_or(0) + 1;
                self.status.aside = Some((n, dir));
            }
        }
        let to = here.clone().unwrap_or_else(|| crate::doc::safe::own_path(&self.roots.content, &path));
        if !write(&to, data) {
            return None;
        }
        self.known.insert(k.clone(), h);
        self.mine.remove(&k);
        self.fresh.insert(k.clone());
        self.seen.insert(k, (path, stamp(&to), true));
        self.status.came += 1;
        Some((to, here.is_none()))
    }

    /// These files to the host, as many in a message as fit.
    fn give(&mut self, paths: Vec<String>) -> Result<(), Over> {
        let mut out: Vec<File> = Vec::new();
        let mut bytes = 0;
        for path in paths {
            let Some(p) = in_content(&self.roots, &path) else { continue };
            let k = key(&path);
            let Some(h) = self.hashes.of(&p) else { continue };
            if self.known.get(&k) == Some(&h) {
                continue;
            }
            let base = self.known.insert(k.clone(), h);
            self.status.went += 1;
            if self.host {
                out.push(File { path, hash: h, base, data: None });
                continue;
            }
            self.mine.insert(k);
            let Ok(data) = std::fs::read(&p) else { continue };
            if data.len() > LARGEST {
                log::warn!("multiplayer: {} is too large to pass on", p.display());
                continue;
            }
            if bytes > 0 && bytes + data.len() > CHUNK {
                self.send(Msg::Files(std::mem::take(&mut out)))?;
                bytes = 0;
            }
            bytes += data.len();
            out.push(File { path, hash: h, base, data: Some(data) });
        }
        if out.is_empty() { Ok(()) } else { self.send(Msg::Files(out)) }
    }

    /// The files shared that were written to here since: passed on, once they stay as they are.
    fn watch(&mut self) -> Result<(), Over> {
        let mut changed = Vec::new();
        let mut again = BTreeSet::new();
        for (k, (path, was, passed)) in &mut self.seen {
            // (the one this editor waits for is the host's to say)
            if self.want.contains_key(k) {
                continue;
            }
            let now = in_content(&self.roots, path).and_then(|p| stamp(&p));
            if now != *was {
                (*was, *passed) = (now, false);
            } else if !*passed {
                *passed = true;
                if now.is_some() {
                    changed.push(path.clone());
                }
                again.extend(self.users.get(k).cloned().unwrap_or_default());
            }
        }
        // (what is made again may name files it did not: a new picture on a wall)
        for k in again {
            if let Some(r) = self.refs.get(&k).cloned() {
                changed.extend(self.note(&k, &r));
            }
        }
        self.give(changed)
    }

    /// The next questions to the host.
    fn next(&mut self) -> Result<(), Over> {
        if self.host {
            return Ok(());
        }
        if !self.asked && !self.ask.is_empty() {
            self.asked = true;
            let of = self.ask.values().take(AT_ONCE).cloned().collect();
            self.send(Msg::WantBundles(of))?;
        }
        if self.wanted || self.want.is_empty() {
            return Ok(());
        }
        // the same picture beside another building is not fetched twice
        let here: HashMap<u64, String> = self.known.iter().filter(|(k, _)| !self.want.contains_key(*k)).filter_map(|(k, h)| self.seen.get(k).map(|s| (*h, s.0.clone()))).collect();
        let twice: Vec<(String, String, u64)> = self.want.values().filter_map(|(p, h)| here.get(h).map(|from| (p.clone(), from.clone(), *h))).collect();
        let mut came = Vec::new();
        for (path, from, h) in twice {
            let Some(data) = in_content(&self.roots, &from).and_then(|p| std::fs::read(p).ok()).filter(|d| files::hash(d) == h) else { continue };
            self.want.remove(&key(&path));
            came.extend(self.take(path, h, &data));
        }
        self.came(came)?;
        let mut asked = HashSet::new();
        let ask: Vec<String> = self.want.values().filter(|(_, h)| asked.insert(*h)).map(|(p, _)| p.clone()).take(files::ASK).collect();
        if !ask.is_empty() {
            self.wanted = true;
            self.send(Msg::WantFiles(ask))?;
        }
        Ok(())
    }
}

/// A host's server's folder.
pub fn store(roots: &Roots) -> Arc<dyn FileStore> {
    Arc::new(Store::new(roots.clone()))
}
