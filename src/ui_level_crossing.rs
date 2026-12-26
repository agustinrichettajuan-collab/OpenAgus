//! The Roads tool's level crossing tool: a click where a road and a track cross lays barriers,
//! lights and panels there (see [`crate::level_crossing`]).

use egui::{Margin, RichText, Vec2};

use crate::editor::Editor;
use crate::i18n::tr;
use crate::icons::{self, Icon};
use crate::level_crossing::Kind;
use crate::theme::pal;
use crate::ui::{check, prop_row, Action};

pub fn options(ui: &mut egui::Ui, ed: &mut Editor, actions: &mut Vec<Action>) {
    let others = ed.bus_pocket || ed.fork_tool || ed.roundabout || ed.multi.on || ed.insert_crossing.on || ed.stops.on || ed.busway.on || ed.poles.on || ed.flows.on;
    let r = check(ui, &mut ed.level.on, icons::labelled(Icon::Tram, tr("Level crossing", "Железнодорожный переезд")));
    let r = r.on_hover_text(tr("Tick it, then press where a road and a track cross. The road comes up to the rails, panels are laid between them, and the lights and barriers work by themselves when a train comes. Press on one again to make it as set here; Del takes a selected one away", "Включите и нажмите там, где дорога пересекает путь. Дорога поднимается к рельсам, между ними укладываются плиты, а огни и шлагбаумы сами срабатывают при подходе поезда. Нажмите на готовый ещё раз, чтобы сделать его по этим настройкам; Del убирает выбранный"));
    if r.changed() && ed.level.on {
        (ed.bus_pocket, ed.fork_tool, ed.roundabout, ed.insert_crossing.on, ed.stops.on, ed.busway.on, ed.poles.on, ed.flows.on) = (false, false, false, false, false, false, false, false);
        if ed.multi.on {
            ed.multi.on = false;
            ed.multi.stop();
        }
        ed.replan = true;
    } else if ed.level.on && others && !ed.level.others_were {
        ed.level.on = false;
    }
    ed.level.others_were = ed.bus_pocket || ed.fork_tool || ed.roundabout || ed.multi.on || ed.insert_crossing.on || ed.stops.on || ed.busway.on || ed.poles.on || ed.flows.on;
    if !ed.level.on {
        return;
    }
    egui::Frame::new().inner_margin(Margin { left: 18, ..Default::default() }).show(ui, |ui| {
        let set = &mut ed.level.settings;
        egui::ComboBox::from_id_salt("level crossing").selected_text(set.kind.name()).show_ui(ui, |ui| {
            for k in Kind::ALL {
                ui.selectable_value(&mut set.kind, k, k.name());
            }
        });
        if set.kind != Kind::Cross {
            egui::Grid::new("level crossing numbers").num_columns(2).spacing(Vec2::new(6.0, 4.0)).show(ui, |ui| {
                prop_row(ui, tr("Train announced from", "Поезд замечен за"), |ui| {
                    ui.add(egui::DragValue::new(&mut set.ask).range(100.0..=1000.0).speed(5.0).suffix(" m")).on_hover_text(tr("How far before the crossing a train makes it close. A train at 90 km/h needs about 400 m; a slow one is waited for longer", "За сколько метров до переезда поезд его закрывает. Поезду на 90 км/ч нужно около 400 м; медленного ждут дольше"));
                });
                prop_row(ui, tr("Lights before the barrier", "Огни до шлагбаума"), |ui| {
                    ui.add(egui::DragValue::new(&mut set.warn).range(3.0..=20.0).speed(0.2).suffix(" s"));
                });
            });
            check(ui, &mut set.bell, tr("Bell", "Звонок"));
            if matches!(set.kind, Kind::Half | Kind::One) {
                check(ui, &mut set.both, tr("On both sides, in one-way streets too", "On both sides, in one-way streets too"));
            }
        }
        check(ui, &mut set.walkers, tr("Railings for those on foot", "Railings for those on foot")).on_hover_text(tr("Red and white railings on each footway, set so that who walks has to turn and look both ways, with a yellow strip before the track", "Red and white railings on each footway, set so that who walks has to turn and look both ways, with a yellow strip before the track"));
        if set.walkers {
            check(ui, &mut set.hut, tr("The guard's hut", "The guard's hut"));
        }
        check(ui, &mut set.level, tr("Bring the road to the rails", "Поднять дорогу к рельсам")).on_hover_text(tr("The road rises or sinks to the top of the rails over some metres before and after them", "Дорога поднимается или опускается к головке рельсов на нескольких метрах до и после них"));
        if let Some(why) = ed.level_crossing_problem() {
            ui.label(RichText::new(why).small().color(pal().error));
        }
        if ui.button(tr("Lay them all over the map", "Сделать по всей карте")).on_hover_text(tr("A level crossing like this wherever a road and a track cross on the ground. One undo takes them all away", "Такой переезд везде, где дорога и путь пересекаются на одном уровне. Одна отмена убирает все")).clicked() {
            actions.push(Action::LevelCrossings);
        }
    });
}
