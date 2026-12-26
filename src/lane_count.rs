//! A road type with a lane more or a lane less on one side: the way a street becomes an avenue.
//! Any `.sli` can be given one (OMSI 2's, an add-on's, one made here). The roadway is opened
//! along the middle of its outer lane, a lane's width of the same asphalt is put in and what
//! lies past it - kerb, footway, verge, its own lane for people - moves out; the line between
//! the two lanes is the one the road has already, or a dashed one where its roadway has lines.
//! Taking one away closes the roadway over it the same way. The new type is a file of its own
//! in the content folder, named by its lanes; put back as it was, a road has its old type again.

use std::path::{Path, PathBuf};

use crate::install::Roots;
use crate::sli::{El, Height, Path as LanePath, Pnt, Profile, Sli, Texture};

/// Which side of the road's own way a lane is put in or taken from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    Right,
    Left,
}

impl Side {
    pub fn other(self) -> Side {
        match self {
            Side::Right => Side::Left,
            Side::Left => Side::Right,
        }
    }
}

/// Why a road cannot have it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Why {
    /// No lane for cars.
    NoLanes,
    /// The only lane of its way.
    LastLane,
    /// As many as fit.
    Enough,
}

impl Why {
    pub fn text(self) -> &'static str {
        use crate::i18n::tr;
        match self {
            Why::NoLanes => tr("This road has no lanes for cars", "У этой дороги нет полос для машин"),
            Why::LastLane => tr("That is the only lane of its way", "Это единственная полоса в этом направлении"),
            Why::Enough => tr("No more lanes fit on a road", "Больше полос на дороге не помещается"),
        }
    }
}

/// A change made to a type: how far what lay past the lane moved out (in, below nothing) and
/// from where across the road, the lane's number when one went.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Moved {
    pub by: f64,
    pub from: f64,
    pub gone: Option<usize>,
}

const MOST: usize = 8;
const EPS: f64 = 1e-6;

/// The cars' lanes: number, across place (outward from the middle of the road on `side`), its
/// place in that order the outermost first.
fn cars(s: &Sli, sign: f64) -> Vec<(usize, f64)> {
    let mut v: Vec<(usize, f64)> = s.paths.iter().enumerate().filter(|(_, p)| p.kind == 0).map(|(i, p)| (i, p.x * sign)).collect();
    v.sort_by(|a, b| b.1.total_cmp(&a.1));
    v
}

fn sign(side: Side) -> f64 {
    if side == Side::Right { 1.0 } else { -1.0 }
}

/// How wide the lane put in beside the outer one is.
fn lane_width(s: &Sli, cars: &[(usize, f64)]) -> f64 {
    let own = s.paths[cars[0].0].width / 0.9;
    let next = cars.get(1).map(|n| cars[0].1 - n.1).filter(|d| (2.4..=4.2).contains(d));
    next.unwrap_or(own).clamp(2.7, 4.0)
}

/// The texture's place at `x` (outward) on a strip, held at its ends.
fn u_at(pts: &[Pnt], sign: f64, x: f64) -> f64 {
    let mut near = (f64::MAX, 0.0);
    for w in pts.windows(2) {
        let (a, b) = (w[0].x * sign, w[1].x * sign);
        if (b - a).abs() < EPS {
            continue;
        }
        let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
        let off = (a + (b - a) * t - x).abs();
        if off < near.0 {
            near = (off, w[0].u + (w[1].u - w[0].u) * t);
        }
    }
    near.1
}

/// The point of a strip where it passes `x` (outward): the piece it is on, and the point.
fn cut(pts: &[Pnt], sign: f64, x: f64) -> Option<(usize, Pnt)> {
    pts.windows(2).enumerate().find_map(|(i, w)| {
        let (a, b) = (w[0].x * sign, w[1].x * sign);
        let inside = (a + EPS < x && x < b - EPS) || (b + EPS < x && x < a - EPS) || ((a - x).abs() <= EPS && i > 0) || ((b - x).abs() <= EPS && i + 2 < pts.len() && (a - b).abs() > EPS);
        if !inside || (b - a).abs() < EPS {
            return None;
        }
        let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
        let mix = |p: f64, q: f64| p + (q - p) * t;
        Some((i, Pnt { x: x * sign, h: mix(w[0].h, w[1].h), u: mix(w[0].u, w[1].u), v: mix(w[0].v, w[1].v) }))
    })
}

