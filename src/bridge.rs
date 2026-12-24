//! Bridges, and the cuttings and tunnels that go the other way: a road type given a deck - its edge beams, underside and parapets or railings - and
//! the piers and abutments it stands on.
//!
//! The deck is part of the road type itself (a type of its own in the content folder, made from
//! the road's), so a road on a bridge is still one road: bent, moved, given a lane more, its deck
//! goes with it. Its faces are the ones drawn with openMapper's bridge textures; without them it
//! is the plain road again. A road in a cutting has a gutter each side and a hole in the ground as
//! wide as itself; one in a tunnel its walls and ceiling. The cutting's own walls stand apart from
//! the road, as they follow the ground's height and not the road's (see `Wall`).

use std::path::{Path, PathBuf};

use glam::{Vec2, Vec3};
use openmapper_mesh::{Material, Mesh, Model, Part};
use serde::{Deserialize, Serialize};

use crate::editable::Source;
use crate::i18n::tr;
use crate::install::Roots;
use crate::lane_count::{same, Textures};
use crate::sli::{El, Pnt, Profile, Sli, Texture};

/// The folder the piers and abutments are in.
pub const FOLDER: &str = "Sceneryobjects\\openMapper\\Bridges";
const TAG: &str = "openMapper bridge of: ";
const STYLE_TAG: &str = "openMapper bridge style: ";
/// Every picture of a deck is called this and something.
const PICTURE: &str = "om_bridge_";

/// How a bridge is built.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Style {
    /// Concrete girders under a slab, solid parapets: a motorway's.
    #[default]
    Beams,
    /// A thin slab with railings: over a stream, a street.
    Slab,
    /// Steel girders standing up on both sides of the road: an old railway town's.
    Steel,
    /// A box of concrete under low walls with a handrail: a ring road's flyover.
    Box,
    /// Lattice girders as high as a bus on both sides: an old river bridge.
    Truss,
    /// Brick walls with a stone coping, on brick piers.
    Brick,
    /// No bridge: the road in a cutting between walls, open above.
    Trench,
    /// No bridge: the road in a tunnel.
    Tunnel,
}

/// The ceiling of a tunnel over its road (m).
pub const CEILING: f64 = 5.4;
/// How thick what lies over a road in a cutting is where another passes over it (m).
pub const SLAB: f64 = 0.6;

impl Style {
    pub const ALL: [Style; 6] = [Style::Beams, Style::Slab, Style::Box, Style::Steel, Style::Truss, Style::Brick];
    const EVERY: [Style; 8] = [Style::Beams, Style::Slab, Style::Box, Style::Steel, Style::Truss, Style::Brick, Style::Trench, Style::Tunnel];

    /// A bridge, not a road under the ground.
    pub fn is_bridge(self) -> bool {
        !matches!(self, Style::Trench | Style::Tunnel)
    }

    pub fn name(self) -> &'static str {
        match self {
            Style::Beams => tr("Concrete girders", "Бетонные балки"),
            Style::Slab => tr("Thin slab with railings", "Тонкая плита с перилами"),
            Style::Steel => tr("Steel girders", "Стальные балки"),
            Style::Box => tr("Concrete box", "Бетонная коробка"),
            Style::Truss => tr("Steel lattice", "Стальные фермы"),
            Style::Brick => tr("Brick", "Кирпич"),
            Style::Trench => tr("Cutting with walls", "Выемка со стенами"),
            Style::Tunnel => tr("Tunnel", "Тоннель"),
        }
    }

    fn key(self) -> &'static str {
        match self {
            Style::Beams => "beams",
            Style::Slab => "slab",
            Style::Steel => "steel",
            Style::Box => "box",
            Style::Truss => "truss",
            Style::Brick => "brick",
            Style::Trench => "cutting",
            Style::Tunnel => "tunnel",
        }
    }

    fn of_key(s: &str) -> Option<Style> {
        Style::EVERY.into_iter().find(|x| x.key() == s.trim())
    }

    /// How far under the road's surface its lowest part hangs (m).
    pub fn depth(self) -> f64 {
        match self {
            Style::Beams => 1.55,
            Style::Slab => 0.6,
            Style::Steel | Style::Truss => 0.95,
            Style::Box => 1.6,
            Style::Brick => 0.9,
            Style::Trench | Style::Tunnel => 0.3,
        }
    }

    /// How far under the surface the slab's underside lies, between the girders.
    pub fn slab(self) -> f64 {
        match self {
            Style::Beams => 0.55,
            Style::Slab => 0.6,
            Style::Steel | Style::Truss => 0.5,
            Style::Box => 0.4,
            Style::Brick => 0.9,
            Style::Trench | Style::Tunnel => 0.3,
        }
    }

    /// The picture its underside has.
    pub fn underside(self, content: &Path) -> PathBuf {
        content.join("Splines").join("openMapper").join("texture").join(format!("{PICTURE}{}.png", if matches!(self, Style::Steel | Style::Truss) { "plate" } else { "concrete" }))
    }

    /// How far the deck reaches out past the road on each side.
    pub fn beyond(self) -> f64 {
        match self {
            Style::Beams => 0.3,
            Style::Slab => 0.18,
            Style::Steel | Style::Truss | Style::Box | Style::Brick => 0.4,
            Style::Trench | Style::Tunnel => 0.25,
        }
    }
}

/// What a bridge's road type says about itself.
#[derive(Debug, Clone, PartialEq)]
pub struct Info {
    pub style: Style,
    /// The deck's left and right edge across the road (m from its line), unmirrored.
    pub lo: f64,
    pub hi: f64,
    /// The road's surface over its line.
    pub top: f64,
}

