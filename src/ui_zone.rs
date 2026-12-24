//! Buildings for a zone (the bar's own button, Map menu): a rectangle dragged out on the map
//! itself, what open data has there looked up and shown before anything is made, and the
//! houses put down as one undo step. Only inside the rectangle, and never on what the map
//! has already.

use std::path::PathBuf;
use std::sync::atomic::Ordering;
use std::sync::mpsc::{channel, Receiver};
use std::sync::Arc;

use egui::{Color32, RichText, Stroke};
use glam::{DVec2, DVec3};

use crate::assets::Assets;
use crate::editor::Editor;
use crate::geo::Georef;
use crate::i18n::tr;
use crate::icons::{self, Icon};
use crate::install::Roots;
use crate::theme::pal;
use crate::zone::plan::{self, Found, Lot, Options, Progress, Zone};
use crate::zone::{self, site::Site};

/// How near a corner the pointer takes it (points).
const GRIP: f32 = 13.0;

enum Job {
    /// The map's own models read first, how many are left: then looked up, or put.
    Read(usize, Next),
    Look(Arc<Progress>, Receiver<Result<Found, String>>),
    Make(Arc<Progress>, Vec<Lot>, Receiver<Result<Vec<Option<String>>, String>>),
}

enum Next {
    Look,
    Put(Vec<Lot>, Vec<Option<String>>),
    LineUp,
}

#[derive(Default)]
pub struct ZoneUi {
    pub open: bool,
    /// The next drag on the map draws the rectangle.
    drawing: bool,
    /// The corner that stays while the opposite one is dragged, and the way the sides run.
    drag: Option<(DVec2, DVec2)>,
    zone: Option<Zone>,
    /// The map the rectangle is on.
    map: Option<PathBuf>,
    opt: Options,
    job: Option<Job>,
    found: Option<Found>,
    status: Option<(String, bool)>,
    /// Asked for: look the zone up; make what was found (the app has the assets).
    look: bool,
    make: bool,
    gates: bool,
    /// The buildings there already brought up to their streets.
    line_up: bool,
}

impl ZoneUi {
    /// The bar's button: the window, with the rectangle to draw when there is none.
    pub fn toggle(&mut self) {
        self.open = !self.open;
        self.drag = None;
        self.drawing = self.open && self.zone.is_none();
    }

    /// Esc: the rectangle being drawn is let go. Whether there was one.
    pub fn cancel(&mut self) -> bool {
        let was = self.open && (self.drawing || self.drag.is_some());
        if self.drag.take().is_some() {
            self.zone = None;
        }
        self.drawing = false;
        was
    }

    /// The left button went down on the map at `p`; `along`: the view's own right in plan;
    /// `near`: whether a map point is under the pointer. Whether the zone takes the drag.
    pub fn press(&mut self, p: Option<DVec3>, along: DVec2, near: impl Fn(DVec2) -> bool) -> bool {
        if !self.open || self.job.is_some() {
            return false;
        }
        let Some(p) = p else { return self.drawing };
        if self.drawing {
            self.found = None;
            self.status = None;
            self.zone = Some(Zone::new(p.truncate(), p.truncate(), along));
            self.drag = Some((p.truncate(), along));
            return true;
        }
        let Some(z) = self.zone else { return false };
        let c = z.corners();
        let Some(i) = (0..4).find(|i| near(c[*i])) else { return false };
        self.drag = Some((c[(i + 2) % 4], z.along));
        self.found = None;
        true
    }

    /// The pointer moved to `p` on the map.
    pub fn moved(&mut self, p: Option<DVec3>) {
        if let (Some((from, along)), Some(p)) = (self.drag, p) {
            self.zone = Some(Zone::new(from, p.truncate(), along));
        }
    }

    /// The button came up. Whether the drag was the zone's.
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