/// A lane more on `side`. `dash`: the texture (its name) a dashed line between the lanes is
/// drawn with where the road has none to copy, 9 m of road to the picture; none: no line.
pub fn widen(s: &mut Sli, side: Side, dash: Option<&str>) -> Result<Moved, Why> {
    let sg = sign(side);
    let cars = cars(s, sg);
    let (outer, p) = *cars.first().ok_or(Why::NoLanes)?;
    if cars.len() >= MOST {
        return Err(Why::Enough);
    }
    let w = lane_width(s, &cars);
    let a = w / 4.0;
    // (the line between it and the next lane of the same way, to be had again)
    let line = cars.get(1).filter(|n| s.paths[n.0].dir == s.paths[outer].dir && p - n.1 < 4.6).map(|n| (p + n.1) / 2.0);
    // (the roadway: the lowest strip across the lane, drawn first of its height)
    let road = (0..s.profiles.len()).filter_map(|i| cut(&s.profiles[i].pts, sg, p).map(|c| (i, c.1.h))).min_by(|x, y| x.1.total_cmp(&y.1)).map(|r| r.0);
    let mut out: Vec<El<Profile>> = Vec::with_capacity(s.profiles.len() + 2);
    let mut dash_ix = None;
    for (i, el) in std::mem::take(&mut s.profiles).into_iter().enumerate() {
        let shift = |q: &Pnt| Pnt { x: if q.x * sg > p + EPS { q.x + w * sg } else { q.x }, ..*q };
        let Some((n, at)) = cut(&el.pts, sg, p) else {
            let mut el = el;
            if el.pts.iter().any(|q| q.x * sg > p + EPS) {
                el.v.pts = el.pts.iter().map(shift).collect();
            }
            out.push(el);
            continue;
        };
        // the same asphalt there and back, so the picture runs on through both joints
        let outward = el.pts[n].x * sg < el.pts[n + 1].x * sg;
        let pt = |x: f64, u: f64| Pnt { x: (p + x) * sg, u, ..at };
        let (ua, ub) = (u_at(&el.pts, sg, p + a), u_at(&el.pts, sg, p - a));
        let head: Vec<Pnt> = el.pts[..=n].iter().filter(|q| (q.x - at.x).abs() > EPS).map(shift).collect();
        let tail: Vec<Pnt> = el.pts[n + 1..].iter().filter(|q| (q.x - at.x).abs() > EPS).map(shift).collect();
        let mid = 2.0 * a;
        let mark = (Some(i) == road).then(|| line.map(|l| (0.2, el.tex, u_at(&el.pts, sg, l - 0.2), u_at(&el.pts, sg, l + 0.2), at.v)).or_else(|| dash.map(|d| { let t = *dash_ix.get_or_insert_with(|| s.textures.iter().position(|t| t.name().eq_ignore_ascii_case(d)).unwrap_or_else(|| { s.textures.push(El::new(Texture::new(d))); s.textures.len() - 1 })); (0.08, t, 0.0, 1.0, 1.0 / 9.0) }))).flatten();
        let mut inner = vec![pt(0.0, at.u), pt(a, ua)];
        let mut outer = vec![pt(3.0 * a, ub), pt(4.0 * a, at.u)];
        if let Some((half, tex, u0, u1, v)) = mark {
            inner.push(pt(mid - half, at.u + (ua - at.u) * half / a));
            outer.insert(0, pt(mid + half, at.u + (ub - at.u) * half / a));
            let line = vec![Pnt { v, ..pt(mid - half, u0) }, Pnt { v, ..pt(mid + half, u1) }];
            let strip = |mut v: Vec<Pnt>, turn: bool| { if turn { v.reverse(); } v };
            // (the strip in its own order: inward part first or last)
            let (mut first, mut last) = if outward { (head.clone(), tail.clone()) } else { (tail.iter().rev().copied().collect(), head.iter().rev().copied().collect()) };
            first.extend(inner);
            outer.append(&mut last);
            let tex_of = el.tex;
            // (in the order the strip runs)
            let mut el = el;
            let (a, b) = (strip(first, !outward), strip(outer, !outward));
            let (a, b) = if outward { (a, b) } else { (b, a) };
            el.v.pts = a;
            out.push(el);
            out.push(El::new(Profile { tex, pts: strip(line, !outward) }));
            out.push(El::new(Profile { tex: tex_of, pts: b }));
        } else {
            inner.append(&mut outer);
            if !outward {
                inner.reverse();
            }
            let mut el = el;
            el.v.pts = head.into_iter().chain(inner).chain(tail).collect();
            out.push(el);
        }
    }
    s.profiles = out;
    for h in &mut s.heights {
        let (lo, hi) = (h.x0.min(h.x1) * sg, h.x0.max(h.x1) * sg);
        let (lo, hi) = (lo.min(hi), lo.max(hi));
        if lo > p - EPS {
            h.v.x0 += w * sg;
            h.v.x1 += w * sg;
        } else if hi > p + EPS {
            // (level across the lane put in: only a cambered one changes its slope a little)
            if h.x0 * sg > h.x1 * sg { h.v.x0 += w * sg } else { h.v.x1 += w * sg }
        }
    }
    for q in &mut s.paths {
        if q.x * sg > p + EPS {
            q.v.x += w * sg;
        }
    }
    for hole in &mut s.holes {
        for q in &mut hole.v.pts {
            if q[0] * sg > p + EPS {
                q[0] += w * sg;
            }
        }
    }
    // (at the end, so the lanes keep their numbers: maps name them by those)
    let new = LanePath { x: (p + w) * sg, ..s.paths[outer].v.clone() };
    s.paths.push(El::new(new));
    Ok(Moved { by: w, from: p, gone: None })
}

