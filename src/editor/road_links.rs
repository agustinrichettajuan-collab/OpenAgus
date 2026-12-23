//! Roads of the map joined where they meet but do not quite touch: streets a little offset
//! from each other, ends that stop short of a road, several roads that end at one place.

use super::*;

/// How far a road is carried on to the one it leads to (m), past its own end.
const REACH_AHEAD: f64 = 12.0;
/// Road ends this near each other are one place: over the whole map, and where asked for at a
/// click (m).
const ONE_PLACE: f64 = 3.0;
const ONE_PLACE_ASKED: f64 = 8.0;
/// Roads further apart in height than this are a bridge (m).
const LEVEL: f64 = 2.5;

/// Why a place where roads meet was left without a junction.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum AjLeft {
    /// One passes this far above the other (m).
    Bridge(f64),
    /// They cross at this sharp an angle (degrees).
    Sharp(f64),
    /// The map's author made a junction of their own there.
    Authors,
}

/// A road's free end.
#[derive(Clone, Copy)]
struct FreeEnd {
    key: TileKey,
    id: i64,
    at_end: bool,
    pos: DVec3,
    /// The heading from the end back along the road.
    back: f64,
    half: f64,
}

/// Whether a point lies in the circle asked for (none: everywhere).
pub(super) fn in_circle(area: Option<(DVec2, f64)>, p: DVec2) -> bool {
    area.is_none_or(|(c, r)| (p - c).length() <= r)
}

/// Whether any part of a spline comes into the circle asked for, wherever it starts.
pub(super) fn reaches(s: &MapSpline, org: DVec2, area: Option<(DVec2, f64)>) -> bool {
    let Some((c, r)) = area else { return true };
    let start = DVec2::new(org.x + s.pos[0], org.y + s.pos[1]);
    if (start - c).length() > s.length + r {
        return false;
    }
    let curve = omsi_geometry::SplineCurve::from_map(s, org);
    crate::junction::polyline(&curve).windows(2).any(|w| {
        let d = w[1].0 - w[0].0;
        let t = ((c - w[0].0).dot(d) / d.length_squared().max(1e-9)).clamp(0.0, 1.0);
        (w[0].0 + d * t - c).length() <= r
    })
}

/// The point nearest to all the lines the roads come in along; the middle of their ends where
/// that lies away from them (roads nearly in line).
fn meeting_place(ends: &[FreeEnd]) -> DVec3 {
    let mid = ends.iter().map(|e| e.pos).sum::<DVec3>() / ends.len() as f64;
    let (mut xx, mut xy, mut yy, mut b) = (0.0, 0.0, 0.0, DVec2::ZERO);
    for e in ends {
        let n = roads::right(e.back);
        let k = n.dot(e.pos.truncate());
        xx += n.x * n.x;
        xy += n.x * n.y;
        yy += n.y * n.y;
        b += n * k;
    }
    let det = xx * yy - xy * xy;
    if det < 0.1 {
        return mid;
    }
    let p = DVec2::new((yy * b.x - xy * b.y) / det, (xx * b.y - xy * b.x) / det);
    if (p - mid.truncate()).length() > ONE_PLACE_ASKED { mid } else { p.extend(mid.z) }
}