/// The road type `rel` as a bridge's, if it is one. Asked for all over a map's roads: each file
/// is read once (its name says what is in it).
pub fn info(content: &Path, rel: &str) -> Option<Info> {
    use std::sync::{Mutex, OnceLock};
    static SEEN: OnceLock<Mutex<std::collections::HashMap<PathBuf, Option<Info>>>> = OnceLock::new();
    if !rel.to_lowercase().starts_with("splines\\openmapper\\") {
        return None;
    }
    let path = omsi_cfg::resolve_path(content, rel);
    let seen = SEEN.get_or_init(Default::default);
    if let Some(i) = seen.lock().ok().and_then(|s| s.get(&path).cloned()) {
        return i;
    }
    let s = Sli::from_bytes(&std::fs::read(&path).ok()?);
    let out = style_of(&s.to_text()).map(|style| {
        let x = || s.profiles.iter().filter(|p| is_deck(&s, p)).flat_map(|p| p.pts.iter().map(|q| q.x));
        let low = s.profiles.iter().filter(|p| is_deck(&s, p)).flat_map(|p| p.pts.iter().map(|q| q.h)).fold(f64::MAX, f64::min);
        // (a tunnel's walls and ceiling stand over its road: its foot is its lowest all the same)
        Info { style, top: low + style.depth(), lo: x().fold(f64::MAX, f64::min), hi: x().fold(f64::MIN, f64::max) }
    });
    if let Ok(mut m) = seen.lock() {
        m.insert(path, out.clone());
    }
    out
}

fn style_of(text: &str) -> Option<Style> {
    text.lines().find_map(|l| l.trim().strip_prefix(STYLE_TAG)).and_then(Style::of_key)
}

fn is_deck(s: &Sli, p: &Profile) -> bool {
    s.textures.get(p.tex).is_some_and(|t| t.name().to_lowercase().starts_with(PICTURE))
}