/// The outer lane of `side` taken away.
pub fn narrow(s: &mut Sli, side: Side) -> Result<Moved, Why> {
    let sg = sign(side);
    let cars = cars(s, sg);
    let (outer, p) = *cars.first().ok_or(Why::NoLanes)?;
    let &(inner, q) = cars.get(1).ok_or(Why::LastLane)?;
    if s.paths[inner].dir != s.paths[outer].dir || p - q > 4.6 || p - q < 1.5 {
        return Err(Why::LastLane);
    }
    let w = p - q;
    let mut out: Vec<El<Profile>> = Vec::with_capacity(s.profiles.len());
    for el in std::mem::take(&mut s.profiles) {
        let xs = || el.pts.iter().map(|x| x.x * sg);
        let (lo, hi) = (xs().fold(f64::MAX, f64::min), xs().fold(f64::MIN, f64::max));
        if hi <= q + EPS {
            out.push(el);
            continue;
        }
        if lo >= q - EPS && hi <= p + EPS && hi - lo > EPS || lo > q + EPS && hi < p - EPS {
            // (wholly in what goes: the line between the lanes)
            continue;
        }
        // what lies inward of `q`, and what lies outward of `p` moved in
        let part = |keep: &dyn Fn(f64) -> bool, edge: f64, by: f64| -> Vec<Pnt> {
            let mut v: Vec<Pnt> = Vec::new();
            for (i, x) in el.pts.iter().enumerate() {
                let on = keep(x.x * sg);
                if i > 0 && keep(el.pts[i - 1].x * sg) != on {
                    if let Some((_, c)) = cut(&el.pts[i - 1..=i], sg, edge) {
                        v.push(c);
                    }
                }
                if on {
                    v.push(*x);
                }
            }
            v.dedup_by(|a, b| (a.x - b.x).abs() < EPS && (a.h - b.h).abs() < EPS && (a.u - b.u).abs() < EPS);
            v.iter().map(|x| Pnt { x: x.x - by * sg, ..*x }).collect()
        };
        let a = part(&|x| x <= q + EPS, q, 0.0);
        let b = part(&|x| x >= p - EPS, p, w);
        let mut el = el;
        let forward = el.pts.first().unwrap().x * sg < el.pts.last().unwrap().x * sg;
        let (first, last) = if forward { (a, b) } else { (b, a) };
        match (first.len() > 1, last.len() > 1) {
            (true, true) if (first.last().unwrap().u - last[0].u).abs() < 1e-4 => {
                el.v.pts = first.into_iter().chain(last.into_iter().skip(1)).collect();
                out.push(el);
            }
            (true, true) => {
                let tex = el.tex;
                el.v.pts = first;
                out.push(el);
                out.push(El::new(Profile { tex, pts: last }));
            }
            (true, false) => {
                el.v.pts = first;
                out.push(el);
            }
            (false, true) => {
                el.v.pts = last;
                out.push(el);
            }
            _ => {}
        }
    }
    s.profiles = out;
    // (strips of one picture that run on into one another are one again)
    let mut i = 0;
    while i + 1 < s.profiles.len() {
        let (a, b) = (&s.profiles[i], &s.profiles[i + 1]);
        let run_on = a.tex == b.tex && a.pts.last().is_some_and(|x| (x.x * sg - q).abs() < 1e-4) && a.pts.last().zip(b.pts.first()).is_some_and(|(x, y)| (x.x - y.x).abs() < 1e-4 && (x.h - y.h).abs() < 1e-4 && (x.u - y.u).abs() < 1e-4 && (x.v - y.v).abs() < 1e-6);
        if run_on {
            let more = s.profiles.remove(i + 1);
            s.profiles[i].v.pts.extend(more.pts.iter().skip(1).copied());
        } else {
            i += 1;
        }
    }
    for p in &mut s.profiles {
        straight(&mut p.v.pts);
    }
    let pull = |x: f64| { let x = x * sg; (if x <= q { x } else if x >= p { x - w } else { q }) * sg };
    for h in &mut s.heights {
        let new = Height { x0: pull(h.x0), x1: pull(h.x1), ..h.v };
        if new != h.v {
            h.v = new;
        }
    }
    s.heights.retain(|h| (h.x1 - h.x0).abs() > 1e-4);
    s.paths.remove(outer);
    for x in &mut s.paths {
        if x.x * sg > p - EPS {
            x.v.x -= w * sg;
        }
    }
    for hole in &mut s.holes {
        for x in &mut hole.v.pts {
            let new = pull(x[0]);
            if new != x[0] {
                x[0] = new;
            }
        }
    }
    Ok(Moved { by: -w, from: p, gone: Some(outer) })
}

