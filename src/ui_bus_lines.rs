//! The list of every bus line of Buenos Aires, opened from Map > GPS tracks to trace: looked
//! through by number, company or place, those that run through the map told apart, and the
//! routes of the ones chosen brought as tracks to trace (see [`crate::bus_lines`]).

use std::collections::HashSet;
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::sync::Arc;

use egui::RichText;

use crate::bus_lines::{self, Line, Typed};
use crate::i18n::tr;
use crate::icons::{self, Icon};
use crate::theme::pal;
use crate::trace::Trace;

type Ask = Arc<dyn Fn(&str) -> Result<String, String> + Send + Sync>;
type Boxes = Vec<[f64; 4]>;

/// Routes asked for at a time, and the most brought at once: a server given to everyone for
/// nothing is not asked for the whole city's streets.
const AT_A_TIME: usize = 20;
const MOST: usize = 300;

pub struct BusLines {
    pub open: bool,
    ask: Ask,
    typed: String,
    only_here: bool,
    lines: Option<Vec<Line>>,
    listing: Option<Receiver<Result<Vec<Line>, String>>>,
    /// The routes through the map: for which boxes they were asked, and which they are.
    here: Option<(Boxes, HashSet<i64>)>,
    placing: Option<(Boxes, Receiver<Result<HashSet<i64>, String>>)>,
    chosen: HashSet<i64>,
    /// The lines whose branches are shown, by their first route.
    unfolded: HashSet<i64>,
    bringing: Option<(usize, usize, Receiver<Result<Vec<(i64, Trace)>, String>>)>,
    error: Option<String>,
    said: Option<String>,
}

impl Default for BusLines {
    fn default() -> Self {
        BusLines::asking(Arc::new(crate::geo::fetch::overpass))
    }
}

enum Row {
    Line(usize),
    Route(usize, usize),
}

impl BusLines {
    fn asking(ask: Ask) -> Self {
        BusLines { open: false, ask, typed: String::new(), only_here: false, lines: None, listing: None, here: None, placing: None, chosen: HashSet::new(), unfolded: HashSet::new(), bringing: None, error: None, said: None }
    }

    /// Opened: the list is asked for, unless it is here already.
    pub fn show(&mut self, ctx: &egui::Context) {
        self.open = true;
        // (over the window whose button this is)
        ctx.move_to_top(egui::LayerId::new(egui::Order::Middle, egui::Id::new("bus lines window")));
        if self.lines.is_none() && self.listing.is_none() {
            self.error = None;
            self.listing = Some(self.away(ctx, |ask| bus_lines::parse(&ask(&bus_lines::query())?)));
        }
    }

