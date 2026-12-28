#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! RV20 (review 2026-12-23, careful read of the panels): panels that kept
//! the previous figure's values.

use egui::vec2;
use egui_kittest::Harness;
use rustfig_engine::Engine;
use rustfig_ui_egui::dialogs::ScriptedDialogs;
use rustfig_ui_egui::App;
use serde_json::json;

fn harness(app: App) -> Harness<'static, App> {
    let mut h = Harness::builder()
        .with_size(vec2(1280.0, 1000.0))
        .build_state(|ctx, app: &mut App| app.ui(ctx), app);
    h.run_steps(3);
    h
}

/// The Export panel stays open over File > Open and does not carry the
/// first figure's magnification over (before, it kept 250 % and set it on
/// the opened figure at the next export; since V26 the panel keeps no
/// magnification: its scale "figure" is each figure's own).
#[test]
fn the_export_panel_follows_an_opened_figure() {
    let dir = std::env::temp_dir().join(format!("rustfig-rv20-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let other = dir.join("other.fig");
    let mut e = Engine::new();
    e.execute("file.save", &json!({"path": other.to_str().unwrap()}))
        .unwrap();
    let mut a = App::with_engine(Engine::new());
    a.file_dialogs = Box::new(ScriptedDialogs::default());
    a.run("doc.set_magnification", json!({"magnification": 250.0}));
    let mut h = harness(a);
    h.state_mut().run("app.export", json!({}));
    h.run_steps(3);
    assert_eq!(h.state().dialogs.export.settings["scale"], "figure");
    h.state_mut().run("file.open", json!({"path": other.to_str().unwrap()}));
    h.run_steps(3);
    assert!(h.state().dialogs.export.open);
    assert_eq!(h.state().engine.doc().settings.magnification, 100.0);
    let _ = std::fs::remove_dir_all(&dir);
}

/// Return ends a field in another panel: the Export panel behind it does
/// not export.
#[test]
fn return_in_another_panel_does_not_export() {
    let mut a = App::with_engine(Engine::new());
    let scripted = ScriptedDialogs::default();
    a.file_dialogs = Box::new(scripted.clone());
    a.run(
        "shape.rectangle",
        json!({"x": 0, "y": 0, "width": 1200, "height": 1200}),
    );
    let mut h = harness(a);
    h.state_mut().run("app.export", json!({}));
    h.run_steps(3);
    // Another window in front of the Export panel.
    h.state_mut().dialogs.messages_open = true;
    h.run_steps(3);
    h.key_press(egui::Key::Enter);
    h.run_steps(3);
    assert!(
        scripted.asked_dirs().is_empty(),
        "the panel asked for a file to export to"
    );
}
