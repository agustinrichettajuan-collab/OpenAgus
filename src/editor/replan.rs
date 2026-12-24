//! Junctions worked out together. Where meetings of roads lie so close, or so sharp, that a
//! junction for each would run into the next, the junctions there are taken apart into the
//! roads they were made of, and all of it is joined at once: what comes out does not hang on
//! the order the roads were drawn in.

use super::*;
use crate::junction::merged;

/// Meetings sharper than this are not a corner but one road running into another (degrees).
const SHARP: f64 = 30.0;

/// Two junctions with less road than this between them are made one (m).
const BETWEEN: f64 = 4.0;

/// A road end to end: its pieces in order (and whether each runs the way of the whole), points
/// along it.
struct Street {
    pieces: Vec<(TileKey, i64, bool)>,
    closed: bool,
    pts: Vec<(DVec2, f64)>,
    len: f64,
    half: f64,
    z: Vec<(f64, f64)>,
}

impl Street {
    fn nearest(&self, p: DVec2) -> (f64, f64) {
        self.pts.windows(2).map(|w| { let d = w[1].0 - w[0].0; let t = ((p - w[0].0).dot(d) / d.length_squared().max(1e-12)).clamp(0.0, 1.0); ((p - w[0].0 - d * t).length(), w[0].1 + (w[1].1 - w[0].1) * t) }).min_by(|a, b| a.0.total_cmp(&b.0)).unwrap_or((f64::MAX, 0.0))
    }

    fn at(&self, s: f64) -> (DVec2, DVec2) {
        let s = if self.closed { s.rem_euclid(self.len) } else { s.clamp(0.0, self.len) };
        let i = self.pts.partition_point(|p| p.1 < s).clamp(1, self.pts.len() - 1);
        let (a, b) = (self.pts[i - 1], self.pts[i]);
        let t = (s - a.1) / (b.1 - a.1).max(1e-9);
        (a.0 + (b.0 - a.0) * t, (b.0 - a.0).normalize_or_zero())
    }

    fn height(&self, s: f64) -> f64 {
        let i = self.z.partition_point(|p| p.0 < s).clamp(1, self.z.len() - 1);
        let (a, b) = (self.z[i - 1], self.z[i]);
        a.1 + (b.1 - a.1) * ((s - a.0) / (b.0 - a.0).max(1e-9)).clamp(0.0, 1.0)
    }
}

/// A place where roads meet: how far along each.
#[derive(Debug, Clone)]
struct Meet {
    p: DVec2,
    on: Vec<(usize, f64)>,
    /// The sharpest angle between two roads leaving it.
    angle: f64,
    need: f64,
}

type Side = (TileKey, i64, bool);

fn other_end(doc: &Document, s: Side) -> Option<Side> {
    // (the piece beyond the far end of `s`, entered at the end that lies there)
    let sp = doc.spline(s.0, s.1)?;
    let next = if s.2 { sp.prev_id } else { sp.next_id };
    let (k, n) = doc.find_spline(next)?;
    Some((k, n.id, n.next_id == s.1))
}

fn walk(doc: &Document, from: Side, mut dist: f64) -> Option<(TileKey, i64, f64, bool)> {
    let mut cur = from;
    for _ in 0..500 {
        let len = doc.spline(cur.0, cur.1)?.length;
        if dist <= len {
            return Some((cur.0, cur.1, if cur.2 { len - dist } else { dist }, cur.2));
        }
        // (its very end, a hair past it by the rounding of the sums)
        let Some(next) = other_end(doc, cur).filter(|_| dist > len) else {
            return (dist < len + 0.1).then_some((cur.0, cur.1, if cur.2 { 0.0 } else { len }, cur.2));
        };
        dist -= len;
        cur = next;
    }
    None
}

impl Editor {
    fn street_of(&self, assets: &mut Assets, k: TileKey, id: i64) -> Option<Street> {
        let doc = self.doc.as_ref()?;
        // back to its start
        let mut cur: Side = (k, id, true);
        let mut closed = false;
        for _ in 0..500 {
            match other_end(doc, cur) {
                Some(n) if n.1 == id => { closed = true; break; }
                Some(n) => cur = n,
                None => break,
            }
        }
        let mut pieces = Vec::new();
        let mut at: Side = if closed { (k, id, false) } else { (cur.0, cur.1, !cur.2) };
        let first = at.1;
        let (mut pts, mut z, mut len, mut half) = (Vec::new(), Vec::new(), 0.0, 0.0f64);
        for _ in 0..500 {
            let s = doc.spline(at.0, at.1)?;
            let c = omsi_geometry::SplineCurve::from_map(s, tile_origin(at.0));
            half = half.max(assets.spline(&s.file)?.half_width as f64);
            // (`at.2`: entered at the spline's end, so run backwards)
            let n = if s.radius == 0.0 { (s.length / 20.0).ceil().max(1.0) } else { s.length.ceil().max(1.0) } as usize;
            for i in usize::from(!pts.is_empty())..=n {
                let t = s.length * i as f64 / n as f64;
                let q = c.point_at(if at.2 { s.length - t } else { t });
                pts.push((q.truncate(), len + t));
                z.push((len + t, q.z));
            }
            pieces.push((at.0, at.1, !at.2));
            len += s.length;
            match other_end(doc, at) {
                Some(n) if n.1 != first => at = n,
                _ => break,
            }
        }
        (pts.len() >= 2).then_some(Street { pieces, closed, pts, len, half, z })
    }

    /// The roads that come within `reach` of any of the places.
    fn streets_near(&self, assets: &mut Assets, places: &[DVec2], reach: f64) -> Vec<Street> {
        let Some(doc) = self.doc.as_ref() else { return Vec::new() };
        let mut seen: std::collections::HashSet<i64> = Default::default();
        let mut found = Vec::new();
        // (one circle round them all first: a big map has tens of thousands of splines)
        let Some(first) = places.first() else { return Vec::new() };
        let round = Some((*first, places.iter().map(|p| (*p - *first).length()).fold(0.0, f64::max) + reach));
        for (k, t) in &doc.tiles {
            let org = tile_origin(*k);
            for s in t.tile.splines.iter().filter(|s| !s.deleted && s.length > 0.05) {
                if !super::road_links::reaches(s, org, round) || !places.iter().any(|p| super::road_links::reaches(s, org, Some((*p, reach)))) {
                    continue;
                }
                if assets.spline(&s.file).is_some_and(|m| m.joinable() && !m.is_track()) && self.road_styles.get(&s.file).junctions {
                    found.push((*k, s.id));
                }
            }
        }
        let mut out = Vec::new();
        for (k, id) in found {
            if seen.contains(&id) {
                continue;
            }
            if let Some(s) = self.street_of(assets, k, id) {
                seen.extend(s.pieces.iter().map(|p| p.1));
                out.push(s);
            }
        }
        out
    }