    fn away<T: Send + 'static>(&self, ctx: &egui::Context, work: impl FnOnce(Ask) -> Result<T, String> + Send + 'static) -> Receiver<Result<T, String>> {
        let (tx, rx) = channel();
        let (ask, ctx) = (self.ask.clone(), ctx.clone());
        std::thread::spawn(move || {
            let _ = tx.send(work(ask));
            ctx.request_repaint();
        });
        rx
    }

    /// Take what has come, whether the window is open or not: the routes brought.
    fn take(&mut self, boxes: &[[f64; 4]]) -> Vec<(i64, Trace)> {
        if let Some(got) = self.listing.as_ref().and_then(|rx| rx.try_recv().ok()) {
            self.listing = None;
            match got {
                Ok(l) if l.is_empty() => self.error = Some(tr("OpenStreetMap sent no lines. Try again in a minute", "OpenStreetMap sent no lines. Try again in a minute").into()),
                Ok(l) => self.lines = Some(l),
                Err(e) => self.error = Some(e),
            }
        }
        if let Some((b, got)) = self.placing.as_ref().and_then(|(b, rx)| Some((b.clone(), rx.try_recv().ok()?))) {
            self.placing = None;
            match got {
                Ok(ids) => self.here = Some((b, ids)),
                Err(e) => {
                    self.error = Some(e);
                    self.only_here = false;
                }
            }
        }
        // (the map has grown or was moved since)
        if self.here.as_ref().is_some_and(|(b, _)| b != boxes) {
            self.here = None;
        }
        let mut out = Vec::new();
        let mut done = false;
        if let Some((got, all, rx)) = &mut self.bringing {
            loop {
                match rx.try_recv() {
                    Ok(Ok(t)) => out.extend(t),
                    Ok(Err(e)) => self.error = Some(e),
                    Err(TryRecvError::Empty) => break,
                    Err(TryRecvError::Disconnected) => {
                        done = true;
                        break;
                    }
                }
            }
            let ids: HashSet<i64> = out.iter().map(|(id, _)| *id).collect();
            *got += ids.len();
            self.chosen.retain(|id| !ids.contains(id));
            if done {
                self.said = Some(format!("{} {got} / {all}", tr("Routes brought:", "Routes brought:")));
            }
        }
        if done {
            self.bringing = None;
        }
        out
    }

    /// The chosen routes asked for, a few at a time; what does not come stays chosen.
    fn bring(&mut self, ctx: &egui::Context) {
        let ids: Vec<i64> = self.lines.iter().flatten().flat_map(|l| &l.routes).map(|r| r.id).filter(|id| self.chosen.contains(id)).collect();
        if ids.is_empty() || ids.len() > MOST {
            return;
        }
        (self.error, self.said) = (None, None);
        let (tx, rx) = channel();
        let (ask, ctx, all) = (self.ask.clone(), ctx.clone(), ids.len());
        std::thread::spawn(move || {
            for part in ids.chunks(AT_A_TIME) {
                let got = ask(&bus_lines::query_routes(part)).and_then(|b| crate::route_check::parse_known(&b)).map(|mut t| {
                    // (in the order of the list, not of the answer)
                    t.sort_by_key(|(id, _)| part.iter().position(|p| p == id));
                    t
                });
                let stop = got.is_err();
                if tx.send(got).is_err() || stop {
                    break;
                }
                ctx.request_repaint();
            }
            drop(tx);
            ctx.request_repaint();
        });
        self.bringing = Some((0, all, rx));
    }

    /// `boxes`: the map on the Earth (none: it is not placed). The routes that have come.
    pub fn window(&mut self, ctx: &egui::Context, boxes: &[[f64; 4]]) -> Vec<Trace> {
        let brought = self.take(boxes).into_iter().map(|(_, t)| t).collect();
        if self.listing.is_some() || self.placing.is_some() || self.bringing.is_some() {
            ctx.request_repaint_after(std::time::Duration::from_millis(200));
        }
        if !self.open {
            return brought;
        }
        if self.lines.is_some() && !boxes.is_empty() && self.here.is_none() && self.placing.is_none() && self.error.is_none() {
            let b = boxes.to_vec();
            self.placing = Some((b.clone(), self.away(ctx, move |ask| bus_lines::parse_ids(&ask(&bus_lines::query_through(&b))?))));
        }
        let mut open = true;
        egui::Window::new(icons::labelled(Icon::Bus, tr("Bus lines of Buenos Aires", "Bus lines of Buenos Aires"))).id(egui::Id::new("bus lines window")).open(&mut open).default_pos([760.0, 120.0]).default_size([460.0, 520.0]).resizable(true).show(ctx, |ui| self.inside(ui, boxes));
        self.open = open;
        brought
    }

    fn inside(&mut self, ui: &mut egui::Ui, boxes: &[[f64; 4]]) {
        ui.label(RichText::new(tr("The city and its outskirts, as OpenStreetMap has them. Choose lines and bring their routes to trace; a line missing here is missing there", "The city and its outskirts, as OpenStreetMap has them. Choose lines and bring their routes to trace; a line missing here is missing there")).small().color(pal().text_dim));
        if let Some(e) = self.error.clone() {
            ui.colored_label(pal().error, e);
            if ui.button(icons::labelled(Icon::Refresh, tr("Try again", "Try again"))).clicked() {
                self.error = None;
                let ctx = ui.ctx().clone();
                self.show(&ctx);
            }
        }
        if self.listing.is_some() {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(tr("Bringing the list: it may take a minute or two", "Bringing the list: it may take a minute or two"));
            });
        }
        let Some(lines) = self.lines.take() else { return };
        ui.horizontal(|ui| {
            ui.label(Icon::Search.text(15.0));
            ui.add(egui::TextEdit::singleline(&mut self.typed).hint_text(tr("Number, company or place: 236, Morón", "Number, company or place: 236, Morón")).desired_width(f32::INFINITY));
        });
        ui.horizontal(|ui| {
            let known = self.here.is_some();
            ui.add_enabled_ui(known, |ui| crate::ui::check(ui, &mut self.only_here, tr("Only those through this map", "Only those through this map")));
            if self.placing.is_some() {
                ui.spinner();
            } else if boxes.is_empty() {
                ui.label(RichText::new(tr("Place the map on the Earth first (Map > Real place)", "Сначала поместите карту на Землю (Карта > Реальное место)")).small().color(pal().warn));
            }
        });
        let none = HashSet::new();
        let here = self.here.as_ref().map(|(_, h)| h).unwrap_or(&none);
        let only = self.only_here && self.here.is_some();
        let typed = Typed::of(&self.typed);
        let shown: Vec<usize> = (0..lines.len()).filter(|i| lines[*i].answers(&typed) && (!only || lines[*i].routes.iter().any(|r| here.contains(&r.id)))).collect();
        // (with only those of the map, the branches that turn off elsewhere are left out too)
        let of = |i: usize| lines[i].routes.iter().filter(|r| !only || here.contains(&r.id)).map(|r| r.id);
        ui.horizontal(|ui| {
            ui.label(RichText::new(format!("{} {} / {}", tr("Lines:", "Lines:"), shown.len(), lines.len())).color(pal().text_dim));
            if ui.add_enabled(!shown.is_empty(), egui::Button::new(tr("Choose all of the list", "Choose all of the list")).small()).clicked() {
                self.chosen.extend(shown.iter().flat_map(|i| of(*i)));
            }
            if ui.add_enabled(!self.chosen.is_empty(), egui::Button::new(tr("Choose none", "Choose none")).small()).clicked() {
                self.chosen.clear();
            }
        });
        let mut rows = Vec::new();
        for i in &shown {
            rows.push(Row::Line(*i));
            if self.unfolded.contains(&lines[*i].routes[0].id) {
                rows.extend((0..lines[*i].routes.len()).filter(|j| !only || here.contains(&lines[*i].routes[*j].id)).map(|j| Row::Route(*i, j)));
            }
        }
        ui.separator();
        let height = (ui.available_height() - 64.0).max(120.0);
        egui::ScrollArea::vertical().id_salt("bus lines").max_height(height).auto_shrink([false, false]).show_rows(ui, 22.0, rows.len(), |ui, range| {
            for row in &rows[range] {
                match row {
                    Row::Line(i) => {
                        let l = &lines[*i];
                        ui.push_id(("line", l.routes[0].id), |ui| {
                            ui.horizontal(|ui| {
                                ui.set_min_height(22.0);
                                let first = l.routes[0].id;
                                let unfolded = self.unfolded.contains(&first);
                                if icons::small(ui, if unfolded { Icon::ExpandMore } else { Icon::ChevronRight }, tr("Its branches, each way", "Its branches, each way")).clicked() && !self.unfolded.remove(&first) {
                                    self.unfolded.insert(first);
                                }
                                let ids: Vec<i64> = of(*i).collect();
                                let on = ids.iter().filter(|id| self.chosen.contains(id)).count();
                                let (whole, part) = (on == ids.len(), on > 0 && on < ids.len());
                                let mut all = whole;
                                if ui.add(egui::Checkbox::new(&mut all, RichText::new(&l.number).strong()).indeterminate(part)).changed() {
                                    for id in &ids {
                                        if all { self.chosen.insert(*id); } else { self.chosen.remove(id); }
                                    }
                                }
                                if l.routes.iter().any(|r| here.contains(&r.id)) {
                                    ui.colored_label(pal().ok, Icon::Route.text(14.0)).on_hover_text(tr("Runs through this map", "Runs through this map"));
                                }
                                let of = if l.operator.is_empty() { l.ends().to_string() } else { format!("{} · {}", l.ends(), l.operator) };
                                ui.add(egui::Label::new(of).truncate());
                            });
                        });
                    }
                    Row::Route(i, j) => {
                        let r = &lines[*i].routes[*j];
                        ui.push_id(("route", r.id), |ui| {
                            ui.horizontal(|ui| {
                                ui.set_min_height(22.0);
                                ui.add_space(46.0);
                                let mut on = self.chosen.contains(&r.id);
                                if ui.checkbox(&mut on, "").changed() {
                                    if on { self.chosen.insert(r.id); } else { self.chosen.remove(&r.id); }
                                }
                                if here.contains(&r.id) {
                                    ui.colored_label(pal().ok, Icon::Route.text(14.0)).on_hover_text(tr("Runs through this map", "Runs through this map"));
                                }
                                ui.add(egui::Label::new(RichText::new(&r.name).small()).truncate());
                            });
                        });
                    }
                }
            }
        });
        ui.separator();
        self.lines = Some(lines);
        ui.horizontal(|ui| {
            let n = self.chosen.len();
            let button = egui::Button::new(icons::labelled(Icon::Gps, &format!("{} ({n})", tr("Bring the routes chosen", "Bring the routes chosen"))));
            if ui.add_enabled((1..=MOST).contains(&n) && self.bringing.is_none(), button).on_hover_text(tr("Each branch and each way is a route; they come to the list of tracks to trace", "Each branch and each way is a route; they come to the list of tracks to trace")).clicked() {
                let ctx = ui.ctx().clone();
                self.bring(&ctx);
            }
            if let Some((got, all, _)) = &self.bringing {
                ui.spinner();
                ui.label(format!("{got} / {all}"));
            } else if n > MOST {
                ui.colored_label(pal().warn, format!("{} {MOST}", tr("Too many at once. At most:", "Too many at once. At most:")));
            } else if let Some(s) = &self.said {
                ui.label(RichText::new(s).color(pal().text_dim));
            }
        });
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// A list to look at, made up but for its form, with some of it chosen.
    pub(crate) fn example() -> BusLines {
        let places = ["Morón", "Laferrere", "San Justo", "Liniers", "Ramos Mejía", "Haedo", "Castelar", "González Catán"];
        let mut all = Vec::new();
        for n in 0..90usize {
            let (a, b) = (places[n % 8], places[(n * 3 + 1 + n / 8) % 8]);
            for (k, (a, b)) in [(a, b), (b, a)].into_iter().enumerate() {
                all.push(format!(r#"{{"type":"relation","id":{},"tags":{{"name":"Línea {}: {a} → {b}","operator":"Empresa de ejemplo {}"}}}}"#, n * 2 + k + 1, 200 + n * 3, n % 7 + 1));
            }
        }
        let list = format!("{{\"elements\":[{}]}}", all.join(","));
        let mut w = BusLines::asking(Arc::new(move |_: &str| Ok(list.clone())));
        w.here = Some((Vec::new(), (1..60).filter(|i| i % 5 < 2).collect()));
        w.chosen.extend([3, 5, 6, 25, 26]);
        w.unfolded.extend([5]);
        w
    }

    const HERE: [f64; 4] = [-34.80, -58.66, -34.64, -58.56];

    /// Frames until nothing is waited for.
    fn run(w: &mut BusLines, ctx: &egui::Context, boxes: &[[f64; 4]]) -> Vec<Trace> {
        let mut out = Vec::new();
        for _ in 0..400 {
            let input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1400.0, 900.0))), ..Default::default() };
            let _ = ctx.run_ui(input, |ui| out.extend(w.window(&ui.ctx().clone(), boxes)));
            if w.listing.is_none() && w.placing.is_none() && w.bringing.is_none() && (w.here.is_some() || boxes.is_empty() || w.error.is_some()) {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        out
    }

    fn server(fail: &'static str) -> Ask {
        Arc::new(move |q: &str| {
            if !fail.is_empty() && q.contains(fail) {
                return Err("busy".to_string());
            }
            Ok(if q.ends_with("out tags bb;") {
                bus_lines::tests::LIST.to_string()
            } else if q.ends_with("out ids;") {
                assert!(q.contains("-34.800000,-58.660000"), "{q}");
                r#"{"elements":[{"type":"relation","id":11},{"type":"relation","id":21}]}"#.to_string()
            } else {
                // (the answer comes by its own order)
                let one = |id: i64| format!(r#"{{"type":"relation","id":{id},"tags":{{"name":"r{id}"}},"members":[{{"type":"way","role":"","geometry":[{{"lat":-34.70,"lon":-58.60}},{{"lat":-34.71,"lon":-58.61}}]}}]}}"#);
                let mut ids: Vec<i64> = q.split("id:").nth(1).unwrap().split(')').next().unwrap().split(',').map(|i| i.parse().unwrap()).collect();
                ids.sort();
                format!("{{\"elements\":[{}]}}", ids.into_iter().map(one).collect::<Vec<_>>().join(","))
            })
        })
    }

    fn context() -> egui::Context {
        let ctx = egui::Context::default();
        ctx.set_fonts(icons::fonts());
        ctx
    }

    #[test]
    fn lines_are_listed_chosen_and_brought() {
        let ctx = context();
        let mut w = BusLines::asking(server(""));
        assert!(run(&mut w, &ctx, &[]).is_empty() && w.lines.is_none(), "nothing is asked for unopened");
        w.show(&ctx);
        run(&mut w, &ctx, &[HERE]);
        assert_eq!(w.lines.as_ref().unwrap().len(), 5);
        assert_eq!(w.here.as_ref().unwrap().1.len(), 2);
        // its branches shown, only the map's: still there after a frame, and brought in the
        // list's order
        w.unfolded.insert(12);
        w.only_here = true;
        w.chosen.extend([12, 11, 21]);
        run(&mut w, &ctx, &[HERE]);
        w.bring(&ctx);
        let got = run(&mut w, &ctx, &[HERE]);
        assert_eq!(got.iter().map(|t| t.name.as_str()).collect::<Vec<_>>(), ["r21", "r12", "r11"]);
        assert!(w.chosen.is_empty() && w.error.is_none() && w.said.is_some());
        // too many at once are not asked for
        w.chosen.extend(1000..1400);
let mut one = w.lines.as_ref().unwrap()[1].routes[0].clone();
        w.lines.as_mut().unwrap()[0].routes = (1000..1400).map(|id| { one.id = id; one.clone() }).collect();
        w.bring(&ctx);
        assert!(w.bringing.is_none());
    }

    #[test]
    fn a_busy_server_leaves_the_choice_as_it_was() {
        let ctx = context();
        let mut w = BusLines::asking(server("out geom"));
        w.show(&ctx);
        run(&mut w, &ctx, &[HERE]);
        w.chosen.insert(11);
        w.bring(&ctx);
        assert!(run(&mut w, &ctx, &[HERE]).is_empty());
        assert!(w.chosen.contains(&11) && w.error.as_deref() == Some("busy") && w.bringing.is_none());
        // a list that does not come can be asked for again
        let mut w = BusLines::asking(server("out tags"));
        w.show(&ctx);
        run(&mut w, &ctx, &[HERE]);
        assert!(w.lines.is_none() && w.error.is_some());
        w.ask = server("");
        w.show(&ctx);
        run(&mut w, &ctx, &[HERE]);
        assert!(w.lines.is_some() && w.error.is_none());
    }
}
