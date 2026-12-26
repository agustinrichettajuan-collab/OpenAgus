//! Photos on a building's walls: the selected building's walls listed, a photo picked for
//! each or pasted from the screen, several one over the other, and each stretched and moved over a
//! drawing of the wall with the mouse or by numbers, corner by corner if need be. The building on the map follows a moment later; no other program is needed.

use std::collections::HashMap;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use egui::{Color32, Pos2, Rect, RichText, Sense, Stroke, Vec2};
use glam::{DMat4, DVec3};

use crate::doc::Sel;
use crate::editor::Editor;
use crate::facade::{self, Facade, Photo, Wall};
use crate::i18n::tr;
use crate::icons::{self, Icon};
use crate::install::Roots;
use crate::library::Library;
use crate::theme::pal;

const PICTURES: [&str; 6] = ["jpg", "jpeg", "png", "webp", "bmp", "tif"];
/// How long nothing must change before the building is made again.
const PAUSE: Duration = Duration::from_millis(350);

struct Shown {
    size: (u32, u32),
    tex: egui::TextureHandle,
}

/// The edge or corner of the photo dragged: which of its sides move.
#[derive(Clone, Copy, PartialEq, Debug)]
struct Grip {
    left: bool,
    right: bool,
    top: bool,
    low: bool,
}

impl Grip {
    const ALL: Grip = Grip { left: true, right: true, top: true, low: true };
}

/// What the hand does on the drawing.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
enum Mode {
    /// The photo moved whole, or by its sides.
    #[default]
    Whole,
    /// Each of its corners on its own.
    Corners,
    /// On the photo itself: four points round the part that is shown, which is pulled straight.
    Cut,
}

#[derive(Default)]
pub struct FacadeUi {
    pub open: bool,
    rel: String,
    sel: Option<Sel>,
    state: Option<Facade>,
    walls: Vec<Wall>,
    at: usize,
    /// Which of the wall's photos the hand is on (from the bottom one up).
    layer: usize,
    mode: Mode,
    /// What is on the clipboard is to go on the wall.
    paste: bool,
    /// The photos as drawn, by file, turns and mirror.
    shown: HashMap<(String, u8, bool), Option<Shown>>,
    changed: Option<Instant>,
    grip: Option<Grip>,
    #[cfg(test)]
    last_area: Option<Rect>,
    dropped: Option<PathBuf>,
    error: Option<String>,
}

impl FacadeUi {
    /// Open on the selected object. One that is not the editor's own, or that other objects
    /// share, becomes a copy of its own first (one undo step).
    pub fn open_for(&mut self, ed: &mut Editor, roots: &Roots, lib: &Library, sel: Sel) -> anyhow::Result<()> {
        let Sel::Object(k, id) = sel else { return Ok(()) };
        let file = ed.doc.as_ref().and_then(|d| crate::selection::any_object(d, k, id)).map(|o| o.file.clone()).unwrap_or_default();
        let own = crate::editable::is_editable(roots, &file) && crate::meshops::users(ed, &file) <= 1;
        let rel = if own { file } else { crate::meshops::make_single(ed, roots, lib, sel)? };
        let state = Facade::open(roots, &rel)?;
        let walls = facade::walls(&state.before.model);
        anyhow::ensure!(!walls.is_empty(), "{}", tr("This object has no walls to put photos on", "У этого объекта нет стен для фотографий"));
        *self = FacadeUi { open: true, rel, sel: Some(sel), state: Some(state), walls, ..Default::default() };
        // (a wall that has a photo already is the one to go on with)
        self.at = self.walls.iter().position(|w| self.state.as_ref().is_some_and(|s| s.photos.contains_key(&facade::key(w)))).unwrap_or(0);
        Ok(())
    }

    pub fn drop_file(&mut self, p: PathBuf) {
        self.dropped = Some(p);
    }

    /// What is on the clipboard goes on the wall shown.
    pub fn paste(&mut self) {
        self.paste = true;
    }

    /// The wall that looks at the camera the most is the one to go on with.
    pub fn face(&mut self, ed: &Editor, cam: &crate::camera::Camera) {
        let (Some(Sel::Object(k, id)), Some(doc)) = (self.sel, ed.doc.as_ref()) else { return };
        let Some(o) = crate::selection::any_object(doc, k, id) else { return };
        let m = crate::editable::placement(doc.object_world(k, o, self.state.as_ref().is_some_and(|s| s.before.abs_height)), o.rot);
        let eye = cam.eye();
        let look = |w: &Wall| {
            let to = (eye - m.transform_point3(w.middle().as_dvec3())).normalize_or_zero();
            m.transform_vector3(w.out.as_dvec3()).dot(to) * (w.size.x as f64).min(12.0).sqrt()
        };
        if let Some(i) = (0..self.walls.len()).max_by(|a, b| look(&self.walls[*a]).total_cmp(&look(&self.walls[*b]))) {
            self.go(i);
        }
    }

    fn go(&mut self, wall: usize) {
        self.at = wall;
        self.grip = None;
        self.layer = self.layers().len().saturating_sub(1);
    }

    /// The photos of the wall shown, from the bottom one up.
    fn layers(&self) -> &[Photo] {
        self.walls.get(self.at).and_then(|w| self.state.as_ref()?.photos.get(&facade::key(w))).map_or(&[], |v| v.as_slice())
    }

    fn layers_mut(&mut self) -> Option<&mut Vec<Photo>> {
        let k = facade::key(self.walls.get(self.at)?);
        self.state.as_mut()?.photos.get_mut(&k)
    }

    fn photo(&mut self) -> Option<&mut Photo> {
        let n = self.layer;
        let v = self.layers_mut()?;
        let last = v.len().checked_sub(1)?;
        v.get_mut(n.min(last))
    }

    fn put(&mut self, roots: &Roots, path: &std::path::Path, instead: bool) {
        match facade::take_in(roots, &self.rel, path) {
            Ok(got) => self.put_on(got, instead),
            Err(e) => self.error = Some(format!("{} {e}", tr("The photo could not be read:", "Фотографию не удалось прочитать:"))),
        }
    }

