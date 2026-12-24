//! The window of Map > GPS tracks to trace: files of tracks loaded, each line shown in the
//! view or not, and built into a road of the Roads tool's type (see `trace`).

use egui::RichText;
use glam::DVec2;

use crate::editor::Editor;
use crate::geo::Georef;
use crate::i18n::tr;
use crate::icons::{self, Icon};
use crate::library::Library;
use crate::route_check::Found;
use crate::trace::Trace;
use crate::theme::pal;

#[derive(Default)]
pub struct TraceWindow {
    pub open: bool,
    traces: Vec<Trace>,
    /// The same in world metres, and their length.
    worlds: Vec<(Vec<DVec2>, f64)>,
    /// In a long list, the one whose buttons are shown.
    unfolded: Option<usize>,
    /// Every bus line of Buenos Aires, to choose from.
    lines: crate::ui_bus_lines::BusLines,
    /// The map as boxes on the Earth, and the placement and map they are of.
    boxes: ((u64, usize, u64), Vec<[f64; 4]>),
    error: Option<String>,
    /// A line to build into a road (world points), taken by the app after the interface.
    pub build: Option<(Vec<Vec<DVec2>>, String)>,
    /// The first line to build into a road of this type once the map is placed.
    build_first: Option<String>,
    /// What the view was last given (the placement and which lines).
    shown_key: Option<(u64, Vec<bool>, usize)>,
    /// A bus line looked for on OpenStreetMap: its number, and the answer to come.
    number: String,
    asked: Option<std::sync::mpsc::Receiver<Result<Vec<(String, Found)>, String>>>,
    /// Lines that do not run through the map: their number, what there is of them further off.
    off: Vec<(String, Option<(Vec<Trace>, f64)>)>,
    /// The tracks looked over against the map's roads, by their place in the list.
    reports: Vec<Option<crate::route_check::Report>>,
}

impl TraceWindow {
    pub fn add_file(&mut self, path: &std::path::Path) {
        match crate::trace::load(path) {
            Ok(t) => {
                self.traces.extend(t);
                self.error = None;
            }
            Err(e) => self.error = Some(format!("{}: {e}", path.display())),
        }
    }

    /// The first line built into a road of `road` once the map is placed (checks without a
    /// person at the screen).
    pub fn build_first(&mut self, road: String) {
        self.build_first = Some(road);
    }

    /// Tracks added, but for those that are there already.
    fn add(&mut self, more: Vec<Trace>) {
        for t in more {
            if !self.traces.iter().any(|h| h.name == t.name && h.points == t.points) {
                self.traces.push(t);
            }
        }
    }

    /// The map as a few boxes on the Earth, found again when it or its placement changes.
    fn map_boxes(&mut self, ed: &Editor, georef: Option<Georef>) -> Vec<[f64; 4]> {
        let (Some(doc), Some(g)) = (ed.doc.as_ref(), georef) else { return Vec::new() };
        // (in whatever order they come)
        let sum = doc.tiles.keys().fold(0u64, |h, k| h.wrapping_add((((k.0 as u32 as u64) << 32) | k.1 as u32 as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15)));
        let key = (g.stamp(), doc.tiles.len(), sum);
        if self.boxes.0 != key {
            let tiles: Vec<_> = doc.tiles.keys().copied().collect();
            let size = crate::doc::tile_size();
            let on_earth = |b: &[i32; 4]| {
                let (lo, hi) = (crate::doc::tile_origin((b[0], b[1])), crate::doc::tile_origin((b[2], b[3])) + DVec2::splat(size));
                [lo, hi, DVec2::new(lo.x, hi.y), DVec2::new(hi.x, lo.y)].iter().map(|c| g.lat_lon(*c)).fold([f64::MAX, f64::MAX, f64::MIN, f64::MIN], |b, (la, lo)| [b[0].min(la), b[1].min(lo), b[2].max(la), b[3].max(lo)])
            };
            self.boxes = (key, crate::bus_lines::boxes(&tiles, 10).iter().map(on_earth).collect());
        }
        self.boxes.1.clone()
    }

