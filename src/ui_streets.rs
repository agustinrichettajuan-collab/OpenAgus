//! Streets of a zone (Map menu, the bar): a rectangle dragged out on the map, the streets
//! OpenStreetMap has there, each measured on the picture from the air, a list of them to look
//! through and put right, and all of them laid as one undo step. Only inside the rectangle,
//! and never over a street the map has already.

use std::collections::{BTreeMap, HashMap};
use std::path::PathBuf;
use std::sync::atomic::Ordering;
use std::sync::mpsc::{channel, Receiver};
use std::sync::Arc;

use egui::{Color32, RichText, Stroke};
use glam::{DVec2, DVec3};
use openmapper_roadnet as rn;

use crate::assets::Assets;
use crate::doc::{tile_origin, tile_size};
use crate::editor::{DesignLooks, Editor, OwnType};
use crate::geo::sources::{GeoPrefs, Source};
use crate::geo::Georef;
use crate::i18n::tr;
use crate::icons::{self, Icon};
use crate::install::Roots;
use crate::mapgen::streets::{self, Edit, Found, From, Paving, Progress, Request, Row, Tiles};
use crate::theme::pal;
use crate::ui_area::Area;
use crate::zone::plan::Zone;

/// The largest zone looked up at once (m²).
const LARGEST: f64 = 9.0e6;

/// What a search brings: the streets, and why the picture could not be had if it could not.
type Answer = Result<(Found, Option<String>), String>;

enum Job {
    Look(Arc<Progress>, Receiver<Answer>),
    Design(Receiver<(rn::Design, Vec<Row>)>),
}

#[derive(Clone, PartialEq)]
struct Opt {
    /// Measure each street on the picture from the air.
    picture: bool,
    /// Pictures made from photographs of real surfaces.
    photos: bool,
    /// Accesses and lanes too.
    service: bool,
    /// Leave alone the streets the map has.
    keep: bool,
    /// The person's own road types where one is near enough.
    own: bool,
}

impl Default for Opt {
    fn default() -> Self {
        Opt { picture: true, photos: true, service: true, keep: true, own: false }
    }
}

#[derive(Default)]
pub struct StreetsUi {
    pub open: bool,
    pub area: Area,
    /// All of the map instead of a zone.
    whole: bool,
    map: Option<PathBuf>,
    opt: Opt,
    job: Option<Job>,
    found: Option<Arc<Found>>,
    edits: BTreeMap<String, Edit>,
    /// The list was changed: when, so the design is made again once it rests.
    changed: Option<std::time::Instant>,
    design: Option<rn::Design>,
    rows: Vec<Row>,
    /// Their lines on the map, for the view.
    lines: Vec<(String, Vec<DVec2>, From)>,
    over: Option<String>,
    status: Option<(String, bool)>,
    /// Asked for (the app has the assets).
    look: bool,
    make: bool,
}

/// The middles of the map's streets (those cars run on).
pub fn lines_of(ed: &Editor, assets: &mut Assets) -> Vec<Vec<DVec2>> {
    let Some(doc) = ed.doc.as_ref() else { return Vec::new() };
    let mut road: HashMap<String, bool> = HashMap::new();
    let mut out = Vec::new();
    for (k, t) in &doc.tiles {
        for s in t.tile.splines.iter().filter(|s| !s.deleted) {
            let is = *road.entry(s.file.to_lowercase()).or_insert_with(|| assets.spline_wait(&s.file, 3000).is_some_and(|m| m.def.paths.iter().any(|p| p.kind == 0)));
            if !is {
                continue;
            }
            let c = omsi_geometry::SplineCurve::from_map(s, tile_origin(*k));
            let n = (s.length / 6.0).ceil().max(1.0) as usize;
            out.push((0..=n).map(|i| c.point_at(s.length * i as f64 / n as f64).truncate()).collect());
        }
    }
    out
}

