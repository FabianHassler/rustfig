#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! V26: named export settings reach the drivers through `file.export_data`.

use rustfig_engine::export::settings::{settings_for, SETTINGS};
use rustfig_engine::Engine;
use serde_json::{json, Map, Value};

fn engine() -> Engine {
    let mut e = Engine::new();
    e.execute(
        "shape.rectangle",
        &json!({"x": 600, "y": 600, "width": 2400, "height": 1200}),
    )
    .unwrap();
    e.execute("shape.text", &json!({"x": 900, "y": 1200, "text": "x"})).ok();
    e
}

const LANGS: &[&str] = &[
    "pdf", "svg", "png", "jpeg", "tiff", "pdftex", "tikz", "pict2e", "asy", "mp", "emf", "dxf",
];

#[test]
fn every_language_exports_with_its_default_settings() {
    let mut e = engine();
    for lang in LANGS {
        let mut defaults: Map<String, Value> = settings_for(lang)
            .map(|s| (s.key.to_string(), s.default.to_json()))
            .collect();
        // A low resolution keeps the debug build quick (the figure's box
        // is a whole Letter page).
        if defaults.contains_key("resolution") {
            defaults.insert("resolution".into(), json!(20));
        }
        e.execute("file.export_data", &json!({"format": lang, "settings": defaults}))
            .unwrap_or_else(|err| panic!("{lang}: {}", err.message));
    }
}

#[test]
fn chosen_settings_export() {
    let mut e = engine();
    let cases = [
        (
            "pdf",
            json!({"page": "A4", "orientation": "portrait", "fit": "shrink", "margin": "5mm", "grayscale": true, "title": "T", "pdf_version": 5}),
        ),
        (
            "pdf",
            json!({"pages": "tile", "page": "Letter", "grid": "0.25:1in", "background": "#336699"}),
        ),
        ("svg", json!({"scale": "6cm w", "page": "A4"})),
        (
            "png",
            json!({"resolution": 30, "antialias": false, "margin": "8px", "background": "white"}),
        ),
        ("jpeg", json!({"quality": 50, "resolution": 20})),
        (
            "tikz",
            json!({"text_style": "size_only", "standalone": true, "escape_tex": false, "tex_scaling": false}),
        ),
        (
            "pict2e",
            json!({"arrowheads": "latex", "graphics_path": "img/", "strip_extension": true, "comments": true}),
        ),
        ("asy", json!({"splines": "exact", "tex_fonts_only": true})),
        ("mp", json!({"mp_old_mode": true, "mp_prologues": 3})),
        ("emf", json!({"emf_level": "win95", "emf_round_arrows": true})),
    ];
    for (lang, settings) in cases {
        e.execute("file.export_data", &json!({"format": lang, "settings": settings}))
            .unwrap_or_else(|err| panic!("{lang} {settings}: {}", err.message));
    }
}

#[test]
fn the_png_resolution_sets_the_size() {
    let mut e = engine();
    let size = |e: &mut Engine, dpi: u32| {
        let r = e
            .execute(
                "file.export_data",
                &json!({"format": "png", "settings": {"resolution": dpi}}),
            )
            .unwrap();
        let bytes = rustfig_engine::base64_decode(r["base64"].as_str().unwrap());
        // PNG IHDR: width at 16..20.
        u32::from_be_bytes([bytes[16], bytes[17], bytes[18], bytes[19]])
    };
    let (a, b) = (size(&mut e, 20), size(&mut e, 40));
    assert!((i64::from(b) - 2 * i64::from(a)).abs() <= 2, "{a} {b}");
}

#[test]
fn bad_settings_are_errors() {
    let mut e = engine();
    for (lang, settings) in [
        ("pdf", json!({"nonsense": 1})),
        ("svg", json!({"quality": 10})),
        ("pdf", json!({"margin": "far"})),
        ("pdf", json!("A4")),
    ] {
        assert!(
            e.execute("file.export_data", &json!({"format": lang, "settings": settings}))
                .is_err(),
            "{lang} {settings}"
        );
    }
}

#[test]
fn export_formats_lists_the_settings() {
    let mut e = Engine::new();
    let r = e.execute("file.export_formats", &json!({})).unwrap();
    let formats = r["formats"].as_array().unwrap();
    for lang in LANGS {
        let f = formats.iter().find(|f| f["id"] == *lang).unwrap();
        let keys: Vec<&str> = f["settings"]
            .as_array()
            .unwrap()
            .iter()
            .map(|s| s["key"].as_str().unwrap())
            .collect();
        let table: Vec<&str> = settings_for(lang).map(|s| s.key).collect();
        assert_eq!(keys, table, "{lang}");
    }
    assert!(SETTINGS.len() > 30);
}
