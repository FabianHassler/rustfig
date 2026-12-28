//! W10-4, W10-11: the Export panel's options as fig2dev's options, kept per
//! language; W10-8, W10-9: new files and `.bak`.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use rustfig_engine::export_panel::{from_panel, params, PanelSettings};
use rustfig_engine::Engine;
use serde_json::{json, Value};

fn drawing() -> Engine {
    let mut e = Engine::new();
    e.execute(
        "shape.rectangle",
        &json!({"x": 0, "y": 0, "width": 2400, "height": 1200}),
    )
    .unwrap();
    e
}

fn set(e: &mut Engine, format: &str, s: Value) {
    e.execute("export.settings", &json!({"format": format, "settings": s}))
        .unwrap();
}

#[test]
fn settings_are_kept_per_language_and_reset() {
    let mut e = Engine::new();
    let v = e.execute("export.settings", &json!({"format": "pdf"})).unwrap();
    assert_eq!(v["settings"]["margin"], "0");
    assert_eq!(v["settings"]["page"], "figure");
    assert!(v["settings"].get("resolution").is_none(), "PDF has no resolution");
    set(&mut e, "pdf", json!({"margin": "10pt", "page": "paper"}));
    set(&mut e, "png", json!({"margin": "3px", "resolution": 200}));
    assert_eq!(
        e.execute("export.settings", &json!({"format": "pdf"})).unwrap()["settings"]["margin"],
        "10pt"
    );
    assert_eq!(
        e.execute("export.settings", &json!({"format": "png"})).unwrap()["settings"]["resolution"],
        200.0
    );
    // Through the settings file, not the drawing; only what differs from the defaults.
    assert!(e.prefs_dirty);
    let toml = e.prefs.to_toml().unwrap();
    assert!(toml.contains("[rustfig.export_settings.pdf]"), "{toml}");
    assert!(!toml.contains("antialias"), "{toml}");
    let (back, warnings) = rustfig_engine::prefs::Prefs::parse(&toml).unwrap();
    assert!(warnings.is_empty(), "{warnings:?}");
    assert_eq!(back.rustfig.export_settings, e.prefs.rustfig.export_settings);
    let fig = rustfig_format::write(e.doc(), rustfig_format::FileFormat::Fig).unwrap();
    assert!(!fig.contains("margin"));
    // Reset to the defaults.
    let v = e
        .execute("export.settings", &json!({"format": "png", "reset": true}))
        .unwrap();
    assert_eq!(v["settings"]["margin"], "0");
    assert_eq!(v["settings"]["resolution"], 300.0);
    assert_eq!(v["settings"]["antialias"], true);
    // Bad values are errors and change nothing.
    for bad in [
        json!({"nope": 1}),
        json!({"margin": "x"}),
        json!({"page": "Napkin"}),
        json!({"quality": 50}),
    ] {
        assert!(
            e.execute("export.settings", &json!({"format": "pdf", "settings": bad}))
                .is_err(),
            "{bad}"
        );
    }
    assert!(e.execute("export.settings", &json!({"format": "nope"})).is_err());
    assert_eq!(
        e.execute("export.settings", &json!({"format": "pdf"})).unwrap()["settings"]["margin"],
        "10pt"
    );
}

