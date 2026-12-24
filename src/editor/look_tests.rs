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
    let (w, h) = (1280u32, 720u32);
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
