#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! The control channel may not set what names a program to run.

use rustfig_engine::Engine;
use rustfig_ui_egui::{control, App};
use serde_json::json;

#[test]
fn control_refuses_program_settings() {
    let mut app = App::with_engine(Engine::new());
    for method in ["engine.execute", "ui.run"] {
        for (c, p) in [
            ("prefs.set", json!({"resource": "spellcheckcommand", "value": "id %f"})),
            ("prefs.set", json!({"resource": "image_editor", "value": "x"})),
            ("view.set_latex_program", json!({"program": "/tmp/x"})),
        ] {
            let r = control::handle(&mut app, method, &json!({"command": c, "params": p}));
            assert_eq!(r.unwrap_err().0, "forbidden", "{method} {c}");
        }
    }
    assert!(app.engine.prefs.str("spellcheckcommand").is_none());
    assert!(app.engine.prefs.rustfig.latex_program.is_none());
    let r = control::handle(
        &mut app,
        "engine.execute",
        &json!({"command": "prefs.set", "params": {"resource": "grid_unit", "value": "1/8"}}),
    );
    assert!(r.is_ok());
}