    /// A photo taken in put on the wall: over the whole of it, or on top of those that are there;
    /// `instead`: where the one chosen lies, in its place.
    fn put_on(&mut self, (file, img): (String, image::RgbaImage), instead: bool) {
        let Some(w) = self.walls.get(self.at).cloned() else { return };
        let back = facade::edge_colour(&img);
        if let Some(p) = self.photo().filter(|_| instead) {
            (p.file, p.cut) = (file, facade::whole());
            if self.layer == 0 && let Some(p) = self.photo() { p.back = back }
        } else if let Some(s) = self.state.as_mut() {
            let v = s.photos.entry(facade::key(&w)).or_default();
            let mut p = Photo::new(file, back);
            if v.is_empty() { p.fill(&w) } else { p.lay(&w, img.dimensions()) }
            v.push(p);
            self.layer = v.len() - 1;
            self.mode = Mode::Whole;
        }
        self.error = None;
        self.changed = Some(Instant::now());
    }

    /// The picture on the clipboard put on the wall shown.
    fn put_copied(&mut self, roots: &Roots) {
        match copied() {
            Some(Copied::Picture(img)) => match facade::take_picture(roots, &self.rel, image::DynamicImage::ImageRgba8(img)) {
                Ok(got) => self.put_on(got, false),
                Err(e) => self.error = Some(e.to_string()),
            },
            Some(Copied::File(p)) => self.put(roots, &p, false),
            None => self.error = Some(tr("There is no picture copied. Take a screenshot (Print Screen, or Windows + Shift + S) and paste it here", "There is no picture copied. Take a screenshot (Print Screen, or Windows + Shift + S) and paste it here").into()),
        }
    }

    /// The photo as it is drawn on the wall, read when first asked for.
    fn texture(&mut self, ctx: &egui::Context, roots: &Roots, p: &Photo) -> Option<(egui::TextureId, (u32, u32))> {
        let dir = facade::photo_dir(roots, &self.rel);
        let s = self.shown.entry((p.file.clone(), p.turns % 4, p.mirror)).or_insert_with(|| {
            let img = image::open(dir.join(&p.file)).ok()?.to_rgba8();
            let full = img.dimensions();
            let img = facade::oriented(&img, p.turns, p.mirror);
            let px = egui::ColorImage::from_rgba_unmultiplied([img.width() as usize, img.height() as usize], img.as_raw());
            Some(Shown { size: full, tex: ctx.load_texture(format!("facade {} {} {}", p.file, p.turns, p.mirror), px, egui::TextureOptions::LINEAR) })
        });
        s.as_ref().map(|s| (s.tex.id(), s.size))
    }

    /// The window. The building's file, when it was made again and must be read anew.
    pub fn window(&mut self, ctx: &egui::Context, ed: &Editor, roots: Option<&Roots>) -> Option<String> {
        let roots = roots.filter(|_| self.open)?;
        // (deleted, undone or changed for another one: nothing left to dress)
        let there = matches!(self.sel, Some(Sel::Object(k, id)) if ed.doc.as_ref().and_then(|d| crate::selection::any_object(d, k, id)).is_some_and(|o| o.file.eq_ignore_ascii_case(&self.rel)));
        if !there {
            self.open = false;
            return None;
        }
        if let Some(p) = self.dropped.take() {
            self.put(roots, &p, false);
        }
        if std::mem::take(&mut self.paste) {
            self.put_copied(roots);
        }
        let mut open = true;
        let title = icons::labelled(Icon::Image, tr("Photos on its walls…", "Фото на стенах…").trim_end_matches('…'));
        egui::Window::new(title).id(egui::Id::new("facade window")).open(&mut open).default_size([680.0, 520.0]).resizable(true).show(ctx, |ui| self.contents(ui, roots));
        self.open = open;
        // the building made again once the hand is still
        let still = self.grip.is_none() && !ctx.input(|i| i.pointer.any_down());
        if let Some(t) = self.changed {
            if (still && t.elapsed() >= PAUSE) || !open {
                self.changed = None;
                if let Some(s) = &self.state {
                    match s.apply(roots, &self.rel, &self.walls) {
                        Ok(()) => return Some(self.rel.clone()),
                        Err(e) => self.error = Some(e.to_string()),
                    }
                }
            } else {
                ctx.request_repaint_after(Duration::from_millis(60));
            }
        }
        None
    }

    fn contents(&mut self, ui: &mut egui::Ui, roots: &Roots) {
        ui.label(tr("Choose a wall (it is marked in orange on the map), then its photo.", "Выберите стену (на карте она отмечена оранжевым), затем её фото."));
        ui.horizontal_wrapped(|ui| {
            for i in 0..self.walls.len() {
                let w = &self.walls[i];
                let has = self.state.as_ref().is_some_and(|s| s.photos.get(&facade::key(w)).is_some_and(|v| !v.is_empty()));
                let text = format!("{}{} {} · {:.1} × {:.1} m", if has { "● " } else { "" }, tr("Wall", "Стена"), i + 1, w.size.x, w.size.y);
                if ui.selectable_label(self.at == i, text).clicked() {
                    self.go(i);
                }
            }
        });
        ui.separator();
        let Some(wall) = self.walls.get(self.at).cloned() else { return };
        let before = self.layers().to_vec();
        ui.horizontal_wrapped(|ui| {
            let pick = || rfd::FileDialog::new().add_filter(tr("Pictures", "Картинки"), &PICTURES).pick_file();
            let text = if before.is_empty() { tr("Choose a photo…", "Выбрать фото…") } else { tr("Add another photo…", "Add another photo…") };
            if ui.button(icons::labelled(Icon::Image, text)).on_hover_text(tr("Or drop it onto the window. A photo taken straight from the front fits best.", "Или перетащите её в окно. Лучше всего подходит фото, снятое прямо спереди.")).clicked() && let Some(p) = pick() {
                self.put(roots, &p, false);
            }
            if ui.button(icons::labelled(Icon::Paste, tr("Paste a screenshot", "Paste a screenshot"))).on_hover_text(tr("What you copied with Print Screen, or with Windows + Shift + S. Ctrl + V does the same", "What you copied with Print Screen, or with Windows + Shift + S. Ctrl + V does the same")).clicked() {
                self.put_copied(roots);
            }
            if !before.is_empty() {
                if ui.button(tr("Change this one…", "Change this one…")).on_hover_text(tr("Another photo in its place", "Another photo in its place")).clicked() && let Some(p) = pick() {
                    self.put(roots, &p, true);
                }
                if self.walls.len() > 1 && ui.button(tr("On the walls without one too", "И на стены без фото")).clicked() {
                    self.spread();
                }
            }
        });
        self.stack(ui);
        if let Some(e) = &self.error {
            ui.colored_label(pal().error, e);
        }
        let photo = self.photo().cloned();
        let pic = photo.as_ref().and_then(|p| self.texture(ui.ctx(), roots, p));
        let bottom = self.layer == 0;
        if let (Some(p), Some((_, size))) = (self.photo(), pic) {
            numbers(ui, p, &wall, size, bottom);
        }
        if photo.is_some() {
            self.modes(ui);
        } else {
            self.mode = Mode::Whole;
        }
        if self.mode == Mode::Cut && let Some((t, size)) = pic {
            self.cutting(ui, t, size);
        } else {
            let all: Vec<Option<egui::TextureId>> = self.layers().to_vec().iter().map(|p| self.texture(ui.ctx(), roots, p).map(|t| t.0)).collect();
            self.canvas(ui, &wall, &all);
        }
        if self.layers() != before.as_slice() {
            self.changed = Some(Instant::now());
        }
    }

