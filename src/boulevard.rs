//! A boulevard put into a road: a strip between its two ways (or between the lanes of a one-way
//! street) with a kerb each side and grass, paving or brick on it. Any road type can be given
//! one; the new type is a file of its own in the content folder whose first line says of which
//! it was made, so that it can be changed or taken out again.

use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::busway::{keep, lanes_beside, middle, road_at, tex, KERB_HIGH, LANE_LEAST, LAST_LEAST};
use crate::i18n::tr;
use crate::install::Roots;
use crate::lane_count::Textures;
use crate::sli::{El, Height, Pnt, Profile, Sli};
use crate::surfaces;

/// What lies on it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Top {
    #[default]
    Grass,
    Paving,
    Brick,
    Concrete,
}

impl Top {
    pub const ALL: [Top; 4] = [Top::Grass, Top::Paving, Top::Brick, Top::Concrete];

    pub fn name(self) -> &'static str {
        match self {
            Top::Grass => tr("Grass", "Трава"),
            Top::Paving => tr("Paving slabs", "Paving slabs"),
            Top::Brick => tr("Red brick", "Red brick"),
            Top::Concrete => tr("Concrete", "Бетон"),
        }
    }

    /// Its picture, and how many metres of it there are in it.
    fn picture(self) -> (&'static str, f64) {
        match self {
            Top::Grass => ("om_bv_grass.png", 4.0),
            Top::Paving => ("om_paving.png", 2.4),
            Top::Brick => ("om_bv_brick.png", 1.6),
            Top::Concrete => ("om_bv_concrete.png", 3.0),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Paint {
    #[default]
    Plain,
    Yellow,
    White,
}

impl Paint {
    pub const ALL: [Paint; 3] = [Paint::Plain, Paint::Yellow, Paint::White];

    pub fn name(self) -> &'static str {
        match self {
            Paint::Plain => tr("Unpainted", "Unpainted"),
            Paint::Yellow => tr("Yellow", "Жёлтый"),
            Paint::White => tr("White", "Белый"),
        }
    }

    fn picture(self) -> &'static str {
        match self { Paint::Plain => "om_kerb.png", Paint::Yellow => "om_bv_kerb_yellow.png", Paint::White => "om_bv_kerb_white.png" }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Look {
    /// Kerbs and all (m).
    pub width: f64,
    pub top: Top,
    pub paint: Paint,
    /// How wide the stone along each side is (m): a cement edge with the grass between.
    #[serde(default = "stone")]
    pub border: f64,
    /// Whose room it takes.
    #[serde(default)]
    pub room: Room,
}

/// What a boulevard is made room from. No lane is ever taken away for it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Room {
    /// The lanes get narrower, down to what a bus needs; what is still missing the footways give.
    #[default]
    Lanes,
    /// The footways give it, down to what two people need; what is still missing the lanes.
    Footways,
    /// Neither: the street grows wider.
    Grow,
}

impl Room {
    pub const ALL: [Room; 3] = [Room::Lanes, Room::Footways, Room::Grow];

    pub fn name(self) -> &'static str {
        match self {
            Room::Lanes => tr("The lanes", "The lanes"),
            Room::Footways => tr("The footways", "The footways"),
            Room::Grow => tr("Neither: the street grows", "Neither: the street grows"),
        }
    }
}

/// The narrowest a footway is made for it, its kerb stone and all (m), and the stone, which
/// keeps its width.
const FOOT_LEAST: f64 = 1.2;
const FOOT_STONE: f64 = 0.3;

fn stone() -> f64 { 0.15 }

impl Look {
    /// (one of plain cement is of one piece)
    fn cement(&self) -> bool {
        self.paint == Paint::Plain && (self.top == Top::Concrete || self.border > 0.2)
    }

    /// The kerb's picture, how many metres of it across there are in it, and whether it is cement.
    pub(crate) fn kerb_picture(&self) -> (&'static str, f64, bool) {
        if self.cement() { ("om_bv_concrete.png", 3.0, true) } else { (self.paint.picture(), 0.5, false) }
    }

    pub(crate) fn top_picture(&self) -> (&'static str, f64) {
        self.top.picture()
    }
}