/// A deck put under a road type's profiles.
fn add_deck(s: &mut Sli, style: Style) -> anyhow::Result<()> {
    // (the road as wide as it is at its own height: a verge that slopes down beside it hangs
    // over the deck's edge no more)
    let lanes: Vec<f64> = s.paths.iter().filter(|p| p.kind == 0 || p.kind == 2).map(|p| crate::sli::edit::surface_at(s, p.x)).collect();
    let road = if lanes.is_empty() { 0.0 } else { lanes.iter().sum::<f64>() / lanes.len() as f64 };
    let level = |q: &Pnt| q.h > road - 0.3 && q.h < road + 0.6;
    let xs: Vec<f64> = s.profiles.iter().flat_map(|p| p.pts.iter()).filter(|q| level(q)).map(|q| q.x).collect();
    let (lo, hi) = (xs.iter().copied().fold(f64::MAX, f64::min), xs.iter().copied().fold(f64::MIN, f64::max));
    anyhow::ensure!(hi - lo > 1.5, "this spline is no road");
    s.profiles.retain(|p| p.pts.iter().any(|q| q.x > lo + 0.01 && q.x < hi - 0.01) || p.pts.iter().all(level));
    let edge = |x: f64| crate::sli::edit::surface_at(s, x);
    let (hl, hr) = (edge(lo + 0.02), edge(hi - 0.02));
    let mut names: Vec<(&str, usize)> = Vec::new();
    let mut tex = |s: &mut Sli, name: &'static str| -> usize {
        if let Some(n) = names.iter().find(|n| n.0 == name) {
            return n.1;
        }
        let mut t = Texture::new(&format!("{PICTURE}{name}.png"));
        if matches!(name, "rail" | "lattice" | "handrail") {
            t.alpha = Some(1);
        }
        s.textures.push(El::new(t));
        names.push((name, s.textures.len() - 1));
        s.textures.len() - 1
    };
    // one flat strip of the deck, its front on the left of the way from the first point to the
    // last; `per`: the metres the picture covers
    let mut face = |s: &mut Sli, name: &'static str, per: f64, pts: &[(f64, f64)]| {
        let t = tex(s, name);
        for w in pts.windows(2) {
            let l = ((w[1].0 - w[0].0).powi(2) + (w[1].1 - w[0].1).powi(2)).sqrt();
            let at = |p: (f64, f64), u: f64| Pnt { x: p.0, h: p.1, u, v: 1.0 / per };
            s.profiles.push(El::new(Profile { tex: t, pts: vec![at(w[0], 0.0), at(w[1], l / per)] }));
        }
    };
    let b = style.beyond();
    let bottom = road - style.depth();
    match style {
        Style::Beams => {
            let slab = road - 0.55;
            // the parapets, and the edge beams under them
            let top = 0.95;
            face(s, "concrete", 4.0, &[(lo - b, slab), (lo - b, hl + top), (lo - 0.04, hl + top), (lo, hl)]);
            face(s, "concrete", 4.0, &[(hi, hr), (hi + 0.04, hr + top), (hi + b, hr + top), (hi + b, slab)]);
            // the slab's underside, girder by girder
            let (g0, g1) = (lo + 0.5, hi - 0.5);
            let n = (((g1 - g0) / 2.7).round() as usize + 1).max(2);
            let half = 0.3;
            let mut x = hi + b;
            for i in (0..n).rev() {
                let g = g0 + (g1 - g0) * i as f64 / (n - 1) as f64;
                face(s, "concrete", 4.0, &[(x, slab), (g + half, slab), (g + half, bottom), (g - half, bottom), (g - half, slab)]);
                x = g - half;
            }
            face(s, "concrete", 4.0, &[(x, slab), (lo - b, slab)]);
        }
        Style::Slab => {
            face(s, "concrete", 4.0, &[(hi, hr), (hi + b, hr), (hi + b, bottom), (lo - b, bottom), (lo - b, hl), (lo, hl)]);
            // the railings, seen from both sides (the picture across: from the foot up)
            let t = tex(s, "rail");
            for (x, h) in [(lo - 0.09, hl), (hi + 0.09, hr)] {
                let (a, c) = (Pnt { x, h, u: 0.0, v: 0.5 }, Pnt { x, h: h + 1.05, u: 1.0, v: 0.5 });
                s.profiles.push(El::new(Profile { tex: t, pts: vec![a, c] }));
                s.profiles.push(El::new(Profile { tex: t, pts: vec![c, a] }));
            }
        }
        Style::Steel => {
            let slab = road - 0.5;
            let top = 1.1;
            face(s, "steel", 2.0, &[(lo - b, bottom), (lo - b, hl + top)]);
            face(s, "steel", 2.0, &[(lo, hl + top), (lo, hl)]);
            face(s, "steel", 2.0, &[(hi, hr), (hi, hr + top)]);
            face(s, "steel", 2.0, &[(hi + b, hr + top), (hi + b, bottom)]);
            // (their flanges, above and below)
            face(s, "plate", 2.0, &[(lo - b, hl + top), (lo, hl + top)]);
            face(s, "plate", 2.0, &[(hi, hr + top), (hi + b, hr + top)]);
            face(s, "plate", 2.0, &[(hi + b, bottom), (hi - 0.1, bottom), (hi - 0.1, slab), (lo + 0.1, slab), (lo + 0.1, bottom), (lo - b, bottom)]);
        }
        Style::Box => {
            let slab = road - 0.4;
            // low walls that slope in to the road, a handrail on them
            let top = 0.78;
            face(s, "concrete", 4.0, &[(lo - b, slab), (lo - b, hl + top), (lo - 0.18, hl + top), (lo - 0.1, hl + 0.3), (lo, hl)]);
            face(s, "concrete", 4.0, &[(hi, hr), (hi + 0.1, hr + 0.3), (hi + 0.18, hr + top), (hi + b, hr + top), (hi + b, slab)]);
            // the box: narrower than the deck, narrower still at its foot
            let c = ((hi - lo) * 0.2).max(0.3);
            face(s, "concrete", 4.0, &[(hi + b, slab), (hi - c, slab - 0.25), (hi - c - 0.5, bottom), (lo + c + 0.5, bottom), (lo + c, slab - 0.25), (lo - b, slab)]);
            let t = tex(s, "handrail");
            for (x, h) in [(lo - 0.28, hl + top), (hi + 0.28, hr + top)] {
                let (a, c) = (Pnt { x, h, u: 0.0, v: 0.5 }, Pnt { x, h: h + 0.45, u: 1.0, v: 0.5 });
                s.profiles.push(El::new(Profile { tex: t, pts: vec![a, c] }));
                s.profiles.push(El::new(Profile { tex: t, pts: vec![c, a] }));
            }
        }
        Style::Truss => {
            let slab = road - 0.5;
            const HIGH: f64 = 4.6;
            for (out, inn, h) in [(lo - b, lo, hl), (hi, hi + b, hr)] {
                // the chords, above and below, and the lattice between them
                for (a, z) in [(bottom, h + 0.35), (h + HIGH, h + HIGH + 0.4)] {
                    face(s, "plate", 2.0, &[(out, a), (out, z), (inn, z), (inn, a)]);
                }
                face(s, "plate", 2.0, &[(inn, h + HIGH), (out, h + HIGH)]);
            }
            face(s, "plate", 2.0, &[(hi + b, bottom), (hi - 0.1, bottom), (hi - 0.1, slab), (lo + 0.1, slab), (lo + 0.1, bottom), (lo - b, bottom)]);
            for (out, inn, h) in [(lo - b, lo, hl), (hi, hi + b, hr)] {
                let t = tex(s, "lattice");
                let x = (out + inn) * 0.5;
                let (p, q) = (Pnt { x, h: h + 0.3, u: 0.0, v: 1.0 / 4.0 }, Pnt { x, h: h + HIGH + 0.05, u: 1.0, v: 1.0 / 4.0 });
                s.profiles.push(El::new(Profile { tex: t, pts: vec![p, q] }));
                s.profiles.push(El::new(Profile { tex: t, pts: vec![q, p] }));
            }
        }
        Style::Brick => {
            let top = 1.0;
            for (x0, x1, h) in [(lo - b, lo, hl), (hi, hi + b, hr)] {
                face(s, "brick", 2.0, &[(x0, if x0 < lo { bottom } else { h }), (x0, h + top)]);
                face(s, "brick", 2.0, &[(x1, h + top), (x1, if x0 < lo { h } else { bottom })]);
                // (the coping, a little wider than the wall)
                face(s, "concrete", 4.0, &[(x0, h + top), (x0 - 0.05, h + top), (x0 - 0.05, h + top + 0.12), (x1 + 0.05, h + top + 0.12), (x1 + 0.05, h + top), (x1, h + top)]);
            }
            face(s, "concrete", 4.0, &[(hi + b, bottom), (lo - b, bottom)]);
        }
        Style::Trench | Style::Tunnel => {
            // a gutter each side, down to the foot of the wall
            face(s, "concrete", 4.0, &[(lo - b, hl), (lo, hl)]);
            face(s, "concrete", 4.0, &[(hi, hr), (hi + b, hr)]);
            if style == Style::Trench {
                face(s, "concrete", 4.0, &[(lo - b, bottom), (lo - b, hl)]);
                face(s, "concrete", 4.0, &[(hi + b, hr), (hi + b, bottom)]);
                // (as far as the backs of its walls: their tops cover the ground's edge)
                s.holes = vec![El::new(crate::sli::Hole { pts: vec![[lo - b - 0.15, road, 0.0], [hi + b + 0.15, road, 0.0]] })];
            } else {
                let top = road + CEILING;
                let t = tex(s, "tiles");
                for (x, way) in [(lo - b, true), (hi + b, false)] {
                    // (seen from the road; the picture across: from the foot up, 2.7 m twice)
                    let (p, q) = (Pnt { x, h: bottom, u: 0.0, v: 0.25 }, Pnt { x, h: top, u: (top - bottom) / (CEILING + 0.3), v: 0.25 });
                    s.profiles.push(El::new(Profile { tex: t, pts: if way { vec![q, p] } else { vec![p, q] } }));
                }
                let t = tex(s, "ceiling");
                let w = hi - lo + b * 2.0;
                s.profiles.push(El::new(Profile { tex: t, pts: vec![Pnt { x: hi + b, h: top, u: 0.0, v: 0.25 }, Pnt { x: lo - b, h: top, u: w / 4.0, v: 0.25 }] }));
            }
        }
    }
    Ok(())
}

/// The road type without its deck.
fn without(s: &mut Sli) {
    if style_of(&s.to_text()) == Some(Style::Trench) {
        s.holes.clear();
    }
    let deck: Vec<bool> = s.profiles.iter().map(|p| is_deck(s, p)).collect();
    let mut it = deck.into_iter();
    s.profiles.retain(|_| !it.next().unwrap_or(false));
    while s.textures.last().is_some_and(|t| t.name().to_lowercase().starts_with(PICTURE)) {
        s.textures.pop();
    }
}

