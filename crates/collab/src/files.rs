//! The files the editors make (road types, junctions, buildings, their pictures), which the
//! map needs and nobody else has: which may be passed on, and how a host keeps them.

use std::collections::BTreeSet;

/// Where a host keeps the files: its own game folder. Called from the host's thread.
pub trait FileStore: Send + Sync {
    /// Every file an object or a road needs, itself included.
    fn bundle(&self, path: &str) -> Vec<String>;
    fn read(&self, path: &str) -> Option<Vec<u8>>;
    /// What its bytes come to.
    fn hash(&self, path: &str) -> Option<u64> {
        self.read(path).map(|d| hash(&d))
    }
    fn write(&self, path: &str, data: &[u8]) -> bool;
}

/// FNV-1a of a file's bytes, its length mixed in.
pub fn hash(b: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325 ^ b.len() as u64;
    for x in b {
        h = (h ^ *x as u64).wrapping_mul(0x100_0000_01b3);
    }
    h
}

/// The largest file passed on.
pub const LARGEST: usize = 32 << 20;
/// About how much goes in one message of files.
/// (little enough that an edit behind it does not wait long on a slow line)
pub const CHUNK: usize = 1 << 20;
/// The most paths asked about in one message.
pub const ASK: usize = 1500;

/// The kinds of file a game folder's own content is made of. Nothing that runs by itself.
const KINDS: &[&str] = &["sco", "sli", "x", "o3d", "cfg", "osc", "txt", "surf", "json", "oft", "bmp", "dds", "png", "jpg", "jpeg", "tga", "wav", "ogg"];

/// Whether a file may be passed on or taken from somebody: one an editor makes, in the folders
/// they are made in, and nowhere else, whatever the path says.
pub fn allowed(path: &str) -> bool {
    if path.len() > 240 || path.chars().any(|c| c.is_control() || matches!(c, ':' | '*' | '?' | '"' | '<' | '>' | '|')) {
        return false;
    }
    let parts: Vec<&str> = path.split(['\\', '/']).collect();
    // (no part empty, none of dots alone, none ending in one or in a space: Windows drops those)
    if parts.len() < 2 || parts.iter().any(|p| p.is_empty() || p.ends_with('.') || p.ends_with(' ') || p.starts_with(' ')) {
        return false;
    }
    let low: Vec<String> = parts.iter().map(|p| p.to_lowercase()).collect();
    // (names Windows keeps for its devices)
    if low.iter().any(|p| { let s = p.split('.').next().unwrap_or(""); matches!(s, "con" | "prn" | "aux" | "nul") || (s.len() == 4 && (s.starts_with("com") || s.starts_with("lpt"))) }) {
        return false;
    }
    let Some((_, kind)) = low.last().and_then(|n| n.rsplit_once('.')) else { return false };
    if !KINDS.contains(&kind) {
        return false;
    }
    match low[0].as_str() {
        "splines" | "sceneryobjects" => low.len() > 2 && low[1] == "openmapper",
        "fonts" => low.len() == 2 && low[1].starts_with("openmapper"),
        _ => false,
    }
}

/// A path as files are told apart by: the game's names are not case sensitive.
pub fn key(path: &str) -> String {
    path.replace('/', "\\").to_lowercase()
}

/// Each once, in order, those that may be passed on.
pub fn clean(paths: impl IntoIterator<Item = String>) -> Vec<String> {
    let mut seen = BTreeSet::new();
    paths.into_iter().filter(|p| allowed(p) && seen.insert(key(p))).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_what_editors_make_goes_and_only_where_it_is_made() {
        for p in ["Splines\\openMapper\\rn ar-calle 1x1 0a.sli", "Splines/openMapper/texture/oa_asfalto_1.dds", "Sceneryobjects\\openMapper\\Buildings\\Casa\\model\\casa.x", "Fonts\\openMapper Sans 48.oft"] {
            assert!(allowed(p), "{p}");
        }
        for p in [
            "Sceneryobjects\\openMapper\\..\\..\\Omsi.exe",
            "Sceneryobjects\\openMapper\\run.exe",
            "Sceneryobjects\\openMapper\\a.dll",
            "Sceneryobjects\\openMapper\\con.cfg",
            "Sceneryobjects\\openMapper\\a.sco ",
            "Sceneryobjects\\openMapper\\.. \\a.cfg",
            "C:\\Sceneryobjects\\openMapper\\a.sco",
            "\\Sceneryobjects\\openMapper\\a.sco",
            "Sceneryobjects\\Generic\\a.sco",
            "Sceneryobjects\\openMapper",
            "Vehicles\\openMapper\\a.cfg",
            "maps\\openMapper\\global.cfg",
            "Fonts\\Arial.oft",
            "Splines\\openMapper\\a.sli:hidden.txt",
        ] {
            assert!(!allowed(p), "{p}");
        }
    }
}