pub const BORDERS: std::ops::RangeInclusive<f64> = 0.10..=1.0;

impl Default for Look {
    fn default() -> Look {
        Look { width: 3.0, top: Top::Grass, paint: Paint::Plain, border: stone(), room: Room::Lanes }
    }
}

pub const WIDTHS: std::ops::RangeInclusive<f64> = 0.4..=15.0;

/// What is written in the first line of such a type.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Made {
    pub of: String,
    pub look: Look,
    pub left_hand: bool,
}

const TAG: &str = "openMapper boulevard: ";
const FOLDER: &str = "Splines\\openMapper\\Boulevard";

fn find(roots: &Roots, rel: &str) -> Option<std::path::PathBuf> {
    [&roots.content, &roots.omsi].iter().map(|r| omsi_cfg::resolve_path(r, rel)).find(|p| p.is_file())
}

pub fn is_one(rel: &str) -> bool {
    rel.replace('/', "\\").to_lowercase().starts_with(&format!("{}\\", FOLDER.to_lowercase()))
}

/// What a type with a boulevard was made from.
pub fn made(roots: &Roots, rel: &str) -> Option<Made> {
    if !is_one(rel) { return None }
    let text = omsi_cfg::vfs::read_text(&find(roots, rel)?).ok()?;
    serde_json::from_str(text.lines().next()?.trim().strip_prefix(TAG)?).ok()
}

/// Where the road parts: what lies left of the first is kept, and right of the second.
fn part(s: &Sli, left_hand: bool) -> Result<(f64, f64), String> {
    let mut cars: Vec<(f64, i32)> = s.paths.iter().filter(|p| p.kind == 0).map(|p| (p.x, p.dir)).collect();
    cars.sort_by(|a, b| a.0.total_cmp(&b.0));
    if cars.is_empty() { return Err(tr("This road has no lanes for cars", "У этой дороги нет полос для машин").into()) }
    let one_way = cars.iter().all(|c| c.1 == cars[0].1);
    if !one_way { return middle(s, left_hand).map(|m| (m.0, m.1)).map_err(|_| tr("A boulevard goes on a road with lanes for each way of its own", "A boulevard goes on a road with lanes for each way of its own").to_string()) }
    if cars.len() < 2 { return Err(tr("A one-way street needs two lanes for a boulevard between them", "A one-way street needs two lanes for a boulevard between them").into()) }
    // (the wider gap between two lanes, where there is one; else as many on each side)
    let gaps: Vec<f64> = cars.windows(2).map(|w| w[1].0 - w[0].0).collect();
    let usual = gaps.iter().copied().fold(f64::MAX, f64::min);
    if let Some(i) = (0..gaps.len()).find(|i| gaps[*i] > usual + 1.2 && gaps[*i] > 4.7) {
        let h = (usual / 2.0).clamp(1.35, 2.0);
        return Ok((cars[i].0 + h, cars[i + 1].0 - h));
    }
    let i = cars.len() / 2;
    let c = (cars[i - 1].0 + cars[i].0) / 2.0;
    Ok((c, c))
}

/// The road's section with the boulevard in it.
pub fn section(s: &Sli, look: &Look, left_hand: bool) -> Result<Sli, String> {
    let (a, b) = part(s, left_hand)?;
    if s.paths.iter().any(|p| p.kind == 2 && p.x > a - 1.5 && p.x < b + 1.5) {
        return Err(tr("There is a track in the middle of this road", "Посередине этой дороги проходит путь").into());
    }
    let ends = s.paths.iter().filter(|p| p.kind == 0).fold((f64::MAX, f64::MIN), |e, p| (e.0.min(p.x - p.width / 2.0), e.1.max(p.x + p.width / 2.0)));
    let (k0, k1) = crate::bay::roadway(&s.to_text()).map_or(ends, |r| ((r.0 as f64).min(ends.0), (r.1 as f64).max(ends.1)));
    let road = [road_at(s, a - 0.05), road_at(s, b + 0.05)].into_iter().flatten().fold(f64::MIN, f64::max);
    let road = if road > f64::MIN && road.abs() < 1.0 { road } else { 0.0 };
    let w = look.width.clamp(*WIDTHS.start(), *WIDTHS.end());
    let c = (a + b) / 2.0;
    let (el, er) = (c - w / 2.0, c + w / 2.0);
    let mut out = s.emptied();
    let mut paths = side(s, -1.0, -a, -el, -k0, look.room, &mut out);
    paths.extend(side(s, 1.0, b, er, k1, look.room, &mut out));
    paths.sort_by_key(|p| p.0);
    out.paths = paths.into_iter().map(|p| El::new(p.1)).collect();
    strip(&mut out, el, er, road, look);
    Ok(out)
}

