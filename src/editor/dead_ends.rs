//! Streets that end: the free end of a road closed with its kerb, or given a bulb to turn in
//! (see `crate::junction::dead_end`).

use super::*;
use crate::junction::{dead_end, Arm, Options};

/// The bulb's radius to begin with (m).
pub const BULB: f64 = 9.0;

impl Editor {
    /// The free end of a road nearest a place on it: none where both go on or lead to a junction.
    pub fn free_end_of(&self, assets: &mut Assets, k: TileKey, id: i64, near: DVec2) -> Option<Arm> {
        let held: Vec<(i64, bool)> = self.own_plates().into_iter().flat_map(|p| self.arms_of_plate(assets, p)).map(|a| (a.id, a.at_end)).collect();
        let doc = self.doc.as_ref()?;
        // (either end of the whole road the piece is of)
        let mut ends: Vec<(f64, Arm)> = Vec::new();
        for s in crate::trolley::road_chain(doc, k, id) {
            let Sel::Spline(key, id) = s else { continue };
            let Some(sp) = doc.spline(key, id) else { continue };
            let c = omsi_geometry::SplineCurve::from_map(sp, tile_origin(key));
            for (at_end, next, at) in [(false, sp.prev_id, 0.0), (true, sp.next_id, sp.length)] {
                if next == 0 && !held.contains(&(id, at_end)) {
                    ends.push(((c.point_at(at).truncate() - near).length(), Arm { key, id, at_end }));
                }
            }
        }
        ends.into_iter().min_by(|a, b| a.0.total_cmp(&b.0)).map(|e| e.1)
    }

    /// The end of a road made a dead end: closed straight across (0), or with a bulb of this
    /// radius. One undo step.
    pub fn make_dead_end(&mut self, assets: &mut Assets, arm: Arm, radius: f64) -> Option<i64> {
        let content = self.content_dir.clone()?;
        let asphalt = self.asphalt.clone();
        let doc = self.doc.as_mut()?;
        let centre = dead_end::centre(doc, assets, &arm, radius)?;
        self.history.begin(tr("Dead end", "Тупик"));
        let reach = radius + 25.0;
        let (lo, hi) = (tile_of(centre.truncate() - DVec2::splat(reach)), tile_of(centre.truncate() + DVec2::splat(reach)));
        for x in lo.0..=hi.0 {
            for y in lo.1..=hi.1 {
                if doc.tiles.contains_key(&(x, y)) {
                    self.history.touch_tile(doc, (x, y));
                }
            }
        }
        self.history.touch_global(doc);
        match crate::junction::make_with(doc, assets, &content, asphalt.as_deref(), centre, &[arm], &Options { dead_end: Some(radius), ..Default::default() }) {
            Ok(id) => {
                self.finish_step();
                let k = self.doc.as_ref()?.tiles.iter().find(|(_, t)| t.tile.objects.iter().any(|o| o.id == id)).map(|(k, _)| *k)?;
                self.set_selection(vec![Sel::Object(k, id)]);
                Some(id)
            }
            Err(e) => {
                self.history.cancel();
                self.error(format!("{e}"));
                None
            }
        }
    }

    /// The free end of the road clicked made a dead end; why not, said.
    pub fn dead_end_near(&mut self, assets: &mut Assets, k: TileKey, id: i64, near: DVec2, radius: f64) {
        match self.free_end_of(assets, k, id, near) {
            Some(arm) => {
                self.make_dead_end(assets, arm, radius);
            }
            None => self.error(tr("Both ends of this road lead on somewhere", "Оба конца этой дороги куда-то ведут")),
        }
    }
}
