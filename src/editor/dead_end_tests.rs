//! Streets that end: closed, with a bulb, changed, and drawn on from.

use super::line236_tests::draw;
use super::median_tests::{drawn, only, settle, ways};
use super::*;

#[test]
fn a_street_ends_in_a_kerb_or_a_bulb() {
    let (mut ed, mut a, d) = drawn("deadend", 2.0, true, &[(false, [(40., 150.), (120., 150.)])], false);
    let Some((k, id, _)) = crate::switches::spline_at(ed.doc.as_ref().unwrap(), DVec2::new(100.0, 150.0), 3.0) else { panic!() };
    let arm = ed.free_end_of(&mut a, k, id, DVec2::new(118.0, 150.0)).expect("a free end");
    ed.make_dead_end(&mut a, arm, 0.0).expect("closed");
    settle(&mut ed, &mut a);
    let at = only(&ed);
    assert!(ways(&ed, &d, at).is_empty(), "nothing drives on past it");
    // the other end is free still, this one is not
    assert!(ed.free_end_of(&mut a, k, id, DVec2::new(118.0, 150.0)).is_some_and(|e| !e.at_end || e.id != id));
    // a bulb instead: the lane in goes round and out
    let mut o = ed.junction_options_of(at.0, at.1);
    assert_eq!(o.dead_end, Some(0.0));
    o.dead_end = Some(9.0);
    ed.set_junction_options(at.1, o);
    settle(&mut ed, &mut a);
    let at = only(&ed);
    let w = ways(&ed, &d, at);
    assert_eq!(w.len(), 1, "{w:?}");
    let (s, e) = (w[0][0], *w[0].last().unwrap());
    assert!((s.x - 120.0).abs() < 0.05 && (e.x - 120.0).abs() < 0.05 && s.y < 150.0 && e.y > 150.0, "in on the right, out on the other side: {s} {e}");
    let far = w[0].iter().map(|p| p.x).fold(0.0, f64::max);
    assert!((far - 120.0 - 9.0 * 2.0).abs() < 5.0, "round the bulb: {far}");
    let dirs: Vec<DVec2> = w[0].windows(2).map(|p| p[1] - p[0]).filter(|d| d.length() > 0.02).map(|d| d.normalize()).collect();
    assert!(dirs.windows(2).all(|d| d[0].dot(d[1]) > 0.97), "no corner on the way round");
    // made again, it is kept; one step back it is the closed one
    ed.remake_junction(at.1);
    settle(&mut ed, &mut a);
    let at = only(&ed);
    assert_eq!(ed.junction_options_of(at.0, at.1).dead_end, Some(9.0));
    ed.undo();
    settle(&mut ed, &mut a);
    ed.undo();
    settle(&mut ed, &mut a);
    ed.junction_options.clear();
    let at = only(&ed);
    assert_eq!(ed.junction_options_of(at.0, at.1).dead_end, Some(0.0));
    let _ = std::fs::remove_dir_all(d);
}

/// A street drawn across where another had ended: an ordinary junction, the dead end gone.
#[test]
fn a_street_drawn_across_a_dead_end_opens_it() {
    let (mut ed, mut a, d) = drawn("deadopen", 2.0, true, &[(false, [(40., 150.), (120., 150.)])], false);
    let (k, id, _) = crate::switches::spline_at(ed.doc.as_ref().unwrap(), DVec2::new(100.0, 150.0), 3.0).unwrap();
    let arm = ed.free_end_of(&mut a, k, id, DVec2::new(118.0, 150.0)).unwrap();
    ed.make_dead_end(&mut a, arm, 0.0).unwrap();
    settle(&mut ed, &mut a);
    draw(&mut ed, &mut a, &[DVec2::new(121.0, 60.0), DVec2::new(121.0, 240.0)]);
    settle(&mut ed, &mut a);
    let at = only(&ed);
    let o = ed.junction_options_of(at.0, at.1);
    assert_eq!(o.dead_end, None);
    assert!(ways(&ed, &d, at).len() >= 6);
    let _ = std::fs::remove_dir_all(d);
}

/// `ENDS_OUT=dir`: both kinds, to draw them.
#[test]
fn ends_to_look_at() {
    let Ok(out) = std::env::var("ENDS_OUT") else { return };
    for (on, r) in [(false, 0.0), (true, 9.0)] {
        let (mut ed, mut a, d) = drawn(&format!("endlook{on}"), 2.0, true, &[(false, [(40., 150.), (120., 150.)])], false);
        let (k, id, _) = crate::switches::spline_at(ed.doc.as_ref().unwrap(), DVec2::new(100.0, 150.0), 3.0).unwrap();
        let arm = ed.free_end_of(&mut a, k, id, DVec2::new(118.0, 150.0)).unwrap();
        ed.make_dead_end(&mut a, arm, r).unwrap();
        settle(&mut ed, &mut a);
        let j = only(&ed);
        let o = ed.doc.as_ref().unwrap().object(j.0, j.1).unwrap();
        let f = omsi_cfg::resolve_path(&d.join("content"), &o.file);
        let mut s = format!("O {} {} {} {}\n", o.pos[0], o.pos[1], o.rot[0], f.with_file_name("model").join(f.file_name().unwrap()).with_extension("x").display());
        for w in ways(&ed, &d, j) {
            s += &format!("W {}\n", w.iter().map(|p| format!("{:.3},{:.3}", p.x, p.y)).collect::<Vec<_>>().join(" "));
        }
        std::fs::write(format!("{out}/median_t_{on}.txt"), s).unwrap();
    }
}
