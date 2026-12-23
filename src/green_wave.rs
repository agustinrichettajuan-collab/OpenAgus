//! A green wave: the lights along a road timed so that who drives at one speed and passes the
//! first on green finds the others green too. Every junction gets the same cycle, and its
//! program begins as much later as the drive to it takes.

use glam::DVec2;

use crate::assets::Assets;
use crate::doc::{tile_origin, Sel, TileKey};
use crate::editor::Editor;
use crate::i18n::tr;
use crate::junction::Arm;
use crate::roads;

/// Which way the wave runs, as the road was drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Way {
    #[default]
    Along,
    Against,
    /// As good as it gets both ways at once.
    Both,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Wave {
    /// km/h.
    pub speed: f64,
    pub way: Way,
}

impl Default for Wave {
    fn default() -> Self {
        Wave { speed: 40.0, way: Way::Along }
    }
}

/// What came of it: the junctions timed, their cycle (s), and how long the green lasts that
/// goes through them all, along the road and against it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Done {
    pub lights: usize,
    pub cycle: f64,
    pub bands: [f64; 2],
}

fn num(v: f64) -> String {
    let r = (v * 10.0).round() / 10.0;
    if r.fract() == 0.0 { format!("{r:.0}") } else { format!("{r:.1}") }
}

/// A light program as it is written in an object, begun `by` seconds later: each light's phases
/// turned round the cycle.
pub fn later(text: &str, by: f64) -> String {
    let lines: Vec<&str> = text.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
    let after = |i: usize| lines.get(i).and_then(|l| l.parse::<f64>().ok());
    let Some(cycle) = lines.iter().position(|l| *l == "[traffic_lights_group]").and_then(|i| after(i + 1)).filter(|c| *c > 1.0) else { return text.to_string() };
    let by = by.rem_euclid(cycle);
    if by < 0.05 {
        return text.to_string();
    }
    let mut out = format!("[traffic_lights_group]\n{}\n\n", num(cycle));
    let mut i = 0;
    while i < lines.len() {
        if lines[i] != "[traffic_light]" {
            i += 1;
            continue;
        }
        let name = lines.get(i + 1).copied().unwrap_or("");
        i += 2;
        let mut phases: Vec<(i32, f64)> = Vec::new();
        while lines.get(i) == Some(&"[phase]") {
            phases.push((after(i + 1).unwrap_or(0.0) as i32, after(i + 2).unwrap_or(0.0)));
            i += 3;
        }
        // (the last lasts to the cycle's end, whatever it says)
        let run: f64 = phases.iter().map(|p| p.1).sum();
        if let Some(l) = phases.last_mut() {
            l.1 += (cycle - run).max(0.0);
        }
        // the end of the cycle comes first now
        let cut = cycle - by;
        let (mut head, mut tail, mut t) = (Vec::new(), Vec::new(), 0.0);
        for (s, d) in phases {
            let before = (cut - t).clamp(0.0, d);
            if before > 1e-6 {
                tail.push((s, before));
            }
            if d - before > 1e-6 {
                head.push((s, d - before));
            }
            t += d;
        }
        for p in tail {
            match head.last_mut() {
                Some(l) if l.0 == p.0 => l.1 += p.1,
                _ => head.push(p),
            }
        }
        out += &format!("[traffic_light]\n{name}\n\n");
        for (s, d) in head {
            out += &format!("[phase]\n{s}\n{}\n\n", num(d));
        }
    }
    out
}

/// A junction on the road: where it is, how far along the road its stop lines are (the way the
/// road was drawn, and the other), and the headings of the traffic that comes to them.
#[derive(Debug, Clone)]
struct Stop {
    at: DVec2,
    s: [f64; 2],
    heading: [f64; 2],
}

/// A green: when in the cycle it begins, and how long it lasts.
type Green = (f64, f64);

/// How long a green goes through them all for a drive at `v` m/s with these delays: every
/// second of the cycle tried, the longest run of them that is green everywhere.
fn band(greens: &[Green], dist: &[f64], delays: &[f64], v: f64, cycle: f64) -> f64 {
    let step = 0.5;
    let n = (cycle / step).round() as usize;
    let free: Vec<bool> = (0..n).map(|i| {
        let t = i as f64 * step;
        greens.iter().zip(dist).zip(delays).all(|((g, d), o)| (t + d / v - o - g.0).rem_euclid(cycle) < g.1)
    }).collect();
    if free.iter().all(|f| *f) {
        return cycle;
    }
    let (mut best, mut run) = (0usize, 0usize);
    for i in 0..2 * n {
        run = if free[i % n] { run + 1 } else { 0 };
        best = best.max(run);
    }
    best as f64 * step
}

