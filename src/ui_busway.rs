//! Bus corridors down the middle of avenues: the button in a road's properties, and the Roads
//! tool's station tool (see [`crate::busway`]).

use egui::{Margin, RichText, Vec2};

use crate::editor::busway_tool::Place;
use crate::editor::lane_buttons::Span;
use crate::editor::Editor;
use crate::i18n::tr;
use crate::icons::{self, Icon};
use crate::stop_model::Tint;
use crate::theme::pal;
use crate::ui::{check, prop_row, Action};

/// In the properties of the selected roads, below their lanes.
pub fn row(ui: &mut egui::Ui, ed: &mut Editor, through: bool, actions: &mut Vec<Action>) {
    ui.add_space(4.0);
    let span = if through { Span::Through } else { Span::Road };
    let (has, station) = ed.has_busway();
    if station {
        if ui.button(icons::labelled(Icon::Close, tr("Take the station away", "Take the station away"))).on_hover_text(tr("Its platforms go and the corridor runs through as before", "Its platforms go and the corridor runs through as before")).clicked() {
            actions.push(Action::TakeStations);
        }
        return;
    }
    if has {
        if ui.button(icons::labelled(Icon::Bus, tr("Take the bus corridor away", "Take the bus corridor away"))).on_hover_text(tr("The road is as it was before, its green strip too. Its stations have to be taken away first", "The road is as it was before, its green strip too. Its stations have to be taken away first")).clicked() {
            actions.push(Action::Busway(false, span));
        }
        ui.label(RichText::new(tr("Stations: Roads tool, Bus corridor station", "Stations: Roads tool, Bus corridor station")).small().color(pal().text_dim));
        return;
    }
    if ui.button(icons::labelled(Icon::Bus, tr("Bus corridor in the middle", "Bus corridor in the middle"))).on_hover_text(tr("A lane for buses alone each way in the middle of the road, with a kerb between them and the cars. It takes the place of the green strip where there is one, and of the avenue's inner lanes where there is none: the footways stay. It goes from junction to junction, or on through them as chosen above", "A lane for buses alone each way in the middle of the road, with a kerb between them and the cars. It takes the place of the green strip where there is one, and of the avenue's inner lanes where there is none: the footways stay. It goes from junction to junction, or on through them as chosen above")).clicked() {
        actions.push(Action::Busway(true, span));
    }
    ui.horizontal(|ui| {
        ui.label(tr("Bus lane", "Bus lane"));
        ui.add(egui::DragValue::new(&mut ed.busway.look.lane).range(3.0..=4.5).speed(0.02).suffix(" m"));
        ui.label(tr("Kerb", "Kerb"));
        ui.add(egui::DragValue::new(&mut ed.busway.look.kerb).range(0.3..=2.0).speed(0.02).suffix(" m"));
    });
    check(ui, &mut ed.busway.look.keep, tr("Out of the roadway, the footways stay", "Out of the roadway, the footways stay")).on_hover_text(tr("It takes the avenue's inner lane where there is no green strip to lie in, never more, and a station takes none. The kerb moves out only where the lanes would get too narrow. Off: the cars keep all their lanes and the road grows", "It takes the avenue's inner lane where there is no green strip to lie in, never more, and a station takes none. The kerb moves out only where the lanes would get too narrow. Off: the cars keep all their lanes and the road grows"));
    check(ui, &mut ed.busway.look.marks, tr("BUS painted on the lanes", "BUS painted on the lanes"));
}