    /// The wall's photos, the top one first: chosen, moved up and down, taken off.
    fn stack(&mut self, ui: &mut egui::Ui) {
        let n = self.layers().len();
        self.layer = self.layer.min(n.saturating_sub(1));
        let mut act: Option<(usize, i32)> = None;
        for i in (0..n).rev() {
            ui.horizontal(|ui| {
                let name = if i == 0 { format!("{} {} · {}", tr("Photo", "Photo"), i + 1, tr("at the bottom", "at the bottom")) } else { format!("{} {}", tr("Photo", "Photo"), i + 1) };
                if ui.selectable_label(self.layer == i, icons::labelled(Icon::Image, &name)).clicked() { act = Some((i, 0)) }
                if n > 1 {
                    if ui.add_enabled(i + 1 < n, egui::Button::new(Icon::Up.text(14.0)).small()).on_hover_text(tr("Over the next one", "Over the next one")).clicked() { act = Some((i, 1)) }
                    if ui.add_enabled(i > 0, egui::Button::new(Icon::Down.text(14.0)).small()).on_hover_text(tr("Under the one below", "Under the one below")).clicked() { act = Some((i, -1)) }
                }
                if ui.add(egui::Button::new(Icon::Delete.text(14.0)).small()).on_hover_text(tr("Take it off", "Убрать")).clicked() { act = Some((i, 9)) }
            });
        }
        let Some((i, what)) = act else { return };
        if what == 0 {
            self.layer = i;
            return;
        }
        let Some(v) = self.layers_mut() else { return };
        if what == 9 {
            // (the wall keeps its colour when the bottom one goes)
            let back = v[0].back;
            v.remove(i);
            if let Some(p) = v.first_mut() { p.back = back }
            self.layer = i.min(self.layers().len().saturating_sub(1));
            if self.layers().is_empty() && let (Some(w), Some(s)) = (self.walls.get(self.at), self.state.as_mut()) { s.photos.remove(&facade::key(w)); }
        } else {
            let j = (i as i32 + what) as usize;
            let back = v[0].back;
            v.swap(i, j);
            v[0].back = back;
            self.layer = j;
        }
        self.grip = None;
        self.changed = Some(Instant::now());
    }

    fn modes(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_wrapped(|ui| {
            for (m, name, tip) in [
                (Mode::Whole, tr("Move and stretch", "Move and stretch"), tr("The whole photo, or by its sides", "The whole photo, or by its sides")),
                (Mode::Corners, tr("Point by point", "Point by point"), tr("Each corner of the photo on its own, wherever it is to go", "Each corner of the photo on its own, wherever it is to go")),
                (Mode::Cut, tr("Cut out and straighten", "Cut out and straighten"), tr("Put the four points on the corners of the front in the photo: only that is shown, straight even if the photo was taken from one side", "Put the four points on the corners of the front in the photo: only that is shown, straight even if the photo was taken from one side")),
            ] {
                if ui.selectable_label(self.mode == m, name).on_hover_text(tip).clicked() {
                    self.mode = m;
                    self.grip = None;
                }
            }
            let mode = self.mode;
            if let Some(p) = self.photo() {
                if mode == Mode::Corners && p.is_pulled() && ui.button(tr("Corners as they were", "Corners as they were")).clicked() { p.pull = Default::default() }
                if mode == Mode::Cut && p.is_cut() && ui.button(tr("The whole photo", "The whole photo")).clicked() { p.cut = facade::whole() }
            }
        });
    }

    /// Four corners on the drawing, each taken by the hand on its own: which one, and where it
    /// is taken to.
    fn take_corner(&mut self, ui: &egui::Ui, resp: &egui::Response, on: &[Pos2; 4]) -> Option<(usize, Pos2)> {
        let near = |m: Pos2| (0..4).map(|i| (i, on[i].distance(m))).min_by(|a, b| a.1.total_cmp(&b.1)).filter(|n| n.1 < 26.0).map(|n| n.0);
        let hot = resp.hover_pos().and_then(near);
        let id = resp.id.with("corner");
        let mut got = None;
        if resp.dragged_by(egui::PointerButton::Primary) {
            let start = ui.input(|i| i.pointer.press_origin());
            let taken: Option<(usize, egui::Vec2)> = ui.data(|m| m.get_temp(id)).or_else(|| start.and_then(|m| near(m).map(|i| (i, on[i] - m))));
            if let (Some((i, off)), Some(m)) = (taken, resp.interact_pointer_pos()) {
                ui.data_mut(|d| d.insert_temp(id, (i, off)));
                got = Some((i, m + off));
            }
            self.grip = Some(Grip::ALL);
        } else {
            ui.data_mut(|m| m.remove::<(usize, egui::Vec2)>(id));
            self.grip = None;
        }
        if hot.is_some() || got.is_some() { ui.ctx().set_cursor_icon(egui::CursorIcon::Crosshair) }
        got
    }