/// The delays for one wave: the greens' middles meet the drive, so junctions of longer and
/// shorter green share what they have.
fn one_way(greens: &[Green], dist: &[f64], v: f64, cycle: f64) -> Vec<f64> {
    greens.iter().zip(dist).map(|(g, d)| (d / v - g.0 - g.1 / 2.0).rem_euclid(cycle)).collect()
}

/// The delays that let the most through both ways: from each single wave, one junction at a
/// time moved while that helps.
fn both_ways(greens: &[[Green; 2]], dist: &[[f64; 2]], v: f64, cycle: f64) -> Vec<f64> {
    let side = |w: usize| -> (Vec<Green>, Vec<f64>) { (greens.iter().map(|g| g[w]).collect(), dist.iter().map(|d| d[w]).collect()) };
    let (a, b) = (side(0), side(1));
    let worth = |o: &[f64]| { let (x, y) = (band(&a.0, &a.1, o, v, cycle), band(&b.0, &b.1, o, v, cycle)); x.min(y) * 3.0 + x + y };
    let half: Vec<f64> = greens.iter().zip(dist).map(|(g, d)| { let o = d[0] / v - g[0].0 - g[0].1 / 2.0; ((o / (cycle / 2.0)).round() * cycle / 2.0).rem_euclid(cycle) }).collect();
    let mut best: Option<(f64, Vec<f64>)> = None;
    let mut starts = vec![one_way(&a.0, &a.1, v, cycle), one_way(&b.0, &b.1, v, cycle), half];
    // (and from a good many scattered ones: the best is often far from either wave)
    let mut seed = 0x2545_f491u32;
    for _ in 0..16 {
        starts.push(greens.iter().map(|_| { seed ^= seed << 13; seed ^= seed >> 17; seed ^= seed << 5; (seed % 1000) as f64 / 1000.0 * cycle }).collect());
    }
    for start in starts {
        let mut o = start;
        let mut now = worth(&o);
        for _ in 0..6 {
            let before = now;
            for i in 0..o.len() {
                let keep = o[i];
                let mut pick = keep;
                let mut t = 0.0;
                while t < cycle {
                    o[i] = t;
                    let w = worth(&o);
                    if w > now + 1e-9 {
                        (now, pick) = (w, t);
                    }
                    t += 2.0;
                }
                o[i] = pick;
            }
            if now <= before + 1e-9 {
                break;
            }
        }
        if best.as_ref().is_none_or(|b| now > b.0) {
            best = Some((now, o));
        }
    }
    best.map(|b| b.1).unwrap_or_default()
}