fn find(roots: &Roots, rel: &str) -> anyhow::Result<PathBuf> {
    [&roots.content, &roots.omsi].iter().map(|r| omsi_cfg::resolve_path(r, rel)).find(|p| p.is_file()).ok_or_else(|| anyhow::anyhow!("{rel} is not installed"))
}

/// The road type `rel` as a bridge of `style` (None: the plain road again): its relative path,
/// made the first time. The same `rel` back where it is so already.
pub fn made(roots: &Roots, rel: &str, style: Option<Style>) -> anyhow::Result<String> {
    let from = find(roots, rel)?;
    let mut s = Sli::from_bytes(&std::fs::read(&from)?);
    let text = s.to_text();
    let was = style_of(&text);
    if was == style {
        return Ok(rel.to_string());
    }
    let origin = text.lines().find_map(|l| l.trim().strip_prefix(TAG)).map(str::to_string);
    if was.is_some() {
        without(&mut s);
        // (the road it was made from, unless it has changed since - a lane more)
        if let Some(o) = &origin && let Ok(p) = find(roots, o) && same(&s, &Sli::from_bytes(&std::fs::read(p)?)) {
            return match style {
                None => Ok(o.clone()),
                Some(_) => made(roots, o, style),
            };
        }
    }
    let plain_name = Path::new(&rel.replace('\\', "/")).file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| "road".into());
    // (its name: the road's own, and the style)
    let mut base = plain_name;
    for x in Style::EVERY {
        base = base.replace(&format!("_bridge_{}", x.key()), "");
    }
    let base = crate::editable::safe_name(&base);
    let base = match style {
        Some(x) => format!("{base}_bridge_{}", x.key()),
        None => base,
    };
    let dir = roots.content.join("Splines").join("openMapper");
    let tex_dir = dir.join("texture");
    std::fs::create_dir_all(&tex_dir)?;
    if let Some(x) = style {
        add_deck(&mut s, x)?;
        pictures(&tex_dir)?;
    }
    let textures = Textures::of(roots, &from);
    for t in s.textures.iter().filter(|t| !t.name().to_lowercase().starts_with(PICTURE)) {
        textures.bring(t.name(), &tex_dir);
    }
    let body: Vec<String> = s.to_text().replace("\r\n", "\n").lines().filter(|l| !l.trim().starts_with(TAG) && !l.trim().starts_with(STYLE_TAG) && !l.trim().starts_with("openMapper lanes of: ")).map(str::to_string).collect();
    let head = match style {
        Some(x) => format!("{TAG}{}\n{STYLE_TAG}{}\n\n", if was.is_some() { origin.clone().unwrap_or_default() } else { rel.to_string() }, x.key()),
        None => String::new(),
    };
    let bytes = omsi_cfg::encode_text(&(head + body.join("\n").trim_start_matches('\n') + "\n").replace('\n', "\r\n"));
    for n in 0..40u8 {
        let name = format!("{base}{}", if n == 0 { String::new() } else { format!("_{}", (b'a' + n) as char) });
        let path = dir.join(format!("{name}.sli"));
        let rel = format!("Splines\\openMapper\\{name}.sli");
        if path.is_file() {
            if same(&s, &Sli::from_bytes(&std::fs::read(&path)?)) {
                return Ok(rel);
            }
            continue;
        }
        crate::doc::safe::write_atomic(&path, &bytes)?;
        return Ok(rel);
    }
    anyhow::bail!("too many road types called {base}")
}

// ------------------------------------------------------------------ what it stands on

/// The wall of a cutting: a spline along the ground's edge, the road on its left, as high as the
/// ground there and hanging down past the road. `under`: where another road passes over, no
/// railing and no coping, up to that one's slab only.
pub fn wall(content: &Path, under: bool) -> anyhow::Result<String> {
    let rel = format!("{WALL}{}.sli", if under { "_low" } else { "" });
    let path = omsi_cfg::resolve_path(content, &rel);
    if path.is_file() {
        return Ok(rel);
    }
    let dir = path.parent().unwrap_or(content).join("texture");
    std::fs::create_dir_all(&dir)?;
    pictures(&dir)?;
    let mut s = Sli::from_bytes(format!("Wall of a cutting, made by openMapper\r\n\r\n[friendlyname]\r\nCutting wall{}\r\n\r\n", if under { ", under a road" } else { "" }).as_bytes());
    s.textures.push(El::new(Texture::new(&format!("{PICTURE}concrete.png"))));
    let mut face = |a: (f64, f64), b: (f64, f64)| {
        let l = ((b.0 - a.0).powi(2) + (b.1 - a.1).powi(2)).sqrt();
        s.profiles.push(El::new(Profile { tex: 0, pts: vec![Pnt { x: a.0, h: a.1, u: 0.0, v: 0.25 }, Pnt { x: b.0, h: b.1, u: l / 4.0, v: 0.25 }] }));
    };
    let top = if under { -SLAB - 0.02 } else { 0.14 };
    face((0.0, -9.0), (0.0, top));
    face((0.0, top), (0.35, top));
    if !under {
        face((0.35, top), (0.35, -0.4));
        let mut t = Texture::new(&format!("{PICTURE}rail.png"));
        t.alpha = Some(1);
        s.textures.push(El::new(t));
        let (a, c) = (Pnt { x: 0.17, h: top, u: 0.0, v: 0.5 }, Pnt { x: 0.17, h: top + 1.05, u: 1.0, v: 0.5 });
        s.profiles.push(El::new(Profile { tex: 1, pts: vec![a, c] }));
        s.profiles.push(El::new(Profile { tex: 1, pts: vec![c, a] }));
    }
    crate::doc::safe::write_atomic(&path, &omsi_cfg::encode_text(&s.to_text().replace("\r\n", "\n").replace('\n', "\r\n")))?;
    Ok(rel)
}

/// What the walls' files are called.
pub const WALL: &str = "Splines\\openMapper\\om_cutting_wall";

