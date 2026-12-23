//! A reader of PMTiles archives (version 3): one file of map tiles on a plain web server,
//! read by asking for the bytes needed only. The header and the directories say where in the
//! file a tile lies; the caller brings the bytes.

use std::io::Read;

/// The bytes `offset..offset + length` of the archive.
pub type Ranges<'a> = &'a mut dyn FnMut(u64, u64) -> Result<Vec<u8>, String>;

/// How much is asked for at first: the header and, in every archive, the root directory.
pub const HEAD: u64 = 16384;

/// The most a compressed directory or tile may take once unpacked.
const UNPACKED_MAX: u64 = 256 << 20;

#[derive(Debug, Clone, PartialEq)]
pub struct Header {
    pub root: (u64, u64),
    pub leaves: u64,
    pub data: u64,
    /// How directories and tiles are packed: 1 not at all, 2 gzip.
    internal: u8,
    tiles: u8,
    pub max_zoom: u8,
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct Entry {
    id: u64,
    offset: u64,
    length: u64,
    run: u64,
}

fn header(b: &[u8]) -> Result<Header, String> {
    if b.len() < 127 || &b[..7] != b"PMTiles" || b[7] != 3 {
        return Err("not a PMTiles v3 archive".into());
    }
    let u = |i: usize| u64::from_le_bytes(b[i..i + 8].try_into().unwrap());
    Ok(Header { root: (u(8), u(16)), leaves: u(40), data: u(56), internal: b[97], tiles: b[98], max_zoom: b[101] })
}

fn unpack(how: u8, b: Vec<u8>) -> Result<Vec<u8>, String> {
    match how {
        0 | 1 => Ok(b),
        2 => {
            let mut out = Vec::new();
            flate2::read::MultiGzDecoder::new(b.as_slice()).take(UNPACKED_MAX).read_to_end(&mut out).map_err(|e| format!("gzip: {e}"))?;
            Ok(out)
        }
        n => Err(format!("PMTiles compression {n} is not read")),
    }
}

/// A protobuf-style varint at `*at`.
pub(super) fn varint(b: &[u8], at: &mut usize) -> Option<u64> {
    let mut v = 0u64;
    for shift in (0..64).step_by(7) {
        let x = *b.get(*at)?;
        *at += 1;
        v |= ((x & 0x7f) as u64) << shift;
        if x & 0x80 == 0 {
            return Some(v);
        }
    }
    None
}

fn directory(b: &[u8]) -> Option<Vec<Entry>> {
    let mut at = 0;
    let n = varint(b, &mut at)? as usize;
    // (each entry takes four bytes at least: a broken count does not ask for the memory)
    if n > b.len() {
        return None;
    }
    let mut out = vec![Entry { id: 0, offset: 0, length: 0, run: 0 }; n];
    let mut id = 0u64;
    for e in &mut out {
        id = id.checked_add(varint(b, &mut at)?)?;
        e.id = id;
    }
    for e in &mut out {
        e.run = varint(b, &mut at)?;
    }
    for e in &mut out {
        e.length = varint(b, &mut at)?;
    }
    for i in 0..n {
        let v = varint(b, &mut at)?;
        out[i].offset = if v == 0 && i > 0 { out[i - 1].offset.checked_add(out[i - 1].length)? } else { v.checked_sub(1)? };
    }
    Some(out)
}

/// A tile's number: the tiles of all lower zooms first, then along a Hilbert curve.
pub fn tile_id(z: u8, x: u32, y: u32) -> u64 {
    let base = ((1u64 << (2 * z as u32)) - 1) / 3;
    let (mut x, mut y, mut d) = (x as u64, y as u64, 0u64);
    let mut s = if z == 0 { 0 } else { 1u64 << (z - 1) };
    while s > 0 {
        let rx = u64::from(x & s > 0);
        let ry = u64::from(y & s > 0);
        d += s * s * ((3 * rx) ^ ry);
        // (the quadrant turned)
        if ry == 0 {
            if rx == 1 {
                x = (s.wrapping_sub(1)).wrapping_sub(x);
                y = (s.wrapping_sub(1)).wrapping_sub(y);
            }
            std::mem::swap(&mut x, &mut y);
        }
        s >>= 1;
    }
    base + d
}

fn find(dir: &[Entry], id: u64) -> Option<Entry> {
    let i = dir.partition_point(|e| e.id <= id);
    let e = *dir.get(i.checked_sub(1)?)?;
    // (run 0: a leaf directory; else the same tile `run` times)
    (e.run == 0 || id - e.id < e.run).then_some(e)
}

/// An archive opened: its header and root directory.
pub struct Archive {
    pub head: Header,
    root: Vec<Entry>,
    /// The leaf directory read last (neighbouring tiles are mostly in one).
    leaf: Option<(u64, Vec<Entry>)>,
}

impl Archive {
    pub fn open(get: Ranges) -> Result<Archive, String> {
        let first = get(0, HEAD)?;
        let head = header(&first)?;
        let (o, l) = head.root;
        let raw = match first.get(o as usize..(o + l) as usize) {
            Some(b) => b.to_vec(),
            None => get(o, l)?,
        };
        let root = directory(&unpack(head.internal, raw)?).ok_or("the archive's directory is broken")?;
        Ok(Archive { head, root, leaf: None })
    }

