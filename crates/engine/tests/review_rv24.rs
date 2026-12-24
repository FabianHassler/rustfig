#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! RV24 (review 2026-12-23, careful read of the commands).

use rustfig_engine::Engine;
use serde_json::json;

/// An ellipse's corner moved onto its center (or in line with it) is
/// refused; xfig made an ellipse of radius 0.
#[test]
fn an_ellipse_keeps_a_size() {
    let mut e = Engine::new();
    e.execute("shape.ellipse", &json!({"cx": 1200, "cy": 1200, "rx": 600, "ry": 300}))
        .unwrap();
    let id = e.doc().objects[0].id.0;
    for (x, y) in [(1200.0, 1200.0), (1800.0, 1200.0)] {
        let r = e.execute("point.move", &json!({"id": id, "index": 1, "x": x, "y": y}));
        assert!(r.is_err(), "{x} {y}: {r:?}");
    }
    e.execute("point.move", &json!({"id": id, "index": 1, "x": 1800.0, "y": 1500.0}))
        .unwrap();
}

/// A merged figure's warnings come back, as File > Open gives them.
#[test]
fn merge_reports_the_warnings() {
    let mut e = Engine::new();
    let fig = "#FIG 3.2\nLandscape\nCenter\nInches\nLetter\n100.00\nSingle\n-2\n1200 2\n\
               2 5 0 1 0 -1 50 -1 -1 0.000 0 0 -1 0 0 5\n\t0 missing-picture.png\n\
               \t0 0 1200 0 1200 1200 0 1200 0 0\n";
    let r = e.execute("file.merge_data", &json!({"data": fig})).unwrap();
    let w = r["warnings"].as_array().unwrap();
    assert!(!w.is_empty(), "{r}");
}