/// The front of a tunnel, over its mouth: as wide as the road between its walls, up to the ground
/// above (`up` over the road, m) and a parapet. Its middle on the road's line, y out of the tunnel.
pub fn portal(content: &Path, wide: f64, up: f64) -> anyhow::Result<String> {
    let (w, h) = (((wide * 5.0).round() * 2.0).clamp(20.0, 600.0) as u16, ((up * 5.0).ceil() * 2.0).clamp(56.0, 250.0) as u16);
    let rel = format!("{FOLDER}\\portal-{w}-{h}.sco");
    make(content, &rel, || {
        let (half, top) = (w as f32 / 20.0 + 0.35, h as f32 / 10.0);
        let mut m = Mesh::default();
        let c = CEILING as f32 - 0.05;
        block(&mut m, Vec3::new(-half, -0.45, c), Vec3::new(half, 0.12, top + 0.95));
        // (a band over the mouth)
        block(&mut m, Vec3::new(-half, 0.12, c), Vec3::new(half, 0.24, c + 0.5));
        concrete_object(format!("Tunnel front {:.1} m", w as f32 / 10.0), m)
    })
}

/// A lamp under a tunnel's ceiling, lit day and night.
pub fn lamp(content: &Path) -> anyhow::Result<String> {
    let rel = format!("{FOLDER}\\tunnel-lamp.sco");
    make(content, &rel, || {
        use crate::editable::{Light, LightKind, When};
        let mut m = Mesh::default();
        let c = CEILING as f32;
        block(&mut m, Vec3::new(-0.16, -0.65, c - 0.14), Vec3::new(0.16, 0.65, c + 0.02));
        let mut s = concrete_object("Tunnel lamp".into(), m);
        s.collision = false;
        s.model.materials[0] = Material { name: "Lamp".into(), color: [1.0; 4], texture: Some(format!("{PICTURE}lamp.png")), specular: [0.0; 3], ..Default::default() };
        let light = |kind: LightKind, size: f32, range: f32| Light { kind, pos: Vec3::new(0.0, 0.0, c - 0.2), dir: Vec3::new(0.0, 0.0, -1.0), color: [255, 224, 178], size, range, cone: None, when: When::Always, star: false, brightness: 0.8 };
        s.lights = vec![light(LightKind::Glow, 0.5, 0.0), light(LightKind::Ground, 0.0, 11.0)];
        s
    })
}

fn make(content: &Path, rel: &str, source: impl FnOnce() -> Source) -> anyhow::Result<String> {
    let path = omsi_cfg::resolve_path(content, rel);
    if !path.is_file() {
        let dir = path.parent().unwrap_or(content).join("texture");
        std::fs::create_dir_all(&dir)?;
        pictures(&dir)?;
        let roots = Roots { omsi: content.to_path_buf(), content: content.to_path_buf() };
        crate::editable::save(&roots, rel, &source())?;
    }
    Ok(rel.to_string())
}

fn concrete_object(name: String, m: Mesh) -> Source {
    let material = Material { name: "Concrete".into(), color: [1.0; 4], texture: Some(format!("{PICTURE}concrete.png")), specular: [0.02; 3], ..Default::default() };
    Source { name, model: Model { parts: vec![Part::new("Body", m)], materials: vec![material] }, abs_height: true, collision: true, ..Default::default() }
}

/// A box, 4 m of concrete to the picture.
fn block(m: &mut Mesh, lo: Vec3, hi: Vec3) {
    let c = |x: bool, y: bool, z: bool| Vec3::new(if x { hi.x } else { lo.x }, if y { hi.y } else { lo.y }, if z { hi.z } else { lo.z });
    let mut face = |p: [Vec3; 4], flat: bool| {
        let v: Vec<u32> = p.iter().map(|p| m.add_vertex(*p)).collect();
        m.add_face(v, p.iter().map(|p| if flat { Vec2::new(p.x / 4.0, p.y / 4.0) } else { Vec2::new((p.x + p.y) / 4.0, p.z / 4.0) }).collect(), 0);
    };
    face([c(false, false, false), c(true, false, false), c(true, false, true), c(false, false, true)], false);
    face([c(true, true, false), c(false, true, false), c(false, true, true), c(true, true, true)], false);
    face([c(true, false, false), c(true, true, false), c(true, true, true), c(true, false, true)], false);
    face([c(false, true, false), c(false, false, false), c(false, false, true), c(false, true, true)], false);
    face([c(false, false, true), c(true, false, true), c(true, true, true), c(false, true, true)], true);
    face([c(false, true, false), c(true, true, false), c(true, false, false), c(false, false, false)], true);
}

/// A pier or an abutment, in whole steps so that a map's bridges share a few files.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Support {
    pub style: Style,
    /// The deck's width (dm).
    pub wide: u16,
    /// The wall at a bridge's end, else a pier.
    pub end: bool,
}

/// How far down they reach (m): the ground hides the rest.
const DOWN: f32 = 30.0;

impl Support {
    pub fn of(style: Style, wide: f64, end: bool) -> Support {
        Support { style, wide: ((wide * 5.0).round() * 2.0).clamp(20.0, 600.0) as u16, end }
    }

    /// Where its columns stand across the road (m from the deck's middle), and how thick.
    pub fn columns(&self) -> (Vec<f64>, f64) {
        let w = self.wide as f64 / 10.0;
        if self.style == Style::Brick {
            // (a wall right across)
            let n = ((w - 1.4) / 1.3).ceil().max(1.0) as usize;
            return ((0..=n).map(|i| (w - 1.4) * (i as f64 / n as f64 - 0.5)).collect(), 0.7);
        }
        if self.style == Style::Box && w < 14.0 {
            return (vec![0.0], 0.8);
        }
        let r = if self.style == Style::Slab { 0.35 } else { 0.5 };
        let v = if w < 7.0 { vec![0.0] } else if w < 20.0 { vec![-w * 0.27, w * 0.27] } else { vec![-w * 0.34, 0.0, w * 0.34] };
        (v, r)
    }

    pub fn file(&self, content: &Path) -> anyhow::Result<String> {
        make(content, &format!("{FOLDER}\\{}-{}-{}.sco", if self.end { "abutment" } else { "pier" }, self.style.key(), self.wide), || self.source())
    }

