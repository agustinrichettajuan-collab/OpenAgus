//! A reader of Mapbox vector tiles: the polygons of a layer with their attributes.

use std::collections::HashMap;

use super::pmtiles::varint;

/// A polygon of a layer: its rings in tile units (y down), as the tile has them.
#[derive(Debug, Clone, Default)]
pub struct Feature {
    pub id: u64,
    pub tags: HashMap<String, String>,
    pub rings: Vec<Vec<(i32, i32)>>,
}

#[derive(Debug, Clone, Default)]
pub struct Layer {
    pub name: String,
    /// The tile's side in its own units.
    pub extent: u32,
    pub features: Vec<Feature>,
}

/// One field of a message.
enum Field<'a> {
    Int(u64),
    F64(f64),
    F32(f32),
    Bytes(&'a [u8]),
}

/// The next field: its number and value. None at the end; a broken message ends there.
fn field<'a>(b: &'a [u8], at: &mut usize) -> Option<(u64, Field<'a>)> {
    let key = varint(b, at)?;
    let v = match key & 7 {
        0 => Field::Int(varint(b, at)?),
        1 => {
            let s = b.get(*at..*at + 8)?;
            *at += 8;
            Field::F64(f64::from_le_bytes(s.try_into().ok()?))
        }
        2 => {
            let n = varint(b, at)? as usize;
            let s = b.get(*at..at.checked_add(n)?)?;
            *at += n;
            Field::Bytes(s)
        }
        5 => {
            let s = b.get(*at..*at + 4)?;
            *at += 4;
            Field::F32(f32::from_le_bytes(s.try_into().ok()?))
        }
        _ => return None,
    };
    Some((key >> 3, v))
}

fn zigzag(v: u64) -> i64 {
    (v >> 1) as i64 ^ -((v & 1) as i64)
}

fn value(b: &[u8]) -> String {
    let mut at = 0;
    match field(b, &mut at) {
        Some((1, Field::Bytes(s))) => String::from_utf8_lossy(s).to_string(),
        Some((2, Field::F32(v))) => v.to_string(),
        Some((3, Field::F64(v))) => v.to_string(),
        Some((4, Field::Int(v))) => (v as i64).to_string(),
        Some((5, Field::Int(v))) => v.to_string(),
        Some((6, Field::Int(v))) => zigzag(v).to_string(),
        Some((7, Field::Int(v))) => (v != 0).to_string(),
        _ => String::new(),
    }
}

fn numbers(b: &[u8]) -> Vec<u64> {
    let mut at = 0;
    let mut out = Vec::new();
    while at < b.len() {
        match varint(b, &mut at) {
            Some(v) => out.push(v),
            None => break,
        }
    }
    out
}

fn rings(cmds: &[u64]) -> Vec<Vec<(i32, i32)>> {
    let mut out: Vec<Vec<(i32, i32)>> = Vec::new();
    let mut cur: Vec<(i32, i32)> = Vec::new();
    let (mut x, mut y) = (0i64, 0i64);
    let mut i = 0;
    while i < cmds.len() {
        let (cmd, n) = (cmds[i] & 7, (cmds[i] >> 3) as usize);
        i += 1;
        match cmd {
            1 | 2 => {
                for _ in 0..n {
                    let (Some(dx), Some(dy)) = (cmds.get(i), cmds.get(i + 1)) else { return out };
                    i += 2;
                    x += zigzag(*dx);
                    y += zigzag(*dy);
                    if cmd == 1 {
                        cur.clear();
                    }
                    cur.push((x as i32, y as i32));
                }
            }
            7 => {
                if cur.len() >= 3 {
                    out.push(std::mem::take(&mut cur));
                }
            }
            _ => return out,
        }
    }
    out
}

fn layer(b: &[u8]) -> Layer {
    let mut l = Layer { extent: 4096, ..Default::default() };
    let (mut keys, mut values, mut raw) = (Vec::new(), Vec::new(), Vec::new());
    let mut at = 0;
    while let Some((n, v)) = field(b, &mut at) {
        match (n, v) {
            (1, Field::Bytes(s)) => l.name = String::from_utf8_lossy(s).to_string(),
            (2, Field::Bytes(s)) => raw.push(s),
            (3, Field::Bytes(s)) => keys.push(String::from_utf8_lossy(s).to_string()),
            (4, Field::Bytes(s)) => values.push(value(s)),
            (5, Field::Int(v)) => l.extent = (v as u32).max(1),
            _ => {}
        }
    }
    for f in raw {
        let mut out = Feature::default();
        let mut kind = 0;
        let mut at = 0;
        while let Some((n, v)) = field(f, &mut at) {
            match (n, v) {
                (1, Field::Int(v)) => out.id = v,
                (2, Field::Bytes(s)) => {
                    for kv in numbers(s).chunks_exact(2) {
                        if let (Some(k), Some(v)) = (keys.get(kv[0] as usize), values.get(kv[1] as usize)) {
                            out.tags.insert(k.clone(), v.clone());
                        }
                    }
                }
                (3, Field::Int(v)) => kind = v,
                (4, Field::Bytes(s)) => out.rings = rings(&numbers(s)),
                _ => {}
            }
        }
        if kind == 3 && !out.rings.is_empty() {
            l.features.push(out);
        }
    }
    l
}

/// The tile's layers with their polygons.
pub fn read(b: &[u8]) -> Vec<Layer> {
    let mut at = 0;
    let mut out = Vec::new();
    while let Some((n, v)) = field(b, &mut at) {
        if let (3, Field::Bytes(s)) = (n, v) {
            out.push(layer(s));
        }
    }
    out
}
