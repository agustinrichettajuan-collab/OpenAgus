//! The Roads tool's bus stop tool: a click on a side of a road puts a stop there, a pole, a
//! shelter or a bus corridor's platform (see [`crate::stop_model`]).

use egui::{Margin, RichText, Vec2};

use crate::editor::Editor;
use crate::i18n::tr;
use crate::icons::{self, Icon};
use crate::stop_model::{Kind, Tint};
use crate::theme::pal;
use crate::ui::{check, prop_row};

pub fn options(ui: &mut egui::Ui, ed: &mut Editor) {
    let others = |ed: &Editor| ed.bus_pocket || ed.fork_tool || ed.roundabout || ed.multi.on || ed.insert_crossing.on || ed.level.on;
    let r = check(ui, &mut ed.stops.on, icons::labelled(Icon::Bus, tr("Bus stop beside the road", "Остановка у дороги")));
    let r = r.on_hover_text(tr("Tick it, then press on the side of the road where the stop is to be: a pole, a shelter or a bus corridor's raised platform, whole, with its name on it and people waiting", "Включите и нажмите с той стороны дороги, где нужна остановка: столб, павильон или высокая платформа автобусного коридора, целиком, с названием и ожидающими людьми"));
    if r.changed() && ed.stops.on {
        (ed.bus_pocket, ed.fork_tool, ed.roundabout, ed.insert_crossing.on, ed.level.on) = (false, false, false, false, false);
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
                ui.selectable_value(&mut set.kind, k, k.name());
            }
        });
        egui::Grid::new("stop numbers").num_columns(2).spacing(Vec2::new(6.0, 4.0)).show(ui, |ui| {
            prop_row(ui, tr("Name", "Название"), |ui| {
                ui.add(egui::TextEdit::singleline(&mut set.name).desired_width(150.0));
            });
            prop_row(ui, tr("Colour", "Цвет"), |ui| {
                egui::ComboBox::from_id_salt("stop tint").selected_text(set.tint.name()).show_ui(ui, |ui| {
                    for t in Tint::ALL {
                        ui.selectable_value(&mut set.tint, t, t.name());
                    }
                });
            });
            if set.kind == Kind::Platform {
                prop_row(ui, tr("Room for buses", "Мест для автобусов"), |ui| {
                    ui.add(egui::DragValue::new(&mut set.buses).range(1..=4).speed(0.05));
                });
                prop_row(ui, tr("Width", "Ширина"), |ui| {
                    ui.add(egui::DragValue::new(&mut set.width).range(2.2..=5.0).speed(0.02).suffix(" m"));
                });
            }
        });
        if set.kind == Kind::Platform && set.buses > 1 {
            check(ui, &mut set.apart, tr("A stop of its own for each bus (A, B, C)", "Отдельная остановка для каждого автобуса (A, B, C)")).on_hover_text(tr("Each place is a stop of the timetable with its letter, so different lines can have different places", "Каждое место становится остановкой расписания со своей буквой, и разные линии могут стоять на разных местах"));
        }
        check(ui, &mut set.bay, tr("In a bay, so that others pass", "В кармане, чтобы другие проезжали")).on_hover_text(tr("Cuts a bay as long as the stop into the pavement. Off: the bus stops on its lane", "Вырезает в тротуаре карман по длине остановки. Выключено: автобус останавливается на своей полосе"));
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
