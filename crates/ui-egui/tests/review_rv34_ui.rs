#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! RV34 (review 2026-12-23): number fields of the panels.

use egui::{pos2, vec2};
use egui_kittest::kittest::NodeT as _;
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

fn app() -> App {
    let mut a = App::with_engine(Engine::new());
    a.file_dialogs = Box::new(ScriptedDialogs::default());
    a
}

/// Dragging Page setup's magnification is one undo step (it was one per
/// frame of the drag).
#[test]
fn a_magnification_drag_is_one_undo_step() {
    let mut h = harness(app());
    h.state_mut().dialogs.settings_open = true;
    h.run_steps(3);
    let at = h
        .root()
        .children_recursive()
        .find(|n| {
            n.accesskit_node().role() == egui::accesskit::Role::SpinButton
                && n.accesskit_node().value().is_some_and(|v| v.ends_with(" %"))
        })
        .map(|n| {
            let b = n.accesskit_node().raw_bounds().unwrap();
            pos2(((b.x0 + b.x1) / 2.0) as f32, ((b.y0 + b.y1) / 2.0) as f32)
        })
        .expect("the magnification field");
    let none = egui::Modifiers::NONE;
    h.hover_at(at);
    h.run_steps(1);
    h.event(egui::Event::PointerButton {
        pos: at,
        button: egui::PointerButton::Primary,
        pressed: true,
        modifiers: none,
    });
    h.run_steps(1);
    for i in 1..=10 {
        h.event(egui::Event::PointerMoved(pos2(at.x + 6.0 * i as f32, at.y)));
        h.run_steps(1);
    }
    let end = pos2(at.x + 60.0, at.y);
    h.event(egui::Event::PointerButton {
        pos: end,
        button: egui::PointerButton::Primary,
        pressed: false,
        modifiers: none,
    });
    h.run_steps(2);
    let m = h.state().engine.doc().settings.magnification;
    assert!(m > 100.0, "the drag changed nothing: {m}");
    h.state_mut().engine.execute("edit.undo", &json!({})).unwrap();
    let m = h.state().engine.doc().settings.magnification;
    assert!((m - 100.0).abs() < 1e-9, "one undo left {m}");
}
