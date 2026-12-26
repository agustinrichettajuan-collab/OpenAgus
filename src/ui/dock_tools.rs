//! The game view of the other tools than the roads: a bar with all the tools at the foot of the
//! window, and over it, for the tool in hand, what it has as cards with a picture each and its
//! settings in a card at the left ([`super::dock`] has the frame and the roads).

use super::dock::*;
use super::*;
use crate::library::Asset;
use crate::traffic_rules::Tab as Rule;

/// The kinds of object, as one looks for them: by what they are called and the folder they are in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(super) enum Shelf {
    Favourites,
    #[default]
    Buildings,
    Plants,
    Street,
    Vehicles,
    Stops,
    Junctions,
    Rest,
    Shapes,
}

impl Shelf {
    pub(super) const ALL: [Shelf; 9] = [Shelf::Favourites, Shelf::Buildings, Shelf::Plants, Shelf::Street, Shelf::Vehicles, Shelf::Stops, Shelf::Junctions, Shelf::Rest, Shelf::Shapes];

    fn name(self) -> &'static str {
        match self {
            Shelf::Favourites => tr("Favourites", "Избранное"),
            Shelf::Buildings => tr("Buildings", "Здания"),
            Shelf::Plants => tr("Trees and plants", "Trees and plants"),
            Shelf::Street => tr("Signs and street", "Signs and street"),
            Shelf::Vehicles => tr("Vehicles", "Vehicles"),
            Shelf::Stops => tr("Bus stops", "Остановки"),
            Shelf::Junctions => tr("Junctions", "Перекрёстки"),
            Shelf::Rest => tr("Everything else", "Everything else"),
            Shelf::Shapes => tr("Shapes and lamps", "Shapes and lamps"),
        }
    }

    fn icon(self) -> Icon {
        match self {
            Shelf::Favourites => Icon::Star,
            Shelf::Buildings => Icon::Building,
            Shelf::Plants => Icon::Tree,
            Shelf::Street => Icon::Traffic,
            Shelf::Vehicles => Icon::Car,
            Shelf::Stops => Icon::Bus,
            Shelf::Junctions => Icon::Junction,
            Shelf::Rest => Icon::Objects,
            Shelf::Shapes => Icon::Shapes,
        }
    }

    /// The one an object is on.
    pub(super) fn of(a: &Asset) -> Shelf {
        match a.category {
            Category::Trees => return Shelf::Plants,
            Category::Stops => return Shelf::Stops,
            Category::Junctions => return Shelf::Junctions,
            Category::Technical => return Shelf::Rest,
            _ => {}
        }
        let text = format!("{}\\{}", a.dir, a.name).to_lowercase();
        // (whole words, or what a long German word begins or ends with)
        let words: Vec<&str> = text.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect();
        let has = |list: &[&str]| list.iter().any(|k| words.iter().any(|w| w == k || k.len() > 3 && (w.starts_with(k) || w.ends_with(k))));
        if has(&["tree", "trees", "baum", "baeume", "bäume", "arbol", "arboles", "árbol", "árboles", "busch", "bush", "hecke", "hedge", "plant", "planta", "plantas", "pflanze", "palm", "palmera", "veget", "gras", "grass", "pasto", "forest", "wald", "flower", "blumen"]) {
            Shelf::Plants
        } else if has(&["sign", "signs", "schild", "schilder", "verkehrszeichen", "señal", "senal", "señales", "senales", "cartel", "carteles", "ampel", "signal", "semaforo", "semáforo", "light", "lights", "lamp", "lampe", "laterne", "lantern", "poste", "postes", "pole", "mast", "bench", "banco", "bancos", "trash", "bin", "muell", "müll", "cesto", "tacho", "bollard", "poller", "barrier", "fence", "zaun", "reja", "hydrant", "kiosk", "kiosko", "column", "columna", "guardrail", "leitplanke", "streetlight", "luminaria", "street", "strasse", "calle"]) {
            Shelf::Street
        } else if has(&["car", "cars", "auto", "autos", "pkw", "lkw", "truck", "camion", "camión", "van", "taxi", "vehicle", "vehicles", "fahrzeug", "vehiculo", "vehiculos", "moto", "bike", "bici", "parked", "colectivo"]) {
            Shelf::Vehicles
        } else if has(&["building", "buildings", "haus", "haeuser", "häuser", "gebaeude", "gebäude", "house", "houses", "casa", "casas", "edificio", "edificios", "shop", "shops", "tienda", "negocio", "negocios", "laden", "factory", "fabrik", "fabrica", "fábrica", "galpon", "galpón", "halle", "church", "kirche", "iglesia", "school", "schule", "escuela", "hotel", "block", "wohn", "apartment", "depto", "deptos", "tower", "turm", "torre", "bank", "supermarkt", "supermercado", "station", "bahnhof", "estacion", "estación", "garage", "villa", "barrio", "facade", "fachada", "frente", "bcasa"]) {
            Shelf::Buildings
        } else {
            Shelf::Rest
        }
    }
}

