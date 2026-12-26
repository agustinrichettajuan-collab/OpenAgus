//! The tools' panels as a city builder has them: along the bottom of the view, a bar with the
//! tools; over it, for the roads, the kinds of road and the tools in a row, what each has as cards
//! over them, and the settings that matter in a card at the left ([`super::dock_tools`] has the
//! same for the other tools). The map has the rest of the window. A button goes back to the panel at
//! the side, which has the one that comes here.

use super::*;
use crate::editor::bridges::Build;
use crate::editor::busway_tool::Place;
use crate::editor::road_swap::Reach;
use crate::editor::RoadMode;
use crate::level_crossing::Kind as Barrier;
use crate::pole_model::Kind as Post;
use crate::stop_model::Kind as Stop;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Tab {
    #[default]
    Favourites,
    Streets,
    Avenues,
    Paths,
    Tracks,
    Bridges,
    Boulevards,
    Junctions,
    Barriers,
    Stops,
    Poles,
    Ways,
    Swap,
}

impl Tab {
    const ALL: [Tab; 13] = [Tab::Favourites, Tab::Streets, Tab::Avenues, Tab::Paths, Tab::Tracks, Tab::Bridges, Tab::Boulevards, Tab::Junctions, Tab::Barriers, Tab::Stops, Tab::Poles, Tab::Ways, Tab::Swap];

    /// One with roads to choose, not a tool.
    fn shelf(self) -> bool {
        matches!(self, Tab::Favourites | Tab::Streets | Tab::Avenues | Tab::Paths | Tab::Tracks)
    }

    fn name(self) -> &'static str {
        match self {
            Tab::Favourites => tr("Favourites", "Избранное"),
            Tab::Streets => tr("Streets", "Streets"),
            Tab::Avenues => tr("Avenues", "Avenues"),
            Tab::Paths => tr("Walkways", "Walkways"),
            Tab::Tracks => tr("Tracks", "Tracks"),
            Tab::Bridges => tr("Bridges and tunnels", "Bridges and tunnels"),
            Tab::Boulevards => tr("Boulevards", "Boulevards"),
            Tab::Junctions => tr("Junctions", "Перекрёстки"),
            Tab::Barriers => tr("Barriers", "Barriers"),
            Tab::Stops => tr("Bus stops", "Остановки"),
            Tab::Poles => tr("Posts", "Posts"),
            Tab::Ways => tr("Directions", "Directions"),
            Tab::Swap => tr("Replace", "Замена"),
        }
    }

    fn icon(self) -> Icon {
        match self {
            Tab::Favourites => Icon::Star,
            Tab::Streets => Icon::Road,
            Tab::Avenues => Icon::Avenue,
            Tab::Paths => Icon::Footprint,
            Tab::Tracks => Icon::Tram,
            Tab::Bridges => Icon::Tunnel,
            Tab::Boulevards => Icon::Tree,
            Tab::Junctions => Icon::Roundabout,
            Tab::Barriers => Icon::Barrier,
            Tab::Stops => Icon::Bus,
            Tab::Poles => Icon::Light,
            Tab::Ways => Icon::BothWays,
            Tab::Swap => Icon::Swap,
        }
    }

    fn hint(self) -> &'static str {
        match self {
            Tab::Boulevards => tr("Choose one and click on a street", "Choose one and click on a street"),
            Tab::Barriers => tr("Click where a road crosses a track", "Click where a road crosses a track"),
            Tab::Poles => tr("Click on a side of a street", "Click on a side of a street"),
            Tab::Ways => tr("Click on a street to turn it", "Click on a street to turn it"),
            Tab::Stops => tr("Choose one and click on the side of the street", "Choose one and click on the side of the street"),
            Tab::Junctions => tr("Choose one and click on the map", "Choose one and click on the map"),
            Tab::Swap => tr("Choose the new road and click on the old one", "Choose the new road and click on the old one"),
            Tab::Bridges => tr("Choose one and draw: Page Up and Page Down change the height", "Choose one and draw: Page Up and Page Down change the height"),
            _ => tr("Click where it starts and where it ends", "Click where it starts and where it ends"),
        }
    }
}

/// The dock's own state.
pub struct Dock {
    /// Used in place of the panel at the side (kept in the settings).
    pub on: bool,
    /// The map's and the selection's properties are shown at the right all the same.
    pub sides: bool,
    tab: Tab,
    /// The roads tab last open: what a tool that is let go of goes back to.
    shelf: Tab,
    /// More rows of cards than one.
    pub(super) all: bool,
    /// Every setting of the tool, not only those that matter.
    more: bool,
    /// What it takes of the view, as drawn last.
    taken: Option<(egui::Rect, egui::Rect)>,
    /// The bar with the tools, as drawn last.
    bar: egui::Rect,
    /// Everything on the map is listed.
    pub(super) list: bool,
    /// The kind of object last open, and one picked off the map to bring in sight.
    pub(super) objects: super::dock_tools::Shelf,
    pub(super) reveal: Option<String>,
}

pub(super) const GAP: f32 = 14.0;
pub(super) const CARD: Vec2 = Vec2::new(150.0, 158.0);
pub(super) const SIDE: f32 = 228.0;

impl Default for Dock {
    fn default() -> Dock {
        Dock { on: false, sides: false, tab: Tab::default(), shelf: Tab::default(), all: false, more: false, taken: None, bar: egui::Rect::ZERO, list: false, objects: Default::default(), reveal: None }
    }
}

impl Dock {
    /// Whether the panel at the side gives way to it now.
    pub fn shown(&self, ed: &Editor) -> bool {
        self.on && ed.doc.is_some() && !ed.shape_drawing() && !ed.shape_editing() && !ed.mesh.as_ref().is_some_and(|m| m.editing)
    }

    /// The view without what the dock covers at its foot.
    pub fn free(&self, view: egui::Rect) -> egui::Rect {
        match self.taken {
            Some((dock, _)) if view.contains(dock.center()) => egui::Rect::from_min_max(egui::pos2(dock.left(), view.top()), egui::pos2(view.right(), dock.top())),
            _ => view,
        }
    }

    /// The tab the tool in hand is of.
    fn now(&mut self, ed: &Editor) -> Tab {
        let tool = if ed.swapping() {
            Some(Tab::Swap)
        } else if ed.level.on {
            Some(Tab::Barriers)
        } else if ed.poles.on {
            Some(Tab::Poles)
        } else if ed.flows.on {
            Some(Tab::Ways)
        } else if ed.boulevard.on {
            Some(Tab::Boulevards)
        } else if ed.busway.on || ed.stops.on || ed.bus_pocket {
            Some(Tab::Stops)
        } else if ed.roundabout || ed.fork_tool || ed.insert_crossing.on || ed.drawing_mode() == RoadMode::Grid {
            Some(Tab::Junctions)
        } else {
            None
        };
        self.tab = match (tool, self.tab) {
            (Some(t), _) => t,
            // (the tool was let go of, by a right click or a key)
            (None, Tab::Swap | Tab::Barriers | Tab::Poles | Tab::Ways | Tab::Boulevards) => self.shelf,
            (None, t) => t,
        };
        self.tab
    }

    /// A tab taken up: the tool of the one before let go of, its own in hand.
    fn go(&mut self, t: Tab, ed: &mut Editor) {
        if self.tab == t {
            return;
        }
        let_go(ed);
        self.tab = t;
        if t.shelf() {
            self.shelf = t;
        }
        match t {
            Tab::Barriers => ed.level.on = true,
            Tab::Poles => ed.poles.on = true,
            Tab::Ways => ed.flows.on = true,
            Tab::Boulevards => ed.boulevard.on = true,
            Tab::Swap => {
                if !ed.swapping() {
                    ed.toggle_swapping();
                }
            }
            _ => {}
        }
        ed.replan = true;
    }
}

/// Roads are drawn again, whatever tool was in hand.
fn let_go(ed: &mut Editor) {
    ed.road_tools_off();
    if matches!(ed.road_mode, RoadMode::Grid | RoadMode::Replace) {
        ed.set_road_mode(RoadMode::Auto);
    }
    ed.replan = true;
}

/// The button of the panel at the side that brings the dock, at the right of its head.
pub(super) fn switch(ui: &mut egui::Ui, dock: &mut Dock, top: f32) {
    let text = icons::labelled(Icon::DockBottom, tr("Game view", "Game view"));
    let w = 126.0;
    let at = egui::Rect::from_min_size(egui::pos2(ui.max_rect().right() - w - 6.0, top + 2.0), Vec2::new(w, 23.0));
    let r = ui.put(at, egui::Button::new(text).fill(pal().accent.gamma_multiply(0.35)).stroke(Stroke::new(1.0, pal().accent)));
    if r.on_hover_text(tr("The tools along the bottom with their pictures, as in a city builder, and the map in the rest of the window. A button there brings this panel back", "The tools along the bottom with their pictures, as in a city builder, and the map in the rest of the window. A button there brings this panel back")).clicked() {
        dock.on = true;
    }
}

pub(super) fn plate() -> Frame {
    let p = pal();
    let shade = egui::epaint::Shadow { offset: [0, 6], blur: 22, spread: 0, color: Color32::from_black_alpha(if p.light { 60 } else { 120 }) };
    Frame::new().fill(p.panel.gamma_multiply(0.965)).stroke(Stroke::new(1.0, p.border)).corner_radius(CornerRadius::same(12)).shadow(shade)
}

/// A pill over the dock: a button with a word.
pub(super) fn pill(ui: &mut egui::Ui, icon: Icon, text: &str, on: bool) -> egui::Response {
    ui.add(egui::Button::new(icons::labelled(icon, text)).selected(on).min_size(Vec2::new(0.0, 32.0)).corner_radius(CornerRadius::same(8)))
}

/// A switch with its name at its left.
fn switch_row(ui: &mut egui::Ui, on: &mut bool, name: &str) -> egui::Response {
    let p = pal();
    let w = ui.available_width();
    let text = ui.painter().layout(name.to_string(), egui::FontId::proportional(12.5), p.text, w - 42.0);
    let (rect, mut r) = ui.allocate_exact_size(Vec2::new(w, text.size().y.max(18.0) + 6.0), Sense::click());
    if r.clicked() {
        *on = !*on;
        r.mark_changed();
    }
    let t = ui.ctx().animate_bool(r.id, *on);
    let back = egui::Rect::from_center_size(egui::pos2(rect.right() - 17.0, rect.center().y), Vec2::new(32.0, 17.0));
    let paint = ui.painter();
    paint.galley(egui::pos2(rect.left(), rect.center().y - text.size().y * 0.5), text, p.text);
    paint.rect_filled(back, CornerRadius::same(9), p.widget_active.lerp_to_gamma(p.accent, t));
    paint.circle_filled(egui::pos2(egui::lerp(back.left() + 8.5..=back.right() - 8.5, t), back.center().y), 6.5, Color32::WHITE);
    if r.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    r
}

/// A number with a button on each side.
fn stepper(ui: &mut egui::Ui, v: &mut f64, by: f64, range: std::ops::RangeInclusive<f64>, unit: &str, decimals: usize) -> bool {
    let was = *v;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 5.0;
        let b = |ui: &mut egui::Ui, i: Icon| ui.add(egui::Button::new(i.text(18.0)).min_size(Vec2::new(36.0, 32.0)).corner_radius(CornerRadius::same(7))).clicked();
        if b(ui, Icon::Remove) { *v -= by }
        let w = (ui.available_width() - 41.0).max(50.0);
        ui.add_sized(Vec2::new(w, 32.0), egui::DragValue::new(v).speed(by * 0.1).range(range.clone()).suffix(unit).fixed_decimals(decimals));
        if b(ui, Icon::Add) { *v += by }
    });
    *v = v.clamp(*range.start(), *range.end());
    (*v - was).abs() > 1e-9
}

fn caption(ui: &mut egui::Ui, text: &str) {
    ui.label(RichText::new(text).small().color(pal().text_dim));
}

