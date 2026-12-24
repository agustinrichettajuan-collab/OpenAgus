//! The view under the ground: the map is cut at a height, what lies above it (the ground, the
//! streets, a tunnel's ceiling) is only a veil, and the pointer goes through to what lies below,
//! so tunnels are drawn, picked and moved as roads on the ground are.

use std::cell::Cell;

use super::*;

/// The cut leaves this much over the road looked at: its walls, but not the ceiling.
const OVER_ROAD: f64 = 3.2;
/// A road this far under the ground is one to look at.
const LOW: f64 = 2.5;

#[derive(Debug, Clone)]
pub struct Under {
    pub on: bool,
    /// How far under the ground it is cut (m); None: over the nearest tunnel's road.
    pub depth: Option<f64>,
    /// Worked out for the view as it is: the cut's height, and how far under the ground the
    /// pointer goes.
    at: Cell<Option<(f64, f64)>>,
    when: Cell<Option<Instant>>,
}

impl Default for Under {
    fn default() -> Self {
        Under { on: false, depth: None, at: Cell::new(None), when: Cell::new(None) }
    }
}

impl Editor {
    /// The height the view is cut at, while it is one under the ground.
    pub fn under_cut(&self) -> Option<f64> {
        self.under.at.get().filter(|_| self.under.on).map(|a| a.0)
    }

    /// How far under the ground the pointer goes: to the road drawn or looked at.
    pub(super) fn under_reach(&self) -> f64 {
        // (the ground itself is worked on with its own tools)
        if matches!(self.tool, Tool::Terrain | Tool::Paint) { return 0.0 }
        self.under.at.get().filter(|_| self.under.on).map(|a| a.1).unwrap_or(0.0)
    }

    pub fn see_under(&mut self, on: bool) {
        self.under.on = on;
        self.under.at.set(None);
        self.under.when.set(None);
    }

    /// The cut for a view of `target`, looked at again a few times a second.
    pub(super) fn aim_under(&self, target: DVec2) {
        if !self.under.on || self.under.when.get().is_some_and(|t| t.elapsed().as_millis() < 250) {
            return;
        }
        self.under.when.set(Some(Instant::now()));
        self.under.at.set(self.under_at(target));
    }

    fn under_at(&self, target: DVec2) -> Option<(f64, f64)> {
        let doc = self.doc.as_ref()?;
        let here = doc.ground(target);
        let drawn = -self.bridges.raise;
        let low = if self.tool == Tool::Roads && drawn > 0.5 { Some((here - drawn, drawn)) } else { self.low_road(doc, target) };
        let (cut, reach) = match low {
            Some((z, deep)) => ((z + OVER_ROAD).min(z + deep - 0.3), deep),
            None => (here - 1.0, 0.0),
        };
        Some(match self.under.depth {
            // (cut higher than the road, the pointer still goes down to it)
            Some(d) => (here - d, reach.max(d)),
            None => (cut, reach),
        })
    }

    /// The road under the ground nearest `p`, the one selected first: its height there and how
    /// far under the ground that is.
    fn low_road(&self, doc: &Document, p: DVec2) -> Option<(f64, f64)> {
        const AROUND: f64 = 400.0;
        let mut best: Option<(f64, f64, f64)> = None;
        for (k, t) in &doc.tiles {
            let org = tile_origin(*k);
            for s in t.tile.splines.iter().filter(|s| !s.deleted) {
                let from = org + DVec2::new(s.pos[0], s.pos[1]);
                if (from - p).length() > AROUND + s.length { continue }
                let mine = self.is_selected(Sel::Spline(*k, s.id));
                let c = omsi_geometry::SplineCurve::from_map(s, org);
                let n = (s.length / 8.0).ceil().max(1.0) as usize;
                for i in 0..=n {
                    let q = c.point_at(s.length * i as f64 / n as f64);
                    let far = (q.truncate() - p).length() - if mine { 1e6 } else { 0.0 };
                    if far > AROUND || best.is_some_and(|b| b.0 <= far) { continue }
                    let deep = doc.ground(q.truncate()) - q.z;
                    if deep >= LOW || mine && deep >= 0.8 { best = Some((far, q.z, deep)) }
                }
            }
        }
        best.map(|b| (b.1, b.2))
    }

    /// A ray as it goes on under the cut, and how far down what it can meet lies.
    pub(super) fn under_ray(&self, o: DVec3, d: DVec3, ground: Option<DVec3>) -> (DVec3, Option<DVec3>) {
        let Some(z) = self.under_cut().filter(|_| self.under_reach() > 0.0) else { return (o, ground) };
        let o = if o.z > z && d.z < -1e-6 { o + d * ((z - o.z) / d.z) } else { o };
        // (`ground` is where the road's level is met: a little further, for what lies on it)
        (o, ground.map(|g| { let g = g - DVec3::Z * (self.under_reach() + 1.5); if (g - o).dot(d) > 0.0 { g } else { o + d * 60.0 } }))
    }
}