    /// The model: its middle on the road's line at the road's height, x across the road, y along
    /// it (an abutment: away from the bridge).
    pub fn source(&self) -> Source {
        let half = self.wide as f32 / 20.0;
        let under = -(self.style.depth() as f32) + 0.02;
        let mut m = Mesh::default();
        if self.end {
            // the wall the deck lies on, and the two wings that hold the ramp's earth
            block(&mut m, Vec3::new(-half, -0.9, -DOWN * 0.5), Vec3::new(half, 0.1, under));
            for s in [-1.0f32, 1.0] {
                let (a, b) = (s * half, s * (half - 0.3));
                block(&mut m, Vec3::new(a.min(b), -0.2, -DOWN * 0.5), Vec3::new(a.max(b), 5.0, 0.12));
            }
        } else {
            // the beam under the deck, and its columns
            let (cols, r) = self.columns();
            let (cap, reach) = if self.style == Style::Slab { (0.5, half - 0.3) } else { (0.9, half - 0.5) };
            let walled = self.style == Style::Brick;
            if walled {
                // (a wall of brick, a stone band under the deck)
                block(&mut m, Vec3::new(-half, -0.7, -DOWN), Vec3::new(half, 0.7, under - 0.35));
            } else {
                // (a box stands on a narrow head: its foot is no wider)
                let reach = if self.style == Style::Box { (half * 0.6 - 0.7).max(0.9) } else { reach };
                block(&mut m, Vec3::new(-reach, -0.6, under - cap), Vec3::new(reach, 0.6, under));
            }
            for x in if walled { Vec::new() } else { cols } {
                let on = |i: usize, z: f32| { let a = i as f32 / 12.0 * std::f32::consts::TAU; Vec3::new(x as f32 + a.cos() * r as f32, a.sin() * r as f32, z) };
                let round = std::f32::consts::TAU * r as f32;
                for i in 0..12 {
                    let u = |k: usize| k as f32 / 12.0 * round / 4.0;
                    let q = [on(i, -DOWN), on(i + 1, -DOWN), on(i + 1, under - cap + 0.01), on(i, under - cap + 0.01)];
                    let v: Vec<u32> = q.iter().map(|p| m.add_vertex(*p)).collect();
                    m.add_face(v, vec![Vec2::new(u(i), q[0].z / 4.0), Vec2::new(u(i + 1), q[1].z / 4.0), Vec2::new(u(i + 1), q[2].z / 4.0), Vec2::new(u(i), q[3].z / 4.0)], 0);
                }
            }
        }
        let picture = if self.style == Style::Brick { "brick_wall" } else { "concrete" };
        let material = Material { name: "Concrete".into(), color: [1.0; 4], texture: Some(format!("{PICTURE}{picture}.png")), specular: [0.02; 3], ..Default::default() };
        let stone = Material { name: "Stone".into(), texture: Some(format!("{PICTURE}concrete.png")), ..material.clone() };
        let mut parts = vec![Part::new("Body", m)];
        let mut materials = vec![material];
        if self.style == Style::Brick && !self.end {
            let mut b = Mesh::default();
            block(&mut b, Vec3::new(-half - 0.06, -0.78, under - 0.36), Vec3::new(half + 0.06, 0.78, under));
            for f in &mut b.faces { f.material = 1 }
            parts.push(Part::new("Band", b));
            materials.push(stone);
        }
        let name = format!("{} {:.1} m", if self.end { "Bridge abutment" } else { "Bridge pier" }, self.wide as f32 / 10.0);
        Source { name, model: Model { parts, materials }, abs_height: true, collision: true, ..Default::default() }
    }
}

// ------------------------------------------------------------------ the pictures

/// The bridges' pictures, in `dir`, those not there yet.
fn pictures(dir: &Path) -> anyhow::Result<()> {
    for (name, make) in [("concrete", concrete as fn() -> image::RgbaImage), ("steel", || steel(true)), ("plate", || steel(false)), ("rail", rail), ("handrail", handrail), ("lattice", lattice), ("brick", || bricks(true)), ("brick_wall", || bricks(false)), ("tiles", tiles), ("ceiling", ceiling), ("lamp", lit)] {
        let p = dir.join(format!("{PICTURE}{name}.png"));
        if !p.is_file() {
            make().save(&p)?;
        }
    }
    Ok(())
}

fn noise(x: i32, y: i32) -> f32 {
    let n = (x.wrapping_mul(374_761_393) ^ y.wrapping_mul(668_265_263)).wrapping_mul(1_274_126_177);
    ((n ^ (n >> 15)) & 0xff) as f32 / 255.0
}

/// Soft noise that repeats every 512 pixels.
fn soft(x: f32, y: f32, step: f32) -> f32 {
    let (u, v) = (x / step, y / step);
    let (i, j) = (u.floor(), v.floor());
    let (a, b) = (u - i, v - j);
    let (a, b) = (a * a * (3.0 - 2.0 * a), b * b * (3.0 - 2.0 * b));
    let n = (512.0 / step) as i32;
    let at = |di: i32, dj: i32| noise((i as i32 + di).rem_euclid(n), (j as i32 + dj).rem_euclid(n));
    (at(0, 0) * (1.0 - a) + at(1, 0) * a) * (1.0 - b) + (at(0, 1) * (1.0 - a) + at(1, 1) * a) * b
}

/// Concrete cast between boards, 4 m square.
fn concrete() -> image::RgbaImage {
    image::RgbaImage::from_fn(512, 512, |x, y| {
        let (fx, fy) = (x as f32, y as f32);
        let mut c = 0.63 + (soft(fx, fy, 128.0) - 0.5) * 0.10 + (soft(fx, fy, 32.0) - 0.5) * 0.06 + (noise(x as i32, y as i32) - 0.5) * 0.04;
        // (a joint every two metres, the boards' faint lines every quarter)
        if x % 256 < 2 || y % 256 < 2 {
            c -= 0.12;
        } else if y % 32 < 1 {
            c -= 0.03;
        }
        let px = |k: f32| ((c * k).clamp(0.0, 1.0) * 255.0) as u8;
        image::Rgba([px(1.0), px(0.985), px(0.95), 255])
    })
}

