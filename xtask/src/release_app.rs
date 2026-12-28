//! Release-check step 5 (plan P10): the release build of the app, started with scratch settings
//! and recovery folders, driven over its control channel as a user would, with a screenshot of
//! each stage in the report:
//!
//! - every example drawing (`examples/gallery`, the large `examples/*`) opens without an error
//!   and draws something;
//! - one object of each kind drawn by its command (`shape.*`), and a box drawn with the mouse in
//!   Box mode; undo takes it all away, redo brings it back;
//! - saved as Fig 4 `.fig`, `.fig.gz` and packed `.figz` and opened again: the same figure;
//!   exported as Fig 3.2 (`fig32`), a Fig 3.2 file that opens with every object;
//! - exported in every language of the export panel this build writes, with and without
//!   Typeset with TeX (where TeX is installed); RustFig's own PDF, SVG and PNG open again with
//!   the figure in them, LaTeX texts as LaTeX texts;
//! - library placing from a library of a plain and a gzipped figure;
//! - settings: Cancel and Ok in Global settings and Set units change nothing; settings changed
//!   (export language, paper, orientation, units, a user color) survive Quit and a new start.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use serde_json::{json, Value};

use crate::xfig_compare::{json_str, Rf};

fn esc(s: &str) -> String {
    super::esc(s)
}

/// A free local port (bound, then released for the app).
fn free_port() -> Result<u16, String> {
    let l = std::net::TcpListener::bind("127.0.0.1:0").map_err(|e| format!("no local port: {e}"))?;
    l.local_addr().map(|a| a.port()).map_err(|e| e.to_string())
}

/// One control call: the result, or the error message.
fn call(rf: &mut Rf, method: &str, params: &Value) -> Result<Value, String> {
    let reply = rf.call(method, &params.to_string())?;
    let v: Value = serde_json::from_str(reply.trim()).map_err(|e| format!("{method}: reply is not JSON: {e}"))?;
    if let Some(e) = v.get("error") {
        return Err(e.get("message").and_then(Value::as_str).unwrap_or("error").to_string());
    }
    Ok(v.get("result").cloned().unwrap_or(Value::Null))
}

fn run(rf: &mut Rf, command: &str, params: Value) -> Result<Value, String> {
    call(rf, "ui.run", &json!({"command": command, "params": params})).map_err(|e| format!("{command}: {e}"))
}

fn objects(rf: &mut Rf) -> usize {
    run(rf, "object.list", json!({}))
        .ok()
        .and_then(|v| v.get("objects").and_then(Value::as_array).map(Vec::len))
        .unwrap_or(0)
}

/// Fig 4 text with every `file="…"` value left out.
fn without_files(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(i) = rest.find(" file=\"") {
        out.push_str(rest.get(..i).unwrap_or(""));
        let after = rest.get(i + 7..).unwrap_or("");
        rest = after.find('"').and_then(|j| after.get(j + 1..)).unwrap_or("");
    }
    out.push_str(rest);
    out
}

/// The figure as Fig text, without the comment lines that name the file.
fn fig_text(rf: &mut Rf) -> String {
    run(rf, "file.save_data", json!({"format": "fig"}))
        .ok()
        .and_then(|v| v.get("data").and_then(Value::as_str).map(str::to_string))
        .unwrap_or_default()
}

fn warnings(v: &Value) -> Vec<String> {
    v.get("warnings")
        .and_then(Value::as_array)
        .map(|w| w.iter().filter_map(Value::as_str).map(str::to_string).collect())
        .unwrap_or_default()
}

/// The preferences as RustFig keeps them (`prefs.get`'s `xfig` and `rustfig` tables).
fn prefs(rf: &mut Rf) -> Value {
    run(rf, "prefs.get", json!({}))
        .map(|v| json!({"xfig": v.get("xfig").cloned(), "rustfig": v.get("rustfig").cloned()}))
        .unwrap_or(Value::Null)
}

/// A screenshot that shows more than an empty window.
fn shot(rf: &mut Rf, path: &Path) -> bool {
    std::thread::sleep(std::time::Duration::from_millis(300));
    if rf.shot(path).is_err() {
        return false;
    }
    image::open(path).is_ok_and(|img| {
        let rgb = img.to_rgb8();
        let first = *rgb.get_pixel(0, 0);
        rgb.pixels().filter(|p| **p != first).count() > 1000
    })
}