/// Points that change nothing (on the line between their neighbours, picture and all) dropped.
fn straight(pts: &mut Vec<Pnt>) {
    let mut i = 1;
    while i + 1 < pts.len() {
        let (a, b, c) = (pts[i - 1], pts[i], pts[i + 1]);
        let d = c.x - a.x;
        let t = if d.abs() > EPS { (b.x - a.x) / d } else { -1.0 };
        let on = (0.0..=1.0).contains(&t) && (a.h + (c.h - a.h) * t - b.h).abs() < 1e-5 && (a.u + (c.u - a.u) * t - b.u).abs() < 1e-5 && (a.v + (c.v - a.v) * t - b.v).abs() < 1e-6;
        if on {
            pts.remove(i);
        } else {
            i += 1;
        }
    }
}

/// Whether two types are the same road (the text round them aside).
pub(crate) fn same(a: &Sli, b: &Sli) -> bool {
    let near = |x: f64, y: f64| (x - y).abs() < 2e-3;
    let strips = |s: &Sli| -> Vec<(String, Vec<Pnt>)> { s.profiles.iter().map(|p| { let mut v = p.pts.clone(); straight(&mut v); (s.textures.get(p.tex).map(|t| t.name().to_lowercase()).unwrap_or_default(), v) }).collect() };
    let (x, y) = (strips(a), strips(b));
    let lanes = |s: &Sli| { let mut v: Vec<LanePath> = s.paths.iter().map(|p| p.v.clone()).collect(); v.sort_by(|a, b| a.x.total_cmp(&b.x)); v };
    let (l, m) = (lanes(a), lanes(b));
    x.len() == y.len()
        && l.len() == m.len()
        && x.iter().zip(&y).all(|(p, q)| p.0 == q.0 && p.1.len() == q.1.len() && p.1.iter().zip(&q.1).all(|(a, b)| near(a.x, b.x) && near(a.h, b.h) && near(a.u, b.u)))
        && l.iter().zip(&m).all(|(p, q)| p.kind == q.kind && p.dir == q.dir && near(p.x, q.x))
}

const ORIGIN: &str = "openMapper lanes of: ";