/// A card: a picture, a name, what more there is to say.
#[allow(clippy::too_many_arguments)]
fn card(ui: &mut egui::Ui, rect: egui::Rect, id: Id, on: bool, name: &str, sub: &str, star: bool, picture: impl FnOnce(&egui::Painter, egui::Rect)) -> egui::Response {
    let r = ui.interact(rect, id, Sense::click());
    if !ui.is_rect_visible(rect) {
        return r;
    }
    let p = pal();
    let paint = ui.painter_at(rect.expand(1.0));
    let fill = if on { p.header.lerp_to_gamma(p.accent, 0.14) } else if r.hovered() { p.hover } else { p.header };
    paint.rect(rect, CornerRadius::same(9), fill, Stroke::new(if on { 1.6 } else { 1.0 }, if on { p.accent } else if r.hovered() { p.widget_stroke_hover } else { p.border }), egui::StrokeKind::Inside);
    let pic = egui::Rect::from_min_size(rect.min + Vec2::splat(7.0), Vec2::new(rect.width() - 14.0, rect.height() - 14.0 - 54.0));
    paint.rect_filled(pic, CornerRadius::same(6), Color32::from_rgb(56, 60, 68));
    picture(&ui.painter_at(pic), pic);
    let mut job = egui::text::LayoutJob::simple(name.to_string(), egui::FontId::proportional(12.5), p.text_strong, rect.width() - 14.0);
    job.wrap.max_rows = 2;
    // (names of road types are often one long word)
    job.wrap.break_anywhere = !name.contains(' ');
    let g = paint.layout_job(job);
    paint.galley(egui::pos2(rect.left() + 7.0, pic.bottom() + 4.0), g, p.text_strong);
    let mut job = egui::text::LayoutJob::simple(sub.to_string(), egui::FontId::proportional(11.0), p.text_dim, rect.width() - 14.0);
    job.wrap.max_rows = 1;
    let g = paint.layout_job(job);
    paint.galley(egui::pos2(rect.left() + 7.0, rect.bottom() - 6.0 - g.size().y), g, p.text_dim);
    if star {
        icons::paint(&paint, Icon::Star, pic.right_top() + Vec2::new(-11.0, 11.0), 16.0, p.accent);
    }
    if r.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    r
}

/// The cards of a tool, one after another; which was pressed.
pub(super) fn cards(ui: &mut egui::Ui, salt: &str, list: &[(String, String, bool, Picture)]) -> Option<usize> {
    row(ui, salt, list, false).0
}

/// [`cards`] that may be dragged onto the map; which was pressed, and which is taken away.
pub(super) fn cards_to_drag(ui: &mut egui::Ui, salt: &str, list: &[(String, String, bool, Picture)]) -> (Option<usize>, Option<usize>) {
    row(ui, salt, list, true)
}

fn row(ui: &mut egui::Ui, salt: &str, list: &[(String, String, bool, Picture)], drag: bool) -> (Option<usize>, Option<usize>) {
    let (mut hit, mut taken) = (None, None);
    ui.style_mut().always_scroll_the_only_direction = true;
    egui::ScrollArea::horizontal().id_salt(("dock cards", salt)).auto_shrink([false, true]).show(ui, |ui| {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 9.0;
            for (i, (name, sub, on, picture)) in list.iter().enumerate() {
                let (rect, _) = ui.allocate_exact_size(CARD, Sense::hover());
                let id = ui.id().with((salt, i));
                if card(ui, rect, id, *on, name, sub, false, |p, r| picture.paint(p, r)).on_hover_text(name).clicked() {
                    hit = Some(i);
                }
                if drag && ui.interact(rect, id.with("drag"), Sense::drag()).drag_started() { taken = Some(i) }
            }
        });
    });
    (hit, taken)
}

/// A card of something installed, with its own picture.
#[allow(clippy::too_many_arguments)]
pub(super) fn asset_card(ui: &mut egui::Ui, rect: egui::Rect, a: &crate::library::Asset, on: bool, sub: &str, starred: bool, thumbs: &HashMap<String, Option<Thumb>>, wanted: &mut Vec<(String, bool)>) -> egui::Response {
    let thumb = thumbs.get(&a.rel.to_lowercase());
    if thumb.is_none() && ui.is_rect_visible(rect) { wanted.push((a.rel.clone(), a.kind == Kind::Spline)) }
    card(ui, rect, Id::new(("dock road", &a.rel)), on, &a.name, sub, starred, |p, pic| match thumb {
        Some(Some(t)) => {
            // (the whole of it, as large as the place is high)
            let side = pic.height().max(pic.width() * if a.kind == Kind::Spline { 0.86 } else { 0.0 });
            let at = egui::Rect::from_center_size(pic.center(), Vec2::splat(side));
            p.image(t.id, at, egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1.0, 1.0)), Color32::WHITE);
        }
        _ if a.kind == Kind::Spline && a.category != Category::Technical => Picture::Road(a.lanes.0.max(1)).paint(p, pic),
        _ => Picture::Icon(a.category.icon()).paint(p, pic),
    })
}

/// The dock over the view, where it is used.
#[allow(clippy::too_many_arguments)]
pub(super) fn show(ctx: &egui::Context, view: egui::Rect, st: &mut UiState, ed: &mut Editor, lib: &Library, thumbs: &HashMap<String, Option<Thumb>>, wanted: &mut Vec<(String, bool)>, swatches: &HashMap<String, egui::TextureHandle>, wanted_swatches: &mut Vec<String>, actions: &mut Vec<Action>) {
    use super::dock_tools as more;
    if !st.dock.shown(ed) || !view.is_positive() {
        st.dock.taken = None;
        return;
    }
    let roads = ed.tool == Tool::Roads;
    let tab = if roads { st.dock.now(ed) } else { st.dock.tab };
    let mini = st.minimap.room(view);
    // (the overview keeps its corner; in a narrow window it goes under the dock's right end)
    let right = if view.width() > 980.0 { mini.x } else { 0.0 };
    let bar = more::bar(ctx, view, st, ed, right);
    st.dock.bar = bar;
    // (it may have been left, or another tool taken up)
    if !st.dock.on {
        st.dock.taken = None;
        return;
    }
    if ed.tool == Tool::Select {
        st.dock.taken = Some((bar, egui::Rect::ZERO));
        return;
    }
    if (ed.tool == Tool::Roads) != roads {
        ctx.request_repaint();
        return;
    }
    // (the settings of some tools are wider: the dock makes room for them)
    let left = st.dock.taken.map_or(SIDE, |t| t.1.width()).max(more::wide(ed.tool)) + GAP;
    let room = view.width() - left - right - GAP * 2.0;
    let width = room.clamp(420.0, 1480.0);
    let x = view.left() + GAP + left + ((room - width) * 0.5).max(0.0);
    let shelf = if roads { tab.shelf() || tab == Tab::Swap } else { ed.tool == Tool::Logic || ed.tool == Tool::Objects && st.dock.objects != more::Shelf::Shapes };
    let rows = if st.dock.all && shelf { (((view.height() * 0.56) / (CARD.y + 9.0)).floor() as usize).clamp(1, 4) } else { 1 };
    let foot = bar.top() - 8.0;
    let low = view.height() < 520.0;

    let main = egui::Area::new(Id::new("roads dock")).pivot(egui::Align2::LEFT_BOTTOM).fixed_pos(egui::pos2(x, foot)).order(egui::Order::Middle).constrain(false).show(ctx, |ui| {
        ui.set_width(width);
        ui.spacing_mut().item_spacing.y = 8.0;
        if roads { heads(ui, st, ed, lib, tab, actions) } else { more::heads(ui, st, ed, lib, actions) }
        plate().show(ui, |ui| {
            ui.set_width(width);
            ui.spacing_mut().item_spacing.y = 0.0;
            if !low {
                Frame::new().inner_margin(Margin { left: 12, right: 12, top: 12, bottom: 8 }).show(ui, |ui| {
                    let h = rows as f32 * CARD.y + (rows - 1) as f32 * 9.0 + 8.0;
                    ui.set_height(h);
                    ui.set_width(width - 24.0);
                    if roads { body(ui, st, ed, lib, thumbs, wanted, tab, rows, actions) } else { more::body(ui, st, ed, lib, thumbs, wanted, swatches, wanted_swatches, rows, actions) }
                });
                if roads || more::has_tabs(ed.tool) {
                    let y = ui.cursor().top();
                    ui.painter().hline(ui.max_rect().x_range(), y, Stroke::new(1.0, pal().border));
                }
            }
            if roads { tabs(ui, st, ed, tab, width) } else { more::tabs(ui, st, ed, width) }
        });
    }).response.rect;

    let side = egui::Area::new(Id::new("roads dock settings")).pivot(egui::Align2::LEFT_BOTTOM).fixed_pos(egui::pos2(view.left() + GAP, foot)).order(egui::Order::Middle).constrain(false).show(ctx, |ui| {
        let wide = if !roads { more::wide(ed.tool) } else if st.dock.more { SIDE + 90.0 } else { SIDE };
        plate().inner_margin(Margin::same(12)).show(ui, |ui| {
            let high = (foot - view.top() - GAP * 2.0 - 30.0).max(120.0);
            ui.set_width(wide - 24.0);
            ui.set_max_width(wide - 24.0);
            // (the card is only as high as what it holds was, unless told)
            ui.set_max_height(high);
            egui::ScrollArea::vertical().id_salt(("dock settings", st.dock.more, tab as u8, ed.tool as u8)).max_height(high).min_scrolled_height(high).auto_shrink([false, true]).show(ui, |ui| {
                ui.set_max_width(ui.available_width());
                ui.spacing_mut().slider_width = 90.0;
                if roads { settings(ui, st, ed, lib, tab, actions) } else { more::settings(ui, st, ed, lib, swatches, wanted_swatches, actions) }
            });
        });
    }).response.rect;
    st.dock.taken = Some((main, side));
}

/// The row over the cards: the search, the dropper, what is being built with; what a tool wants;
/// and the way back to the panel at the side.
fn heads(ui: &mut egui::Ui, st: &mut UiState, ed: &mut Editor, lib: &Library, tab: Tab, actions: &mut Vec<Action>) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 7.0;
        let shelf = tab.shelf() || matches!(tab, Tab::Swap | Tab::Bridges);
        let narrow = ui.available_width() < 1160.0;
        plate().corner_radius(CornerRadius::same(9)).inner_margin(Margin::symmetric(10, 0)).show(ui, |ui| {
            ui.set_min_height(32.0);
            if tab.shelf() || tab == Tab::Swap {
                ui.label(Icon::Search.text(17.0).color(pal().text_dim));
                let n = lib.filter(Kind::Spline, None, "").count();
                ui.add(egui::TextEdit::singleline(&mut st.search).desired_width(if narrow { 110.0 } else { 190.0 }).hint_text(format!("{} {n}", tr("Search among", "Search among"))).frame(Frame::NONE));
                if !st.search.is_empty() && icons::button(ui, Icon::Close, tr("Clear", "Сброс")).clicked() {
                    st.search.clear();
                }
            } else {
                ui.label(RichText::new(tab.hint()).color(pal().text));
            }
        });
        if shelf {
            let armed = ed.sample == Some(Sample::Spline);
            if pill(ui, Icon::Dropper, if narrow { "" } else { tr("Copy one of the map", "Copy one of the map") }, armed).on_hover_text(tr("Click a spline in the view", "Щёлкните сплайн в виде")).clicked() {
                ed.sample = if armed { None } else { Some(Sample::Spline) };
                ed.sample_browser = false;
            }
            if let (Some(rel), false) = (ed.road_type.clone(), narrow) {
                let name = lib.find(&rel).map(|a| a.name.clone()).unwrap_or(rel);
                let name: String = if name.chars().count() > 34 { name.chars().take(33).chain(['…']).collect() } else { name };
                plate().corner_radius(CornerRadius::same(9)).inner_margin(Margin::symmetric(10, 0)).show(ui, |ui| {
                    ui.set_min_height(32.0);
                    ui.label(RichText::new(tr("Building with:", "Строится:")).color(pal().text_dim));
                    ui.label(RichText::new(name).strong().color(pal().text_strong));
                });
            }
        }
        if matches!(tab, Tab::Favourites | Tab::Streets | Tab::Avenues) && pill(ui, Icon::Satellite, if narrow { "" } else { tr("Streets of a zone", "Streets of a zone") }, false).on_hover_text(tr("Mark a rectangle and make its real streets, measured on the satellite picture", "Mark a rectangle and make its real streets, measured on the satellite picture")).clicked() {
            actions.push(Action::ZoneStreets);
        }
        if tab == Tab::Barriers && pill(ui, Icon::Barrier, tr("Lay them all over the map", "Сделать по всей карте"), false).on_hover_text(tr("A level crossing like this wherever a road and a track cross on the ground. One undo takes them all away", "Такой переезд везде, где дорога и путь пересекаются на одном уровне. Одна отмена убирает все")).clicked() {
            actions.push(Action::LevelCrossings);
        }
    });
}