/// One side of `s` (`sg` 1 right, -1 left; places outward from the middle): its roadway from `b`
/// to the kerb at `k` and its footway beyond laid in anew from `e` on, the room between taken as
/// `room` says, and put into `out`. Its paths with their numbers.
fn side(s: &Sli, sg: f64, b: f64, e: f64, k: f64, room: Room, out: &mut Sli) -> Vec<(usize, crate::sli::Path)> {
    let edge = s.profiles.iter().flat_map(|p| p.pts.iter()).map(|q| q.x * sg).chain(s.heights.iter().flat_map(|h| [h.x0 * sg, h.x1 * sg])).fold(k, f64::max);
    let (n, lane) = lanes_beside(s, sg, b);
    let least = (if n > 1 { LANE_LEAST } else { LAST_LEAST } / lane).min(1.0);
    let need = e - b;
    let (from_road, from_foot) = ((k - b) * (1.0 - least), (edge - k - FOOT_LEAST).max(0.0));
    let (road, foot) = match room {
        // (a strip narrower than the one there was: the lanes get the room, the kerbs stay)
        Room::Lanes | Room::Footways if need <= 0.0 => (need, 0.0),
        Room::Lanes => { let r = need.min(from_road); (r, (need - r).min(from_foot)) }
        Room::Footways => { let f = need.min(from_foot); ((need - f).min(from_road), f) }
        Room::Grow => (0.0, 0.0),
    };
    let scale = (k - b - road) / (k - b).max(0.1);
    let kerb = e + k - b - road;
    let inner = k + FOOT_STONE;
    let press = if foot > 0.0 { (edge - inner - foot) / (edge - inner) } else { 1.0 };
    let to = |x: f64| {
        let x = x * sg;
        (if x <= k { e + (x - b) * scale } else if x <= inner { kerb + x - k } else { kerb + FOOT_STONE + (x - inner) * press }) * sg
    };
    let mut part = s.emptied();
    let paths = if sg > 0.0 { keep(s, b, 1e6, 0.0, &mut part) } else { keep(s, -1e6, -b, 0.0, &mut part) };
    for mut p in std::mem::take(&mut part.profiles) {
        // (slabs keep their size: a narrower footway has fewer of them)
        if press < 1.0 && p.pts.iter().all(|q| q.x * sg > k - 0.01) {
            let was: Vec<(f64, f64)> = p.pts.iter().map(|q| (q.x, q.u)).collect();
            let from = if (was[0].0 * sg) <= was[was.len() - 1].0 * sg { 0 } else { was.len() - 1 };
            let mut u = was[from].1;
            let mut i = from;
            for _ in 1..was.len() {
                let j = if from == 0 { i + 1 } else { i - 1 };
                let wide = (was[j].0 - was[i].0).abs();
                let f = if wide > 1e-6 { (to(was[j].0) - to(was[i].0)).abs() / wide } else { 1.0 };
                u += (was[j].1 - was[i].1) * f;
                p.v.pts[j].u = u;
                i = j;
            }
        }
        // (the bend beside the stone needs a point of its own)
        let mut pts: Vec<Pnt> = Vec::new();
        for q in &p.pts {
            if let Some(l) = pts.last().copied() {
                let (x0, x1) = (l.x * sg, q.x * sg);
                for at in if x0 < x1 { [k, inner] } else { [inner, k] } {
                    if at > x0.min(x1) + 1e-4 && at < x0.max(x1) - 1e-4 {
                        let t = (at - x0) / (x1 - x0);
                        pts.push(Pnt { x: at * sg, h: l.h + (q.h - l.h) * t, u: l.u + (q.u - l.u) * t, v: l.v + (q.v - l.v) * t });
                    }
                }
            }
            pts.push(*q);
        }
        pts.dedup_by(|a, b| (a.x - b.x).abs() < 1e-9 && (a.h - b.h).abs() < 1e-9 && (a.u - b.u).abs() < 1e-9);
        pts.iter_mut().for_each(|q| q.x = to(q.x));
        p.v.pts = pts;
        out.profiles.push(p);
    }
    for mut h in std::mem::take(&mut part.heights) {
        (h.v.x0, h.v.x1) = (to(h.x0), to(h.x1));
        out.heights.push(h);
    }
    for mut h in std::mem::take(&mut part.holes) {
        h.v.pts.iter_mut().for_each(|q| q[0] = to(q[0]));
        out.holes.push(h);
    }
    paths.into_iter().map(|(i, p)| {
        let w = if p.x * sg <= k { scale.min(1.0) } else { press };
        (i, crate::sli::Path { x: to(p.x), width: p.width * w, ..p })
    }).collect()
}