/// V26 step 6: RustFig 0.9's panel values are read once and converted.
#[test]
fn old_panel_settings_are_converted() {
    let mut e = Engine::new();
    let old = PanelSettings {
        border: 8.0,
        dpi: 150.0,
        smoothing: Some(1),
        typeset_latex: false,
        background: Some("red".into()),
        ..PanelSettings::xfig()
    };
    e.prefs.rustfig.export.insert("png".into(), old);
    let v = e.execute("export.settings", &json!({"format": "png"})).unwrap();
    assert_eq!(v["settings"]["margin"], "0.1in");
    assert_eq!(v["settings"]["resolution"], 150.0);
    assert_eq!(v["settings"]["antialias"], false);
    assert_eq!(v["settings"]["latex_text"], "as_written");
    assert_eq!(v["settings"]["background"], "red");
    // Kept under the new key once stored; the old entry goes.
    set(&mut e, "png", json!({}));
    assert!(!e.prefs.rustfig.export.contains_key("png"));
    assert_eq!(e.prefs.rustfig.export_settings["png"]["resolution"], 150.0);
    let pdf = PanelSettings {
        pdf_page_mode: true,
        x_offset: 1.0,
        y_offset: 2.54,
        y_unit: 1,
        ..PanelSettings::xfig()
    };
    let m = from_panel(&pdf, "pdf");
    assert_eq!(m["page"], "paper");
    assert_eq!(m["offset"], "1in,2.54cm");
}

#[test]
fn pdf_page_mode_and_page_settings() {
    let mut e = drawing();
    let mb = |s: &str| {
        let i = s.find("/MediaBox").unwrap();
        s[i..i + 60].to_string()
    };
    let fig = e.execute("file.export_data", &json!({"format": "pdf"})).unwrap();
    let small = String::from_utf8_lossy(&decode(fig["base64"].as_str().unwrap())).to_string();
    set(&mut e, "pdf", json!({"page": "paper"}));
    e.execute("doc.set_paper", &json!({"paper": "A4"})).unwrap();
    e.execute("doc.set_page", &json!({"orientation": "portrait"})).unwrap();
    let page = e
        .execute("file.export_data", &json!({"format": "pdf", "panel": true}))
        .unwrap();
    let page = String::from_utf8_lossy(&decode(page["base64"].as_str().unwrap())).to_string();
    assert_ne!(mb(&small), mb(&page));
    assert!(mb(&page).contains("595"), "{}", mb(&page));
    // The page settings are the figure's, in a Fig 3.2 file (Fig 4 has none).
    let fig = rustfig_format::write_fig(e.doc());
    assert!(fig.contains("Portrait") && fig.contains("A4"), "{}", &fig[..80]);
    assert!(e.execute("doc.set_page", &json!({"orientation": "sideways"})).is_err());
    e.execute("doc.set_page", &json!({"justify": "flush_left", "pages": "multiple"}))
        .unwrap();
    assert!(!e.doc().settings.center && e.doc().settings.multiple_pages);
}

fn decode(b64: &str) -> Vec<u8> {
    const T: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = Vec::new();
    let (mut acc, mut bits) = (0u32, 0);
    for c in b64.bytes() {
        let Some(v) = T.iter().position(|t| *t == c) else {
            continue;
        };
        acc = (acc << 6) | v as u32;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((acc >> bits) as u8);
            acc &= (1 << bits) - 1;
        }
    }
    out
}

#[test]
fn parameters_per_language() {
    let e = drawing();
    let mut s = PanelSettings::xfig();
    s.border = 4.0;
    s.background = Some("white".into());
    s.grid_minor = "1/4".into();
    s.x_offset = 1.0;
    s.quality = 50;
    s.smoothing = Some(2);
    let opts = |id: &str, s: &PanelSettings| params(&e, id, s).get("options").cloned().unwrap_or(json!({}));
    assert_eq!(opts("pdf", &s)["b"], 4.0);
    assert_eq!(opts("pdf", &s)["G"], "1/4in");
    assert!(opts("pdf", &s).get("x").is_none(), "offsets are for pages");
    assert!(opts("pdf", &s).get("P").is_none());
    s.pdf_page_mode = true;
    assert_eq!(opts("pdf", &s)["P"], true);
    assert_eq!(opts("pdf", &s)["x"], 72);
    assert_eq!(
        opts("jpeg", &s)["q"].as_i64().or(opts("jpeg", &s)["quality"].as_i64()),
        Some(50)
    );
    assert_eq!(opts("png", &s)["smoothing"], 2);
    assert!(opts("svg", &s).as_object().unwrap().is_empty());
    assert_eq!(params(&e, "png", &s)["background"], "#ffffff");
    assert!(params(&e, "png", &s).contains_key("dpi"));
}