    /// A tile's bytes, unpacked; None where the archive has none.
    pub fn tile(&mut self, get: Ranges, z: u8, x: u32, y: u32) -> Result<Option<Vec<u8>>, String> {
        let id = tile_id(z, x, y);
        let Some(mut e) = find(&self.root, id) else { return Ok(None) };
        // (leaves may point at leaves; no archive goes deeper than three)
        for _ in 0..4 {
            if e.run > 0 {
                let b = get(self.head.data + e.offset, e.length)?;
                return unpack(self.head.tiles, b).map(Some);
            }
            if self.leaf.as_ref().is_none_or(|l| l.0 != e.offset) {
                let b = get(self.head.leaves + e.offset, e.length)?;
                self.leaf = Some((e.offset, directory(&unpack(self.head.internal, b)?).ok_or("the archive's directory is broken")?));
            }
            match self.leaf.as_ref().and_then(|l| find(&l.1, id)) {
                Some(n) => e = n,
                None => return Ok(None),
            }
        }
        Err("the archive's directories go too deep".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tiles_are_numbered_as_the_format_says() {
        // (from the pmtiles library)
        for (z, x, y, id) in [(0, 0, 0, 0), (1, 1, 0, 4), (14, 5524, 9878, 216_192_889), (14, 16383, 0, 357_913_940)] {
            assert_eq!(tile_id(z, x, y), id);
        }
    }

    /// An archive written by the pmtiles library, with leaf directories as Overture's has:
    /// every other tile of a place, one of them told apart.
    #[test]
    fn a_tile_is_found_through_the_leaf_directories() {
        let file = include_bytes!("testdata/buildings.pmtiles");
        let mut asked = Vec::new();
        let mut get = |o: u64, n: u64| {
            asked.push(n);
            Ok(file[o as usize..((o + n) as usize).min(file.len())].to_vec())
        };
        let mut a = Archive::open(&mut get).unwrap();
        assert!(a.root.iter().any(|e| e.run == 0), "the test is about leaves");
        let t = a.tile(&mut get, 14, 5524, 9878).unwrap().unwrap();
        let l = &super::super::mvt::read(&t)[0];
        assert_eq!((l.name.as_str(), l.extent, l.features.len()), ("building", 4096, 2));
        let f = &l.features[0];
        assert_eq!(f.tags["id"], "b7");
        assert_eq!((f.tags["height"].as_str(), f.tags["num_floors"].as_str(), f.tags["class"].as_str(), f.tags["has_parts"].as_str()), ("4.25", "2", "house", "false"));
        let xs = f.rings[0].iter().map(|p| p.0);
        assert_eq!((xs.clone().min(), xs.max(), f.rings[0].len()), (Some(107), Some(127), 4));
        assert_eq!(l.features[1].rings.len(), 2, "a courtyard");
        // one the archive has not got; and nothing past its middle
        assert!(a.tile(&mut get, 14, 5525, 9878).unwrap().is_none());
        assert!(a.tile(&mut get, 14, 9, 9).unwrap().is_none());
        // (the head, a leaf, the tile, at most another leaf: nowhere near the whole)
        assert!(asked.len() <= 4, "{asked:?}");
    }

    #[test]
    fn a_broken_archive_is_an_error() {
        assert!(Archive::open(&mut |_, n| Ok(vec![0; n as usize])).is_err());
        assert!(Archive::open(&mut |_, _| Ok(b"PMTiles\x03".to_vec())).is_err());
        assert!(directory(&[0xff, 0xff, 0xff, 0x7f, 1]).is_none());
    }
}
