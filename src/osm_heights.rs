//! How far over or under the ground OpenStreetMap's bridges and tunnels put its roads: what
//! crosses what told from the ways' levels, a bridge lifted clear of what it passes over, a road
//! that goes under another one sunk, and the roads they lead into sloping back to the ground -
//! told for the whole network at once, so that all the roads that meet at a node meet at one
//! height.

use std::collections::{BinaryHeap, HashMap};

use glam::DVec2;

/// A place along a road: how far over the ground it lies there (m; under it below 0), and
/// whether on a bridge.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rise {
    pub at: DVec2,
    pub up: f64,
    pub deck: bool,
}

/// A bridge over a road, and over a track; and one more level up (m).
const OVER_ROAD: f64 = 6.8;
const OVER_TRACK: f64 = 7.6;
/// A road that dips under another one, and one in a tunnel (m).
const DIP: f64 = 6.2;
const TUNNEL: f64 = 7.2;
/// A tunnel shorter than this is a dip under what crosses it, open to the sky before and after.
const SHORT: f64 = 60.0;
/// A railway bridge longer than this is a viaduct: the streets under it do not dip (m).
const VIADUCT: f64 = 80.0;
/// The ramps' slope, and the steepest where something near has to stay on the ground.
const RAMP: f64 = 0.06;
const STEEPEST: f64 = 0.12;
/// Between two places looked at along a road (m).
const STEP: f64 = 6.0;

/// One road or track: a track or not, its nodes.
pub struct Line<'a> {
    pub track: bool,
    pub nodes: &'a [i64],
}

/// Where along the two pieces of line they cross, if they do.
fn cross(a: DVec2, b: DVec2, c: DVec2, d: DVec2) -> Option<DVec2> {
    let (r, s) = (b - a, d - c);
    let k = r.perp_dot(s);
    if k.abs() < 1e-9 {
        return None;
    }
    let (t, u) = ((c - a).perp_dot(s) / k, (c - a).perp_dot(r) / k);
    ((0.0..=1.0).contains(&t) && (0.0..=1.0).contains(&u)).then(|| a + r * t)
}

/// `from` spread over the network, `by` a metre taken off (`sign` 1, the most counts) or put on
/// (-1, the least does) along the way.
fn spread(from: &[(usize, f64)], net: &[Vec<(usize, f64)>], by: f64, sign: f64, none: f64) -> Vec<f64> {
    let mut v = vec![none; net.len()];
    let key = |x: f64| (x * sign * 1e4) as i64;
    let mut heap: BinaryHeap<(i64, usize)> = BinaryHeap::new();
    for &(n, x) in from {
        if (x - v[n]) * sign > 0.0 {
            v[n] = x;
            heap.push((key(x), n));
        }
    }
    while let Some((k, n)) = heap.pop() {
        if k < key(v[n]) {
            continue;
        }
        for &(m, len) in &net[n] {
            let x = v[n] - sign * by * len;
            if (sign < 0.0 || x > 0.0) && (x - v[m]) * sign > 1e-3 {
                v[m] = x;
                heap.push((key(x), m));
            }
        }
    }
    v
}