    /// The meetings of these roads within `reach` of the places.
    fn meets(&self, streets: &[Street], places: &[DVec2], reach: f64) -> Vec<Meet> {
        let near = |p: DVec2| places.iter().any(|q| (*q - p).length() < reach);
        let mut raw: Vec<(DVec2, Vec<(usize, f64)>)> = Vec::new();
        for i in 0..streets.len() {
            for j in i + 1..streets.len() {
                for (p, a, b) in crate::junction::crossings(&streets[i].pts, &streets[j].pts) {
                    if near(p) && (streets[i].height(a) - streets[j].height(b)).abs() <= 2.5 {
                        raw.push((p, vec![(i, a), (j, b)]));
                    }
                }
            }
            if streets[i].closed {
                continue;
            }
            for s in [0.0, streets[i].len] {
                let p = streets[i].at(s).0;
                if !near(p) {
                    continue;
                }
                for j in (0..streets.len()).filter(|j| *j != i) {
                    let (d, t) = streets[j].nearest(p);
                    if d < 2.5 && (streets[i].height(s) - streets[j].height(t)).abs() <= 2.5 {
                        raw.push((p, vec![(i, s), (j, t)]));
                    }
                }
            }
        }
        let mut out: Vec<Meet> = Vec::new();
        for (p, on) in raw {
            match out.iter_mut().find(|m| (m.p - p).length() < 4.0) {
                Some(m) => for o in on {
                    if !m.on.iter().any(|x| x.0 == o.0 && (x.1 - o.1).abs() < 12.0) {
                        m.on.push(o);
                    }
                },
                None => out.push(Meet { p, on, angle: 180.0, need: 0.0 }),
            }
        }
        for m in &mut out {
            let mut ways: Vec<(f64, f64)> = Vec::new();
            for (i, s) in &m.on {
                let st = &streets[*i];
                for sign in [1.0, -1.0] {
                    if st.closed || (if sign > 0.0 { st.len - s } else { *s }) > 3.0 {
                        let q = st.at(s + sign * 6.0).0;
                        ways.push((roads::heading_of(q - st.at(*s).0), st.half));
                    }
                }
            }
            for a in 0..ways.len() {
                for b in a + 1..ways.len() {
                    m.angle = m.angle.min(roads::signed_deg(ways[a].0 - ways[b].0).abs());
                }
            }
            let halves: Vec<f64> = ways.iter().map(|w| w.1).collect();
            m.need = if m.angle < SHARP { crate::junction::radius(&halves) } else { crate::junction::radius_at(&halves, m.angle) };
        }
        // (two ends in line, or nearly: a joint, not a junction)
        out.retain(|m| m.on.len() > 1 && !(m.angle > 150.0));
        // (over the map's own roads: an author's junction is left, and so is a road running into
        // another alongside unless it was asked for)
        if let Some(keep) = &self.aj_keep {
            out.retain(|m| !aj_kept(keep, m.p) && (m.angle >= SHARP || self.aj_area.is_some()));
        }
        out
    }

    /// The own plates near the places: (IDCode, middle, how far its roads end from it, a merged
    /// one's roads, how many roads it holds).
    pub(super) fn plates_near(&self, assets: &mut Assets, line: &[(DVec2, f64)], beyond: f64) -> Vec<(i64, DVec2, f64, Vec<merged::Line>, usize)> {
        let (Some(doc), Some(content)) = (self.doc.as_ref(), self.content_dir.as_deref()) else { return Vec::new() };
        let off = |p: DVec2| line.windows(2).map(|w| roads::dist_to_segment(p, w[0].0, w[1].0)).fold(f64::MAX, f64::min).min(line.first().map(|q| (q.0 - p).length()).unwrap_or(f64::MAX));
        let mut out = Vec::new();
        for (k, t) in &doc.tiles {
            for o in t.tile.objects.iter().filter(|o| is_own_junction(&o.file)) {
                let at = tile_origin(*k) + DVec2::new(o.pos[0], o.pos[1]);
                let d = off(at);
                if d > 150.0 {
                    continue;
                }
                let Some((abs, h)) = plate_helpers(content, assets, &o.file) else { continue };
                let r = h.iter().map(|h| DVec2::new(h[0] as f64, h[1] as f64).length()).fold(0.0, f64::max);
                let roads_in = merged::read(&omsi_cfg::resolve_path(content, &o.file), doc.object_world(*k, o, abs), o.rot[0]);
                // (one made of roads reaches as far as they do, past where its arms leave it)
                if roads_in.is_empty() && d > r + beyond {
                    continue;
                }
                if !roads_in.is_empty() && !roads_in.iter().flat_map(|l| &l.segs).any(|s| { let n = (s.length / 3.0).ceil().max(1.0) as usize; (0..=n).any(|i| off(s.point(s.length * i as f64 / n as f64)) < beyond) }) {
                    continue;
                }
                out.push((o.id, at, r, roads_in, h.len()));
            }
        }
        out
    }