impl Editor {
    /// The junctions along the road a piece is of, through every one straight ahead.
    fn stops_along(&self, assets: &mut Assets, k: TileKey, id: i64) -> Vec<Stop> {
        let plates: Vec<(i64, DVec2, Vec<Arm>)> = {
            let ids = self.own_plates();
            let Some(doc) = self.doc.as_ref() else { return Vec::new() };
            let at: Vec<(i64, DVec2)> = doc.tiles.iter().flat_map(|(k, t)| t.tile.objects.iter().filter(|o| ids.contains(&o.id)).map(move |o| (o.id, tile_origin(*k) + DVec2::new(o.pos[0], o.pos[1])))).collect();
            at.into_iter().map(|(id, p)| (id, p, self.arms_of_plate(assets, id))).collect()
        };
        let Some(doc) = self.doc.as_ref() else { return Vec::new() };
        // (an end of a piece: the point, the heading out of the piece there)
        let end = |k: TileKey, id: i64, at_end: bool| -> Option<(DVec2, f64)> {
            let s = doc.spline(k, id)?;
            let c = omsi_geometry::SplineCurve::from_map(s, tile_origin(k));
            Some(if at_end { (c.end_point().truncate(), c.heading_at(s.length)) } else { (c.point_at(0.0).truncate(), c.heading_at(0.0) + 180.0) })
        };
        // on from a piece, the way `forward` says, to the road's end; what is met on the way
        let walk = |k: TileKey, id: i64, forward: bool| -> (Vec<Stop>, (TileKey, i64, bool)) {
            let (mut key, mut id, mut fwd) = (k, id, forward);
            let mut run = 0.0;
            let mut stops: Vec<Stop> = Vec::new();
            let mut seen = std::collections::HashSet::from([id]);
            while let Some(s) = doc.spline(key, id) {
                run += s.length;
                let next = if fwd { s.next_id } else { s.prev_id };
                if let Some((nk, n)) = doc.find_spline(next).filter(|_| next != 0) {
                    if !seen.insert(n.id) {
                        break;
                    }
                    fwd = n.prev_id == id;
                    (key, id) = (nk, n.id);
                    continue;
                }
                let Some((p, h)) = end(key, id, fwd) else { break };
                let Some((_, at, arms)) = plates.iter().find(|x| x.2.iter().any(|a| a.id == id && a.at_end == fwd)) else { break };
                let ahead = arms.iter().filter(|a| a.id != id).filter_map(|a| end(a.key, a.id, a.at_end).map(|e| (a, e))).filter(|(_, e)| roads::signed_deg(e.1 + 180.0 - h).abs() < 35.0 && (e.0 - p).perp_dot(roads::dir(h)).abs() < 3.0 + (e.0 - p).length() * 0.35).min_by(|a, b| roads::signed_deg(a.1.1 + 180.0 - h).abs().total_cmp(&roads::signed_deg(b.1.1 + 180.0 - h).abs()));
                let Some((a, (q, out))) = ahead else { break };
                let gap = (q - p).length();
                stops.push(Stop { at: *at, s: [run, run + gap], heading: [roads::norm_deg(h), roads::norm_deg(out)] });
                run += gap;
                if !seen.insert(a.id) {
                    break;
                }
                (key, id, fwd) = (a.key, a.id, !a.at_end);
            }
            (stops, (key, id, fwd))
        };
        // (back to where the road begins first, and from there along all of it)
        let (_, (k0, id0, f0)) = walk(k, id, false);
        walk(k0, id0, !f0).0
    }

    /// The greens of the traffic coming along the road (`headings`: the way it was drawn, and
    /// the other) in a junction's program, and the cycle. None: no lights for one of them.
    fn greens_at(&self, at: DVec2, headings: [f64; 2]) -> Option<([Green; 2], f64)> {
        let (doc, content) = (self.doc.as_ref()?, self.content_dir.as_deref()?);
        let (o, _) = self.lit_plate(at)?;
        let _ = doc;
        let sco = omsi_scenery::sco::SceneryObject::load(&omsi_cfg::resolve_path(content, &o.0)).ok()?;
        let cycle = sco.traffic_lights_group? as f64;
        let green = |h: f64| -> Option<Green> {
            // (the light most of the ways straight on from there wait at)
            let mut votes: std::collections::BTreeMap<i32, usize> = Default::default();
            for (p, l) in sco.paths.iter().zip(&sco.path_traffic_light) {
                let way = roads::norm_deg(p.end[0] as f64 + o.1);
                let turns = p.end[1].abs() > 0.1 && p.end[1].abs() < 60.0;
                if p.kind == 0 && *l >= 0 && !turns && roads::signed_deg(way - h).abs() < 25.0 {
                    *votes.entry(*l).or_default() += 1;
                }
            }
            let light = *votes.iter().max_by_key(|v| v.1)?.0;
            let phases = &sco.traffic_lights.get(light as usize)?.phases;
            let (mut t, mut from, mut long) = (0.0, None, 0.0);
            let mut first_run = 0.0;
            for p in phases {
                let on = (6..=8).contains(&p.state);
                if on {
                    if from.is_none() || t > from.unwrap_or(0.0) + long + 1e-3 {
                        if from == Some(0.0) {
                            first_run = long;
                        }
                        (from, long) = (Some(t), 0.0);
                    }
                    long += p.duration as f64;
                }
                t += p.duration as f64;
            }
            // (a green over the cycle's end)
            let from = from?;
            if from + long > cycle - 1e-3 {
                long += first_run;
            }
            Some((from, long))
        };
        Some(([green(headings[0])?, green(headings[1])?], cycle))
    }

