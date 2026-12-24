#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! RV32 (review 2026-12-23, careful read): smaller command items.

/// A picture that is a FIFO is refused at once; the fallback decoder read
/// it after fig2dev had refused it, and waited for a writer for ever.
#[cfg(unix)]
#[test]
fn a_fifo_picture_does_not_block() {
    let dir = std::env::temp_dir().join(format!("rustfig-rv32-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let fifo = dir.join("picture.png");
    let made = std::process::Command::new("mkfifo").arg(&fifo).status();
    if !made.is_ok_and(|s| s.success()) {
        return; // no mkfifo here
    }
    let (tx, rx) = std::sync::mpsc::channel();
    let f = fifo.clone();
    std::thread::spawn(move || {
        let _ = tx.send(rustfig_engine::import::load_picture(&f).is_err());
    });
    let refused = rx.recv_timeout(std::time::Duration::from_secs(10));
    // (A blocked reader thread is left behind; open the FIFO to free it.)
    if refused.is_err() {
        let _ = std::fs::OpenOptions::new().write(true).open(&fifo);
    }
    assert_eq!(refused, Ok(true));
    let _ = std::fs::remove_dir_all(&dir);
}

/// `object.set_attributes` with `pie: true` drops the arc's arrowheads, as xfig's
/// edit panel (e_edit.c:571) and `object.toggle_pie` do.
#[test]
fn a_pie_wedge_loses_its_arrows() {
    use rustfig_engine::Engine;
    use serde_json::json;
    let mut e = Engine::new();
    let r = e
        .execute(
            "shape.arc",
            &json!({"points": [[0, 600], [600, 0], [1200, 600]], "forward_arrow": true}),
        )
        .unwrap();
    let id = r["id"].clone();
    let before = e.execute("object.get", &json!({"ids": [id]})).unwrap().to_string();
    assert!(before.contains("forward_arrow\":{"), "{before}");
    e.execute("object.set_attributes", &json!({"ids": [id], "pie": true}))
        .unwrap();
    let r = e.execute("object.get", &json!({"ids": [id]})).unwrap();
    let text = r.to_string();
    assert!(text.contains("\"pie\":true"), "{text}");
    assert!(!text.contains("forward_arrow\":{"), "{text}");
}

/// The commands that read a parameter directly did not note it, so the
/// reply said the parameter they had used was ignored.
#[test]
fn used_parameters_are_not_reported_ignored() {
    use rustfig_engine::Engine;
    use serde_json::{json, Value};
    let mut e = Engine::new();
    let r = e
        .execute("shape.rectangle", &json!({"x": 0, "y": 0, "width": 100, "height": 100}))
        .unwrap();
    let id = r["id"].clone();
    let obj = e.execute("object.get", &json!({"ids": [id]})).unwrap();
    let obj = obj["objects"][0].clone();
    for (cmd, p) in [
        ("view.set_latex_program", json!({"program": "pdflatex"})),
        ("view.set_latex_preamble", json!({"preamble": ""})),
        ("view.toggle_latex_preview", json!({"on": false})),
        ("indicator.set_update_flag", json!({"attr": "depth"})),
        ("edit.show_object", json!({"id": id})),
        ("object.add", json!({"object": obj})),
    ] {
        let Ok(r) = e.execute(cmd, &p) else { continue };
        let w: Vec<&str> = r
            .get("warnings")
            .and_then(Value::as_array)
            .map(|a| {
                a.iter()
                    .filter_map(Value::as_str)
                    .filter(|w| w.contains("ignored"))
                    .collect()
            })
            .unwrap_or_default();
        assert!(w.is_empty(), "{cmd}: {w:?}");
    }
}
