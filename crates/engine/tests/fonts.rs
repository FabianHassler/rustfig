#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! V3: fonts by name: the PostScript 35, `Default` and the LaTeX fonts in
//! every command that takes a font; numbers still work.

use rustfig_engine::Engine;
use rustfig_model::{ObjectId, ObjectKind, Text, TextFont};
use serde_json::{json, Value};

fn text(e: &Engine, r: &Value) -> Text {
    match &e.doc().get(ObjectId(r["id"].as_u64().unwrap())).unwrap().kind {
        ObjectKind::Text(t) => t.clone(),
        _ => panic!("not a text"),
    }
}

#[test]
fn texts_take_font_names() {
    let mut e = Engine::new();
    let r = e
        .execute(
            "shape.text",
            &json!({"x": 0, "y": 0, "text": "a", "font": "Helvetica-Bold"}),
        )
        .unwrap();
    let t = text(&e, &r);
    assert_eq!((t.font, t.is_postscript()), (18, true));
    assert_eq!(t.text_font().name(), "Helvetica-Bold");
    e.execute(
        "object.set_attributes",
        &json!({"ids": [r["id"]], "font": "latex sans serif"}),
    )
    .unwrap();
    let t = text(&e, &r);
    assert_eq!(t.text_font(), TextFont::Latex(4));
    e.execute(
        "object.set_attributes",
        &json!({"ids": [r["id"]], "font": "Times Roman"}),
    )
    .unwrap();
    assert_eq!(text(&e, &r).text_font(), TextFont::PostScript(0));
    // Numbers still work, with `postscript`.
    let r = e
        .execute(
            "shape.text",
            &json!({"x": 0, "y": 0, "text": "b", "font": 16, "postscript": true}),
        )
        .unwrap();
    assert_eq!(text(&e, &r).text_font().name(), "Helvetica");
    // An unknown font is refused and names the choices.
    let err = e
        .execute(
            "shape.text",
            &json!({"x": 0, "y": 0, "text": "c", "font": "No Such Font 12345"}),
        )
        .unwrap_err();
    assert!(err.to_string().contains("Times-Roman"), "{err}");
    assert!(e
        .execute(
            "shape.text",
            &json!({"x": 0, "y": 0, "text": "c", "font": "x".repeat(500)})
        )
        .is_err());
}

#[test]
fn the_indicator_and_find_take_font_names() {
    let mut e = Engine::new();
    e.execute("indicator.set", &json!({"font": "LaTeX Bold"})).unwrap();
    assert_eq!((e.indicator.font, e.indicator.postscript), (2, false));
    e.execute("indicator.set", &json!({"font": "Courier"})).unwrap();
    assert_eq!((e.indicator.font, e.indicator.postscript), (12, true));
    let r = e
        .execute("shape.text", &json!({"x": 0, "y": 0, "text": "mono"}))
        .unwrap();
    assert_eq!(text(&e, &r).text_font().name(), "Courier");
    e.execute(
        "shape.text",
        &json!({"x": 0, "y": 600, "text": "times", "font": "Times-Roman"}),
    )
    .unwrap();
    let f = e.execute("edit.find_objects", &json!({"font": "Courier"})).unwrap();
    assert_eq!(f["count"], 1, "{f}");
    assert_eq!(f["ids"][0], r["id"]);
    assert!(e.execute("indicator.set", &json!({"font": "nonsense font"})).is_err());
}

#[test]
fn the_builtin_font_sets_are_listed() {
    let mut e = Engine::new();
    let r = e.execute("text.fonts", &json!({})).unwrap();
    assert_eq!(r["postscript"].as_array().unwrap().len(), 35);
    assert_eq!(r["latex"][4], "LaTeX Sans Serif");
    let r = e.execute("text.fonts", &json!({"set": "latex"})).unwrap();
    assert!(r.get("postscript").is_none());
    assert!(e.execute("text.fonts", &json!({"set": "x11"})).is_err());
}

/// The setting `system_fonts` decides which installed fonts the chooser
/// offers, by what each font's license lets a PDF embed.
#[test]
fn system_fonts_offered_by_embedding() {
    use rustfig_base::text::Embedding::{Never, Subset, Whole};
    use rustfig_engine::system_font_offered as offered;
    assert!(offered(0, Subset).is_ok());
    assert!(offered(0, Whole).is_err());
    assert!(offered(0, Never).is_err());
    assert!(offered(1, Whole).is_ok());
    assert!(offered(1, Never).is_err());
    assert!(offered(2, Never).is_ok());
    let mut e = rustfig_engine::Engine::new();
    assert_eq!(rustfig_engine::system_fonts_level(&e), 0);
    e.execute("prefs.set", &json!({"resource": "system_fonts", "value": 7}))
        .unwrap();
    assert_eq!(rustfig_engine::system_fonts_level(&e), 2);
}