    /// The photo itself, the part that is shown marked by its four points.
    fn cutting(&mut self, ui: &mut egui::Ui, pic: egui::TextureId, size: (u32, u32)) {
        let room = ui.available_size().max(Vec2::new(300.0, 220.0));
        let (area, resp) = ui.allocate_exact_size(room, Sense::click_and_drag());
        let painter = ui.painter_at(area);
        painter.rect_filled(area, 3.0, pal().field);
        let Some(p) = self.photo().cloned() else { return };
        let (w, h) = if p.turns % 2 == 1 { (size.1, size.0) } else { size };
        let scale = ((area.width() - 50.0) / w as f32).min((area.height() - 56.0) / h as f32).max(0.01);
        let frame = Rect::from_center_size(area.center() - Vec2::new(0.0, 8.0), Vec2::new(w as f32, h as f32) * scale);
        painter.image(pic, frame, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), Color32::from_gray(120));
        let at = |c: [f32; 2]| frame.min + Vec2::new(c[0] * frame.width(), c[1] * frame.height());
        let on = p.cut.map(at);
        if let Some((i, m)) = self.take_corner(ui, &resp, &on) && let Some(p) = self.photo() {
            let mut q = p.cut;
            q[i] = [((m.x - frame.min.x) / frame.width()).clamp(0.0, 1.0), ((m.y - frame.min.y) / frame.height()).clamp(0.0, 1.0)];
            if facade::sound(&q.map(|c| glam::Vec2::from(c) * 100.0)) { p.cut = q }
        }
        let cut = self.photo().map(|p| p.cut).unwrap_or(facade::whole());
        let on = cut.map(at);
        // (as bright as it is where it is shown)
        let mut mesh = egui::Mesh::with_texture(pic);
        for (c, o) in cut.iter().zip(on) { mesh.vertices.push(egui::epaint::Vertex { pos: o, uv: Pos2::new(c[0], c[1]), color: Color32::WHITE }) }
        mesh.indices = vec![0, 1, 2, 0, 2, 3];
        painter.add(mesh);
        points(&painter, &on);
        painter.text(area.left_bottom() + Vec2::new(8.0, -6.0), egui::Align2::LEFT_BOTTOM, tr("Drag the four points onto the corners of the front", "Drag the four points onto the corners of the front"), egui::FontId::proportional(11.5), pal().text_dim);
    }

    /// This wall's photos on every wall that has none, stretched as much as they are here.
    fn spread(&mut self) {
        let Some(from) = self.walls.get(self.at).map(|w| w.size) else { return };
        let photos = self.layers().to_vec();
        let Some(s) = self.state.as_mut().filter(|_| !photos.is_empty()) else { return };
        for w in &self.walls {
            let k = w.size / from;
            let v = s.photos.entry(facade::key(w)).or_default();
            if v.is_empty() {
                *v = photos.iter().map(|p| Photo { x: p.x * k.x, w: p.w * k.x, z: p.z * k.y, h: p.h * k.y, pull: p.pull.map(|c| [c[0] * k.x, c[1] * k.y]), ..p.clone() }).collect();
            }
        }
        self.changed = Some(Instant::now());
    }

    /// The wall as one looks at it, the photo over it: dragged to move it, by its edges and
    /// corners to stretch it, the wheel to make it larger or smaller.
    fn canvas(&mut self, ui: &mut egui::Ui, wall: &Wall, pics: &[Option<egui::TextureId>]) {
        let room = ui.available_size().max(Vec2::new(300.0, 220.0));
        let (area, resp) = ui.allocate_exact_size(room, Sense::click_and_drag());
        #[cfg(test)]
        {
            self.last_area = Some(area);
        }
        let painter = ui.painter_at(area);
        painter.rect_filled(area, 3.0, pal().field);
        let scale = ((area.width() - 90.0) / wall.size.x).min((area.height() - 70.0) / wall.size.y).max(1.0);
        let corner = Pos2::new(area.center().x - wall.size.x * scale * 0.5, area.center().y + wall.size.y * scale * 0.5);
        let at = |x: f32, z: f32| corner + Vec2::new(x * scale, -z * scale);
        let frame = Rect::from_two_pos(at(0.0, 0.0), at(wall.size.x, wall.size.y));
        if self.photo().is_none() {
            painter.rect_filled(frame, 0.0, pal().hover);
            outline(&painter, wall, &at);
            painter.text(frame.center(), egui::Align2::CENTER_CENTER, tr("No photo on this wall yet: choose one, or paste a screenshot with Ctrl + V", "No photo on this wall yet: choose one, or paste a screenshot with Ctrl + V"), egui::FontId::proportional(14.0), pal().text_dim);
            return;
        }
        // (a click on another photo takes that one)
        if resp.clicked() && self.mode == Mode::Whole && let Some(m) = resp.interact_pointer_pos() {
            let q = Vec2::new((m.x - corner.x) / scale, (corner.y - m.y) / scale);
            let over = |p: &Photo| q.x >= p.x && q.x <= p.x + p.w && q.y >= p.z && q.y <= p.z + p.h;
            if let Some(i) = self.layers().iter().rposition(over) { self.layer = i }
        }
        let mode = self.mode;
        let mut grip = None;
        let mut hot = None;
        if mode == Mode::Corners {
            let on = self.photo().map(|p| p.corners().map(|c| at(c.x, c.y))).unwrap_or_default();
            if let Some((i, m)) = self.take_corner(ui, &resp, &on) && let Some(p) = self.photo() {
                let was = p.pull;
                let base = Photo { pull: Default::default(), ..p.clone() }.corners()[i];
                p.pull[i] = [(m.x - corner.x) / scale - base.x, (corner.y - m.y) / scale - base.y];
                if !facade::sound(&p.corners().map(|c| glam::Vec2::new(c.x, -c.y) * 10.0)) { p.pull = was }
            }
            grip = self.grip;
        } else if let Some(p) = self.photo() {
            let r = Rect::from_two_pos(at(p.x, p.z), at(p.x + p.w, p.z + p.h));
            hot = resp.hover_pos().map(|m| grip_at(r, m));
            let down = ui.input(|i| i.pointer.press_origin()).filter(|m| area.contains(*m));
            if resp.dragged_by(egui::PointerButton::Primary) {
                let d = resp.drag_delta() / scale;
                let g = down.map(|m| grip_at(r, m)).unwrap_or(Grip::ALL);
                // (what was taken stays taken while the photo moves under the hand)
                let g = ui.data_mut(|m| *m.get_temp_mut_or_insert_with(resp.id, || GripMemo(g))).0;
                stretch(p, g, d.x, -d.y, ui.input(|i| i.modifiers.shift));
                grip = Some(g);
            } else {
                ui.data_mut(|m| m.remove::<GripMemo>(resp.id));
            }
        }
        let wheel = if resp.hovered() { ui.input(|i| i.smooth_scroll_delta.y) } else { 0.0 };
        if let (true, Some(m), Some(p)) = (wheel.abs() > 0.1, resp.hover_pos(), self.photo()) {
            let k = (wheel * 0.002).exp().clamp(0.8, 1.25);
            let (mx, mz) = ((m.x - corner.x) / scale, (corner.y - m.y) / scale);
            (p.x, p.z) = (mx + (p.x - mx) * k, mz + (p.z - mz) * k);
            (p.w, p.h) = ((p.w * k).clamp(0.1, 500.0), (p.h * k).clamp(0.1, 500.0));
            p.pull = p.pull.map(|c| c.map(|v| v * k));
        }
        // the wall: its colour, the photos within it one over the other, faintly what of the one
        // in hand is cut off
        let layers = self.layers().to_vec();
        let Some(p) = layers.get(self.layer).cloned() else { return };
        let screen = |p: &Photo, by: Vec2| p.corners().map(|c| at(c.x, c.y) + by);
        if let Some(Some(t)) = pics.get(self.layer) {
            laid(&painter, *t, &screen(&p, Vec2::ZERO), &p.cut, Color32::from_white_alpha(60));
        }
        let back = layers[0].back;
        painter.rect_filled(frame, 0.0, Color32::from_rgb(back[0], back[1], back[2]));
        let inside = painter.with_clip_rect(frame.intersect(area));
        for (p, t) in layers.iter().zip(pics) {
            let Some(t) = t else { continue };
            if p.repeat && !p.is_pulled() {
                let r = Rect::from_two_pos(at(p.x, p.z), at(p.x + p.w, p.z + p.h));
                let first = |a: f32, step: f32, from: f32| ((from - a) / step).floor().max(-200.0) as i32;
                let (i0, j0) = (first(r.min.x, r.width().max(1.0), frame.min.x), first(r.min.y, r.height().max(1.0), frame.min.y));
                for i in i0..i0 + 200 {
                    let x = i as f32 * r.width();
                    if r.min.x + x > frame.max.x {
                        break;
                    }
                    for j in j0..j0 + 200 {
                        let y = j as f32 * r.height();
                        if r.min.y + y > frame.max.y {
                            break;
                        }
                        laid(&inside, *t, &screen(p, Vec2::new(x, y)), &p.cut, Color32::WHITE);
                    }
                }
            } else {
                laid(&inside, *t, &screen(p, Vec2::ZERO), &p.cut, Color32::WHITE);
            }
        }
        painter.rect_stroke(frame, 0.0, Stroke::new(1.0, Color32::from_black_alpha(120)), egui::StrokeKind::Outside);
        if mode == Mode::Corners {
            points(&painter, &screen(&p, Vec2::ZERO));
        } else {
            let r = Rect::from_two_pos(at(p.x, p.z), at(p.x + p.w, p.z + p.h));
            if p.is_pulled() { painter.add(egui::Shape::closed_line(screen(&p, Vec2::ZERO).to_vec(), Stroke::new(1.0, pal().accent))); }
            painter.rect_stroke(r, 0.0, Stroke::new(1.5, pal().accent), egui::StrokeKind::Middle);
            for (x, y) in [(0.0, 0.0), (0.5, 0.0), (1.0, 0.0), (0.0, 0.5), (1.0, 0.5), (0.0, 1.0), (0.5, 1.0), (1.0, 1.0)] {
                let c = r.min + Vec2::new(r.width() * x, r.height() * y);
                painter.rect(Rect::from_center_size(c, Vec2::splat(9.0)), 1.0, Color32::WHITE, Stroke::new(1.5, pal().accent), egui::StrokeKind::Middle);
            }
        }
        self.grip = grip;
        if let Some(g) = grip.or(hot).filter(|_| mode == Mode::Whole) {
            ui.ctx().set_cursor_icon(match (g.left || g.right, g.top || g.low) {
                _ if g == Grip::ALL => egui::CursorIcon::Move,
                (true, false) => egui::CursorIcon::ResizeHorizontal,
                (false, true) => egui::CursorIcon::ResizeVertical,
                _ if (g.left && g.top) || (g.right && g.low) => egui::CursorIcon::ResizeNwSe,
                _ => egui::CursorIcon::ResizeNeSw,
            });
        }
        let help = if mode == Mode::Corners { tr("Drag each point to where that corner of the photo goes · wheel: size", "Drag each point to where that corner of the photo goes · wheel: size") } else { tr("Drag: move · edges and corners: stretch (Shift keeps the proportions) · wheel: size", "Тянуть: двигать · края и углы: растягивать (Shift сохраняет пропорции) · колесо: размер") };
        painter.text(area.left_bottom() + Vec2::new(8.0, -6.0), egui::Align2::LEFT_BOTTOM, help, egui::FontId::proportional(11.5), pal().text_dim);
    }

    /// The wall chosen, marked on the building in the view.
    pub fn paint(&self, ctx: &egui::Context, ed: &Editor, cam: &crate::camera::Camera, view: Rect) {
        let (true, Some(Sel::Object(k, id)), Some(w), Some(doc)) = (self.open && view.is_positive(), self.sel, self.walls.get(self.at), ed.doc.as_ref()) else { return };
        let Some(o) = crate::selection::any_object(doc, k, id) else { return };
        let abs = self.state.as_ref().is_some_and(|s| s.before.abs_height);
        let m: DMat4 = crate::editable::placement(doc.object_world(k, o, abs), o.rot);
        let painter = ctx.layer_painter(egui::LayerId::new(egui::Order::Background, egui::Id::new("facade wall"))).with_clip_rect(view);
        let c = [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)].map(|(x, z)| (w.origin + w.right * w.size.x * x + glam::Vec3::Z * w.size.y * z + w.out * 0.05).as_dvec3());
        let on: Vec<Pos2> = c.iter().filter_map(|p: &DVec3| crate::selection::project(cam, m.transform_point3(*p), view.width(), view.height())).map(|(x, y)| view.min + Vec2::new(x, y)).collect();
        if on.len() == 4 {
            painter.add(egui::Shape::closed_line(on.clone(), Stroke::new(5.0, Color32::from_black_alpha(120))));
            painter.add(egui::Shape::closed_line(on, Stroke::new(2.5, Color32::from_rgb(255, 150, 30))));
        }
    }
}