/// The heights of the lines, in step with them; empty for one that lies on the ground all along.
/// `level`: over (above 0) or under the ground, by the two nodes of a piece, where it is not 0.
pub fn heights(lines: &[Line], at: &HashMap<i64, DVec2>, level: &HashMap<(i64, i64), i8>) -> Vec<Vec<Rise>> {
    let mut out: Vec<Vec<Rise>> = lines.iter().map(|_| Vec::new()).collect();
    if level.is_empty() {
        return out;
    }
    // the network, a place every few metres
    let mut place: Vec<DVec2> = Vec::new();
    let mut of: HashMap<i64, usize> = HashMap::new();
    let mut runs_on: Vec<Vec<usize>> = Vec::new();
    // (of each piece between two of the line's places: its level)
    let mut lifted: Vec<Vec<i8>> = Vec::new();
    for l in lines {
        let (mut seq, mut lev): (Vec<usize>, Vec<i8>) = Default::default();
        for (i, n) in l.nodes.iter().enumerate() {
            let p = at[n];
            if i > 0 {
                let q = at[&l.nodes[i - 1]];
                let lv = level.get(&(l.nodes[i - 1], *n)).copied().unwrap_or(0);
                let k = ((p - q).length() / STEP).ceil().max(1.0) as usize;
                for j in 1..k {
                    place.push(q.lerp(p, j as f64 / k as f64));
                    seq.push(place.len() - 1);
                }
                lev.extend(std::iter::repeat_n(lv, k));
            }
            seq.push(*of.entry(*n).or_insert_with(|| { place.push(p); place.len() - 1 }));
        }
        runs_on.push(seq);
        lifted.push(lev);
    }
    let mut net: Vec<Vec<(usize, f64)>> = vec![Vec::new(); place.len()];
    // (what has to stay on the ground: a road where a track crosses it at its level)
    let mut held: Vec<(usize, f64)> = Vec::new();
    let mut held_down: Vec<(usize, f64)> = Vec::new();
    let mut rails = vec![false; place.len()];
    for (l, seq) in lines.iter().zip(&runs_on) {
        for w in seq.windows(2) {
            if l.track {
                (rails[w[0]], rails[w[1]]) = (true, true);
            } else {
                let d = (place[w[1]] - place[w[0]]).length();
                net[w[0]].push((w[1], d));
                net[w[1]].push((w[0], d));
            }
        }
    }
    for (n, _) in rails.iter().enumerate().filter(|r| *r.1) {
        held.push((n, 0.0));
        held_down.push((n, 0.0));
    }
    // each bridge and tunnel: what crosses it says how high or deep
    let (mut up, mut down): (Vec<(usize, f64)>, Vec<(usize, f64)>) = Default::default();
    let mut decks: Vec<Vec<bool>> = lifted.iter().map(|l| vec![false; l.len()]).collect();
    // (the places of line `j` within `reach` of where something crosses its piece `k`)
    let round = |j: usize, k: usize, x: DVec2, reach: f64| -> Vec<usize> {
        let seq = &runs_on[j];
        let n = (reach / 2.0).ceil() as usize;
        (k.saturating_sub(n)..(k + 2 + n).min(seq.len())).map(|i| seq[i]).filter(|&p| (place[p] - x).length() < reach).chain([seq[k], seq[k + 1]]).collect()
    };
    for (i, l) in lines.iter().enumerate() {
        let mut runs: Vec<(usize, usize, i8)> = Vec::new();
        let seq = &runs_on[i];
        for (k, &lv) in lifted[i].iter().enumerate().filter(|x| *x.1 != 0) {
            match runs.last_mut() {
                // (a gap of a few metres between two bridges is bridged)
                Some(r) if r.2.signum() == lv.signum() && k - r.1 <= 2 => { r.1 = k + 1; if lv.abs() > r.2.abs() { r.2 = lv } }
                _ => runs.push((k, k + 1, lv)),
            }
        }
        for (from, to, lv) in runs {
            let len: f64 = seq[from..=to].windows(2).map(|w| (place[w[1]] - place[w[0]]).length()).sum();
            let (lo, hi) = seq[from..=to].iter().fold((DVec2::MAX, DVec2::MIN), |b, &p| (b.0.min(place[p]), b.1.max(place[p])));
            let mut high: f64 = 0.0;
            for (j, m) in lines.iter().enumerate().filter(|x| x.0 != i) {
                let other = &runs_on[j];
                for (k, o) in other.windows(2).enumerate() {
                    let (c, d) = (place[o[0]], place[o[1]]);
                    if c.max(d).cmplt(lo).any() || c.min(d).cmpgt(hi).any() {
                        continue;
                    }
                    let ol = lifted[j][k];
                    let Some(x) = (from..to).filter(|&q| !o.contains(&seq[q]) && !o.contains(&seq[q + 1])).find_map(|q| cross(place[seq[q]], place[seq[q + 1]], c, d)) else { continue };
                    if lv < 0 {
                        // (what passes over a tunnel does not go down into it)
                        if ol >= 0 && !m.track {
                            held_down.extend(round(j, k, x, 10.0).into_iter().map(|p| (p, 0.0)));
                        }
                    } else if ol < 0 || ol >= lv {
                        // (it goes down under the bridge itself; or it passes over it)
                    } else if l.track {
                        // (a railway stays level: the road dips under it)
                        if !m.track && ol == 0 && len <= VIADUCT {
                            down.extend(round(j, k, x, 9.0).into_iter().map(|p| (p, DIP)));
                        }
                    } else {
                        high = high.max(if m.track { OVER_TRACK } else { OVER_ROAD } + ol.max(0) as f64 * OVER_ROAD);
                        if ol == 0 && !m.track {
                            held.extend(round(j, k, x, 10.0).into_iter().map(|p| (p, 0.0)));
                        }
                    }
                }
            }
            if l.track {
                continue;
            }
            if lv < 0 {
                let deep = if len < SHORT { DIP } else { TUNNEL } + (lv.abs() - 1) as f64 * OVER_ROAD;
                down.extend(seq[from..=to].iter().map(|&p| (p, deep)));
            } else {
                decks[i][from..to].fill(true);
                if high > 0.0 {
                    up.extend(seq[from..=to].iter().map(|&p| (p, high)));
                }
            }
        }
    }
    // the roads they lead into slope back to the ground
    let bound = |of: &[(usize, f64)]| spread(of, &net, STEEPEST, -1.0, f64::MAX);
    let (up, held) = (spread(&up, &net, RAMP, 1.0, 0.0), bound(&held));
    let (down, held_down) = (spread(&down, &net, RAMP, 1.0, 0.0), bound(&held_down));
    let v: Vec<f64> = (0..place.len()).map(|n| up[n].min(held[n]) - down[n].min(held_down[n])).collect();
    for (i, l) in lines.iter().enumerate().filter(|l| !l.1.track) {
        let seq = &runs_on[i];
        if !decks[i].contains(&true) && seq.iter().all(|&p| v[p].abs() < 0.05) {
            continue;
        }
        let _ = l;
        let mut s = vec![0.0];
        for w in seq.windows(2) {
            s.push(s.last().unwrap() + (place[w[1]] - place[w[0]]).length());
        }
        let total = *s.last().unwrap();
        out[i] = (0..seq.len())
            .map(|k| {
                // (rounded where a slope begins and ends; its own ends as the others there have them)
                let w = 14.0f64.min(s[k]).min(total - s[k]);
                let near: Vec<f64> = (0..seq.len()).filter(|&q| (s[q] - s[k]).abs() <= w + 1e-6).map(|q| v[seq[q]]).collect();
                let deck = k.checked_sub(1).is_some_and(|q| decks[i][q]) || decks[i].get(k).copied().unwrap_or(false);
                Rise { at: place[seq[k]], up: near.iter().sum::<f64>() / near.len() as f64, deck }
            })
            .collect();
    }
    out
}

