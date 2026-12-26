//! The Roads tool's row of street lights or cable posts: a click on a side of a road sets them
//! out along it (see [`crate::editor::pole_tool`]).

use egui::{Margin, RichText, Vec2};

use crate::editor::pole_tool::Side;
use crate::editor::Editor;
use crate::i18n::tr;
use crate::icons::{self, Icon};
use crate::pole_model::{Glow, Kind};
use crate::theme::pal;
use crate::ui::{check, prop_row};

pub fn options(ui: &mut egui::Ui, ed: &mut Editor) {
    let others = |ed: &Editor| ed.bus_pocket || ed.fork_tool || ed.roundabout || ed.multi.on || ed.insert_crossing.on || ed.level.on || ed.busway.on || ed.stops.on || ed.flows.on;
    let r = check(ui, &mut ed.poles.on, icons::labelled(Icon::Light, tr("Street lights and cable posts", "Street lights and cable posts")));
    let r = r.on_hover_text(tr("Tick it, then press on a side of a road: a row of them is set out along it, evenly and clear of side streets and bus stops. The cables hang from post to post and follow one that is moved", "Tick it, then press on a side of a road: a row of them is set out along it, evenly and clear of side streets and bus stops. The cables hang from post to post and follow one that is moved"));
    if r.changed() && ed.poles.on {
        (ed.bus_pocket, ed.fork_tool, ed.roundabout, ed.insert_crossing.on, ed.level.on, ed.busway.on, ed.stops.on, ed.flows.on) = (false, false, false, false, false, false, false, false);
        if ed.multi.on {
            ed.multi.on = false;
            ed.multi.stop();
        }
        ed.replan = true;
    } else if ed.poles.on && others(ed) && !ed.poles.others_were {
        ed.poles.on = false;
    }
    ed.poles.others_were = others(ed);
    if !ed.poles.on {
        return;
    }
    let was = ed.poles.settings.clone();
    egui::Frame::new().inner_margin(Margin { left: 18, ..Default::default() }).show(ui, |ui| {
        let set = &mut ed.poles.settings;
        egui::ComboBox::from_id_salt("pole kind").width(210.0).selected_text(set.kind.name()).show_ui(ui, |ui| {
            for k in Kind::ALL {
                if ui.selectable_label(set.kind == k, k.name()).clicked() && set.kind != k {
                    set.choose(k);
                }
            }
        });
        let lit = !set.kind.cables() || set.lamp;
        egui::Grid::new("pole numbers").num_columns(2).spacing(Vec2::new(6.0, 4.0)).show(ui, |ui| {
            prop_row(ui, tr("Where", "Where"), |ui| {
                egui::ComboBox::from_id_salt("pole side").width(170.0).selected_text(set.side.name()).show_ui(ui, |ui| {
                    for s in Side::ALL {
                        ui.selectable_value(&mut set.side, s, s.name());
                    }
                });
            });
            prop_row(ui, tr("One every", "One every"), |ui| {
                ui.add(egui::DragValue::new(&mut set.apart).range(6.0..=70.0).speed(0.2).suffix(" m"));
            });
            prop_row(ui, tr("Height", "Высота"), |ui| {
                ui.add(egui::DragValue::new(&mut set.tall).range(3.0..=25.0).speed(0.05).fixed_decimals(1).suffix(" m"));
            });
            if set.side != Side::Middle {
                prop_row(ui, tr("From the kerb", "From the kerb"), |ui| {
                    ui.add(egui::DragValue::new(&mut set.off).range(0.2..=6.0).speed(0.02).suffix(" m"));
                });
            }
            if lit && set.kind.arm() {
                prop_row(ui, tr("Arm", "Arm"), |ui| {
                    ui.add(egui::DragValue::new(&mut set.arm).range(0.5..=4.0).speed(0.02).fixed_decimals(1).suffix(" m"));
                });
            }
            if lit {
                prop_row(ui, tr("Light", "Light"), |ui| {
                    egui::ComboBox::from_id_salt("pole light").selected_text(set.glow.name()).show_ui(ui, |ui| {
                        for g in [Glow::White, Glow::Sodium] {
                            ui.selectable_value(&mut set.glow, g, g.name());
                        }
                    });
                });
            }
        });
        if set.kind.cables() {
            check(ui, &mut set.lamp, tr("With a street light on each", "With a street light on each"));
            if set.kind.tank() { check(ui, &mut set.transformer, tr("A transformer on one of them", "A transformer on one of them")); }
        }
        check(ui, &mut set.on_through, tr("Go on through the junctions", "Go on through the junctions")).on_hover_text(tr("The whole street, as far as a road goes on straight behind each junction. Off: from one junction to the next", "The whole street, as far as a road goes on straight behind each junction. Off: from one junction to the next"));
        check(ui, &mut set.remove, tr("Take them away", "Take them away")).on_hover_text(tr("A click takes away the posts and lights that stand along there", "A click takes away the posts and lights that stand along there"));
        if ed.can_hang() && ui.button(tr("Hang cables between the posts selected", "Hang cables between the posts selected")).clicked() {
            ed.hang_selected();
        }
        if let Some(why) = ed.pole_problem() {
            ui.label(RichText::new(why).small().color(pal().error));
        }
    });
    if was != ed.poles.settings {
        ed.replan = true;
    }
}