/// A picture that was copied: from the screen, or as a file.
enum Copied {
    Picture(image::RgbaImage),
    File(PathBuf),
}

fn copied() -> Option<Copied> {
    let mut c = arboard::Clipboard::new().ok()?;
    if let Ok(i) = c.get_image() {
        let mut img = image::RgbaImage::from_raw(i.width as u32, i.height as u32, i.bytes.into_owned())?;
        // (some programs leave the opacity out: all clear)
        if img.pixels().all(|p| p.0[3] == 0) { img.pixels_mut().for_each(|p| p.0[3] = 255) }
        return Some(Copied::Picture(img));
    }
    let is_picture = |p: &PathBuf| p.extension().is_some_and(|e| PICTURES.contains(&e.to_string_lossy().to_lowercase().as_str()));
    if let Some(p) = c.get().file_list().ok().and_then(|v| v.into_iter().find(is_picture)) { return Some(Copied::File(p)) }
    // (a file's path copied as text)
    c.get_text().ok().map(|t| PathBuf::from(t.trim().trim_matches('"'))).filter(|p| is_picture(p) && p.is_file()).map(Copied::File)
}

/// Whether there is a picture to paste.
pub fn picture_copied() -> bool {
    copied().is_some()
}

/// A picture's part between four points on it (0..1) drawn on four corners, both ways as if seen
/// in depth.
fn laid(painter: &egui::Painter, t: egui::TextureId, on: &[Pos2; 4], cut: &[[f32; 2]; 4], tint: Color32) {
    const N: usize = 14;
    let (a, b) = (facade::onto(&on.map(|p| glam::Vec2::new(p.x, p.y))), facade::onto(&cut.map(glam::Vec2::from)));
    let mut m = egui::Mesh::with_texture(t);
    for j in 0..=N {
        for i in 0..=N {
            let q = glam::Vec2::new(i as f32, j as f32) / N as f32;
            let (p, uv) = (facade::through(&a, q), facade::through(&b, q));
            m.vertices.push(egui::epaint::Vertex { pos: Pos2::new(p.x, p.y), uv: Pos2::new(uv.x, uv.y), color: tint });
        }
    }
    let at = |i: usize, j: usize| (j * (N + 1) + i) as u32;
    for j in 0..N {
        for i in 0..N {
            m.indices.extend([at(i, j), at(i + 1, j), at(i + 1, j + 1), at(i, j), at(i + 1, j + 1), at(i, j + 1)]);
        }
    }
    painter.add(m);
}

