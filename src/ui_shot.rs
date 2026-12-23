//! A window drawn into a picture without a graphics card, to look at in tests.

use std::collections::HashMap;

use egui::{epaint::ImageDelta, ImageData, TextureId};
use image::{Rgba, RgbaImage};

#[derive(Default)]
pub struct Shot {
    textures: HashMap<TextureId, egui::ColorImage>,
}

impl Shot {
    fn take(&mut self, id: TextureId, d: &ImageDelta) {
        let ImageData::Color(new) = &d.image;
        match (d.pos, self.textures.get_mut(&id)) {
            (Some([x, y]), Some(old)) => {
                for r in 0..new.height() {
                    let to = (y + r) * old.size[0] + x;
                    old.pixels[to..to + new.width()].copy_from_slice(&new.pixels[r * new.width()..(r + 1) * new.width()]);
                }
            }
            _ => {
                self.textures.insert(id, (**new).clone());
            }
        }
    }

    /// A frame's textures taken in and, where a size is given, its picture.
    pub fn frame(&mut self, ctx: &egui::Context, out: egui::FullOutput, size: Option<(u32, u32)>) -> Option<RgbaImage> {
        for (id, d) in &out.textures_delta.set {
            self.take(*id, d);
        }
        let (w, h) = size?;
        let mut img = RgbaImage::from_pixel(w, h, Rgba([90, 100, 80, 255]));
        for p in ctx.tessellate(out.shapes, 1.0) {
            let egui::epaint::Primitive::Mesh(m) = &p.primitive else { continue };
            let Some(tex) = self.textures.get(&m.texture_id) else { continue };
            let c = p.clip_rect;
            for t in m.indices.chunks_exact(3) {
                let v = [0, 1, 2].map(|i| m.vertices[t[i] as usize]);
                let e = |a: egui::Pos2, b: egui::Pos2, x: f32, y: f32| (b.x - a.x) * (y - a.y) - (b.y - a.y) * (x - a.x);
                let area = e(v[0].pos, v[1].pos, v[2].pos.x, v[2].pos.y);
                if area.abs() < 1e-6 {
                    continue;
                }
                let r = egui::Rect::from_points(&v.map(|q| q.pos)).intersect(c).intersect(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(w as f32, h as f32)));
                if !r.is_positive() {
                    continue;
                }
                for y in r.min.y.floor() as u32..(r.max.y.ceil() as u32).min(h) {
                    for x in r.min.x.floor() as u32..(r.max.x.ceil() as u32).min(w) {
                        let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
                        let k = [e(v[1].pos, v[2].pos, px, py) / area, e(v[2].pos, v[0].pos, px, py) / area, e(v[0].pos, v[1].pos, px, py) / area];
                        if k.iter().any(|k| *k < 0.0) || !c.contains(egui::pos2(px, py)) {
                            continue;
                        }
                        let mix = |f: &dyn Fn(usize) -> f32| k[0] * f(0) + k[1] * f(1) + k[2] * f(2);
                        let (u, s) = (mix(&|i| v[i].uv.x), mix(&|i| v[i].uv.y));
                        let tx = ((u * tex.size[0] as f32) as usize).min(tex.size[0] - 1);
                        let ty = ((s * tex.size[1] as f32) as usize).min(tex.size[1] - 1);
                        let t = tex.pixels[ty * tex.size[0] + tx].to_array();
                        let a = mix(&|i| v[i].color.a() as f32) / 255.0 * t[3] as f32 / 255.0;
                        let under = img.get_pixel_mut(x, y);
                        for n in 0..3 {
                            let over = mix(&|i| v[i].color.to_array()[n] as f32) * t[n] as f32 / 255.0;
                            under.0[n] = (over + under.0[n] as f32 * (1.0 - a)).clamp(0.0, 255.0) as u8;
                        }
                    }
                }
            }
        }
        Some(img)
    }
}
