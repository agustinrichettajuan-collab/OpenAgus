//! The Roads tool's directions of streets: a button over each section, a click turns it (see
//! [`crate::editor::flow_tool`]).

use egui::{Margin, RichText};

use crate::editor::Editor;
use crate::i18n::tr;
use crate::icons::{self, Icon};
use crate::theme::pal;
use crate::ui::check;

pub fn options(ui: &mut egui::Ui, ed: &mut Editor) {
    let others = |ed: &Editor| ed.bus_pocket || ed.fork_tool || ed.roundabout || ed.multi.on || ed.insert_crossing.on || ed.level.on || ed.busway.on || ed.stops.on || ed.poles.on;
    let r = check(ui, &mut ed.flows.on, icons::labelled(Icon::Reverse, tr("Directions of the streets", "Directions of the streets")));
    let r = r.on_hover_text(tr("Tick it: each section of street, from junction to junction, has a button with the way its cars go. A click changes it: one way, the other way, both ways. The junctions are made again to match", "Tick it: each section of street, from junction to junction, has a button with the way its cars go. A click changes it: one way, the other way, both ways. The junctions are made again to match"));
    if r.changed() && ed.flows.on {
        (ed.bus_pocket, ed.fork_tool, ed.roundabout, ed.insert_crossing.on, ed.level.on, ed.busway.on, ed.stops.on, ed.poles.on) = (false, false, false, false, false, false, false, false);
        if ed.multi.on {
            ed.multi.on = false;
            ed.multi.stop();
        }
        ed.replan = true;
    } else if ed.flows.on && others(ed) && !ed.flows.others_were {
        ed.flows.on = false;
    }
    ed.flows.others_were = others(ed);
    if !ed.flows.on {
        return;
    }
    egui::Frame::new().inner_margin(Margin { left: 18, ..Default::default() }).show(ui, |ui| {
        check(ui, &mut ed.flows.on_through, tr("Go on through the junctions", "Go on through the junctions"));
        ui.label(RichText::new(tr("Blue: both ways. Orange: one way, as the arrow points", "Blue: both ways. Orange: one way, as the arrow points")).small().color(pal().text_dim));
    });
}