    /// The rectangle over the view, lying on the ground.
    pub fn paint(&self, ctx: &egui::Context, ed: &Editor, cam: &crate::camera::Camera, view: egui::Rect) {
        let (Some(z), Some(doc), true) = (self.zone.filter(|_| self.open), ed.doc.as_ref(), view.is_positive()) else { return };
        let painter = ctx.layer_painter(egui::LayerId::new(egui::Order::Background, egui::Id::new("building zone"))).with_clip_rect(view);
        let at = |p: DVec2| crate::selection::project(cam, p.extend(doc.ground(p) + 0.3), view.width(), view.height()).map(|(x, y)| view.min + egui::vec2(x, y));
        let c = z.corners();
        let colour = Color32::from_rgb(255, 170, 40);
        for i in 0..4 {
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
        // what was found, each outline
        if let Some(f) = &self.found {
            for l in f.lots.iter().take(3000) {
                for r in l.rings() {
                    let pts: Vec<_> = r.iter().filter_map(|p| at(*p)).collect();
                    if pts.len() == r.len() && pts.iter().any(|p| view.contains(*p)) {
                        painter.add(egui::Shape::closed_line(pts, Stroke::new(1.5, Color32::from_rgb(90, 200, 255))));
                    }
                }
            }
        }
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

    /// The window. `place`: where the map lies on the Earth. Whether the place's window is
    /// asked for.
    pub fn window(&mut self, ctx: &egui::Context, ed: &Editor, place: Option<Georef>) -> bool {
        let map = ed.doc.as_ref().map(|d| d.dir.clone());
        if map != self.map {
            self.stop();
            *self = ZoneUi { opt: self.opt.clone(), open: self.open, drawing: self.open, map, ..Default::default() };
        }
        if !self.open {
            return false;
        }
        let mut open = true;
        let mut place_window = false;
        egui::Window::new(icons::labelled(Icon::Building, tr("Buildings of a zone…", "Здания участка…").trim_end_matches('…'))).id(egui::Id::new("building zone window")).open(&mut open).default_width(360.0).resizable(true).show(ctx, |ui| {
            if place.is_none() {
                ui.label(tr("The map has no place on the Earth yet. Find it first in the real place window; then the buildings of that place can be put on it.", "У карты ещё нет места на Земле. Сначала найдите его в окне реального места, и тогда на карту можно будет поставить здания этого места."));
                if ui.button(icons::labelled(Icon::Satellite, tr("Real place: satellite, terrain, OSM…", "Реальное место: спутник, рельеф, OSM…"))).clicked() {
                    place_window = true;
                }
                return;
            }
            let busy = self.job.is_some();
            // 1. the rectangle
            ui.horizontal(|ui| {
                let text = tr("Mark a zone", "Выделить участок");
                if ui.add_enabled(!busy, egui::Button::new(icons::labelled(Icon::Polygon, text)).selected(self.drawing)).clicked() {
                    self.drawing = !self.drawing;
                }
                if let Some(z) = self.zone {
                    let s = z.size.abs();
                    ui.label(format!("{:.0} × {:.0} m", s.x, s.y));
                }
            });
            if self.drawing {
                ui.label(RichText::new(tr("Drag a rectangle on the map. Buildings appear only inside it; its corners can be moved afterwards.", "Протяните прямоугольник на карте. Здания появятся только внутри него; потом можно подвинуть его углы.")).color(pal().accent));
            }
            ui.separator();
            // 2. how they look
            let before = self.opt.clone();
            ui.add_enabled_ui(!busy, |ui| {
                let o = &mut self.opt;
                ui.add(egui::Slider::new(&mut o.shops, 0..=100).suffix(" %").text(tr("shops with a roller shutter", "магазинов с рольставнями")));
                ui.add(egui::Slider::new(&mut o.two_floors, 0..=100).suffix(" %").text(tr("two-storey houses, where the height is not known", "двухэтажных домов, где высота неизвестна")));
                crate::ui::check(ui, &mut o.heights, tr("Google's estimated heights", "Высоты по оценке Google")).on_hover_text(tr("Heights Google estimated from satellite pictures, good to a metre or two. The first time in a region some ten megabytes are downloaded.", "Высоты, которые Google оценил по спутниковым снимкам, с точностью до метра-двух. В первый раз в регионе скачивается около десяти мегабайт."));
                ui.horizontal(|ui| {
                    ui.label(tr("leave out smaller ones", "меньшие пропустить"));
                    ui.add(egui::DragValue::new(&mut o.smallest).range(5.0..=200.0).speed(0.5).max_decimals(0).suffix(" m²"));
                });
                ui.horizontal(|ui| {
                    crate::ui::check(ui, &mut o.to_street, tr("Up against the street", "Up against the street")).on_hover_text(tr("Each building is turned square to its street, its front put on the footway's line, and those side by side wall to wall. One behind another is only turned", "Each building is turned square to its street, its front put on the footway's line, and those side by side wall to wall. One behind another is only turned"));
                    ui.add_enabled_ui(o.to_street, |ui| {
                        ui.label(tr("up to", "up to"));
                        ui.add(egui::DragValue::new(&mut o.reach).range(2.0..=30.0).speed(0.2).max_decimals(0).suffix(" m")).on_hover_text(tr("One further than this from the street stays where it is, as a school or a factory in its grounds", "One further than this from the street stays where it is, as a school or a factory in its grounds"));
                    });
                });
                ui.horizontal(|ui| {
                    ui.label(tr("Variation ", "Вариант "));
                    ui.add(egui::DragValue::new(&mut o.seed));
                });
            });
            if self.opt != before {
                self.found = None;
            }
            ui.separator();
            // 3. look, then make
            match &self.job {
                Some(Job::Look(p, _)) => {
                    let step = p.step.load(Ordering::Relaxed).min(2) + 1;
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label(format!("{} {step}/3", tr("Downloading…", "Скачивание…")));
                    });
                }
                Some(Job::Read(left, _)) => {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label(format!("{} {left}", tr("Reading the installation's models", "Читаю модели установки")));
                    });
                }
                Some(Job::Make(p, lots, _)) => {
                    let n = p.done.load(Ordering::Relaxed);
                    ui.add(egui::ProgressBar::new(n as f32 / lots.len().max(1) as f32).text(format!("{n} / {}", lots.len())));
                }
                None => {}
            }
            if busy {
                if ui.button(tr("Cancel", "Отмена")).clicked() {
                    self.stop();
                }
                return;
            }
            let area = self.zone.map(|z| z.area()).unwrap_or(0.0);
            let too_big = area > plan::LARGEST;
            if ui.add_enabled(self.zone.is_some() && !too_big && self.found.is_none(), egui::Button::new(icons::labelled(Icon::Search, tr("Look for buildings", "Найти здания")))).clicked() {
                self.look = true;
            }
            if too_big {
                ui.colored_label(pal().error, tr("Too large: mark a zone of up to 1 km².", "Слишком большой: выделите участок до 1 км²."));
            }
            if let Some(f) = &self.found {
                egui::Grid::new("zone found").num_columns(2).show(ui, |ui| {
                    let mut row = |name: &str, n: usize, strong: bool| {
                        let t = RichText::new(name);
                        ui.label(if strong { t.strong() } else { t });
                        ui.label(RichText::new(n.to_string()).strong());
                        ui.end_row();
                    };
                    row(tr("To be put", "Будет поставлено"), f.lots.len(), true);
                    row(tr("Left out: something stands there already", "Пропущено: там уже что-то стоит"), f.taken, false);
                    row(tr("Left out: in a street", "Пропущено: на дороге"), f.road, false);
                    row(tr("Height measured", "Высота измерена"), f.known, false);
                    row(tr("Google's estimated heights", "Высоты по оценке Google"), f.estimated, false);
                    row(tr("Height guessed", "Высота по догадке"), f.guessed, false);
                });
                if let Some(e) = &f.no_heights {
                    ui.weak(format!("{} ({e})", tr("Google's heights could not be had: usual heights are used.", "Высоты Google получить не удалось: взяты обычные высоты.")));
                }
                if ui.add_enabled(!f.lots.is_empty(), egui::Button::new(RichText::new(tr("Make the buildings (one undo step)", "Построить здания (один шаг отмены)")).strong())).clicked() {
                    self.make = true;
                }
            }
            if ui.add_enabled(self.zone.is_some(), egui::Button::new(icons::labelled(Icon::Building, tr("Bring those already here up to the street", "Bring those already here up to the street")))).on_hover_text(tr("The buildings openMapper made that stand in the zone: none is added or taken away. Other objects are left alone. One undo step", "The buildings openMapper made that stand in the zone: none is added or taken away. Other objects are left alone. One undo step")).clicked() {
                self.line_up = true;
            }
            if ui.button(crate::icons::labelled(crate::icons::Icon::Road, tr("Garage entrances before the gates", "Въезды перед гаражными воротами"))).on_hover_text(tr("Before every garage gate of the buildings made here that has a kerb in front, all over the map. Where there is one already none is put", "Перед каждыми гаражными воротами построенных здесь зданий, перед которыми есть бордюр, по всей карте. Где уже есть, не ставится")).clicked() {
                self.gates = true;
            }
            if let Some((s, bad)) = &self.status {
                if *bad {
                    ui.colored_label(pal().error, s);
                } else {
                    ui.label(s);
                }
            }
            ui.separator();
            ui.label(RichText::new(zone::overture::CREDIT).small().color(pal().text_dim));
        });
        if !open {
            self.open = false;
            self.drawing = false;
            self.drag = None;
            self.stop();
        }
        place_window
    }

    fn stop(&mut self) {
        if let Some(Job::Look(p, _) | Job::Make(p, _, _)) = self.job.take() {
            p.stop.store(true, Ordering::Relaxed);
        }
    }

    /// Look the zone up, the map known.
    fn begin(&mut self, ctx: &egui::Context, g: Georef, z: Zone, site: Site) {
        let (tx, rx) = channel();
        let p = Arc::new(Progress::default());
        let (o, q, c) = (self.opt.clone(), p.clone(), ctx.clone());
        std::thread::spawn(move || {
            let _ = tx.send(plan::work(&g, z, site, &o, &q));
            c.request_repaint();
        });
        self.job = Some(Job::Look(p, rx));
    }

    /// Each frame: what was asked for is begun, what is done taken in.
    pub fn tick(&mut self, ctx: &egui::Context, ed: &mut Editor, assets: Option<&mut Assets>, roots: Option<&Roots>, place: Option<Georef>) {
        let (Some(assets), Some(roots)) = (assets, roots) else { return };
        let map = ed.doc.as_ref().and_then(|d| d.dir.file_name()).map(|f| f.to_string_lossy().to_string()).unwrap_or_else(|| "Shared".into());
        if std::mem::take(&mut self.gates) {
            let n = ed.driveways_at_gates(assets, roots, None);
            self.status = Some((format!("{} {n}", tr("Garage entrances put:", "Поставлено въездов:")), false));
        }
        if std::mem::take(&mut self.line_up) {
            self.status = None;
            self.found = None;
            self.job = Some(Job::Read(0, Next::LineUp));
        }
        if std::mem::take(&mut self.look) {
            self.status = None;
            self.job = Some(Job::Read(0, Next::Look));
        }
        if std::mem::take(&mut self.make) {
            if let Some(f) = self.found.take() {
                let (tx, rx) = channel();
                let p = Arc::new(Progress::default());
                let (r, m, q, c, lots) = (roots.clone(), map, p.clone(), ctx.clone(), f.lots.clone());
                std::thread::spawn(move || {
                    let _ = tx.send(zone::make_all(&r, &m, &lots, &q).map_err(|e| e.to_string()));
                    c.request_repaint();
                });
                self.job = Some(Job::Make(p, f.lots, rx));
            }
        }
        match &mut self.job {
            Some(Job::Look(_, rx)) => {
                if let Ok(r) = rx.try_recv() {
                    self.job = None;
                    match r {
                        Ok(f) if f.lots.is_empty() && f.taken + f.road == 0 => self.status = Some((tr("The data has no buildings there.", "В данных там нет зданий.").into(), false)),
                        Ok(f) => self.found = Some(f),
                        Err(e) => self.status = Some((format!("{} {e}", tr("The buildings could not be made:", "Здания не удалось построить:")), true)),
                    }
                }
            }
            Some(Job::Make(_, lots, rx)) => {
                if let Ok(r) = rx.try_recv() {
                    let lots = std::mem::take(lots);
                    self.job = None;
                    match r {
                        Ok(files) => self.job = Some(Job::Read(0, Next::Put(lots, files))),
                        Err(e) => self.status = Some((format!("{} {e}", tr("The buildings could not be made:", "Здания не удалось построить:")), true)),
                    }
                }
            }
            Some(Job::Read(left, next)) => {
                let line_up = matches!(next, Next::LineUp);
                let (Some(z), Some(doc)) = (self.zone, ed.doc.as_ref()) else {
                    self.job = None;
                    return;
                };
                let (lo, hi) = z.bounds();
                assets.poll();
                *left = Site::unread(doc, assets, lo, hi);
                if *left == 0 && line_up {
                    self.job = None;
                    let n = zone::to_streets(ed, assets, roots, &z, self.opt.reach);
                    let text = if n == 0 { tr("No building of the zone had to be moved", "No building of the zone had to be moved").to_string() } else { format!("{} {n}", tr("Buildings brought up to the street:", "Buildings brought up to the street:")) };
                    self.status = Some((text.clone(), false));
                    ed.toast(text);
                } else if *left == 0 {
                    let mut site = Site::read(doc, assets, lo, hi);
                    if let Some(Job::Read(_, next)) = self.job.take() {
                        match (next, place) {
                            (Next::Look, Some(g)) => self.begin(ctx, g, z, site),
                            (Next::Look, None) | (Next::LineUp, _) => {}
                            (Next::Put(lots, files), _) => {
                                let n = zone::put(ed, &mut site, &lots, &files);
                                let text = format!("{} {n}", tr("Buildings put:", "Зданий поставлено:"));
                                self.status = Some((text.clone(), false));
                                ed.toast(text);
                            }
                        }
                    }
                }
            }
            None => {}
        }
        if self.job.is_some() {
            ctx.request_repaint_after(std::time::Duration::from_millis(100));
        }
    }
}

