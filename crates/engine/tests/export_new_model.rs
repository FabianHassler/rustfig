#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! V10: exports from the new model: line widths in tenths, depths past
//! 999, named objects; they go straight from the model to the drivers (not
//! through the Fig 3.2 text, which would round and renumber them).

use rustfig_engine::Engine;
use serde_json::{json, Value};

fn rect(e: &mut Engine, x: i64, depth: i64, thickness: f64, color: &str, fill: bool) {
    let mut p = json!({"x": x, "y": 0, "width": 2400, "height": 2400,
        "depth": depth, "thickness": thickness, "pen_color": color});
    if fill {
        p["fill_color"] = json!(color);
        p["area_fill"] = json!(20);
    }
    e.execute("shape.rectangle", &p).unwrap();
}

fn direct(e: &Engine, lang: &str) -> bool {
    let (_, mut ctx) = rustfig_export::prepare(lang, &[], None).unwrap();
    let r = rustfig_format::bridge::export_objects(e.doc(), &mut ctx).is_some();
    if !r {
        eprintln!("text path: {:?}", ctx.messages);
    }
    r
}

fn png(e: &mut Engine) -> image::RgbaImage {
    let r = e
        .execute(
            "file.export_data",
            &json!({"format": "png", "crop": true, "settings": {"resolution": 40}}),
        )
        .unwrap();
    let bytes = rustfig_engine::base64_decode(r["base64"].as_str().unwrap());
    image::load_from_memory(&bytes).unwrap().to_rgba8()
}

/// The middle pixel's color, red or blue.
fn middle(img: &image::RgbaImage) -> &'static str {
    let p = img.get_pixel(img.width() / 2, img.height() / 2);
    if p[0] > 200 && p[2] < 80 {
        "red"
    } else if p[2] > 200 && p[0] < 80 {
        "blue"
    } else {
        "other"
    }
}

#[test]
fn depths_past_999_keep_their_order() {
    // Red at 5000 lies behind blue at 1200; both past xfig's 999.
    let mut e = Engine::new();
    rect(&mut e, 0, 5000, 1.0, "red", true);
    rect(&mut e, 0, 1200, 1.0, "blue", true);
    assert!(direct(&e, "png"), "deep depths go through the text path");
    assert_eq!(middle(&png(&mut e)), "blue");
    // Swapped: red in front.
    let mut e = Engine::new();
    rect(&mut e, 0, 1200, 1.0, "red", true);
    rect(&mut e, 0, 5000, 1.0, "blue", true);
    assert_eq!(middle(&png(&mut e)), "red");
}

/// `stroke-width` values of the SVG, in the order of the objects.
fn stroke_widths(svg: &str) -> Vec<f64> {
    svg.split("stroke-width=\"")
        .skip(1)
        .filter_map(|s| s.split('"').next()?.trim_end_matches("px").parse().ok())
        .collect()
}

#[test]
fn widths_in_tenths_reach_the_output() {
    let mut widths = Vec::new();
    for t in [1.0, 1.5, 2.0, 0.5, 1.3] {
        let mut e = Engine::new();
        rect(&mut e, 0, 50, t, "black", false);
        assert!(direct(&e, "svg"), "{t}");
        let r = e.execute("file.export_data", &json!({"format": "svg"})).unwrap();
        let w = stroke_widths(r["data"].as_str().unwrap());
        assert!(!w.is_empty(), "{t}: no stroke width");
        widths.push(w[0]);
    }
    let (w1, w15, w2, w05, w13) = (widths[0], widths[1], widths[2], widths[3], widths[4]);
    assert!(w05 < w1 && w1 < w13 && w13 < w15 && w15 < w2, "{widths:?}");
    // In proportion (fig2dev draws 1/80 inch per unit of width).
    assert!((w15 / w1 - 1.5).abs() < 0.07, "{widths:?}");
    assert!((w13 / w1 - 1.3).abs() < 0.07, "{widths:?}");
}

#[test]
fn named_objects_export_as_unnamed_ones_do() {
    let mut e = Engine::new();
    rect(&mut e, 0, 50, 1.0, "black", false);
    let plain: Value = e.execute("file.export_data", &json!({"format": "svg"})).unwrap();
    e.execute("object.set_attributes", &json!({"name": "frame"})).unwrap();
    assert_eq!(e.doc().objects[0].name(), Some("frame"));
    let named: Value = e.execute("file.export_data", &json!({"format": "svg"})).unwrap();
    assert!(direct(&e, "svg"));
    assert_eq!(
        stroke_widths(plain["data"].as_str().unwrap()),
        stroke_widths(named["data"].as_str().unwrap())
    );
}