/// The kinds of road and the tools, along the foot.
fn tabs(ui: &mut egui::Ui, st: &mut UiState, ed: &mut Editor, now: Tab, width: f32) {
    let list: Vec<_> = Tab::ALL.into_iter().map(|t| (t.icon(), t.name(), t == now)).collect();
    if let Some(i) = super::dock_tools::tab_row(ui, "dock tab", width, &list, Some(5)) {
        st.dock.go(Tab::ALL[i], ed);
    }
}

/// What the tab has: its roads, or its tool's kinds.
#[allow(clippy::too_many_arguments)]
fn body(ui: &mut egui::Ui, st: &mut UiState, ed: &mut Editor, lib: &Library, thumbs: &HashMap<String, Option<Thumb>>, wanted: &mut Vec<(String, bool)>, tab: Tab, rows: usize, actions: &mut Vec<Action>) {
    let s = |a: &str| a.to_string();
    match tab {
        Tab::Barriers => {
            let about = |k: Barrier| match k {
                Barrier::Half => tr("An arm for each way", "An arm for each way"),
                Barrier::One => tr("One arm, all of the road", "One arm, all of the road"),
                Barrier::Full => tr("Shuts all of the road", "Shuts all of the road"),
                Barrier::Lights => tr("No arm", "No arm"),
                Barrier::Cross => tr("No lights", "No lights"),
            };
            let list: Vec<_> = Barrier::ALL.into_iter().map(|k| (s(k.name()), s(about(k)), ed.level.settings.kind == k, Picture::Barrier(k))).collect();
            if let Some(i) = cards(ui, "barriers", &list) {
                ed.level.settings.kind = Barrier::ALL[i];
                ed.replan = true;
            }
        }
        Tab::Poles => {
            let list: Vec<_> = Post::ALL.into_iter().map(|k| (s(k.name()), format!("{:.0} m", k.usual().0), ed.poles.settings.kind == k, Picture::Post(k))).collect();
            if let Some(i) = cards(ui, "posts", &list) {
                if ed.poles.settings.kind != Post::ALL[i] { ed.poles.settings.choose(Post::ALL[i]) }
                ed.replan = true;
            }
        }
        Tab::Boulevards => {
            use crate::boulevard::{Look, Paint, Top};
            let room = ed.boulevard.look.room;
            use crate::editor::boulevard_tool::Does;
            let of = |width: f64, top: Top, paint: Paint, border: f64| Look { width, top, paint, border, room };
            let ready = [
                (tr("Thin, of cement", "Thin, of cement"), of(0.6, Top::Concrete, Paint::Plain, 0.15)),
                (tr("Thin, grass in its middle", "Thin, grass in its middle"), of(1.2, Top::Grass, Paint::Plain, 0.3)),
                (tr("With grass", "With grass"), of(3.0, Top::Grass, Paint::Plain, 0.15)),
                (tr("Wide, with grass", "Wide, with grass"), of(6.0, Top::Grass, Paint::Plain, 0.15)),
                (tr("With paving slabs", "With paving slabs"), of(3.0, Top::Paving, Paint::Yellow, 0.15)),
                (tr("Wide, for a bus stop", "Wide, for a bus stop"), of(4.5, Top::Brick, Paint::Yellow, 0.15)),
            ];
            let (does, look) = (ed.boulevard.does, ed.boulevard.look);
            let mut list: Vec<_> = ready.iter().map(|(n, l)| (s(n), format!("{:.1} m · {}", l.width, l.top.name()), does == Does::Lay && look.top == l.top && (look.width - l.width).abs() < 0.05 && (look.border - l.border).abs() < 0.01, Picture::Boulevard(l.top, l.paint, l.width as f32))).collect();
            list.push((s(tr("Lane for turning left", "Lane for turning left")), s(tr("With its traffic light", "With its traffic light")), does == Does::Turn, Picture::Turn));
            list.push((s(tr("Fill where a road splits", "Fill where a road splits")), s(tr("Click between the two roads", "Click between the two roads")), does == Does::Fill, Picture::Split));
            list.push((s(tr("Take it out", "Take it out")), s(tr("The street as it was", "The street as it was")), does == Does::Remove, Picture::Icon(Icon::Delete)));
            if let Some(i) = cards(ui, "boulevards", &list) {
                match ready.get(i) {
                    Some((_, l)) => (ed.boulevard.does, ed.boulevard.look) = (Does::Lay, *l),
                    None => ed.boulevard.does = [Does::Turn, Does::Fill, Does::Remove][(i - ready.len()).min(2)],
                }
            }
        }
        Tab::Ways => {
            let on = ed.flows.on_through;
            let list = [
                (s(tr("From junction to junction", "From junction to junction")), s(tr("One block at a click", "One block at a click")), !on, Picture::Way(false)),
                (s(tr("The whole street", "The whole street")), s(tr("On through the junctions", "On through the junctions")), on, Picture::Way(true)),
            ];
            if let Some(i) = cards(ui, "ways", &list) { ed.flows.on_through = i == 1 }
        }
        Tab::Stops => {
            let stop = |k: Stop| ed.stops.on && ed.stops.settings.kind == k;
            let mut list: Vec<_> = Stop::ALL.into_iter().map(|k| (s(k.name()), s(tr("Beside the street", "Beside the street")), stop(k), Picture::Stop(k))).collect();
            list.push((s(tr("Bus bay", "Bus bay")), s(tr("Cut into the footway", "Cut into the footway")), ed.bus_pocket, Picture::Bay));
            list.extend(Place::ALL.into_iter().map(|p| (s(p.name()), s(tr("Bus corridor", "Bus corridor")), ed.busway.on && ed.busway.settings.place == p, Picture::Station(p))));
            if let Some(i) = cards(ui, "stops", &list) {
                let_go(ed);
                let n = Stop::ALL.len();
                if i < n {
                    let k = Stop::ALL[i];
                    if let (Some(t), true) = (k.usual(), ed.stops.settings.kind != k) { ed.stops.settings.tint = t }
                    (ed.stops.on, ed.stops.settings.kind) = (true, k);
                } else if i == n {
                    ed.bus_pocket = true;
                } else {
                    (ed.busway.on, ed.busway.settings.place) = (true, Place::ALL[i - n - 1]);
                }
            }
        }
        Tab::Junctions => {
            use crate::fork::Shape;
            let fork = |f: Shape| ed.fork_tool && ed.fork.shape == f;
            let list = [
                (s(tr("Roundabout", "Roundabout")), s(tr("Centre, then the ring", "Centre, then the ring")), ed.roundabout && !ed.ring_oval, Picture::Ring(false)),
                (s(tr("Oval roundabout", "Oval roundabout")), s(tr("Centre, tip, side", "Centre, tip, side")), ed.roundabout && ed.ring_oval, Picture::Ring(true)),
                (s(tr("City blocks", "Кварталы")), s(tr("Streets and junctions at once", "Streets and junctions at once")), ed.drawing_mode() == RoadMode::Grid, Picture::Blocks),
                (s(tr("Fork in a Y", "Fork in a Y")), s(tr("On a road's free end", "On a road's free end")), fork(Shape::Y), Picture::Fork(0)),
                (s(tr("Exit right", "Съезд вправо")), s(tr("On a road's free end", "On a road's free end")), fork(Shape::ExitRight), Picture::Fork(1)),
                (s(tr("Exit left", "Съезд влево")), s(tr("On a road's free end", "On a road's free end")), fork(Shape::ExitLeft), Picture::Fork(-1)),
                (s(tr("Zebra crossing", "Zebra crossing")), s(tr("In the middle of a street", "In the middle of a street")), ed.insert_crossing.on, Picture::Zebra),
                (s(tr("Complex junction editor…", "Редактор сложных перекрёстков…")), s(tr("Made to measure", "Made to measure")), false, Picture::Icon(Icon::Junction)),
                (s(tr("Road types and junctions…", "Типы дорог и перекрёстки…")), String::new(), false, Picture::Icon(Icon::Road)),
            ];
            if let Some(i) = cards(ui, "junctions", &list) {
                match i {
                    7 => actions.push(Action::ComplexJunctions),
                    8 => actions.push(Action::RoadTypes),
                    _ => {
                        let_go(ed);
                        match i {
                            0 | 1 => (ed.roundabout, ed.ring_oval) = (true, i == 1),
                            2 => ed.set_road_mode(RoadMode::Grid),
                            6 => ed.insert_crossing.on = true,
                            _ => (ed.fork_tool, ed.fork.shape) = (true, [Shape::Y, Shape::ExitRight, Shape::ExitLeft][i - 3]),
                        }
                    }
                }
            }
        }
        Tab::Bridges => {
            use crate::bridge::Style;
            let (up, now) = (ed.bridges.raise, ed.bridges.style);
            let mut list = vec![
                (s(tr("On the ground", "On the ground")), s("0 m"), up.abs() < 0.05, Picture::Level(0)),
                (s(tr("Underpass", "Underpass")), s(tr("Between walls, open above", "Between walls, open above")), up < -0.05 && -up < ed.bridges.deep, Picture::Level(-1)),
                (s(tr("Tunnel", "Тоннель")), s(tr("Deep, with its lights", "Deep, with its lights")), -up >= ed.bridges.deep, Picture::Level(-2)),
            ];
            list.extend(Style::ALL.into_iter().map(|b| (s(b.name()), s(tr("Bridge", "Мост")), up > 0.05 && now == b, Picture::Bridge(b))));
            if let Some(i) = cards(ui, "bridges", &list) {
                match i {
                    0 => ed.bridges.raise = 0.0,
                    1 => ed.bridges.raise = -5.8f64.min(ed.bridges.deep - 0.2),
                    2 => ed.bridges.raise = -(ed.bridges.deep + 2.0).max(8.5),
                    _ => {
                        ed.bridges.style = Style::ALL[i - 3];
                        if ed.bridges.raise < 1.0 { ed.bridges.raise = 6.5 }
                    }
                }
                if matches!(ed.bridges.build, Build::Bare | Build::Embankment) { ed.bridges.build = Build::Auto }
                ed.replan = true;
            }
        }
        _ => shelf(ui, st, ed, lib, thumbs, wanted, tab, rows, actions),
    }
}

/// Whether a road is of a tab. An avenue is one of four lanes or more, or called so.
fn of_tab(tab: Tab, a: &crate::library::Asset) -> bool {
    let avenue = || a.lanes.0 >= 4 || { let n = a.name.to_lowercase(); n.contains("aven") || n.starts_with("av ") || n.starts_with("av.") || n.contains("boulevard") || n.contains("autopista") };
    match tab {
        Tab::Streets => a.category == Category::Roads && !avenue(),
        Tab::Avenues => a.category == Category::Roads && avenue(),
        Tab::Paths => a.category == Category::Paths,
        Tab::Tracks => a.category == Category::Tracks,
        _ => a.category != Category::Technical,
    }
}

