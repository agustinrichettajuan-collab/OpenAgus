//! Street corners cut off (the ochava of Argentine towns): the footway's far edge, where the
//! houses begin, does not turn the corner with the kerb but runs straight across it, so the
//! footway is wider there. The kerb stays as it is; the room between the footway and the cut is
//! filled with more of the same paving.

use super::*;

/// The corner of the plots: where the two footways' far edges would meet, the way out along
/// each road from there, and how far along each the cut begins.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Cut {
    pub at: DVec2,
    pub ways: [DVec2; 2],
    pub leg: f64,
}

/// How long a leg may be asked for (m).
pub const LEGS: std::ops::RangeInclusive<f64> = 2.0..=10.0;

impl Cut {
    /// Between two far edges: a point and the way out of each. None where the roads run on into
    /// one another or lie too sharp for a corner.
    pub fn between(a: (DVec2, DVec2), b: (DVec2, DVec2), leg: f64) -> Option<Cut> {
        let cross = a.1.perp_dot(b.1);
        let turn = a.1.angle_to(b.1).to_degrees().abs();
        if leg < 0.5 || !(45.0..=135.0).contains(&turn) {
            return None;
        }
        let t = (b.0 - a.0).perp_dot(b.1) / cross;
        let at = a.0 + a.1 * t;
        Some(Cut { at, ways: [a.1, b.1], leg })
    }

    /// Where a point lies along the two ways from the corner (the cut: their sum is the leg).
    pub fn along(&self, p: DVec2) -> (f64, f64) {
        let q = p - self.at;
        let c = self.ways[0].perp_dot(self.ways[1]);
        (q.perp_dot(self.ways[1]) / c, self.ways[0].perp_dot(q) / c)
    }

    pub fn ends(&self) -> [DVec2; 2] {
        self.ways.map(|w| self.at + w * self.leg)
    }
}

/// The far edge of a corner's footway as laid (`edge`: points from the one road to the other,
/// with the texture's across place there and its along one), filled out to the cut. `inward`:
/// the across place the texture may run back to, and its metres.
pub(super) fn fill(mesh: &mut Mesh, cut: &Cut, edge: &[(DVec3, f64, f64)], inward: (f64, f64), per_m: f64, mat: usize) {
    // (a cut that would run through the paving is moved out to its edge)
    let reach = edge.iter().map(|e| cut.along(e.0.truncate())).filter(|q| q.0 > 0.03 && q.1 > 0.03).map(|q| q.0 + q.1).fold(0.0, f64::max);
    let cut = Cut { leg: cut.leg.max(reach + 0.02), ..*cut };
    let [a, b] = cut.ends();
    let mut outer: Vec<(DVec3, f64, f64)> = edge.iter().copied().filter(|e| { let q = cut.along(e.0.truncate()); q.0 + q.1 < cut.leg - 1e-6 }).collect();
    if outer.is_empty() {
        return;
    }
    // (from the cut's one end along the road's far edge, round, and out to its other end)
    let first = outer[0];
    let last = outer[outer.len() - 1];
    let d0 = (first.0.truncate() - a).length();
    let d1 = (last.0.truncate() - b).length();
    outer.insert(0, (a.extend(first.0.z), first.1, first.2 - d0 * per_m));
    outer.push((b.extend(last.0.z), last.1, last.2 + d1 * per_m));
    let way = b - a;
    let across: Vec<(DVec3, f64, f64)> = outer
        .iter()
        .map(|o| {
            let t = ((o.0.truncate() - a).dot(way) / way.length_squared()).clamp(0.0, 1.0);
            let p = a + way * t;
            let deep = ((p - o.0.truncate()).length() / inward.1.max(0.1)).min(1.0);
            (p.extend(o.0.z), o.1 + (inward.0 - o.1) * deep, o.2)
        })
        .collect();
    for i in 0..outer.len() - 1 {
        let q = [outer[i], outer[i + 1], across[i + 1], across[i]];
        for t in [[0, 1, 2], [0, 2, 3]] {
            mesh.tri(t.map(|k| q[k].0), t.map(|k| [q[k].1, q[k].2]), DVec3::Z, mat);
        }
    }
}