/// The road's rise at `p`, about `s` metres along it: (how far up, on a bridge).
pub fn rise_at(rises: &[Rise], p: DVec2, s: f64) -> (f64, bool) {
    let (mut at, mut best) = (0.0, (f64::MAX, 0.0, false));
    for w in rises.windows(2) {
        let d = w[1].at - w[0].at;
        let len = d.length();
        if at + len > s - 40.0 && at < s + 40.0 {
            let t = ((p - w[0].at).dot(d) / d.length_squared().max(1e-9)).clamp(0.0, 1.0);
            let far = (w[0].at + d * t - p).length();
            if far < best.0 {
                best = (far, w[0].up + (w[1].up - w[0].up) * t, w[0].deck && w[1].deck);
            }
        }
        at += len;
    }
    (best.1, best.2)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A town of streets 60 m apart, some of them on bridges and in tunnels wherever they fall:
    /// what meets at a node has one height there, nothing leaps, and what is crossed stays down.
    #[test]
    fn a_whole_network_hangs_together() {
        let id = |x: i64, y: i64| x * 100 + y;
        let at: HashMap<i64, DVec2> = (0..12).flat_map(|x| (0..12).map(move |y| (x * 100 + y, DVec2::new(x as f64 * 60.0, y as f64 * 60.0)))).chain([(9001, DVec2::new(-20.0, 90.0)), (9002, DVec2::new(330.0, 90.0)), (9003, DVec2::new(390.0, 90.0)), (9004, DVec2::new(700.0, 90.0))]).collect();
        let mut nodes: Vec<Vec<i64>> = (0..12).map(|x| (0..12).map(|y| id(x, y)).collect()).collect();
        nodes.extend((0..12).map(|y| (0..12).map(|x| id(x, y)).collect::<Vec<_>>()));
        // (one that crosses them all without meeting them, on a bridge over one)
        nodes.push(vec![9001, 9002, 9003, 9004]);
        // (a ring, and a street there and back)
        nodes.push(vec![id(3, 3), id(4, 4), id(5, 3), id(3, 3)]);
        for seed in 0..40i64 {
            let mut level: HashMap<(i64, i64), i8> = HashMap::new();
            let mut set = |a: i64, b: i64, l: i8| { level.insert((a, b), l); level.insert((b, a), l); };
            set(9002, 9003, 1);
            for k in 0..5 {
                let (x, y) = ((seed * 7 + k * 5) % 11, (seed * 3 + k * 11) % 11);
                if k % 2 == 0 { set(id(x, y), id(x + 1, y), if k == 2 { -1 } else { 1 }) } else { set(id(x, y), id(x, y + 1), 2) }
            }
            let lines: Vec<Line> = nodes.iter().enumerate().map(|(i, n)| Line { track: seed % 4 == 0 && i == 2, nodes: n }).collect();
            let h = heights(&lines, &at, &level);
            let mut at_node: HashMap<i64, f64> = HashMap::new();
            for (l, r) in lines.iter().zip(&h) {
                assert!(r.is_empty() || !l.track);
                for w in r.windows(2) {
                    let d = (w[1].at - w[0].at).length();
                    assert!((w[1].up - w[0].up).abs() <= d * 0.25 + 0.01, "{seed}: {w:?}");
                    assert!(w[0].up.abs() < 40.0 && w[0].up.is_finite());
                }
                for n in [l.nodes[0], *l.nodes.last().unwrap()] {
                    let up = if r.is_empty() { 0.0 } else { rise_at(r, at[&n], if n == l.nodes[0] { 0.0 } else { r.windows(2).map(|w| (w[1].at - w[0].at).length()).sum() }).0 };
                    let had = *at_node.entry(n).or_insert(up);
                    assert!((had - up).abs() < 0.06, "{seed}: node {n}: {had} and {up}");
                }
            }
            // over the street it crosses
            let up = rise_at(&h[24], DVec2::new(360.0, 90.0), 380.0);
            let low = if h[6].is_empty() { 0.0 } else { rise_at(&h[6], DVec2::new(360.0, 90.0), 90.0).0 };
            assert!(up.1 && up.0 - low > 5.0, "{seed}: {up:?} over {low}");
        }
        // nothing off the ground: nothing to tell
        let lines: Vec<Line> = nodes.iter().map(|n| Line { track: false, nodes: n }).collect();
        assert!(heights(&lines, &at, &HashMap::new()).iter().all(|r| r.is_empty()));
    }
}