/// The strip itself over the roadway at `h`: a kerb each side, and its top.
fn strip(s: &mut Sli, x0: f64, x1: f64, h: f64, look: &Look) {
    let stone = look.border.clamp(*BORDERS.start(), *BORDERS.end()).min((x1 - x0) * 0.4);
    let top = h + KERB_HIGH;
    let cement = look.cement();
    let t = tex(s, if cement { "om_bv_concrete.png" } else { look.paint.picture() }, None);
    let long = if cement { 3.0 } else { 0.5 };
    // (each kerb's face to its road and its top, the picture laid from the foot up)
    for (foot, inner) in [(x0, x0 + stone), (x1, x1 - stone)] {
        let v = 1.0 / if cement { 3.0 } else { 2.0 };
        // (a painted stone wider than its picture has its last stretch drawn out)
        let mut pts = vec![Pnt { x: foot, h: h - 0.02, u: 0.0, v }, Pnt { x: foot, h: top, u: (KERB_HIGH + 0.02) / long, v }, Pnt { x: inner, h: top, u: (KERB_HIGH + 0.02 + if cement { stone } else { stone.min(0.30) }) / long, v }];
        if foot > inner { pts.reverse() }
        s.profiles.push(El::new(Profile { tex: t, pts }));
        s.heights.push(El::new(Height { x0: foot.min(inner), x1: foot.max(inner), h0: top, h1: top }));
    }
    let (name, per) = look.top.picture();
    let t = tex(s, name, None);
    let (a, b) = (x0 + stone, x1 - stone);
    // (earth lies a little higher in the middle)
    let up = if look.top == Top::Grass { (0.02 * (b - a)).min(0.07) } else { 0.0 };
    let p = |x: f64, h: f64| Pnt { x, h, u: (x - a) / per, v: 1.0 / per };
    let c = (a + b) / 2.0;
    if up > 0.005 {
        s.profiles.push(El::new(Profile { tex: t, pts: vec![p(a, top), p(c, top + up), p(b, top)] }));
        s.heights.push(El::new(Height { x0: a, x1: c, h0: top, h1: top + up }));
        s.heights.push(El::new(Height { x0: c, x1: b, h0: top + up, h1: top }));
    } else {
        s.profiles.push(El::new(Profile { tex: t, pts: vec![p(a, top), p(b, top)] }));
        s.heights.push(El::new(Height { x0: a, x1: b, h0: top, h1: top }));
    }
}

/// The raised strip between a type's lanes: from, to, and how high it stands over the roadway.
pub fn island(s: &Sli) -> Option<(f64, f64, f64)> {
    let mut cars: Vec<f64> = s.paths.iter().filter(|p| p.kind == 0).map(|p| p.x).collect();
    cars.sort_by(f64::total_cmp);
    let road = s.heights.iter().map(|h| h.h0.min(h.h1)).fold(f64::MAX, f64::min);
    cars.windows(2).filter_map(|w| {
        let up: Vec<&El<Height>> = s.heights.iter().filter(|h| h.x0.min(h.x1) > w[0] && h.x0.max(h.x1) < w[1] && h.h0.min(h.h1) > road + 0.05).collect();
        let lo = up.iter().map(|h| h.x0.min(h.x1)).fold(f64::MAX, f64::min);
        let hi = up.iter().map(|h| h.x0.max(h.x1)).fold(f64::MIN, f64::max);
        let top = up.iter().map(|h| h.h0.max(h.h1)).fold(f64::MIN, f64::max);
        (hi - lo > 0.3).then_some((lo, hi, top - road))
    }).max_by(|a, b| (a.1 - a.0).total_cmp(&(b.1 - b.0)))
}

