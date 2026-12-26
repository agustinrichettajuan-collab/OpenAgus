//! Tests: two editors with a content folder of their own each, as two friends have.

use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use openmapper_collab::files;

use super::codec;
use super::Collab;
use crate::assets::Assets;
use crate::editor::Editor;
use crate::install::Roots;

pub(crate) struct Friend {
    pub ed: Editor,
    pub c: Collab,
    pub roots: Roots,
    pub a: Assets,
    /// Every file that came, as the app was told.
    pub came: Vec<(std::path::PathBuf, bool)>,
}

impl Friend {
    pub fn new(name: &str, ed: Editor, roots: Roots) -> Friend {
        let a = Assets::new(roots.omsi.clone(), roots.content.clone());
        Friend { ed, a, roots, c: Collab { name: name.into(), port: 0, lan: false, password: "long enough".into(), ..Default::default() }, came: Vec::new() }
    }

    /// What the app does each frame.
    pub fn frame(&mut self) {
        self.a.poll();
        self.c.tick(&mut self.ed, Some(&self.roots));
        if let Some(d) = self.c.take_joined() {
            self.ed.open(d);
            self.ed.content_dir = Some(self.roots.content.clone());
            self.c.joined_open(&mut self.ed);
        }
        let came = self.c.take_files();
        if !came.is_empty() {
            super::share::take_styles(&came, &self.roots.content, &mut self.ed.road_styles);
            self.a.refresh(crate::assets::Scope::Files(&came));
            self.came.extend(came);
        }
        self.ed.tick(&mut self.a, 0.0, false);
    }

    /// The files behind the map here: by path, what they come to.
    pub fn behind(&self) -> BTreeMap<String, u64> {
        let mut out = BTreeMap::new();
        for t in self.ed.doc.as_ref().unwrap().tiles.values() {
            for f in t.tile.objects.iter().map(|o| &o.file).chain(t.tile.splines.iter().map(|s| &s.file)) {
                if out.contains_key(&files::key(f)) {
                    continue;
                }
                for p in files::clean(crate::export::bundle(&self.roots, f)) {
                    let h = files::hash(&std::fs::read(crate::export::in_content(&self.roots, &p).unwrap()).unwrap());
                    out.insert(files::key(&p), h);
                }
                assert!(out.contains_key(&files::key(f)), "{f} is not here");
            }
        }
        out
    }
}

/// `host`'s map opened to a friend, who joins it.
pub(crate) fn joined(mut host: Friend, roots: Roots) -> (Friend, Friend) {
    host.c.host(&mut host.ed, Some(&host.roots));
    assert!(host.c.error.is_none(), "{:?}", host.c.error);
    let port = host.c.live().unwrap().hosting.as_ref().map(|h| h._host.addr().port()).unwrap();
    let mut guest = Friend::new("Bruno", Editor::default(), roots);
    guest.c.address = format!("127.0.0.1:{port}");
    guest.c.join();
    let until = Instant::now() + Duration::from_secs(20);
    while guest.ed.doc.is_none() {
        host.frame();
        guest.frame();
        assert!(guest.c.error.is_none() && Instant::now() < until, "never joined: {:?}", guest.c.error);
        std::thread::sleep(Duration::from_millis(5));
    }
    (host, guest)
}

/// Frames of both until all is sent, all the files are there and nothing more comes.
pub(crate) fn settle(a: &mut Friend, b: &mut Friend) {
    let until = Instant::now() + Duration::from_secs(90);
    let mut quiet = Instant::now();
    let mut last = (0, 0, 0, 0, 0, 0);
    // (longer than a change of a file takes to be seen and passed on)
    while quiet.elapsed() < Duration::from_millis(3500) {
        a.frame();
        b.frame();
        let s = |f: &Friend| f.c.live().unwrap().share.as_ref().unwrap().status.clone();
        let (x, y) = (s(a), s(b));
        let now = (x.came, x.went, y.came, y.went, x.mods_came, y.mods_came);
        if !(a.c.settled() && b.c.settled() && x.left + x.asking + y.left + y.asking + x.mods_left + y.mods_left == 0) || now != last {
            quiet = Instant::now();
        }
        last = now;
        assert!(Instant::now() < until, "never settled: {x:?} {y:?}");
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// The same map on both, and the same files behind it.
pub(crate) fn same(a: &Friend, b: &Friend) -> usize {
    let (da, db) = (a.ed.doc.as_ref().unwrap(), b.ed.doc.as_ref().unwrap());
    assert_eq!(da.tiles.keys().collect::<Vec<_>>(), db.tiles.keys().collect::<Vec<_>>());
    for (k, t) in &da.tiles {
        assert!(codec::tile_bytes(t) == codec::tile_bytes(&db.tiles[k]), "tile {k:?} differs");
    }
    let (fa, fb) = (a.behind(), b.behind());
    assert_eq!(fa.keys().collect::<Vec<_>>(), fb.keys().collect::<Vec<_>>());
    for (p, h) in &fa {
        assert_eq!(fb[p], *h, "{p} differs");
    }
    fa.len()
}