/// A row of names with an icon each; which was pressed.
pub(super) fn tab_row(ui: &mut egui::Ui, salt: &str, width: f32, list: &[(Icon, &str, bool)], part: Option<usize>) -> Option<usize> {
    let most = 132.0;
    let gap = if part.is_some() { 13.0 } else { 0.0 };
    let each = ((width - 24.0 - gap) / list.len().max(1) as f32).min(most);
    // (no room for their names: they are said under the mouse)
    let named = each > 84.0;
    let h = if named { 54.0 } else { 40.0 };
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, h + 12.0), Sense::hover());
    let mut x = rect.center().x - (each * list.len() as f32 + gap) * 0.5;
    let mut hit = None;
    for (i, (icon, name, on)) in list.iter().enumerate() {
        if part == Some(i) {
            ui.painter().vline(x + 6.0, (rect.top() + 14.0)..=(rect.bottom() - 14.0), Stroke::new(1.0, pal().border));
            x += gap;
        }
        let at = egui::Rect::from_min_size(egui::pos2(x + 1.0, rect.top() + 6.0), Vec2::new(each - 2.0, h));
        x += each;
        if key(ui, at, ui.id().with((salt, i)), *icon, name, *on, named).on_hover_text(*name).clicked() { hit = Some(i) }
    }
    hit
}

/// One of such a row.
fn key(ui: &mut egui::Ui, at: egui::Rect, id: Id, icon: Icon, name: &str, on: bool, named: bool) -> egui::Response {
    let r = ui.interact(at, id, Sense::click());
    let p = pal();
    if on || r.hovered() {
        ui.painter().rect_filled(at, CornerRadius::same(8), if on { p.selection } else { p.hover });
    }
    let ink = if on { p.selection_text } else { p.text };
    icons::paint(ui.painter(), icon, egui::pos2(at.center().x, if named { at.top() + 19.0 } else { at.center().y }), 23.0, ink);
    if named {
        let mut job = egui::text::LayoutJob::simple(name.to_string(), egui::FontId::proportional(11.5), ink, at.width() - 2.0);
        job.wrap.max_rows = 1;
        let g = ui.painter().layout_job(job);
        ui.painter().galley(egui::pos2(at.center().x - g.size().x * 0.5, at.bottom() - 19.0), g, ink);
    }
    if r.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    r
}

/// How high the bar of tools is.
pub(super) const BAR: f32 = 58.0;

/// The bar at the foot: every tool, and what is not a tool at its right end.
pub(super) fn bar(ctx: &egui::Context, view: egui::Rect, st: &mut UiState, ed: &mut Editor, right: f32) -> egui::Rect {
    let room = view.width() - right - GAP * 2.0;
    let extra = 4.0 * 46.0 + 14.0;
    let each = ((room - extra - 20.0) / Tool::ALL.len() as f32).clamp(40.0, 112.0);
    let named = each > 78.0;
    let width = each * Tool::ALL.len() as f32 + extra + 20.0;
    let at = egui::pos2(view.left() + GAP + (room - width).max(0.0) * 0.5, view.bottom() - 10.0);
    egui::Area::new(Id::new("tool dock")).pivot(egui::Align2::LEFT_BOTTOM).fixed_pos(at).order(egui::Order::Middle).constrain(false).show(ctx, |ui| {
        plate().show(ui, |ui| {
            let (rect, _) = ui.allocate_exact_size(Vec2::new(width, BAR), Sense::hover());
            let mut x = rect.left() + 10.0;
            let h = BAR - 8.0;
            for (i, t) in Tool::ALL.into_iter().enumerate() {
                let r = egui::Rect::from_min_size(egui::pos2(x + 1.0, rect.top() + 4.0), Vec2::new(each - 2.0, h));
                x += each;
                let k = crate::controls::key_text(super::tool_cmd(t));
                let tip = format!("{}{}\n{}", t.label(), if k.is_empty() { String::new() } else { format!(" ({k})") }, super::left_panel::tool_about(t));
                if key(ui, r, ui.id().with(("dock tool", i)), t.icon(), t.label(), ed.tool == t, named).on_hover_text(tip.trim()).clicked() {
                    ed.set_tool(t);
                }
            }
            x += 7.0;
            ui.painter().vline(x, (rect.top() + 12.0)..=(rect.bottom() - 12.0), Stroke::new(1.0, pal().border));
            x += 7.0;
            let mut small = |ui: &mut egui::Ui, i: usize, icon: Icon, on: bool, tip: &str| {
                let r = egui::Rect::from_min_size(egui::pos2(x + 1.0, rect.top() + 4.0), Vec2::new(44.0, h));
                x += 46.0;
                key(ui, r, ui.id().with(("dock more", i)), icon, tip, on, false).on_hover_text(tip).clicked()
            };
            if small(ui, 0, Icon::Layers, st.dock.list, tr("Everything on the map, grouped by the folders its files lie in", "Всё, что есть на карте, по папкам файлов")) { st.dock.list = !st.dock.list }
            if small(ui, 1, Icon::Assets, st.assets.open, tr("Assets", "Ассеты")) { st.assets.open = !st.assets.open }
            if small(ui, 2, Icon::Tune, st.dock.sides, tr("The properties of the map and of what is selected, at the right of the window", "The properties of the map and of what is selected, at the right of the window")) { st.dock.sides = !st.dock.sides }
            if small(ui, 3, Icon::SidePanel, false, tr("Back to the side panel, as it was", "Back to the side panel, as it was")) { st.dock.on = false }
        });
    }).response.rect
}