/// Four corners to take, joined.
fn points(painter: &egui::Painter, on: &[Pos2; 4]) {
    painter.add(egui::Shape::closed_line(on.to_vec(), Stroke::new(1.5, pal().accent)));
    for c in on {
        painter.circle(*c, 7.0, Color32::WHITE, Stroke::new(2.5, pal().accent));
        painter.circle_filled(*c, 2.0, pal().accent);
    }
}

#[derive(Clone, Copy)]
struct GripMemo(Grip);

fn outline(painter: &egui::Painter, wall: &Wall, at: &impl Fn(f32, f32) -> Pos2) {
    for f in &wall.outline {
        painter.add(egui::Shape::closed_line(f.iter().map(|q| at(q.x, q.y)).collect(), Stroke::new(1.0, Color32::from_black_alpha(90))));
    }
}

/// What of the photo's rectangle the pointer is on: an edge, a corner, or all of it.
fn grip_at(r: Rect, m: Pos2) -> Grip {
    const NEAR: f32 = 9.0;
    if !r.expand(NEAR).contains(m) {
        return Grip::ALL;
    }
    let on = |a: f32, b: f32| (a - b).abs() <= NEAR;
    let g = Grip { left: on(m.x, r.min.x), right: on(m.x, r.max.x) && !on(m.x, r.min.x), top: on(m.y, r.min.y), low: on(m.y, r.max.y) && !on(m.y, r.min.y) };
    if g.left || g.right || g.top || g.low { g } else { Grip::ALL }
}

/// The photo's sides taken moved by (dx, dz) metres; `keep` its proportions at a corner.
fn stretch(p: &mut Photo, g: Grip, dx: f32, dz: f32, keep: bool) {
    const LEAST: f32 = 0.1;
    if g == Grip::ALL {
        p.x += dx;
        p.z += dz;
        return;
    }
    let was = p.clone();
    if g.left {
        let d = dx.min(p.w - LEAST);
        p.x += d;
        p.w -= d;
    }
    if g.right {
        p.w = (p.w + dx).max(LEAST);
    }
    if g.low {
        let d = dz.min(p.h - LEAST);
        p.z += d;
        p.h -= d;
    }
    if g.top {
        p.h = (p.h + dz).max(LEAST);
    }
    if keep && (g.left || g.right) && (g.top || g.low) {
        // (the height follows the width; the opposite corner stays)
        let h = was.h * p.w / was.w;
        p.z = if g.low { was.z + was.h - h } else { was.z };
        p.h = h;
    }
}