impl Editor {
    /// The free ends of the roads in a circle, but those at a junction piece's connector (joined
    /// already) and those where the map's author made a junction.
    fn loose_road_ends(&self, assets: &mut Assets, area: Option<(DVec2, f64)>) -> Vec<FreeEnd> {
        let Some(doc) = self.doc.as_ref() else { return Vec::new() };
        let mut out = Vec::new();
        for (k, t) in &doc.tiles {
            let org = tile_origin(*k);
            for s in t.tile.splines.iter().filter(|s| !s.deleted && s.length > 0.1 && (s.prev_id == 0 || s.next_id == 0)) {
                if !reaches(s, org, area) {
                    continue;
                }
                let Some(m) = assets.spline(&s.file) else { continue };
                if !m.joinable() || m.is_track() || !self.road_styles.get(&s.file).junctions {
                    continue;
                }
                let c = omsi_geometry::SplineCurve::from_map(s, org);
                let half = m.half_width as f64;
                if s.prev_id == 0 {
                    out.push(FreeEnd { key: *k, id: s.id, at_end: false, pos: c.point_at(0.0), back: c.heading_at(0.0), half });
                }
                if s.next_id == 0 {
                    out.push(FreeEnd { key: *k, id: s.id, at_end: true, pos: c.end_point(), back: roads::norm_deg(c.heading_at(s.length) + 180.0), half });
                }
            }
        }
        out.retain(|e| in_circle(area, e.pos.truncate()) && !self.aj_keep.as_ref().is_some_and(|k| aj_kept(k, e.pos.truncate())));
        if out.is_empty() {
            return out;
        }
        // (the connectors, in 4 m cells: a whole map has many of both)
        let cell = |p: DVec2| ((p.x / 4.0).floor() as i64, (p.y / 4.0).floor() as i64);
        let mut held: std::collections::HashMap<(i64, i64), Vec<DVec2>> = Default::default();
        // (and only the models of what stands near an end are asked for)
        let wide = |p: DVec2| ((p.x / 150.0).floor() as i64, (p.y / 150.0).floor() as i64);
        let by: std::collections::HashSet<(i64, i64)> = out.iter().map(|e| wide(e.pos.truncate())).flat_map(|(x, y)| (-1..=1).flat_map(move |dx| (-1..=1).map(move |dy| (x + dx, y + dy)))).collect();
        for (k, t) in &doc.tiles {
            for o in &t.tile.objects {
                let at = tile_origin(*k) + DVec2::new(o.pos[0], o.pos[1]);
                if !by.contains(&wide(at)) {
                    continue;
                }
                // (a plate of openMapper's from its file: one made a moment ago has no model yet)
                let helpers: Vec<[f32; 4]> = if is_own_junction(&o.file) {
                    self.content_dir.as_deref().and_then(|c| plate_helpers(c, assets, &o.file)).map(|h| h.1).unwrap_or_default()
                } else {
                    assets.object(&o.file).map(|m| m.helpers.iter().map(|h| h.0).collect()).unwrap_or_default()
                };
                let turn = object_matrix(DVec3::ZERO, o.rot);
                for h in &helpers {
                    let p = at + turn.transform_point3(Vec3::new(h[0], h[1], h[2])).as_dvec3().truncate();
                    held.entry(cell(p)).or_default().push(p);
                }
            }
        }
        // (a connector holds the one road end nearest it: a street across may end just beside it)
        let mut taken: std::collections::HashSet<(i64, bool)> = Default::default();
        let mut ends: std::collections::HashMap<(i64, i64), Vec<usize>> = Default::default();
        for (i, e) in out.iter().enumerate() {
            ends.entry(cell(e.pos.truncate())).or_default().push(i);
        }
        for q in held.values().flatten() {
            let (x, y) = cell(*q);
            let near = (-1..=1).flat_map(|dx| (-1..=1).map(move |dy| (x + dx, y + dy))).filter_map(|c| ends.get(&c)).flatten();
            let best = near.map(|&i| (i, (out[i].pos.truncate() - *q).length())).filter(|b| b.1 < 1.0).min_by(|a, b| a.1.total_cmp(&b.1));
            if let Some((i, _)) = best {
                taken.insert((out[i].id, out[i].at_end));
            }
        }
        out.retain(|e| !taken.contains(&(e.id, e.at_end)));
        out
    }