    /// A junction taken apart: the roads it was made of laid again, meeting where they met.
    pub(super) fn dissolve(&mut self, assets: &mut Assets, id: i64) -> bool {
        let Some(content) = self.content_dir.clone() else { return false };
        if let Some(k) = self.doc.as_ref().and_then(|d| d.tiles.iter().find(|(_, t)| t.tile.objects.iter().any(|o| o.id == id)).map(|(k, _)| *k)) {
            self.note_medians(assets, k, id);
        }
        let Some(doc) = self.doc.as_mut() else { return false };
        let Some((k, o)) = doc.tiles.iter().find_map(|(k, t)| t.tile.objects.iter().find(|o| o.id == id).map(|o| (*k, o.clone()))) else { return false };
        let Some((abs, helpers)) = plate_helpers(&content, assets, &o.file) else { return false };
        let at = doc.object_world(k, &o, abs);
        let lines = merged::read(&omsi_cfg::resolve_path(&content, &o.file), at, o.rot[0]);
        let pts = selection::helper_points(doc, k, id, abs, &helpers);
        let mut held: Vec<Side> = Vec::new();
        for (p, _) in &pts {
            if let Some(e) = selection::free_end_at(doc, p.truncate()) {
                if !held.iter().any(|h| h.1 == e.1 && h.2 == e.2) {
                    held.push(e);
                }
            }
        }
        for (ck, c) in crate::junction::children(doc, id) {
            doc.delete_object(ck, c);
        }
        doc.delete_object(k, id);
        self.pending_arms.remove(&id);
        // (an ordinary junction that knows its roads: each brought to where its arms end now)
        let was = merged::drawn(&omsi_cfg::resolve_path(&content, &o.file), at, o.rot[0]);
        let lines = if lines.is_empty() { refit(doc, was, &mut held) } else { held.clear(); lines };
        let known = !lines.is_empty();
        if known {
            for l in lines {
                let ends = [l.segs[0].start, l.segs.last().unwrap().end()];
                let on = [0, 1].map(|e| if l.open[e] { selection::free_end_at(doc, ends[e]) } else { None });
                // (a road taken away since: the piece that led to it goes too)
                if (0..2).any(|e| l.open[e] && on[e].is_none()) && on.iter().all(|e| e.is_none()) {
                    continue;
                }
                // (a road given another type since - a lane more: the piece in here is of the type
                // of the road it goes on into the same way)
                let mut l = l;
                let on_as = |e: usize| on[e].and_then(|s| doc.spline(s.0, s.1).filter(|_| s.2 == (e == 0)).map(|x| (x.file.clone(), x.mirror)));
                if (0..2).all(|e| !l.open[e] || on[e].is_some()) {
                    let is: Vec<(String, bool)> = (0..2).filter(|e| l.open[*e]).filter_map(on_as).collect();
                    if !is.is_empty() && is.len() == l.open.iter().filter(|o| **o).count() && is.iter().all(|x| x == &is[0]) {
                        (l.file, l.mirror) = is[0].clone();
                    }
                }
                lay_line(doc, &l, on);
            }
            if held.is_empty() {
                return true;
            }
        }
        // the arms that run straight on into one another are one road
        let way = |doc: &Document, e: &Side| -> Option<(DVec2, f64)> { crate::roundabout::back_along(doc, *e, 0.0).map(|(p, h)| (p.truncate(), h)) };
        let ends: Vec<(Side, DVec2, f64)> = held.iter().filter_map(|e| way(doc, e).map(|(p, h)| (*e, p, h))).collect();
        let mut pairs: Vec<(f64, usize, usize)> = Vec::new();
        for i in 0..ends.len() {
            for j in i + 1..ends.len() {
                let (a, b) = (&ends[i], &ends[j]);
                let bend = roads::signed_deg(a.2 + 180.0 - b.2).abs();
                let half = (a.1 - b.1).length() * 0.5;
                let miss = ((a.1 + roads::dir(a.2) * half) - (b.1 + roads::dir(b.2) * half)).length();
                if bend < 75.0 && miss < 3.0 + bend * 0.12 {
                    pairs.push((miss + bend * 0.1, i, j));
                }
            }
        }
        pairs.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut free = vec![true; ends.len()];
        for (_, i, j) in pairs {
            if free[i] && free[j] {
                (free[i], free[j]) = (false, false);
                let arm = |e: &Side| crate::junction::Arm { key: e.0, id: e.1, at_end: e.2 };
                join_arms(doc, &arm(&ends[i].0), &arm(&ends[j].0));
            }
        }
        // the others end on them: on straight to the nearest, or to its middle
        for (e, p, h) in ends.iter().zip(&free).filter(|x| *x.1).map(|x| x.0) {
            let ray = [(*p, 0.0), (*p + roads::dir(*h) * 70.0, 70.0)];
            let mut best = f64::MAX;
            for (tk, t) in &doc.tiles {
                for s in t.tile.splines.iter().filter(|s| !s.deleted && s.id != e.1) {
                    let org = tile_origin(*tk);
                    if !super::road_links::reaches(s, org, Some((at.truncate(), 40.0))) || !assets.spline(&s.file).is_some_and(|m| m.joinable() && !m.is_track()) {
                        continue;
                    }
                    for (_, d, _) in crate::junction::crossings(&ray, &crate::junction::polyline(&omsi_geometry::SplineCurve::from_map(s, org))) {
                        if d > 0.5 {
                            best = best.min(d);
                        }
                    }
                }
            }
            let len = if best < f64::MAX { best } else { (at.truncate() - *p).dot(roads::dir(*h)).max(0.5) };
            super::road_links::run_on(doc, *e, len);
        }
        true
    }

