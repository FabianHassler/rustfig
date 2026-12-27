//! B0: xfig's export languages through `file.export`, `file.export_data`
//! and `file.export_formats`.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use rustfig_engine::fig2dev::{language_available, languages::LANGUAGES};
use rustfig_engine::{base64_decode, Engine};
use serde_json::json;

fn drawing() -> Engine {
    let mut e = Engine::new();
    e.execute(
        "shape.rectangle",
        &json!({"x": 0, "y": 0, "width": 2400, "height": 1200}),
    )
    .unwrap();
    e
}

#[test]
fn formats_list_every_language_in_xfigs_order() {
    let mut e = Engine::new();
    let v = e.execute("file.export_formats", &json!({})).unwrap();
    let formats = v["formats"].as_array().unwrap();
    let ids: Vec<&str> = formats.iter().map(|f| f["id"].as_str().unwrap()).collect();
    let expected: Vec<&str> = LANGUAGES.iter().map(|l| l.id).collect();
    assert_eq!(ids, expected);
    assert_eq!(ids.first(), Some(&"pdf"));
    for f in formats {
        let available = f["available"].as_bool().unwrap();
        assert_eq!(available, f["status"] != "planned", "{f}");
        if f["status"] != "available" {
            assert!(f["task"].as_str().is_some(), "{f}");
        }
    }
}

#[test]
fn every_available_language_exports() {
    let mut e = drawing();
    for l in LANGUAGES.iter().filter(|l| language_available(l)) {
        let r = e.execute("file.export_data", &json!({"format": l.id})).unwrap();
        if let Some(files) = r["files"].as_array() {
            // PDF/LaTeX: graphics and LaTeX part.
            assert!(files.len() >= 2, "{}", l.id);
        } else {
            assert!(r.get("data").or(r.get("base64")).is_some(), "{}", l.id);
        }
    }
}

#[test]
fn retired_and_unknown_languages_are_errors() {
    let mut e = drawing();
    // Retired in RustFig 1.0 (the 0.9 line writes them).
    for retired in ["eps", "ps", "pstex", "box", "sld", "gif", "latex", "tk", "ibmgl"] {
        assert!(
            e.execute("file.export_data", &json!({"format": retired})).is_err(),
            "{retired}"
        );
    }
    for bad in [
        "",
        "bogus",
        "../../etc/passwd",
        "svg; rm -rf /",
        "ŝvg",
        &"x".repeat(10_000),
    ] {
        assert!(
            e.execute("file.export_data", &json!({"format": bad})).is_err(),
            "{bad:?}"
        );
    }
    assert!(e.execute("file.export_data", &json!({"format": 3})).is_err());
}

