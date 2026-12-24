//! A bus route laid over the map's roads: which stretches have a road already, which have
//! none, and where a bus could not go on - the road is one-way the other way, or its lanes do
//! not join those ahead. The route is a line to trace (see [`crate::trace`]), loaded from a file
//! or found on OpenStreetMap by the line's number.

use std::collections::{HashMap, HashSet};

use glam::DVec2;

use crate::assets::Assets;
use crate::doc::{tile_of, Document};
use crate::roads;
use crate::trace::Trace;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum State {
    /// A bus can drive it.
    Fine,
    /// No road there.
    Missing,
    /// A road, but no lane that way.
    OneWay,
    /// Past the map's tiles.
    Outside,
}

/// A stretch of the route all of one state.
#[derive(Debug, Clone, PartialEq)]
pub struct Part {
    pub state: State,
    pub line: Vec<DVec2>,
}

impl Part {
    pub fn length(&self) -> f64 {
        self.line.windows(2).map(|w| (w[1] - w[0]).length()).sum()
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Report {
    pub parts: Vec<Part>,
    /// Where the lanes under the route do not join those it goes on in.
    pub cuts: Vec<DVec2>,
}

impl Report {
    pub fn length(&self, s: State) -> f64 {
        self.parts.iter().filter(|p| p.state == s).map(|p| p.length()).sum()
    }

    /// The stretches to be built.
    pub fn missing(&self) -> Vec<Vec<DVec2>> {
        self.parts.iter().filter(|p| p.state == State::Missing).map(|p| p.line.clone()).collect()
    }
}

/// How far apart the route is looked at (m).
const STEP: f64 = 4.0;
/// How far from the route its road may lie, and how far it may turn from it: a line drawn on a
/// phone or on a picture is a few metres off, and cuts corners.
const OFF: f64 = 14.0;
const TURN: f64 = 55.0;
/// Stretches shorter than this are a corner cut or a wobble, not a gap.
const SHORT: f64 = 22.0;

/// The way of one lane, as traffic drives it.
struct Drive {
    pts: Vec<DVec2>,
    run: Vec<f64>,
    /// The spline it is of (lanes of one spline change into one another).
    of: Option<i64>,
}

struct Net {
    drives: Vec<Drive>,
    /// Pieces of them by place: (drive, piece).
    cells: HashMap<(i32, i32), Vec<(u32, u32)>>,
    /// Where each begins, by place.
    starts: HashMap<(i32, i32), Vec<u32>>,
    by_spline: HashMap<i64, Vec<u32>>,
}

const CELL: f64 = 12.0;

fn cell(p: DVec2, size: f64) -> (i32, i32) {
    ((p.x / size).floor() as i32, (p.y / size).floor() as i32)
}

impl Net {
    fn of(doc: &Document, assets: &mut Assets, line: &[DVec2]) -> Net {
        let mut tiles: HashSet<(i32, i32)> = HashSet::new();
        for p in line {
            for d in [DVec2::ZERO, DVec2::new(40.0, 0.0), DVec2::new(-40.0, 0.0), DVec2::new(0.0, 40.0), DVec2::new(0.0, -40.0)] {
                tiles.insert(tile_of(*p + d));
            }
        }
        let mut net = Net { drives: Vec::new(), cells: HashMap::new(), starts: HashMap::new(), by_spline: HashMap::new() };
        for k in tiles {
            for l in crate::lanes::of_tile(doc, assets, k).0 {
                if l.kind != 0 || l.pts.len() < 2 {
                    continue;
                }
                let pts: Vec<DVec2> = l.pts.iter().map(|p| p.truncate()).collect();
                let of = l.spline.map(|s| s.1);
                if l.direction != 1 {
                    net.add(pts.clone(), of);
                }
                if l.direction != 0 {
                    net.add(pts.into_iter().rev().collect(), of);
                }
            }
        }
        net
    }

    fn add(&mut self, pts: Vec<DVec2>, of: Option<i64>) {
        let n = self.drives.len() as u32;
        let mut run = vec![0.0];
        for w in pts.windows(2) {
            run.push(run.last().unwrap() + (w[1] - w[0]).length());
        }
        for (i, w) in pts.windows(2).enumerate() {
            let (a, b) = (cell(w[0].min(w[1]) - DVec2::splat(OFF), CELL), cell(w[0].max(w[1]) + DVec2::splat(OFF), CELL));
            for x in a.0..=b.0 {
                for y in a.1..=b.1 {
                    self.cells.entry((x, y)).or_default().push((n, i as u32));
                }
            }
        }
        self.starts.entry(cell(pts[0], 1.0)).or_default().push(n);
        if let Some(s) = of {
            self.by_spline.entry(s).or_default().push(n);
        }
        self.drives.push(Drive { pts, run, of });
    }

    /// The drives by a point: which, how far along, and whether it is driven the way `heading`.
    fn by(&self, p: DVec2, heading: f64) -> Vec<(u32, f64, f64, bool)> {
        let mut best: HashMap<u32, (f64, f64, bool)> = HashMap::new();
        for (n, i) in self.cells.get(&cell(p, CELL)).into_iter().flatten() {
            let d = &self.drives[*n as usize];
            let (a, b) = (d.pts[*i as usize], d.pts[*i as usize + 1]);
            let len = (b - a).length();
            if len < 1e-6 {
                continue;
            }
            let t = ((p - a).dot(b - a) / (len * len)).clamp(0.0, 1.0);
            let off = (a + (b - a) * t - p).length();
            if off > OFF {
                continue;
            }
            let same = roads::signed_deg(roads::heading_of(b - a) - heading).abs() <= TURN;
            let e = best.entry(*n).or_insert((f64::MAX, 0.0, false));
            if (same && !e.2) || (same == e.2 && off < e.0) {
                *e = (off, d.run[*i as usize] + len * t, same);
            }
        }
        best.into_iter().map(|(n, (off, s, same))| (n, s, off, same)).collect()
    }

    /// The drives a car on `n` at `s` can come onto within `reach` metres, itself included,
    /// with the place on each it comes to them at.
    fn onward(&self, from: &HashMap<u32, f64>, reach: f64) -> HashMap<u32, f64> {
        let mut seen: HashMap<u32, f64> = from.clone();
        let mut todo: Vec<(u32, f64, f64)> = from.iter().map(|(n, s)| (*n, *s, reach)).collect();
        while let Some((n, s, left)) = todo.pop() {
            let d = &self.drives[n as usize];
            // (the other lanes of the same road that way: it changes lane)
            if let Some(sp) = d.of {
                let ahead = d.pts[d.pts.len() - 1] - d.pts[0];
                for m in &self.by_spline[&sp] {
                    let o = &self.drives[*m as usize];
                    if !seen.contains_key(m) && (o.pts[o.pts.len() - 1] - o.pts[0]).dot(ahead) > 0.0 {
                        seen.insert(*m, s);
                        todo.push((*m, s, left));
                    }
                }
            }
            let left = left - (d.run[d.run.len() - 1] - s).max(0.0);
            if left <= 0.0 {
                continue;
            }
            let end = d.pts[d.pts.len() - 1];
            let c = cell(end, 1.0);
            for x in -1..=1 {
                for y in -1..=1 {
                    for m in self.starts.get(&(c.0 + x, c.1 + y)).into_iter().flatten() {
                        if (self.drives[*m as usize].pts[0] - end).length() < crate::lanes::LINK && !seen.contains_key(m) {
                            seen.insert(*m, 0.0);
                            todo.push((*m, 0.0, left));
                        }
                    }
                }
            }
        }
        seen
    }
}

/// The route's line (world metres) against the map.
pub fn check(doc: &Document, assets: &mut Assets, line: &[DVec2]) -> Report {
    // (a junction not read yet would look like a cut)
    assets.load_map_models(doc, 15_000);
    // looked at every few metres, with the way it goes there
    let mut at: Vec<(DVec2, f64)> = Vec::new();
    for w in line.windows(2) {
        let len = (w[1] - w[0]).length();
        if len < 0.05 {
            continue;
        }
        let h = roads::heading_of(w[1] - w[0]);
        let n = (len / STEP).ceil() as usize;
        at.extend((0..n).map(|i| (w[0].lerp(w[1], i as f64 / n as f64), h)));
    }
    let Some(last) = line.last().copied().filter(|_| !at.is_empty()) else { return Report::default() };
    at.push((last, at[at.len() - 1].1));
    let net = Net::of(doc, assets, &at.iter().map(|a| a.0).collect::<Vec<_>>());
    let mut states: Vec<State> = Vec::with_capacity(at.len());
    let mut near: Vec<HashMap<u32, f64>> = Vec::with_capacity(at.len());
    for (p, h) in &at {
        let by = net.by(*p, *h);
        let on: HashMap<u32, f64> = by.iter().filter(|b| b.3).map(|b| (b.0, b.1)).collect();
        states.push(if !doc.tiles.contains_key(&tile_of(*p)) {
            State::Outside
        } else if !on.is_empty() {
            State::Fine
        } else if by.is_empty() {
            State::Missing
        } else {
            State::OneWay
        });
        near.push(on);
    }
    // (a corner cut, a wobble: a short stretch between two good ones is good)
    let mut i = 0;
    while i < states.len() {
        let mut j = i;
        while j < states.len() && states[j] == states[i] {
            j += 1;
        }
        let long: f64 = (i.max(1)..=j.min(at.len() - 1)).map(|k| (at[k].0 - at[k - 1].0).length()).sum();
        if matches!(states[i], State::Missing | State::OneWay) && long < SHORT && (i == 0 || states[i - 1] == State::Fine) && (j == states.len() || states[j] == State::Fine) {
            states[i..j].fill(State::Fine);
        }
        i = j;
    }
    // driven from the start: the lanes the bus may be on, sample by sample
    let mut cuts: Vec<DVec2> = Vec::new();
    let mut now: Option<(HashMap<u32, f64>, usize)> = None;
    for i in 0..at.len() {
        if states[i] != State::Fine {
            now = None;
            continue;
        }
        if near[i].is_empty() {
            continue;
        }
        if let Some((on, from)) = &now {
            let gone: f64 = (from + 1..=i).map(|k| (at[k].0 - at[k - 1].0).length()).sum();
            let reach = net.onward(on, gone + 30.0);
            // (those by the route that can be come to, not left behind)
            let next: HashMap<u32, f64> = near[i].iter().filter(|(n, s)| reach.get(n).is_some_and(|r| **s > r - 12.0)).map(|(n, s)| (*n, *s)).collect();
            if !next.is_empty() {
                now = Some((next, i));
                continue;
            }
            // (tried a little further on before it is called cut: lanes that begin past here)
            let ahead = (i + 1..at.len()).take_while(|k| states[*k] == State::Fine && (at[*k].0 - at[*from].0).length() < 45.0).find(|k| { let r = net.onward(on, gone + 75.0); near[*k].iter().any(|(n, s)| r.get(n).is_some_and(|x| *s > x - 12.0)) });
            if ahead.is_some() {
                continue;
            }
            if cuts.last().is_none_or(|c| (*c - at[i].0).length() > 25.0) {
                cuts.push(at[i].0);
            }
        }
        now = Some((near[i].clone(), i));
    }
    let mut parts: Vec<Part> = Vec::new();
    for (i, s) in states.iter().enumerate() {
        match parts.last_mut() {
            Some(p) if p.state == *s => p.line.push(at[i].0),
            _ => {
                // (stretches meet: the one begins where the other ended)
                let from = parts.last().and_then(|p| p.line.last().copied());
                parts.push(Part { state: *s, line: from.into_iter().chain([at[i].0]).collect() });
            }
        }
    }
    parts.retain(|p| p.length() > 0.5);
    Report { parts, cuts }
}

// ------------------------------------------------------------------ from OpenStreetMap

/// The routes of a bus line that run through a box (south, west, north, east): its number as
/// people say it.
pub fn query(line: &str, bbox: [f64; 4]) -> String {
    let n: String = line.trim().chars().filter(|c| c.is_alphanumeric() || *c == ' ' || *c == '-').collect();
    let b = format!("{:.6},{:.6},{:.6},{:.6}", bbox[0], bbox[1], bbox[2], bbox[3]);
    let kind = "[\"type\"=\"route\"][\"route\"~\"^(bus|trolleybus|minibus|tram)$\"]";
    // (a number may carry letters after it, 236L; not more digits)
    format!("[out:json][timeout:60];(rel{kind}[\"ref\"~\"^{n}([^0-9]|$)\",i]({b});rel{kind}[\"name\"~\"(^|[^0-9]){n}([^0-9]|$)\",i]({b}););out geom;")
}

/// The line numbers in what was typed: with commas between them, or only spaces (`257 580 582`);
/// a branch stays with its line (`236 R1`).
pub fn numbers(typed: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for part in typed.split([',', ';', '/', '\n']) {
        let words: Vec<&str> = part.split_whitespace().collect();
        if words.len() > 1 && words.iter().all(|w| w.starts_with(|c: char| c.is_ascii_digit())) {
            out.extend(words.iter().map(|w| w.to_string()));
        } else if !words.is_empty() {
            out.push(words.join(" "));
        }
    }
    let mut seen = HashSet::new();
    out.retain(|n| seen.insert(n.to_lowercase()));
    out
}

/// What was found of a line.
#[derive(Debug, Clone)]
pub enum Found {
    /// Its routes through the map.
    Here(Vec<Trace>),
    /// None through the map; its routes further off, how far the nearest passes from the middle
    /// of the map (km).
    Off(Vec<Trace>, f64),
    Nowhere,
}

/// Look for a line through a box, and where there is none in the country round it. `ask`: the
/// server's answer to a query.
pub fn look_for(line: &str, b: [f64; 4], ask: impl Fn(&str) -> Result<String, String>) -> Result<Found, String> {
    let here = parse(&ask(&query(line, b))?)?;
    if !here.is_empty() {
        return Ok(Found::Here(here));
    }
    // (some 70 km each way: a big city and its outskirts)
    let (dy, dx) = (0.65, 0.65 / b[0].to_radians().cos().max(0.2));
    let off = parse(&ask(&query(line, [b[0] - dy, b[1] - dx, b[2] + dy, b[3] + dx]))?)?;
    let (la, lo) = ((b[0] + b[2]) / 2.0, (b[1] + b[3]) / 2.0);
    let km = |p: &(f64, f64)| (((p.0 - la) * 111.32).powi(2) + ((p.1 - lo) * 111.32 * la.to_radians().cos()).powi(2)).sqrt();
    let near = off.iter().flat_map(|t| t.points.iter().map(km)).fold(f64::MAX, f64::min);
    Ok(if off.is_empty() { Found::Nowhere } else { Found::Off(off, near) })
}

/// The routes of the answer, each its ways end to end in the order they are driven.
pub fn parse(body: &str) -> Result<Vec<Trace>, String> {
    Ok(parse_known(body)?.into_iter().map(|(_, t)| t).collect())
}

/// The same, each with its relation's number on OpenStreetMap (0: not told).
pub fn parse_known(body: &str) -> Result<Vec<(i64, Trace)>, String> {
    let v: serde_json::Value = serde_json::from_str(body).map_err(|e| e.to_string())?;
    let mut out = Vec::new();
    // (metres apart, near enough for joining ends)
    let gap = |a: (f64, f64), b: (f64, f64)| (((a.0 - b.0) * 111_320.0).powi(2) + ((a.1 - b.1) * 111_320.0 * a.0.to_radians().cos()).powi(2)).sqrt();
    for r in v.get("elements").and_then(|e| e.as_array()).into_iter().flatten() {
        if r.get("type").and_then(|t| t.as_str()) != Some("relation") {
            continue;
        }
        let id = r.get("id").and_then(|i| i.as_i64()).unwrap_or(0);
        let tag = |k: &str| r.get("tags").and_then(|t| t.get(k)).and_then(|v| v.as_str()).unwrap_or("");
        let name = if tag("name").is_empty() { tag("ref") } else { tag("name") }.to_string();
        let ways: Vec<Vec<(f64, f64)>> = r
            .get("members")
            .and_then(|m| m.as_array())
            .into_iter()
            .flatten()
            .filter(|m| m.get("type").and_then(|t| t.as_str()) == Some("way") && !m.get("role").and_then(|t| t.as_str()).is_some_and(|r| r.contains("platform") || r.contains("stop")))
            .map(|m| m.get("geometry").and_then(|g| g.as_array()).into_iter().flatten().filter_map(|p| Some((p.get("lat")?.as_f64()?, p.get("lon")?.as_f64()?))).collect::<Vec<_>>())
            .filter(|g: &Vec<(f64, f64)>| g.len() >= 2)
            .collect();
        let mut lines: Vec<Vec<(f64, f64)>> = Vec::new();
        for (i, w) in ways.iter().enumerate() {
            let next = ways.get(i + 1);
            let near = |p: (f64, f64), w: &[(f64, f64)]| w.iter().map(|q| gap(p, *q)).fold(f64::MAX, f64::min);
            let ends = |w: &[(f64, f64)]| (w[0], w[w.len() - 1]);
            let (a, b) = ends(w);
            let mut pts = w.clone();
            let here = lines.last().and_then(|l| l.last().copied());
            if gap(a, b) < 1.0 && w.len() > 3 {
                // a roundabout: in where the way before ends, round to where the next begins
                let ring = &w[..w.len() - 1];
                let to = |t: &dyn Fn((f64, f64)) -> f64| (0..ring.len()).min_by(|x, y| t(ring[*x]).total_cmp(&t(ring[*y]))).unwrap_or(0);
                let from = here.map(|h| to(&|p| gap(p, h))).unwrap_or(0);
                let off = next.map(|n| { let (x, y) = ends(n); to(&|p| gap(p, x).min(gap(p, y))) }).unwrap_or(from);
                let n = (off + ring.len() - from) % ring.len();
                pts = (0..=n).map(|k| ring[(from + k) % ring.len()]).collect();
            } else {
                let turned = match (here, next) {
                    (Some(h), _) if gap(h, a).min(gap(h, b)) < 30.0 => gap(h, b) < gap(h, a),
                    (_, Some(n)) => near(a, n) < near(b, n),
                    _ => false,
                };
                if turned {
                    pts.reverse();
                }
            }
            match lines.last_mut() {
                Some(l) if gap(*l.last().unwrap(), pts[0]) < 30.0 => l.extend(pts.into_iter().skip(1)),
                _ => lines.push(pts),
            }
        }
        let many = lines.len() > 1;
        for (i, points) in lines.into_iter().filter(|l| l.len() >= 2).enumerate() {
            out.push((id, Trace { name: if many { format!("{name} ({})", i + 1) } else { name.clone() }, points, shown: true }));
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editor::line236_tests::{begin, draw};

    #[test]
    fn lines_are_told_apart_and_looked_for_further_off() {
        assert_eq!(numbers("257 580 582"), ["257", "580", "582"]);
        assert_eq!(numbers(" 236, 242;236 "), ["236", "242"]);
        assert_eq!(numbers("236 R1"), ["236 R1"]);
        assert!(numbers(" , ").is_empty());
        // (a map in Morón; the line runs in Quilmes, some 38 km away)
        let answer = r#"{"elements":[{"type":"relation","tags":{"name":"Línea 582: Ezpeleta → Quilmes"},"members":[{"type":"way","role":"","geometry":[{"lat":-34.7450,"lon":-58.2500},{"lat":-34.7300,"lon":-58.2700}]}]}]}"#;
        let b = [-34.72, -58.66, -34.62, -58.56];
        let asked = std::cell::RefCell::new(Vec::new());
        let near = |q: &str| { asked.borrow_mut().push(q.to_string()); Ok(if q.contains("-34.72") { r#"{"elements":[]}"#.to_string() } else { answer.to_string() }) };
        let Ok(Found::Off(t, km)) = look_for("582", b, near) else { panic!() };
        assert!(t.len() == 1 && (28.0..34.0).contains(&km), "{km}");
        assert_eq!(asked.borrow().len(), 2);
        assert!(matches!(look_for("582", b, |_| Ok(answer.into())), Ok(Found::Here(_))));
        assert!(matches!(look_for("582", b, |_| Ok(r#"{"elements":[]}"#.into())), Ok(Found::Nowhere)));
    }

    #[test]
    fn a_line_is_read_from_an_answer() {
        let q = query("236", [-34.8, -58.7, -34.6, -58.5]);
        assert!(q.contains("\"ref\"~\"^236([^0-9]|$)\"") && q.contains("-34.800000,-58.700000"), "{q}");
        let way = |p: &[(f64, f64)]| format!("{{\"type\":\"way\",\"role\":\"\",\"geometry\":[{}]}}", p.iter().map(|p| format!("{{\"lat\":{},\"lon\":{}}}", p.0, p.1)).collect::<Vec<_>>().join(","));
        let ring = [(-34.7000, -58.6000), (-34.7002, -58.6002), (-34.7004, -58.6000), (-34.7002, -58.5998), (-34.7000, -58.6000)];
        // (the first is drawn the wrong way round, then a roundabout, the last one far off)
        let body = format!("{{\"elements\":[{{\"type\":\"relation\",\"tags\":{{\"name\":\"Línea 236\",\"ref\":\"236L\"}},\"members\":[{{\"type\":\"node\",\"role\":\"stop\"}},{},{},{},{},{{\"type\":\"way\",\"role\":\"platform\",\"geometry\":[{{\"lat\":0,\"lon\":0}},{{\"lat\":1,\"lon\":1}}]}}]}}]}}", way(&[(-34.7000, -58.6000), (-34.6980, -58.6000)]), way(&ring), way(&[(-34.7004, -58.6000), (-34.7030, -58.6000)]), way(&[(-34.7100, -58.6000), (-34.7120, -58.6000)]));
        let t = parse(&body).unwrap();
        assert_eq!(t.iter().map(|t| t.name.as_str()).collect::<Vec<_>>(), ["Línea 236 (1)", "Línea 236 (2)"]);
        assert_eq!(t[0].points, [(-34.6980, -58.6000), (-34.7000, -58.6000), (-34.7002, -58.6002), (-34.7004, -58.6000), (-34.7030, -58.6000)]);
    }

    /// A street with a turn into another and a gap further on; a one-way street against it;
    /// lanes that do not join.
    #[test]
    fn a_route_over_the_maps_roads() {
        let (mut ed, mut a, d) = begin("routecheck");
        draw(&mut ed, &mut a, &[DVec2::new(20., 150.), DVec2::new(280., 150.)]);
        draw(&mut ed, &mut a, &[DVec2::new(150., 150.), DVec2::new(150., 280.)]);
        let settle = |ed: &mut Editor, a: &mut Assets| for _ in 0..4 { a.poll(); ed.tick(a, 0.0, false); };
        settle(&mut ed, &mut a);
        let v = |p: &[(f64, f64)]| p.iter().map(|p| DVec2::new(p.0, p.1)).collect::<Vec<_>>();
        // along the one, left into the other, a couple of metres off all the way
        let r = check(ed.doc.as_ref().unwrap(), &mut a, &v(&[(30., 152.), (148., 153.), (149., 270.)]));
        assert!(r.cuts.is_empty() && r.parts.len() == 1 && r.parts[0].state == State::Fine, "{:?} {:?}", r.cuts, r.parts.iter().map(|p| (p.state, p.length())).collect::<Vec<_>>());
        // on past where the street ends, and out of the map
        let r = check(ed.doc.as_ref().unwrap(), &mut a, &v(&[(200., 150.), (280., 150.), (280., 60.), (280., -40.)]));
        let of = |s| r.length(s);
        assert!((of(State::Fine) - 80.0).abs() < 16.0 && (of(State::Missing) - 150.0).abs() < 20.0 && (of(State::Outside) - 40.0).abs() < 6.0, "{:?}", r.parts.iter().map(|p| (p.state, p.length())).collect::<Vec<_>>());
        assert_eq!(r.missing().len(), 1);
        // the junction taken away: its roads end facing one another, their lanes joined to nothing
        let id = *ed.own_plates().iter().next().unwrap();
        let k = *ed.doc.as_ref().unwrap().tiles.iter().find(|(_, t)| t.tile.objects.iter().any(|o| o.id == id)).unwrap().0;
        ed.doc.as_mut().unwrap().delete_object(k, id);
        let r = check(ed.doc.as_ref().unwrap(), &mut a, &v(&[(30., 150.), (270., 150.)]));
        assert!(r.cuts.len() == 1 && (r.cuts[0].x - 150.0).abs() < 25.0, "{:?}", r);
        let _ = std::fs::remove_dir_all(d);
    }

    use crate::editor::Editor;
}