    /// Join the roads that meet within `reach` of the places, each place where junctions of
    /// their own would run into one another as one. Gives back how many junctions were made.
    /// Inside an open history step that keeps every tile.
    pub(super) fn join_together(&mut self, assets: &mut Assets, places: &[DVec2], reach: f64) -> usize {
        let Some(content) = self.content_dir.clone() else { return 0 };
        let mut places = places.to_vec();
        let mut skip: Vec<DVec2> = Vec::new();
        let mut glue: Vec<(DVec2, DVec2)> = Vec::new();
        let mut tried: Vec<DVec2> = Vec::new();
        let mut made = 0;
        'again: for _ in 0..400 {
            let streets = self.streets_near(assets, &places, reach + 100.0);
            // (looked for wider than asked: one further on may stand in the way)
            let mut meets = self.meets(&streets, &places, reach + 90.0);
            meets.retain(|m| !skip.iter().any(|s| (*s - m.p).length() < 2.0));
            let Some(start) = meets.iter().position(|m| places.iter().any(|q| (*q - m.p).length() < reach)) else { break };
            // those too close for a junction each
            let mut group: Vec<usize> = vec![start];
            let mut i = 0;
            while i < group.len() {
                let a = meets[group[i]].clone();
                for (j, b) in meets.iter().enumerate() {
                    let stuck = glue.iter().any(|g| ((g.0 - a.p).length() < 2.0 && (g.1 - b.p).length() < 2.0) || ((g.1 - a.p).length() < 2.0 && (g.0 - b.p).length() < 2.0));
                    if !group.contains(&j) && (stuck || (a.p - b.p).length() < a.need + b.need + BETWEEN) {
                        group.push(j);
                    }
                }
                i += 1;
            }
            let here: Vec<&Meet> = group.iter().map(|g| &meets[*g]).collect();
            // how far each road runs inside: from its first meeting to its last and on until it
            // is clear of the others
            let mut spans: std::collections::BTreeMap<usize, Vec<f64>> = Default::default();
            for (i, s) in here.iter().flat_map(|m| &m.on) {
                spans.entry(*i).or_default().push(*s);
            }
            for s in spans.values_mut() {
                s.sort_by(f64::total_cmp);
            }
            let alone = here.len() == 1 && here[0].angle >= SHARP;
            let middle = here.iter().map(|m| m.p).sum::<DVec2>() / here.len() as f64;
            let mut runs: Vec<(usize, f64, f64, bool, bool)> = Vec::new();
            for (&i, s) in &spans {
                let st = &streets[i];
                let clear = |from: f64, sign: f64| -> Result<(f64, bool), (DVec2, bool)> {
                    let most = if st.closed { st.len * 0.5 } else if sign > 0.0 { st.len - from } else { from };
                    if most < 1.6 {
                        return Ok((from + sign * most, false));
                    }
                    let mut t: f64 = if alone { here[0].need } else { 5.0 };
                    while t < 90.0 {
                        if t > most - 0.6 {
                            let end = st.at(from + sign * most).0;
                            return Err((end, true));
                        }
                        let (p, d) = st.at(from + sign * t);
                        let r = DVec2::new(d.y, -d.x);
                        let free = [-1.0, 0.0, 1.0].iter().all(|e| {
                            let q = p + r * st.half * *e;
                            spans.keys().filter(|j| **j != i).all(|j| streets[*j].nearest(q).0 > streets[*j].half + 0.5)
                        });
                        if free {
                            break;
                        }
                        t += 0.5;
                    }
                    let t = if alone { t } else { (t + 2.0).min(most - 0.6) };
                    // (another meeting on it before that: of this place too)
                    for m in &meets {
                        for (j, s) in &m.on {
                            let d = (s - from) * sign;
                            let d = if st.closed { d.rem_euclid(st.len) } else { d };
                            if *j == i && d > 0.5 && d < t + if alone { 1.0 } else { 4.0 } && !here.iter().any(|h| (h.p - m.p).length() < 0.1) {
                                return Err((m.p, false));
                            }
                        }
                    }
                    Ok((from + sign * t, true))
                };
                let (lo, hi) = if st.closed {
                    // (opened where it runs longest without a meeting)
                    let n = s.len();
                    let (g, a) = (0..n).map(|k| (if k + 1 < n { s[k + 1] - s[k] } else { s[0] + st.len - s[k] }, k)).max_by(|a, b| a.0.total_cmp(&b.0)).unwrap();
                    if g < 30.0 { (s[0], s[0] + st.len) } else { let lo = s[(a + 1) % n]; let hi = if a + 1 < n { s[a] + st.len } else { s[a] }; (lo, hi) }
                } else {
                    (s[0], s[s.len() - 1])
                };
                if st.closed && hi - lo >= st.len - 1e-6 {
                    runs.push((i, lo, hi, false, false));
                    continue;
                }
                match (clear(lo, -1.0), clear(hi, 1.0)) {
                    (Ok(a), Ok(b)) => {
                        if st.closed && b.0 - a.0 > st.len - 2.0 {
                            runs.push((i, lo, lo + st.len, false, false));
                        } else {
                            runs.push((i, a.0, b.0, a.1, b.1));
                        }
                    }
                    (Err(e), _) | (_, Err(e)) => {
                        if e.1 {
                            // the road ends first: at a junction beside it, taken apart too; or
                            // by itself, short
                            let near = self.plates_near(assets, &[(e.0, 0.0), (e.0, 0.0)], 1.0);
                            let holds = near.iter().find(|p| self.plate_ends(assets, p.0).iter().any(|q| (*q - e.0).length() < 1.0)).map(|p| (p.0, p.1));
                            if let Some((id, at)) = holds {
                                if self.dissolve(assets, id) {
                                    places.push(at);
                                    glue.push((here[0].p, at));
                                    continue 'again;
                                }
                            }
                            let from_lo = (st.at(0.0).0 - e.0).length() < 0.5;
                            let a = clear(lo, -1.0).unwrap_or((0.0, false));
                            let b = clear(hi, 1.0).unwrap_or((st.len, false));
                            runs.push((i, if from_lo { 0.0 } else { a.0 }, if from_lo { b.0 } else { st.len }, a.1 && !from_lo, b.1 && from_lo));
                        } else {
                            glue.push((here.iter().min_by(|a, b| (a.p - e.0).length().total_cmp(&(b.p - e.0).length())).unwrap().p, e.0));
                            continue 'again;
                        }
                    }
                }
            }
            let spots: Vec<DVec2> = here.iter().map(|m| m.p).collect();
            // (a junction as ever where one road or two meet at a fair angle)
            let done = if alone { self.plain_junction(assets, &content, &streets, here[0]) } else { self.merged_junction(assets, &content, &streets, &runs) };
            // (joined, the roads no longer meet there: only what could not be is passed over, or
            // what comes back however often it is made)
            let again = tried.iter().filter(|t| (**t - middle).length() < 1.0).count() >= 3;
            tried.push(middle);
            if done && !again {
                made += 1;
            } else {
                skip.extend(spots);
                log::warn!("junctions at ({:.0}, {:.0}) could not be made one", middle.x, middle.y);
            }
        }
        made
    }

    /// Where a plate's roads end.
    fn plate_ends(&self, assets: &mut Assets, id: i64) -> Vec<DVec2> {
        let (Some(doc), Some(content)) = (self.doc.as_ref(), self.content_dir.as_deref()) else { return Vec::new() };
        let Some((k, o)) = doc.tiles.iter().find_map(|(k, t)| t.tile.objects.iter().find(|o| o.id == id).map(|o| (*k, o))) else { return Vec::new() };
        let Some((abs, h)) = plate_helpers(content, assets, &o.file) else { return Vec::new() };
        selection::helper_points(doc, k, id, abs, &h).iter().map(|p| p.0.truncate()).collect()
    }

    fn plain_junction(&mut self, assets: &mut Assets, content: &std::path::Path, streets: &[Street], m: &Meet) -> bool {
        let (styles, asphalt, follow) = (self.road_styles.clone(), self.asphalt.clone(), self.follow_ground);
        let medians = self.medians.clone();
        let Some(doc) = self.doc.as_mut() else { return false };
        let mut sides: Vec<Option<Side>> = Vec::new();
        let mut pairs: Vec<[Option<Side>; 2]> = Vec::new();
        let mut corner = 0.5f64;
        let z = streets[m.on[0].0].height(m.on[0].1);
        for (i, s) in &m.on {
            let st = &streets[*i];
            let first = st.pieces[0];
            corner = corner.max(doc.spline(first.0, first.1).map(|s| styles.get(&s.file).corner).unwrap_or(1.0));
            let Some((k, id, at, _)) = walk(doc, (first.0, first.1, !first.2), *s) else { continue };
            let (a, b) = doc.cut_at(k, id, at);
            sides.extend([a, b]);
            pairs.push([a, b]);
        }
        // (the metre a road runs on past the other's line is none)
        sides.retain(|x| x.and_then(|x| chain_far_end(doc, x)).is_none_or(|e| e.0 > 3.0));
        let back = crate::junction::cut_back(doc, assets, &sides, m.need * corner.clamp(0.5, 3.0));
        let known = {
            let of = |x: Side| sides.iter().position(|y| *y == Some(x)).map(|i| (Some(x), back[i])).unwrap_or((None, 0.0));
            let through: Vec<[(Option<Side>, f64); 2]> = pairs.iter().map(|[a, b]| [a.map(of).unwrap_or((None, 0.0)), b.map(of).unwrap_or((None, 0.0))]).collect();
            roads_through(doc, &through, &[])
        };
        let arms: Vec<crate::junction::Arm> = sides.iter().zip(&back).filter_map(|(x, b)| { let x = (*x)?; let room = reach_along(doc, x.0, x.1, x.2) - 1.0; doc.trim(x.0, x.1, x.2, b.min(room.max(1.0))) }).map(|x| crate::junction::Arm { key: x.0, id: x.1, at_end: x.2 }).collect();
        let centre = m.p.extend(z);
        if arms.len() == 2 {
            join_two(doc, assets, true, follow, content, asphalt.as_deref(), &arms[0], &arms[1]);
            return true;
        }
        if arms.len() < 2 {
            return false;
        }
        let opts = style_options(doc, assets, &medians, &styles, &arms, centre);
        let done = crate::junction::make_with(doc, assets, content, asphalt.as_deref(), centre, &arms, &opts);
        if let Ok(id) = &done {
            remember(doc, content, *id, &known);
        }
        if follow && done.is_ok() {
            let ends = arm_ends_world(doc, &arms);
            let reach = crate::junction::reach(doc, assets, centre, &arms);
            conform_disc(doc, centre, reach, &ends);
        }
        done.is_ok()
    }

    fn merged_junction(&mut self, assets: &mut Assets, content: &std::path::Path, streets: &[Street], runs: &[(usize, f64, f64, bool, bool)]) -> bool {
        let (asphalt, follow) = (self.asphalt.clone(), self.follow_ground);
        let medians = self.medians.clone();
        let Some(doc) = self.doc.as_mut() else { return false };
        let mut lines: Vec<merged::Line> = Vec::new();
        for &(i, a, b, open_a, open_b) in runs {
            let st = &streets[i];
            let first = st.pieces[0];
            let last = *st.pieces.last().unwrap();
            // cut at the far end, then at the near one, and what lies between taken out
            let mut start: Side = (first.0, first.1, !first.2);
            let mut out: [Option<Side>; 2] = [None, None];
            let mut stop: Side = (last.0, last.1, last.2);
            if st.closed && !(open_a && open_b) {
                // (all of a ring: opened at its first piece's start)
                stop = (last.0, last.1, last.2);
            } else {
                let cut = |doc: &mut Document, from: Side, s: f64| -> Option<(Option<Side>, Option<Side>)> {
                    let (k, id, at, back) = walk(doc, from, s)?;
                    let (p, q) = doc.cut_at(k, id, at);
                    Some(if back { (q, p) } else { (p, q) })
                };
                if open_b {
                    let Some((x, y)) = cut(doc, start, if st.closed { b.rem_euclid(st.len) } else { b }) else { continue };
                    let Some(x) = x else { continue };
                    stop = x;
                    out[1] = y;
                    if st.closed {
                        // (open now: it starts where it was cut)
                        start = y.unwrap_or(start);
                    } else if start.1 == x.1 && start.2 != x.2 {
                        start = (x.0, x.1, !x.2);
                    }
                }
                if open_a {
                    let s = if st.closed { (a - b).rem_euclid(st.len) } else { a };
                    // (found from the near end: a piece cut in two keeps its number on one side only)
                    let from = if st.closed || !open_b { start } else { let mut c = stop; for _ in 0..500 { match other_end(doc, c) { Some(n) => c = n, None => break } } (c.0, c.1, !c.2) };
                    let Some((x, y)) = cut(doc, from, s) else { continue };
                    out[0] = x;
                    if let (Some(y), false) = (y, open_b) {
                        // (the last piece may be the one just cut)
                        if stop.1 == y.1 || x.is_some_and(|x| x.1 == stop.1) {
                            stop = (y.0, y.1, !y.2);
                        }
                    } else if let (Some(x), Some(y)) = (x, y) {
                        if x.1 == stop.1 {
                            stop = (y.0, y.1, !y.2);
                        }
                    }
                }
            }
            // from its far end back to the near one
            let until = out[0].map(|o| o.1);
            let mut cur = stop;
            let mut pieces: Vec<Side> = Vec::new();
            for _ in 0..500 {
                if Some(cur.1) == until || pieces.iter().any(|p| p.1 == cur.1) {
                    break;
                }
                pieces.push(cur);
                match other_end(doc, cur) {
                    Some(n) => cur = n,
                    None => break,
                }
            }
            pieces.reverse();
            let mut segs = Vec::new();
            let mut z = (0.0, 0.0);
            let Some(sp) = pieces.first().and_then(|p| doc.spline(p.0, p.1)).cloned() else { continue };
            for (n, p) in pieces.iter().enumerate() {
                let Some(s) = doc.spline(p.0, p.1) else { continue };
                let c = omsi_geometry::SplineCurve::from_map(s, tile_origin(p.0));
                let g = Seg { start: c.point_at(0.0).truncate(), heading: roads::norm_deg(s.heading), length: s.length, radius: s.radius };
                // (`p.2`: its end lies towards the far end, so it runs the line's way)
                let (z0, z1) = (c.point_at(0.0).z, c.end_point().z);
                if n == 0 { z.0 = if p.2 { z0 } else { z1 }; }
                z.1 = if p.2 { z1 } else { z0 };
                segs.push(if p.2 { g } else { roads::reverse(&g) });
            }
            // (the road type looked at along the line: turned round where its first piece is)
            let mirror = sp.mirror;
            let flip = !pieces[0].2;
            if flip {
                segs = segs.iter().rev().map(roads::reverse).collect();
                z = (z.1, z.0);
                out.swap(0, 1);
            }
            for p in &pieces {
                doc.delete_spline(p.0, p.1);
            }
            let arm = |s: Option<Side>| s.map(|s| crate::junction::Arm { key: s.0, id: s.1, at_end: s.2 });
            let arms = [arm(out[0]), arm(out[1])];
            lines.push(merged::Line { file: sp.file.clone(), mirror, segs, z, open: [arms[0].is_some(), arms[1].is_some()], arms, pulls: Default::default(), median: false, chamfer: 0.0 });
        }
        medians.set(assets, &mut lines);
        match merged::make(doc, assets, content, asphalt.as_deref(), &lines) {
            Ok(_) => {
                if follow {
                    let arms: Vec<crate::junction::Arm> = lines.iter().flat_map(|l| l.arms).flatten().collect();
                    let ends = arm_ends_world(doc, &arms);
                    let centre = ends.iter().sum::<DVec3>() / ends.len().max(1) as f64;
                    let reach = crate::junction::reach(doc, assets, centre, &arms);
                    conform_disc(doc, centre, reach, &ends);
                }
                true
            }
            Err(e) => {
                log::warn!("junction: {e}");
                // (put back as they were)
                for l in &lines {
                    let on = l.arms.map(|a| a.map(|a| (a.key, a.id, a.at_end)));
                    lay_line(doc, l, on);
                }
                false
            }
        }
    }

    /// Before a new road is joined as ever: where it meets others too sharply, or among
    /// junctions there is no room for one more beside, all of them are joined together. Gives
    /// back the new road's pieces as they are then (None: nothing of the kind).
    pub(super) fn join_tangled(&mut self, assets: &mut Assets, made: &[(TileKey, i64)], corners: &[DVec2]) -> Option<Vec<(TileKey, i64)>> {
        let first = made.first()?;
        let me = self.street_of(assets, first.0, first.1)?;
        let mine: Vec<i64> = made.iter().map(|m| m.1).collect();
        let line: Vec<(DVec2, f64)> = {
            let doc = self.doc.as_ref()?;
            made.iter().filter_map(|m| doc.spline(m.0, m.1).map(|s| crate::junction::polyline(&omsi_geometry::SplineCurve::from_map(s, tile_origin(m.0))))).flatten().collect()
        };
        let places: Vec<DVec2> = line.iter().map(|p| p.0).collect();
        let places: Vec<DVec2> = places.iter().copied().chain((0..(me.len / 20.0) as usize).map(|i| me.at(i as f64 * 20.0).0)).collect();
        let streets = self.streets_near(assets, &places, 25.0);
        let meets: Vec<Meet> = self.meets(&streets, &places, 25.0).into_iter().filter(|m| m.on.iter().any(|(i, _)| streets[*i].pieces.iter().any(|p| mine.contains(&p.1)))).collect();
        let plates = self.plates_near(assets, &line, 14.0);
        let beside = self.plate_beside;
        // (what each new meeting is among: meetings, and junctions with their roads)
        let mut spots: Vec<(DVec2, f64, usize, bool, Option<i64>)> = meets
            .iter()
            .map(|m| {
                // (a road that already ended here, which the new one runs past: no crossing to see)
                let ended = m.on.iter().any(|(i, s)| !streets[*i].closed && (*s < 3.0 || *s > streets[*i].len - 3.0) && !streets[*i].pieces.iter().any(|p| mine.contains(&p.1)));
                (m.p, m.need, 1, m.angle < SHARP || ended, None)
            })
            .collect();
        spots.extend(corners.iter().map(|c| (*c, 10.0, 1, true, None)));
        for p in &plates {
            // (started from or run into away from its middle: made again with the road there)
            if beside.contains(&Some(p.0)) {
                if self.had_lights(p.0) {
                    self.toast(tr("The junction lost its traffic lights: a road that joins it beside its middle makes it one of several places", "Перекрёсток остался без светофоров: дорога, примыкающая сбоку от середины, превращает его в несколько мест сразу"));
                }
                spots.push((p.1, p.2, 9, true, Some(p.0)));
                continue;
            }
            // (a junction only passed by is none of the road's business)
            let hit = me_near(&line, p.1) < p.2 * 0.9;
            if !p.3.is_empty() {
                // (passed through, or met just beyond where its roads leave it)
                let ends = self.plate_ends(assets, p.0);
                for m in &meets {
                    if let Some(e) = ends.iter().find(|e| (**e - m.p).length() < m.need + 3.0) {
                        spots.push((*e, m.need, 9, true, Some(p.0)));
                    }
                }
                spots.push((p.1, p.2, 9, true, Some(p.0)));
            } else if hit || meets.iter().any(|m| (m.p - p.1).length() < m.need + p.2 + BETWEEN) {
                // (run right across it: its roads were cut back, so no meeting is seen there)
                let across = self.plate_ends(assets, p.0).iter().any(|e| !crate::junction::crossings(&line, &[(p.1, 0.0), (*e, (*e - p.1).length())]).is_empty());
                spots.push((p.1, p.2, if p.4 > 4 { 2 } else { 1 }, across, Some(p.0)));
            }
        }
        let mut seen = vec![false; spots.len()];
        let mut take: Vec<usize> = Vec::new();
        for i in 0..spots.len() {
            if seen[i] {
                continue;
            }
            seen[i] = true;
            let mut g = vec![i];
            let mut n = 0;
            while n < g.len() {
                let a = spots[g[n]];
                for j in 0..spots.len() {
                    if !seen[j] && (spots[j].0 - a.0).length() < spots[j].1 + a.1 + BETWEEN {
                        seen[j] = true;
                        g.push(j);
                    }
                }
                n += 1;
            }
            if g.iter().any(|k| spots[*k].3) || g.iter().map(|k| spots[*k].2).sum::<usize>() >= 2 && g.iter().any(|k| spots[*k].4.is_none()) {
                take.extend(g);
            }
        }
        if take.is_empty() {
            return None;
        }
        let places: Vec<DVec2> = take.iter().map(|i| spots[*i].0).collect();
        let mut gone: Vec<i64> = take.iter().filter_map(|i| spots[*i].4).collect();
        gone.sort_unstable();
        gone.dedup();
        for id in gone {
            self.dissolve(assets, id);
        }
        let more: Vec<DVec2> = plates.iter().filter(|p| take.iter().any(|i| spots[*i].4 == Some(p.0))).flat_map(|p| p.3.iter().flat_map(|l| l.segs.iter().map(|s| s.start))).collect();
        let places: Vec<DVec2> = places.into_iter().chain(more).collect();
        self.join_together(assets, &places, 18.0);
        let doc = self.doc.as_ref()?;
        let file = self.road_type.clone().unwrap_or_default();
        let mut out: Vec<(TileKey, i64)> =
            doc.tiles
                .iter()
                .flat_map(|(k, t)| t.tile.splines.iter().filter(|s| !s.deleted && s.file.eq_ignore_ascii_case(&file)).map(move |s| (*k, s)))
                .filter(|(k, s)| { let c = omsi_geometry::SplineCurve::from_map(s, tile_origin(*k)); [0.1, 0.5, 0.9].iter().all(|t| me_near(&line, c.point_at(s.length * t).truncate()) < 0.3) })
                .map(|(k, s)| (k, s.id))
                .collect();
        // (as they are drawn, the first and the last the ones that reach its ends)
        let along = |x: &(TileKey, i64)| doc.spline(x.0, x.1).map(|s| { let p = omsi_geometry::SplineCurve::from_map(s, tile_origin(x.0)).point_at(s.length * 0.5).truncate(); let mut at = 0.0; let mut best = (f64::MAX, 0.0); for w in line.windows(2) { let d = roads::dist_to_segment(p, w[0].0, w[1].0); if d < best.0 { best = (d, at + (p - w[0].0).length()); } at += (w[1].0 - w[0].0).length(); } best.1 }).unwrap_or(0.0);
        out.sort_by(|a, b| along(a).total_cmp(&along(b)));
        Some(out)
    }

    /// "Make the junctions round here again": every junction of openMapper's in the circle taken
    /// apart into its roads, and all the roads there joined anew, together. The map author's own
    /// junctions are left. One undo step. How many were made.
    pub fn remake_junctions(&mut self, assets: &mut Assets, at: DVec2, r: f64) -> usize {
        let Some(doc) = self.doc.as_mut() else { return 0 };
        self.history.begin(tr("Junctions made again", "Перекрёстки построены заново"));
        let keys: Vec<TileKey> = doc.tiles.keys().copied().collect();
        for k in keys {
            self.history.touch_tile(doc, k);
        }
        self.history.touch_global(doc);
        // (the author's places looked for before anything is moved)
        let keep = self.authors_places(assets);
        // (all over the circle, and all over what the junctions taken apart covered)
        let n = (r / 15.0).ceil() as i32;
        let mut places: Vec<DVec2> = (-n..=n).flat_map(|i| (-n..=n).map(move |j| DVec2::new(i as f64, j as f64) * 15.0)).filter(|d| d.length() <= r).map(|d| at + d).collect();
        for p in self.plates_near(assets, &[(at, 0.0), (at, 0.0)], r) {
            if (p.1 - at).length() > r && p.3.is_empty() {
                continue;
            }
            if self.dissolve(assets, p.0) {
                places.push(p.1);
                places.extend((0..8).map(|i| p.1 + roads::dir(i as f64 * 45.0) * p.2 * 0.6));
                places.extend(p.3.iter().flat_map(|l| l.segs.iter().map(|s| s.start)));
            }
        }
        self.aj_keep = Some(keep);
        self.aj_area = Some((at, r));
        let made = self.join_together(assets, &places, 18.0);
        self.aj_keep = None;
        self.aj_area = None;
        for id in self.orphaned_junctions(assets) {
            self.rebuild_junction(assets, id);
        }
        self.finish_step();
        made
    }

    /// The junctions the road being drawn would make, for the guide shown before the click: each
    /// the circles (place, radius) of what is made one.
    pub(super) fn junctions_ahead(&self, assets: &mut Assets) -> Vec<Vec<(DVec3, f64)>> {
        let Some((segs, z0, z1, _)) = self.road_plan.as_ref() else { return Vec::new() };
        let total = roads::total_length(segs);
        if total < 3.0 {
            return Vec::new();
        }
        let half = self.road_type.as_deref().and_then(|r| assets.spline(r)).map(|m| m.half_width as f64).unwrap_or(4.0);
        let mut plan = Street { pieces: Vec::new(), closed: false, pts: Vec::new(), len: total, half, z: vec![(0.0, *z0), (total, *z1)] };
        let mut at = 0.0;
        for s in segs {
            let n = if s.radius == 0.0 { 1 } else { s.length.ceil().max(1.0) as usize };
            for i in usize::from(!plan.pts.is_empty())..=n {
                let t = s.length * i as f64 / n as f64;
                plan.pts.push((s.point(t), at + t));
            }
            at += s.length;
        }
        let places: Vec<DVec2> = (0..=(total / 30.0).ceil() as usize).map(|i| plan.at((i as f64 * 30.0).min(total)).0).collect();
        let mut streets = self.streets_near(assets, &places, 35.0);
        let me = streets.len();
        let line = plan.pts.clone();
        streets.push(plan);
        let mut spots: Vec<(DVec3, f64, bool)> = self.meets(&streets, &places, 35.0).into_iter().filter_map(|m| m.on.iter().find(|o| o.0 == me).map(|o| (m.p.extend(streets[me].height(o.1)), m.need, true))).collect();
        for p in self.plates_near(assets, &line, 8.0) {
            let z = streets[me].height(streets[me].nearest(p.1).1);
            spots.push((p.1.extend(z), p.2, me_near(&line, p.1) < p.2 * 0.9));
        }
        let mut out: Vec<Vec<(DVec3, f64)>> = Vec::new();
        let mut left = spots;
        while let Some(first) = left.pop() {
            let mut g = vec![first];
            let mut i = 0;
            while i < g.len() {
                let a = g[i];
                left.retain(|b| { let near = (b.0 - a.0).truncate().length() < a.1 + b.1 + BETWEEN; if near { g.push(*b) } !near });
                i += 1;
            }
            // (a junction only passed by is none of its business)
            if g.iter().any(|s| s.2) {
                out.push(g.into_iter().map(|s| (s.0, s.1)).collect());
            }
        }
        out
    }

    /// A merged junction one of whose roads was moved or taken away: made again from its roads.
    pub(super) fn remake_merged(&mut self, assets: &mut Assets, id: i64) {
        let Some(at) = self.doc.as_ref().and_then(|d| d.tiles.iter().find_map(|(k, t)| t.tile.objects.iter().find(|o| o.id == id).map(|o| tile_origin(*k) + DVec2::new(o.pos[0], o.pos[1])))) else { return };
        let ends = self.plate_ends(assets, id);
        if let Some(doc) = self.doc.as_mut() {
            let keys: Vec<TileKey> = doc.tiles.keys().copied().collect();
            for k in keys {
                self.history.touch_tile(doc, k);
            }
            self.history.touch_global(doc);
        }
        let k = self.doc.as_ref().and_then(|d| d.tiles.iter().find(|(_, t)| t.tile.objects.iter().any(|o| o.id == id)).map(|(k, _)| *k));
        if k.is_some_and(|k| !self.pending_arms.contains_key(&id) && self.merged_again(assets, k, id)) {
            return;
        }
        if self.dissolve(assets, id) {
            let places: Vec<DVec2> = ends.iter().map(|e| (*e + at) * 0.5).chain([at]).chain(ends.iter().copied()).collect();
            self.join_together(assets, &places, 18.0);
        }
    }

    /// The place on a merged junction's roads nearest `p`, where `p` lies on one: a road drawn
    /// there meets that road, not the junction's middle.
    pub(super) fn on_merged(&self, assets: &mut Assets, p: DVec2) -> Option<DVec3> {
        let plates = self.plates_near(assets, &[(p, 0.0), (p, 0.0)], 8.0);
        plates
            .iter()
            .flat_map(|x| &x.3)
            .flat_map(|l| { let total: f64 = l.segs.iter().map(|s| s.length).sum::<f64>().max(0.01); let mut at = 0.0; l.segs.iter().flat_map(move |s| { let n = (s.length / 0.5).ceil().max(1.0) as usize; let a = at; at += s.length; (0..=n).map(move |i| { let t = s.length * i as f64 / n as f64; s.point(t).extend(l.z.0 + (l.z.1 - l.z.0) * (a + t) / total) }) }).collect::<Vec<_>>() })
            .min_by(|a, b| (a.truncate() - p).length().total_cmp(&(b.truncate() - p).length()))
            .filter(|q| (q.truncate() - p).length() < 6.0)
    }
}