/// The road types the map's streets are of, the generator's own left out.
pub fn types_of(ed: &Editor, assets: &mut Assets) -> Vec<OwnType> {
    let Some(doc) = ed.doc.as_ref() else { return Vec::new() };
    let mut files: Vec<String> = doc.tiles.values().flat_map(|t| &t.tile.splines).filter(|s| !s.deleted).map(|s| s.file.clone()).collect();
    files.sort_by_key(|f| f.to_lowercase());
    files.dedup_by(|a, b| a.eq_ignore_ascii_case(b));
    files
        .iter()
        .filter(|f| {
            let f = f.to_lowercase();
            !(f.starts_with("splines\\openmapper\\rn ") || f.contains("zebra") || f.contains("_bridge"))
        })
        .filter_map(|f| OwnType::of(f, assets.spline_wait(f, 3000)?.as_ref()))
        .collect()
}

/// The streets of a design laid on the map in one undo step, joined to those it has.
pub fn build(ed: &mut Editor, assets: &mut Assets, roots: &Roots, f: &Found, d: &rn::Design, looks: &DesignLooks) -> crate::editor::DesignReport {
    let mark = ed.history.mark();
    let mut rep = ed.build_design(assets, roots, d, looks);
    for p in &f.joins {
        rep.junctions += ed.remake_junctions(assets, *p + f.shift, 13.0);
    }
    ed.history.merge_since(mark, tr("Streets of a zone", "Streets of a zone"));
    rep
}

/// The installation's pictures the road types fall back on (and take their sound from).
fn looks(roots: &Roots, photos: bool, own: Vec<OwnType>) -> Option<DesignLooks> {
    let asphalt = crate::junction::asphalt_texture(&roots.omsi)?;
    let paving = crate::mapgen::catalogue::paving(&roots.omsi).unwrap_or_else(|| asphalt.clone());
    Some(DesignLooks {
        asphalt,
        paving,
        grass: crate::cjunction::template::grass(&roots.omsi),
        sett: crate::cjunction::template::cobbles(&roots.omsi),
        gravel: None,
        concrete: None,
        path: String::new(),
        photos,
        own,
    })
}

fn kind_name(k: rn::topo::Kind) -> &'static str {
    use rn::topo::Kind as K;
    match k {
        K::Motorway | K::Trunk => tr("Motorway", "Motorway"),
        K::Primary | K::Secondary => tr("Avenue", "Avenue"),
        K::Tertiary => tr("Main street", "Main street"),
        K::Service => tr("Access", "Access"),
        K::Track => tr("Track", "Track"),
        _ => tr("Neighbourhood street", "Neighbourhood street"),
    }
}

fn paving_name(p: Paving) -> &'static str {
    match p {
        Paving::Asphalt => tr("Old asphalt", "Old asphalt"),
        Paving::NewAsphalt => tr("New asphalt", "New asphalt"),
        Paving::Concrete => tr("Concrete", "Concrete"),
        Paving::Cobbles => tr("Cobbles", "Cobbles"),
        Paving::Earth => tr("Earth", "Earth"),
    }
}

fn tiles_name(t: Tiles) -> &'static str {
    match t {
        Tiles::Mixed => tr("Each house its own", "Each house its own"),
        Tiles::Cement => tr("Cement", "Cement"),
        Tiles::Slabs => tr("Slabs", "Slabs"),
        Tiles::Earth => tr("Earth", "Earth"),
    }
}

fn from_colour(f: From) -> Color32 {
    match f {
        From::Picture => Color32::from_rgb(90, 210, 120),
        From::Map => Color32::from_rgb(90, 180, 255),
        From::Usual => Color32::from_rgb(255, 200, 70),
        From::Hand => Color32::from_rgb(230, 120, 255),
    }
}

fn from_name(f: From) -> &'static str {
    match f {
        From::Picture => tr("Measured on the satellite picture", "Measured on the satellite picture"),
        From::Map => tr("OpenStreetMap says it", "OpenStreetMap says it"),
        From::Usual => tr("Trees or shadows hide it: the usual width of such a street", "Trees or shadows hide it: the usual width of such a street"),
        From::Hand => tr("Set by you", "Set by you"),
    }
}

impl StreetsUi {
    /// The button: the window, with the rectangle to draw when there is none.
    pub fn toggle(&mut self) {
        self.open = !self.open;
        self.area.drag = None;
        self.area.drawing = self.open && self.area.zone.is_none() && !self.whole;
    }

    /// Esc: the rectangle being drawn is let go. Whether there was one.
    pub fn cancel(&mut self) -> bool {
        self.open && self.area.cancel()
    }