/// The road type `rel` with a lane more (`add`) or less on `side`: its relative path, made the
/// first time, and what moved.
pub fn changed(roots: &Roots, rel: &str, side: Side, add: bool) -> anyhow::Result<(String, Moved)> {
    // (a road with a bus corridor: the avenue under it, and the corridor in it again)
    if let Some(m) = crate::busway::made(roots, rel) {
        anyhow::ensure!(m.part == crate::busway::Part::Whole, crate::i18n::tr("Take the stations off this road first", "Сначала уберите станции с этой дороги"));
        let was = crate::busway::make(roots, &m.of, &m.look, m.left_hand, m.part)?.frame;
        let (of, moved) = changed(roots, &m.of, side, add)?;
        let t = crate::busway::make(roots, &of, &m.look, m.left_hand, m.part)?;
        let i = usize::from(side == Side::Right);
        // (the corridor may have taken a lane already: which one goes by the number it has now)
        let gone = moved.gone.and_then(|g| was.ids.iter().position(|n| *n == g));
        return Ok((t.rel, Moved { by: (t.frame.kerbs[i] - was.kerbs[i]) * sign(side), from: was.kerbs[i] * sign(side) - 0.4, gone }));
    }
    // (a road with a boulevard: the road it was made from, and the boulevard in it again)
    if let Some(m) = crate::boulevard::made(roots, rel) {
        let (of, moved) = changed(roots, &m.of, side, add)?;
        let kerbs = |rel: &str| omsi_cfg::vfs::read_text(&omsi_cfg::resolve_path(&roots.content, rel)).ok().and_then(|t| crate::bay::roadway(&t));
        let was = kerbs(rel);
        let new = crate::boulevard::make(roots, &of, &m.look, m.left_hand)?;
        let at = |k: Option<(f32, f32, f32)>| k.map(|k| if side == Side::Right { k.1 as f64 } else { k.0 as f64 });
        let (a, b) = (at(was), at(kerbs(&new)));
        return Ok((new, match (a, b) { (Some(a), Some(b)) => Moved { by: (b - a) * sign(side), from: a * sign(side) - 0.4, gone: moved.gone }, _ => moved }));
    }
    let find = |rel: &str| [&roots.content, &roots.omsi].iter().map(|r| omsi_cfg::resolve_path(r, rel)).find(|p| p.is_file());
    let from = find(rel).ok_or_else(|| anyhow::anyhow!("{rel} is not installed"))?;
    let mut s = Sli::from_bytes(&std::fs::read(&from)?);
    let text = s.to_text();
    let origin = text.lines().find_map(|l| l.trim().strip_prefix(ORIGIN)).unwrap_or(rel).to_string();
    let dir = roots.content.join("Splines").join("openMapper");
    let tex_dir = dir.join("texture");
    std::fs::create_dir_all(&tex_dir)?;
    let base = crate::editable::safe_name(&Path::new(&origin.replace('\\', "/")).file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| "road".into()));
    let dash_name = format!("{base}_dash.bmp");
    let textures = Textures::of(roots, &from);
    let moved = if add {
        let dash = dashes(&s, side, &textures);
        if let Some(img) = &dash {
            let p = tex_dir.join(&dash_name);
            if !p.is_file() {
                image::DynamicImage::ImageRgba8(img.clone()).to_rgb8().save(p)?;
            }
        }
        widen(&mut s, side, dash.is_some().then_some(dash_name.as_str()))
    } else {
        narrow(&mut s, side)
    }
    .map_err(|w| anyhow::anyhow!(w.text()))?;
    keep(roots, rel, &from, s, &origin).map(|rel| (rel, moved))
}

/// Which way the cars go on a road, by its line.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Flow {
    Along,
    Against,
    Both,
}

impl Flow {
    pub fn turned(self) -> Flow {
        match self { Flow::Along => Flow::Against, Flow::Against => Flow::Along, Flow::Both => Flow::Both }
    }

    /// The way of a type's lanes; None: it has none for cars.
    pub fn of<'a>(dirs: impl Iterator<Item = &'a i32>) -> Option<Flow> {
        let v: Vec<i32> = dirs.copied().collect();
        if v.is_empty() { return None }
        Some(if v.iter().all(|d| *d == 0) { Flow::Along } else if v.iter().all(|d| *d == 1) { Flow::Against } else { Flow::Both })
    }
}

/// Which way each car lane goes, from left to right as the road is drawn, for `n` of them:
/// both ways the half on the right goes along it (on the left where they drive there), one
/// lane alone goes both ways.
fn ways(n: usize, to: Flow, left: bool) -> Vec<i32> {
    match to {
        Flow::Along => vec![0; n],
        Flow::Against => vec![1; n],
        Flow::Both if n == 1 => vec![2],
        Flow::Both => (0..n).map(|i| if left { i32::from(i >= n.div_ceil(2)) } else { i32::from(i < n / 2) }).collect(),
    }
}

/// The road type `rel` with its cars going `to`, `left`: along it on its left half where they
/// go both ways. Its relative path, made the first time.
pub fn flowed(roots: &Roots, rel: &str, to: Flow, left: bool) -> anyhow::Result<String> {
    if crate::busway::is_busway(rel) {
        anyhow::bail!(crate::i18n::tr("Take the bus corridor off this road first", "Take the bus corridor off this road first"));
    }
    if let Some(m) = crate::boulevard::made(roots, rel) {
        let of = flowed(roots, &m.of, to, left)?;
        return crate::boulevard::make(roots, &of, &m.look, left);
    }
    let find = |rel: &str| [&roots.content, &roots.omsi].iter().map(|r| omsi_cfg::resolve_path(r, rel)).find(|p| p.is_file());
    let from = find(rel).ok_or_else(|| anyhow::anyhow!("{rel} is not installed"))?;
    let mut s = Sli::from_bytes(&std::fs::read(&from)?);
    let origin = s.to_text().lines().find_map(|l| l.trim().strip_prefix(ORIGIN)).unwrap_or(rel).to_string();
    let mut lanes: Vec<usize> = (0..s.paths.len()).filter(|i| s.paths[*i].kind == 0).collect();
    anyhow::ensure!(!lanes.is_empty(), crate::i18n::tr("There are no lanes for cars on this road", "There are no lanes for cars on this road"));
    lanes.sort_by(|a, b| s.paths[*a].x.total_cmp(&s.paths[*b].x));
    let new = ways(lanes.len(), to, left);
    if lanes.iter().zip(&new).all(|(i, d)| s.paths[*i].dir == *d) {
        return Ok(rel.to_string());
    }
    for (i, d) in lanes.iter().zip(new) { s.paths[*i].v.dir = d }
    std::fs::create_dir_all(roots.content.join("Splines").join("openMapper").join("texture"))?;
    keep(roots, rel, &from, s, &origin)
}