    pub fn window(&mut self, ctx: &egui::Context, ed: &mut Editor, lib: &Library, georef: Option<Georef>, assets: Option<&mut crate::assets::Assets>) {
        let map = self.map_boxes(ed, georef);
        let more = self.lines.window(ctx, &map);
        self.add(more);
        self.reports.resize(self.traces.len(), None);
        // the lines shown go to the view in world metres (again only when they change)
        let key = (georef.map(|g| g.stamp()).unwrap_or(0), self.traces.iter().map(|t| t.shown).collect::<Vec<_>>(), self.traces.len());
        if self.shown_key.as_ref() != Some(&key) {
            self.worlds = self.traces.iter().map(|t| {
                let w: Vec<DVec2> = georef.map(|g| t.points.iter().map(|(la, lo)| g.world(*la, *lo)).collect()).unwrap_or_default();
                let len = w.windows(2).map(|w| (w[1] - w[0]).length()).sum();
                (w, len)
            }).collect();
            ed.trace_lines = crate::trace::once_each(self.traces.iter().zip(&self.reports).zip(&self.worlds).filter(|((t, r), _)| t.shown && r.is_none()).map(|(_, (w, _))| w.clone()).collect());
            ed.route_reports = self.traces.iter().zip(&self.reports).filter(|(t, _)| t.shown).filter_map(|(_, r)| r.clone()).collect();
            self.shown_key = Some(key);
        }
        if let (Some(g), Some(t), Some(road)) = (georef, self.traces.first(), self.build_first.clone()) {
            self.build = Some((vec![t.points.iter().map(|(la, lo)| g.world(*la, *lo)).collect()], road));
            self.build_first = None;
        }
        if !self.open {
            return;
        }
        let mut open = self.open;
        egui::Window::new(icons::labelled(Icon::Gps, tr("GPS tracks to trace", "GPS-треки для обводки"))).id(egui::Id::new("trace window")).open(&mut open).default_pos([360.0, 120.0]).default_width(340.0).resizable(true).show(ctx, |ui| {
            ui.label(RichText::new(tr("A route recorded on a phone or drawn elsewhere (GPX, KML, GeoJSON), shown in the view in magenta to draw roads along, or built into a road at once", "Маршрут, записанный телефоном или нарисованный в другой программе (GPX, KML, GeoJSON): показан в окне малиновым, чтобы рисовать дороги по нему, или сразу строится дорогой")).small().color(pal().text_dim));
            if georef.is_none() {
                ui.colored_label(pal().warn, tr("Place the map on the Earth first (Map > Real place)", "Сначала поместите карту на Землю (Карта > Реальное место)"));
            }
            if ui.button(icons::labelled(Icon::Open, tr("Load a file…", "Загрузить файл…"))).clicked() {
                if let Some(files) = rfd::FileDialog::new().add_filter("GPX, KML, GeoJSON", &["gpx", "kml", "geojson", "json"]).set_title(tr("GPS tracks to trace", "GPS-треки для обводки")).pick_files() {
                    for f in files {
                        self.add_file(&f);
                    }
                }
            }
            if ui.button(icons::labelled(Icon::Bus, tr("All the bus lines of Buenos Aires…", "All the bus lines of Buenos Aires…"))).on_hover_text(tr("The whole list, to look through by number, company or place, and which of them run through this map", "The whole list, to look through by number, company or place, and which of them run through this map")).clicked() {
                self.lines.show(ctx);
            }
            // a bus line's own routes, by its number
            if let Some(rx) = &self.asked {
                match rx.try_recv() {
                    Ok(Ok(found)) => {
                        self.error = None;
                        self.asked = None;
                        self.off.clear();
                        for (n, f) in found {
                            match f {
                                Found::Here(t) => self.add(t),
                                Found::Off(t, km) => self.off.push((n, Some((t, km)))),
                                Found::Nowhere => self.off.push((n, None)),
                            }
                        }
                    }
                    Ok(Err(e)) => {
                        self.error = Some(e);
                        self.asked = None;
                    }
                    Err(std::sync::mpsc::TryRecvError::Disconnected) => self.asked = None,
                    Err(_) => {
                        ui.ctx().request_repaint_after(std::time::Duration::from_millis(200));
                    }
                }
            }
            ui.horizontal(|ui| {
                ui.label(tr("Bus line", "Автобусная линия"));
                let typed = ui.add(egui::TextEdit::singleline(&mut self.number).desired_width(90.0)).on_hover_text(tr("One or several: 257, 580, 582", "One or several: 257, 580, 582"));
                let enter = typed.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                let place = georef.and_then(|g| crate::ui_osm::bbox(ed, &g));
                let lines = crate::route_check::numbers(&self.number);
                let ready = !lines.is_empty() && place.is_some() && self.asked.is_none();
                if (ui.add_enabled(ready, egui::Button::new(icons::labelled(Icon::Search, tr("Find its route", "Найти маршрут")))).on_hover_text(tr("Its routes on OpenStreetMap that run through this map, each way", "Её маршруты в OpenStreetMap, проходящие через эту карту, в обе стороны")).clicked() || enter && ready)
                    && let Some(b) = place
                {
                    let (tx, rx) = std::sync::mpsc::channel();
                    let ctx = ui.ctx().clone();
                    std::thread::spawn(move || {
                        let _ = tx.send(lines.into_iter().map(|n| crate::route_check::look_for(&n, b, |q| crate::geo::fetch::overpass(q)).map(|f| (n, f))).collect());
                        ctx.request_repaint();
                    });
                    self.asked = Some(rx);
                }
                if self.asked.is_some() {
                    ui.spinner();
                }
            });
            if let Some(e) = &self.error {
                ui.colored_label(pal().error, e);
            }
            let mut bring = None;
            for (i, (n, off)) in self.off.iter().enumerate() {
                match off {
                    None => { ui.colored_label(pal().warn, format!("{n}: {}", tr("OpenStreetMap has no route of that line, not through this map nor round it", "OpenStreetMap has no route of that line, not through this map nor round it"))); }
                    Some((t, km)) => {
                        ui.colored_label(pal().warn, format!("{n}: {} {km:.0} km", tr("does not run through this map. The nearest it comes to its middle:", "does not run through this map. The nearest it comes to its middle:")));
                        for t in t.iter().take(4) { ui.label(RichText::new(&t.name).small().color(pal().text_dim)); }
                        if ui.small_button(icons::labelled(Icon::Gps, tr("Bring its routes all the same", "Bring its routes all the same"))).clicked() { bring = Some(i) }
                    }
                }
            }
            if let Some((_, Some((t, _)))) = bring.map(|i| self.off.remove(i)) {
                self.add(t);
            }
            ui.separator();
            if self.traces.is_empty() {
                ui.label(RichText::new(tr("None loaded", "Ничего не загружено")).italics().color(pal().text_dim));
            }
            let road = ed.road_type.clone();
            let road_name = road.as_deref().map(|r| lib.find(r).map(|a| a.name.clone()).unwrap_or_else(|| r.to_string()));
            // (a long list: a row each, the buttons of one of them, and all of them at once)
            let many = self.traces.len() > 6;
            if many {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(format!("{} {}", tr("Tracks:", "Tracks:"), self.traces.len())).color(pal().text_dim));
                    for (name, on) in [(tr("Show all", "Show all"), true), (tr("Hide all", "Hide all"), false)] {
                        if ui.small_button(name).clicked() {
                            self.traces.iter_mut().for_each(|t| t.shown = on);
                        }
                    }
                    if ui.small_button(tr("Forget all", "Forget all")).clicked() {
                        self.traces.clear();
                        self.reports.clear();
                        self.worlds.clear();
                        self.unfolded = None;
                        self.shown_key = None;
                    }
                });
            }
            let mut unfold = None;
            let mut remove = None;
            let mut look = None;
            let mut compare: Option<(usize, Vec<DVec2>)> = None;
            let nothing = (Vec::new(), 0.0);
            egui::ScrollArea::vertical().id_salt("tracks").max_height(420.0).show(ui, |ui| for (i, t) in self.traces.iter_mut().enumerate() {
                // (those that came in this frame are measured in the next)
                let (world, len) = self.worlds.get(i).unwrap_or(&nothing);
                ui.horizontal(|ui| {
                    crate::ui::check(ui, &mut t.shown, "");
                    if many {
                        if ui.selectable_label(self.unfolded == Some(i), RichText::new(&t.name).strong()).clicked() {
                            unfold = Some(i);
                        }
                    } else {
                        ui.label(RichText::new(&t.name).strong());
                    }
                    ui.label(RichText::new(format!("{:.2} km", len / 1000.0)).small().color(pal().text_dim));
                    if !world.is_empty() && icons::small(ui, Icon::Focus, tr("Go there", "Перейти туда")).clicked() {
                        look = Some(world[world.len() / 2]);
                    }
                    if icons::small(ui, Icon::Delete, tr("Forget it", "Убрать")).clicked() {
                        remove = Some(i);
                    }
                });
                if !world.is_empty() && (!many || self.unfolded == Some(i)) {
                    let label = match &road_name {
                        Some(n) => format!("{} «{n}»", tr("Build a road along it:", "Построить дорогу по нему:")),
                        None => tr("Choose a road type in the Roads tool to build it", "Выберите тип дороги в инструменте «Дороги», чтобы построить").to_string(),
                    };
                    if ui.add_enabled(road.is_some(), egui::Button::new(icons::labelled(Icon::Road, &label)).small()).on_hover_text(tr("Built as if drawn: corners rounded into arcs, junctions where it meets roads, cut at the map's edge; one undo step", "Строится как нарисованная: углы скругляются дугами, перекрёстки там, где она встречает дороги, обрезается по краю карты; один шаг отмены")).clicked() {
                        if let Some(r) = &road {
                            self.build = Some((vec![world.clone()], r.clone()));
                        }
                    }
                    if ui.add(egui::Button::new(icons::labelled(Icon::Check, tr("Compare it with the map's roads", "Сравнить с дорогами карты"))).small()).on_hover_text(tr("Green: a bus can drive it. Red: no road. Orange: only a road the other way. A pink cross: the lanes do not join there", "Зелёный: автобус проедет. Красный: дороги нет. Оранжевый: дорога только в обратную сторону. Розовый крест: полосы там не соединены")).clicked() {
                        compare = Some((i, world.clone()));
                    }
                    if let Some(r) = self.reports.get(i).and_then(|r| r.as_ref()) {
                        report_rows(ui, r, &mut look);
                        let missing = r.missing();
                        if !missing.is_empty() && ui.add_enabled(road.is_some(), egui::Button::new(icons::labelled(Icon::Road, tr("Build the missing roads", "Построить недостающие дороги"))).small()).on_hover_text(match &road_name {
                            Some(n) => format!("{} «{n}»", tr("Of this type:", "Этого типа:")),
                            None => tr("Choose a road type in the Roads tool to build it", "Выберите тип дороги в инструменте «Дороги», чтобы построить").to_string(),
                        }).clicked() && let Some(r) = &road {
                            self.build = Some((missing, r.clone()));
                        }
                    }
                }
            });
            if let Some(i) = unfold {
                self.unfolded = (self.unfolded != Some(i)).then_some(i);
            }
            if let Some(i) = remove {
                self.unfolded = None;
                self.traces.remove(i);
                self.worlds.truncate(self.traces.len());
                if i < self.reports.len() {
                    self.reports.remove(i);
                }
                self.shown_key = None;
            }
            if let (Some((i, world)), Some(a), Some(doc)) = (compare, assets, ed.doc.as_ref()) {
                self.reports[i] = Some(crate::route_check::check(doc, a, &world));
                self.shown_key = None;
            }
            if let Some(p) = look {
                ed.look_request = Some(p);
            }
        });
        self.open = open;
    }
}