    fn forget(&mut self) {
        (self.found, self.design, self.changed, self.over) = (None, None, None, None);
        self.edits.clear();
        self.rows.clear();
        self.lines.clear();
    }

    /// The left button went down on the map (see [`Area::press`]). Whether the zone takes it.
    pub fn press(&mut self, p: Option<DVec3>, along: DVec2, near: impl Fn(DVec2) -> bool) -> bool {
        if !self.open || self.whole || self.job.is_some() || !self.area.press(p, along, near) {
            return false;
        }
        self.forget();
        self.status = None;
        true
    }

    pub fn paint(&self, ctx: &egui::Context, ed: &Editor, cam: &crate::camera::Camera, view: egui::Rect) {
        if !self.open || (self.area.zone.is_none() && self.lines.is_empty()) {
            return;
        }
        self.area.paint(ctx, ed, cam, view, |painter, at| {
            for (key, line, from) in &self.lines {
                let on = self.over.as_ref() == Some(key);
                let pts: Vec<Option<egui::Pos2>> = line.iter().map(|p| at(*p)).collect();
                let c = from_colour(*from);
                for w in pts.windows(2) {
                    if let [Some(a), Some(b)] = w {
                        if view.contains(*a) || view.contains(*b) {
                            painter.line_segment([*a, *b], Stroke::new(if on { 9.0 } else { 5.0 }, Color32::from_black_alpha(120)));
                            painter.line_segment([*a, *b], Stroke::new(if on { 6.0 } else { 2.5 }, c));
                        }
                    }
                }
            }
        });
    }

    /// The window. `place`: where the map lies on the Earth; `source`: the picture it is
    /// measured on. Whether the place's window is asked for.
    pub fn window(&mut self, ctx: &egui::Context, ed: &Editor, place: Option<Georef>, source: Option<&str>) -> bool {
        let map = ed.doc.as_ref().map(|d| d.dir.clone());
        if map != self.map {
            self.stop();
            *self = StreetsUi { opt: self.opt.clone(), open: self.open, area: Area { drawing: self.open, ..Default::default() }, map, ..Default::default() };
        }
        if !self.open {
            return false;
        }
        let mut open = true;
        let mut place_window = false;
        egui::Window::new(icons::labelled(Icon::Road, tr("Streets of a zone", "Streets of a zone"))).id(egui::Id::new("street zone")).open(&mut open).default_width(880.0).resizable(true).show(ctx, |ui| {
            place_window = self.contents(ui, place.is_some(), source);
        });
        if !open {
            self.open = false;
            self.area.drawing = false;
            self.area.drag = None;
            self.stop();
        }
        place_window
    }