/// The row over the cards: a search where there is a shelf, and what the tool wants.
pub(super) fn heads(ui: &mut egui::Ui, st: &mut UiState, ed: &mut Editor, lib: &Library, actions: &mut Vec<Action>) {
    let shelf = ed.tool == Tool::Objects && st.dock.objects != Shelf::Shapes;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 7.0;
        let narrow = ui.available_width() < 1000.0;
        plate().corner_radius(CornerRadius::same(9)).inner_margin(Margin::symmetric(10, 0)).show(ui, |ui| {
            ui.set_min_height(32.0);
            if shelf {
                ui.label(Icon::Search.text(17.0).color(pal().text_dim));
                let n = lib.filter(Kind::Object, None, "").count();
                ui.add(egui::TextEdit::singleline(&mut st.search).desired_width(if narrow { 110.0 } else { 190.0 }).hint_text(format!("{} {n}", tr("Search among", "Search among"))).frame(Frame::NONE));
                if !st.search.is_empty() && icons::button(ui, Icon::Close, tr("Clear", "Сброс")).clicked() {
                    st.search.clear();
                }
            } else {
                let hint = match ed.tool {
                    Tool::Logic => ed.logic.hint(),
                    Tool::Traffic => crate::ui_traffic_rules::tab_hint(ed.traffic_rules.tab),
                    Tool::Terrain => super::left_panel::terrain_help(ed.terrain_mode),
                    Tool::Tiles => tr("Click beside the map to add a tile. Right-click a tile to remove it", "Click beside the map to add a tile. Right-click a tile to remove it"),
                    Tool::Paint => tr("Choose a ground and paint with the brush", "Choose a ground and paint with the brush"),
                    t => t.hint(),
                };
                let w = ui.available_width() - 30.0;
                let mut job = egui::text::LayoutJob::simple(hint.to_string(), egui::FontId::proportional(12.5), pal().text, w);
                job.wrap.max_rows = 1;
                ui.label(job).on_hover_text(hint);
            }
        });
        if shelf {
            let armed = ed.sample == Some(Sample::Object);
            if pill(ui, Icon::Dropper, if narrow { "" } else { tr("Copy one of the map", "Copy one of the map") }, armed).on_hover_text(tr("Click an object in the view", "Щёлкните объект в виде")).clicked() {
                ed.sample = if armed { None } else { Some(Sample::Object) };
                ed.sample_browser = false;
            }
            if pill(ui, Icon::Brush, if narrow { "" } else { tr("Sow with the brush", "Sow with the brush") }, ed.plant_brush).on_hover_text(tr("Spray brush: paint trees or any objects", "Кисть-распылитель: рисовать деревьями или любыми объектами")).clicked() {
                ed.plant_brush = !ed.plant_brush;
            }
            if pill(ui, Icon::Building, if narrow { "" } else { tr("Buildings of an area", "Buildings of an area") }, false).on_hover_text(tr("The real buildings of a place on the map, with their fronts", "The real buildings of a place on the map, with their fronts")).clicked() {
                actions.push(Action::ZoneBuildings);
            }
        }
    });
}

