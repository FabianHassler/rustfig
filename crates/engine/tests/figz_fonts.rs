//! V5: system fonts in a packed figure (`docs/fig4.md` section 11): a
//! packed figure's fonts draw where the font is not installed, Save keeps
//! them, the setting `pack_fonts` and `file.save`'s `pack_fonts` decide
//! whether new ones go in, a plain figure with system fonts suggests packing.
//! Runs with the built-in fonts only, so no installed font is found and the
//! packed one is the only one there is.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use rustfig_engine::Engine;
use rustfig_model::{Document, PackedFont};
use serde_json::json;
use std::path::PathBuf;
use std::sync::Arc;

const KEY_FONT: &[u8] = include_bytes!("../../../assets/fonts/rustfig-key-symbols.ttf");

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("rustfig-v5-fonts-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// A packed figure with one text in `font` and that font packed.
fn packed_figure(font: &str) -> Vec<u8> {
    let fig = format!(
        "#FIG 4.0\ntext 0 0 \"a\" font=\"{font}\" fallback=\"Helvetica\"\ntext 0 600 \"b\" font=\"Not Here\"\n"
    );
    let (mut doc, _) = rustfig_format::fig4::read_fig4(fig.as_bytes()).unwrap();
    doc.packed_fonts.push(PackedFont {
        name: font.to_string(),
        bytes: Arc::new(KEY_FONT.to_vec()),
    });
    rustfig_format::figz::write_figz(&doc).unwrap()
}

fn packed_fonts(path: &std::path::Path) -> Vec<String> {
    let (doc, _) = rustfig_format::figz::read_figz(&std::fs::read(path).unwrap()).unwrap();
    doc.packed_fonts.iter().map(|f| f.name.clone()).collect()
}

#[test]
fn packed_fonts_draw_and_stay_packed() {
    rustfig_engine::text::set_builtin_fonts(true);
    let dir = scratch("open");
    let path = dir.join("a.figz");
    std::fs::write(&path, packed_figure("V5 Packed One")).unwrap();
    let mut e = Engine::new();
    e.execute("file.open", &json!({"path": path.to_string_lossy()}))
        .unwrap();
    assert_eq!(e.doc().packed_fonts.len(), 1);
    // The packed font is found though nothing is installed.
    assert!(rustfig_base::text::find_local_font("V5 Packed One").is_some());
    let r = e.execute("file.fonts_to_pack", &json!({})).unwrap();
    assert_eq!(r, json!({"pack": [], "restricted": [], "missing": ["Not Here"]}));
    // Save keeps the packed font; Save As plain suggests packing.
    let again = dir.join("b.figz");
    e.execute("file.save", &json!({"path": again.to_string_lossy()}))
        .unwrap();
    assert_eq!(packed_fonts(&again), vec!["V5 Packed One"]);
    let plain = dir.join("c.fig");
    e.execute("file.save", &json!({"path": plain.to_string_lossy()}))
        .unwrap();
    assert!(e.status().contains("Save As a packed figure"), "{}", e.status());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_setting_decides_what_goes_in() {
    rustfig_engine::text::set_builtin_fonts(true);
    // Make a font "installed" for this program: another figure packs it.
    rustfig_base::text::use_packed_fonts(&[("V5 Packed Two".to_string(), Arc::new(KEY_FONT.to_vec()))]);
    let dir = scratch("setting");
    let mut e = Engine::new();
    let fig = "#FIG 4.0\ntext 0 0 \"a\" font=\"V5 Packed Two\"\n";
    e.execute("file.open_data", &json!({"data": fig})).unwrap();
    assert!(e.doc().packed_fonts.is_empty());
    let r = e.execute("file.fonts_to_pack", &json!({})).unwrap();
    assert_eq!(r["pack"], json!(["V5 Packed Two"]));
    // Ask (the default): the engine alone does not pack.
    let a = dir.join("ask.figz");
    e.execute("file.save", &json!({"path": a.to_string_lossy()})).unwrap();
    assert!(packed_fonts(&a).is_empty());
    // The UI's answer packs it.
    let b = dir.join("yes.figz");
    e.execute("file.save", &json!({"path": b.to_string_lossy(), "pack_fonts": true}))
        .unwrap();
    assert_eq!(packed_fonts(&b), vec!["V5 Packed Two"]);
    assert_eq!(e.doc().packed_fonts.len(), 1);
    // Always packs without being asked.
    let mut e = Engine::new();
    e.execute("file.open_data", &json!({"data": fig})).unwrap();
    e.execute("prefs.set", &json!({"resource": "pack_fonts", "value": "always"}))
        .unwrap();
    let c = dir.join("always.figz");
    e.execute("file.save", &json!({"path": c.to_string_lossy()})).unwrap();
    assert_eq!(packed_fonts(&c), vec!["V5 Packed Two"]);
    // The browser's save packs the same way.
    let r = e
        .execute("file.save_data", &json!({"format": "figz", "pack_fonts": false}))
        .unwrap();
    let bytes = rustfig_engine::base64_decode(r["base64"].as_str().unwrap());
    let (doc, _): (Document, _) = rustfig_format::figz::read_figz(&bytes).unwrap();
    // Already packed by the save before: it stays.
    assert_eq!(doc.packed_fonts.len(), 1);
    let _ = std::fs::remove_dir_all(&dir);
}