    /// The junction plate standing at a place: its file and heading, and its number.
    fn lit_plate(&self, at: DVec2) -> Option<((String, f64), (TileKey, i64))> {
        let ids = self.own_plates();
        self.doc.as_ref()?.tiles.iter().flat_map(|(k, t)| t.tile.objects.iter().filter(|o| ids.contains(&o.id)).map(move |o| ((tile_origin(*k) + DVec2::new(o.pos[0], o.pos[1]) - at).length(), *k, o))).filter(|x| x.0 < 3.0).min_by(|a, b| a.0.total_cmp(&b.0)).map(|x| ((x.2.file.clone(), x.2.rot[0]), (x.1, x.2.id)))
    }

    /// The lights along the selected road timed for a wave (one undo step); why not, said.
    pub fn green_wave(&mut self, assets: &mut Assets, w: Wave) -> Option<Done> {
        let picked = self.selection().into_iter().find_map(|s| if let Sel::Spline(k, id) = s { Some((k, id)) } else { None })?;
        let all = self.stops_along(assets, picked.0, picked.1);
        // (a crossing on request keeps a clock of its own)
        let lit: Vec<Stop> = all.into_iter().filter(|s| self.lit_plate(s.at).is_some_and(|(_, (k, id))| { let o = self.junction_options_of(k, id); o.lights && !o.mid_crossing && !o.plan.as_ref().is_some_and(|p| p.template == crate::signal_plan::Template::OnRequest) })).collect();
        if lit.len() < 2 {
            self.error(tr("A green wave needs two junctions with traffic lights or more along this road", "Зелёной волне нужно не меньше двух перекрёстков со светофорами вдоль этой дороги"));
            return None;
        }
        let v = (w.speed / 3.6).max(2.0);
        self.history.begin(tr("Green wave", "Зелёная волна"));
        if let Some(doc) = self.doc.as_ref() {
            for k in doc.tiles.keys() {
                self.history.touch_tile(doc, *k);
            }
            self.history.touch_global(doc);
        }
        // each with its program from its own beginning, to see what it has
        let set = |ed: &mut Editor, assets: &mut Assets, at: DVec2, f: &dyn Fn(&mut crate::junction::Options)| {
            if let Some((_, (k, id))) = ed.lit_plate(at) {
                let mut o = ed.junction_options_of(k, id);
                let was = o.clone();
                f(&mut o);
                if o != was {
                    ed.junction_options.insert(id, o.clone());
                    ed.pending_options.insert(id, o);
                    ed.rebuild_junction(assets, id);
                }
            }
        };
        for s in &lit {
            set(self, assets, s.at, &|o| o.delay = 0.0);
        }
        let found: Vec<Option<([Green; 2], f64)>> = lit.iter().map(|s| self.greens_at(s.at, s.heading)).collect();
        if found.iter().any(|f| f.is_none()) {
            let doc = self.doc.as_mut()?;
            self.history.rollback(doc);
            self.junction_options.clear();
            self.error(tr("The lights along this road could not be read", "Светофоры вдоль этой дороги не удалось прочитать"));
            return None;
        }
        let found: Vec<([Green; 2], f64)> = found.into_iter().flatten().collect();
        // the longest cycle is everybody's; what the others lack goes to this road's green
        let mut cycle = found.iter().map(|f| f.1).fold(0.0, f64::max).ceil();
        let whole = lit.last().map(|s| s.s[1]).unwrap_or(0.0);
        // (against the road's way, the stop line is met on the junction's far side)
        let dist: Vec<[f64; 2]> = lit.iter().map(|s| [s.s[0], whole - s.s[1]]).collect();
        if w.way == Way::Both {
            // (both ways fit one another at some cycles only: a longer one may be worth it)
            let worth = |c: f64| -> f64 {
                let g: Vec<[Green; 2]> = found.iter().map(|(g, own)| g.map(|x| (x.0, x.1 + c - own))).collect();
                let o = both_ways(&g, &dist, v, c);
                let side = |x: usize| band(&g.iter().map(|g| g[x]).collect::<Vec<_>>(), &dist.iter().map(|d| d[x]).collect::<Vec<_>>(), &o, v, c);
                side(0).min(side(1)) / c
            };
            let base = cycle;
            let mut most = worth(base);
            for k in 1..=5 {
                let c = base + 8.0 * k as f64;
                let x = worth(c);
                if x > most + 0.03 {
                    (most, cycle) = (x, c);
                }
            }
        }
        for (s, (g, c)) in lit.iter().zip(&found) {
            let more = cycle - c;
            let from = g[0].0;
            set(self, assets, s.at, &|o| match &mut o.plan {
                Some(p) => {
                    let between = p.times.yellow + p.times.all_red + p.times.red_yellow;
                    let mut t = 0.0;
                    let mut k = 0;
                    for (i, green) in p.times.greens.iter().enumerate() {
                        if (t - from).abs() < 1.0 {
                            k = i;
                        }
                        t += green + between;
                    }
                    if let Some(x) = p.times.greens.get_mut(k) {
                        *x += more;
                    }
                }
                // (the main road's green comes two seconds into the cycle)
                None if from < 4.0 => o.main_green += more,
                None => o.side_green += more,
            });
        }
        let greens: Vec<[Green; 2]> = lit.iter().filter_map(|s| self.greens_at(s.at, s.heading).map(|g| g.0)).collect();
        if greens.len() != lit.len() {
            let doc = self.doc.as_mut()?;
            self.history.rollback(doc);
            self.junction_options.clear();
            return None;
        }
        let side = |x: usize| -> (Vec<Green>, Vec<f64>) { (greens.iter().map(|g| g[x]).collect(), dist.iter().map(|d| d[x]).collect()) };
        let mut delays = match w.way {
            Way::Along => { let (g, d) = side(0); one_way(&g, &d, v, cycle) }
            Way::Against => { let (g, d) = side(1); one_way(&g, &d, v, cycle) }
            Way::Both => both_ways(&greens, &dist, v, cycle),
        };
        // (the first keeps its own time)
        let first = delays[0];
        delays.iter_mut().for_each(|d| *d = (((*d - first).rem_euclid(cycle)) * 10.0).round() / 10.0 % cycle);
        for (s, d) in lit.iter().zip(&delays) {
            set(self, assets, s.at, &|o| o.delay = *d);
        }
        self.finish_step();
        let bands = [0, 1].map(|x| { let (g, d) = side(x); band(&g, &d, &delays, v, cycle) });
        Some(Done { lights: lit.len(), cycle, bands })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_program_begins_later_and_says_the_same() {
        let t = "[traffic_lights_group]\n59\n\n[traffic_light]\nMain road\n\n[phase]\n3\n2\n\n[phase]\n6\n30\n\n[phase]\n9\n3\n\n[phase]\n0\n0\n\n[traffic_light]\nSide roads\n\n[phase]\n0\n37\n\n[phase]\n3\n2\n\n[phase]\n6\n15\n\n[phase]\n9\n3\n\n[phase]\n0\n0\n\n";
        let state = |t: &str, light: usize, at: f64| -> i32 {
            let l: Vec<&str> = t.lines().filter(|l| !l.is_empty()).collect();
            let from = l.iter().enumerate().filter(|x| *x.1 == "[traffic_light]").nth(light).unwrap().0 + 2;
            let (mut i, mut run, mut s) = (from, 0.0, 0);
            while l.get(i) == Some(&"[phase]") {
                s = l[i + 1].parse().unwrap();
                run += l[i + 2].parse::<f64>().unwrap();
                if at < run {
                    return s;
                }
                i += 3;
            }
            s
        };
        assert_eq!(later(t, 0.0), t);
        for by in [1.0, 20.0, 40.5, 58.0] {
            let u = later(t, by);
            for light in 0..2 {
                for k in 0..118 {
                    let at = k as f64 * 0.5 + 0.25;
                    assert_eq!(state(&u, light, at), state(t, light, (at - by).rem_euclid(59.0)), "{by} {light} {at}");
                }
            }
        }
    }

    #[test]
    fn a_wave_goes_through() {
        // six junctions 210 m apart, greens of 30 s of 80 at different moments
        let greens: Vec<Green> = [2.0, 40.0, 2.0, 0.0, 41.0, 2.0].iter().map(|s| (*s, 30.0)).collect();
        let dist: Vec<f64> = (0..6).map(|i| 210.0 * i as f64).collect();
        let v = 40.0 / 3.6;
        let d = one_way(&greens, &dist, v, 80.0);
        assert!(band(&greens, &dist, &d, v, 80.0) > 28.5);
        assert!(band(&greens, &dist, &[0.0; 6], v, 80.0) < 5.0);
        let back: Vec<f64> = dist.iter().map(|x| 1050.0 - x).collect();
        let g2: Vec<[Green; 2]> = greens.iter().map(|g| [*g; 2]).collect();
        let d2: Vec<[f64; 2]> = dist.iter().zip(&back).map(|(a, b)| [*a, *b]).collect();
        let o = both_ways(&g2, &d2, v, 80.0);
        let (a, b) = (band(&greens, &dist, &o, v, 80.0), band(&greens, &back, &o, v, 80.0));
        assert!(a.min(b) >= 6.0, "{a} {b}");
    }
}

#[cfg(test)]
mod on_a_map {
    use super::*;
    use crate::editor::line236_tests::{begin, draw};

