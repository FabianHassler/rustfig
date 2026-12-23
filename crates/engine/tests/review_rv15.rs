#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! RV15 (review 2026-12-23, smaller items): a byte-order mark before a
//! figure, NaN in a figure's numbers, an xref entry number that overflows.

use rustfig_engine::Engine;
use serde_json::json;

const FIG: &str = "#FIG 3.2\nLandscape\nCenter\nInches\nLetter\n100.00\nSingle\n-2\n1200 2\n\
2 1 0 1 -1 -1 50 -1 -1 0.000 0 0 -1 0 0 2\n\t0 0 100 100\n";

#[test]
fn a_byte_order_mark_is_skipped() {
    let mut e = Engine::new();
    let data = format!("\u{feff}{FIG}");
    e.execute("file.open_data", &json!({"data": data})).unwrap();
    assert_eq!(e.doc().objects.len(), 1);
    let native = e.execute("file.save_data", &json!({"format": "rustfig"}));
    if let Ok(v) = native {
        if let Some(text) = v["data"].as_str() {
            let mut e2 = Engine::new();
            e2.execute("file.open_data", &json!({"data": format!("\u{feff}{text}")}))
                .unwrap();
            assert_eq!(e2.doc().objects.len(), 1);
        }
    }
}

/// Floats written as nan or inf in a figure never reach the geometry.
#[test]
fn nan_in_a_figure_gives_no_nan_geometry() {
    let src = "#FIG 3.2\nLandscape\nCenter\nInches\nLetter\n100.00\nSingle\n-2\n1200 2\n\
5 1 0 1 -1 -1 50 -1 -1 0.000 0 0 0 0 nan +nan 0 0 600 600 1200 0\n\
1 1 0 1 -1 -1 50 -1 -1 0.000 1 inf 600 600 300 300 600 600 900 600\n\
4 0 0 50 -1 0 12 nan 4 135 300 1200 1200 x\\001\n";
    let mut e = Engine::new();
    if e.execute("file.open_data", &json!({"data": src})).is_err() {
        return;
    }
    for o in &e.doc().objects {
        let b = o.geometry_bbox();
        assert!(
            b.is_empty() || [b.min.x, b.min.y, b.max.x, b.max.y].iter().all(|v| v.is_finite()),
            "{o:?}"
        );
    }
    let svg = e.execute("file.export_data", &json!({"format": "svg"}));
    if let Ok(v) = svg {
        let text = rustfig_engine::base64_decode(v["base64"].as_str().unwrap_or(""));
        let text = String::from_utf8_lossy(&text);
        assert!(!text.contains("NaN") && !text.contains("inf"), "{text}");
    }
}
