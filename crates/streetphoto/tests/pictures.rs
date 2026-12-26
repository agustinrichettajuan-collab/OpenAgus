//! Every picture runs on into itself, and (`LOOK_OUT=dir`) is written out to look at.
use openmapper_streetphoto::*;

fn street(surface: Road, width: f32, lanes: usize, wear: f32, px: (u32, u32)) -> RgbImage {
    let lw = width / lanes as f32;
    let white = [226, 224, 216];
    let mut paint = Vec::new();
    if lanes >= 2 && surface != Road::Dirt && surface != Road::Sett {
        for dx in [-0.11, 0.11] {
            paint.push(Paint { x: width / 2.0 + dx, width: 0.12, color: [212, 168, 58], dash: None });
        }
        for i in (1..lanes).filter(|i| *i != lanes / 2) {
            paint.push(Paint { x: i as f32 * lw, width: 0.12, color: white, dash: Some((3.0, 9.0)) });
        }
    }
    roadway(&Roadway { surface, width, len: 18.0, lanes: (0..lanes).map(|i| Lane { x: (i as f32 + 0.5) * lw, width: lw }).collect(), paint, wear, seed: 5, px })
}

/// The step between the first and last rows is no larger than those between other rows.
fn seamless(img: &RgbImage) {
    let (w, h) = img.dimensions();
    let step = |a: u32, b: u32| (0..w).map(|x| (0..3).map(|c| (img.get_pixel(x, a).0[c] as f32 - img.get_pixel(x, b).0[c] as f32).abs()).sum::<f32>()).sum::<f32>() / w as f32;
    let usual: f32 = (0..h - 1).step_by(7).map(|y| step(y, y + 1)).fold(0.0, f32::max);
    assert!(step(h - 1, 0) <= usual * 1.15, "a seam of {} where rows differ by {usual} at most", step(h - 1, 0));
}

#[test]
fn every_picture_runs_on_into_itself() {
    let out = std::env::var("LOOK_OUT").ok();
    let px = if out.is_some() { (1024, 2048) } else { (128, 256) };
    for s in Road::ALL {
        let img = street(s, if s == Road::Concrete { 14.0 } else { 8.0 }, if s == Road::Concrete { 4 } else { 2 }, 0.45, px);
        seamless(&img);
        let p = plain(s, 6.0, px.0);
        seamless(&p);
        if let Some(o) = &out {
            img.save(format!("{o}/foto_{}.png", s.code())).unwrap();
            p.save(format!("{o}/foto_{}_cruce.png", s.code())).unwrap();
        }
    }
    for (k, w) in [Walk::Mixed, Walk::Tiles, Walk::Cement, Walk::Slabs, Walk::Sett, Walk::Dirt].into_iter().enumerate() {
        let img = footway(&Footway { paving: w, width: 2.5, verge: k % 2 == 1, gutter: 0.5, granite: w == Walk::Sett, seed: 3, px: (px.0 / 2, px.1) });
        seamless(&img);
        if let Some(o) = &out {
            img.save(format!("{o}/foto_vereda_{}.png", w.code())).unwrap();
        }
    }
    seamless(&verge(2.0, 5.0, (px.0 / 2, px.0)));
}