#[test]
fn every_language_exports_with_panel_settings() {
    let mut e = drawing();
    e.execute("doc.set_page", &json!({"pages": "multiple"})).unwrap();
    let wanted = json!({
        "margin": "2pt", "background": "blue", "grid": "0.25:1in", "page": "paper", "overlap": true,
        "offset": "1in,1in", "quality": 60, "antialias": false, "resolution": 50
    });
    for l in rustfig_engine::export::languages::LANGUAGES {
        if !rustfig_engine::export::language_available(l) {
            continue;
        }
        // Each language keeps the settings it takes.
        let mine: serde_json::Map<String, Value> = wanted
            .as_object()
            .unwrap()
            .iter()
            .filter(|(k, _)| rustfig_engine::export::settings::setting(k).is_some_and(|s| s.applies_to(l.id)))
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect();
        e.execute("export.settings", &json!({"format": l.id, "settings": mine}))
            .unwrap_or_else(|err| panic!("{}: {}", l.id, err.message));
        let r = e.execute("file.export_data", &json!({"format": l.id, "panel": true}));
        // The shape language needs special comments; the rest must work.
        let shape = r
            .as_ref()
            .err()
            .is_some_and(|err| err.message.contains("No shape found"));
        assert!(r.is_ok() || shape, "{}: {:?}", l.id, r.err());
    }
}

#[test]
fn fit_to_page_and_figure_size() {
    let mut e = drawing();
    let s = e.execute("export.figure_size", &json!({"magnification": 50})).unwrap();
    assert!((s["width"].as_f64().unwrap() - 1.0).abs() < 0.02, "{s}");
    assert_eq!(s["unit"], "in");
    e.execute("doc.set_page", &json!({"orientation": "portrait"})).unwrap();
    let f = e.execute("export.fit_page", &json!({})).unwrap();
    // Letter portrait: 7.5 in wide for a 2 in wide figure.
    assert!((f["magnification"].as_f64().unwrap() - 375.0).abs() < 5.0, "{f}");
    assert!((e.doc().settings.magnification - 375.0).abs() < 5.0);
    assert!(Engine::new().execute("export.fit_page", &json!({})).is_err());
}