/// A road type made out of `rel` (its file `from`) written under a name that says its lanes,
/// or the one that is as it is already.
fn keep(roots: &Roots, rel: &str, from: &Path, s: Sli, origin: &str) -> anyhow::Result<String> {
    let find = |rel: &str| [&roots.content, &roots.omsi].iter().map(|r| omsi_cfg::resolve_path(r, rel)).find(|p| p.is_file());
    let dir = roots.content.join("Splines").join("openMapper");
    let tex_dir = dir.join("texture");
    let base = crate::editable::safe_name(&Path::new(&origin.replace('\\', "/")).file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| "road".into()));
    let textures = Textures::of(roots, from);
    // as it was at first: its own type again
    if origin != rel && let Some(p) = find(origin) && same(&s, &Sli::from_bytes(&std::fs::read(p)?)) {
        return Ok(origin.to_string());
    }
    // (the textures it names, found as the game finds them, brought along)
    for t in &s.textures {
        textures.bring(t.name(), &tex_dir);
    }
    let count = |d: i32| s.paths.iter().filter(|p| p.kind == 0 && p.dir == d).count();
    let lanes = format!("{}x{}", count(1), count(0));
    let text = named(&s.to_text().replace("\r\n", "\n"), origin, &base, &lanes);
    let bytes = omsi_cfg::encode_text(&text.replace('\n', "\r\n"));
    for n in 0..40u8 {
        // (another road of the same name with as many lanes: a letter more)
        let name = format!("{base}_{lanes}{}", if n == 0 { String::new() } else { ((b'a' + n) as char).to_string() });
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

/// The file's text under a name that says its lanes, with where it came from.
fn named(text: &str, origin: &str, base: &str, lanes: &str) -> String {
    let mut lines: Vec<String> = text.lines().filter(|l| !l.trim().starts_with(ORIGIN)).map(str::to_string).collect();
    match lines.iter().position(|l| l.trim().eq_ignore_ascii_case("[friendlyname]")) {
        Some(i) if i + 1 < lines.len() => {
            let old = lines[i + 1].trim().to_string();
            let plain = old.rsplit_once(' ').filter(|(_, t)| t.split_once('+').is_some_and(|(a, b)| a.parse::<u8>().is_ok() && b.parse::<u8>().is_ok())).map(|x| x.0.to_string()).unwrap_or(old);
            lines[i + 1] = format!("{plain} {}", lanes.replace('x', "+"));
        }
        _ => {
            lines.splice(0..0, ["[friendlyname]".to_string(), format!("{base} {}", lanes.replace('x', "+")), String::new()]);
        }
    }
    format!("{ORIGIN}{origin}\n\n{}\n", lines.join("\n"))
}

/// Where a road type's textures are found.
pub(crate) struct Textures {
    dirs: Vec<PathBuf>,
    global: [PathBuf; 2],
}

impl Textures {
    pub(crate) fn of(roots: &Roots, sli: &Path) -> Textures {
        Textures { dirs: crate::assets::texture_dirs(&roots.omsi, &roots.content, sli.parent().unwrap_or(Path::new(""))), global: [omsi_cfg::resolve_path(&roots.content, "Texture"), omsi_cfg::resolve_path(&roots.omsi, "Texture")] }
    }

    fn find(&self, name: &str) -> Option<PathBuf> {
        let refs: Vec<&Path> = self.dirs.iter().map(|d| d.as_path()).collect();
        omsi_texture::find_texture(name, &refs)
    }

    pub(crate) fn bring(&self, name: &str, to: &Path) {
        let Some(found) = self.find(name) else { return };
        if found.parent().is_some_and(|p| p == to || self.global.iter().any(|g| g == p)) {
            return;
        }
        let Some(file) = found.file_name() else { return };
        let _ = std::fs::copy(&found, to.join(file));
        for ext in ["cfg", "surf"] {
            let side = PathBuf::from(format!("{}.{ext}", found.display()));
            if side.is_file() {
                let _ = std::fs::copy(&side, to.join(format!("{}.{ext}", file.to_string_lossy())));
            }
        }
    }
}

/// A dashed line on this road's own asphalt (3 m of line, 6 m between), where its roadway has
/// painted lines at all and no line between lanes of one way to copy. None: no line wanted.
fn dashes(s: &Sli, side: Side, textures: &Textures) -> Option<image::RgbaImage> {
    let sg = sign(side);
    let cars = cars(s, sg);
    let (_, p) = *cars.first()?;
    let road = s.profiles.iter().filter_map(|x| cut(&x.pts, sg, p).map(|c| (x, c.1))).min_by(|a, b| a.1.h.total_cmp(&b.1.h))?;
    let img = omsi_texture::decode_file(&textures.find(s.textures.get(road.0.tex)?.name())?).ok()?;
    let src = image::RgbaImage::from_raw(img.width as u32, img.height as u32, img.rgba.clone())?;
    let (w, h) = src.dimensions();
    let column = |u: f64| ((u.rem_euclid(1.0)) * w as f64).min(w as f64 - 1.0) as u32;
    // how light the roadway is across its width: lines stand out from the asphalt
    let xs: Vec<f64> = road.0.pts.iter().map(|q| q.x * sg).collect();
    let (lo, hi) = (xs.iter().copied().fold(f64::MAX, f64::min), xs.iter().copied().fold(f64::MIN, f64::max));
    let light: Vec<f64> = (0..=((hi - lo) / 0.05) as usize).map(|i| { let c = column(u_at(&road.0.pts, sg, lo + i as f64 * 0.05)); (0..h).step_by((h as usize / 64).max(1)).map(|y| { let q = src.get_pixel(c, y).0; (q[0] as f64 + q[1] as f64 + q[2] as f64) / 3.0 }).sum::<f64>() / (0..h).step_by((h as usize / 64).max(1)).count() as f64 }).collect();
    let mut sorted = light.clone();
    sorted.sort_by(f64::total_cmp);
    let middle = *sorted.get(sorted.len() / 2)?;
    if sorted.last()? - middle < 28.0 {
        return None;
    }
    let (iw, ih) = (32u32, 1024u32);
    let per_m = road.1.v.abs().max(0.01);
    Some(image::RgbaImage::from_fn(iw, ih, |x, y| {
        let along = (y as f64 + 0.5) / ih as f64 * 9.0;
        let across = p + (x as f64 / (iw - 1) as f64 - 0.5) * 0.16;
        let q = src.get_pixel(column(u_at(&road.0.pts, sg, across)), ((along * per_m).rem_euclid(1.0) * h as f64) as u32 % h).0;
        let line = (3..=28).contains(&x) && along < 3.0;
        let k = if line { 0.93 } else { 0.0 };
        image::Rgba([0, 1, 2, 3].map(|c| if c == 3 { 255 } else { (q[c] as f64 * (1.0 - k) + [235.0, 235.0, 230.0][c] * k) as u8 }))
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dir(tag: &str) -> (PathBuf, Roots) {
        let d = std::env::temp_dir().join(format!("om-lanes-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(d.join("content")).unwrap();
        std::fs::create_dir_all(d.join("omsi")).unwrap();
        let r = Roots { omsi: d.join("omsi"), content: d.join("content") };
        (d, r)
    }

    fn road(d: &Path, r: &Roots, f: impl Fn(&mut crate::road_maker::RoadSpec)) -> String {
        let tex = |n: &str, c: u8| { let p = d.join(n); image::RgbaImage::from_fn(64, 64, |x, y| { let k = c + ((x * 7 + y * 3) % 9) as u8; image::Rgba([k, k, k, 255]) }).save(&p).unwrap(); p };
        let mut spec = crate::road_maker::RoadSpec { name: "Calle".into(), roadway_tex: tex("road.png", 80), footway_tex: tex("walk.png", 150), median_tex: tex("grass.png", 110), ..Default::default() };
        f(&mut spec);
        spec.write(&r.content).unwrap()
    }

    fn read(r: &Roots, rel: &str) -> Sli {
        Sli::from_bytes(&std::fs::read(omsi_cfg::resolve_path(&r.content, rel)).unwrap())
    }

    /// Cars' lanes (place, direction) from left to right, the kerb lines, the roadway without gaps.
    fn shape(s: &Sli) -> (Vec<(i64, i32)>, f64, f64) {
        let mut l: Vec<(i64, i32)> = s.paths.iter().filter(|p| p.kind == 0).map(|p| ((p.x * 100.0).round() as i64, p.dir)).collect();
        l.sort();
        let flat: Vec<(f64, f64)> = s.profiles.iter().flat_map(|p| p.pts.windows(2)).filter(|w| w[0].h < 0.12 && w[1].h < 0.12).map(|w| (w[0].x.min(w[1].x), w[0].x.max(w[1].x))).filter(|w| w.1 - w.0 > 1e-6).collect();
        let (lo, hi) = (flat.iter().map(|f| f.0).fold(f64::MAX, f64::min), flat.iter().map(|f| f.1).fold(f64::MIN, f64::max));
        (l, lo, hi)
    }

    fn whole(s: &Sli, from: f64, to: f64) {
        let mut x = from + 0.01;
        while x < to {
            assert!(s.profiles.iter().any(|p| p.pts.windows(2).any(|w| w[0].x.min(w[1].x) <= x && x <= w[0].x.max(w[1].x) && (w[0].x - w[1].x).abs() > 1e-6)), "a gap in the road at {x}");
            assert!(s.heights.iter().any(|h| h.x0 <= x && x <= h.x1), "no ground at {x}");
            x += 0.05;
        }
    }

    #[test]
    fn a_street_becomes_an_avenue_and_a_street_again() {
        let (d, r) = dir("street");
        for marked in [false, true] {
            let rel = road(&d, &r, |s| { s.name = format!("Calle{marked}"); s.marked = marked; s.markings = if marked { s.standard_markings() } else { Vec::new() }; });
            let (a, m) = changed(&r, &rel, Side::Right, true).unwrap();
            assert!((m.by - 3.5).abs() < 0.01 && (m.from - 1.75).abs() < 0.01, "{m:?}");
            let one = read(&r, &a);
            assert_eq!(shape(&one), (vec![(-175, 1), (175, 0), (525, 0)], -3.5, 7.0));
            let (b, _) = changed(&r, &a, Side::Left, true).unwrap();
            assert!(b.ends_with(&format!("Calle{marked}_2x2.sli")), "{b}");
            let two = read(&r, &b);
            assert_eq!(shape(&two), (vec![(-525, 1), (-175, 1), (175, 0), (525, 0)], -7.0, 7.0));
            whole(&two, -10.0, 10.0);
            assert_eq!(two.textures.iter().any(|t| t.name().contains("_dash")), marked, "a line between the lanes where the road has lines");
            assert!(omsi_scenery::Spline::load(&omsi_cfg::resolve_path(&r.content, &b)).unwrap().paths.len() == 6);
            // a third lane has the line that is there already
            let (c, _) = changed(&r, &b, Side::Right, true).unwrap();
            whole(&read(&r, &c), -10.0, 13.5);
            assert_eq!(shape(&read(&r, &c)).0.len(), 5);
            // and back, lane by lane, to the very type it was
            let (back, m) = changed(&r, &c, Side::Right, false).unwrap();
            assert!((m.by + 3.5).abs() < 0.01);
            assert_eq!(back, b);
            let (back, _) = changed(&r, &back, Side::Left, false).unwrap();
            assert_eq!(back, a);
            assert_eq!(changed(&r, &back, Side::Right, false).unwrap().0, rel);
            assert!(changed(&r, &rel, Side::Right, false).is_err(), "the only lane of its way stays");
        }
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn a_boulevard_keeps_its_middle() {
        let (d, r) = dir("boulevard");
        let rel = road(&d, &r, |s| { s.lanes_fwd = 2; s.lanes_back = 2; s.median = 3.0; s.median_raised = true; });
        let (a, _) = changed(&r, &rel, Side::Left, true).unwrap();
        let s = read(&r, &a);
        assert_eq!(shape(&s).0, vec![(-1025, 1), (-675, 1), (-325, 1), (325, 0), (675, 0)]);
        whole(&s, -14.9, 11.4);
        assert_eq!(s.profiles.iter().filter(|p| s.textures[p.tex].name() == "grass.png").count(), 1);
        // the same with a one-way street, on either side
        let one = road(&d, &r, |s| { s.name = "Mano".into(); s.lanes_back = 0; });
        for side in [Side::Left, Side::Right] {
            let (a, _) = changed(&r, &one, side, true).unwrap();
            let l = shape(&read(&r, &a)).0;
            assert!(l.len() == 2 && l.iter().all(|x| x.1 == 0) && l[1].0 - l[0].0 == 350, "{l:?}");
        }
        let _ = std::fs::remove_dir_all(d);
    }
}
