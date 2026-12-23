//! The handles of the selected junction in the map viewport. A gesture changes the document
//! only on release; until then the kerbs are shown as they would lie.
use super::*;
use crate::camera::Camera;
use crate::editor::nodes::{Grip, Node, Nodes};
use crate::selection;
use egui::{Color32, Pos2, Rect, Stroke};

/// What is dragged: a node of a junction drawn in the complex junction editor, or a road or a
/// corner of one of openMapper's own.
enum Held {
    Drawn(selection::Arm),
    Own(Box<Nodes>, usize, Grip),
}

pub(super) struct NodeDrag {
    key: TileKey,
    id: i64,
    held: Held,
    /// Where the thing dragged is.
    at: DVec3,
    press: Pos2,
}

const HOLD: Color32 = Color32::from_rgb(255, 184, 46);
const EDGE: Color32 = Color32::from_rgb(38, 224, 92);
const WRONG: Color32 = Color32::from_rgb(255, 72, 60);
const ROADS: [Color32; 8] = [
    Color32::from_rgb(214, 24, 52),
    Color32::from_rgb(28, 120, 200),
    Color32::from_rgb(168, 220, 40),
    Color32::from_rgb(150, 70, 210),
    Color32::from_rgb(20, 180, 170),
    Color32::from_rgb(240, 110, 30),
    Color32::from_rgb(235, 90, 170),
    Color32::from_rgb(120, 120, 130),
];

fn project(cam: &Camera, view: Rect, point: DVec3) -> Option<Pos2> {
    let (x, y) = cam.project(point, view.width(), view.height())?;
    Some(view.min + egui::vec2(x, y))
}

/// The point under the cursor at height `z`.
fn ground(cam: &Camera, view: Rect, p: Pos2, z: f64) -> Option<DVec2> {
    let (o, dir) = cam.ray(p.x - view.min.x, p.y - view.min.y, view.width(), view.height());
    let t = (z - o.z) / dir.z;
    (t.is_finite() && t > 0.).then_some((o + dir * t).truncate())
}

/// Ctrl (Command) and Shift, as they are held.
fn held(ctx: &egui::Context) -> (bool, bool) {
    ctx.input(|i| (i.modifiers.command || i.modifiers.ctrl, i.modifiers.shift))
}

fn free(ed: &Editor) -> bool {
    ed.tool == MapTool::Select && ed.grab.is_none() && !ed.rot_dragging() && !ed.pick_mode && ed.also.is_empty() && ed.vertex_snap.is_none() && ed.edge_snap.is_none()
}

/// How far out along the road its turning handle stands (m).
const TURN_AT: f64 = 9.;

fn turner(n: &Node) -> DVec3 {
    n.mouth.end + (crate::roads::dir(n.mouth.out) * TURN_AT).extend(0.)
}

impl ComplexJunctions {
    fn handles(&self, ed: &Editor, cam: &Camera, view: Rect) -> Vec<(selection::Arm, Pos2)> {
        if self.open || !free(ed) {
            return vec![];
        }
        ed.junction_nodes().into_iter().filter_map(|arm| Some((arm, project(cam, view, arm.pos)?))).collect()
    }

