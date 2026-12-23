#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! Remote clients (MCP, control channel) may not name a program to run.

use rustfig_engine::Engine;
use serde_json::json;

#[test]
fn remote_cannot_set_programs_but_local_can() {
    let mut e = Engine::new();
    for (c, p) in [
        ("prefs.set", json!({"resource": "spellcheckcommand", "value": "id %f"})),
        ("prefs.set", json!({"resource": " IMAGE_EDITOR ", "value": "x"})),
        ("prefs.set", json!({"resource": "browser", "value": "x"})),
        ("prefs.set", json!({"resource": "pdf_viewer", "value": "x"})),
        ("view.set_latex_program", json!({"program": "/tmp/x"})),
    ] {
        let err = e.execute_remote(c, &p).unwrap_err();
        assert_eq!(err.code, "forbidden", "{c} {p}");
    }
    assert!(e.prefs.str("spellcheckcommand").is_none());
    assert!(e.prefs.rustfig.latex_program.is_none());
    // The local UI path is unchanged.
    e.execute("prefs.set", &json!({"resource": "spellcheckcommand", "value": "id %f"}))
        .unwrap();
    e.execute("view.set_latex_program", &json!({"program": "/nonexistent/tex"}))
        .unwrap();
    // Other settings, and clearing a program setting, work remotely.
    e.execute_remote("prefs.set", &json!({"resource": "grid_unit", "value": "1/8"}))
        .unwrap();
    e.execute_remote("prefs.set", &json!({"resource": "spellcheckcommand", "value": null}))
        .unwrap();
    e.execute_remote("view.set_latex_program", &json!({"program": ""}))
        .unwrap();
    assert!(e.prefs.str("spellcheckcommand").is_none());
}
