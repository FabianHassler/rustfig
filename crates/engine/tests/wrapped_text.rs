#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! Wrapped text (V16, Text mode's right button): a text with a width breaks
//! at spaces; drawn and exported as its lines (a LaTeX text as a
//! `\parbox`), saved in Fig 4 as `wrap=`.

use rustfig_engine::geom::Point;
use rustfig_engine::model::{ObjectKind, Text};
use rustfig_engine::{Button, Engine, ToolEvent};
use rustfig_format::fig4::{read_fig4, write_fig4};
use serde_json::json;

const WORDS: &str = "the quick brown fox jumps over the lazy dog";

fn last_text(e: &Engine) -> Text {
    match &e.doc().objects.last().unwrap().kind {
        ObjectKind::Text(t) => t.clone(),
        k => panic!("not a text: {k:?}"),
    }
}

#[test]
fn a_wrapped_text_is_one_object_of_several_lines() {
    let mut e = Engine::new();
    e.execute(
        "shape.text",
        &json!({"x": 0, "y": 1200, "text": format!("{WORDS}\nsecond paragraph"), "wrap": 1800, "postscript": true, "font": "Times-Roman"}),
    )
    .unwrap();
    assert_eq!(e.doc().objects.len(), 1, "the newline stays inside");
    let t = last_text(&e);
    assert_eq!(t.wrap, Some(1800.0));
    assert!(t.wrapped_lines >= 4, "{}", t.wrapped_lines);
    assert!(t.length <= 1800.0, "{}", t.length);
    // The box covers every line.
    let b = e.doc().objects[0].geometry_bbox();
    assert!(b.max.y - b.min.y > 3.0 * 12.0 * 15.0, "{b:?}");
    // Fig 4 keeps the width; Fig 3.2 gets the lines in a group.
    let text = write_fig4(e.doc());
    assert!(text.contains("wrap=1800"), "{text}");
    let (doc, w) = read_fig4(text.as_bytes()).unwrap();
    assert!(w.is_empty(), "{w:?}");
    assert_eq!(write_fig4(&doc), text);
    let fig = rustfig_format::write_fig(e.doc());
    let back = rustfig_format::read_fig(fig.as_bytes()).unwrap();
    let ObjectKind::Compound(c) = &back.objects[0].kind else {
        panic!("{fig}")
    };
    assert_eq!(c.objects.len() as u32, t.wrapped_lines);
    // Exports draw its lines: fig2dev gets one text per line.
    let fig2 = rustfig_format::bridge::from_model(e.doc());
    let n = format!("{fig2:?}").matches("lazy").count();
    assert_eq!(n, 1);
    for bad in [json!(0), json!(-5), json!("wide")] {
        assert!(e
            .execute("shape.text", &json!({"x": 0, "y": 0, "text": "a", "wrap": bad}))
            .is_err());
    }
}

#[test]
fn the_right_button_drags_the_width_then_text_is_typed() {
    let mut e = Engine::new();
    e.execute("tool.text", &json!({})).unwrap();
    e.tool_event(ToolEvent::Press {
        pos: Point::new(600.0, 1200.0),
        button: Button::Right,
        shift: false,
    })
    .unwrap();
    e.tool_event(ToolEvent::Move {
        pos: Point::new(2400.0, 1300.0),
    })
    .unwrap();
    assert!(!e.overlay().preview.is_empty(), "the width shows");
    e.tool_event(ToolEvent::Release {
        pos: Point::new(2400.0, 1300.0),
        button: Button::Right,
    })
    .unwrap();
    e.tool_event(ToolEvent::Text(WORDS.into())).unwrap();
    // Return: a paragraph in the same text.
    e.tool_event(ToolEvent::Key(rustfig_engine::Key::Enter)).unwrap();
    e.tool_event(ToolEvent::Text("end".into())).unwrap();
    e.tool_event(ToolEvent::Press {
        pos: Point::new(9000.0, 9000.0),
        button: Button::Middle,
        shift: false,
    })
    .unwrap();
    assert_eq!(e.doc().objects.len(), 1);
    let t = last_text(&e);
    assert_eq!(t.wrap, Some(1800.0));
    assert_eq!(t.text, format!("{WORDS}\nend"));
    assert_eq!(t.origin.x, 600.0);
    // A right click without a drag, then another button: no text.
    e.tool_event(ToolEvent::Press {
        pos: Point::new(600.0, 4000.0),
        button: Button::Right,
        shift: false,
    })
    .unwrap();
    e.tool_event(ToolEvent::Release {
        pos: Point::new(600.0, 4000.0),
        button: Button::Right,
    })
    .unwrap();
    e.tool_event(ToolEvent::Press {
        pos: Point::new(600.0, 4000.0),
        button: Button::Left,
        shift: false,
    })
    .unwrap();
    e.tool_event(ToolEvent::Key(rustfig_engine::Key::Escape)).unwrap();
    assert_eq!(e.doc().objects.len(), 1);
}