/// The station tool, among the Roads tool's.
pub fn options(ui: &mut egui::Ui, ed: &mut Editor) {
    let others = |ed: &Editor| ed.bus_pocket || ed.fork_tool || ed.roundabout || ed.multi.on || ed.insert_crossing.on || ed.level.on || ed.stops.on || ed.poles.on || ed.flows.on;
    let r = check(ui, &mut ed.busway.on, icons::labelled(Icon::Bus, tr("Bus corridor station", "Bus corridor station")));
    let r = r.on_hover_text(tr("Tick it, then press on a road with a bus corridor (a road gets one with a button in its properties). The platforms are thin and the lanes shift round them: none is lost. A button in the properties of the road there takes the station away", "Tick it, then press on a road with a bus corridor (a road gets one with a button in its properties). The platforms are thin and the lanes shift round them: none is lost. A button in the properties of the road there takes the station away"));
    if r.changed() && ed.busway.on {
        (ed.bus_pocket, ed.fork_tool, ed.roundabout, ed.insert_crossing.on, ed.level.on, ed.stops.on, ed.poles.on, ed.flows.on) = (false, false, false, false, false, false, false, false);
        if ed.multi.on {
            ed.multi.on = false;
            ed.multi.stop();
        }
        ed.replan = true;
    } else if ed.busway.on && others(ed) && !ed.busway.others_were {
        ed.busway.on = false;
    }
    ed.busway.others_were = others(ed);
    if !ed.busway.on {
        return;
    }
    let was = ed.busway.settings.clone();
    egui::Frame::new().inner_margin(Margin { left: 18, ..Default::default() }).show(ui, |ui| {
        let set = &mut ed.busway.settings;
        egui::ComboBox::from_id_salt("station place").width(210.0).selected_text(set.place.name()).show_ui(ui, |ui| {
            for k in Place::ALL {
                ui.selectable_value(&mut set.place, k, k.name());
            }
        });
        if set.place == Place::Corner {
            egui::ComboBox::from_id_salt("station before").width(210.0).selected_text(if set.after { tr("After the junction", "After the junction") } else { tr("Before the junction", "Before the junction") }).show_ui(ui, |ui| {
                ui.selectable_value(&mut set.after, false, tr("Before the junction", "Before the junction"));
                ui.selectable_value(&mut set.after, true, tr("After the junction", "After the junction"));
            });
        }
        egui::Grid::new("station numbers").num_columns(2).spacing(Vec2::new(6.0, 4.0)).show(ui, |ui| {
            prop_row(ui, tr("Name", "Название"), |ui| {
                ui.add(egui::TextEdit::singleline(&mut set.name).desired_width(150.0));
            });
            prop_row(ui, tr("Model", "Model"), |ui| {
                egui::ComboBox::from_id_salt("station style").width(190.0).selected_text(set.style.name()).show_ui(ui, |ui| {
                    if let Some(t) = crate::ui_stop_tool::styles(ui, set.style) {
                        (set.style, (set.tint, set.totem)) = (t, t.usual());
                    }
                });
            });
            prop_row(ui, tr("Colour", "Цвет"), |ui| {
                egui::ComboBox::from_id_salt("station tint").selected_text(set.tint.name()).show_ui(ui, |ui| {
                    for t in Tint::ALL {
                        ui.selectable_value(&mut set.tint, t, t.name());
                    }
                });
            });
            prop_row(ui, tr("Room for buses", "Мест для автобусов"), |ui| {
                ui.add(egui::DragValue::new(&mut set.buses).range(1..=4).speed(0.05));
            });
            prop_row(ui, tr("Width", "Ширина"), |ui| {
                ui.add(egui::DragValue::new(&mut set.width).range(1.7..=5.0).speed(0.02).suffix(" m"));
            });
            prop_row(ui, tr("Length of the shift", "Length of the shift"), |ui| {
                ui.add(egui::DragValue::new(&mut set.taper).range(10.0..=50.0).speed(0.2).suffix(" m")).on_hover_text(tr("What the lanes take to shift where the station begins and ends away from a junction", "What the lanes take to shift where the station begins and ends away from a junction"));
            });
        });
        if set.buses > 1 {
            check(ui, &mut set.apart, tr("A stop of its own for each bus (A, B, C)", "Отдельная остановка для каждого автобуса (A, B, C)"));
        }
        crate::ui_stop_tool::totem(ui, &mut set.totem);
        if set.place != Place::Central {
            check(ui, &mut set.pass, tr("A second lane, so that other buses pass", "A second lane, so that other buses pass"));
        }
        if let Some(why) = ed.station_problem() {
            ui.label(RichText::new(why).small().color(pal().error));
        }
    });
    if was != ed.busway.settings {
        ed.replan = true;
    }
}
