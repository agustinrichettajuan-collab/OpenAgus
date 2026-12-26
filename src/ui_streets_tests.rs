use super::*;

/// The blocks of [`crate::editor::photo_street_tests`] as if found on the map.
fn found() -> Found {
    let i = crate::editor::photo_street_tests::blocks(rn::Region::Argentina);
    let mut f = Found { ways: i.ways, clip: (i.clip.min, i.clip.max), region: i.region, ..Default::default() };
    let seen = |w: f64, b: Option<f64>, p| crate::mapgen::sight::Seen { width: w, boulevard: b, offset: 0.0, paved: p, length: 300.0 };
    use crate::mapgen::sight::Paved as P;
    for (id, s) in [(1, seen(15.6, None, P::Asphalt)), (2, seen(8.1, None, P::Asphalt)), (3, seen(7.8, None, P::Concrete)), (20, seen(6.2, None, P::Earth)), (23, seen(15.2, Some(3.4), P::Asphalt))] {
        f.seen.insert(id, s);
    }
    f
}

fn settled(z: &mut StreetsUi) {
    let (d, rows) = streets::design(z.found.as_ref().unwrap(), &z.edits, 1);
    z.take(d, rows);
}

#[test]
fn a_street_left_out_stays_on_the_list_to_be_taken_back() {
    let mut z = StreetsUi { open: true, found: Some(Arc::new(found())), ..Default::default() };
    settled(&mut z);
    let n = z.rows.len();
    assert_eq!(n, 7);
    let r = z.rows.iter().find(|r| r.name == "Pola").unwrap().clone();
    z.edits.insert(r.key.clone(), Edit { ways: r.ways.clone(), off: true, ..Default::default() });
    settled(&mut z);
    assert!(z.rows.len() == n && !z.lines.iter().any(|l| l.0 == r.key));
    z.edits.clear();
    settled(&mut z);
    assert!(z.rows.len() == n && z.lines.iter().any(|l| l.0 == r.key));
}

#[test]
fn window_to_look_at() {
    let Ok(out) = std::env::var("LOOK_OUT") else { return };
    crate::i18n::set(crate::i18n::from_code("es"));
    let area = Area { zone: Some(Zone::new(DVec2::ZERO, DVec2::new(600.0, 300.0), DVec2::X)), ..Default::default() };
    let mut z = StreetsUi { open: true, area, found: Some(Arc::new(found())), ..Default::default() };
    settled(&mut z);
    let ed = Editor::default();
    crate::editor::look_tests::look_ui(&format!("{out}/calles_zona.png"), 960, 520, |ctx| {
        z.window(ctx, &ed, Some(Georef::Local { at: DVec2::ZERO, lat: -34.69, lon: -58.64, rot: 0.0 }), Some("Esri World Imagery"));
    });
}
