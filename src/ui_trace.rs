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

    pub fn window(&mut self, ctx: &egui::Context, ed: &mut Editor, lib: &Library, georef: Option<Georef>, assets: Option<&mut crate::assets::Assets>) {
        self.reports.resize(self.traces.len(), None);
        // the lines shown go to the view in world metres (again only when they change)
        let key = (georef.map(|g| g.stamp()).unwrap_or(0), self.traces.iter().map(|t| t.shown).collect::<Vec<_>>(), self.traces.len());
        if self.shown_key.as_ref() != Some(&key) {
            ed.trace_lines = match georef {
                Some(g) => self.traces.iter().zip(&self.reports).filter(|(t, r)| t.shown && r.is_none()).map(|(t, _)| t.points.iter().map(|(la, lo)| g.world(*la, *lo)).collect()).collect(),
                None => Vec::new(),
            };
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
            // a bus line's own routes, by its number
            if let Some(rx) = &self.asked {
                match rx.try_recv() {
                    Ok(Ok(found)) => {
                        self.error = None;
                        self.asked = None;
                        self.off.clear();
                        for (n, f) in found {
                            match f {
                                Found::Here(t) => self.traces.extend(t),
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
                self.traces.extend(t);
            }
            ui.separator();
            if self.traces.is_empty() {
                ui.label(RichText::new(tr("None loaded", "Ничего не загружено")).italics().color(pal().text_dim));
            }
            let road = ed.road_type.clone();
            let road_name = road.as_deref().map(|r| lib.find(r).map(|a| a.name.clone()).unwrap_or_else(|| r.to_string()));
            let mut remove = None;
            let mut look = None;
            let mut compare: Option<(usize, Vec<DVec2>)> = None;
            for (i, t) in self.traces.iter_mut().enumerate() {
                let world: Vec<DVec2> = georef.map(|g| t.points.iter().map(|(la, lo)| g.world(*la, *lo)).collect()).unwrap_or_default();
                let len: f64 = world.windows(2).map(|w| (w[1] - w[0]).length()).sum();
                ui.horizontal(|ui| {
                    crate::ui::check(ui, &mut t.shown, "");
                    ui.label(RichText::new(&t.name).strong());
                    ui.label(RichText::new(format!("{:.2} km", len / 1000.0)).small().color(pal().text_dim));
                    if !world.is_empty() && icons::small(ui, Icon::Focus, tr("Go there", "Перейти туда")).clicked() {
                        look = Some(world[world.len() / 2]);
                    }
                    if icons::small(ui, Icon::Delete, tr("Forget it", "Убрать")).clicked() {
                        remove = Some(i);
                    }
                });
                if !world.is_empty() {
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
                        compare = Some((i, world));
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
            }
            if let Some(i) = remove {
                self.traces.remove(i);
                self.reports.remove(i);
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