    /// An avenue with four streets across it, lights at each: timed along it, whoever sets off
    /// on the first green gets the rest; undone in one step.
    #[test]
    fn an_avenue_of_lights() {
        let (mut ed, mut a, d) = begin("wave");
        draw(&mut ed, &mut a, &[DVec2::new(20., 150.), DVec2::new(280., 150.)]);
        for x in [60.0, 120.0, 175.0, 240.0] {
            draw(&mut ed, &mut a, &[DVec2::new(x, 230.0), DVec2::new(x, 70.0)]);
        }
        let settle = |ed: &mut Editor, a: &mut Assets| for _ in 0..4 { a.poll(); ed.tick(a, 0.0, false); };
        settle(&mut ed, &mut a);
        let plates: Vec<(TileKey, i64)> = { let ids = ed.own_plates(); ed.doc.as_ref().unwrap().tiles.iter().flat_map(|(k, t)| t.tile.objects.iter().filter(|o| ids.contains(&o.id)).map(move |o| (*k, o.id))).collect() };
        assert_eq!(plates.len(), 4);
        for (n, (k, id)) in plates.iter().enumerate() {
            let mut o = ed.junction_options_of(*k, *id);
            o.lights = true;
            // (one with a plan of its own, and different greens)
            o.main_green = 25.0 + 5.0 * n as f64;
            if n == 2 {
                o.plan = crate::signal_plan::Choice::read("two/3/2/2/28,18");
            }
            ed.set_junction_options(*id, o);
            settle(&mut ed, &mut a);
        }
        let (k, id, _) = crate::switches::spline_at(ed.doc.as_ref().unwrap(), DVec2::new(150.0, 150.0), 3.0).unwrap();
        for (way, n) in [(Way::Along, 0), (Way::Against, 1), (Way::Both, 0)] {
            ed.set_selection(vec![Sel::Spline(k, id)]);
            let done = ed.green_wave(&mut a, Wave { speed: 40.0, way }).expect("timed");
            settle(&mut ed, &mut a);
            assert_eq!(done.lights, 4);
            assert!(done.bands[n] > if way == Way::Both { 8.0 } else { 17.0 }, "{way:?} {done:?}");
            if way == Way::Both {
                assert!(done.bands[1] > 8.0, "{done:?}");
            }
            // what the files say: the same cycle everywhere, and the greens where they should be
            let stops = ed.stops_along(&mut a, k, id);
            assert_eq!(stops.len(), 4);
            let g: Vec<([Green; 2], f64)> = stops.iter().map(|s| ed.greens_at(s.at, s.heading).unwrap()).collect();
            assert!(g.iter().all(|g| (g.1 - done.cycle).abs() < 0.01), "{g:?}");
            let whole = stops.last().unwrap().s[1];
            let dist: Vec<f64> = stops.iter().map(|s| if n == 0 { s.s[0] } else { whole - s.s[1] }).collect();
            let green: Vec<Green> = g.iter().map(|g| g.0[n]).collect();
            assert!((band(&green, &dist, &[0.0; 4], 40.0 / 3.6, done.cycle) - done.bands[n]).abs() <= 1.0, "{way:?}");
        }
        for _ in 0..3 {
            ed.undo();
            settle(&mut ed, &mut a);
        }
        ed.junction_options.clear();
        for s in ed.stops_along(&mut a, k, id) {
            let (_, (k, id)) = ed.lit_plate(s.at).unwrap();
            let o = ed.junction_options_of(k, id);
            assert!(o.lights && o.delay == 0.0);
        }
        let _ = std::fs::remove_dir_all(d);
    }
}