/// The type `rel` with a boulevard (one that has one already gets this one in its place):
/// its relative path, written the first time.
pub fn make(roots: &Roots, rel: &str, look: &Look, left_hand: bool) -> anyhow::Result<String> {
    anyhow::ensure!(!crate::busway::is_busway(rel), tr("Take the bus corridor off this road first", "Take the bus corridor off this road first"));
    if let Some(m) = made(roots, rel) { return make(roots, &m.of, look, m.left_hand) }
    let from = find(roots, rel).ok_or_else(|| anyhow::anyhow!("{rel} is not installed"))?;
    let s = Sli::from_bytes(&std::fs::read(&from)?);
    let p = section(&s, look, left_hand).map_err(|e| anyhow::anyhow!(e))?;
    let dir = omsi_cfg::resolve_path(&roots.content, FOLDER);
    let tex_dir = dir.join("texture");
    std::fs::create_dir_all(&tex_dir)?;
    let textures = Textures::of(roots, &from);
    for t in &s.textures { textures.bring(t.name(), &tex_dir) }
    pictures(&tex_dir, look)?;
    let stem = crate::editable::safe_name(&Path::new(&rel.replace('\\', "/")).file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| "road".into()));
    let mut lines: Vec<String> = p.to_text().replace("\r\n", "\n").lines().map(str::to_string).collect();
    let more = format!("+ {} {:.1} m", tr("Boulevard", "Boulevard"), look.width);
    if let Some(i) = lines.iter().position(|l| l.trim().eq_ignore_ascii_case("[friendlyname]")).filter(|i| i + 1 < lines.len()) {
        lines[i + 1] = format!("{} {more}", lines[i + 1].trim());
    } else {
        lines.splice(0..0, ["[friendlyname]".to_string(), format!("{stem} {more}"), String::new()]);
    }
    let what = Made { of: rel.to_string(), look: *look, left_hand };
    let text = format!("{TAG}{}\n\n{}\n", serde_json::to_string(&what)?, lines.join("\n"));
    let bytes = omsi_cfg::encode_text(&text.replace('\n', "\r\n"));
    let key = format!("{:.0}{}{}{}", look.width * 10.0, ["g", "p", "b", "c"][look.top as usize], ["", "y", "w"][look.paint as usize], ["", "f", "r"][look.room as usize]) + &if (look.border - stone()).abs() > 0.005 { format!("e{:.0}", look.border * 100.0) } else { String::new() };
    for n in 0..60u8 {
        let name = format!("{stem}_bv{key}{}", if n == 0 { String::new() } else { format!("_v{n}") });
        let path = dir.join(format!("{name}.sli"));
        let rel = format!("{FOLDER}\\{name}.sli");
        match std::fs::read(&path) {
            Ok(b) if b == bytes => return Ok(rel),
            // (the same one named in another language)
            Ok(b) if omsi_cfg::decode_text(&b).lines().next() == text.lines().next() && Sli::from_bytes(&b).profiles.len() == p.profiles.len() => return Ok(rel),
            Ok(_) => continue,
            Err(_) => {
                crate::hot::own_change();
                crate::doc::safe::write_atomic(&path, &bytes)?;
                return Ok(rel);
            }
        }
    }
    anyhow::bail!("too many road types called {stem}")
}

// ---------------------------------------------------------------------------------- pictures