/// The kinds the tool in hand has, if it has several.
pub(super) fn tabs(ui: &mut egui::Ui, st: &mut UiState, ed: &mut Editor, width: f32) {
    match ed.tool {
        Tool::Objects => {
            let now = st.dock.objects;
            let list: Vec<_> = Shelf::ALL.into_iter().map(|s| (s.icon(), s.name(), s == now && st.search.trim().is_empty())).collect();
            if let Some(i) = tab_row(ui, "dock objects", width, &list, Some(8)) {
                st.dock.objects = Shelf::ALL[i];
                st.search.clear();
            }
        }
        Tool::Logic => {
            let list: Vec<_> = LogicMode::ALL.into_iter().map(|m| (m.icon(), m.label(), ed.logic == m)).collect();
            if let Some(i) = tab_row(ui, "dock logic", width, &list, None) { ed.set_logic(LogicMode::ALL[i]) }
        }
        Tool::Traffic => {
            let icon = |t: Rule| match t { Rule::RightOfWay => Icon::Junction, Rule::Speed => Icon::Traffic, Rule::Overtaking => Icon::Car, Rule::Density => Icon::Route };
            let now = ed.traffic_rules.tab;
            let list: Vec<_> = Rule::ALL.into_iter().map(|t| (icon(t), crate::ui_traffic_rules::tab_name(t), t == now)).collect();
            if let Some(i) = tab_row(ui, "dock traffic", width, &list, None) {
                if Rule::ALL[i] != now {
                    ed.traffic_rules.tab = Rule::ALL[i];
                    ed.traffic_rules.erase = false;
                }
            }
        }
        _ => {}
    }
}

/// Whether the tool in hand has a row of kinds.
pub(super) fn has_tabs(t: Tool) -> bool {
    matches!(t, Tool::Objects | Tool::Logic | Tool::Traffic)
}

/// What the tool has, as cards.
#[allow(clippy::too_many_arguments)]
pub(super) fn body(ui: &mut egui::Ui, st: &mut UiState, ed: &mut Editor, lib: &Library, thumbs: &HashMap<String, Option<Thumb>>, wanted: &mut Vec<(String, bool)>, swatches: &HashMap<String, egui::TextureHandle>, wanted_swatches: &mut Vec<String>, rows: usize, actions: &mut Vec<Action>) {
    let s = |a: &str| a.to_string();
    match ed.tool {
        Tool::Terrain => {
            let list: Vec<_> = TerrainMode::ALL.into_iter().map(|m| {
                let about = match m {
                    TerrainMode::Raise | TerrainMode::Lower | TerrainMode::Smooth | TerrainMode::Flatten | TerrainMode::Roughen | TerrainMode::SlopeLimit => tr("With the brush", "With the brush"),
                    TerrainMode::Ramp => tr("Two clicks", "Two clicks"),
                    TerrainMode::Water => tr("Click its shore", "Click its shore"),
                    TerrainMode::Stamp => tr("A click", "A click"),
                    TerrainMode::AlongSpline | TerrainMode::ToSurface | TerrainMode::FromObjects => tr("From what is there", "From what is there"),
                };
                (s(m.label()), s(about), ed.terrain_mode == m, Picture::Ground(m))
            }).collect();
            if let Some(i) = cards(ui, "ground", &list) { ed.terrain_mode = TerrainMode::ALL[i] }
        }
        Tool::Paint => {
            let Some(doc) = ed.doc.as_ref() else { return };
            let mut list: Vec<_> = doc.global.ground_textures.iter().enumerate().map(|(i, g)| {
                let pic = swatches.get(&g.texture.to_lowercase()).map(|h| h.id());
                if pic.is_none() { wanted_swatches.push(g.texture.clone()) }
                let name = std::path::Path::new(&g.texture.replace('\\', "/")).file_stem().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
                let sub = if i == 0 { s(tr("base ground", "основа")) } else { format!("{} {i}", tr("layer", "слой")) };
                (name, sub, ed.paint_layer == i, pic.map_or(Picture::Icon(Icon::Paint), Picture::Cover))
            }).collect();
            let n = list.len();
            list.push((s(tr("Add a ground…", "Add a ground…")), s(tr("A picture of the ground", "A picture of the ground")), false, Picture::Icon(Icon::Add)));
            if let Some(i) = cards(ui, "layers", &list) {
                if i < n { ed.paint_layer = i } else {
                    st.texture_picker = Some(String::new());
                    st.texture_pick_for = None;
                }
            }
        }
        Tool::Tiles => {
            let list = [
                (s(tr("Add a tile", "Add a tile")), s(tr("Click beside the map", "Click beside the map")), true, Picture::Tiles(0)),
                (s(tr("A ring of tiles round the map", "Кольцо тайлов вокруг карты")), s(tr("All at once", "All at once")), false, Picture::Tiles(1)),
                (s(tr("Export tiles as OBJ or DirectX .x…", "Экспорт тайлов в OBJ или DirectX .x…")), s(tr("For Blender", "For Blender")), false, Picture::Icon(Icon::UploadFile)),
            ];
            match cards(ui, "tiles", &list) {
                Some(1) => {
                    let added = ed.grow_map();
                    ed.toast(format!("{} {added}", tr("Tiles added:", "Тайлов добавлено:")));
                }
                Some(2) => actions.push(Action::ExportTiles),
                _ => {}
            }
        }
        Tool::Traffic => {
            let armed = ed.traffic_rules.armed();
            let items = crate::ui_traffic_rules::items(ed.traffic_rules.tab);
            let list: Vec<_> = items.iter().map(|i| (crate::ui_traffic_rules::item_name(*i), s(tr("Click a road, or drag it there", "Click a road, or drag it there")), *i == armed, Picture::Sign(*i))).collect();
            let (hit, dragged) = cards_to_drag(ui, "signs", &list);
            if let Some(i) = hit.or(dragged) { ed.traffic_rules.arm(items[i]) }
            if let Some(i) = dragged { ed.traffic_rules.dragging = Some(items[i]) }
        }
        Tool::Objects if st.dock.objects == Shelf::Shapes => {
            let all = crate::ui_mesh::shapes();
            let list: Vec<_> = all.iter().enumerate().map(|(i, n)| (s(n), s(tr("Placed with a click", "Placed with a click")), false, Picture::Shape(i))).collect();
            if let Some(i) = cards(ui, "shapes", &list) { actions.push(Action::CreatePrimitive(i)) }
        }
        Tool::Objects | Tool::Logic => shelf(ui, st, ed, lib, thumbs, wanted, rows, actions),
        _ => {}
    }
}