/// Painted steel, 2 m square; `web`: with a stiffening rib and its rivets every metre.
fn steel(web: bool) -> image::RgbaImage {
    image::RgbaImage::from_fn(512, 512, |x, y| {
        let (fx, fy) = (x as f32, y as f32);
        let mut k = 1.0 + (soft(fx, fy, 64.0) - 0.5) * 0.16 + (noise(x as i32, y as i32) - 0.5) * 0.05;
        let rust = ((soft(fx, fy, 32.0) * soft(fx + 91.0, fy + 37.0, 128.0)) - 0.52).max(0.0) * 3.0;
        // (along the road is down the picture)
        let r = y % 256;
        if web {
            if r < 14 {
                k *= if r < 3 { 1.25 } else if r > 11 { 0.6 } else { 1.06 };
            } else if (18..34).contains(&r) {
                let d = (((x % 32) as f32 - 16.0).powi(2) + (r as f32 - 26.0).powi(2)).sqrt();
                if d < 5.0 { k *= 1.2 - d * 0.06 } else if d < 6.5 { k *= 0.72 }
            }
        }
        let mix = |a: f32, b: f32| (((a * (1.0 - rust) + b * rust) * k).clamp(0.0, 1.0) * 255.0) as u8;
        image::Rgba([mix(0.33, 0.42), mix(0.41, 0.27), mix(0.38, 0.17), 255])
    })
}

/// A tunnel's wall: a dark foot, tiles grown grey and a band of colour. Across the picture: from
/// the foot up (5.7 m); down it: 4 m along the road.
fn tiles() -> image::RgbaImage {
    image::RgbaImage::from_fn(512, 512, |x, y| {
        let (fx, fy) = (x as f32, y as f32);
        let up = fx / 512.0 * (CEILING as f32 + 0.3) - 0.3;
        let dirt = (soft(fx, fy, 128.0) - 0.5) * 0.14 + (soft(fx, fy, 32.0) - 0.5) * 0.07 + (noise(x as i32, y as i32) - 0.5) * 0.03;
        let joint = x % 27 < 1 || y % 26 < 1;
        let (c, tint) = if up < 0.9 { (0.36, [1.0, 1.0, 0.98]) } else if up < 3.4 { (0.74 - (1.6 - up).max(0.0) * 0.12, [1.0, 0.99, 0.94]) } else if up < 3.65 { (0.52, [0.62, 0.86, 1.0]) } else { (0.58, [1.0, 0.99, 0.96]) };
        let c = c + dirt - if joint && (0.9..3.65).contains(&up) { 0.12 } else { 0.0 };
        let p = |k: f32| ((c * k).clamp(0.0, 1.0) * 255.0) as u8;
        image::Rgba([p(tint[0]), p(tint[1]), p(tint[2]), 255])
    })
}

/// A tunnel's ceiling: darker concrete, a joint every 4 m.
fn ceiling() -> image::RgbaImage {
    image::RgbaImage::from_fn(512, 512, |x, y| {
        let (fx, fy) = (x as f32, y as f32);
        let c = 0.40 + (soft(fx, fy, 128.0) - 0.5) * 0.12 + (soft(fx, fy, 32.0) - 0.5) * 0.06 + (noise(x as i32, y as i32) - 0.5) * 0.04 - if y < 4 { 0.14 } else { 0.0 };
        let p = |k: f32| ((c * k).clamp(0.0, 1.0) * 255.0) as u8;
        image::Rgba([p(1.0), p(0.98), p(0.94), 255])
    })
}

/// Bricks in courses: `along`, down the picture (a road type's strips, 2 m to it); else across it
/// (4 m to it, as a block's faces are laid).
fn bricks(along: bool) -> image::RgbaImage {
    image::RgbaImage::from_fn(512, 512, |x, y| {
        // (across the courses, along them; in metres)
        let m = if along { 2.0 } else { 4.0 } / 512.0;
        let (a, l) = if along { (x, y) } else { (511 - y, x) };
        let (up, run) = (a as f32 * m, l as f32 * m);
        let (tall, long) = (2.0 / 24.0, 0.25);
        let row = (up / tall) as i32;
        let at = run + if row % 2 == 0 { 0.0 } else { long * 0.5 };
        let (n, joint) = (((at / long) as i32).rem_euclid((if along { 2.0 } else { 4.0f32 } / long) as i32), up % tall < 0.012 || at % long < 0.012);
        let dirt = (soft(x as f32, y as f32, 128.0) - 0.5) * 0.16 + (noise(x as i32, y as i32) - 0.5) * 0.06;
        let own = (noise(n * 7 + 3, row * 13 + 5) - 0.5) * 0.22;
        let c = if joint { [0.60, 0.57, 0.52] } else { [0.56 + own, 0.31 + own * 0.6, 0.24 + own * 0.45] };
        image::Rgba([0, 1, 2, 3].map(|k| if k == 3 { 255 } else { ((c[k] + dirt).clamp(0.0, 1.0) * 255.0) as u8 }))
    })
}

/// The lattice of a high girder: posts every 4 m and a cross between them, of riveted bars.
/// Across the picture: from the lower chord up (4.35 m); down it: 4 m along the road.
fn lattice() -> image::RgbaImage {
    image::RgbaImage::from_fn(512, 512, |x, y| {
        let (u, v) = (x as f32 / 512.0, y as f32 / 512.0);
        let post = !(0.035..=0.965).contains(&v);
        let (d1, d2) = ((u - v).abs(), (u + v - 1.0).abs());
        let bar = |d: f32| d < 0.045;
        // (plates where the bars meet)
        let plate = (u - 0.5).abs() + (v - 0.5).abs() < 0.10 || (!(0.09..=0.91).contains(&u) && !(0.12..=0.88).contains(&v));
        let on = post || plate || bar(d1) || bar(d2);
        let edge = |d: f32| if d > 0.036 { 0.75 } else { 1.0 };
        let mut k = 1.0 + (soft(x as f32, y as f32, 64.0) - 0.5) * 0.2 + (noise(x as i32, y as i32) - 0.5) * 0.06;
        if !post && !plate { k *= if bar(d1) { edge(d1) } else { edge(d2) } }
        if (post || plate) && x % 24 < 5 && y % 24 < 5 { k *= 1.2 }
        let p = |c: f32| ((c * k).clamp(0.0, 1.0) * 255.0) as u8;
        image::Rgba([p(0.33), p(0.41), p(0.38), if on { 255 } else { 0 }])
    })
}