#[test]
fn bak_on_save_and_new_file_on_open() {
    let dir = std::env::temp_dir().join(format!("rustfig-bak-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("a.fig");
    let path = path.to_str().unwrap().to_string();
    let _ = std::fs::remove_file(format!("{path}.bak"));
    let _ = std::fs::remove_file(&path);

    // A name that doesn't exist: an empty figure of that name.
    let mut e = Engine::new();
    let r = e.execute("file.open", &json!({"path": path})).unwrap();
    assert_eq!(r["new_file"], true);
    assert_eq!(e.path(), Some(path.as_str()));
    assert!(e.doc().objects.is_empty() && !e.is_modified());
    assert!(!std::path::Path::new(&path).exists());

    // First save: no file yet, no .bak.
    e.execute("shape.rectangle", &json!({"x": 0, "y": 0, "width": 600, "height": 600}))
        .unwrap();
    e.execute("file.save", &json!({})).unwrap();
    assert!(std::path::Path::new(&path).exists());
    assert!(!std::path::Path::new(&format!("{path}.bak")).exists());
    let first = std::fs::read(&path).unwrap();

    // Second save: the old one is kept.
    e.execute(
        "shape.rectangle",
        &json!({"x": 900, "y": 0, "width": 600, "height": 600}),
    )
    .unwrap();
    e.execute("file.save", &json!({})).unwrap();
    assert_eq!(std::fs::read(format!("{path}.bak")).unwrap(), first);
    assert_ne!(std::fs::read(&path).unwrap(), first);

    // Switched off (write_bak false): the .bak stays as it was.
    let _ = std::fs::remove_file(format!("{path}.bak"));
    e.execute("prefs.set", &json!({"resource": "write_bak", "value": false}))
        .unwrap();
    e.execute(
        "shape.rectangle",
        &json!({"x": 0, "y": 900, "width": 600, "height": 600}),
    )
    .unwrap();
    e.execute("file.save", &json!({})).unwrap();
    assert!(!std::path::Path::new(&format!("{path}.bak")).exists());

    // A bad name is an error, not a new file.
    assert!(e.execute("file.open", &json!({"path": "a\u{0}b"})).is_err());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn saved_versions_are_kept_pruned_and_restorable() {
    let dir = std::env::temp_dir().join(format!("rustfig-versions-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let rec = dir.join("rec");
    let path = dir.join("v.fig").to_string_lossy().to_string();
    let mut e = Engine::new();
    e.recovery_dir = Some(rec.clone());
    e.execute("file.save", &json!({"path": path})).unwrap();
    let mut contents = vec![std::fs::read(&path).unwrap()];
    for i in 0..6 {
        e.execute(
            "shape.rectangle",
            &json!({"x": i * 700, "y": 0, "width": 600, "height": 600}),
        )
        .unwrap();
        e.execute("file.save", &json!({})).unwrap();
        contents.push(std::fs::read(&path).unwrap());
    }
    // 7 saves, N = 5 (default): the 5 newest replaced versions (saves 2..=6).
    let v = e.execute("file.versions", &json!({})).unwrap();
    let list = v["versions"].as_array().unwrap().clone();
    assert_eq!(list.len(), 5);
    let id0 = list[0]["id"].as_str().unwrap().to_string();
    assert!(list[0]["id"].as_str().unwrap() > list[4]["id"].as_str().unwrap());
    // Newest version = the file before the last save.
    e.execute("file.restore_version", &json!({"id": id0})).unwrap();
    assert!(e.is_modified());
    e.execute("file.save", &json!({"path": dir.join("r.fig").to_string_lossy()}))
        .unwrap();
    assert_eq!(std::fs::read(dir.join("r.fig")).unwrap(), contents[5]);
    // The oldest kept is the file after save 1 (contents[1]).
    let oldest = rustfig_engine::recovery::versions(&rec, &path).pop().unwrap();
    assert_eq!(std::fs::read(oldest.file).unwrap(), contents[1]);

    // N = 0 keeps none and removes the old ones.
    e.execute("file.open", &json!({"path": path})).unwrap();
    e.execute("prefs.set", &json!({"resource": "save_versions", "value": 0}))
        .unwrap();
    e.execute("file.save", &json!({})).unwrap();
    let v = e.execute("file.versions", &json!({"path": path})).unwrap();
    assert!(v["versions"].as_array().unwrap().is_empty());
    assert!(e
        .execute("file.restore_version", &json!({"id": "../x", "path": path}))
        .is_err());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn panel_options_reach_the_export() {
    let mut e = drawing();
    let size = |e: &mut Engine, p: Value| {
        let r = e.execute("file.export_data", &p).unwrap();
        let img = image::load_from_memory(&decode(r["base64"].as_str().unwrap())).unwrap();
        (img.width(), img.height())
    };
    let plain = size(&mut e, json!({"format": "png", "dpi": 80}));
    // 1/8 inch: 10 pixels at 80 dpi.
    set(&mut e, "png", json!({"margin": "0.125in", "resolution": 80}));
    let bordered = size(&mut e, json!({"format": "png", "panel": true}));
    assert_eq!(
        (bordered.0, bordered.1),
        (plain.0 + 20, plain.1 + 20),
        "{plain:?} {bordered:?}"
    );
    // Explicit parameters win over the panel.
    let own = size(&mut e, json!({"format": "png", "panel": true, "options": {"b": 0}}));
    assert_eq!(own, plain);
}