/// What came of looking a route over: how much of each, and each place to see to.
fn report_rows(ui: &mut egui::Ui, r: &crate::route_check::Report, look: &mut Option<DVec2>) {
    use crate::route_check::State;
    let km = |m: f64| if m >= 1000.0 { format!("{:.2} km", m / 1000.0) } else { format!("{m:.0} m") };
    ui.indent("route report", |ui| {
        for (s, name, color) in [(State::Fine, tr("With a road", "С дорогой"), pal().ok), (State::Missing, tr("No road", "Нет дороги"), pal().error), (State::OneWay, tr("Against a one-way road", "Против одностороннего движения"), pal().warn), (State::Outside, tr("Outside the map", "За пределами карты"), pal().text_dim)] {
            let l = r.length(s);
            if l > 1.0 {
                ui.colored_label(color, format!("{name}: {}", km(l)));
            }
        }
        if !r.cuts.is_empty() {
            ui.colored_label(pal().error, format!("{} {}", tr("Places where the lanes do not join:", "Мест, где полосы не соединены:"), r.cuts.len()));
        }
        // (one after another: a click goes there)
        let todo: Vec<(String, DVec2)> = r.parts.iter().filter(|p| matches!(p.state, State::Missing | State::OneWay)).map(|p| (format!("{} · {}", if p.state == State::Missing { tr("No road", "Нет дороги") } else { tr("Against a one-way road", "Против одностороннего движения") }, km(p.length())), p.line[p.line.len() / 2])).chain(r.cuts.iter().map(|c| (tr("The lanes do not join", "Полосы не соединены").to_string(), *c))).collect();
        if !todo.is_empty() {
            egui::CollapsingHeader::new(tr("Go to each", "Перейти к каждому")).id_salt("route places").default_open(todo.len() <= 6).show(ui, |ui| {
                egui::ScrollArea::vertical().max_height(180.0).show(ui, |ui| {
                    for (name, p) in todo {
                        if ui.link(name).clicked() {
                            *look = Some(p);
                        }
                    }
                });
            });
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn track(n: usize) -> Trace {
        Trace { name: format!("Línea {n}: Morón → Laferrere"), points: (0..40).map(|i| (-34.64 - i as f64 * 0.003, -58.62 + n as f64 * 0.001)).collect(), shown: true }
    }

    fn frame(ctx: &egui::Context, w: &mut TraceWindow, ed: &mut Editor) {
        let lib = Library::default();
        let g = Georef::Local { at: DVec2::ZERO, lat: -34.64, lon: -58.62, rot: 0.0 };
        w.window(ctx, ed, &lib, Some(g), None);
    }

    /// Tracks that come are drawn in the view, those there already do not come twice, and a
    /// long list still shows them all.
    #[test]
    fn a_long_list_of_tracks() {
        let ctx = egui::Context::default();
        ctx.set_fonts(icons::fonts());
        let mut w = TraceWindow { open: true, ..Default::default() };
        let mut ed = Editor::default();
        w.add((0..30).map(track).collect());
        w.add((0..30).map(track).collect());
        assert_eq!(w.traces.len(), 30);
        for _ in 0..3 {
            let _ = ctx.run_ui(Default::default(), |ui| frame(&ui.ctx().clone(), &mut w, &mut ed));
        }
        assert_eq!((ed.trace_lines.len(), w.worlds.len()), (30, 30));
        assert!((12_000.0..14_000.0).contains(&w.worlds[3].1), "{}", w.worlds[3].1);
        // the same way there and back is drawn once
        let mut back = track(3);
        back.points.reverse();
        w.add(vec![back]);
        let _ = ctx.run_ui(Default::default(), |ui| frame(&ui.ctx().clone(), &mut w, &mut ed));
        assert_eq!((w.traces.len(), ed.trace_lines.len()), (31, 30));
    }

    /// The two windows, to look at (`LOOK_OUT=dir`).
    #[test]
    fn windows_to_look_at() {
        let Ok(out) = std::env::var("LOOK_OUT") else { return };
        crate::i18n::set(crate::i18n::from_code("es"));
        let mut w = TraceWindow { open: true, ..Default::default() };
        w.lines = crate::ui_bus_lines::tests::example();
        w.add((0..9).map(track).collect());
        w.unfolded = Some(1);
        let mut ed = Editor::default();
        let mut first = true;
        crate::editor::look_tests::look_ui(&format!("{out}/bus_lines.png"), 1400, 720, |ctx| {
            if std::mem::take(&mut first) {
                w.lines.show(ctx);
            }
            frame(ctx, &mut w, &mut ed);
        });
    }
}
