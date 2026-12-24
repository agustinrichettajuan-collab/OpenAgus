//! Every bus line of Buenos Aires (the city and its outskirts, La Plata with them) as
//! OpenStreetMap has them: a list to look through by number, company or place, without the
//! routes themselves, which are asked for one by one (see [`crate::route_check`] for reading
//! them and [`crate::trace`] for what is done with them).
//!
//! OpenStreetMap has a relation for each branch and each way of a line
//! (`Línea 85 - Ramal G: Ciudadela Norte → Quilmes`); here they are put together again by the
//! line's number. The numbers from 500 on are the towns' own, and more than one town has a 501.

use std::collections::HashSet;

use crate::doc::TileKey;

/// A branch of a line, one way.
#[derive(Debug, Clone, PartialEq)]
pub struct Route {
    /// Its relation on OpenStreetMap.
    pub id: i64,
    pub name: String,
    operator: String,
    /// South, west, north, east.
    bounds: Option<[f64; 4]>,
    /// What it is looked for by, plain letters.
    words: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Line {
    pub number: String,
    pub operator: String,
    pub routes: Vec<Route>,
    words: String,
}

/// The kinds of route that are a colectivo.
const KIND: &str = "[\"type\"=\"route\"][\"route\"~\"^(bus|trolleybus|minibus)$\"]";

/// The lines of the whole of Buenos Aires, their tags and extent only. (Two boxes: one would
/// take Colonia, over the river, with it.)
pub fn query() -> String {
    format!("[out:json][timeout:140];(rel{KIND}(-34.75,-59.15,-34.20,-58.20);rel{KIND}(-35.15,-59.15,-34.60,-57.75););out tags bb;")
}

/// Which routes run through these boxes, their numbers only.
pub fn query_through(boxes: &[[f64; 4]]) -> String {
    let each: String = boxes.iter().map(|b| format!("rel{KIND}({:.6},{:.6},{:.6},{:.6});", b[0], b[1], b[2], b[3])).collect();
    format!("[out:json][timeout:100];({each});out ids;")
}

/// These routes, with where they run.
pub fn query_routes(ids: &[i64]) -> String {
    let ids: Vec<String> = ids.iter().map(|i| i.to_string()).collect();
    format!("[out:json][timeout:100];rel(id:{});out geom;", ids.join(","))
}

/// Plain small letters, for looking through: `Morón` and `moron` are the same.
pub fn plain(s: &str) -> String {
    crate::omsi_name::plain(s).to_lowercase()
}

fn elements(body: &str) -> Result<Vec<serde_json::Value>, String> {
    let mut v: serde_json::Value = serde_json::from_str(body).map_err(|e| e.to_string())?;
    let out = match v.get_mut("elements").map(serde_json::Value::take) {
        Some(serde_json::Value::Array(a)) => a,
        _ => Vec::new(),
    };
    // (a server that ran out of time says so in a remark, with an answer that is not whole)
    match v.get("remark").and_then(|r| r.as_str()) {
        Some(r) if r.contains("error") => Err(r.to_string()),
        _ => Ok(out),
    }
}

/// The numbers of the routes in an answer.
pub fn parse_ids(body: &str) -> Result<HashSet<i64>, String> {
    Ok(elements(body)?.iter().filter_map(|e| e.get("id")?.as_i64()).collect())
}

/// A line's number, out of a route's name (`Línea 707 Azul: …`) or its reference (`707A`).
fn number(name: &str, reference: &str) -> String {
    let digits = |s: &str| s.chars().take_while(|c| c.is_ascii_digit()).collect::<String>();
    let low = plain(name);
    let named = low.find("linea ").map(|i| digits(low[i + 6..].trim_start())).unwrap_or_default();
    let of_ref = digits(reference.trim());
    [named.as_str(), of_ref.as_str(), reference.trim(), name.trim()].into_iter().find(|s| !s.is_empty()).unwrap_or("").to_string()
}

fn overlap(a: Option<[f64; 4]>, b: Option<[f64; 4]>) -> bool {
    match (a, b) {
        (Some(a), Some(b)) => a[0] <= b[2] && b[0] <= a[2] && a[1] <= b[3] && b[1] <= a[3],
        _ => true,
    }
}

/// The lines in the answer to [`query`], by number.
pub fn parse(body: &str) -> Result<Vec<Line>, String> {
    let mut lines: Vec<Line> = Vec::new();
    let mut seen = HashSet::new();
    for r in elements(body)? {
        let Some(id) = r.get("id").and_then(|i| i.as_i64()) else { continue };
        let tag = |k: &str| r.get("tags").and_then(|t| t.get(k)).and_then(|v| v.as_str()).unwrap_or("").trim();
        let number = number(tag("name"), tag("ref"));
        if number.is_empty() || !seen.insert(id) {
            continue;
        }
        let side = |k: &str| r.get("bounds").and_then(|b| b.get(k)).and_then(|v| v.as_f64());
        let bounds = (|| Some([side("minlat")?, side("minlon")?, side("maxlat")?, side("maxlon")?]))();
        let name = match (tag("name"), tag("from"), tag("to")) {
            ("", "", "") => tag("ref").to_string(),
            ("", a, b) => format!("{}: {a} → {b}", tag("ref")),
            (n, ..) => n.to_string(),
        };
        let words = plain(&["name", "ref", "from", "via", "to", "operator", "operator:short", "owner", "network"].map(tag).join(" "));
        let route = Route { id, name, operator: tag("operator").to_string(), bounds, words };
        // (a town's own number: the same line only where the two meet and one company runs them)
        let own = number.parse::<u32>().is_ok_and(|n| n >= 500);
        let same = |l: &Line| l.number == number && (!own || l.routes.iter().any(|o| overlap(o.bounds, route.bounds) && (o.operator.is_empty() || route.operator.is_empty() || plain(&o.operator) == plain(&route.operator))));
        match lines.iter_mut().find(|l| same(l)) {
            Some(l) => l.routes.push(route),
            None => lines.push(Line { number, operator: String::new(), routes: vec![route], words: String::new() }),
        }
    }
    for l in &mut lines {
        l.routes.sort_by(|a, b| a.name.cmp(&b.name).then(a.id.cmp(&b.id)));
        l.operator = l.routes.iter().map(|r| r.operator.as_str()).find(|o| !o.is_empty()).unwrap_or("").to_string();
        l.words = l.routes.iter().map(|r| r.words.as_str()).collect::<Vec<_>>().join(" ");
    }
    let order = |l: &Line| (l.number.parse::<u32>().unwrap_or(u32::MAX), l.number.clone(), l.operator.clone(), l.routes[0].id);
    lines.sort_by_key(order);
    Ok(lines)
}

impl Line {
    /// Where it runs, short: the first branch's name without the line's own.
    pub fn ends(&self) -> &str {
        let n = &self.routes[0].name;
        n.split_once(": ").map(|(_, e)| e).unwrap_or(n)
    }

