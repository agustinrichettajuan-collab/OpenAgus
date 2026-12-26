//! What the tools make, drawn by the editor's own renderer into pictures, to look at
//! (`LOOK_OUT=dir`; needs a graphics device, a software one will do).

use super::median_tests::settle;
use super::*;
use crate::camera::Camera;
use crate::gpu::Gpu;
use crate::render::Renderer;

/// The view of `at` from `far` metres, `yaw` and `pitch` as the camera has them, `hour` of the
/// day, written to `out`.
#[allow(clippy::too_many_arguments)]
pub(super) fn look(ed: &mut Editor, a: &mut Assets, d: &std::path::Path, out: &str, at: DVec3, far: f64, yaw: f64, pitch: f64, hour: f32) {
    // (`LOOK_WIDE`: as large as the pictures of the whole window)
    let (w, h) = if std::env::var_os("LOOK_WIDE").is_some() { (1920u32, 1000u32) } else { (1280, 720) };
    let quality = crate::render::quality::Quality::High;
    let gpu = Gpu::headless(w, h, quality.samples()).unwrap();
    let mut r = Renderer::new(&gpu, quality);
    r.roots = vec![d.join("content"), d.join("omsi")];
    r.daytime = Some(crate::render::daylight::at_map(hour, &ed.doc.as_ref().unwrap().traffic.timezone));
    let mut cam = Camera::default();
    (cam.fov_y, cam.yaw, cam.pitch) = (50f32.to_radians(), yaw, pitch);
    cam.jump_to(at, far);
    cam.snap();
    let target = gpu.device.create_texture(&wgpu::TextureDescriptor { label: None, size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 }, mip_level_count: 1, sample_count: 1, dimension: wgpu::TextureDimension::D2, format: gpu.scene_format, usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC, view_formats: &[] });
    let view = target.create_view(&Default::default());
    let mut good = 0;
    for _ in 0..400 {
        a.poll();
        let mut x = ed.extras(&cam, a);
        x.grid = false;
        r.sync(&gpu, ed.doc.as_ref().unwrap(), a, &x, &cam);
        let mut enc = gpu.device.create_command_encoder(&Default::default());
        r.draw(&gpu, &mut enc, &view, &cam, &x, [0.0, 0.0, w as f32, h as f32]);
        gpu.queue.submit([enc.finish()]);
        let _ = gpu.device.poll(wgpu::PollType::wait_indefinitely());
        good = if r.settled(a) { good + 1 } else { 0 };
        if good >= 3 { break }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    println!("LOOK {out}: {} frames good, {}", good, r.progress());
    crate::app::read_frame(&gpu, &target).unwrap().save(out).unwrap();
}

/// The program's windows as `frame` lays them out, drawn into a picture (`w` by `h`).
pub(crate) fn look_ui(out: &str, w: u32, h: u32, mut frame: impl FnMut(&egui::Context)) {
    let gpu = Gpu::headless(w, h, 1).unwrap();
    let ctx = egui::Context::default();
    crate::ui::style(&ctx);
    crate::theme::Choice::from_code("dark").apply(&ctx);
    let format = gpu.scene_format;
    let mut r = egui_wgpu::Renderer::new(&gpu.device, format, egui_wgpu::RendererOptions { msaa_samples: 1, depth_stencil_format: None, dithering: false, predictable_texture_filtering: false });
    let target = gpu.device.create_texture(&wgpu::TextureDescriptor { label: None, size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 }, mip_level_count: 1, sample_count: 1, dimension: wgpu::TextureDimension::D2, format, usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC, view_formats: &[] });
    let view = target.create_view(&Default::default());
    for n in 0..12 {
        let input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(w as f32, h as f32))), time: Some(n as f64 * 0.2), ..Default::default() };
        let full = ctx.run_ui(input, |ui| {
            let ctx = ui.ctx().clone();
            crate::theme::sync(&ctx);
            frame(&ctx);
        });
        for (id, d) in &full.textures_delta.set {
            r.update_texture(&gpu.device, &gpu.queue, *id, d);
        }
        let prims = ctx.tessellate(full.shapes, 1.0);
        let sd = egui_wgpu::ScreenDescriptor { size_in_pixels: [w, h], pixels_per_point: 1.0 };
        let mut enc = gpu.device.create_command_encoder(&Default::default());
        let extra = r.update_buffers(&gpu.device, &gpu.queue, &mut enc, &prims, &sd);
        {
            let pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: None,
                color_attachments: &[Some(wgpu::RenderPassColorAttachment { view: &view, depth_slice: None, resolve_target: None, ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color { r: 0.05, g: 0.08, b: 0.05, a: 1.0 }), store: wgpu::StoreOp::Store } })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            r.render(&mut pass.forget_lifetime(), &prims, &sd);
        }
        gpu.queue.submit(extra.into_iter().chain([enc.finish()]));
        std::thread::sleep(std::time::Duration::from_millis(30));
    }
    crate::app::read_frame(&gpu, &target).unwrap().save(out).unwrap();
}