/// The roads of a tab, as cards: only those in sight are drawn, however many there are.
#[allow(clippy::too_many_arguments)]
fn shelf(ui: &mut egui::Ui, st: &mut UiState, ed: &mut Editor, lib: &Library, thumbs: &HashMap<String, Option<Thumb>>, wanted: &mut Vec<(String, bool)>, tab: Tab, rows: usize, actions: &mut Vec<Action>) {
    let searching = !st.search.trim().is_empty();
    let items: Vec<&crate::library::Asset> = if searching {
        lib.filter(Kind::Spline, None, &st.search).filter(|a| a.category != Category::Technical).collect()
    } else if matches!(tab, Tab::Favourites | Tab::Swap) {
        // (those starred, then those used lately)
        let mut v: Vec<&crate::library::Asset> = Vec::new();
        for r in st.favourites.iter().chain(&st.recent_assets) {
            if let Some(a) = lib.find(r).filter(|a| a.kind == Kind::Spline && !v.iter().any(|b| std::ptr::eq(*b, *a))) { v.push(a) }
        }
        v
    } else {
        lib.filter(Kind::Spline, None, "").filter(|a| of_tab(tab, a)).collect()
    };
    // (the road picked off the map: its card is brought in sight)
    let reveal = match &ed.reveal {
        Some((rel, false)) if lib.find(rel).is_some_and(|a| a.kind == Kind::Spline) => { let r = rel.clone(); ed.reveal = None; Some(r) }
        _ => None,
    };
    if items.is_empty() {
        let why = if lib.scanning {
            tr("Reading the content of OMSI 2…", "Читается контент OMSI 2…")
        } else if searching {
            tr("Nothing found: try fewer letters", "Nothing found: try fewer letters")
        } else if matches!(tab, Tab::Favourites | Tab::Swap) {
            tr("The roads you star (right click on one) and those you used lately are kept here. Choose one in Streets or Avenues, or copy one of the map", "The roads you star (right click on one) and those you used lately are kept here. Choose one in Streets or Avenues, or copy one of the map")
        } else {
            tr("Nothing of this kind is installed", "Nothing of this kind is installed")
        };
        ui.centered_and_justified(|ui| ui.label(RichText::new(why).color(pal().text_dim)));
        return;
    }
    let mut one = |ui: &mut egui::Ui, rect: egui::Rect, a: &crate::library::Asset| {
        let on = ed.road_type.as_deref().is_some_and(|r| r.eq_ignore_ascii_case(&a.rel));
        let starred = st.favourites.iter().any(|f| f.eq_ignore_ascii_case(&a.rel));
        let mut sub = if a.lanes.0 > 0 { format!("{} {}", a.lanes.0, if a.lanes.0 == 1 { tr("lane", "lane") } else { tr("lanes", "lanes") }) } else { a.category.label().to_string() };
        if a.half_width > 0.5 { sub.push_str(&format!(" · {:.0} m", a.half_width * 2.0)) }
        let r = asset_card(ui, rect, a, on, &sub, starred, thumbs, wanted);
        if r.hovered() { st.status_help = Some(format!("{} · {}", a.rel, tr("right-click: star it", "правый клик: в избранное"))) }
        r.context_menu(|ui| {
            if ui.button(icons::labelled(Icon::Star, if starred { tr("Remove from favourites", "Убрать из избранного") } else { tr("Add to favourites", "Добавить в избранное") })).clicked() {
                actions.push(Action::ToggleFavourite(a.rel.clone()));
                ui.close();
            }
            if ui.button(icons::labelled(Icon::Profile, tr("Edit in spline editor…", "Править в редакторе сплайнов…"))).clicked() {
                actions.push(Action::SplineEditor(Some(a.rel.clone())));
                ui.close();
            }
        });
        if r.clicked() {
            actions.push(Action::UsedAsset(a.rel.clone()));
            ed.road_type = Some(a.rel.clone());
            ed.replan = true;
        }
    };
    let index = reveal.and_then(|r| items.iter().position(|a| a.rel.eq_ignore_ascii_case(&r)));
    if grid(ui, &items, rows, Id::new(("dock shelf", tab as u8, searching)), index, &mut one) { st.dock.all = !st.dock.all }
}

/// Cards of what is installed, in a row or in several: only those in sight are drawn. `index`: one
/// to bring in sight. Whether the button for more or fewer of them was pressed.
pub(super) fn grid(ui: &mut egui::Ui, items: &[&crate::library::Asset], rows: usize, id: Id, index: Option<usize>, one: &mut dyn FnMut(&mut egui::Ui, egui::Rect, &crate::library::Asset)) -> bool {
    let left = 96.0;
    let row_h = CARD.y + 9.0;
    let col_w = CARD.x + 9.0;
    let whole = ui.max_rect();
    let strip = egui::Rect::from_min_max(whole.min, egui::pos2(whole.right() - left, whole.bottom()));
    ui.scope_builder(egui::UiBuilder::new().max_rect(strip), |ui| {
        ui.set_clip_rect(strip.expand(2.0).intersect(ui.clip_rect()));
        if rows <= 1 {
            ui.style_mut().always_scroll_the_only_direction = true;
            let mut area = egui::ScrollArea::horizontal().id_salt(id).auto_shrink([false, false]);
            if let Some(i) = index { area = area.horizontal_scroll_offset((i as f32 - 1.0).max(0.0) * col_w) }
            area.show_viewport(ui, |ui, v| {
                let n = items.len();
                let (rect, _) = ui.allocate_exact_size(Vec2::new(n as f32 * col_w, CARD.y), Sense::hover());
                let (a, b) = ((v.left() / col_w).floor().max(0.0) as usize, ((v.right() / col_w).ceil().max(0.0) as usize).min(n));
                for i in a..b { one(ui, egui::Rect::from_min_size(rect.min + Vec2::new(i as f32 * col_w, 0.0), CARD), items[i]) }
            });
        } else {
            let cols = ((strip.width() / col_w).floor() as usize).max(1);
            let lines = items.len().div_ceil(cols);
            let mut area = egui::ScrollArea::vertical().id_salt(id.with("all")).auto_shrink([false, false]);
            if let Some(i) = index { area = area.vertical_scroll_offset((i / cols) as f32 * row_h) }
            area.show_viewport(ui, |ui, v| {
                let (rect, _) = ui.allocate_exact_size(Vec2::new(strip.width() - 14.0, lines as f32 * row_h), Sense::hover());
                let (a, b) = ((v.top() / row_h).floor().max(0.0) as usize, ((v.bottom() / row_h).ceil().max(0.0) as usize).min(lines));
                for line in a..b {
                    for c in 0..cols {
                        if let Some(it) = items.get(line * cols + c) { one(ui, egui::Rect::from_min_size(rect.min + Vec2::new(c as f32 * col_w, line as f32 * row_h), CARD), it) }
                    }
                }
            });
        }
    });
    // all of them, or one row
    let at = egui::Rect::from_min_max(egui::pos2(whole.right() - left + 10.0, whole.top()), egui::pos2(whole.right(), whole.top() + CARD.y * rows as f32 + 9.0 * (rows - 1) as f32));
    let r = ui.interact(at, id.with("more"), Sense::click());
    let p = pal();
    ui.painter().rect(at, CornerRadius::same(9), if r.hovered() { p.hover } else { p.header }, Stroke::new(1.0, p.border), egui::StrokeKind::Inside);
    let open = rows > 1;
    icons::paint(ui.painter(), if open { Icon::ExpandMore } else { Icon::ExpandLess }, at.center() - Vec2::new(0.0, 14.0), 26.0, p.text);
    ui.painter().text(at.center() + Vec2::new(0.0, 10.0), egui::Align2::CENTER_CENTER, if open { tr("Fewer", "Fewer") } else { tr("See all", "See all") }, egui::FontId::proportional(12.0), p.text);
    ui.painter().text(at.center() + Vec2::new(0.0, 26.0), egui::Align2::CENTER_CENTER, items.len().to_string(), egui::FontId::proportional(11.0), p.text_dim);
    r.clicked()
}

/// The card at the left: the settings that matter of what is in hand, or all of them.
fn settings(ui: &mut egui::Ui, st: &mut UiState, ed: &mut Editor, lib: &Library, tab: Tab, actions: &mut Vec<Action>) {
    ui.spacing_mut().item_spacing.y = 5.0;
    if st.dock.more {
        ui.horizontal(|ui| {
            ui.label(RichText::new(tr("All the settings", "All the settings")).strong());
            ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                if icons::button(ui, Icon::Close, tr("Close", "Закрыть")).clicked() { st.dock.more = false }
            });
        });
        super::left_panel::road_settings(ui, st, ed, lib, actions);
        return;
    }
    match tab {
        Tab::Barriers => {
            let set = &mut ed.level.settings;
            if set.kind != Barrier::Cross {
                caption(ui, tr("Train announced from", "Поезд замечен за"));
                stepper(ui, &mut set.ask, 50.0, 100.0..=1000.0, " m", 0);
                caption(ui, tr("Lights before the barrier", "Огни до шлагбаума"));
                stepper(ui, &mut set.warn, 1.0, 3.0..=20.0, " s", 1);
                switch_row(ui, &mut set.bell, tr("Bell", "Звонок"));
            }
            if matches!(set.kind, Barrier::Half | Barrier::One) { switch_row(ui, &mut set.both, tr("On both sides, in one-way streets too", "On both sides, in one-way streets too")); }
            switch_row(ui, &mut set.level, tr("Bring the road to the rails", "Поднять дорогу к рельсам"));
            if let Some(why) = ed.level_crossing_problem() { ui.label(RichText::new(why).small().color(pal().error)); }
        }
        Tab::Swap => {
            caption(ui, tr("How much a click replaces", "How much a click replaces"));
            for (r, name) in [(Reach::Block, tr("From junction to junction", "From junction to junction")), (Reach::Avenue, tr("The whole avenue, through its junctions", "The whole avenue, through its junctions")), (Reach::Stretch, tr("Only the stretch clicked", "Only the stretch clicked"))] {
                ui.radio_value(&mut ed.swap.reach, r, name);
            }
            caption(ui, tr("Click: replace. Shift + click: the whole avenue. Ctrl + click: take that road as the new one. Right click: finish", "Click: replace. Shift + click: the whole avenue. Ctrl + click: take that road as the new one. Right click: finish"));
        }
        Tab::Poles => crate::ui_pole_tool::options(ui, ed),
        Tab::Boulevards => crate::ui_boulevard::rows(ui, ed),
        Tab::Ways => {
            caption(ui, tr("Blue: both ways. Orange: one way, as the arrow points", "Blue: both ways. Orange: one way, as the arrow points"));
            caption(ui, tr("Each click: one way, the other way, both ways", "Each click: one way, the other way, both ways"));
        }
        Tab::Stops if ed.stops.on => crate::ui_stop_tool::options(ui, ed),
        Tab::Stops if ed.busway.on => crate::ui_busway::options(ui, ed),
        Tab::Stops if ed.bus_pocket => crate::ui_edit::pocket_options(ui, ed),
        Tab::Junctions if ed.fork_tool => crate::ui_edit::fork_options(ui, ed),
        Tab::Junctions if ed.insert_crossing.on => crate::ui_crossing_insert::options(ui, ed),
        Tab::Junctions if ed.drawing_mode() == RoadMode::Grid => {
            caption(ui, tr("Size of a block", "Size of a block"));
            stepper(ui, &mut ed.grid_block[0], 5.0, 20.0..=500.0, " m", 0);
            stepper(ui, &mut ed.grid_block[1], 5.0, 20.0..=500.0, " m", 0);
        }
        // (what to do is said over the cards)
        Tab::Stops | Tab::Junctions => {}
        _ => {
            use RoadMode as M;
            caption(ui, tr("Drawing mode", "Режим рисования"));
            let now = ed.drawing_mode();
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 5.0;
                let w = (ui.available_width() - 15.0) / 4.0;
                for (m, icon, name, what) in [
                    (M::Auto, Icon::Complete, tr("Automatic", "Автоматически"), tr("Start, end: the bend makes itself, going on smoothly from a road's end", "Начало, конец: изгиб строится сам, плавно от конца дороги")),
                    (M::Straight, Icon::StraightOn, tr("Straight", "Прямая"), tr("Start, end. From a road's end it goes straight on", "Начало, конец. От конца дороги идёт прямо")),
                    (M::Curve, Icon::CurveTo, tr("Simple curve", "Простая кривая"), tr("Start, the corner it rounds, end", "Начало, угол поворота, конец")),
                    (M::Complex, Icon::Gesture, tr("Complex curve", "Сложная кривая"), tr("Start, two corners, end: an S or a changing bend", "Начало, два угла, конец: S-образный или переменный изгиб")),
                ] {
                    if ui.add(egui::Button::new(icon.text(20.0)).selected(now == m).min_size(Vec2::new(w, 34.0)).corner_radius(CornerRadius::same(7))).on_hover_text(format!("{name}\n{what}")).clicked() {
                        ed.set_road_mode(m);
                        ed.replan = true;
                    }
                }
            });
            caption(ui, tr("Height over the ground", "Высота над землёй"));
            let step = ed.bridges.step;
            if stepper(ui, &mut ed.bridges.raise, step, crate::editor::bridges::DEEPEST..=crate::editor::bridges::HIGHEST, " m", 1) { ed.replan = true }
            if tab == Tab::Bridges { crate::ui_edit::bridge_rows(ui, ed) }
            ui.add_space(2.0);
            switch_row(ui, &mut ed.show_ways, tr("Show the way the cars go", "Show the way the cars go"));
            switch_row(ui, &mut ed.snap_roads, tr("Join other roads", "Join other roads"));
            switch_row(ui, &mut ed.auto_junctions, tr("Make junctions where roads meet", "Делать перекрёстки, где дороги встречаются"));
            switch_row(ui, &mut ed.follow_ground, tr("Shape the ground under the road", "Подгонять землю под дорогу"));
            switch_row(ui, &mut ed.keep_drawing, tr("Go on from the end of the last one", "Go on from the end of the last one"));
            if tab != Tab::Bridges && switch_row(ui, &mut ed.parallel, tr("Parallel: a second road beside it", "Параллельно: вторая дорога рядом")).changed() { ed.replan = true }
            if tab == Tab::Bridges || ed.bridges.raise < -0.05 {
                let mut under = ed.under.on;
                if switch_row(ui, &mut under, tr("Underground view", "Underground view")).changed() { ed.see_under(under) }
            }
        }
    }
    ui.add_space(3.0);
    if ui.add(egui::Button::new(icons::labelled(Icon::Settings, tr("All the settings", "All the settings"))).min_size(Vec2::new(ui.available_width(), 28.0)).corner_radius(CornerRadius::same(7))).clicked() {
        st.dock.more = true;
    }
}