    /// Whether what was typed is this line's: any of the numbers its number begins with, and
    /// every word somewhere in its names, companies or places.
    pub fn answers(&self, typed: &Typed) -> bool {
        (typed.numbers.is_empty() || typed.numbers.iter().any(|n| self.number.starts_with(n.as_str()))) && typed.words.iter().all(|w| self.words.contains(w.as_str()))
    }
}

/// What was typed to look through the list, taken apart.
#[derive(Debug, Default, PartialEq)]
pub struct Typed {
    numbers: Vec<String>,
    words: Vec<String>,
}

impl Typed {
    pub fn of(s: &str) -> Typed {
        let mut out = Typed::default();
        for w in plain(s).split(|c: char| c.is_whitespace() || ",;/".contains(c)).filter(|w| !w.is_empty()) {
            // ("linea 236": the word says nothing)
            if w.chars().all(|c| c.is_ascii_digit()) {
                out.numbers.push(w.to_string());
            } else if !matches!(w, "linea" | "lineas") {
                out.words.push(w.to_string());
            }
        }
        out
    }
}

/// The tiles of a map as a few boxes of tiles (first and last of each side): the box round the
/// whole of it takes in a good deal more, on a map that follows a route across a city.
pub fn boxes(tiles: &[TileKey], most: usize) -> Vec<[i32; 4]> {
    let mut tiles = tiles.to_vec();
    tiles.sort_unstable();
    let mut out: Vec<[i32; 4]> = Vec::new();
    for (x, y) in tiles {
        match out.last_mut() {
            Some(b) if b[0] == x && b[3] + 1 == y => b[3] = y,
            _ => out.push([x, y, x, y]),
        }
    }
    let round = |a: &[i32; 4], b: &[i32; 4]| [a[0].min(b[0]), a[1].min(b[1]), a[2].max(b[2]), a[3].max(b[3])];
    let size = |b: &[i32; 4]| (b[2] - b[0] + 1) as i64 * (b[3] - b[1] + 1) as i64;
    // (the two that cost the least room between them become one: first those that cost none)
    while out.len() > 1 {
        let mut best = (i64::MAX, 0, 0);
        for i in 0..out.len() {
            for j in i + 1..out.len() {
                let more = size(&round(&out[i], &out[j])) - size(&out[i]) - size(&out[j]);
                if more < best.0 {
                    best = (more, i, j);
                }
            }
        }
        if best.0 > 0 && out.len() <= most.max(1) {
            break;
        }
        let b = out.swap_remove(best.2);
        out[best.1] = round(&out[best.1], &b);
    }
    out
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub(crate) const LIST: &str = r#"{"elements":[
        {"type":"relation","id":11,"bounds":{"minlat":-34.79,"minlon":-58.65,"maxlat":-34.64,"maxlon":-58.58},"tags":{"name":"Línea 236: Morón → Gregorio de Laferrere","ref":"236","operator":"Empresa Uno","network":"Provincia de Buenos Aires"}},
        {"type":"relation","id":12,"bounds":{"minlat":-34.79,"minlon":-58.65,"maxlat":-34.64,"maxlon":-58.58},"tags":{"name":"Línea 236: Gregorio de Laferrere → Morón","ref":"236"}},
        {"type":"relation","id":21,"tags":{"name":"Línea 85 - Ramal G: Ciudadela Norte → Quilmes","ref":"85-G","operator":"Empresa Dos"}},
        {"type":"relation","id":31,"bounds":{"minlat":-34.66,"minlon":-58.82,"maxlat":-34.60,"maxlon":-58.74},"tags":{"name":"Línea 501 - Recorrido 33: Moreno → Villa Salas → Moreno","ref":"501"}},
        {"type":"relation","id":32,"bounds":{"minlat":-34.80,"minlon":-58.42,"maxlat":-34.74,"maxlon":-58.36},"tags":{"name":"Línea 501: Lomas de Zamora → Banfield","ref":"501"}},
        {"type":"relation","id":41,"tags":{"ref":"707A","from":"Boulogne","to":"San Isidro"}},
        {"type":"relation","id":11,"tags":{"name":"Línea 236: Morón → Gregorio de Laferrere","ref":"236"}},
        {"type":"relation","id":51,"tags":{}}]}"#;

    #[test]
    fn the_branches_are_put_together_by_line() {
        let l = parse(LIST).unwrap();
        assert_eq!(l.iter().map(|l| (l.number.as_str(), l.routes.len())).collect::<Vec<_>>(), [("85", 1), ("236", 2), ("501", 1), ("501", 1), ("707", 1)]);
        assert_eq!((l[1].operator.as_str(), l[1].ends()), ("Empresa Uno", "Gregorio de Laferrere → Morón"));
        assert_eq!(l[4].routes[0].name, "707A: Boulogne → San Isidro");
        // by number, company or place, with or without accents
        let find = |s: &str| { let t = Typed::of(s); l.iter().filter(|l| l.answers(&t)).map(|l| l.number.as_str()).collect::<Vec<_>>() };
        assert_eq!(find("Línea 236"), ["236"]);
        assert_eq!(find("236, 85"), ["85", "236"]);
        assert_eq!(find("MORON"), ["236"]);
        assert_eq!(find("empresa dos"), ["85"]);
        assert_eq!(find("501 lomas"), ["501"]);
        assert_eq!(find("").len(), 5);
        assert!(find("9").is_empty());
        // an answer cut short is no list
        assert!(parse(r#"{"elements":[],"remark":"runtime error: Query timed out"}"#).is_err());
    }

    #[test]
    fn a_map_across_the_city_is_asked_for_in_a_few_boxes() {
        // a whole square is one box
        let square: Vec<TileKey> = (0..5).flat_map(|x| (0..4).map(move |y| (x, y))).collect();
        assert_eq!(boxes(&square, 8), [[0, 0, 4, 3]]);
        // a band across: no more than asked for, every tile in, far less than the box round it
        let band: Vec<TileKey> = (0..40).flat_map(|x| (0..3).map(move |d| (x, -x + d))).collect();
        let b = boxes(&band, 8);
        assert!(b.len() <= 8 && band.iter().all(|t| b.iter().any(|b| (b[0]..=b[2]).contains(&t.0) && (b[1]..=b[3]).contains(&t.1))), "{b:?}");
        let room: i32 = b.iter().map(|b| (b[2] - b[0] + 1) * (b[3] - b[1] + 1)).sum();
        assert!(room < 40 * 42 / 4, "{room}");
        assert!(boxes(&[], 8).is_empty());
        let q = query_through(&[[-34.8, -58.7, -34.6, -58.5]]);
        assert!(q.contains("(-34.800000,-58.700000,-34.600000,-58.500000);") && q.ends_with("out ids;"), "{q}");
        assert!(query_routes(&[11, 12]).contains("rel(id:11,12);out geom;"));
    }
}
