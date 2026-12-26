#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! RV16 (review 2026-12-23, careful read of the commands): parameters
//! taken as something else, or without bounds.

use rustfig_engine::Engine;
use serde_json::json;

fn with_box() -> Engine {
    let mut e = Engine::new();
    e.execute(
        "shape.rectangle",
        &json!({"x": 0, "y": 0, "width": 1200, "height": 1200}),
    )
    .unwrap();
    e
}

/// A misspelled criterion found every object.
#[test]
fn find_with_only_unknown_criteria_finds_nothing() {
    let mut e = with_box();
    let r = e.execute("find.set", &json!({"colour": 3})).unwrap();
    assert_eq!(r["count"], 0, "{r}");
    let r = e.execute("find.set", &json!({"kind": "box"})).unwrap();
    assert_eq!(r["count"], 1, "{r}");
}

#[test]
fn find_toggle_takes_whole_ids_only() {
    let mut e = with_box();
    e.set_tool(rustfig_engine::ToolKind::Find);
    let id = e.doc().objects[0].id.0 as f64;
    assert!(e.execute("find.toggle", &json!({"id": id + 0.5})).is_err());
    assert!(e.execute("find.toggle", &json!({"id": id})).is_ok());
}

#[test]
fn indicator_values_stay_in_range() {
    let mut e = Engine::new();
    e.execute(
        "indicator.set",
        &json!({"font": 999, "style_val": 1e300,
                "dot_gap": -5, "text_angle": 725.0, "box_radius": -3, "text_step": 1e9}),
    )
    .unwrap();
    // Colors are names or values; a number past xfig's 31 is refused.
    assert!(e.execute("indicator.set", &json!({"pen_color": 100000})).is_err());
    assert!(e.execute("indicator.set", &json!({"fill_color": -7})).is_err());
    let i = &e.indicator;
    assert_eq!((i.font, i.box_radius), (34, 0));
    assert_eq!((i.style_val, i.dot_gap, i.text_step), (1000.0, 0.0, 1000.0));
    assert!((i.text_angle - 5.0).abs() < 1e-9);
}

#[test]
fn tool_event_text_is_capped() {
    let mut e = Engine::new();
    let long = "x".repeat(20_000);
    assert!(e.execute("tool.event", &json!({"type": "text", "text": long})).is_err());
}

/// A FIFO as a plot's data file waited for a writer forever.
#[cfg(unix)]
#[test]
fn a_plot_data_file_must_be_a_regular_file() {
    let dir = std::env::temp_dir().join(format!("rustfig-rv16-fifo-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let fifo = dir.join("data.txt");
    let _ = std::fs::remove_file(&fifo);
    let made = std::process::Command::new("mkfifo").arg(&fifo).status();
    if !made.is_ok_and(|s| s.success()) {
        return; // no mkfifo here
    }
    let mut e = Engine::new();
    let t = std::time::Instant::now();
    let r = e.execute("plot.add", &json!({"mode": "data", "file": fifo.to_str().unwrap()}));
    assert!(r.is_err(), "{r:?}");
    assert!(t.elapsed().as_secs() < 5);
    let _ = std::fs::remove_dir_all(&dir);
}