fn have_tex() -> bool {
    ["pdflatex", "lualatex"]
        .iter()
        .any(|t| crate::xfig_compare::have(t, &["/Library/TeX/texbin", "/opt/homebrew/bin"]))
}

/// The example drawings: the gallery's figures and the large examples.
fn examples(root: &Path) -> Vec<PathBuf> {
    let mut v = Vec::new();
    let mut add = |d: &Path| {
        if let Ok(rd) = std::fs::read_dir(d) {
            for e in rd.flatten() {
                let p = e.path();
                let n = p.to_string_lossy();
                if n.ends_with(".fig") || n.ends_with(".fig.gz") {
                    v.push(p);
                }
            }
        }
    };
    add(&root.join("examples/gallery"));
    if let Ok(rd) = std::fs::read_dir(root.join("examples")) {
        for e in rd.flatten() {
            if e.path().is_dir() && e.file_name() != "gallery" && e.file_name() != "ai" {
                add(&e.path());
            }
        }
    }
    v.sort();
    v
}

struct Report {
    bad: Vec<String>,
    notes: Vec<String>,
    shots: Vec<(String, String)>,
}

impl Report {
    fn check(&mut self, ok: bool, what: impl Into<String>) {
        if !ok {
            self.bad.push(what.into());
        }
    }
    fn result<T>(&mut self, r: Result<T, String>) -> Option<T> {
        r.map_err(|e| self.bad.push(e)).ok()
    }
}

