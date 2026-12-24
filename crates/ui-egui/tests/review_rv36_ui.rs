#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! RV36 (review 2026-12-23): Ctrl+Return is Done in the edit panel's
//! multi-line fields too.

use egui::vec2;
use egui_kittest::kittest::Queryable as _;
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

#[test]
fn ctrl_return_is_done_in_the_comments() {
    let mut h = harness(app());
    h.state_mut()
        .run("shape.rectangle", json!({"x": 0, "y": 0, "width": 600, "height": 300}));
    h.run_steps(2);
    {
        let app = h.state_mut();
        let id = app.engine.selection().first().copied().unwrap();
        app.dialogs.open_edit(&app.engine, id);
    }
    h.run_steps(3);
    h.get_by_role(egui::accesskit::Role::MultilineTextInput).click();
    h.run_steps(2);
    h.get_by_role(egui::accesskit::Role::MultilineTextInput)
        .type_text("note");
    h.run_steps(2);
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::Enter);
    h.run_steps(3);
    assert!(h.state().dialogs.edit.is_none(), "the panel is still open");
    assert_eq!(h.state().engine.doc().objects[0].comments, vec!["note".to_string()]);
}
