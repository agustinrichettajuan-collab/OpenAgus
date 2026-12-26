use super::*;

/// The width a label takes in a panel 250 points wide.
fn width_in_panel(draw: impl Fn(&mut egui::Ui) -> egui::Response) -> f32 {
    let ctx = egui::Context::default();
    let mut w = 0.0;
    let _ = ctx.run_ui(Default::default(), |ui| {
        ui.scope(|ui| {
            ui.set_max_width(250.0);
            w = draw(ui).rect.width();
        });
    });
    w
}

#[test]
fn a_long_name_without_spaces_stays_in_its_panel() {
    let name = "&#1050;&#1091;&#1073;&#1080;&#1082;&#1050;&#1091;&#1073;&#1080;&#1082;&#1050;&#1091;&#1073;&#1080;&#1082;&#1050;&#1091;&#1073;&#1080;&#1082;";
    let wrapped = width_in_panel(|ui| long_label(ui, name, egui::TextStyle::Small, pal().text_strong));
    assert!(wrapped <= 251.0, "{wrapped}");
    // (a plain label overflows: that was the bug)
    let plain = width_in_panel(|ui| ui.label(name));
    assert!(plain > wrapped);
}

#[test]
fn a_long_name_is_cut_short_for_a_button() {
    assert_eq!(short("abc", 5), "abc");
    assert_eq!(short("abcdefgh", 5), "abcd…");
    assert_eq!(short("абвгдежз", 4).chars().count(), 4);
}

/// The clock is offered in Plain day too: ticking it there starts noon rather than
/// leaving a checkbox that lights nothing (it was offered under "At an hour" only).
#[test]
fn letting_time_run_in_plain_day_starts_an_hour() {
    let mut st = UiState::default();
    assert_eq!(st.daytime, None);
    let_time_run(&mut st, true);
    assert!(st.time_flows);
    assert_eq!(st.daytime, Some(12.0), "the sun has an hour to run from");
    // (stopping it keeps the hour where it stopped)
    let_time_run(&mut st, false);
    assert!(!st.time_flows);
    assert_eq!(st.daytime, Some(12.0));
    // (an hour already chosen is not moved)
    st.daytime = Some(18.5);
    let_time_run(&mut st, true);
    assert_eq!(st.daytime, Some(18.5));
    // (un-ticking never invents an hour)
    let mut plain = UiState::default();
    let_time_run(&mut plain, false);
    assert_eq!(plain.daytime, None);
    assert!(!plain.time_flows);
}

/// The clock starts as it always behaved: Plain day, stopped, and 1x - a speed that
/// changed nothing unless one chose it.
#[test]
fn the_clock_starts_stopped_at_the_normal_speed() {
    let st = UiState::default();
    assert_eq!(st.daytime, None);
    assert!(!st.time_flows);
    assert_eq!(st.time_speed, 1.0);
}

/// A tool's options over its list, `tall` points of them in a panel `h` high: the height left
/// for the list, after some frames with these events.
fn list_under(ctx: &egui::Context, tall: f32, h: f32, frames: Vec<Vec<egui::Event>>) -> f32 {
    let mut left = 0.0;
    for events in frames {
        let input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(300.0, h))), events, ..Default::default() };
        let _ = ctx.run_ui(input, |ui| {
            left_panel::options_above(ui, "test options", |ui| ui.allocate_space(egui::vec2(100.0, tall)));
            left = ui.available_height();
        });
    }
    left
}

#[test]
fn many_options_leave_room_for_the_list() {
    let ctx = egui::Context::default();
    let still = || vec![vec![], vec![], vec![]];
    // more of them than the window is high: the list still has its part, in a short one too
    let tall = list_under(&ctx, 2500.0, 900.0, still());
    assert!((300.0..450.0).contains(&tall), "{tall}");
    assert!(list_under(&ctx, 2500.0, 420.0, still()) > 100.0);
    // a few: the list has all the rest
    assert!(list_under(&ctx, 60.0, 900.0, still()) > 800.0);
    // the grip dragged up, and kept so
    list_under(&ctx, 2500.0, 900.0, still());
    let y = 900.0 - tall - 8.0;
    let at = |y: f32| egui::pos2(150.0, y);
    let press = |y: f32, pressed: bool| egui::Event::PointerButton { pos: at(y), button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
    let dragged = list_under(&ctx, 2500.0, 900.0, vec![vec![egui::Event::PointerMoved(at(y))], vec![press(y, true)], vec![egui::Event::PointerMoved(at(y - 100.0))], vec![egui::Event::PointerMoved(at(y - 150.0))], vec![press(y - 150.0, false)], vec![], vec![]]);
    assert!((dragged - tall - 150.0).abs() < 12.0, "{tall} {dragged}");
}

/// The Roads tool's panel with several of its tools open, to look at (`LOOK_OUT=dir`).
#[test]
fn roads_panel_to_look_at() {
    let Ok(out) = std::env::var("LOOK_OUT") else { return };
    crate::i18n::set(crate::i18n::from_code("es"));
    for (name, h) in [("roads_panel", 960), ("roads_panel_short", 620)] {
        let (mut st, mut ed, lib) = (UiState::default(), Editor::default(), Library::default());
        ed.set_tool(Tool::Roads);
        ed.poles.on = true;
        crate::editor::look_tests::look_ui(&format!("{out}/{name}.png"), 328, h, |ctx| {
            egui::Area::new(egui::Id::new("panel")).fixed_pos(egui::Pos2::ZERO).show(ctx, |ui| {
                ui.set_width(328.0);
                ui.set_height(h as f32);
                left_panel::tool_panel(ui, &mut st, &mut ed, &lib, &HashMap::new(), &mut Vec::new(), &HashMap::new(), &mut Vec::new(), &mut Vec::new());
            });
        });
    }
}

/// The start page and the About window, to look at (`LOOK_OUT=dir`).
#[test]
fn start_page_to_look_at() {
    let Ok(out) = std::env::var("LOOK_OUT") else { return };
    crate::i18n::set(crate::i18n::from_code("es"));
    for about in [false, true] {
        let mut st = UiState { about_open: about, ..Default::default() };
        crate::editor::look_tests::look_ui(&format!("{out}/start{}.png", if about { "_about" } else { "" }), 1366, 768, |ctx| {
            let mut ui = egui::Ui::new(ctx.clone(), egui::Id::new("whole"), egui::UiBuilder::new().max_rect(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1366.0, 768.0))));
            welcome(&mut ui, &mut st, &Prefs::default(), Some(std::path::Path::new("C:\\OMSI 2")), &mut Vec::new());
        });
    }
}