// -------------------------------------------------------------------------------- the pictures

/// What a card shows, drawn: a street or a thing seen as from its footway.
#[derive(Debug, Clone, Copy)]
pub(super) enum Picture {
    Road(u8),
    Barrier(Barrier),
    Post(Post),
    Stop(Stop),
    Bay,
    Station(Place),
    Way(bool),
    Boulevard(crate::boulevard::Top, crate::boulevard::Paint, f32),
    Turn,
    Split,
    Ring(bool),
    Blocks,
    Fork(i8),
    Zebra,
    Level(i8),
    Bridge(crate::bridge::Style),
    Icon(Icon),
    Ground(TerrainMode),
    Sign(crate::traffic_rules::Item),
    /// A picture over the whole of it.
    Cover(egui::TextureId),
    Tiles(u8),
    /// One of the shapes, by its number.
    Shape(usize),
}

const ASPHALT: Color32 = Color32::from_rgb(84, 87, 94);
const PAVING: Color32 = Color32::from_rgb(168, 164, 154);
const STEEL: Color32 = Color32::from_rgb(201, 204, 210);
const CONCRETE: Color32 = Color32::from_rgb(150, 151, 150);
const GRASS: Color32 = Color32::from_rgb(92, 124, 78);
const PAINT: Color32 = Color32::from_rgb(236, 236, 232);
const YELLOW: Color32 = Color32::from_rgb(222, 168, 62);
const RED: Color32 = Color32::from_rgb(216, 58, 44);

