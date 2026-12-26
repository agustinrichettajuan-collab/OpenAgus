//! A rectangle marked on the map itself: dragged out with the left button, its corners taken
//! and moved afterwards. What is made with it (buildings, streets) stays inside.

use egui::{Color32, Stroke};
use glam::{DVec2, DVec3};

use crate::editor::Editor;
use crate::zone::plan::Zone;

/// How near a corner the pointer takes it (points).
const GRIP: f32 = 13.0;

#[derive(Default, Clone)]
pub struct Area {
    /// The next drag on the map draws the rectangle.
    pub drawing: bool,
    /// The corner that stays while the opposite one is dragged, and the way the sides run.
    pub drag: Option<(DVec2, DVec2)>,
    pub zone: Option<Zone>,
}

impl Area {
    /// Esc: the rectangle being drawn is let go. Whether there was one.
    pub fn cancel(&mut self) -> bool {
        let was = self.drawing || self.drag.is_some();
        if self.drag.take().is_some() {
            self.zone = None;
        }
        self.drawing = false;
        was
    }

    /// The left button went down on the map at `p`; `along`: the view's own right in plan;
    /// `near`: whether a map point is under the pointer. Whether the rectangle takes the drag.
    pub fn press(&mut self, p: Option<DVec3>, along: DVec2, near: impl Fn(DVec2) -> bool) -> bool {
        let Some(p) = p else { return self.drawing };
        if self.drawing {
            self.zone = Some(Zone::new(p.truncate(), p.truncate(), along));
            self.drag = Some((p.truncate(), along));
            return true;
        }
        let Some(z) = self.zone else { return false };
        let c = z.corners();
        let Some(i) = (0..4).find(|i| near(c[*i])) else { return false };
        self.drag = Some((c[(i + 2) % 4], z.along));
        true
    }

    /// The pointer moved to `p` on the map.
    pub fn moved(&mut self, p: Option<DVec3>) {
        if let (Some((from, along)), Some(p)) = (self.drag, p) {
            self.zone = Some(Zone::new(from, p.truncate(), along));
        }
    }

    /// The button came up. Whether the drag was the rectangle's.
    pub fn release(&mut self) -> bool {
        if self.drag.take().is_none() {
            return false;
        }
        // (a click without a drag draws nothing: the next one may)
        if self.zone.is_some_and(|z| z.size.x.abs().min(z.size.y.abs()) < 5.0) {
            self.zone = None;
            self.drawing = true;
        } else {
            self.drawing = false;
        }
        true
    }

    /// The rectangle over the view, lying on the ground, and over it whatever `more` draws
    /// with where a place on the map lies on the screen.
    pub fn paint(&self, ctx: &egui::Context, ed: &Editor, cam: &crate::camera::Camera, view: egui::Rect, more: impl FnOnce(&egui::Painter, &dyn Fn(DVec2) -> Option<egui::Pos2>)) {
        let (Some(doc), true) = (ed.doc.as_ref(), view.is_positive()) else { return };
        let painter = ctx.layer_painter(egui::LayerId::new(egui::Order::Background, egui::Id::new("building zone"))).with_clip_rect(view);
        let at = |p: DVec2| crate::selection::project(cam, p.extend(doc.ground(p) + 0.3), view.width(), view.height()).map(|(x, y)| view.min + egui::vec2(x, y));
        let colour = Color32::from_rgb(255, 170, 40);
        let c = self.zone.map(|z| z.corners());
        for i in 0..if c.is_some() { 4 } else { 0 } {
            let c = c.unwrap();
            let (a, b) = (c[i], c[(i + 1) % 4]);
            let n = (a.distance(b) / 10.0).ceil().clamp(1.0, 60.0) as usize;
            let line: Vec<_> = (0..=n).map(|k| at(a.lerp(b, k as f64 / n as f64))).collect();
            for w in line.windows(2) {
                if let [Some(p), Some(q)] = w {
                    painter.line_segment([*p, *q], Stroke::new(4.0, Color32::from_black_alpha(110)));
                    painter.line_segment([*p, *q], Stroke::new(2.0, colour));
                }
            }
        }
        more(&painter, &at);
        let (Some(z), Some(c)) = (self.zone, c) else { return };
        for p in c.iter().filter_map(|p| at(*p)) {
            painter.circle(p, 6.0, colour, Stroke::new(1.5, Color32::BLACK));
        }
        let s = z.size.abs();
        if let Some(p) = at(c.iter().copied().sum::<DVec2>() * 0.25).filter(|_| self.drag.is_some()) {
            let g = painter.layout_no_wrap(format!("{:.0} × {:.0} m", s.x, s.y), egui::FontId::proportional(14.0), Color32::BLACK);
            let r = egui::Rect::from_center_size(p, g.size() + egui::vec2(12.0, 6.0));
            painter.rect_filled(r, 3.0, colour);
            painter.galley(r.min + egui::vec2(6.0, 3.0), g, Color32::BLACK);
        }
    }

    pub fn near_corner(cam: &crate::camera::Camera, view: egui::Rect, mouse: (f32, f32), ground: impl Fn(DVec2) -> f64, p: DVec2) -> bool {
        crate::selection::project(cam, p.extend(ground(p) + 0.3), view.width(), view.height()).is_some_and(|(x, y)| (view.min + egui::vec2(x, y)).distance(egui::pos2(mouse.0, mouse.1)) < GRIP)
    }
}