/// The roads of an ordinary junction brought to where its arms end now (cut back further, or
/// let out, since it was made); the arms they take in are taken off `held`.
fn refit(doc: &Document, was: Vec<merged::Line>, held: &mut Vec<Side>) -> Vec<merged::Line> {
    let mut out = Vec::new();
    for mut l in was {
        for e in 0..2 {
            if !l.open[e] {
                continue;
            }
            // (looked at from its other end, so that the end in hand is always the last)
            if e == 0 {
                l.segs = l.segs.iter().rev().map(roads::reverse).collect();
            }
            let last = *l.segs.last().unwrap();
            let (p, h) = (last.end(), last.end_heading());
            let found = held
                .iter()
                .enumerate()
                .filter_map(|(i, a)| crate::roundabout::back_along(doc, *a, 0.0).map(|(q, into)| (i, q.truncate(), into)))
                .filter(|(_, q, into)| (*q - p).length() < 40.0 && roads::signed_deg(into + 180.0 - h).abs() < 40.0 && ((*q - p).perp_dot(roads::dir(h))).abs() < 2.0 + (*q - p).length() * 0.3)
                .min_by(|a, b| (a.1 - p).length().total_cmp(&(b.1 - p).length()));
            match found {
                Some((i, q, into)) => {
                    if (q - p).dot(roads::dir(h)) > 0.05 {
                        match roads::biarc(p, roads::norm_deg(h), q, roads::norm_deg(into + 180.0)).or_else(|| roads::straight(p, q).map(|s| vec![s])) {
                            Some(more) => l.segs.extend(more),
                            None => if let Some(s) = l.segs.last_mut() { s.length += (q - p).length() },
                        }
                    } else {
                        // (the road reaches further in now: the line ends there)
                        let mut at = 0.0;
                        let mut best = (f64::MAX, 0.0);
                        for s in &l.segs {
                            let n = (s.length / 0.1).ceil().max(1.0) as usize;
                            for k in 0..=n {
                                let t = s.length * k as f64 / n as f64;
                                let d = (s.point(t) - q).length();
                                if d < best.0 { best = (d, at + t); }
                            }
                            at += s.length;
                        }
                        let mut left = best.1;
                        l.segs = l.segs.iter().filter_map(|s| { let t = left.min(s.length); left -= t; (t > 0.02).then(|| s.piece(0.0, t)) }).collect();
                    }
                    held.remove(i);
                }
                None => l.open[e] = false,
            }
            if e == 0 {
                l.segs = l.segs.iter().rev().map(roads::reverse).collect();
            }
            if l.segs.is_empty() {
                break;
            }
        }
        if !l.segs.is_empty() && (l.open[0] || l.open[1]) {
            out.push(l);
        }
    }
    out
}

