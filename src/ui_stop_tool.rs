//! The Roads tool's bus stop tool: a click on a side of a road puts a stop there, a pole, a
//! shelter or a bus corridor's platform (see [`crate::stop_model`]).

use egui::{Margin, RichText, Vec2};

use crate::editor::Editor;
use crate::i18n::tr;
use crate::icons::{self, Icon};
use crate::stop_model::{Kind, Style, Tint};
use crate::theme::pal;
use crate::ui::{check, prop_row};

pub fn options(ui: &mut egui::Ui, ed: &mut Editor) {
    let others = |ed: &Editor| ed.bus_pocket || ed.fork_tool || ed.roundabout || ed.multi.on || ed.insert_crossing.on || ed.level.on || ed.busway.on || ed.poles.on || ed.flows.on;
    let r = check(ui, &mut ed.stops.on, icons::labelled(Icon::Bus, tr("Bus stop beside the road", "Остановка у дороги")));
    let r = r.on_hover_text(tr("Tick it, then press on the side of the road where the stop is to be: a pole, a shelter or a bus corridor's raised platform, whole, with its name on it and people waiting", "Включите и нажмите с той стороны дороги, где нужна остановка: столб, павильон или высокая платформа автобусного коридора, целиком, с названием и ожидающими людьми"));
    if r.changed() && ed.stops.on {
        (ed.bus_pocket, ed.fork_tool, ed.roundabout, ed.insert_crossing.on, ed.level.on, ed.busway.on, ed.poles.on, ed.flows.on) = (false, false, false, false, false, false, false, false);
        if ed.multi.on {
            ed.multi.on = false;
            ed.multi.stop();
        }
        ed.replan = true;
    } else if ed.stops.on && others(ed) && !ed.stops.others_were {
        ed.stops.on = false;
    }
    ed.stops.others_were = others(ed);
    if !ed.stops.on {
        return;
    }
    let was = ed.stops.settings.clone();
    egui::Frame::new().inner_margin(Margin { left: 18, ..Default::default() }).show(ui, |ui| {
        let set = &mut ed.stops.settings;
        egui::ComboBox::from_id_salt("stop kind").selected_text(set.kind.name()).show_ui(ui, |ui| {
            for k in Kind::ALL {
                if ui.selectable_label(set.kind == k, k.name()).clicked() && set.kind != k {
                    set.kind = k;
                    if let Some(t) = k.usual() { set.tint = t }
                }
            }
        });
        egui::Grid::new("stop numbers").num_columns(2).spacing(Vec2::new(6.0, 4.0)).show(ui, |ui| {
            prop_row(ui, tr("Name", "Название"), |ui| {
                ui.add(egui::TextEdit::singleline(&mut set.name).desired_width(150.0));
            });
            prop_row(ui, tr("Colour", "Цвет"), |ui| {
                egui::ComboBox::from_id_salt("stop tint").selected_text(tint_name(set.kind, set.tint)).show_ui(ui, |ui| {
                    for t in Tint::ALL {
                        ui.selectable_value(&mut set.tint, t, tint_name(set.kind, t));
                    }
                });
            });
            if set.kind == Kind::Platform {
                prop_row(ui, tr("Model", "Model"), |ui| {
                    egui::ComboBox::from_id_salt("stop style").width(190.0).selected_text(set.style.name()).show_ui(ui, |ui| {
                        if let Some(t) = styles(ui, set.style) {
                            (set.style, (set.tint, set.totem)) = (t, t.usual());
                        }
                    });
                });
                prop_row(ui, tr("Room for buses", "Мест для автобусов"), |ui| {
                    ui.add(egui::DragValue::new(&mut set.buses).range(1..=4).speed(0.05));
                });
                prop_row(ui, tr("Width", "Ширина"), |ui| {
                    ui.add(egui::DragValue::new(&mut set.width).range(1.7..=5.0).speed(0.02).suffix(" m"));
                });
            }
        });
        if set.kind == Kind::Platform && set.buses > 1 {
            check(ui, &mut set.apart, tr("A stop of its own for each bus (A, B, C)", "Отдельная остановка для каждого автобуса (A, B, C)")).on_hover_text(tr("Each place is a stop of the timetable with its letter, so different lines can have different places", "Каждое место становится остановкой расписания со своей буквой, и разные линии могут стоять на разных местах"));
        }
        match set.kind {
            Kind::Platform => totem(ui, &mut set.totem),
            Kind::Safe => { check(ui, &mut set.totem, tr("Round sign with the bus on its roof", "Round sign with the bus on its roof")); }
            Kind::Shelter | Kind::Sheet | Kind::Cement => { check(ui, &mut set.totem, tr("Pole with the bus sign", "Pole with the bus sign")); }
            Kind::Pole => {}
        }
        // (where its room comes from)
        let now = if set.bay { 2 } else if set.in_road() { 1 } else { 0 };
        let names = [tr("On the footway", "On the footway"), tr("In the outer lane, the footway stays", "In the outer lane, the footway stays"), tr("In a bay, so that others pass", "В кармане, чтобы другие проезжали")];
        egui::ComboBox::from_id_salt("stop room").width(210.0).selected_text(names[now]).show_ui(ui, |ui| {
            for (i, n) in names.iter().enumerate().filter(|(i, _)| *i != 1 || set.kind == Kind::Platform) {
                if ui.selectable_label(i == now, *n).clicked() {
                    (set.bay, set.road) = (i == 2, i == 1);
                }
            }
        }).response.on_hover_text(tr("On the footway: the bus stops on its lane and the platform stands on the pavement. In the outer lane: that lane ends there and the pavement stays whole (two lanes that way are needed). In a bay: one is cut into the pavement", "On the footway: the bus stops on its lane and the platform stands on the pavement. In the outer lane: that lane ends there and the pavement stays whole (two lanes that way are needed). In a bay: one is cut into the pavement"));
        if !set.bay {
            check(ui, &mut set.both, tr("One on each side", "По одной с каждой стороны"));
        }
        if let Some(why) = ed.stop_problem() {
            ui.label(RichText::new(why).small().color(pal().error));
        }
    });
    if was != ed.stops.settings {
        ed.replan = true;
    }
}

/// The platforms' models to choose from, those after Argentina's own first: the one chosen now.
pub fn styles(ui: &mut egui::Ui, now: Style) -> Option<Style> {
    let mut chosen = None;
    for (i, t) in Style::ALL.into_iter().enumerate() {
        if i > 0 && Style::ALL[i - 1].framed() && !t.framed() {
            ui.separator();
        }
        if ui.selectable_label(t == now, t.name()).clicked() && t != now {
            chosen = Some(t);
        }
    }
    chosen
}

/// Whether a platform has its totem.
pub fn totem(ui: &mut egui::Ui, on: &mut bool) {
    check(ui, on, tr("Totem with the bus sign and a plan", "Totem with the bus sign and a plan")).on_hover_text(tr("The tall post at the front of the platform. Without it, a berth's letter hangs from the first column", "The tall post at the front of the platform. Without it, a berth's letter hangs from the first column"));
}

/// A colour's name; the concrete shelter's white one is bare, as it was cast.
fn tint_name(kind: Kind, t: Tint) -> &'static str {
    if kind == Kind::Cement && t == Tint::White { tr("Bare concrete", "Bare concrete") } else { t.name() }
}