#[test]
fn files_pick_the_language_from_their_name() {
    let dir = std::env::temp_dir().join(format!("rustfig-export-languages-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut e = drawing();
    let path = |name: &str| dir.join(name).to_string_lossy().into_owned();

    let r = e.execute("file.export", &json!({"path": path("fig.tikz")})).unwrap();
    assert_eq!(r["format"], "tikz");
    let r = e
        .execute("file.export", &json!({"path": path("both.pdf"), "format": "pdftex"}))
        .unwrap();
    assert_eq!(r["paths"].as_array().unwrap().len(), 2);
    assert!(dir.join("both.pdf").is_file() && dir.join("both.pdf_t").is_file());

    let err = e.execute("file.export", &json!({"path": path("fig.tex")})).unwrap_err();
    assert!(err.message.contains("format"), "{}", err.message);
    assert!(e.execute("file.export", &json!({"path": path("fig.eps")})).is_err());
    assert!(!dir.join("fig.eps").exists());
    std::fs::remove_dir_all(&dir).unwrap();
}

/// The PDF of the drawing with these options, as text (its page dictionary is plain).
fn pdf(e: &mut Engine, options: serde_json::Value) -> String {
    let r = e
        .execute("file.export_data", &json!({"format": "pdf", "options": options}))
        .unwrap();
    String::from_utf8_lossy(&base64_decode(r["base64"].as_str().unwrap())).into_owned()
}

/// The page's width and height in points, rounded.
fn bbox(pdf: &str) -> (i64, i64) {
    let at = pdf.find("/MediaBox [").unwrap() + "/MediaBox [".len();
    let end = at + pdf[at..].find(']').unwrap();
    let v: Vec<f64> = pdf[at..end].split_whitespace().map(|n| n.parse().unwrap()).collect();
    ((v[2] - v[0]).round() as i64, (v[3] - v[1]).round() as i64)
}

/// The PDF without its dates and document id, which change from run to run.
fn strip_dates(pdf: &str) -> String {
    pdf.lines()
        .filter(|l| !l.contains("Date") && !l.contains("/ID"))
        .collect::<Vec<_>>()
        .join("\n")
}

#[test]
fn fig2dev_options_change_the_output() {
    let mut e = drawing();
    let plain = pdf(&mut e, json!({}));
    let (w, h) = bbox(&plain);
    // -b: a border of 10 points on every side.
    let (bw, bh) = bbox(&pdf(&mut e, json!({"border": 10})));
    assert_eq!((bw - w, bh - h), (20, 20));
    // -m 2 doubles the figure; -Z 4w makes it 4 inches wide (padding included).
    let (mw, _) = bbox(&pdf(&mut e, json!({"m": 2})));
    assert!((mw - 2 * w).abs() <= 2, "{mw} {w}");
    let (zw, _) = bbox(&pdf(&mut e, json!({"max_size": "4w"})));
    assert!((zw - 288).abs() <= 1, "{zw}");
    // -g, -N.
    let bg = pdf(&mut e, json!({"background": "red"}));
    let gray = pdf(&mut e, json!({"background": "red", "N": true}));
    assert_ne!(bbox(&bg), (0, 0));
    assert_ne!(strip_dates(&bg), strip_dates(&gray));
    assert_ne!(strip_dates(&bg), strip_dates(&plain));
    // Options may also be given by letter, with a dash.
    assert_eq!(
        strip_dates(&pdf(&mut e, json!({"-b": 10}))),
        strip_dates(&pdf(&mut e, json!({"border": 10})))
    );
}

#[test]
fn depth_options_select_objects_and_bounds() {
    let mut e = drawing();
    let r = e
        .execute(
            "shape.rectangle",
            &json!({"x": 6000, "y": 0, "width": 1200, "height": 1200}),
        )
        .unwrap();
    let id = r["id"].as_u64().unwrap();
    e.execute("arrange.set_depth", &json!({"ids": [id], "depth": 10}))
        .unwrap();
    // The page fits the objects: a multi-page figure with the standard
    // bounding box keeps fig2dev's bounds (F11).
    e.doc_mut().settings.multiple_pages = true;
    let all = pdf(&mut e, json!({}));
    let only_50 = pdf(&mut e, json!({"depths": "+50"}));
    let only_50_adjusted = pdf(&mut e, json!({"depths": "+50", "K": true}));
    // Without -K the page keeps the whole figure; with it, only depth 50 counts.
    assert_ne!(only_50, all);
    assert_eq!(bbox(&all), bbox(&only_50));
    assert!(bbox(&only_50_adjusted).0 < bbox(&all).0 / 2);
    assert_eq!(
        bbox(&pdf(&mut e, json!({"depths": "-10", "K": true}))),
        bbox(&only_50_adjusted)
    );
}

#[test]
fn bad_options_are_refused() {
    let mut e = drawing();
    let err = |e: &mut Engine, format: &str, options: serde_json::Value| {
        e.execute("file.export_data", &json!({"format": format, "options": options}))
            .unwrap_err()
            .message
    };
    assert!(err(&mut e, "pdf", json!({"nonsense": 1})).contains("no option"));
    // Options of retired formats: EPS previews, PostScript's composite fonts and boxes.
    for retired in ["preview", "composite_fonts", "bbox", "transparent"] {
        assert!(
            err(&mut e, "pdf", json!({retired: true})).contains("no option"),
            "{retired}"
        );
    }
    assert!(err(&mut e, "svg", json!({"title": "x"})).contains("no option"));
    // fig2dev takes -m and -Z together; -Z sizes the figure.
    assert!(e
        .execute("file.export_data", &json!({"format": "pdf", "options": [1]}))
        .is_err());
}

#[test]
fn formats_list_each_languages_options() {
    let mut e = Engine::new();
    let v = e.execute("file.export_formats", &json!({})).unwrap();
    let pdf = v["formats"]
        .as_array()
        .unwrap()
        .iter()
        .find(|f| f["id"] == "pdf")
        .unwrap();
    let keys: Vec<&str> = pdf["options"]
        .as_array()
        .unwrap()
        .iter()
        .map(|o| o["key"].as_str().unwrap())
        .collect();
    assert!(keys.contains(&"border") && keys.contains(&"depths"), "{keys:?}");
    assert!(
        !keys.contains(&"bbox") && !keys.contains(&"composite_fonts"),
        "{keys:?}"
    );
}