/// The road from `side` (its end at a junction's middle, before it is cut back) outwards.
pub(super) fn run_from(doc: &Document, side: Side, len: f64) -> Vec<Seg> {
    let (mut cur, mut left, mut out) = (side, len, Vec::new());
    for _ in 0..64 {
        let Some(s) = doc.spline(cur.0, cur.1) else { break };
        let c = omsi_geometry::SplineCurve::from_map(s, tile_origin(cur.0));
        let g = Seg { start: c.point_at(0.0).truncate(), heading: roads::norm_deg(s.heading), length: s.length, radius: s.radius };
        let g = if cur.2 { roads::reverse(&g) } else { g };
        out.push(g.piece(0.0, left.min(g.length)));
        left -= g.length;
        match other_end(doc, cur) {
            Some(n) if left > 0.02 => cur = n,
            _ => break,
        }
    }
    out
}

/// The roads that run through a junction about to be made: `through`, pairs of sides that are
/// one road, and `into`, roads that end there; each with how far it is cut back.
pub(super) fn roads_through(doc: &Document, through: &[[(Option<Side>, f64); 2]], into: &[(Side, f64)]) -> Vec<merged::Line> {
    let type_of = |s: &Side| doc.spline(s.0, s.1).map(|x| (x.file.clone(), x.mirror));
    let mut out = Vec::new();
    let mut one = |a: Option<(Side, f64)>, b: Option<(Side, f64)>| {
        let Some((file, mirror)) = a.or(b).and_then(|x| type_of(&x.0)) else { return };
        // (along the spline's own way: from the side whose spline ends here to the other)
        let ends_here = |x: &Option<(Side, f64)>| x.as_ref().is_some_and(|x| x.0 .2);
        let (a, b) = if ends_here(&b) || (a.is_some() && !ends_here(&a)) { (b, a) } else { (a, b) };
        let mut segs: Vec<Seg> = a.map(|(s, l)| run_from(doc, s, l).iter().rev().map(roads::reverse).collect()).unwrap_or_default();
        segs.extend(b.map(|(s, l)| run_from(doc, s, l)).unwrap_or_default());
        segs.retain(|s| s.length > 0.02);
        if segs.is_empty() {
            return;
        }
        let z = |s: Side| crate::roundabout::back_along(doc, s, 0.0).map(|p| p.0.z).unwrap_or(0.0);
        let h = a.or(b).map(|x| z(x.0)).unwrap_or(0.0);
        out.push(merged::Line { file, mirror, segs, z: (h, h), arms: [None; 2], open: [a.is_some(), b.is_some()], pulls: Default::default(), median: false, chamfer: 0.0 });
    };
    for [a, b] in through {
        one(a.0.map(|s| (s, a.1)), b.0.map(|s| (s, b.1)));
    }
    for r in into {
        one(Some(*r), None);
    }
    out
}

