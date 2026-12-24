#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! RV23 (review 2026-12-23): Global settings and the question dialogs.

use egui::vec2;
use egui_kittest::Harness;
use rustfig_engine::Engine;
use rustfig_ui_egui::dialogs::ScriptedDialogs;
use rustfig_ui_egui::App;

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

/// Escape answers "Replace file?" with Cancel; the Resources panel closes.
#[test]
fn escape_cancels_the_questions() {
    let mut h = harness(app());
    h.state_mut().dialogs.rename_confirm = Some("x.fig".into());
    h.state_mut().dialogs.resources_open = true;
    h.run_steps(2);
    h.key_press(egui::Key::Escape);
    h.run_steps(2);
    assert!(h.state().dialogs.rename_confirm.is_none());
    h.key_press(egui::Key::Escape);
    h.run_steps(2);
    assert!(!h.state().dialogs.resources_open);
}