pub(crate) fn pictures(dir: &Path, look: &Look) -> anyhow::Result<()> {
    if look.border > 0.2 { surfaces::keep(dir, "om_bv_concrete.png", || surfaces::paint(1024, 1024, |u, v| (surfaces::concrete_at(u, v, 53), 1.0)))? }
    match look.top {
        Top::Grass => surfaces::keep(dir, "om_bv_grass.png", || grass(51))?,
        Top::Paving => surfaces::keep(dir, "om_paving.png", || surfaces::paving(11))?,
        Top::Brick => surfaces::keep(dir, "om_bv_brick.png", || brick(52))?,
        Top::Concrete => surfaces::keep(dir, "om_bv_concrete.png", || surfaces::paint(1024, 1024, |u, v| (surfaces::concrete_at(u, v, 53), 1.0)))?,
    }
    match look.paint {
        Paint::Plain => surfaces::keep(dir, "om_kerb.png", || surfaces::kerbstone(12)),
        Paint::Yellow => surfaces::keep(dir, "om_bv_kerb_yellow.png", || painted([0.90, 0.66, 0.10], 54)),
        Paint::White => surfaces::keep(dir, "om_bv_kerb_white.png", || painted([0.88, 0.87, 0.83], 55)),
    }
}

/// Mown grass: blades of many greens, dry patches, a little bare earth. Three metres of it.
fn grass(seed: u32) -> image::RgbaImage {
    surfaces::paint(1024, 1024, |u, v| {
        let blade = surfaces::blots(u, v, 330, 330, seed) * 0.45 + surfaces::blots(u, v, 150, 260, seed + 1) * 0.35 + surfaces::blots(u, v, 260, 120, seed + 2) * 0.20;
        let tuft = surfaces::cloud(u, v, 22, 3, seed + 3);
        // (nothing in it stands out: it is laid many times over beside itself)
        let dry = surfaces::cloud(u, v, 9, 4, seed + 4);
        let bare = surfaces::blots(u, v, 46, 46, seed + 5);
        let mut c = surfaces::mix([0.20, 0.28, 0.10], [0.48, 0.55, 0.25], blade * 0.8 + tuft * 0.3 - 0.06);
        c = surfaces::mix(c, [0.55, 0.53, 0.29], ((dry - 0.45) * 1.6).clamp(0.0, 0.35) * (0.6 + blade * 0.6));
        c = surfaces::mix(c, [0.40, 0.33, 0.22], ((bare - 0.80) * 3.0).clamp(0.0, 0.35));
        (c, 1.0)
    })
}

/// Red pavers in a running bond, 20 by 10 cm, sand between them, worn. 1.6 m of them.
fn brick(seed: u32) -> image::RgbaImage {
    surfaces::paint(1024, 1024, |u, v| {
        let row = (v * 16.0).floor();
        let x = u * 8.0 + if row.rem_euclid(2.0) < 1.0 { 0.0 } else { 0.5 };
        let i = x.floor().rem_euclid(8.0);
        let (fx, fy) = (x.fract(), (v * 16.0).fract());
        // (its own shade)
        let own = surfaces::blots((i + 0.001) / 8.0, (row + 0.001) / 16.0, 8, 16, seed);
        let own2 = surfaces::blots((i + 0.001) / 8.0, (row + 0.001) / 16.0, 8, 16, seed + 9);
        let grain = surfaces::blots(u, v, 230, 230, seed + 1) - 0.5;
        let dirt = surfaces::cloud(u, v, 4, 5, seed + 2);
        let c = surfaces::mix([0.42, 0.20, 0.15], [0.60, 0.34, 0.26], own);
        let c = surfaces::mix(c, [0.45, 0.36, 0.32], own2 * 0.45).map(|c| c * (1.0 + grain * 0.22));
        let c = surfaces::mix(c, [0.32, 0.27, 0.23], ((dirt - 0.46) * 2.2).clamp(0.0, 0.6));
        // (joints 7 mm wide)
        let edge = (fx.min(1.0 - fx) * 200.0).min(fy.min(1.0 - fy) * 100.0);
        let joint = (1.0 - (edge - 2.0) / 2.6).clamp(0.0, 1.0);
        (surfaces::mix(c, [0.33, 0.29, 0.24], joint * 0.85), 1.0)
    })
}