impl Picture {
    /// Drawn into `r`; places in it as shares of its width and height.
    fn paint(self, p: &egui::Painter, r: egui::Rect) {
        let at = |x: f32, y: f32| egui::pos2(r.left() + r.width() * x, r.top() + r.height() * y);
        let k = r.height() / 88.0;
        let poly = |v: &[(f32, f32)], c: Color32| { p.add(egui::Shape::convex_polygon(v.iter().map(|q| at(q.0, q.1)).collect(), c, Stroke::NONE)); };
        let line = |a: (f32, f32), b: (f32, f32), w: f32, c: Color32| { p.line_segment([at(a.0, a.1), at(b.0, b.1)], Stroke::new(w * k, c)); };
        let dashed = |a: (f32, f32), b: (f32, f32), w: f32, c: Color32| { p.extend(egui::Shape::dashed_line(&[at(a.0, a.1), at(b.0, b.1)], Stroke::new(w * k, c), 7.0 * k, 6.0 * k)); };
        // a street going away from whoever looks
        let street = |foot: f32| {
            poly(&[(0.5 - 0.33 - foot, 1.0), (0.5 + 0.33 + foot, 1.0), (0.5 + 0.13 + foot * 0.45, 0.0), (0.5 - 0.13 - foot * 0.45, 0.0)], PAVING);
            poly(&[(0.17, 1.0), (0.83, 1.0), (0.63, 0.0), (0.37, 0.0)], ASPHALT);
        };
        // a street from left to right, its footways above and below
        let across = |y0: f32, y1: f32| {
            poly(&[(0.0, y0 - 0.1), (1.0, y0 - 0.1), (1.0, y1 + 0.12), (0.0, y1 + 0.12)], PAVING);
            poly(&[(0.0, y0), (1.0, y0), (1.0, y1), (0.0, y1)], ASPHALT);
        };
        let arrow = |a: (f32, f32), b: (f32, f32), c: Color32| {
            let (p0, p1) = (at(a.0, a.1), at(b.0, b.1));
            let d = (p1 - p0).normalized();
            let n = Vec2::new(-d.y, d.x);
            p.line_segment([p0, p1 - d * 6.0 * k], Stroke::new(3.4 * k, c));
            p.add(egui::Shape::convex_polygon(vec![p1, p1 - d * 10.0 * k + n * 6.0 * k, p1 - d * 10.0 * k - n * 6.0 * k], c, Stroke::NONE));
        };
        match self {
            Picture::Road(lanes) => {
                street(0.07);
                for i in 1..lanes.min(8) {
                    let t = i as f32 / lanes.min(8) as f32;
                    let c = (0.17 + 0.66 * t, 0.37 + 0.26 * t);
                    if i * 2 == lanes { line((c.0, 1.0), (c.1, 0.0), 1.8, YELLOW) } else { dashed((c.0, 1.0), (c.1, 0.0), 1.6, PAINT) }
                }
            }
            Picture::Barrier(kind) => {
                street(0.09);
                poly(&[(0.0, 0.20), (1.0, 0.20), (1.0, 0.37), (0.0, 0.37)], Color32::from_rgb(107, 98, 90));
                for y in [0.235, 0.335] { line((0.0, y), (1.0, y), 1.6, STEEL) }
                let arm = |a: f32, b: f32| {
                    line((a, 0.68), (b, 0.68), 4.6, PAINT);
                    p.extend(egui::Shape::dashed_line(&[at(a, 0.68), at(b, 0.68)], Stroke::new(4.6 * k, RED), 7.0 * k, 7.0 * k));
                };
                match kind {
                    Barrier::Half => arm(0.82, 0.53),
                    Barrier::One => { arm(0.82, 0.19); line((0.215, 0.68), (0.215, 0.83), 2.2, STEEL) }
                    Barrier::Full => { arm(0.82, 0.53); arm(0.18, 0.47) }
                    _ => {}
                }
                let mut posts = vec![0.84];
                if kind == Barrier::Full { posts.push(0.16) }
                for x in posts {
                    line((x, 0.36), (x, 0.80), 3.0, STEEL);
                    for s in [-1.0, 1.0] { line((x - 0.055, 0.40 - 0.06 * s), (x + 0.055, 0.40 + 0.06 * s), 3.0, PAINT) }
                    if kind != Barrier::Cross {
                        p.rect_filled(egui::Rect::from_center_size(at(x, 0.55), Vec2::new(17.0, 8.0) * k), CornerRadius::same(2), Color32::from_rgb(20, 21, 24));
                        p.circle_filled(at(x, 0.55) - Vec2::new(4.2 * k, 0.0), 2.8 * k, Color32::from_rgb(255, 74, 53));
                        p.circle_filled(at(x, 0.55) + Vec2::new(4.2 * k, 0.0), 2.8 * k, Color32::from_rgb(107, 31, 24));
                    }
                }
            }
            Picture::Post(kind) => {
                poly(&[(0.0, 0.88), (1.0, 0.88), (1.0, 1.0), (0.0, 1.0)], PAVING);
                let glow = |x: f32, y: f32| { p.circle_filled(at(x, y), 11.0 * k, Color32::from_rgba_unmultiplied(255, 226, 160, 60)); p.circle_filled(at(x, y), 3.6 * k, Color32::from_rgb(255, 236, 190)); };
                match kind {
                    Post::Arm | Post::Twin => {
                        line((0.5, 0.9), (0.5, 0.18), 3.2, STEEL);
                        for s in if kind == Post::Twin { vec![-1.0, 1.0] } else { vec![1.0] } { line((0.5, 0.18), (0.5 + 0.2 * s, 0.13), 2.6, STEEL); glow(0.5 + 0.21 * s, 0.145) }
                    }
                    Post::Fork => {
                        line((0.5, 0.9), (0.5, 0.42), 3.4, STEEL);
                        for s in [-1.0, 1.0] { line((0.5, 0.42), (0.5 + 0.07 * s, 0.25), 2.8, STEEL); line((0.5 + 0.07 * s, 0.25), (0.5 + 0.24 * s, 0.14), 2.6, STEEL); glow(0.5 + 0.26 * s, 0.145) }
                    }
                    Post::Curved => {
                        line((0.44, 0.9), (0.44, 0.34), 3.4, STEEL);
                        for (a, b) in [((0.44, 0.34), (0.45, 0.22)), ((0.45, 0.22), (0.49, 0.145)), ((0.49, 0.145), (0.56, 0.115)), ((0.56, 0.115), (0.66, 0.11))] { line(a, b, 2.8, STEEL) }
                        glow(0.68, 0.125);
                    }
                    Post::Globe | Post::Globes => {
                        let iron = Color32::from_rgb(38, 44, 42);
                        line((0.5, 0.9), (0.5, 0.36), 3.2, iron);
                        line((0.46, 0.89), (0.54, 0.89), 5.0, iron);
                        let ball = |x: f32, y: f32| { p.circle_filled(at(x, y), 13.0 * k, Color32::from_rgba_unmultiplied(255, 226, 160, 50)); p.circle_filled(at(x, y), 7.5 * k, Color32::from_rgb(246, 240, 224)); };
                        if kind == Post::Globe { ball(0.5, 0.28) } else {
                            for s in [-1.0, 1.0] { line((0.5, 0.52), (0.5 + 0.13 * s, 0.50), 2.2, iron); line((0.5 + 0.13 * s, 0.50), (0.5 + 0.13 * s, 0.44), 2.2, iron); ball(0.5 + 0.13 * s, 0.36) }
                            ball(0.5, 0.22);
                        }
                    }
                    Post::Mast => {
                        line((0.5, 0.9), (0.5, 0.12), 3.6, STEEL);
                        line((0.34, 0.14), (0.66, 0.14), 2.2, STEEL);
                        for x in [0.33, 0.44, 0.56, 0.67] { glow(x, 0.165) }
                    }
                    Post::Lantern => {
                        line((0.5, 0.9), (0.5, 0.42), 3.4, Color32::from_rgb(38, 44, 42));
                        line((0.46, 0.89), (0.54, 0.89), 5.0, Color32::from_rgb(38, 44, 42));
                        glow(0.5, 0.33);
                        line((0.465, 0.24), (0.535, 0.24), 3.4, Color32::from_rgb(38, 44, 42));
                    }
                    Post::Bundle | Post::Phone => {
                        let c = Color32::from_rgb(140, 101, 66);
                        let top = if kind == Post::Phone { 0.30 } else { 0.18 };
                        for x in [0.24, 0.78] { line((x, 0.9), (x, top), if kind == Post::Phone { 3.2 } else { 4.2 }, c) }
                        let hung: &[(f32, f32)] = if kind == Post::Phone { &[(0.33, 1.6), (0.38, 1.0)] } else { &[(0.23, 3.4), (0.36, 1.6), (0.41, 1.0)] };
                        for (y, w) in hung {
                            let pts: Vec<egui::Pos2> = (0..=12).map(|i| { let t = i as f32 / 12.0; at(0.24 + 0.54 * t, y + 0.10 * 4.0 * t * (1.0 - t)) }).collect();
                            p.add(egui::Shape::line(pts, Stroke::new(w * k, Color32::from_rgb(22, 23, 26))));
                        }
                    }
                    Post::Double => {
                        for x in [0.38, 0.62] { line((x, 0.9), (x, 0.12), 4.2, CONCRETE) }
                        line((0.31, 0.17), (0.69, 0.17), 2.8, STEEL);
                        line((0.34, 0.60), (0.66, 0.60), 3.2, STEEL);
                        poly(&[(0.43, 0.40), (0.57, 0.40), (0.57, 0.58), (0.43, 0.58)], Color32::from_rgb(120, 126, 128));
                        for x in [0.46, 0.50, 0.54] { line((x, 0.40), (x, 0.35), 2.0, Color32::from_rgb(110, 64, 42)) }
                    }
                    Post::Medium => {
                        for x in [0.24, 0.78] { line((x, 0.9), (x, 0.17), 4.8, CONCRETE); line((x - 0.09, 0.22), (x + 0.09, 0.22), 2.6, STEEL); for d in [-0.08, 0.0, 0.08] { line((x + d, if d == 0.0 { 0.17 } else { 0.22 }), (x + d, if d == 0.0 { 0.10 } else { 0.15 }), 3.2, Color32::from_rgb(110, 64, 42)) } }
                        for (y, dx) in [(0.15, -0.08), (0.15, 0.08), (0.10, 0.0)] {
                            let pts: Vec<egui::Pos2> = (0..=12).map(|i| { let t = i as f32 / 12.0; at(0.24 + dx + 0.54 * t, y + 0.07 * 4.0 * t * (1.0 - t)) }).collect();
                            p.add(egui::Shape::line(pts, Stroke::new(1.1 * k, Color32::from_rgb(22, 23, 26))));
                        }
                    }
                    Post::Wood | Post::Concrete => {
                        let c = if kind == Post::Wood { Color32::from_rgb(140, 101, 66) } else { CONCRETE };
                        for x in [0.24, 0.78] { line((x, 0.9), (x, 0.14), 4.4, c); line((x - 0.09, 0.2), (x + 0.09, 0.2), 3.0, c) }
                        for (y, dx) in [(0.19, -0.08), (0.19, 0.08), (0.34, 0.0)] {
                            let pts: Vec<egui::Pos2> = (0..=12).map(|i| { let t = i as f32 / 12.0; at(0.24 + dx + 0.54 * t, y + 0.09 * 4.0 * t * (1.0 - t)) }).collect();
                            p.add(egui::Shape::line(pts, Stroke::new(1.3 * k, Color32::from_rgb(22, 23, 26))));
                        }
                    }
                }
            }
            Picture::Stop(kind) => {
                poly(&[(0.0, 0.80), (1.0, 0.80), (1.0, 0.90), (0.0, 0.90)], PAVING);
                poly(&[(0.0, 0.90), (1.0, 0.90), (1.0, 1.0), (0.0, 1.0)], ASPHALT);
                let sign = |x: f32| { line((x, 0.82), (x, 0.26), 2.8, STEEL); p.rect_filled(egui::Rect::from_center_size(at(x, 0.28), Vec2::new(15.0, 19.0) * k), CornerRadius::same(2), Color32::from_rgb(40, 92, 176)); icons::paint(p, Icon::Bus, at(x, 0.28), 12.0 * k, Color32::WHITE) };
                let glass = Color32::from_rgba_unmultiplied(170, 214, 226, 110);
                match kind {
                    Stop::Pole => sign(0.5),
                    Stop::Safe => {
                        let (blue, black) = (Color32::from_rgb(20, 150, 200), Color32::from_rgb(24, 24, 27));
                        poly(&[(0.30, 0.42), (0.68, 0.42), (0.68, 0.66), (0.30, 0.66)], blue);
                        for (x, y) in [(0.34, 0.48), (0.41, 0.58), (0.47, 0.46), (0.53, 0.60), (0.60, 0.50), (0.64, 0.61), (0.37, 0.62), (0.56, 0.45)] { p.circle_filled(at(x, y), 1.9 * k, Color32::from_rgb(56, 60, 68)); }
                        poly(&[(0.14, 0.34), (0.27, 0.34), (0.27, 0.80), (0.14, 0.80)], black);
                        poly(&[(0.16, 0.38), (0.25, 0.38), (0.25, 0.64), (0.16, 0.64)], blue);
                        poly(&[(0.70, 0.34), (0.79, 0.34), (0.79, 0.80), (0.70, 0.80)], blue);
                        line((0.80, 0.34), (0.80, 0.80), 2.6, black);
                        line((0.32, 0.70), (0.67, 0.70), 3.2, blue);
                        poly(&[(0.12, 0.25), (0.83, 0.25), (0.83, 0.34), (0.12, 0.34)], blue);
                        poly(&[(0.83, 0.25), (0.90, 0.22), (0.90, 0.32), (0.83, 0.34)], black);
                        p.circle_filled(at(0.77, 0.14), 6.8 * k, black);
                        icons::paint(p, Icon::Bus, at(0.77, 0.14), 9.0 * k, Color32::WHITE);
                    }
                    Stop::Sheet => {
                        let blue = Color32::from_rgb(52, 84, 150);
                        for x in [0.32, 0.68] { line((x, 0.80), (x, 0.32), 3.6, Color32::from_rgb(208, 208, 200)); line((x, 0.80), (x, 0.66), 3.6, blue); line((x, 0.46), (x, 0.32), 3.6, blue) }
                        line((0.32, 0.64), (0.68, 0.64), 3.4, Color32::from_rgb(140, 101, 66));
                        poly(&[(0.16, 0.26), (0.84, 0.26), (0.88, 0.32), (0.12, 0.32)], Color32::from_rgb(150, 154, 156));
                        for i in 0..15 { let x = 0.17 + i as f32 * 0.047; line((x, 0.265), (x - 0.004, 0.315), 1.0, Color32::from_rgb(110, 112, 112)) }
                    }
                    Stop::Cement => {
                        let (blue, dark) = (Color32::from_rgb(92, 98, 138), Color32::from_rgb(66, 70, 100));
                        for (x, s) in [(0.30, 1.0), (0.70, -1.0)] {
                            poly(&[(x - 0.03, 0.42), (x + 0.03, 0.42), (x + 0.03, 0.81), (x - 0.03, 0.81)], blue);
                            poly(&[(x - 0.09, 0.33), (x + 0.09, 0.33), (x + 0.03, 0.42), (x - 0.03, 0.42)], dark);
                            line((x + 0.03 * s, 0.655), (x + 0.12 * s, 0.655), 4.0, dark);
                        }
                        poly(&[(0.14, 0.22), (0.86, 0.22), (0.86, 0.33), (0.14, 0.33)], blue);
                    }
                    Stop::Shelter => {
                        poly(&[(0.24, 0.36), (0.66, 0.36), (0.66, 0.80), (0.24, 0.80)], glass);
                        for x in [0.24, 0.66] { line((x, 0.82), (x, 0.32), 2.6, STEEL) }
                        line((0.18, 0.32), (0.72, 0.32), 5.0, Color32::from_rgb(70, 76, 86));
                        line((0.30, 0.68), (0.58, 0.68), 3.4, Color32::from_rgb(140, 101, 66));
                        sign(0.83);
                    }
                    Stop::Platform => {
                        poly(&[(0.06, 0.70), (0.94, 0.70), (0.98, 0.84), (0.02, 0.84)], CONCRETE);
                        line((0.02, 0.84), (0.98, 0.84), 2.0, YELLOW);
                        poly(&[(0.12, 0.38), (0.88, 0.38), (0.88, 0.70), (0.12, 0.70)], glass);
                        for x in [0.12, 0.37, 0.63, 0.88] { line((x, 0.71), (x, 0.32), 2.4, STEEL) }
                        poly(&[(0.05, 0.25), (0.95, 0.22), (0.95, 0.31), (0.05, 0.34)], YELLOW);
                    }
                }
            }
            Picture::Bay => {
                across(0.22, 0.60);
                poly(&[(0.22, 0.60), (0.34, 0.80), (0.68, 0.80), (0.80, 0.60)], ASPHALT);
                dashed((0.0, 0.41), (1.0, 0.41), 1.8, PAINT);
                dashed((0.22, 0.61), (0.80, 0.61), 1.6, YELLOW);
                p.rect_filled(egui::Rect::from_center_size(at(0.51, 0.70), Vec2::new(40.0, 11.0) * k), CornerRadius::same(2), Color32::from_rgb(64, 124, 206));
            }
            Picture::Station(place) => {
                across(0.12, 0.88);
                poly(&[(0.0, 0.36), (1.0, 0.36), (1.0, 0.64), (0.0, 0.64)], Color32::from_rgb(122, 74, 66));
                line((0.0, 0.5), (1.0, 0.5), 1.4, PAINT);
                let deck = |x0: f32, x1: f32, y: f32| { poly(&[(x0, y - 0.055), (x1, y - 0.055), (x1, y + 0.055), (x0, y + 0.055)], CONCRETE); poly(&[(x0 + 0.03, y - 0.03), (x1 - 0.03, y - 0.03), (x1 - 0.03, y + 0.03), (x0 + 0.03, y + 0.03)], YELLOW) };
                match place {
                    Place::Corner => {
                        poly(&[(0.42, 0.0), (0.58, 0.0), (0.58, 1.0), (0.42, 1.0)], ASPHALT);
                        deck(0.08, 0.38, 0.69);
                        deck(0.62, 0.92, 0.31);
                    }
                    Place::One => deck(0.26, 0.74, 0.69),
                    Place::Facing => { deck(0.26, 0.74, 0.69); deck(0.26, 0.74, 0.31) }
                    Place::Central => deck(0.24, 0.76, 0.5),
                }
            }
            Picture::Boulevard(top, paint, wide) => {
                use crate::boulevard::{Paint, Top};
                street(0.06);
                // (its half width at the foot and at the far end)
                let (f, b) = (0.035 + wide * 0.020, 0.013 + wide * 0.0072);
                let edge = match paint { Paint::Yellow => YELLOW, Paint::White => PAINT, _ => PAVING };
                poly(&[(0.5 - f - 0.022, 1.0), (0.5 + f + 0.022, 1.0), (0.5 + b + 0.008, 0.0), (0.5 - b - 0.008, 0.0)], edge);
                let c = match top { Top::Grass => Color32::from_rgb(98, 134, 66), Top::Paving => Color32::from_rgb(186, 180, 168), Top::Brick => Color32::from_rgb(150, 84, 66), Top::Concrete => CONCRETE };
                poly(&[(0.5 - f, 1.0), (0.5 + f, 1.0), (0.5 + b, 0.0), (0.5 - b, 0.0)], c);
                match top {
                    // trees down it, the far ones smaller
                    Top::Grass if wide > 2.0 => for (y, s) in [(0.10, 0.45f32), (0.26, 0.65), (0.52, 1.0)] {
                        line((0.5, y + 0.02), (0.5, y + 0.22 * s + 0.02), 2.6 * s, Color32::from_rgb(98, 74, 52));
                        p.circle_filled(at(0.5, y), 11.0 * s * k, Color32::from_rgb(58, 104, 48));
                        p.circle_filled(at(0.485, y - 0.03 * s), 7.0 * s * k, Color32::from_rgb(84, 134, 62));
                    },
                    Top::Brick => {
                        line((0.5, 0.80), (0.5, 0.36), 2.4, STEEL);
                        p.rect_filled(egui::Rect::from_center_size(at(0.5, 0.36), Vec2::new(13.0, 16.0) * k), CornerRadius::same(2), Color32::from_rgb(40, 92, 176));
                        icons::paint(p, Icon::Bus, at(0.5, 0.36), 10.0 * k, Color32::WHITE);
                    }
                    _ => {}
                }
            }
            Picture::Turn => {
                poly(&[(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)], GRASS);
                poly(&[(0.16, 0.0), (0.84, 0.0), (0.84, 1.0), (0.16, 1.0)], ASPHALT);
                poly(&[(0.0, 0.0), (1.0, 0.0), (1.0, 0.30), (0.0, 0.30)], ASPHALT);
                // the boulevard, cut back beside the lane
                poly(&[(0.42, 0.34), (0.455, 0.34), (0.455, 0.76), (0.42, 0.76)], Color32::from_rgb(98, 134, 66));
                poly(&[(0.42, 0.76), (0.455, 0.76), (0.58, 0.95), (0.58, 1.0), (0.42, 1.0)], Color32::from_rgb(98, 134, 66));
                line((0.59, 0.34), (0.59, 0.78), 1.6, PAINT);
                let c = Color32::from_rgb(255, 176, 40);
                line((0.525, 0.72), (0.525, 0.24), 3.2, c);
                arrow((0.535, 0.17), (0.26, 0.17), c);
                line((0.525, 0.24), (0.51, 0.18), 3.2, c);
                arrow((0.72, 0.86), (0.72, 0.42), PAINT);
            }
            Picture::Split => {
                poly(&[(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)], GRASS);
                line((0.5, 1.02), (0.5, 0.66), 15.0, ASPHALT);
                line((0.47, 0.72), (0.12, -0.05), 9.0, ASPHALT);
                line((0.53, 0.72), (0.88, -0.05), 9.0, ASPHALT);
                poly(&[(0.5, 0.60), (0.27, 0.06), (0.73, 0.06)], Color32::from_rgb(98, 156, 66));
                line((0.5, 0.60), (0.27, 0.06), 1.6, PAINT);
                line((0.5, 0.60), (0.73, 0.06), 1.6, PAINT);
            }
            Picture::Shape(i) => super::dock_tools::solid(p, r, i),
            Picture::Ground(mode) => super::dock_tools::land(p, r, mode),
            Picture::Sign(item) => crate::ui_traffic_rules::paint_item(p, r.center(), r.height() * 0.72, item),
            Picture::Cover(t) => {
                // (cut to the place's shape, not pressed into it)
                let h = r.height() / r.width();
                p.image(t, r, egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1.0, h)), Color32::WHITE);
            }
            Picture::Tiles(ring) => {
                poly(&[(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)], Color32::from_rgb(44, 48, 55));
                let (w, h) = (0.17, 0.27);
                for i in 0..5 { for j in 0..3 {
                    let (x, y) = (0.05 + i as f32 * 0.18, 0.06 + j as f32 * 0.30);
                    let mine = (1..=3).contains(&i) && j == 1;
                    let new = if ring > 0 { !mine } else { i == 4 && j == 1 };
                    if mine { poly(&[(x, y), (x + w, y), (x + w, y + h), (x, y + h)], GRASS) }
                    if new {
                        poly(&[(x, y), (x + w, y), (x + w, y + h), (x, y + h)], Color32::from_rgb(66, 92, 60));
                        let c = Color32::from_rgb(255, 176, 40);
                        line((x + w * 0.5 - 0.03, y + h * 0.5), (x + w * 0.5 + 0.03, y + h * 0.5), 2.4, c);
                        line((x + w * 0.5, y + h * 0.5 - 0.055), (x + w * 0.5, y + h * 0.5 + 0.055), 2.4, c);
                    }
                } }
            }
            Picture::Way(through) => {
                poly(&[(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)], GRASS);
                across(0.36, 0.64);
                for x in [0.2, 0.8] { poly(&[(x - 0.07, 0.0), (x + 0.07, 0.0), (x + 0.07, 1.0), (x - 0.07, 1.0)], ASPHALT) }
                let c = Color32::from_rgb(255, 158, 41);
                if through { arrow((0.02, 0.5), (0.98, 0.5), c) } else { arrow((0.31, 0.5), (0.70, 0.5), c) }
            }
            Picture::Ring(oval) => {
                poly(&[(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)], GRASS);
                line((0.0, 0.5), (1.0, 0.5), 15.0, ASPHALT);
                line((0.5, 0.0), (0.5, 1.0), 15.0, ASPHALT);
                let size = Vec2::new(if oval { 43.0 } else { 29.0 }, 29.0) * k;
                p.add(egui::Shape::ellipse_filled(r.center(), size, ASPHALT));
                p.add(egui::Shape::ellipse_filled(r.center(), size - Vec2::splat(14.0 * k), Color32::from_rgb(112, 148, 92)));
                p.add(egui::Shape::ellipse_stroke(r.center(), size - Vec2::splat(14.0 * k), Stroke::new(2.0 * k, PAVING)));
            }
            Picture::Blocks => {
                poly(&[(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)], GRASS);
                for x in [0.12, 0.5, 0.88] { line((x, 0.0), (x, 1.0), 11.0, ASPHALT) }
                for y in [0.17, 0.83] { line((0.0, y), (1.0, y), 11.0, ASPHALT) }
            }
            Picture::Fork(side) => {
                poly(&[(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)], GRASS);
                line((0.5, 1.02), (0.5, 0.55), 19.0, ASPHALT);
                let to = |x: f32, w: f32| line((0.5, 0.62), (x, -0.05), w, ASPHALT);
                match side { 0 => { to(0.26, 15.0); to(0.74, 15.0) } 1 => { to(0.5, 19.0); to(0.78, 12.0) } _ => { to(0.5, 19.0); to(0.22, 12.0) } }
                p.circle_filled(at(0.5, 0.60), 9.5 * k, ASPHALT);
            }
            Picture::Zebra => {
                across(0.24, 0.74);
                dashed((0.0, 0.49), (0.36, 0.49), 1.8, PAINT);
                dashed((0.64, 0.49), (1.0, 0.49), 1.8, PAINT);
                for i in 0..6 { let y = 0.275 + i as f32 * 0.08; poly(&[(0.40, y), (0.60, y), (0.60, y + 0.042), (0.40, y + 0.042)], PAINT) }
            }
            Picture::Level(how) => {
                let sky = Color32::from_rgb(120, 148, 176);
                let earth = Color32::from_rgb(112, 92, 72);
                poly(&[(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)], sky);
                poly(&[(0.0, 0.42), (1.0, 0.42), (1.0, 1.0), (0.0, 1.0)], earth);
                line((0.0, 0.43), (1.0, 0.43), 4.0, GRASS);
                match how {
                    0 => { poly(&[(0.2, 0.38), (0.8, 0.38), (0.8, 0.46), (0.2, 0.46)], ASPHALT) }
                    -1 => {
                        poly(&[(0.27, 0.38), (0.73, 0.38), (0.73, 0.88), (0.27, 0.88)], sky);
                        for x in [0.25, 0.75] { line((x, 0.36), (x, 0.9), 5.0, CONCRETE) }
                        poly(&[(0.27, 0.80), (0.73, 0.80), (0.73, 0.88), (0.27, 0.88)], ASPHALT);
                    }
                    _ => {
                        poly(&[(0.24, 0.52), (0.76, 0.52), (0.76, 0.95), (0.24, 0.95)], CONCRETE);
                        poly(&[(0.28, 0.58), (0.72, 0.58), (0.72, 0.90), (0.28, 0.90)], Color32::from_rgb(58, 60, 64));
                        poly(&[(0.28, 0.83), (0.72, 0.83), (0.72, 0.90), (0.28, 0.90)], ASPHALT);
                        line((0.46, 0.60), (0.54, 0.60), 3.0, Color32::from_rgb(255, 236, 190));
                    }
                }
            }
            Picture::Bridge(style) => {
                use crate::bridge::Style as S;
                poly(&[(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)], Color32::from_rgb(120, 148, 176));
                poly(&[(0.0, 0.86), (1.0, 0.86), (1.0, 1.0), (0.0, 1.0)], GRASS);
                let brick = Color32::from_rgb(158, 88, 66);
                let steel = Color32::from_rgb(84, 104, 98);
                let pier = if style == S::Brick { brick } else { CONCRETE };
                for x in [0.24, 0.76] { line((x, 0.5), (x, 0.88), if style == S::Brick { 13.0 } else { 8.0 }, pier) }
                poly(&[(0.0, 0.44), (1.0, 0.44), (1.0, 0.49), (0.0, 0.49)], ASPHALT);
                match style {
                    S::Beams => { line((0.0, 0.55), (1.0, 0.55), 10.0, CONCRETE); line((0.0, 0.41), (1.0, 0.41), 5.0, PAVING) }
                    S::Slab => { line((0.0, 0.51), (1.0, 0.51), 4.0, CONCRETE); line((0.0, 0.34), (1.0, 0.34), 1.6, STEEL); for i in 0..14 { let x = i as f32 / 13.0; line((x, 0.34), (x, 0.45), 1.0, STEEL) } }
                    S::Box => { poly(&[(0.0, 0.49), (1.0, 0.49), (1.0, 0.62), (0.0, 0.62)], CONCRETE); line((0.0, 0.41), (1.0, 0.41), 4.0, PAVING); line((0.0, 0.35), (1.0, 0.35), 1.4, STEEL) }
                    S::Steel => { line((0.0, 0.46), (1.0, 0.46), 19.0, steel); for i in 0..11 { let x = i as f32 / 10.0; line((x, 0.36), (x, 0.56), 1.4, Color32::from_rgb(58, 74, 70)) } }
                    S::Truss => { for y in [0.14, 0.5] { line((0.0, y), (1.0, y), 4.0, steel) } for i in 0..6 { let (a, b) = (i as f32 / 6.0, (i as f32 + 0.5) / 6.0); line((a, 0.5), (b, 0.14), 2.4, steel); line((b, 0.14), ((i + 1) as f32 / 6.0, 0.5), 2.4, steel) } }
                    _ => { line((0.0, 0.42), (1.0, 0.42), 9.0, brick); line((0.0, 0.36), (1.0, 0.36), 2.4, PAVING); line((0.0, 0.54), (1.0, 0.54), 9.0, brick) }
                }
            }
            Picture::Icon(i) => icons::paint(p, i, r.center(), 40.0 * k, PAINT),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tab_takes_its_tool_up_and_lets_the_one_before_go() {
        let (mut d, mut ed) = (Dock::default(), Editor::default());
        ed.set_tool(Tool::Roads);
        assert_eq!(d.now(&ed), Tab::Favourites);
        d.go(Tab::Avenues, &mut ed);
        d.go(Tab::Barriers, &mut ed);
        assert!(ed.level.on && d.now(&ed) == Tab::Barriers);
        d.go(Tab::Poles, &mut ed);
        assert!(!ed.level.on && ed.poles.on && d.now(&ed) == Tab::Poles);
        d.go(Tab::Swap, &mut ed);
        assert!(!ed.poles.on && ed.swapping() && d.now(&ed) == Tab::Swap);
        // let go of with the right button: the roads that were there before
        ed.right_click();
        assert!(!ed.swapping());
        assert_eq!(d.now(&ed), Tab::Avenues);
        // a tool taken up elsewhere (a key, the command search) brings its tab
        ed.toggle_swapping();
        assert_eq!(d.now(&ed), Tab::Swap);
        d.go(Tab::Streets, &mut ed);
        assert!(!ed.swapping() && ed.drawing_mode() == RoadMode::Auto && d.now(&ed) == Tab::Streets);
        ed.roundabout = true;
        assert_eq!(d.now(&ed), Tab::Junctions);
        ed.roundabout = false;
        assert_eq!(d.now(&ed), Tab::Junctions, "its cards stay to choose from");
    }