    /// Junctions where three or more roads end at one place and none runs on through it. How
    /// many were made. Inside an open history step.
    pub(super) fn join_ends_at_places(&mut self, assets: &mut Assets, area: Option<(DVec2, f64)>) -> usize {
        let Some(content) = self.content_dir.clone() else { return 0 };
        let (asphalt, styles, follow) = (self.asphalt.clone(), self.road_styles.clone(), self.follow_ground);
        let near = if area.is_some() { ONE_PLACE_ASKED } else { ONE_PLACE };
        let mut all = self.loose_road_ends(assets, area);
        // (an end that meets a road's middle is a T junction, made as one)
        all.retain(|e| self.road_middle_at(assets, (e.key, e.id), e.at_end, &[e.id]).is_none());
        let mut used = vec![false; all.len()];
        let mut made = 0;
        for i in 0..all.len() {
            if used[i] {
                continue;
            }
            let round = |p: DVec3| -> Vec<usize> { (0..all.len()).filter(|&j| !used[j] && (all[j].pos - p).truncate().length() < near && (all[j].pos.z - p.z).abs() < LEVEL).collect() };
            // (round this end first, then round the place the roads found there lead to)
            let first = round(all[i].pos);
            if first.len() < 2 {
                continue;
            }
            let group = round(meeting_place(&first.iter().map(|&j| all[j]).collect::<Vec<_>>()));
            // (a road's two ends are not two roads: a short piece on its own is no arm)
            if group.len() < 3 || group.iter().any(|&a| group.iter().any(|&b| a != b && all[a].id == all[b].id)) {
                continue;
            }
            let ends: Vec<FreeEnd> = group.iter().map(|&j| all[j]).collect();
            let centre = meeting_place(&ends);
            if self.plate_under(assets, centre.truncate()).is_some() {
                continue;
            }
            for &j in &group {
                used[j] = true;
            }
            let angle = |a: f64, b: f64| (roads::norm_deg(a - b + 180.0) - 180.0).abs();
            let pairs: Vec<(usize, usize, f64)> = (0..ends.len()).flat_map(|a| (a + 1..ends.len()).map(move |b| (a, b))).map(|(a, b)| (a, b, angle(ends[a].back, ends[b].back))).collect();
            let Some(doc) = self.doc.as_mut() else { break };
            let corner = ends.iter().filter_map(|e| doc.spline(e.key, e.id)).map(|s| styles.get(&s.file).corner).fold(1.0f64, f64::max).clamp(0.5, 3.0);
            let r = crate::junction::radius_of_corners(&ends.iter().map(|e| e.half).collect::<Vec<_>>(), &pairs) * corner;
            let cut = crate::junction::cut_back(doc, assets, &ends.iter().map(|e| Some((e.key, e.id, e.at_end))).collect::<Vec<_>>(), r);
            // (less what an end stops short of the place by already)
            let arms: Vec<crate::junction::Arm> = ends
                .iter()
                .zip(&cut)
                .filter_map(|(e, b)| doc.trim(e.key, e.id, e.at_end, (b - (e.pos - centre).truncate().dot(roads::dir(e.back))).max(0.0)))
                .map(|x| crate::junction::Arm { key: x.0, id: x.1, at_end: x.2 })
                .collect();
            if arms.len() < 3 {
                continue;
            }
            let opts = style_options(doc, &styles, &arms, centre);
            match crate::junction::make_with(doc, assets, &content, asphalt.as_deref(), centre, &arms, &opts) {
                Ok(_) => {
                    made += 1;
                    if follow {
                        let at = arm_ends_world(doc, &arms);
                        let reach = crate::junction::reach(doc, assets, centre, &arms);
                        conform_disc(doc, centre, reach, &at);
                    }
                }
                Err(e) => log::warn!("junction where roads end: {e}"),
            }
        }
        made
    }