/// A kerb stone painted, the paint worn through at its edge and in spots.
fn painted(rgb: [f32; 3], seed: u32) -> image::RgbaImage {
    let stone = surfaces::kerbstone(12);
    let (w, h) = stone.dimensions();
    surfaces::paint(w, h, |u, v| {
        let p = stone.get_pixel(((u * w as f32) as u32).min(w - 1), ((v * h as f32) as u32).min(h - 1)).0;
        let under = [p[0], p[1], p[2]].map(|c| c as f32 / 255.0);
        let light = (under[0] + under[1] + under[2]) / 3.0;
        let worn = surfaces::cloud(u, v, 5, 5, seed) * 0.7 + surfaces::blots(u, v, 60, 60, seed + 1) * 0.3;
        // (the arris, where tyres and shoes go)
        let arris = (1.0 - ((u - 0.34).abs() / 0.03)).clamp(0.0, 1.0) * 0.10;
        let off = ((worn + arris - 0.60) * 12.0).clamp(0.0, 1.0);
        (surfaces::mix(rgb.map(|c| c * (0.72 + light * 0.45)), under, off), 1.0)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dir(tag: &str) -> (std::path::PathBuf, Roots) {
        let d = std::env::temp_dir().join(format!("om-bv-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(d.join("content")).unwrap();
        std::fs::create_dir_all(d.join("omsi")).unwrap();
        let r = Roots { omsi: d.join("omsi"), content: d.join("content") };
        (d, r)
    }

    fn road(d: &Path, r: &Roots, name: &str, lanes: (u8, u8)) -> String {
        let t = |n: &str, c: u8| { let p = d.join(n); image::RgbaImage::from_pixel(32, 32, image::Rgba([c, c, c, 255])).save(&p).unwrap(); p };
        crate::road_maker::RoadSpec { name: name.into(), lanes_fwd: lanes.0, lanes_back: lanes.1, roadway_tex: t("road.png", 80), footway_tex: t("walk.png", 150), ..Default::default() }.write(&r.content).unwrap()
    }

    fn read(r: &Roots, rel: &str) -> Sli {
        Sli::from_bytes(&std::fs::read(find(r, rel).unwrap()).unwrap())
    }

    fn cars(s: &Sli) -> Vec<(i64, i32)> {
        let mut v: Vec<(i64, i32)> = s.paths.iter().filter(|p| p.kind == 0).map(|p| ((p.x * 100.0).round() as i64, p.dir)).collect();
        v.sort();
        v
    }

    /// Something to stand on everywhere across, and to see.
    fn whole(s: &Sli) {
        let lo = s.heights.iter().map(|h| h.x0.min(h.x1)).fold(f64::MAX, f64::min);
        let hi = s.heights.iter().map(|h| h.x0.max(h.x1)).fold(f64::MIN, f64::max);
        let mut x = lo + 0.02;
        while x < hi - 0.02 {
            assert!(s.heights.iter().any(|h| h.x0.min(h.x1) <= x + 1e-6 && x <= h.x0.max(h.x1) + 1e-6), "no ground at {x}");
            assert!(s.profiles.iter().any(|p| p.pts.windows(2).any(|w| (w[0].x - w[1].x).abs() > 1e-6 && w[0].x.min(w[1].x) <= x + 1e-6 && x <= w[0].x.max(w[1].x) + 1e-6)), "a gap at {x}");
            x += 0.05;
        }
    }

    #[test]
    fn a_street_gets_a_boulevard_and_gives_it_back() {
        let (d, r) = dir("street");
        let rel = road(&d, &r, "Calle", (1, 1));
        let grow = Look { room: Room::Grow, ..Default::default() };
        assert_eq!(cars(&read(&r, &make(&r, &rel, &grow, false).unwrap())), [(-325, 1), (325, 0)], "each lane a metre and a half out");
        let bv = make(&r, &rel, &Look::default(), false).unwrap();
        let s = read(&r, &bv);
        // the street is as wide as it was
        let edges = |s: &Sli| s.heights.iter().flat_map(|h| [h.x0, h.x1]).fold((f64::MAX, f64::MIN), |e, x| (e.0.min(x), e.1.max(x)));
        let was = read(&r, &rel);
        assert!((edges(&s).0 - edges(&was).0).abs() < 1e-3 && (edges(&s).1 - edges(&was).1).abs() < 1e-3, "{:?} {:?}", edges(&s), edges(&was));
        assert_eq!(cars(&s).len(), 2);
        // the footways alone give theirs first
        let f = read(&r, &make(&r, &rel, &Look { width: 1.6, room: Room::Footways, ..Default::default() }, false).unwrap());
        assert_eq!(cars(&f), [(-255, 1), (255, 0)]);
        assert!((edges(&f).1 - edges(&was).1).abs() < 1e-3);
        whole(&f);
        let (lo, hi, up) = island(&s).unwrap();
        assert!((lo + 1.5).abs() < 1e-3 && (hi - 1.5).abs() < 1e-3 && up > 0.14, "{lo} {hi} {up}");
        whole(&s);
        // seen from above and from the lanes: its faces look up and out
        assert!(omsi_scenery::Spline::load(&find(&r, &bv).unwrap()).unwrap().profiles.len() > 5);
        assert_eq!(made(&r, &bv).unwrap().of, rel);
        // the same again is the same file; another one is made from the street, not from it
        assert_eq!(make(&r, &bv, &Look::default(), false).unwrap(), bv);
        let wide = make(&r, &bv, &Look { width: 5.0, top: Top::Brick, paint: Paint::Yellow, room: Room::Grow, ..Default::default() }, false).unwrap();
        assert_eq!(cars(&read(&r, &wide)), [(-425, 1), (425, 0)]);
        assert_eq!(made(&r, &wide).unwrap().of, rel);
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn a_thin_one_of_cement_and_one_with_grass_in_its_middle() {
        let (d, r) = dir("thin");
        let rel = road(&d, &r, "Calle", (2, 2));
        for (look, want) in [(Look { width: 0.6, top: Top::Concrete, ..Default::default() }, 0.6), (Look { width: 1.2, border: 0.3, ..Default::default() }, 1.2)] {
            let bv = make(&r, &rel, &look, false).unwrap();
            let s = read(&r, &bv);
            let (lo, hi, up) = island(&s).unwrap();
            assert!((hi - lo - want).abs() < 1e-3 && up > 0.14);
            whole(&s);
            assert_eq!(made(&r, &bv).unwrap().look, look);
            let of = |x: f64| s.profiles.iter().filter(|p| p.pts.iter().map(|q| q.x).fold(f64::MAX, f64::min) < x && p.pts.iter().map(|q| q.x).fold(f64::MIN, f64::max) > x && p.pts[0].h > 0.1).map(|p| s.textures[p.tex].name().to_string()).next().unwrap();
            assert_eq!(of(0.01), if look.top == Top::Grass { "om_bv_grass.png" } else { "om_bv_concrete.png" });
        }
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn an_avenue_makes_room_without_touching_its_footways() {
        let (d, r) = dir("avenue");
        let rel = road(&d, &r, "Avenida", (3, 3));
        let before = read(&r, &rel);
        let bv = make(&r, &rel, &Look { width: 2.4, ..Default::default() }, false).unwrap();
        let s = read(&r, &bv);
        let kerbs = |s: &Sli| crate::bay::roadway(&s.to_text()).unwrap();
        assert!((kerbs(&before).0 - kerbs(&s).0).abs() < 0.05 && (kerbs(&before).1 - kerbs(&s).1).abs() < 0.05, "{:?} {:?}", kerbs(&before), kerbs(&s));
        assert_eq!(cars(&s).len(), 6, "no lane is lost");
        whole(&s);
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn a_one_way_street_is_parted_between_its_lanes() {
        let (d, r) = dir("oneway");
        let rel = road(&d, &r, "Mano", (3, 0));
        let bv = make(&r, &rel, &Look { width: 4.5, ..Default::default() }, false).unwrap();
        let s = read(&r, &bv);
        assert!(cars(&s).iter().all(|c| c.1 == 0) && cars(&s).len() == 3);
        let (lo, hi, _) = island(&s).unwrap();
        assert!((hi - lo - 4.5).abs() < 1e-3);
        let left = cars(&s).iter().filter(|c| (c.0 as f64) < lo * 100.0).count();
        assert_eq!(left, 1);
        whole(&s);
        let one = road(&d, &r, "Una", (1, 0));
        assert!(make(&r, &one, &Look::default(), false).is_err(), "one lane cannot be parted");
        let _ = std::fs::remove_dir_all(d);
    }
}
