#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! RV26 (review 2026-12-23): the commands no test ran.

use rustfig_engine::Engine;
use serde_json::json;

fn scratch(name: &str) -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!("rustfig-rv27-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

/// A copy left by an instance that stopped: listed, opened unsaved under
/// its file's name, then discarded.
#[test]
fn recovery_lists_opens_and_discards() {
    let dir = scratch("rec");
    let mut other = Engine::new();
    other
        .execute(
            "shape.rectangle",
            &json!({"x": 0, "y": 0, "width": 1200, "height": 600}),
        )
        .unwrap();
    // The name 0.9.0 gave the copies: still offered after the update.
    let text = rustfig_format::write_native(other.doc()).unwrap();
    std::fs::write(dir.join("gone.rustfig"), text).unwrap();
    let original = dir.join("drawing.fig").to_string_lossy().to_string();
    std::fs::write(dir.join("gone.path"), &original).unwrap();

    let mut e = Engine::new();
    e.recovery_dir = Some(dir.clone());
    let r = e.execute("file.recoverable", &json!({})).unwrap();
    let list = r["drawings"].as_array().unwrap();
    assert_eq!(list.len(), 1, "{r}");
    assert_eq!(list[0]["id"], "gone");
    assert_eq!(list[0]["original"], original.as_str());

    e.execute("file.recover", &json!({"id": "gone"})).unwrap();
    assert_eq!(e.doc().objects.len(), 1);
    assert!(e.is_modified(), "a recovered drawing is not saved yet");
    assert_eq!(e.path(), Some(original.as_str()));
    assert!(e.execute("file.recover", &json!({"id": "../gone"})).is_err());

    e.execute("file.discard_recovery", &json!({"id": "gone"})).unwrap();
    assert!(!dir.join("gone.rustfig").exists() && !dir.join("gone.path").exists());
    let r = e.execute("file.recoverable", &json!({})).unwrap();
    assert!(r["drawings"].as_array().unwrap().is_empty());
    let _ = std::fs::remove_dir_all(&dir);
}

/// Length, area and size of a 1 x 0.5 inch box.
#[test]
fn measure_gives_length_area_and_size() {
    let mut e = Engine::new();
    e.execute(
        "shape.rectangle",
        &json!({"x": 0, "y": 0, "width": 1200, "height": 600}),
    )
    .unwrap();
    let id = e.doc().objects[0].id.0;
    let r = e.execute("object.measure", &json!({"ids": [id]})).unwrap();
    assert!((r["length"].as_f64().unwrap() - 3600.0).abs() < 1e-6, "{r}");
    assert!((r["area"].as_f64().unwrap() - 720_000.0).abs() < 1e-6, "{r}");
    assert!(r["summary"].as_str().is_some_and(|s| !s.is_empty()));
    assert!(e.execute("object.measure", &json!({"ids": [id + 1000]})).is_err());
}

/// The resources with their values; a user color added and removed.
#[test]
fn prefs_get_and_user_colors() {
    let mut e = Engine::new();
    let r = e.execute("prefs.get", &json!({})).unwrap();
    let res = r["resources"].as_array().unwrap();
    assert!(res.len() > 50, "{}", res.len());
    assert!(res.iter().all(|x| x["name"].is_string() && x["status"].is_string()));
    e.execute("prefs.add_color", &json!({"name": "rv27", "rgb": "#123456"}))
        .unwrap();
    assert!(e
        .execute("prefs.get", &json!({}))
        .unwrap()
        .to_string()
        .contains("123456"));
    e.execute("prefs.remove_color", &json!({"name": "rv27"})).unwrap();
    assert!(!e
        .execute("prefs.get", &json!({}))
        .unwrap()
        .to_string()
        .contains("123456"));
}

/// Only the user colors no object uses go; the others keep their numbers.
#[test]
fn unused_colors_are_removed() {
    let mut e = Engine::new();
    let used = e.execute("color.add", &json!({"rgb": "#102030"})).unwrap()["color"]
        .as_i64()
        .unwrap();
    let unused = e.execute("color.add", &json!({"rgb": "#405060"})).unwrap()["color"]
        .as_i64()
        .unwrap();
    assert_ne!(used, unused);
    e.execute(
        "shape.rectangle",
        &json!({"x": 0, "y": 0, "width": 1200, "height": 600, "pen_color": used}),
    )
    .unwrap();
    let r = e.execute("color.remove_unused", &json!({})).unwrap();
    assert_eq!(r["removed"], 1, "{r}");
    let numbers: Vec<i64> = e.doc().colors.iter().map(|c| i64::from(c.number)).collect();
    assert_eq!(numbers, vec![used]);
    e.execute("edit.undo", &json!({})).unwrap();
    assert_eq!(e.doc().colors.len(), 2, "undo gives the color back");
}
