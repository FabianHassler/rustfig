//! The web app's self-test (release-check step 10): with `?selftest` in the page's address the
//! app, once it has drawn its first frame, draws three objects, saves them as the browser's Save
//! does (`file.save_data`), opens the saved bytes as a file picked in the browser arrives
//! (`web_io::open_pick`), and exports a PDF as the browser's Export does (`file.export_data`).
//! The result goes into the page as `<pre id="rustfig-selftest">`, which a headless browser reads.
//! The browser's own picker and download dialog are not part of it.

use serde_json::{json, Value};

use crate::web_io::{open_pick, WebPick};
use crate::App;

/// Element id of the result in the page.
pub const RESULT_ID: &str = "rustfig-selftest";

/// Runs the self-test on `app` (it replaces the open figure): `ok: …` or what failed.
pub fn run(app: &mut App) -> Result<String, String> {
    app.try_run("file.new", &json!({}))?;
    app.try_run(
        "shape.rectangle",
        &json!({"x": 600, "y": 600, "width": 2400, "height": 1200}),
    )?;
    app.try_run("shape.circle", &json!({"cx": 4200, "cy": 1200, "r": 600}))?;
    app.try_run("shape.text", &json!({"x": 600, "y": 2400, "text": "self-test"}))?;
    let saved = app.try_run("file.save_data", &json!({"format": "fig", "name": "selftest.fig"}))?;
    let text = saved
        .get("data")
        .and_then(Value::as_str)
        .ok_or("file.save_data returned no text")?
        .to_string();
    if !text.starts_with("#FIG 3.2") {
        return Err("the saved figure is not Fig 3.2".into());
    }
    app.try_run("file.new", &json!({}))?;
    open_pick(
        app,
        &WebPick {
            name: "selftest.fig".into(),
            bytes: text.into_bytes(),
        },
    );
    let n = app.engine.doc().objects.len();
    if n != 3 {
        return Err(format!("opened again: {n} objects instead of 3"));
    }
    let pdf = app.try_run("file.export_data", &json!({"format": "pdf"}))?;
    let b64 = pdf.get("base64").and_then(Value::as_str).unwrap_or("");
    let bytes = rustfig_engine::base64_decode(b64);
    if !bytes.starts_with(b"%PDF") {
        return Err("the PDF export is not a PDF".into());
    }
    Ok(format!(
        "ok: 3 objects drawn, saved, opened again; PDF of {} bytes",
        bytes.len()
    ))
}

/// After the first frame: runs the self-test once and shows the result in the page.
pub fn tick(app: &mut App) {
    if !app.selftest_pending {
        return;
    }
    app.selftest_pending = false;
    let result = match run(app) {
        Ok(s) => s,
        Err(e) => format!("failed: {e}"),
    };
    app.info(format!("Self-test {result}"));
    show_in_page(&result);
}

#[cfg(target_arch = "wasm32")]
fn show_in_page(result: &str) {
    let Some(document) = web_sys::window().and_then(|w| w.document()) else {
        return;
    };
    let Ok(el) = document.create_element("pre") else {
        return;
    };
    el.set_id(RESULT_ID);
    el.set_text_content(Some(result));
    if let Some(body) = document.body() {
        let _ = body.append_child(&el);
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn show_in_page(_result: &str) {}

#[cfg(test)]
mod tests {
    use super::*;
    use rustfig_engine::Engine;

    #[test]
    fn the_self_test_passes() {
        let mut app = App::with_engine(Engine::new());
        let r = run(&mut app).unwrap();
        assert!(r.starts_with("ok:"), "{r}");
    }

    #[test]
    fn tick_runs_once() {
        let mut app = App::with_engine(Engine::new());
        app.selftest_pending = true;
        tick(&mut app);
        assert!(!app.selftest_pending);
        assert_eq!(app.engine.doc().objects.len(), 3);
    }
}