/// Have the junction just made keep the roads it was made of.
pub(super) fn remember(doc: &Document, content: &std::path::Path, id: i64, lines: &[merged::Line]) {
    let Some((k, o)) = doc.tiles.iter().find_map(|(k, t)| t.tile.objects.iter().find(|o| o.id == id).map(|o| (*k, o))) else { return };
    merged::remember(&omsi_cfg::resolve_path(content, &o.file), doc.object_world(k, o, true), o.rot[0], lines);
}

fn me_near(line: &[(DVec2, f64)], p: DVec2) -> f64 {
    line.windows(2).map(|w| roads::dist_to_segment(p, w[0].0, w[1].0)).fold(f64::MAX, f64::min)
}

/// A junction's road laid on the map again, joined to the roads that went on from it.
fn lay_line(doc: &mut Document, l: &merged::Line, on: [Option<Side>; 2]) {
    let total = roads::total_length(&l.segs).max(0.01);
    let ids: Vec<i64> = l.segs.iter().map(|_| doc.new_id()).collect();
    let mut at = 0.0;
    let mut keys = Vec::new();
    for (i, s) in l.segs.iter().enumerate() {
        let k = tile_of(s.start);
        let k = if doc.tiles.contains_key(&k) { k } else { tile_of(s.point(s.length * 0.5)) };
        keys.push(k);
        let org = tile_origin(k);
        let z = |t: f64| l.z.0 + (l.z.1 - l.z.0) * t / total;
        let grade = (l.z.1 - l.z.0) / total * 100.0;
        let sp = MapSpline {
            file: l.file.clone(),
            id: ids[i],
            pos: [s.start.x - org.x, s.start.y - org.y, z(at)],
            heading: roads::norm_deg(s.heading),
            length: s.length,
            radius: s.radius,
            grad_start: grade,
            grad_end: grade,
            delta_h: Some(z(at + s.length) - z(at)),
            is_h: true,
            mirror: l.mirror,
            prev_id: if i > 0 { ids[i - 1] } else { on[0].map(|e| e.1).unwrap_or(0) },
            next_id: if i + 1 < ids.len() { ids[i + 1] } else { on[1].map(|e| e.1).unwrap_or(0) },
            ..Default::default()
        };
        at += s.length;
        if let Some(t) = doc.tiles.get_mut(&k) {
            t.tile.splines.push(sp);
            t.touch_content();
        }
    }
    for (e, mine) in on.iter().zip([ids[0], *ids.last().unwrap()]) {
        let Some((k, id, at_end)) = *e else { continue };
        if let Some(t) = doc.tiles.get_mut(&k) {
            if let Some(s) = t.tile.splines.iter_mut().find(|s| s.id == id) {
                if at_end { s.next_id = mine } else { s.prev_id = mine }
            }
            t.touch_content();
        }
    }
}