pub fn step(root: &Path, out: &Path, app: &Path) -> Result<(bool, String), String> {
    let work = out.join("app");
    let _ = std::fs::remove_dir_all(&work);
    let shots = work.join("shots");
    std::fs::create_dir_all(&shots).map_err(|e| e.to_string())?;
    let first = work.join("start.fig");
    std::fs::copy(root.join("examples/gallery/carnot.fig"), &first)
        .map_err(|e| format!("examples/gallery/carnot.fig: {e}"))?;
    let mut r = Report {
        bad: Vec::new(),
        notes: Vec::new(),
        shots: Vec::new(),
    };
    let mut rf = Rf::start(app, free_port()?, &work, &first)?;
    let tex = have_tex();
    let snap = |rf: &mut Rf, r: &mut Report, name: &str, what: &str| {
        let p = shots.join(format!("{name}.png"));
        if shot(rf, &p) {
            r.shots.push((format!("app/shots/{name}.png"), what.to_string()));
        } else {
            r.bad.push(format!("screenshot {what}: blank or missing"));
        }
    };

    // The examples.
    let ex = examples(root);
    for (i, f) in ex.iter().enumerate() {
        let name = f
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        match run(&mut rf, "file.open", json!({"path": f})) {
            Err(e) => r.bad.push(format!("{name}: {e}")),
            Ok(v) => {
                // The reader's warnings say what is in the file (xfig gives them too).
                let w = warnings(&v);
                if !w.is_empty() {
                    r.notes
                        .push(format!("{name}: {} reader warnings, as \"{}\"", w.len(), w[0]));
                }
                r.check(objects(&mut rf) > 0, format!("{name}: no objects"));
                let _ = run(&mut rf, "view.zoom_fit", json!({}));
                if i < 4 || name.starts_with("inclined") {
                    snap(&mut rf, &mut r, &format!("example-{i}"), &name);
                }
            }
        }
    }
    r.notes.push(format!("{} example drawings opened", ex.len()));

    // One object of each kind, and a box drawn with the mouse.
    r.result(run(&mut rf, "file.new", json!({})));
    let picture = work.join("picture.png");
    let _ = std::fs::copy(root.join("examples/gallery/carnot.png"), &picture);
    let shapes = [
        (
            "shape.rectangle",
            json!({"x": 600, "y": 600, "width": 1800, "height": 1200}),
        ),
        ("shape.circle", json!({"cx": 3600, "cy": 1200, "r": 600})),
        ("shape.ellipse", json!({"cx": 5400, "cy": 1200, "rx": 900, "ry": 500})),
        (
            "shape.polyline",
            json!({"points": [[600, 2400], [1800, 3000], [2400, 2400]]}),
        ),
        (
            "shape.polygon",
            json!({"points": [[3000, 2400], [4200, 2400], [3600, 3300]]}),
        ),
        (
            "shape.regular_polygon",
            json!({"cx": 5400, "cy": 2850, "r": 500, "sides": 6}),
        ),
        (
            "shape.spline",
            json!({"points": [[600, 3900], [1500, 4500], [2400, 3900]]}),
        ),
        (
            "shape.arc",
            json!({"points": [[3000, 4500], [3600, 3900], [4200, 4500]]}),
        ),
        (
            "shape.text",
            json!({"x": 4800, "y": 4200, "text": "$x^2$ text", "special": true}),
        ),
        (
            "shape.dimension_line",
            json!({"x1": 600, "y1": 5400, "x2": 2400, "y2": 5400}),
        ),
        (
            "shape.picture",
            json!({"path": picture, "x": 3000, "y": 4800, "width": 1200, "height": 900}),
        ),
    ];
    let mut drawn = 0;
    for (cmd, p) in shapes {
        match run(&mut rf, cmd, p) {
            Ok(_) => drawn += 1,
            Err(e) => r.bad.push(e),
        }
    }
    let before_mouse = objects(&mut rf);
    // At zoom 1 with the figure's corner in view: `Rf` maps Fig units to window points so.
    let _ = run(&mut rf, "view.zoom_set", json!({"zoom": 1}));
    let _ = run(&mut rf, "view.pan_origin", json!({}));
    let _ = rf.layout();
    r.result(run(&mut rf, "tool.box", json!({})));
    r.result(rf.clicks(&[(6600.0, 600.0), (7800.0, 1800.0)]));
    let _ = run(&mut rf, "tool.escape", json!({}));
    let n = objects(&mut rf);
    let boxes = n.saturating_sub(before_mouse);
    r.check(
        boxes == 1,
        format!("a box drawn with the mouse in Box mode: {before_mouse} objects before, {n} after"),
    );
    snap(
        &mut rf,
        &mut r,
        "drawn",
        "one object of each kind, and a box drawn with the mouse",
    );
    let full = fig_text(&mut rf);
    // One undo step per object (one more would undo File > New, which gives the figure before
    // it back, as xfig).
    for _ in 0..drawn + boxes {
        let _ = run(&mut rf, "edit.undo", json!({}));
    }
    let after_undo = objects(&mut rf);
    for _ in 0..drawn + boxes {
        let _ = run(&mut rf, "edit.redo", json!({}));
    }
    r.check(
        after_undo == 0,
        format!("undo of everything leaves {after_undo} objects"),
    );
    r.check(
        fig_text(&mut rf) == full,
        "undo then redo of everything: not the same figure",
    );
    r.notes.push(format!(
        "{drawn} objects drawn by command, one with the mouse; undo and redo of all"
    ));

    // Save in the native format (Fig 4: plain, gzipped, packed) and open again.
    for name in ["saved.fig", "saved.fig.gz", "saved.figz"] {
        let p = work.join(name);
        if r.result(run(&mut rf, "file.save", json!({"path": p}))).is_some() {
            let head = std::fs::read(&p).unwrap_or_default();
            let magic: &[u8] = match name {
                "saved.fig" => b"#FIG 4.",
                "saved.figz" => b"PK\x03\x04",
                _ => b"\x1f\x8b",
            };
            r.check(head.starts_with(magic), format!("{name}: not a Fig 4 file of its kind"));
            r.result(run(&mut rf, "file.new", json!({})));
            if r.result(run(&mut rf, "file.open", json!({"path": p}))).is_some() {
                // Packing moves the picture under `pictures/` (fig4.md §11): its file name differs.
                let same = if name.ends_with(".figz") {
                    without_files(&fig_text(&mut rf)) == without_files(&full)
                } else {
                    fig_text(&mut rf) == full
                };
                r.check(same, format!("{name} opened again: not the same figure"));
            }
        }
    }
    // Save as Fig 3.2 (the xfig export): a Fig 3.2 file that opens with every object.
    let p32 = work.join("saved-fig32.fig");
    if r.result(run(&mut rf, "file.export", json!({"path": p32, "format": "fig32"})))
        .is_some()
    {
        let head = std::fs::read(&p32).unwrap_or_default();
        r.check(head.starts_with(b"#FIG 3.2"), "Save as Fig 3.2: not a Fig 3.2 file");
        r.result(run(&mut rf, "file.new", json!({})));
        if r.result(run(&mut rf, "file.open", json!({"path": p32}))).is_some() {
            let n = objects(&mut rf);
            r.check(
                n == drawn + boxes,
                format!("Save as Fig 3.2 opened again: {n} objects, not {}", drawn + boxes),
            );
        }
        r.result(run(&mut rf, "file.open", json!({"path": work.join("saved.fig")})));
    }

    // Exports, and RustFig's own PDF, SVG and PNG opened again.
    let formats = run(&mut rf, "file.export_formats", json!({})).unwrap_or(Value::Null);
    let list: Vec<(String, String)> = formats
        .get("formats")
        .and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .filter(|f| f.get("available").and_then(Value::as_bool).unwrap_or(false))
                .filter_map(|f| {
                    Some((
                        f.get("id")?.as_str()?.to_string(),
                        f.get("extension")?.as_str()?.to_string(),
                    ))
                })
                .collect()
        })
        .unwrap_or_default();
    let exports = work.join("exports");
    let _ = std::fs::create_dir_all(&exports);
    let mut written = 0;
    for typeset in if tex { vec![false, true] } else { vec![false] } {
        for (id, ext) in &list {
            let ext = ext.trim_start_matches('.');
            let p = exports.join(format!("figure-{}.{ext}", if typeset { "tex" } else { "plain" }));
            let p = p.with_file_name(format!(
                "{id}-{}",
                p.file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_default()
            ));
            let res = run(
                &mut rf,
                "file.export",
                json!({"path": p, "format": id, "typeset_latex": typeset}),
            );
            match res {
                Err(e) => r.bad.push(format!("export {id} (typeset {typeset}): {e}")),
                Ok(_) => {
                    let size = std::fs::metadata(&p).map(|m| m.len()).unwrap_or(0);
                    r.check(size > 0, format!("export {id} (typeset {typeset}): no file"));
                    written += 1;
                }
            }
        }
    }
    r.notes.push(format!(
        "{written} exports in {} languages{}",
        list.len(),
        if tex {
            ", with and without Typeset with TeX"
        } else {
            " (no TeX: without Typeset with TeX only)"
        }
    ));
    // With the figure stored in them (the Embed row), RustFig's own PDF, SVG and PNG open as
    // the figure again.
    for ext in ["pdf", "svg", "png"] {
        let p = exports.join(format!("embedded.{ext}"));
        r.result(run(&mut rf, "file.open", json!({"path": work.join("saved.fig")})));
        if r.result(run(
            &mut rf,
            "file.export",
            json!({"path": p, "format": ext, "embed": true, "typeset_latex": tex}),
        ))
        .is_none()
        {
            continue;
        }
        r.result(run(&mut rf, "file.new", json!({})));
        match run(&mut rf, "file.open", json!({"path": p})) {
            Err(e) => r.bad.push(format!("RustFig's own {ext} opened again: {e}")),
            Ok(v) => {
                r.check(
                    warnings(&v).is_empty(),
                    format!("RustFig's own {ext} opened again: warnings {:?}", warnings(&v)),
                );
                let n = objects(&mut rf);
                r.check(
                    n == drawn + boxes,
                    format!("RustFig's own {ext} opened again: {n} objects, not {}", drawn + boxes),
                );
                r.check(
                    fig_text(&mut rf).contains("$x^2$ text"),
                    format!("RustFig's own {ext} opened again: the LaTeX text is not back"),
                );
            }
        }
    }

    // Library placing, from a plain and a gzipped figure.
    let lib = work.join("library/Test");
    let _ = std::fs::create_dir_all(&lib);
    let _ = std::fs::copy(work.join("saved.fig"), lib.join("plain.fig"));
    let _ = std::fs::copy(work.join("saved.fig.gz"), lib.join("packed.fig.gz"));
    r.result(run(&mut rf, "file.new", json!({})));
    if r.result(run(&mut rf, "library.use", json!({"path": work.join("library")})))
        .is_some()
    {
        for name in ["plain", "packed"] {
            r.result(run(
                &mut rf,
                "library.place",
                json!({"library": "Test", "name": name, "x": 600, "y": 600}),
            ));
        }
        r.check(
            objects(&mut rf) == 2,
            format!("library: {} objects placed, not 2", objects(&mut rf)),
        );
        snap(
            &mut rf,
            &mut r,
            "library",
            "a plain and a gzipped library figure placed",
        );
    }

    // Settings: Cancel and Ok change nothing.
    r.result(run(&mut rf, "file.open", json!({"path": work.join("saved.fig")})));
    let p0 = prefs(&mut rf);
    let f0 = fig_text(&mut rf);
    for (open, button, what) in [
        ("app.global_settings", "Cancel", "Global settings, Cancel"),
        ("app.global_settings", "Ok", "Global settings, Ok"),
        ("app.unit_panel", "Cancel", "Set units, Cancel"),
        ("app.unit_panel", "Set", "Set units, Set"),
    ] {
        r.result(run(&mut rf, open, json!({})));
        std::thread::sleep(std::time::Duration::from_millis(300));
        if button == "Ok" {
            snap(&mut rf, &mut r, "global-settings", "Global settings");
        }
        let reply = rf.call("ui.click_label", &format!(r#"{{"label":{}}}"#, json_str(button)))?;
        r.check(!reply.contains("\"error\""), format!("{what}: no {button} button"));
        r.check(prefs(&mut rf) == p0, format!("{what}: the settings changed"));
        r.check(fig_text(&mut rf) == f0, format!("{what}: the figure changed"));
    }

    // Settings survive Quit and a new start.
    let changes = [
        ("exportLanguage", json!("pdf")),
        ("paper_size", json!("A4")),
        ("landscape", json!(false)),
        ("inches", json!(false)),
    ];
    for (k, v) in &changes {
        r.result(run(&mut rf, "prefs.set", json!({"resource": k, "value": v})));
    }
    r.result(run(
        &mut rf,
        "prefs.add_color",
        json!({"name": "release check", "rgb": "#12ab34"}),
    ));
    let p1 = prefs(&mut rf);
    r.result(run(&mut rf, "file.new", json!({})));
    r.check(rf.quit(20), "Quit: the app did not end");
    drop(rf);
    let mut rf = Rf::start(app, free_port()?, &work, &first)?;
    let p2 = prefs(&mut rf);
    r.check(p2 == p1, "settings after Quit and a new start: not the ones set");
    let s = p2.to_string();
    for (k, v) in &changes {
        r.check(
            s.contains(&format!("\"{k}\":{v}")),
            format!("after a new start: {k} is not {v}"),
        );
    }
    r.check(
        s.to_lowercase().contains("12ab34"),
        "after a new start: the user color is gone",
    );
    snap(&mut rf, &mut r, "restart", "after Quit and a new start");
    r.notes.push("settings: Cancel and Ok in Global settings and Set units change nothing; export language, paper, orientation, units and a user color survive a restart".into());
    let _ = rf.quit(10);
    r.bad.extend(rf.log.drain(..).map(|l| format!("control: {l}")));

    let ok = r.bad.is_empty();
    let mut h = String::from("<ul>");
    for n in &r.notes {
        let _ = write!(h, "<li>{}</li>", esc(n));
    }
    for b in &r.bad {
        let _ = write!(h, "<li class=bad>{}</li>", esc(b));
    }
    h.push_str("</ul><p>");
    for (src, what) in &r.shots {
        let _ = write!(
            h,
            "<a href=\"{src}\"><img src=\"{src}\" width=240 title=\"{0}\" alt=\"{0}\"></a> ",
            esc(what)
        );
    }
    h.push_str("</p>");
    Ok((ok, h))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn file_values_are_left_out() {
        assert_eq!(
            without_files("picture 0 0 1 1 file=\"a/b.png\" flipped\nbox 1\n"),
            "picture 0 0 1 1 flipped\nbox 1\n"
        );
        assert_eq!(without_files("x file=\"open"), "x");
    }
}