/// The objects of a shelf (or what a Logic kind places), as cards.
#[allow(clippy::too_many_arguments)]
fn shelf(ui: &mut egui::Ui, st: &mut UiState, ed: &mut Editor, lib: &Library, thumbs: &HashMap<String, Option<Thumb>>, wanted: &mut Vec<(String, bool)>, rows: usize, actions: &mut Vec<Action>) {
    let logic = (ed.tool == Tool::Logic).then_some(ed.logic);
    let kind = if logic == Some(LogicMode::Paths) { Kind::Spline } else { Kind::Object };
    let searching = logic.is_none() && !st.search.trim().is_empty();
    let tab = st.dock.objects;
    let items: Vec<&Asset> = if logic.is_some() {
        lib.filter(kind, None, "").filter(|a| super::left_panel::of_logic(logic, a)).collect()
    } else if searching {
        lib.filter(Kind::Object, None, &st.search).collect()
    } else if tab == Shelf::Favourites {
        let mut v: Vec<&Asset> = Vec::new();
        for r in st.favourites.iter().chain(&st.recent_assets) {
            if let Some(a) = lib.find(r).filter(|a| a.kind == Kind::Object && !v.iter().any(|b| std::ptr::eq(*b, *a))) { v.push(a) }
        }
        v
    } else {
        lib.filter(Kind::Object, None, "").filter(|a| Shelf::of(a) == tab).collect()
    };
    let reveal = match &ed.reveal {
        Some((rel, false)) if logic.is_none() && lib.find(rel).is_some_and(|a| a.kind == Kind::Object) => {
            let r = rel.clone();
            ed.reveal = None;
            // (picked off the map: its own shelf is opened)
            if let Some(a) = lib.find(&r) { if !searching && tab != Shelf::Favourites { st.dock.objects = Shelf::of(a) } }
            st.dock.reveal = Some(r);
            None
        }
        _ => st.dock.reveal.take(),
    };
    if items.is_empty() {
        let why = if lib.scanning {
            tr("Reading the content of OMSI 2…", "Читается контент OMSI 2…")
        } else if searching {
            tr("Nothing found: try fewer letters", "Nothing found: try fewer letters")
        } else if logic.is_none() && tab == Shelf::Favourites {
            tr("The objects you star (right click on one) and those you used lately are kept here", "The objects you star (right click on one) and those you used lately are kept here")
        } else {
            tr("Nothing of this kind is installed", "Nothing of this kind is installed")
        };
        ui.centered_and_justified(|ui| ui.label(RichText::new(why).color(pal().text_dim)));
        return;
    }
    let sowing = logic.is_none() && ed.plant_brush;
    let selected = if logic == Some(LogicMode::Paths) { ed.path_type.clone() } else { ed.object_type.clone() };
    let index = reveal.and_then(|r| items.iter().position(|a| a.rel.eq_ignore_ascii_case(&r)));
    let salt = (ed.tool as u8, ed.logic as u8, tab as u8, searching);
    let toggled = grid(ui, &items, rows, Id::new(("dock objects shelf", salt)), index, &mut |ui, rect, a| {
        let same = |r: &str| r.eq_ignore_ascii_case(&a.rel);
        let in_mix = sowing && ed.plant_mix.iter().any(|m| same(m));
        let on = if sowing && !ed.plant_mix.is_empty() { in_mix } else { selected.as_deref().is_some_and(same) };
        let starred = st.favourites.iter().any(|f| same(f));
        let sub = if a.dir.is_empty() { a.category.label().to_string() } else { a.dir.rsplit('\\').next().unwrap_or(&a.dir).to_string() };
        let r = asset_card(ui, rect, a, on, &sub, starred, thumbs, wanted);
        if r.hovered() { st.status_help = Some(format!("{} · {}", a.rel, tr("right-click: star it", "правый клик: в избранное"))) }
        r.context_menu(|ui| {
            if logic.is_none() {
                let text = if in_mix { tr("Take out of the plant mix", "Убрать из смеси растений") } else { tr("Add to the plant mix", "Добавить в смесь растений") };
                if ui.button(icons::labelled(Icon::Tree, text)).clicked() {
                    if in_mix { ed.plant_mix.retain(|m| !m.eq_ignore_ascii_case(&a.rel)) } else { ed.plant_mix.push(a.rel.clone()); ed.plant_brush = true }
                    ui.close();
                }
            }
            if ui.button(icons::labelled(Icon::Star, if starred { tr("Remove from favourites", "Убрать из избранного") } else { tr("Add to favourites", "Добавить в избранное") })).clicked() {
                actions.push(Action::ToggleFavourite(a.rel.clone()));
                ui.close();
            }
        });
        if !r.clicked() { return }
        actions.push(Action::UsedAsset(a.rel.clone()));
        if logic == Some(LogicMode::Paths) {
            ed.set_path_type(a.rel.clone());
        } else if sowing {
            if ui.input(|i| i.modifiers.shift) {
                ed.toggle_plant_mix(&a.rel);
            } else {
                ed.plant_mix = vec![a.rel.clone()];
                ed.object_type = Some(a.rel.clone());
            }
        } else {
            ed.object_type = Some(a.rel.clone());
            ed.place_heading = 0.0;
            let hint = crate::editor::asset_hint(a);
            if !hint.is_empty() { ed.toast(hint) }
        }
    });
    if toggled { st.dock.all = !st.dock.all }
}

