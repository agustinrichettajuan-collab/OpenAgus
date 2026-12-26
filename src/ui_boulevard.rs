//! The Roads tool's boulevards: what is laid with a click, taken out, or opened for a lane that
//! turns left (see [`crate::editor::boulevard_tool`]).

use egui::{Margin, RichText, Vec2};

use crate::boulevard::{Paint, Room, Top, BORDERS, WIDTHS};
use crate::editor::boulevard_tool::Does;
use crate::editor::Editor;
use crate::i18n::tr;
use crate::icons::{self, Icon};
use crate::theme::pal;
use crate::ui::{check, prop_row};

pub fn options(ui: &mut egui::Ui, ed: &mut Editor) {
    let others = |ed: &Editor| ed.bus_pocket || ed.fork_tool || ed.roundabout || ed.multi.on || ed.insert_crossing.on || ed.level.on || ed.busway.on || ed.stops.on || ed.poles.on || ed.flows.on;
    let mut on = ed.boulevard.on;
    let r = check(ui, &mut on, icons::labelled(Icon::Avenue, tr("Boulevards", "Boulevards")));
    let r = r.on_hover_text(tr("Tick it, then click on a street: it gets a strip in its middle with kerbs and grass, paving or brick on it. Another click with other settings changes it", "Tick it, then click on a street: it gets a strip in its middle with kerbs and grass, paving or brick on it. Another click with other settings changes it"));
    if r.changed() {
        if on { ed.road_tools_off() }
        ed.boulevard.on = on;
        ed.replan = true;
    } else if ed.boulevard.on && others(ed) && !ed.boulevard.others_were {
        ed.boulevard.on = false;
    }
    ed.boulevard.others_were = others(ed);
    if ed.boulevard.on {
        egui::Frame::new().inner_margin(Margin { left: 18, ..Default::default() }).show(ui, |ui| rows(ui, ed));
    }
}

/// What a click does, and what the boulevard is like.
pub fn rows(ui: &mut egui::Ui, ed: &mut Editor) {
    let t = &mut ed.boulevard;
    for (d, name) in [(Does::Lay, tr("Lay one, or change it", "Lay one, or change it")), (Does::Turn, tr("Lane for turning left", "Lane for turning left")), (Does::Fill, tr("Fill the gap where a road splits", "Fill the gap where a road splits")), (Does::Remove, tr("Take it out", "Take it out"))] {
        ui.radio_value(&mut t.does, d, name);
    }
    ui.add_space(2.0);
    match t.does {
        Does::Lay => {
            egui::Grid::new("boulevard numbers").num_columns(2).spacing(Vec2::new(6.0, 4.0)).show(ui, |ui| {
                prop_row(ui, tr("Width", "Ширина"), |ui| {
                    ui.add(egui::DragValue::new(&mut t.look.width).range(WIDTHS).speed(0.05).fixed_decimals(1).suffix(" m"));
                });
                prop_row(ui, tr("On it", "On it"), |ui| {
                    egui::ComboBox::from_id_salt("boulevard top").selected_text(t.look.top.name()).show_ui(ui, |ui| for k in Top::ALL { ui.selectable_value(&mut t.look.top, k, k.name()); });
                });
                if t.look.top != Top::Concrete {
                    prop_row(ui, tr("Edge", "Edge"), |ui| {
                        ui.add(egui::DragValue::new(&mut t.look.border).range(BORDERS).speed(0.01).fixed_decimals(2).suffix(" m")).on_hover_text(tr("How wide the cement along each side is", "How wide the cement along each side is"));
                    });
                }
                prop_row(ui, tr("Kerb", "Kerb"), |ui| {
                    egui::ComboBox::from_id_salt("boulevard kerb").selected_text(t.look.paint.name()).show_ui(ui, |ui| for k in Paint::ALL { ui.selectable_value(&mut t.look.paint, k, k.name()); });
                });
                prop_row(ui, tr("Its room from", "Its room from"), |ui| {
                    egui::ComboBox::from_id_salt("boulevard room").selected_text(t.look.room.name()).show_ui(ui, |ui| for k in Room::ALL { ui.selectable_value(&mut t.look.room, k, k.name()); }).response.on_hover_text(tr("The avenue stays as wide as it is: the lanes or the footways get narrower, and no lane is lost. Only where neither has enough does the street grow", "The avenue stays as wide as it is: the lanes or the footways get narrower, and no lane is lost. Only where neither has enough does the street grow"));
                });
            });
            check(ui, &mut t.on_through, tr("Go on through the junctions", "Go on through the junctions"));
            check(ui, &mut t.trees, tr("Trees along it", "Trees along it")).on_hover_text(tr("Of the kinds chosen in the plant tool; with none chosen, of those installed", "Of the kinds chosen in the plant tool; with none chosen, of those installed"));
            if t.trees {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(tr("One every", "One every")).color(pal().text_dim));
                    ui.add(egui::DragValue::new(&mut t.apart).range(4.0..=60.0).speed(0.2).suffix(" m"));
                });
            }
            check(ui, &mut t.fills, tr("Fill the gap where the road splits", "Fill the gap where the road splits")).on_hover_text(tr("Where the avenue parts into one road each way, the boulevard goes on between them", "Where the avenue parts into one road each way, the boulevard goes on between them"));
            if ui.button(icons::labelled(Icon::Road, tr("Draw new streets with it", "Draw new streets with it"))).on_hover_text(tr("The road type chosen, with this boulevard in it", "The road type chosen, with this boulevard in it")).clicked() {
                ed.boulevard_draw = true;
            }
            if ed.boulevard.look.width >= 2.4 {
                ui.label(RichText::new(tr("A bus stop fits on it: choose one in Bus stops and click on the boulevard", "A bus stop fits on it: choose one in Bus stops and click on the boulevard")).small().color(pal().text_dim));
            }
        }
        Does::Turn => {
            ui.label(RichText::new(tr("Click on the street near the junction: the lane is cut out of the boulevard, with its arrows. Another click takes it away", "Click on the street near the junction: the lane is cut out of the boulevard, with its arrows. Another click takes it away")).small().color(pal().text_dim));
            check(ui, &mut t.lights, tr("Traffic lights with an arrow for it", "Traffic lights with an arrow for it"));
        }
        Does::Fill => {
            ui.label(RichText::new(tr("Click between two roads that part at a junction: the gap becomes an island with its kerb, like the boulevard", "Click between two roads that part at a junction: the gap becomes an island with its kerb, like the boulevard")).small().color(pal().text_dim));
            ui.horizontal(|ui| {
                ui.label(RichText::new(tr("At most", "At most")).color(pal().text_dim));
                ui.add(egui::DragValue::new(&mut t.long).range(crate::editor::boulevard_fill::LONGS).speed(0.5).fixed_decimals(0).suffix(" m"));
            });
            egui::ComboBox::from_id_salt("boulevard fill top").selected_text(t.look.top.name()).show_ui(ui, |ui| for k in Top::ALL { ui.selectable_value(&mut t.look.top, k, k.name()); });
            check(ui, &mut t.trees, tr("Trees along it", "Trees along it"));
        }
        Does::Remove => {
            check(ui, &mut t.on_through, tr("Go on through the junctions", "Go on through the junctions"));
        }
    }
}