/// A handrail on a low wall: a post every two metres, two tubes. Across the picture: from its
/// foot up (0.45 m); down it: 2 m along the road.
fn handrail() -> image::RgbaImage {
    image::RgbaImage::from_fn(128, 512, |x, y| {
        let (up, along) = (x as f32 / 128.0 * 0.45, y as f32 / 512.0 * 2.0);
        let tube = [0.21f32, 0.41].iter().map(|c| (up - c).abs() / 0.035).fold(f32::MAX, f32::min);
        let post = along < 0.08;
        let c = if tube < 1.0 { 0.72 - tube * 0.22 } else { 0.5 };
        let p = |k: f32| ((c * k).clamp(0.0, 1.0) * 255.0) as u8;
        image::Rgba([p(0.97), p(1.0), p(1.0), if tube < 1.0 || post { 255 } else { 0 }])
    })
}

/// A lit lamp's glass.
fn lit() -> image::RgbaImage {
    image::RgbaImage::from_fn(32, 32, |x, y| { let e = x.min(y).min(31 - x).min(31 - y) < 3; image::Rgba(if e { [120, 122, 120, 255] } else { [255, 244, 214, 255] }) })
}

/// A railing: a post every two metres, a rail on top, one halfway and thin bars between.
/// Across the picture: from its foot up (1.05 m); down it: 2 m along the road.
fn rail() -> image::RgbaImage {
    image::RgbaImage::from_fn(256, 512, |x, y| {
        let (up, along) = (x as f32 / 256.0 * 1.05, y as f32 / 512.0 * 2.0);
        let post = along < 0.07;
        let bar = (along % 0.125) < 0.022 && up > 0.12;
        let line = up > 0.99 || (0.10..0.135).contains(&up);
        let on = post || line || bar;
        let c = if post { 0.36 } else if line { 0.44 } else { 0.40 } + (noise(x as i32, y as i32) - 0.5) * 0.04;
        let p = |k: f32| ((c * k).clamp(0.0, 1.0) * 255.0) as u8;
        image::Rgba([p(0.86), p(1.0), p(0.95), if on { 255 } else { 0 }])
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lane_count::{changed, Side};

    fn roots(tag: &str) -> (PathBuf, Roots, String) {
        let d = std::env::temp_dir().join(format!("om-bridge-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(d.join("content")).unwrap();
        std::fs::create_dir_all(d.join("omsi")).unwrap();
        let r = Roots { omsi: d.join("omsi"), content: d.join("content") };
        let tex = |n: &str, c: u8| { let p = d.join(n); image::RgbaImage::from_pixel(8, 8, image::Rgba([c, c, c, 255])).save(&p).unwrap(); p };
        let spec = crate::road_maker::RoadSpec { name: "Calle".into(), roadway_tex: tex("road.png", 80), footway_tex: tex("walk.png", 150), ..Default::default() };
        let rel = spec.write(&r.content).unwrap();
        (d, r, rel)
    }

    fn read(r: &Roots, rel: &str) -> Sli {
        Sli::from_bytes(&std::fs::read(omsi_cfg::resolve_path(&r.content, rel)).unwrap())
    }

    /// Whether from below, seen straight up at `x`, there is a face that shows itself.
    fn seen_from_below(s: &Sli, x: f64) -> bool {
        s.profiles.iter().any(|p| p.pts.windows(2).any(|w| w[0].x > w[1].x && w[1].x <= x && x <= w[0].x))
    }

    #[test]
    fn a_road_type_gets_a_deck_and_loses_it() {
        let (d, r, rel) = roots("deck");
        let plain = read(&r, &rel);
        for style in Style::ALL {
            let b = made(&r, &rel, Some(style)).unwrap();
            assert!(b.contains("_bridge_"), "{b}");
            assert_eq!(made(&r, &b, Some(style)).unwrap(), b, "already so");
            let s = read(&r, &b);
            let i = info(&r.content, &b).unwrap();
            assert_eq!(i.style, style);
            assert_eq!(s.paths.len(), plain.paths.len());
            for k in 0..40 {
                let x = i.lo + 0.05 + (i.hi - i.lo - 0.1) * k as f64 / 39.0;
                assert!(seen_from_below(&s, x), "{style:?}: open at {x}");
            }
            let low = s.profiles.iter().flat_map(|p| &p.pts).map(|q| q.h).fold(f64::MAX, f64::min);
            assert!((low + style.depth() - i.top).abs() < 1e-6 && (i.top - crate::sli::edit::surface_at(&s, 1.75)).abs() < 0.02, "{style:?} {low}");
            assert!(omsi_scenery::Spline::load(&omsi_cfg::resolve_path(&r.content, &b)).unwrap().profiles.len() > plain.profiles.len());
            assert_eq!(made(&r, &b, None).unwrap(), rel, "the road it was");
            // a lane more: the deck grows with it, and comes off it
            let (wide, m) = changed(&r, &b, Side::Right, true).unwrap();
            let j = info(&r.content, &wide).unwrap();
            assert!((j.hi - i.hi - m.by).abs() < 1e-6 && (j.lo - i.lo).abs() < 1e-6 && j.style == style, "{i:?} {j:?}");
            let off = made(&r, &wide, None).unwrap();
            assert!(info(&r.content, &off).is_none() && same(&read(&r, &off), &read(&r, &changed(&r, &rel, Side::Right, true).unwrap().0)), "{off}");
            // and another style in its place
            let other = Style::ALL.into_iter().find(|o| *o != style).unwrap();
            assert_eq!(made(&r, &b, Some(other)).unwrap(), made(&r, &rel, Some(other)).unwrap());
        }
        assert!(info(&r.content, &rel).is_none());
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn piers_and_abutments_are_whole_objects() {
        let (d, r, _) = roots("piers");
        for style in Style::ALL {
            for (wide, end) in [(6.0, false), (12.6, false), (24.0, false), (12.6, true)] {
                let s = Support::of(style, wide, end);
                let rel = s.file(&r.content).unwrap();
                let o = omsi_scenery::SceneryObject::load(&omsi_cfg::resolve_path(&r.content, &rel)).unwrap();
                assert!(o.absolute_height());
                let m = &s.source().model.parts[0].mesh;
                assert!(m.positions.iter().all(|p| p.x.abs() <= wide as f32 / 2.0 + 0.11 && (end || p.z <= -(style.depth() as f32) + 0.03)));
            }
        }
        let _ = std::fs::remove_dir_all(d);
    }
}