/// The settings of the tool in hand, in the card at the left. How wide it is.
pub(super) fn wide(t: Tool) -> f32 {
    match t {
        Tool::Select | Tool::Roads => SIDE,
        _ => SIDE + 64.0,
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn settings(ui: &mut egui::Ui, st: &mut UiState, ed: &mut Editor, lib: &Library, swatches: &HashMap<String, egui::TextureHandle>, wanted_swatches: &mut Vec<String>, actions: &mut Vec<Action>) {
    use super::left_panel as side;
    match ed.tool {
        Tool::Objects if st.dock.objects == Shelf::Shapes => {
            crate::ui_shape::makers(ui, actions);
            crate::ui_mesh::lamp_makers(ui, &mut st.signal_lamps, actions);
            crate::ui_mesh::extra_makers(ui, &mut st.makers, actions);
            if ed.poly_settings != st.makers { ed.poly_settings = st.makers.clone() }
        }
        Tool::Objects => side::object_options(ui, ed, lib),
        Tool::Logic => side::logic_controls(ui, ed, lib, actions, false),
        Tool::Terrain => side::terrain_panel(ui, st, ed, actions, false),
        Tool::Paint => side::paint_panel(ui, st, ed, swatches, wanted_swatches, actions, false),
        Tool::Tiles => side::tiles_panel(ui, st, ed, actions, false),
        Tool::Traffic => {
            let presets = st.rule_presets.clone();
            if crate::ui_traffic_rules::panel(ui, ed, lib, &presets, actions, false) {
                st.check.open = true;
                st.check.issues = None;
            }
        }
        _ => {}
    }
}

/// What is selected, or the map, in a card at the right: asked for, or something is selected.
pub(super) fn properties_card(ctx: &egui::Context, view: egui::Rect, st: &mut UiState, ed: &mut Editor, lib: &Library, actions: &mut Vec<Action>) {
    if !st.dock.shown(ed) || !view.is_positive() || !(st.dock.sides || ed.tool == Tool::Select && !ed.selection().is_empty()) { return }
    let top = view.top() + 56.0;
    let foot = st.dock.free(view).bottom() - GAP;
    let high = (foot - top).max(160.0);
    egui::Area::new(Id::new("properties dock")).pivot(egui::Align2::RIGHT_TOP).fixed_pos(egui::pos2(view.right() - GAP, top)).order(egui::Order::Middle).constrain(false).show(ctx, |ui| {
        plate().inner_margin(Margin::same(4)).show(ui, |ui| {
            ui.set_width(296.0);
            ui.set_max_width(296.0);
            egui::ScrollArea::vertical().id_salt("properties dock scroll").max_height(high).min_scrolled_height(high).auto_shrink([false, true]).show(ui, |ui| {
                ui.set_max_width(ui.available_width());
                ui.spacing_mut().slider_width = 120.0;
                super::right_panel::properties(ui, st, ed, lib, actions);
            });
        });
    });
}

/// Everything on the map by its folders, in a card at the left over the tool's.
pub(super) fn list_card(ctx: &egui::Context, view: egui::Rect, st: &mut UiState, ed: &mut Editor, lib: &Library, actions: &mut Vec<Action>) {
    if !st.dock.list || !st.dock.shown(ed) || !view.is_positive() { return }
    let mut open = true;
    let high = (view.height() * 0.6).max(200.0);
    egui::Window::new(icons::labelled(Icon::Layers, tr("On the map", "На карте"))).id(Id::new("list dock")).open(&mut open).default_pos(view.min + Vec2::splat(GAP)).default_size([300.0, high]).resizable(true).show(ctx, |ui| {
        st.outliner.panel(ui, ed, lib, actions);
    });
    st.dock.list = open;
}

/// A shape as it is made, seen from its front and a little above.
pub(super) fn solid(p: &egui::Painter, r: egui::Rect, i: usize) {
    use glam::{Mat3, Vec3};
    let Some(shape) = openmapper_mesh::primitives::ALL.get(i) else { return };
    let m = shape.build().triangles(40.0);
    let turn = Mat3::from_rotation_x(0.46) * Mat3::from_rotation_z(0.62);
    let pts: Vec<Vec3> = m.positions.iter().map(|v| turn * *v).collect();
    let (lo, hi) = pts.iter().fold((Vec3::MAX, Vec3::MIN), |e, q| (e.0.min(*q), e.1.max(*q)));
    let size = hi - lo;
    let k = (r.height() * 0.74 / size.z.max(0.01)).min(r.width() * 0.66 / size.x.max(0.01));
    let mid = (lo + hi) * 0.5;
    let at = |q: Vec3| r.center() + Vec2::new((q.x - mid.x) * k, -(q.z - mid.z) * k);
    // (the farthest first: whoever looks stands towards -y)
    let mut tris: Vec<[usize; 3]> = m.indices.chunks_exact(3).map(|t| [t[0] as usize, t[1] as usize, t[2] as usize]).collect();
    tris.sort_by(|a, b| { let d = |t: &[usize; 3]| t.iter().map(|i| pts[*i].y).sum::<f32>(); d(b).total_cmp(&d(a)) });
    let light = Vec3::new(-0.45, -0.55, 0.70).normalize();
    let mut out = egui::Mesh::default();
    for t in tris {
        let (a, b, c) = (pts[t[0]], pts[t[1]], pts[t[2]]);
        let n = (b - a).cross(c - a).normalize_or_zero();
        // (a flat one shows both its sides)
        let n = if n.y > 0.0 { if size.y.min(size.z) < 0.02 || shape_is_flat(shape) { -n } else { continue } } else { n };
        let s = 0.42 + 0.58 * n.dot(light).max(0.0);
        let col = Color32::from_rgb((214.0 * s) as u8, (208.0 * s) as u8, (196.0 * s) as u8);
        let base = out.vertices.len() as u32;
        for q in [a, b, c] { out.colored_vertex(at(q), col) }
        out.add_triangle(base, base + 1, base + 2);
    }
    p.add(out);
}

fn shape_is_flat(s: &openmapper_mesh::primitives::Primitive) -> bool {
    let m = s.build();
    let (lo, hi) = m.positions.iter().fold((f32::MAX, f32::MIN), |e, q| (e.0.min(q.z), e.1.max(q.z)));
    hi - lo < 0.01
}

/// The ground of a terrain card: how high it is across, and what it was.
pub(super) fn land(p: &egui::Painter, r: egui::Rect, mode: TerrainMode) {
    let k = r.height() / 88.0;
    let at = |x: f32, y: f32| egui::pos2(r.left() + r.width() * x, r.top() + r.height() * y);
    let (green, earth) = (Color32::from_rgb(104, 142, 84), Color32::from_rgb(112, 88, 66));
    let hill = |x: f32, c: f32, w: f32| (-(x - c) * (x - c) / (w * w)).exp();
    let rough = |x: f32| (x * 23.0).sin() * 0.04 + (x * 41.0 + 1.0).sin() * 0.03 + (x * 11.0).cos() * 0.03;
    // (0 its foot, 1 its top; what it was, what it is)
    let (was, now): (Box<dyn Fn(f32) -> f32>, Box<dyn Fn(f32) -> f32>) = match mode {
        TerrainMode::Raise => (Box::new(|_| 0.34), Box::new(move |x| 0.34 + 0.36 * hill(x, 0.5, 0.2))),
        TerrainMode::Lower => (Box::new(|_| 0.52), Box::new(move |x| 0.52 - 0.34 * hill(x, 0.5, 0.2))),
        TerrainMode::Smooth => (Box::new(move |x| 0.42 + rough(x) * 2.0), Box::new(|x| 0.42 + 0.05 * (x * 6.0).sin())),
        TerrainMode::Flatten => (Box::new(move |x| 0.42 + 0.2 * (x * 9.0).sin() + rough(x)), Box::new(move |x| if (0.24..=0.76).contains(&x) { 0.42 } else { 0.42 + 0.2 * (x * 9.0).sin() + rough(x) })),
        TerrainMode::Roughen => (Box::new(|_| 0.42), Box::new(move |x| 0.42 + rough(x) * 1.5)),
        TerrainMode::Ramp => (Box::new(|x| if x < 0.5 { 0.25 } else { 0.62 }), Box::new(|x| 0.25 + 0.37 * ((x - 0.2) / 0.6).clamp(0.0, 1.0))),
        TerrainMode::Water => (Box::new(|_| 0.48), Box::new(move |x| 0.48 - 0.32 * hill(x, 0.5, 0.24))),
        TerrainMode::AlongSpline => (Box::new(|x| 0.30 + 0.12 * (x * 8.0).sin()), Box::new(|x| { let b = 0.30 + 0.12 * (x * 8.0).sin(); let t = (1.0 - ((x - 0.5).abs() - 0.18) / 0.14).clamp(0.0, 1.0); b + (0.52 - b) * t })),
        TerrainMode::ToSurface => (Box::new(|_| 0.28), Box::new(|x| 0.28 + 0.20 * (1.0 - ((x - 0.5).abs() - 0.22) / 0.10).clamp(0.0, 1.0))),
        TerrainMode::SlopeLimit => (Box::new(|x| if x < 0.5 { 0.22 } else { 0.72 }), Box::new(|x| 0.22 + 0.50 * ((x - 0.12) / 0.76).clamp(0.0, 1.0))),
        TerrainMode::Stamp => (Box::new(|_| 0.32), Box::new(|x| 0.32 + 0.30 * (1.0 - ((x - 0.5).abs() - 0.14) / 0.12).clamp(0.0, 1.0))),
        TerrainMode::FromObjects => (Box::new(|_| 0.30), Box::new(|x| 0.30 + if (0.34..=0.66).contains(&x) { 0.26 } else { 0.0 })),
    };
    let n = 60;
    if mode == TerrainMode::Water {
        p.rect_filled(egui::Rect::from_min_max(at(0.0, 1.0 - 0.43), at(1.0, 1.0)), 0.0, Color32::from_rgb(62, 118, 160));
    }
    for i in 0..n {
        let (x0, x1) = (i as f32 / n as f32, (i + 1) as f32 / n as f32);
        let y = 1.0 - now((x0 + x1) * 0.5);
        p.rect_filled(egui::Rect::from_min_max(at(x0, y), at(x1 + 0.004, 1.0)), 0.0, earth);
        p.rect_filled(egui::Rect::from_min_max(at(x0, y), at(x1 + 0.004, y + 0.07)), 0.0, green);
    }
    let line: Vec<egui::Pos2> = (0..=n).map(|i| { let x = i as f32 / n as f32; at(x, 1.0 - was(x)) }).collect();
    p.extend(egui::Shape::dashed_line(&line, Stroke::new(1.4 * k, Color32::from_rgb(236, 236, 232)), 5.0 * k, 4.0 * k));
    let arrow = |x: f32, a: f32, b: f32| {
        let c = Color32::from_rgb(255, 176, 40);
        let s = if b < a { 1.0 } else { -1.0 };
        p.line_segment([at(x, a), at(x, b)], Stroke::new(3.2 * k, c));
        let t = at(x, b);
        p.add(egui::Shape::convex_polygon(vec![t - Vec2::new(0.0, 6.0 * k * s), t + Vec2::new(6.0 * k, 4.0 * k * s), t + Vec2::new(-6.0 * k, 4.0 * k * s)], c, Stroke::NONE));
    };
    let asphalt = Color32::from_rgb(70, 73, 80);
    match mode {
        TerrainMode::Raise => arrow(0.5, 0.24, 0.12),
        TerrainMode::Lower => arrow(0.5, 0.42, 0.62),
        TerrainMode::AlongSpline => { p.rect_filled(egui::Rect::from_min_max(at(0.33, 0.43), at(0.67, 0.48)), 0.0, asphalt); }
        TerrainMode::ToSurface | TerrainMode::FromObjects => {
            let (lo, hi, c) = if mode == TerrainMode::ToSurface { (0.51, 0.22, Color32::from_rgb(196, 176, 150)) } else { (0.44, 0.30, Color32::from_rgb(168, 164, 154)) };
            p.rect_filled(egui::Rect::from_min_max(at(0.36, hi), at(0.64, lo)), 1.0, c);
            if mode == TerrainMode::ToSurface { for x in [0.42, 0.50, 0.58] { p.rect_filled(egui::Rect::from_center_size(at(x, 0.35), Vec2::new(8.0, 11.0) * k), 0.0, asphalt); } }
        }
        _ => {}
    }
}