    fn contents(&mut self, ui: &mut egui::Ui, placed: bool, source: Option<&str>) -> bool {
        if !placed {
            ui.label(tr("The map has no place on the Earth yet. Find it first in the real place window; then the streets of that place can be put on it.", "The map has no place on the Earth yet. Find it first in the real place window; then the streets of that place can be put on it."));
            return ui.button(icons::labelled(Icon::Satellite, tr("Real place: satellite, terrain, OSM…", "Реальное место: спутник, рельеф, OSM…"))).clicked();
        }
        let busy = matches!(self.job, Some(Job::Look(..)));
        // 1. where
        ui.horizontal(|ui| {
            if ui.add_enabled(!busy && !self.whole, egui::Button::new(icons::labelled(Icon::Polygon, tr("Mark a zone", "Выделить участок"))).selected(self.area.drawing)).clicked() {
                self.area.drawing = !self.area.drawing;
            }
            if let Some(z) = self.area.zone.filter(|_| !self.whole) {
                let s = z.size.abs();
                ui.label(format!("{:.0} × {:.0} m", s.x, s.y));
            }
            let was = self.whole;
            ui.add_enabled_ui(!busy, |ui| crate::ui::check(ui, &mut self.whole, tr("The whole map", "The whole map")));
            if was != self.whole {
                self.forget();
                self.area.drawing = !self.whole && self.area.zone.is_none();
            }
        });
        if self.area.drawing {
            ui.label(RichText::new(tr("Drag a rectangle on the map. Streets appear only inside it; its corners can be moved afterwards.", "Drag a rectangle on the map. Streets appear only inside it; its corners can be moved afterwards.")).color(pal().text_dim));
        }
        // 2. how
        let before = self.opt.clone();
        ui.add_enabled_ui(!busy, |ui| {
            ui.horizontal_wrapped(|ui| {
                let o = &mut self.opt;
                crate::ui::check(ui, &mut o.picture, tr("Measure on the satellite picture", "Measure on the satellite picture")).on_hover_text(format!("{} {}", tr("Each street's width, boulevard and paving are read from the picture:", "Each street's width, boulevard and paving are read from the picture:"), source.unwrap_or("-")));
                crate::ui::check(ui, &mut o.photos, tr("Photos of real surfaces", "Photos of real surfaces")).on_hover_text(tr("Asphalt, concrete, cobbles, earth, footways and kerbs from photographs, the paint worn", "Asphalt, concrete, cobbles, earth, footways and kerbs from photographs, the paint worn"));
                crate::ui::check(ui, &mut o.keep, tr("Leave the streets already there", "Leave the streets already there")).on_hover_text(tr("No street is made over one the map has; the new ones join it", "No street is made over one the map has; the new ones join it"));
                crate::ui::check(ui, &mut o.service, tr("Accesses and lanes", "Accesses and lanes"));
                crate::ui::check(ui, &mut o.own, tr("My own road types where they fit", "My own road types where they fit")).on_hover_text(tr("The road types already on this map: a street gets the one of its lanes nearest to its width", "The road types already on this map: a street gets the one of its lanes nearest to its width"));
            });
        });
        if (before.picture, before.service, before.keep) != (self.opt.picture, self.opt.service, self.opt.keep) {
            self.forget();
        }
        ui.separator();
        // 3. look, the list, make
        if let Some(Job::Look(p, _)) = &self.job {
            let (step, n) = (p.step.load(Ordering::Relaxed), p.percent.load(Ordering::Relaxed));
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(match step {
                    0 => tr("Asking OpenStreetMap for the streets", "Asking OpenStreetMap for the streets").to_string(),
                    1 => format!("{} {n} %", tr("Measuring them on the satellite picture", "Measuring them on the satellite picture")),
                    _ => tr("Designing the streets", "Designing the streets").to_string(),
                });
            });
            if ui.button(tr("Cancel", "Отмена")).clicked() {
                self.stop();
            }
            return false;
        }
        let area = self.area.zone.map(|z| z.area()).unwrap_or(0.0);
        let too_big = !self.whole && area > LARGEST;
        if too_big {
            ui.colored_label(pal().error, tr("Too large: mark a zone of up to 9 km².", "Too large: mark a zone of up to 9 km²."));
        }
        if self.found.is_none() && ui.add_enabled((self.whole || self.area.zone.is_some()) && !too_big, egui::Button::new(icons::labelled(Icon::Search, tr("Look for the streets", "Look for the streets")))).clicked() {
            self.look = true;
        }
        if self.found.is_some() {
            self.list(ui);
        }
        if let Some((s, bad)) = &self.status {
            if *bad {
                ui.colored_label(pal().error, s);
            } else {
                ui.label(s);
            }
        }
        ui.label(RichText::new("© OpenStreetMap contributors (ODbL)").small().color(pal().text_dim));
        false
    }

    fn list(&mut self, ui: &mut egui::Ui) {
        let on = |e: &BTreeMap<String, Edit>, k: &str| !e.get(k).is_some_and(|e| e.off);
        let n = self.rows.iter().filter(|r| on(&self.edits, &r.key)).count();
        let already = self.found.as_ref().map(|f| f.already).unwrap_or(0);
        ui.horizontal(|ui| {
            ui.strong(format!("{n} {}", tr("streets", "улиц")));
            if already > 0 {
                ui.label(RichText::new(format!("{} {already}", tr("already on the map, left alone:", "already on the map, left alone:"))).color(pal().text_dim));
            }
            for f in [From::Picture, From::Map, From::Usual, From::Hand] {
                let k = self.rows.iter().filter(|r| r.from == f).count();
                if k > 0 {
                    ui.label(RichText::new(format!("● {k}")).color(from_colour(f))).on_hover_text(from_name(f));
                }
            }
        });
        let mut over = None;
        let mut set: Option<(usize, Edit)> = None;
        let height = (self.rows.len() as f32 * 26.0 + 30.0).min(360.0);
        egui::ScrollArea::vertical().max_height(height).auto_shrink([false, true]).show(ui, |ui| {
            egui::Grid::new("zone streets").num_columns(9).striped(true).spacing([10.0, 4.0]).show(ui, |ui| {
                for h in ["", tr("Street name", "Street name"), tr("Length", "Length"), tr("Width", "Width"), tr("Lanes", "Lanes"), tr("Paved with", "Paved with"), tr("Boulevard", "Boulevard"), tr("Footway and tiles", "Footway and tiles"), ""] {
                    ui.label(RichText::new(h).small().color(pal().text_dim));
                }
                ui.end_row();
                for (i, r) in self.rows.iter().enumerate() {
                    let mut e = self.edits.get(&r.key).cloned().unwrap_or_default();
                    e.ways = r.ways.clone();
                    let was = e.clone();
                    let mut here = false;
                    let mut keep = !e.off;
                    if crate::ui::check(ui, &mut keep, "").changed() {
                        e.off = !keep;
                    }
                    let name = if r.name.is_empty() { kind_name(r.kind).to_string() } else { r.name.clone() };
                    let l = ui.add_sized([170.0, 18.0], egui::Label::new(RichText::new(name).color(if keep { pal().text } else { pal().text_dim })).truncate().halign(egui::Align::LEFT).sense(egui::Sense::hover())).on_hover_text(format!("{} · {}", kind_name(r.kind), from_name(r.from)));
                    here |= l.hovered();
                    ui.label(RichText::new(format!("{:.0} m", r.length)).color(pal().text_dim));
                    ui.add_enabled_ui(keep, |ui| {
                        let mut w = e.width.unwrap_or(r.width);
                        ui.horizontal(|ui| {
                            ui.label(RichText::new("●").color(from_colour(if e.width.is_some() { From::Hand } else { r.from }))).on_hover_text(from_name(r.from));
                            let d = ui.add(egui::DragValue::new(&mut w).range(3.0..=30.0).speed(0.05).fixed_decimals(1).suffix(" m")).on_hover_text(if r.two_lines { tr("Kerb to kerb of each of its two halves", "Kerb to kerb of each of its two halves") } else { tr("Kerb to kerb", "Kerb to kerb") });
                            here |= d.hovered() || d.dragged();
                            if d.changed() {
                                e.width = Some(w);
                            }
                        });
                    });
                    ui.add_enabled_ui(keep, |ui| {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 3.0;
                            let (mut a, mut b) = e.lanes.unwrap_or(r.lanes);
                            let two = b > 0;
                            let mut ch = ui.add(egui::DragValue::new(&mut a).range(1..=5).speed(0.03)).on_hover_text(tr("Lanes one way", "Lanes one way")).changed();
                            if two {
                                ui.label("+");
                                ch |= ui.add(egui::DragValue::new(&mut b).range(1..=5).speed(0.03)).on_hover_text(tr("Lanes the other way", "Lanes the other way")).changed();
                            } else {
                                ui.label("→").on_hover_text(tr("One way", "One way"));
                            }
                            if ch {
                                e.lanes = Some((a, b));
                            }
                        });
                    });
                    ui.add_enabled_ui(keep, |ui| {
                        let now = e.paved.unwrap_or(r.paved);
                        egui::ComboBox::from_id_salt(("street paving", i)).width(104.0).selected_text(paving_name(now)).show_ui(ui, |ui| {
                            for p in Paving::ALL {
                                if ui.selectable_label(p == now, paving_name(p)).clicked() {
                                    e.paved = Some(p);
                                }
                            }
                        });
                    });
                    ui.add_enabled_ui(keep && r.lanes.1 > 0, |ui| {
                        let mut b = e.boulevard.unwrap_or(r.boulevard);
                        let d = ui.add_enabled(!r.two_lines, egui::DragValue::new(&mut b).range(0.0..=25.0).speed(0.05).fixed_decimals(1).suffix(" m")).on_disabled_hover_text(tr("OpenStreetMap draws its two halves apart: the boulevard is what lies between them", "OpenStreetMap draws its two halves apart: the boulevard is what lies between them")).on_hover_text(tr("0: none", "0: none"));
                        if d.changed() {
                            e.boulevard = Some(b);
                        }
                    });
                    ui.add_enabled_ui(keep, |ui| {
                        ui.horizontal(|ui| {
                            let mut v = e.walk.unwrap_or(r.walk);
                            if ui.add(egui::DragValue::new(&mut v).range(0.0..=6.0).speed(0.03).fixed_decimals(1).suffix(" m")).on_hover_text(tr("0: none", "0: none")).changed() {
                                e.walk = Some(v);
                            }
                            let now = e.tiles.unwrap_or(r.tiles);
                            egui::ComboBox::from_id_salt(("street tiles", i)).width(130.0).selected_text(tiles_name(now)).show_ui(ui, |ui| {
                                for t in Tiles::ALL {
                                    if ui.selectable_label(t == now, tiles_name(t)).clicked() {
                                        e.tiles = Some(t);
                                    }
                                }
                            });
                        });
                    });
                    let plain = was == Edit { ways: was.ways.clone(), ..Default::default() };
                    if ui.add_enabled(!plain, egui::Button::new(Icon::Undo.text(15.0)).small().frame(false)).on_hover_text(tr("Back to what was found", "Back to what was found")).clicked() {
                        e = Edit { ways: r.ways.clone(), ..Default::default() };
                    }
                    ui.end_row();
                    if here {
                        over = Some(r.key.clone());
                    }
                    if e != was {
                        set = Some((i, e));
                    }
                }
            });
        });
        self.over = over;
        if let Some((i, e)) = set {
            let key = self.rows[i].key.clone();
            if e == (Edit { ways: e.ways.clone(), ..Default::default() }) {
                self.edits.remove(&key);
            } else {
                self.edits.insert(key, e);
            }
            self.changed = Some(std::time::Instant::now());
        }
        let ready = self.design.is_some() && self.job.is_none() && self.changed.is_none();
        ui.horizontal(|ui| {
            if ui.add_enabled(ready && n > 0, egui::Button::new(RichText::new(tr("Make the streets (one undo step)", "Make the streets (one undo step)")).strong())).clicked() {
                self.make = true;
            }
            if !ready {
                ui.spinner();
            }
        });
    }

    fn stop(&mut self) {
        if let Some(Job::Look(p, _)) = &self.job {
            p.stop.store(true, Ordering::Relaxed);
        }
        self.job = None;
    }

    fn redesign(&mut self, ctx: &egui::Context) {
        let Some(f) = self.found.clone() else { return };
        let (tx, rx) = channel();
        let (e, c) = (self.edits.clone(), ctx.clone());
        std::thread::spawn(move || {
            let _ = tx.send(streets::design(&f, &e, 1));
            c.request_repaint();
        });
        self.changed = None;
        self.job = Some(Job::Design(rx));
    }

    /// A design came: its list (streets left out stay on it, to be taken back), its lines.
    fn take(&mut self, d: rn::Design, rows: Vec<Row>) {
        let old: Vec<Row> = std::mem::take(&mut self.rows).into_iter().filter(|r| self.edits.get(&r.key).is_some_and(|e| e.off) && !rows.iter().any(|n| n.key == r.key)).collect();
        self.rows = rows;
        self.rows.extend(old);
        self.rows.sort_by(|a, b| b.kind.rank().cmp(&a.kind.rank()).then(b.length.total_cmp(&a.length)));
        let of: HashMap<i64, (&String, From)> = self.rows.iter().flat_map(|r| r.ways.iter().map(move |w| (*w, (&r.key, r.from)))).collect();
        self.lines = d
            .streets
            .iter()
            .filter_map(|s| {
                let (k, f) = d.net.streets[s.street].ways.iter().find_map(|w| of.get(w))?;
                Some(((*k).clone(), rn::geom::chain_points(&s.segs, 6.0), *f))
            })
            .collect();
        self.design = Some(d);
    }

    /// The work asked for, and what came of it.
    pub fn tick(&mut self, ctx: &egui::Context, ed: &mut Editor, assets: Option<&mut Assets>, roots: Option<&Roots>, place: Option<Georef>, picture: Option<(Source, GeoPrefs)>) {
        let (Some(assets), Some(roots)) = (assets, roots) else { return };
        if std::mem::take(&mut self.look) {
            if let (Some(g), Some(doc)) = (place, ed.doc.as_ref()) {
                let (lo, hi) = doc.tiles.keys().fold((DVec2::splat(f64::MAX), DVec2::splat(f64::MIN)), |(a, b), k| (a.min(tile_origin(*k)), b.max(tile_origin(*k) + DVec2::splat(tile_size()))));
                let zone: Option<Zone> = self.area.zone.filter(|_| !self.whole);
                let clip = zone.map(|z| z.bounds()).map(|(a, b)| (a.max(lo), b.min(hi))).unwrap_or((lo, hi));
                let left_hand = doc.global.left_hand_traffic;
                let have = if self.opt.keep { lines_of(ed, assets) } else { Vec::new() };
                let req = Request { zone, clip, place: g, left_hand, have, service: self.opt.service };
                self.forget();
                self.status = None;
                let p = Arc::new(Progress::default());
                let (tx, rx) = channel();
                let (q, c, pic) = (p.clone(), ctx.clone(), picture.filter(|_| self.opt.picture));
                std::thread::spawn(move || {
                    let _ = tx.send(streets::find(&req, pic.as_ref(), &q));
                    c.request_repaint();
                });
                self.job = Some(Job::Look(p, rx));
            }
        }
        match self.job.take() {
            Some(Job::Look(p, rx)) => match rx.try_recv() {
                Ok(Ok((f, note))) => {
                    if f.ways.is_empty() {
                        self.status = Some((if f.already > 0 { tr("Every street there is on the map already", "Every street there is on the map already") } else { tr("OpenStreetMap has no streets there", "OpenStreetMap has no streets there") }.into(), false));
                    } else {
                        self.status = note.map(|e| (format!("{} ({e})", tr("The satellite picture could not be had: usual widths are used.", "The satellite picture could not be had: usual widths are used.")), true));
                        self.found = Some(Arc::new(f));
                        self.redesign(ctx);
                    }
                }
                Ok(Err(e)) => self.status = (!e.is_empty()).then(|| (format!("{} {e}", tr("Download failed:", "Скачать не удалось:")), true)),
                Err(std::sync::mpsc::TryRecvError::Empty) => self.job = Some(Job::Look(p, rx)),
                Err(_) => {}
            },
            Some(Job::Design(rx)) => match rx.try_recv() {
                Ok((d, rows)) => self.take(d, rows),
                Err(std::sync::mpsc::TryRecvError::Empty) => self.job = Some(Job::Design(rx)),
                Err(_) => self.status = Some((tr("The plan could not be made (see the log)", "План составить не удалось (см. журнал)").into(), true)),
            },
            None => {}
        }
        if self.job.is_none() && self.changed.is_some_and(|t| t.elapsed().as_millis() > 350) {
            self.redesign(ctx);
        }
        if std::mem::take(&mut self.make) {
            if let (Some(f), Some(d)) = (self.found.clone(), self.design.as_ref()) {
                let own = if self.opt.own { types_of(ed, assets) } else { Vec::new() };
                if let Some(l) = looks(roots, self.opt.photos, own) {
                    let rep = build(ed, assets, roots, &f, d, &l);
                    for p in &rep.problems {
                        log::info!("streets of a zone: {p}");
                    }
                    let mut text = format!("{} {} · {} {}", tr("Streets made:", "Streets made:"), rep.streets, tr("junctions:", "перекрёстков:"), rep.junctions);
                    if self.opt.own {
                        text += &format!(" · {} {}", tr("with your own road types:", "with your own road types:"), rep.own);
                    }
                    ed.toast(text.clone());
                    self.forget();
                    self.status = Some((text, false));
                } else {
                    self.status = Some((tr("No asphalt texture was found in the installation's Texture folder", "No asphalt texture was found in the installation's Texture folder").into(), true));
                }
            }
        }
        if self.job.is_some() || self.changed.is_some() {
            ctx.request_repaint_after(std::time::Duration::from_millis(100));
        }
    }
}

#[cfg(test)]
#[path = "ui_streets_tests.rs"]
mod tests;