#[cfg(test)]
impl ZoneUi {
    /// The window as it is once a zone was looked up, to look at.
    pub fn sample() -> ZoneUi {
        let found = Found { lots: vec![Lot { at: DVec2::ZERO, house: zone::look::House { rings: vec![vec![DVec2::ZERO, DVec2::X, DVec2::Y]], sides: vec![], kind: zone::look::Kind::House, floors: 1, height: 3.0, seed: 1 } }; 214], taken: 17, road: 3, small: 9, known: 12, estimated: 197, guessed: 5, no_heights: None };
        ZoneUi { open: true, zone: Some(Zone::new(DVec2::ZERO, DVec2::new(312.0, 188.0), DVec2::X)), found: Some(found), ..Default::default() }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(x: f64, y: f64) -> Option<DVec3> {
        Some(DVec3::new(x, y, 0.0))
    }

    #[test]
    fn a_drag_on_the_map_marks_the_zone_and_its_corners_change_it() {
        let mut z = ZoneUi::default();
        assert!(!z.press(p(0.0, 0.0), DVec2::X, |_| false), "closed: the map's own click");
        z.toggle();
        assert!(z.press(p(10.0, 10.0), DVec2::X, |_| false));
        z.moved(p(110.0, 60.0));
        assert!(z.release());
        assert_eq!(z.zone.unwrap().size, DVec2::new(100.0, 50.0));
        // drawn: a click elsewhere is the map's again, one on a corner drags that corner
        assert!(!z.press(p(50.0, 30.0), DVec2::X, |_| false));
        assert!(!z.release());
        assert!(z.press(p(110.0, 60.0), DVec2::X, |c| c.distance(DVec2::new(110.0, 60.0)) < 1.0));
        z.moved(p(60.0, 90.0));
        z.release();
        assert_eq!(z.zone.unwrap().size, DVec2::new(50.0, 80.0));
        assert_eq!(z.zone.unwrap().at, DVec2::new(10.0, 10.0));
    }

    /// The window, to look at (`LOOK_OUT=dir`).
    #[test]
    fn window_to_look_at() {
        let Ok(out) = std::env::var("LOOK_OUT") else { return };
        crate::i18n::set(crate::i18n::from_code("es"));
        let (mut z, ed) = (ZoneUi::sample(), Editor::default());
        crate::editor::look_tests::look_ui(&format!("{out}/zone.png"), 460, 620, |ctx| {
            z.window(ctx, &ed, Some(Georef::Local { at: DVec2::ZERO, lat: -34.6, lon: -58.6, rot: 0.0 }));
        });
    }

    #[test]
    fn a_mere_click_or_esc_marks_nothing() {
        let mut z = ZoneUi::default();
        z.toggle();
        z.press(p(0.0, 0.0), DVec2::X, |_| false);
        assert!(z.release() && z.zone.is_none() && z.drawing);
        z.press(p(0.0, 0.0), DVec2::X, |_| false);
        z.moved(p(50.0, 50.0));
        assert!(z.cancel() && z.zone.is_none());
        assert!(!z.cancel());
    }
}