    pub fn paint_nodes(&self, ctx: &egui::Context, ed: &Editor, assets: Option<&mut Assets>, cam: &Camera, view: Rect, mouse: (f32, f32)) {
        if self.open || !free(ed) {
            return;
        }
        let painter = ctx.layer_painter(egui::LayerId::new(egui::Order::Middle, "junction nodes".into())).with_clip_rect(view);
        let cursor = egui::pos2(mouse.0, mouse.1);
        if let Some(assets) = assets {
            if let Some(nodes) = ed.road_nodes(assets) {
                return self.paint_own(&painter, ed, assets, &nodes, cam, view, cursor);
            }
        }
        for (i, (arm, mut pos)) in self.handles(ed, cam, view).into_iter().enumerate() {
            if let Some(d) = self.map_drag.as_ref().filter(|d| d.at == arm.pos) {
                let to = pos + (cursor - d.press);
                painter.line_segment([pos, to], (2., Color32::WHITE));
                pos = to;
            }
            let hover = cursor.distance(pos) < 11.;
            painter.circle(pos, if hover { 11. } else { 9. }, Color32::from_rgb(12, 102, 212), (1.5, Color32::WHITE));
            painter.text(pos, egui::Align2::CENTER_CENTER, (i + 1).to_string(), egui::FontId::proportional(13.), Color32::WHITE);
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn paint_own(&self, painter: &egui::Painter, ed: &Editor, assets: &mut Assets, nodes: &Nodes, cam: &Camera, view: Rect, cursor: Pos2) {
        let at = |p: DVec3| project(cam, view, p);
        let line = |pts: Vec<DVec3>, stroke: Stroke| {
            for w in pts.windows(2) {
                if let (Some(a), Some(b)) = (at(w[0]), at(w[1])) {
                    painter.line_segment([a, b], stroke);
                }
            }
        };
        let drag = self.map_drag.as_ref().filter(|d| ed.selected == Some(Sel::Object(d.key, d.id)) && d.press.distance(cursor) >= 3.);
        // (what is dragged, and where to)
        let moving = drag.and_then(|d| if let Held::Own(_, i, grip) = &d.held { d.to(cam, view, cursor, held(painter.ctx())).map(|to| (*i, *grip, to)) } else { None });
        let seen = moving.and_then(|(i, grip, to)| ed.node_preview(assets, nodes, i, grip, to));
        let edge = if seen.as_ref().is_some_and(|o| !o.good) { WRONG } else { EDGE };
        if let Some(o) = &seen {
            let z = nodes.list.iter().map(|n| n.mouth.end.z).sum::<f64>() / nodes.list.len().max(1) as f64;
            for k in &o.kerbs {
                line(k.iter().map(|p| p.extend(z)).collect(), Stroke::new(3., if o.good { Color32::WHITE } else { WRONG }));
            }
        }
        let near = moving.is_none().then(|| self.under(nodes, cam, view, cursor)).flatten();
        for (i, n) in nodes.list.iter().enumerate() {
            let mut by = DVec3::ZERO;
            let mut deg = 0.;
            let mut corners = [n.corner(true), n.corner(false)].map(|p| p.extend(n.mouth.end.z));
            match moving {
                Some((j, Grip::Road, to)) if i == j => {
                    by = (to - n.mouth.end.truncate()).extend(0.);
                    corners = corners.map(|p| p + by);
                }
                Some((j, Grip::Turn, to)) if i == j => {
                    deg = n.turn_to(to);
                    corners = corners.map(|p| selection::turn_point(p.truncate(), n.mouth.end.truncate(), deg).extend(p.z));
                }
                Some((j, Grip::Corner(right), to)) if i == j => corners[usize::from(!right)] = to.extend(n.mouth.end.z),
                _ => {}
            }
            // its last metres: the two edges and the mouth, closed behind
            let [r, l] = ed.node_edges(n, 14.).map(|e| e.into_iter().map(|p| selection::turn_point(p.truncate(), n.mouth.end.truncate(), deg).extend(p.z) + by).collect::<Vec<_>>());
            if let (Some(a), Some(b)) = (r.last(), l.last()) {
                line(vec![*a, *b], Stroke::new(2.5, edge));
            }
            line([corners[0]].into_iter().chain(r).collect(), Stroke::new(2.5, edge));
            line([corners[1]].into_iter().chain(l).collect(), Stroke::new(2.5, edge));
            line(corners.to_vec(), Stroke::new(2.5, edge));
            if n.corners {
                for (c, right) in corners.iter().zip([true, false]) {
                    let on = near == Some((i, Grip::Corner(right))) || moving.is_some_and(|m| (m.0, m.1) == (i, Grip::Corner(right)));
                    if let Some(p) = at(*c) {
                        painter.circle(p, if on { 8. } else { 5.5 }, HOLD, (1.5, if on { Color32::WHITE } else { Color32::from_black_alpha(160) }));
                    }
                }
            }
            let t = selection::turn_point(turner(n).truncate(), n.mouth.end.truncate(), deg).extend(n.mouth.end.z) + by;
            if let (Some(p), Some(q)) = (at(n.mouth.end + by), at(t)) {
                let on = near == Some((i, Grip::Turn)) || moving.is_some_and(|m| (m.0, m.1) == (i, Grip::Turn));
                painter.line_segment([p, q], (2., HOLD));
                painter.circle(q, if on { 9. } else { 7. }, Color32::from_black_alpha(190), (2.5, HOLD));
                if deg != 0. {
                    painter.text(q + egui::vec2(14., -14.), egui::Align2::LEFT_BOTTOM, format!("{deg:+.0}°"), egui::FontId::proportional(15.), Color32::WHITE);
                }
            }
            if let Some(p) = at(n.mouth.end + by) {
                let on = near == Some((i, Grip::Road)) || moving.is_some_and(|m| (m.0, m.1) == (i, Grip::Road));
                painter.circle_stroke(p, if on { 17. } else { 15. }, (if on { 6. } else { 4.5 }, HOLD));
                painter.circle_filled(p, 8., ROADS[i % ROADS.len()]);
            }
        }
        if let Some((_, grip)) = near {
            let text = match grip {
                Grip::Road => tr("Drag: moves the whole road, as it is. Ctrl: along it only, Shift: sideways only", "Потяните: двигает всю дорогу целиком. Ctrl: только вдоль, Shift: только вбок"),
                Grip::Turn => tr("Drag: turns the road's end. Shift: by 10°, Ctrl: by 1°", "Потяните: поворачивает конец дороги. Shift: по 10°, Ctrl: по 1°"),
                Grip::Corner(_) => tr("Drag: moves this corner by itself. Double click: puts it back", "Потяните: двигает только этот угол. Двойной клик: вернуть на место"),
            };
            let g = painter.layout_no_wrap(text.into(), egui::FontId::proportional(13.), Color32::WHITE);
            let r = Rect::from_min_size(cursor + egui::vec2(18., 16.), g.size() + egui::vec2(14., 8.));
            painter.rect_filled(r, 4., Color32::from_black_alpha(210));
            painter.galley(r.min + egui::vec2(7., 4.), g, Color32::WHITE);
        }
    }

    /// The handle under the cursor, a corner before the road it is of.
    fn under(&self, nodes: &Nodes, cam: &Camera, view: Rect, cursor: Pos2) -> Option<(usize, Grip)> {
        let far = |p: DVec3| project(cam, view, p).map(|p| p.distance(cursor));
        let corners = nodes.list.iter().enumerate().filter(|(_, n)| n.corners).flat_map(|(i, n)| [true, false].map(|r| (i, Grip::Corner(r), far(n.corner(r).extend(n.mouth.end.z)), 10.)));
        let roads = nodes.list.iter().enumerate().map(|(i, n)| (i, Grip::Road, far(n.mouth.end), 18.));
        let turns = nodes.list.iter().enumerate().map(|(i, n)| (i, Grip::Turn, far(turner(n)), 11.));
        let mut all: Vec<(usize, Grip, f32)> = corners.chain(roads).chain(turns).filter_map(|(i, g, d, most)| d.filter(|d| *d < most).map(|d| (i, g, d / most))).collect();
        all.sort_by(|a, b| a.2.total_cmp(&b.2));
        all.first().map(|x| (x.0, x.1))
    }

    pub fn begin_node(&mut self, ed: &Editor, assets: Option<&mut Assets>, cam: &Camera, view: Rect, mouse: (f32, f32)) -> bool {
        let Some(Sel::Object(key, id)) = ed.selected else { return false };
        if self.open || !free(ed) {
            return false;
        }
        let press = egui::pos2(mouse.0, mouse.1);
        if let Some(nodes) = assets.and_then(|a| ed.road_nodes(a)) {
            let Some((i, grip)) = self.under(&nodes, cam, view, press) else { return false };
            let n = &nodes.list[i];
            let at = match grip {
                Grip::Road => n.mouth.end,
                Grip::Turn => turner(n),
                Grip::Corner(right) => n.corner(right).extend(n.mouth.end.z),
            };
            self.map_drag = Some(NodeDrag { key, id, held: Held::Own(Box::new(nodes), i, grip), at, press });
            return true;
        }
        let Some((arm, _)) = self.handles(ed, cam, view).into_iter().filter(|(_, p)| p.distance(press) < 11.).min_by(|a, b| a.1.distance(press).total_cmp(&b.1.distance(press))) else {
            return false;
        };
        self.map_drag = Some(NodeDrag { key, id, held: Held::Drawn(arm), at: arm.pos, press });
        true
    }

    pub fn cancel_node(&mut self) -> bool {
        self.map_drag.take().is_some()
    }

    pub fn finish_node(&mut self, ed: &mut Editor, cam: &Camera, view: Rect, mouse: (f32, f32), roots: Option<&Roots>, assets: Option<&mut Assets>, keys: (bool, bool)) -> bool {
        let Some(d) = self.map_drag.take() else {
            return false;
        };
        let cursor = egui::pos2(mouse.0, mouse.1);
        if ed.selected != Some(Sel::Object(d.key, d.id)) || !view.contains(cursor) {
            return true;
        }
        let still = d.press.distance(cursor) < 3.;
        if let Held::Own(nodes, i, grip @ Grip::Corner(right)) = &d.held {
            if still {
                // (the second click in a row on a corner puts it back)
                let twice = self.corner_click.take().is_some_and(|(t, id, n, r)| t.elapsed().as_millis() < 450 && (id, n, r) == (d.id, *i, *right));
                if !twice {
                    self.corner_click = Some((std::time::Instant::now(), d.id, *i, *right));
                } else if let Some(assets) = assets {
                    let n = &nodes.list[*i];
                    if let Err(e) = ed.move_node(assets, nodes, *i, *grip, n.home(*right)) {
                        ed.error(e);
                    }
                }
                return true;
            }
        }
        if still {
            self.edit(d.key, d.id);
            ed.select(None);
            return true;
        }
        if let (Some(to), Some(assets)) = (d.to(cam, view, cursor, keys), assets) {
            let done = match (&d.held, roots) {
                (Held::Own(nodes, i, grip), _) => ed.move_node(assets, nodes, *i, *grip, to),
                (Held::Drawn(arm), Some(r)) => d.redraw(ed, r, arm, to - arm.pos.truncate()),
                _ => Ok(()),
            };
            if let Err(e) = done {
                ed.error(e)
            }
        }
        true
    }
}

impl NodeDrag {
    /// Where the cursor takes the thing dragged.
    fn to(&self, cam: &Camera, view: Rect, cursor: Pos2, (ctrl, shift): (bool, bool)) -> Option<DVec2> {
        let to = self.at.truncate() + ground(cam, view, cursor, self.at.z)? - ground(cam, view, self.press, self.at.z)?;
        let Held::Own(nodes, i, grip) = &self.held else { return Some(to) };
        let n = nodes.list.get(*i)?;
        let end = n.mouth.end.truncate();
        Some(match grip {
            Grip::Road if ctrl || shift => {
                let way = if ctrl { crate::roads::dir(n.mouth.out) } else { crate::roads::right(n.mouth.out) };
                end + way * (to - end).dot(way)
            }
            Grip::Turn => {
                let step = if shift { 10. } else if ctrl { 1. } else { 0.1 };
                end + crate::roads::dir(n.mouth.out + (n.turn_to(to) / step).round() * step) * TURN_AT
            }
            _ => to,
        })
    }

    /// A junction drawn in the complex junction editor, one of its roads shifted.
    fn redraw(&self, ed: &mut Editor, roots: &Roots, arm: &selection::Arm, delta: DVec2) -> Result<(), String> {
        let fail = tr("Cannot find all attached roads", "Не удалось найти все подключённые дороги");
        let doc = ed.doc.as_ref().ok_or(fail)?;
        let mut draft = Draft::open(doc, roots, self.key, self.id).ok_or(fail)?;
        let index = draft.ends().iter().position(|p| p.truncate().distance(arm.pos.truncate()) < 0.6).ok_or(fail)?;
        if draft.links.iter().any(Option::is_none) {
            return Err(fail.into());
        }
        let local = arm.pos.truncate() + delta - draft.centre;
        let arm = &mut draft.junction.arms[index];
        arm.shift = local.dot(arm.right_v());
        arm.length = Some(local.dot(arm.dir()).max(1.));
        let plan = draft.junction.plan();
        if let Some(e) = plan.problems.first() {
            return Err(e.clone());
        }
        ed.build_complex_junction(roots, &draft).map(|_| ())
    }
}