#[test]
fn tools_to_look_at() {
    let Ok(out) = std::env::var("LOOK_OUT") else { return };
    std::fs::create_dir_all(&out).unwrap();
    let to = |n: &str| format!("{out}/{n}.png");
    let only = std::env::var("LOOK_ONLY").unwrap_or_default();
    let on = |n: &str| only.is_empty() || only.contains(n);
    if on("under") {
        let (mut ed, mut a, d) = super::bridge_tests::under_a_street("lookunder", 8.0);
        let at = DVec3::new(300., 150., 0.);
        look(&mut ed, &mut a, &d, &to("under_off"), at, 90.0, 40.0, 38.0, 13.0);
        ed.see_under(true);
        look(&mut ed, &mut a, &d, &to("under_on"), at, 90.0, 40.0, 38.0, 13.0);
        look(&mut ed, &mut a, &d, &to("under_top"), at, 120.0, 0.0, 80.0, 13.0);
        let _ = std::fs::remove_dir_all(d);
    }
    let streets = |n: &str| super::lane_tests::streets(n, &[(true, [(20., 150.), (580., 150.)]), (true, [(300., 30.), (300., 270.)]), (true, [(420., 30.), (420., 270.)])]);
    if on("flow") {
        let (mut ed, mut a, d, _, _) = streets("lookflow");
        ed.set_tool(crate::editor::Tool::Roads);
        ed.flows.on = true;
        for p in [(360., 150.), (300., 60.), (420., 60.), (420., 60.)] {
            ed.cursor = Some(DVec3::new(p.0, p.1, 0.0));
            ed.flow_click(&mut a);
            settle(&mut ed, &mut a);
        }
        ed.cursor = Some(DVec3::new(360., 150., 0.0));
        ed.cursor_in_view = true;
        look(&mut ed, &mut a, &d, &to("flow"), DVec3::new(360., 140., 0.), 150.0, 0.0, 55.0, 13.0);
        let _ = std::fs::remove_dir_all(d);
    }
    if on("ways") {
        // (two one-way streets and an avenue, one of them selected, and a road half drawn)
        let (mut ed, mut a, d, _, _) = streets("lookways");
        ed.set_tool(crate::editor::Tool::Roads);
        ed.flows.on = true;
        for p in [(300., 60.), (420., 60.), (420., 60.)] {
            ed.cursor = Some(DVec3::new(p.0, p.1, 0.0));
            ed.flow_click(&mut a);
            settle(&mut ed, &mut a);
        }
        ed.flows.on = false;
        ed.cursor = Some(DVec3::new(350., 120., 0.0));
        ed.cursor_in_view = true;
        look(&mut ed, &mut a, &d, &to("ways_near"), DVec3::new(360., 140., 0.), 150.0, 0.0, 55.0, 13.0);
        super::aim_tests::click(&mut ed, &mut a, (330., 60.));
        ed.cursor = Some(DVec3::new(400., 100., 0.0));
        ed.replan = true;
        ed.tick(&mut a, 0.0, false);
        look(&mut ed, &mut a, &d, &to("ways_draw"), DVec3::new(360., 100., 0.), 130.0, 20.0, 50.0, 13.0);
        let _ = std::fs::remove_dir_all(d);
    }
    if on("mouth") {
        // (a street of three pictures, as most have, down into a tunnel and up again)
        let (mut ed, mut a, d, _, _) = super::lane_tests::streets("lookmouth", &[(true, [(300., 30.), (300., 270.)])]);
        ed.snap_angle = false;
        ed.keep_drawing = true;
        super::aim_tests::click(&mut ed, &mut a, (60., 150.));
        ed.bridges.raise = -9.0;
        super::aim_tests::click(&mut ed, &mut a, (240., 150.));
        super::aim_tests::click(&mut ed, &mut a, (360., 150.));
        ed.bridges.raise = 0.0;
        super::aim_tests::click(&mut ed, &mut a, (540., 150.));
        ed.right_click();
        for _ in 0..4 { settle(&mut ed, &mut a) }
        ed.select(None);
        ed.set_tool(crate::editor::Tool::Select);
        look(&mut ed, &mut a, &d, &to("mouth"), DVec3::new(197., 150., -4.2), 24.0, 78.0, 6.0, 13.0);
        look(&mut ed, &mut a, &d, &to("mouth_above"), DVec3::new(190., 150., -3.0), 45.0, 60.0, 32.0, 13.0);
        let _ = std::fs::remove_dir_all(d);
    }
    for (name, kind, x, slant) in [("lc_long", crate::level_crossing::Kind::One, 330.0, 0.0), ("lc_near", crate::level_crossing::Kind::One, 312.0, 0.0), ("lc_near_half", crate::level_crossing::Kind::Half, 312.0, 12.0)] {
        if !on(name) { continue }
        let (mut ed, mut a, d, _, _) = streets(name);
        let dir = roads::dir(slant);
        for by in [0.0, 4.2] {
            let from = DVec2::new(x + by / dir.y, 150.) - dir * 125.0;
            super::level_crossing_tests::track(&mut ed, &mut a, &d, (from.x, from.y), slant, 250.0, 0.0);
        }
        (ed.level.settings.kind, ed.level.settings.hut) = (kind, true);
        super::level_crossing_tests::press(&mut ed, &mut a, (x, 150.));
        println!("SHOW {name}: {:?}", ed.toasts.iter().map(|t| t.text.clone()).collect::<Vec<_>>());
        for _ in 0..4 { settle(&mut ed, &mut a) }
        ed.select(None);
        ed.set_tool(crate::editor::Tool::Select);
        look(&mut ed, &mut a, &d, &to(name), DVec3::new(x + 1.0, 150., 0.5), 34.0, 60.0, 26.0, 13.0);
        look(&mut ed, &mut a, &d, &to(&format!("{name}_top")), DVec3::new(x - 3.0, 150., 0.0), 48.0, 0.0, 88.0, 13.0);
        if name == "lc_long" {
            look(&mut ed, &mut a, &d, &to("lc_barandas"), DVec3::new(x - 4.0, 145., 0.8), 11.0, 60.0, 14.0, 13.0);
            look(&mut ed, &mut a, &d, &to("lc_barandas2"), DVec3::new(x - 3.0, 146., 0.8), 17.0, -50.0, 16.0, 13.0);
        }
        let _ = std::fs::remove_dir_all(d);
    }
    for (name, kind, side, hour) in [("poles_wood", crate::pole_model::Kind::Wood, super::pole_tool::Side::Clicked, 13.0), ("poles_arm", crate::pole_model::Kind::Arm, super::pole_tool::Side::Both, 17.0), ("poles_night", crate::pole_model::Kind::Concrete, super::pole_tool::Side::Clicked, 23.0), ("poles_lantern", crate::pole_model::Kind::Lantern, super::pole_tool::Side::Both, 13.0)] {
        if !on(name) { continue }
        let (mut ed, mut a, d, _, _) = streets(name);
        ed.set_tool(crate::editor::Tool::Roads);
        ed.poles.settings.choose(kind);
        (ed.poles.settings.side, ed.poles.settings.on_through) = (side, true);
        ed.poles.on = true;
        ed.cursor = Some(DVec3::new(150., 146., 0.0));
        ed.pole_click(&mut a);
        ed.poles.on = false;
        settle(&mut ed, &mut a);
        look(&mut ed, &mut a, &d, &to(name), DVec3::new(275., 148., 3.), 34.0, 68.0, 6.0, hour);
        let _ = std::fs::remove_dir_all(d);
    }
    // (every kind of post, one beside the other; the province's stops)
    if on("poles_all") {
        let (mut ed, mut a, d, _, _) = streets("poles_all");
        let content = ed.content_dir.clone().unwrap();
        for (i, k) in crate::pole_model::Kind::ALL.into_iter().enumerate() {
            let (tall, _) = k.usual();
            let look = crate::pole_model::Look { kind: k, tall, arm: 1.8, glow: Default::default(), lamp: matches!(k, crate::pole_model::Kind::Wood | crate::pole_model::Kind::Bundle), transformer: k == crate::pole_model::Kind::Concrete };
            let file = look.file(&content).unwrap();
            let o = MapObject { file, id: 900_000 + i as i64, pos: [60.0 + i as f64 * 5.2, 160.0, 0.0], rot: [0.0; 3], ..Default::default() };
            ed.doc.as_mut().unwrap().tiles.get_mut(&(0, 0)).unwrap().tile.objects.push(o);
        }
        settle(&mut ed, &mut a);
        look(&mut ed, &mut a, &d, &to("poles_all"), DVec3::new(76., 160., 5.), 44.0, 0.0, 4.0, 13.0);
        look(&mut ed, &mut a, &d, &to("poles_all2"), DVec3::new(112., 160., 5.), 44.0, 0.0, 4.0, 13.0);
        look(&mut ed, &mut a, &d, &to("poles_low"), DVec3::new(83., 160., 2.8), 14.0, 0.0, 3.0, 13.0);
        let _ = std::fs::remove_dir_all(d);
    }
    for (name, kind, yaw) in [("prov_safe", crate::stop_model::Kind::Safe, 40.0), ("prov_sheet", crate::stop_model::Kind::Sheet, 10.0), ("prov_cement", crate::stop_model::Kind::Cement, 35.0)] {
        if !on(name) { continue }
        let (mut ed, mut a, d, _, _) = streets(name);
        ed.stops.settings = super::stop_tool::Settings { kind, tint: kind.usual().unwrap(), name: "Derqui".into(), ..Default::default() };
        ed.stops.on = true;
        ed.cursor = Some(DVec3::new(160., 154., 0.0));
        ed.plan_road(&mut a);
        ed.stop_click(&mut a, &Library::default());
        println!("SHOW {name} {:?}", ed.toasts.iter().map(|t| t.text.clone()).collect::<Vec<_>>());
        ed.stops.on = false;
        ed.select(None);
        ed.set_tool(crate::editor::Tool::Select);
        settle(&mut ed, &mut a);
        look(&mut ed, &mut a, &d, &to(name), DVec3::new(160., 156., 1.4), 7.5, yaw, 4.0, 13.0);
        look(&mut ed, &mut a, &d, &to(&format!("{name}_b")), DVec3::new(160., 156., 1.4), 8.0, -40.0, 8.0, 13.0);
        let _ = std::fs::remove_dir_all(d);
    }
    for (name, style) in [("stop_amber", crate::stop_model::Style::Amber), ("stop_screened", crate::stop_model::Style::Screened), ("stop_mesh", crate::stop_model::Style::Mesh), ("stop_green", crate::stop_model::Style::Green)] {
        if !on(name) { continue }
        let (mut ed, mut a, d, _, _) = streets(name);
        let (tint, totem) = style.usual();
        ed.stops.settings = super::stop_tool::Settings { style, tint, totem, width: 2.2, name: "Derqui".into(), ..Default::default() };
        ed.stops.on = true;
        ed.cursor = Some(DVec3::new(160., 146., 0.0));
        ed.plan_road(&mut a);
        ed.stop_click(&mut a, &Library::default());
        ed.stops.on = false;
        ed.select(None);
        settle(&mut ed, &mut a);
        look(&mut ed, &mut a, &d, &to(name), DVec3::new(158., 146., 1.6), 14.0, 122.0, 5.0, 13.0);
        let _ = std::fs::remove_dir_all(d);
    }
}