    /// The editor's whole window for one frame, the mouse as `events` have it.
    fn frame(ui: &mut egui::Ui, st: &mut UiState, ed: &mut Editor, lib: &Library) -> (egui::Rect, bool) {
        let cam = crate::ui_minimap::CamView { eye: glam::DVec2::new(150.0, 100.0), yaw: 0.3, distance: 90.0 };
        editor(ui, st, EditorUi { ed, lib, thumbs: &HashMap::new(), wanted: &mut Vec::new(), swatches: &HashMap::new(), wanted_swatches: &mut Vec::new(), can_undo: false, can_redo: false, game_found: true, texture_files: &[], prefs: &Prefs::default(), status: Status { cam: Some(cam), ..Default::default() } }, &mut Vec::new())
    }

    #[test]
    fn the_mouse_over_the_dock_is_the_docks_and_its_buttons_work() {
        let (mut st, mut ed, lib) = (UiState::default(), Editor::default(), crate::library::roads_for_tests(&[("Calle", 5.0)]));
        ed.open(crate::selection::tests::flat_map(2));
        ed.set_tool(Tool::Roads);
        let ctx = egui::Context::default();
        style(&ctx);
        let mut time = 0.0;
        let mut go = |st: &mut UiState, ed: &mut Editor, at: egui::Pos2, press: bool| {
            let mut out = (egui::Rect::NOTHING, false);
            for step in 0..6 {
                time += 0.1;
                let mut events = vec![egui::Event::PointerMoved(at)];
                if press && (step == 3 || step == 4) {
                    events.push(egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed: step == 3, modifiers: Default::default() });
                }
                let input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, Vec2::new(1600.0, 900.0))), time: Some(time), events, ..Default::default() };
                let _ = ctx.run_ui(input, |ui| out = frame(ui, st, ed, &lib));
            }
            out
        };
        // the panel at the side has the button that brings it
        let (side, _) = go(&mut st, &mut ed, egui::pos2(800.0, 400.0), false);
        assert!(side.left() > 200.0 && side.right() < 1400.0);
        for y in 0..40 {
            for x in 0..12 {
                if !st.dock.on { go(&mut st, &mut ed, egui::pos2(side.left() - 10.0 - x as f32 * 12.0, side.top() + y as f32 * 6.0), true); }
            }
            if st.dock.on { break }
        }
        assert!(st.dock.on, "no button");
        let (wide, over) = go(&mut st, &mut ed, egui::pos2(800.0, 300.0), false);
        assert!(wide.width() > 1590.0 && over, "the map has the window: {wide:?} {over}");
        let (dock, card) = st.dock.taken.unwrap();
        assert!(wide.contains_rect(dock) && wide.contains_rect(card) && !dock.intersects(card), "{dock:?} {card:?} in {wide:?}");
        assert!(dock.height() < 330.0, "{dock:?}");
        for p in [dock.center(), card.center()] {
            assert!(!go(&mut st, &mut ed, p, false).1, "the map would get what is done at {p:?}");
        }
        // the tabs along its foot
        let each = (dock.width() - 37.0) / 13.0;
        go(&mut st, &mut ed, egui::pos2(dock.left() + 12.0 + 13.0 + each * 8.5, dock.bottom() - 30.0), true);
        assert!(ed.level.on && st.dock.tab == Tab::Barriers);
        // the second card: one long arm
        go(&mut st, &mut ed, egui::pos2(dock.left() + 12.0 + CARD.x * 1.5 + 9.0, dock.bottom() - 160.0), true);
        assert_eq!(ed.level.settings.kind, Barrier::ALL[1]);
        go(&mut st, &mut ed, egui::pos2(dock.left() + 12.0 + each * 1.5, dock.bottom() - 30.0), true);
        assert!(!ed.level.on);
        go(&mut st, &mut ed, egui::pos2(dock.left() + 60.0, dock.bottom() - 160.0), true);
        assert_eq!(ed.road_type.as_deref(), Some("Calle"));
        // the bar under it: another tool, with cards of its own and the same map behind
        let tool = |b: egui::Rect, i: usize| egui::pos2(b.left() + 10.0 + (b.width() - 218.0) / 8.0 * (i as f32 + 0.5), b.center().y);
        let at = tool(st.dock.bar, 5);
        go(&mut st, &mut ed, at, true);
        assert!(ed.tool == Tool::Terrain && st.dock.on);
        let (wide, over) = go(&mut st, &mut ed, egui::pos2(800.0, 200.0), false);
        assert!(wide.width() > 1590.0 && over);
        let (dock, card) = st.dock.taken.unwrap();
        assert!(!dock.intersects(card) && !dock.intersects(st.dock.bar) && !go(&mut st, &mut ed, card.center(), false).1, "{dock:?} {card:?}");
        go(&mut st, &mut ed, egui::pos2(dock.left() + 12.0 + CARD.x * 1.5 + 9.0, dock.bottom() - 90.0), true);
        assert_eq!(ed.terrain_mode, TerrainMode::ALL[1]);
        for (i, t) in Tool::ALL.into_iter().enumerate() {
            let at = tool(st.dock.bar, i);
            go(&mut st, &mut ed, at, true);
            assert!(ed.tool == t && st.dock.on, "{t:?}");
            assert!(go(&mut st, &mut ed, egui::pos2(800.0, 200.0), false).1, "the map is free with {t:?}");
        }
        // and back
        ed.set_tool(Tool::Roads);
        go(&mut st, &mut ed, egui::pos2(800.0, 200.0), false);
        let end = |b: egui::Rect| egui::pos2(b.right() - 33.0, b.center().y);
        let back = end(st.dock.bar);
        go(&mut st, &mut ed, back, true);
        assert!(!st.dock.on);
        assert_eq!(go(&mut st, &mut ed, egui::pos2(800.0, 400.0), false).0, side);
    }

    /// The whole window with the dock, to look at (`LOOK_OUT=dir`).
    #[test]
    fn dock_to_look_at() {
        let Ok(out) = std::env::var("LOOK_OUT") else { return };
        crate::i18n::set(crate::i18n::from_code("es"));
        for (name, tab, w, h, more) in [("dock_streets", Tab::Favourites, 1920u32, 1000u32, false), ("dock_barriers", Tab::Barriers, 1920, 1000, false), ("dock_stops", Tab::Stops, 1920, 1000, false), ("dock_poles", Tab::Poles, 1500, 900, false), ("dock_junctions", Tab::Junctions, 1920, 1000, false), ("dock_bridges", Tab::Bridges, 1920, 1000, false), ("dock_boulevards", Tab::Boulevards, 1920, 1000, false), ("dock_swap", Tab::Swap, 1280, 720, false), ("dock_more", Tab::Ways, 1366, 768, true), ("dock_off", Tab::Streets, 1366, 768, false)] {
            let (mut st, mut ed) = (UiState::default(), Editor::default());
            ed.open(crate::selection::tests::flat_map(2));
            ed.set_tool(Tool::Roads);
            let roads = [("Cl 8m 1C Normaunamanol", 1u8, 6.0f32), ("Avenida 3 carriles con coso en medio", 6, 14.0), ("Cl 8m 1C Normal", 2, 6.0), ("Conurbano Cl Conc 8m 2W VeredaVariado B", 2, 7.0), ("Conurbano Cl Conc 8m 2W VeredaVariado", 2, 7.0), ("Conurbanosinvereda", 2, 4.0)];
            let mut lib = crate::library::roads_for_tests(&roads.map(|r| (r.0, r.2)));
            for (a, r) in lib.assets.iter_mut().zip(roads) {
                a.lanes = (r.1, 2, 0);
                st.favourites.push(a.rel.clone());
            }
            ed.road_type = Some(st.favourites[0].clone());
            st.dock.on = name != "dock_off";
            st.dock.go(tab, &mut ed);
            st.dock.more = more;
            if tab == Tab::Barriers { ed.level.settings.kind = Barrier::One }
            crate::editor::look_tests::look_ui(&format!("{out}/{name}.png"), w, h, |ctx| {
                let mut ui = egui::Ui::new(ctx.clone(), Id::new("whole"), egui::UiBuilder::new().max_rect(egui::Rect::from_min_size(egui::Pos2::ZERO, Vec2::new(w as f32, h as f32))));
                // (`LOOK_BACK=picture.png`: a view drawn by `look`, under the window)
                if let Some(p) = std::env::var_os("LOOK_BACK") {
                    let id = Id::new("look back");
                    let t = ctx.data(|d| d.get_temp::<egui::TextureHandle>(id)).unwrap_or_else(|| {
                        let img = image::open(p).unwrap().to_rgba8();
                        let t = ctx.load_texture("back", egui::ColorImage::from_rgba_unmultiplied([img.width() as usize, img.height() as usize], img.as_raw()), Default::default());
                        ctx.data_mut(|d| d.insert_temp(id, t.clone()));
                        t
                    });
                    ui.painter().image(t.id(), ui.max_rect(), egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1.0, 1.0)), Color32::WHITE);
                }
                frame(&mut ui, &mut st, &mut ed, &lib);
            });
        }
    }

    /// The other tools the same way (`LOOK_OUT=dir`).
    #[test]
    fn docks_of_the_other_tools_to_look_at() {
        let Ok(out) = std::env::var("LOOK_OUT") else { return };
        crate::i18n::set(crate::i18n::from_code("es"));
        let names = [("Casa 2 pisos", "Sceneryobjects\\Edificios"), ("Edificio 8 pisos", "Sceneryobjects\\Edificios"), ("Galpon chapa", "Sceneryobjects\\Edificios"), ("Escuela", "Sceneryobjects\\Edificios"), ("Negocio esquina", "Sceneryobjects\\Edificios"), ("Hotel", "Sceneryobjects\\Edificios"), ("Iglesia", "Sceneryobjects\\Edificios"), ("Torre", "Sceneryobjects\\Edificios"), ("Cartel PARE", "Sceneryobjects\\Carteles"), ("Banco de plaza", "Sceneryobjects\\Calle"), ("Auto Fiat 600", "Sceneryobjects\\Autos")];
        for (name, tool, w, h) in [("tool_objects", Tool::Objects, 1920u32, 1000u32), ("tool_shapes", Tool::Objects, 1920, 1000), ("tool_logic", Tool::Logic, 1920, 1000), ("tool_traffic", Tool::Traffic, 1920, 1000), ("tool_terrain", Tool::Terrain, 1920, 1000), ("tool_paint", Tool::Paint, 1920, 1000), ("tool_tiles", Tool::Tiles, 1366, 768), ("tool_select", Tool::Select, 1920, 1000)] {
            let (mut st, mut ed) = (UiState::default(), Editor::default());
            let mut doc = crate::selection::tests::flat_map(2);
            for t in ["pasto", "tierra", "baldosas", "asfalto"] {
                let mut g = doc.global.ground_textures.first().cloned().unwrap_or_default();
                g.texture = format!("Texture\\{t}.bmp");
                doc.global.ground_textures.push(g);
            }
            ed.open(doc);
            ed.set_tool(tool);
            let mut lib = crate::library::roads_for_tests(&names.map(|n| (n.0, 0.0)));
            for (a, n) in lib.assets.iter_mut().zip(names) {
                (a.kind, a.category, a.dir) = (Kind::Object, Category::Objects, n.1.trim_start_matches("Sceneryobjects\\").to_string());
            }
            st.dock.on = true;
            if name == "tool_shapes" { st.dock.objects = super::super::dock_tools::Shelf::Shapes }
            if tool == Tool::Traffic { ed.traffic_rules.tab = crate::traffic_rules::Tab::Speed }
            if tool == Tool::Paint { ed.paint_layer = 1 }
            if tool == Tool::Select { st.dock.sides = true }
            crate::editor::look_tests::look_ui(&format!("{out}/{name}.png"), w, h, |ctx| {
                let mut ui = egui::Ui::new(ctx.clone(), Id::new("whole"), egui::UiBuilder::new().max_rect(egui::Rect::from_min_size(egui::Pos2::ZERO, Vec2::new(w as f32, h as f32))));
                let pic = |name: &str, make: &dyn Fn() -> image::RgbaImage| {
                    let id = Id::new(("look pic", name));
                    ctx.data(|d| d.get_temp::<egui::TextureHandle>(id)).unwrap_or_else(|| {
                        let img = make();
                        let t = ctx.load_texture(name, egui::ColorImage::from_rgba_unmultiplied([img.width() as usize, img.height() as usize], img.as_raw()), Default::default());
                        ctx.data_mut(|d| d.insert_temp(id, t.clone()));
                        t
                    })
                };
                if let Some(p) = std::env::var_os("LOOK_BACK") {
                    let t = pic("back", &|| image::open(&p).unwrap().to_rgba8());
                    ui.painter().image(t.id(), ui.max_rect(), egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1.0, 1.0)), Color32::WHITE);
                }
                let mut swatches = HashMap::new();
                for (i, g) in ed.doc.as_ref().unwrap().global.ground_textures.iter().enumerate() {
                    let col = [[0.38, 0.47, 0.2], [0.45, 0.36, 0.25], [0.6, 0.58, 0.54], [0.3, 0.31, 0.33], [0.36, 0.44, 0.2]][i % 5];
                    swatches.insert(g.texture.to_lowercase(), pic(&g.texture, &|| crate::surfaces::paint(256, 256, |u, v| { let k = 0.8 + 0.4 * crate::surfaces::cloud(u, v, 12, 4, i as u32); (col.map(|c: f32| c * k), 1.0) })));
                }
                let cam = crate::ui_minimap::CamView { eye: glam::DVec2::new(150.0, 100.0), yaw: 0.3, distance: 90.0 };
                editor(&mut ui, &mut st, EditorUi { ed: &mut ed, lib: &lib, thumbs: &HashMap::new(), wanted: &mut Vec::new(), swatches: &swatches, wanted_swatches: &mut Vec::new(), can_undo: false, can_redo: false, game_found: true, texture_files: &[], prefs: &Prefs::default(), status: Status { cam: Some(cam), ..Default::default() } }, &mut Vec::new());
            });
        }
    }
}