/// The photo's place in numbers, and its buttons.
fn numbers(ui: &mut egui::Ui, p: &mut Photo, wall: &Wall, size: (u32, u32), bottom: bool) {
    ui.horizontal_wrapped(|ui| {
        let num = |ui: &mut egui::Ui, name: &str, v: &mut f32, lo: f32| {
            ui.label(name);
            ui.add(egui::DragValue::new(v).speed(0.02).range(lo..=500.0).max_decimals(2).suffix(" m"));
        };
        num(ui, tr("Width", "Ширина"), &mut p.w, 0.1);
        num(ui, tr("Height", "Высота"), &mut p.h, 0.1);
        num(ui, tr("From the left", "От левого края"), &mut p.x, -500.0);
        num(ui, tr("Up from the ground", "Вверх от земли"), &mut p.z, -500.0);
    });
    ui.horizontal_wrapped(|ui| {
        if ui.button(tr("Fill the wall", "На всю стену")).clicked() {
            p.fill(wall);
        }
        if ui.button(tr("Keep its proportions", "Сохранить пропорции")).clicked() {
            p.fit(wall, size);
        }
        if ui.button(icons::labelled(Icon::Rotate, tr("Turn", "Повернуть"))).clicked() {
            p.turns = (p.turns + 1) % 4;
        }
        if ui.button(tr("Mirror", "Отразить")).clicked() {
            p.mirror = !p.mirror;
        }
        crate::ui::check(ui, &mut p.repeat, tr("Repeat", "Повторять"));
        if !p.repeat && bottom {
            ui.horizontal(|ui| {
                ui.label(RichText::new(tr("Rest of the wall:", "Остальная стена:")).color(pal().text_dim));
                ui.color_edit_button_srgb(&mut p.back);
            });
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn photo() -> Photo {
        Photo { x: 1.0, z: 1.0, w: 4.0, h: 2.0, ..Photo::new(String::new(), [0; 3]) }
    }

    fn grip(left: bool, right: bool, top: bool, low: bool) -> Grip {
        Grip { left, right, top, low }
    }

    #[test]
    fn a_photo_is_moved_whole_and_stretched_by_its_sides() {
        let mut p = photo();
        stretch(&mut p, Grip::ALL, 0.5, -0.25, false);
        assert_eq!((p.x, p.z, p.w, p.h), (1.5, 0.75, 4.0, 2.0));
        let mut p = photo();
        stretch(&mut p, grip(true, false, false, false), -1.0, 5.0, false);
        assert_eq!((p.x, p.z, p.w, p.h), (0.0, 1.0, 5.0, 2.0), "its right side stays");
        let mut p = photo();
        stretch(&mut p, grip(false, false, true, false), 3.0, 1.0, false);
        assert_eq!((p.x, p.z, p.w, p.h), (1.0, 1.0, 4.0, 3.0));
        let mut p = photo();
        stretch(&mut p, grip(false, true, false, true), 4.0, 0.0, true);
        assert_eq!((p.x, p.z, p.w, p.h), (1.0, -1.0, 8.0, 4.0), "in proportion, its top left stays");
        let mut p = photo();
        stretch(&mut p, grip(true, false, false, false), 99.0, 0.0, false);
        assert!(p.w >= 0.099 && (p.x + p.w - 5.0).abs() < 1e-4, "never turned inside out");
    }

    #[test]
    fn the_pointer_takes_corners_edges_or_all() {
        let r = Rect::from_min_max(Pos2::new(100.0, 100.0), Pos2::new(300.0, 200.0));
        assert_eq!(grip_at(r, Pos2::new(102.0, 97.0)), grip(true, false, true, false));
        assert_eq!(grip_at(r, Pos2::new(200.0, 203.0)), grip(false, false, false, true));
        assert_eq!(grip_at(r, Pos2::new(200.0, 150.0)), Grip::ALL);
        assert_eq!(grip_at(r, Pos2::new(10.0, 100.0)), Grip::ALL, "beside it");
    }

    /// The window with a wall that has a photo and one that has none draws and takes a drag.
    #[test]
    fn the_window_moves_a_photo_with_the_mouse() {
        use glam::DVec2;
        let dir = std::env::temp_dir().join(format!("openmapper-ui-facade-{}", std::process::id()));
        let roots = Roots { omsi: dir.join("omsi"), content: dir.join("content") };
        let rel = "Sceneryobjects\\openMapper\\Buildings\\Mapa\\Bcasa.sco";
        let h = crate::zone::look::House { rings: vec![vec![DVec2::ZERO, DVec2::new(8.0, 0.0), DVec2::new(8.0, 12.0), DVec2::new(0.0, 12.0)]], sides: vec![crate::zone::look::Side::Front; 4], kind: crate::zone::look::Kind::House, floors: 1, height: 3.4, seed: 5 };
        let src = crate::editable::Source { model: openmapper_mesh::Model { parts: vec![openmapper_mesh::Part::new("B", h.build())], materials: vec![Default::default()] }, ..Default::default() };
        crate::editable::save(&roots, rel, &src).unwrap();
        let state = Facade::open(&roots, rel).unwrap();
        let mut f = FacadeUi { open: true, rel: rel.into(), walls: facade::walls(&state.before.model), state: Some(state), ..Default::default() };
        let pic = dir.join("f.png");
        image::RgbaImage::from_pixel(60, 40, image::Rgba([200, 30, 30, 255])).save(&pic).unwrap();
        let ctx = egui::Context::default();
        ctx.set_fonts(icons::fonts());
        let screen = Rect::from_min_size(Pos2::ZERO, Vec2::new(900.0, 700.0));
        let mut frame = |f: &mut FacadeUi, events: Vec<egui::Event>| {
            let input = egui::RawInput { screen_rect: Some(screen), events, ..Default::default() };
            let _ = ctx.run_ui(input, |ui| {
                egui::CentralPanel::default().show_inside(ui, |ui| f.contents(ui, &roots));
            });
        };
        frame(&mut f, vec![]);
        f.put(&roots, &pic, false);
        assert!(f.error.is_none());
        frame(&mut f, vec![]);
        let was = f.photo().cloned().unwrap();
        assert_eq!((was.x, was.z, was.w, was.h), (0.0, 0.0, f.walls[0].size.x, f.walls[0].size.y), "over the whole wall at first");
        let press = |p: Pos2, pressed: bool| egui::Event::PointerButton { pos: p, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
        let mid = Pos2::new(450.0, 440.0);
        frame(&mut f, vec![egui::Event::PointerMoved(mid)]);
        frame(&mut f, vec![press(mid, true)]);
        for i in 1..=5 {
            frame(&mut f, vec![egui::Event::PointerMoved(mid + Vec2::new(8.0, -6.0) * i as f32)]);
        }
        frame(&mut f, vec![press(mid + Vec2::new(40.0, -30.0), false)]);
        let now = f.photo().cloned().unwrap();
        assert!(now.x > 0.1 && now.z > 0.05 && (now.w, now.h) == (was.w, was.h), "{now:?}");
        assert!(f.changed.is_some());
        // a second one goes on top, smaller; a corner of it is taken on its own
        f.put(&roots, &pic, false);
        assert_eq!((f.layers().len(), f.layer), (2, 1));
        f.mode = Mode::Corners;
        frame(&mut f, vec![]);
        let area = f.last_area.unwrap();
        let on = f.photo().unwrap().corners()[1];
        let size = f.walls[0].size;
        let scale = ((area.width() - 90.0) / size.x).min((area.height() - 70.0) / size.y).max(1.0);
        let at = Pos2::new(area.center().x + (on.x - size.x * 0.5) * scale, area.center().y + (size.y * 0.5 - on.y) * scale);
        frame(&mut f, vec![egui::Event::PointerMoved(at)]);
        frame(&mut f, vec![press(at, true)]);
        for i in 1..=5 {
            frame(&mut f, vec![egui::Event::PointerMoved(at + Vec2::new(4.0, -5.0) * i as f32)]);
        }
        frame(&mut f, vec![press(at + Vec2::new(20.0, -25.0), false)]);
        let p = f.photo().cloned().unwrap();
        assert!(p.pull[1][0] > 0.02 && p.pull[1][1] > 0.02 && p.pull[0] == [0.0; 2] && p.pull[3] == [0.0; 2], "{p:?}");
        f.spread();
        assert_eq!(f.state.as_ref().unwrap().photos.len(), f.walls.len());
        f.state.as_ref().unwrap().apply(&roots, rel, &f.walls).unwrap();
        assert_eq!(crate::editable::load(&roots, rel).unwrap().model.materials.len(), 1 + f.walls.len());
        let _ = std::fs::remove_dir_all(dir);
    }

    /// `UI_OUT=dir` and `UI_PHOTO=file`: both windows drawn there, to look at.
    #[test]
    fn the_windows_to_look_at() {
        use crate::zone::look::{House, Kind, Side};
        use glam::DVec2;
        let (Ok(out), Ok(photo)) = (std::env::var("UI_OUT"), std::env::var("UI_PHOTO")) else { return };
        crate::i18n::set(crate::i18n::from_code("es"));
        let dir = std::env::temp_dir().join(format!("openmapper-ui-look-{}", std::process::id()));
        let roots = Roots { omsi: dir.join("omsi"), content: dir.join("content") };
        let rel = "Sceneryobjects\\openMapper\\Buildings\\Mapa\\Bcasa.sco";
        let h = House { rings: vec![vec![DVec2::ZERO, DVec2::new(8.66, 0.0), DVec2::new(8.66, 14.0), DVec2::new(0.0, 14.0)]], sides: vec![Side::Front; 4], kind: Kind::House, floors: 2, height: 6.0, seed: 5 };
        let src = crate::editable::Source { model: openmapper_mesh::Model { parts: vec![openmapper_mesh::Part::new("B", h.build())], materials: vec![Default::default()] }, ..Default::default() };
        crate::editable::save(&roots, rel, &src).unwrap();
        let state = Facade::open(&roots, rel).unwrap();
        let mut f = FacadeUi { open: true, rel: rel.into(), walls: facade::walls(&state.before.model), state: Some(state), ..Default::default() };
        f.at = f.walls.iter().position(|w| w.size.x < 10.0).unwrap();
        f.put(&roots, std::path::Path::new(&photo), false);
        f.photo().unwrap().cut = [[0.12, 0.10], [0.9, 0.04], [0.92, 0.95], [0.1, 0.9]];
        let mut z = crate::ui_zone::ZoneUi::sample();
        let ctx = egui::Context::default();
        ctx.set_fonts(icons::fonts());
        crate::ui::style(&ctx);
        let mut shot = crate::ui_shot::Shot::default();
        for step in 0..4 {
            match step {
                // another one over it, its corners put where a sign would hang
                1 => {
                    let sign = std::env::var("UI_SIGN").unwrap_or(photo.clone());
                    f.put(&roots, std::path::Path::new(&sign), false);
                    let p = f.photo().unwrap();
                    (p.x, p.z, p.w, p.h) = (1.2, 2.4, 5.2, 0.9);
                }
                2 => {
                    f.mode = Mode::Corners;
                    f.photo().unwrap().pull = [[0.0, 0.25], [0.1, -0.12], [0.1, 0.1], [0.0, -0.15]];
                }
                3 => {
                    f.layer = 0;
                    f.mode = Mode::Cut;
                }
                _ => {}
            }
            for i in 0..4 {
                let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(if step == 0 { 1180.0 } else { 760.0 }, 700.0))), time: Some((step * 4 + i) as f64), ..Default::default() };
                let o = ctx.run_ui(input, |ui| {
                    let ctx = ui.ctx().clone();
                    egui::Window::new("Fotos en sus paredes").default_pos([10.0, 10.0]).default_size([680.0, 620.0]).show(&ctx, |ui| f.contents(ui, &roots));
                    if step == 0 { z.window(&ctx, &Editor::default(), Some(crate::geo::Georef::World { ts: 300.0 })); }
                });
                if let Some(img) = shot.frame(&ctx, o, (i == 3).then_some((if step == 0 { 1180 } else { 760 }, 700))) {
                    img.save(format!("{out}/ventanas{step}.png")).unwrap();
                }
            }
        }
        f.state.as_ref().unwrap().apply(&roots, rel, &f.walls).unwrap();
        let _ = std::fs::remove_dir_all(dir);
    }
}