    /// Roads that stop up to [`REACH_AHEAD`] short of the road they lead to are carried on to
    /// it, straight on. How many were. Inside an open history step.
    pub(super) fn reach_roads_ahead(&mut self, assets: &mut Assets, area: Option<(DVec2, f64)>) -> usize {
        let ends = self.loose_road_ends(assets, area);
        let mut done = 0;
        for e in ends {
            if self.road_middle_at(assets, (e.key, e.id), e.at_end, &[e.id]).is_some() || self.plate_under(assets, e.pos.truncate()).is_some() {
                continue;
            }
            let Some(doc) = self.doc.as_mut() else { break };
            let ahead = roads::norm_deg(e.back + 180.0);
            let from = e.pos.truncate();
            let ray = [(from, 0.0), (from + roads::dir(ahead) * (REACH_AHEAD + 10.0), REACH_AHEAD + 10.0)];
            let mut best: Option<(f64, f64)> = None;
            for (k, t) in &doc.tiles {
                let org = tile_origin(*k);
                for s in t.tile.splines.iter().filter(|s| !s.deleted && s.id != e.id && reaches(s, org, Some((from, REACH_AHEAD + 10.0)))) {
                    let Some(m) = assets.spline(&s.file) else { continue };
                    if !m.joinable() || m.is_track() || !self.road_styles.get(&s.file).junctions {
                        continue;
                    }
                    let c = omsi_geometry::SplineCurve::from_map(s, org);
                    for (_, d, at) in crate::junction::crossings(&ray, &crate::junction::polyline(&c)) {
                        let turn = (roads::norm_deg(ahead - c.heading_at(at) + 180.0) - 180.0).abs();
                        let z = c.point_at(at).z;
                        // (measured to the road's edge, as one sees the gap)
                        if d > 0.1 && d - m.half_width as f64 <= REACH_AHEAD && turn.min(180.0 - turn) >= 30.0 && (z - e.pos.z).abs() <= LEVEL && best.is_none_or(|b| d < b.0) {
                            best = Some((d, z));
                        }
                    }
                }
            }
            let Some((len, z)) = best else { continue };
            // (the new piece runs the way the road does: out of its end, or into its start)
            let (start, heading, z0, z1) = if e.at_end { (from, ahead, e.pos.z, z) } else { (from + roads::dir(ahead) * len, e.back, z, e.pos.z) };
            let k = tile_of(start);
            let Some(old) = doc.spline(e.key, e.id).cloned() else { continue };
            if !doc.tiles.contains_key(&k) {
                continue;
            }
            let id = doc.new_id();
            let org = tile_origin(k);
            let grade = (z1 - z0) / len.max(0.01) * 100.0;
            let piece = MapSpline {
                file: old.file.clone(),
                id,
                pos: [start.x - org.x, start.y - org.y, z0],
                heading,
                length: len,
                radius: 0.0,
                grad_start: grade,
                grad_end: grade,
                delta_h: Some(z1 - z0),
                is_h: true,
                mirror: old.mirror,
                prev_id: if e.at_end { e.id } else { 0 },
                next_id: if e.at_end { 0 } else { e.id },
                ..Default::default()
            };
            if let Some(t) = doc.tiles.get_mut(&k) {
                t.tile.splines.push(piece);
                t.touch_content();
            }
            if let Some(t) = doc.tiles.get_mut(&e.key) {
                if let Some(s) = t.tile.splines.iter_mut().find(|s| s.id == e.id) {
                    if e.at_end { s.next_id = id } else { s.prev_id = id }
                }
                t.touch_content();
            }
            done += 1;
        }
        done
    }

    /// Roads whose free end lies on one of openMapper's junction plates without being an arm of
    /// it (the street across a little off its middle): cut back to the plate's edge and made an
    /// arm. `drawn`: after a road was drawn, its pieces and the plates there were before it (only
    /// the new ones take roads in). How many roads were taken in. Inside an open history step.
    pub(super) fn take_in_loose_ends(&mut self, assets: &mut Assets, drawn: Option<(&[(TileKey, i64)], &std::collections::HashSet<i64>)>) -> usize {
        // (what was drawn is looked at along its whole way: its pieces have been cut since)
        let area = match drawn {
            None => self.aj_area,
            Some(_) => match self.road_plan.as_ref().and_then(|p| Some((p.0.first()?.start, p.0.last()?.end(), roads::total_length(&p.0)))) {
                Some((a, b, len)) => Some(((a + b) * 0.5, len * 0.5 + 30.0)),
                None => return 0,
            },
        };
        let mut joined: Vec<i64> = Vec::new();
        for e in self.loose_road_ends(assets, area) {
            // (the drawn road's own ends on a plate are joined by the click itself)
            if drawn.is_some_and(|(d, _)| d.iter().any(|x| x.1 == e.id)) && (self.road_plate_start.is_some() || self.road_plate_end.is_some()) {
                continue;
            }
            let Some((jid, centre, r)) = self.plate_under(assets, e.pos.truncate()) else { continue };
            if drawn.is_some_and(|(_, old)| old.contains(&jid)) || (e.pos.z - centre.z).abs() > LEVEL {
                continue;
            }
            self.touch_around(&[e.pos.truncate()], r + 10.0);
            let out = (e.pos - centre).truncate().dot(roads::dir(e.back));
            let Some(doc) = self.doc.as_mut() else { break };
            let Some(arm) = doc.trim(e.key, e.id, e.at_end, (r - out).max(0.0)) else { continue };
            self.pending_arms.entry(jid).or_default().push(crate::junction::Arm { key: arm.0, id: arm.1, at_end: arm.2 });
            joined.push(jid);
        }
        let n = joined.len();
        joined.sort_unstable();
        joined.dedup();
        for jid in joined {
            if drawn.is_some() {
                self.pending_rebuild.push(jid);
            } else {
                self.rebuild_junction(assets, jid);
            }
        }
        n
    }

    /// openMapper's junction plate at a point: (its IDCode, centre, radius out to its arms'
    /// ends). Read from its file, so that one made a moment ago is found before its model is in.
    fn plate_under(&self, assets: &mut Assets, p: DVec2) -> Option<(i64, DVec3, f64)> {
        let (doc, content) = (self.doc.as_ref()?, self.content_dir.as_deref()?);
        for (k, t) in &doc.tiles {
            for o in t.tile.objects.iter().filter(|o| is_own_junction(&o.file)) {
                let d = (tile_origin(*k) + DVec2::new(o.pos[0], o.pos[1]) - p).length();
                if d > 80.0 {
                    continue;
                }
                let Some((abs, h)) = plate_helpers(content, assets, &o.file) else { continue };
                let r = h.iter().map(|h| DVec2::new(h[0] as f64, h[1] as f64).length()).fold(0.0, f64::max);
                if d < r {
                    return Some((o.id, doc.object_world(*k, o, abs), r));
                }
            }
        }
        None
    }

    /// The junction plates of openMapper's on the map.
    pub(super) fn own_plates(&self) -> std::collections::HashSet<i64> {
        self.doc.iter().flat_map(|d| d.tiles.values()).flat_map(|t| t.tile.objects.iter()).filter(|o| is_own_junction(&o.file)).map(|o| o.id).collect()
    }

    /// Why "Make a junction here" made none, for the person who asked.
    pub(crate) fn junctions_left_text(&self) -> String {
        match self.aj_left {
            Some(AjLeft::Bridge(m)) => tr("One road passes {} m above the other: bring them to one height for a junction", "Одна дорога проходит на {} м выше другой: для перекрёстка приведите их к одной высоте").replace("{}", &format!("{m:.1}")),
            Some(AjLeft::Sharp(deg)) => tr("The roads cross at only {}°: 30° or more is needed for a junction", "Дороги пересекаются под углом всего {}°: для перекрёстка нужно 30° или больше").replace("{}", &format!("{deg:.0}")),
            Some(AjLeft::Authors) => tr("The map already has a junction of its own here", "Здесь на карте уже есть свой перекрёсток").into(),
            None => tr("No roads meet or cross here", "Здесь дороги не встречаются и не пересекаются").into(),
        }
    }
}
