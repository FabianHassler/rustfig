#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! Guide mode and kept guides (V16 step 7b, modes.md A10): the three
//! buttons, one undo step each, Delete mode's click, View › Guides,
//! saved in Fig 4 files and never exported.

use rustfig_engine::geom::Point;
use rustfig_engine::model::Guide;
use rustfig_engine::{Button, Engine, SnapMode, ToolEvent, ToolKind};
use rustfig_format::fig4::{read_fig4, write_fig4};
use serde_json::json;

fn engine() -> Engine {
    let mut e = Engine::new();
    e.indicator.snap = SnapMode::Any;
    e
}

fn press(e: &mut Engine, x: f64, y: f64, button: Button) {
    e.tool_event(ToolEvent::Press {
        pos: Point::new(x, y),
        button,
        shift: false,
    })
    .unwrap();
}

fn release(e: &mut Engine, x: f64, y: f64, button: Button) {
    e.tool_event(ToolEvent::Release {
        pos: Point::new(x, y),
        button,
    })
    .unwrap();
}

fn moved(e: &mut Engine, x: f64, y: f64) {
    e.tool_event(ToolEvent::Move { pos: Point::new(x, y) }).unwrap();
}

#[test]
fn the_mode_buttons() {
    let mut e = engine();
    e.execute("tool.guide", &json!({})).unwrap();
    assert_eq!(e.tool(), ToolKind::Guide);
    let h = e.mouse_hints();
    assert_eq!(
        (h.left, h.middle, h.right),
        ("guide line", "guide circle", "horizontal/vertical")
    );
    // Left: two clicks.
    press(&mut e, 1000.0, 1000.0, Button::Left);
    release(&mut e, 1000.0, 1000.0, Button::Left);
    assert_eq!(e.mouse_hints().left, "second point");
    assert!(!e.overlay().guides.is_empty(), "rubber band");
    press(&mut e, 3000.0, 2000.0, Button::Left);
    assert_eq!(
        e.doc().guides,
        [Guide::Line {
            x1: 1000.0,
            y1: 1000.0,
            x2: 3000.0,
            y2: 2000.0
        }]
    );
    assert_eq!(e.status(), "added guide");
    // Middle: a drag from the center.
    press(&mut e, 2000.0, 2000.0, Button::Middle);
    moved(&mut e, 2600.0, 2800.0);
    release(&mut e, 2600.0, 2800.0, Button::Middle);
    assert_eq!(
        e.doc().guides[1],
        Guide::Circle {
            cx: 2000.0,
            cy: 2000.0,
            r: 1000.0
        }
    );
    // Right: the first movement chooses.
    press(&mut e, 4000.0, 4000.0, Button::Right);
    release(&mut e, 4000.0, 4000.0, Button::Right);
    moved(&mut e, 4500.0, 4050.0);
    assert_eq!(e.doc().guides[2], Guide::Horizontal { y: 4000.0 });
    press(&mut e, 5000.0, 5000.0, Button::Right);
    release(&mut e, 5000.0, 5000.0, Button::Right);
    moved(&mut e, 5010.0, 4400.0);
    assert_eq!(e.doc().guides[3], Guide::Vertical { x: 5000.0 });
    assert_eq!(e.doc().guides.len(), 4);
    // Each is one undo step.
    e.execute("edit.undo", &json!({})).unwrap();
    assert_eq!(e.doc().guides.len(), 3);
    // Another button while one is busy does nothing.
    press(&mut e, 100.0, 100.0, Button::Left);
    press(&mut e, 200.0, 200.0, Button::Middle);
    assert_eq!(e.doc().guides.len(), 3);
}

#[test]
fn commands_show_clear_and_refuse() {
    let mut e = engine();
    e.execute("guide.add", &json!({"kind": "vertical", "x": 600})).unwrap();
    e.execute("guide.add", &json!({"kind": "circle", "cx": 0, "cy": 0, "r": 500}))
        .unwrap();
    let l = e.execute("guide.list", &json!({})).unwrap();
    assert_eq!(l["guides"][0], json!({"kind": "vertical", "x": 600.0}));
    assert_eq!(l["shown"], json!(true));
    e.execute("view.toggle_guides", &json!({})).unwrap();
    assert!(!e.show_guides);
    // Hidden guides are not picked.
    assert_eq!(e.guide_at(Point::new(600.0, 0.0), 10.0), None);
    e.execute("view.toggle_guides", &json!({"on": true})).unwrap();
    assert_eq!(e.guide_at(Point::new(605.0, 9999.0), 10.0), Some(0));
    assert_eq!(e.guide_at(Point::new(300.0, 400.0), 10.0), Some(1));
    let r = e.execute("guide.remove", &json!({"x": 600, "y": 50})).unwrap();
    assert_eq!(r["removed"], json!(0));
    assert_eq!(e.doc().guides.len(), 1);
    e.execute("guide.clear", &json!({})).unwrap();
    assert!(e.doc().guides.is_empty());
    e.execute("edit.undo", &json!({})).unwrap();
    assert_eq!(e.doc().guides.len(), 1, "clear is one undo step");
    for bad in [
        json!({"kind": "line", "x1": 0, "y1": 0, "x2": 0, "y2": 0}),
        json!({"kind": "circle", "cx": 0, "cy": 0, "r": 0}),
        json!({"kind": "circle", "cx": 0, "cy": 0, "r": -5}),
        json!({"kind": "vertical", "x": 1e300}),
        json!({"kind": "vertical", "x": "a"}),
        json!({"kind": "spiral"}),
        json!({}),
    ] {
        assert!(e.execute("guide.add", &bad).is_err(), "{bad}");
    }
    assert!(e.execute("guide.remove", &json!({"index": 7})).is_err());
    assert!(e.execute("guide.remove", &json!({"index": -1})).is_err());
    assert!(e.execute("guide.remove", &json!({"x": 1e9, "y": 1e9})).is_err());
}

#[test]
fn delete_mode_removes_a_guide_not_under_an_object() {
    let mut e = engine();
    e.execute("guide.add", &json!({"kind": "horizontal", "y": 3000}))
        .unwrap();
    e.execute("shape.circle", &json!({"cx": 1000, "cy": 3000, "r": 300}))
        .unwrap();
    e.execute("tool.delete", &json!({})).unwrap();
    // On the circle: the circle goes, the guide stays.
    press(&mut e, 700.0, 3000.0, Button::Left);
    assert!(e.doc().objects.is_empty());
    assert_eq!(e.doc().guides.len(), 1);
    press(&mut e, 5000.0, 3002.0, Button::Left);
    assert!(e.doc().guides.is_empty());
    assert_eq!(e.status(), "removed guide");
}

#[test]
fn saved_in_fig4_never_exported() {
    let mut e = engine();
    e.execute(
        "guide.add",
        &json!({"kind": "line", "x1": 0, "y1": 0, "x2": 2400, "y2": 1200}),
    )
    .unwrap();
    e.execute(
        "guide.add",
        &json!({"kind": "circle", "cx": 1200, "cy": 1200, "r": 600.5}),
    )
    .unwrap();
    e.execute("guide.add", &json!({"kind": "horizontal", "y": -30}))
        .unwrap();
    e.execute("guide.add", &json!({"kind": "vertical", "x": 45})).unwrap();
    let text = write_fig4(e.doc());
    assert!(text.contains("guides {"), "{text}");
    assert!(text.contains("line 0 0 2400 1200"), "{text}");
    assert!(text.contains("circle 1200 1200 601"), "whole units: {text}");
    let (back, _) = read_fig4(text.as_bytes()).unwrap();
    assert_eq!(back.guides, e.doc().guides);
    // A later version's kind and broken guides are left out; the rest read.
    let odd = text.replace("vertical 45", "vertical 45\n        spiral 1 2\n        circle 0 0 0");
    let (back, _) = read_fig4(odd.as_bytes()).unwrap();
    assert_eq!(back.guides.len(), 4);
    // Exports draw nothing for them: the same as with no guides.
    e.execute("shape.circle", &json!({"cx": 300, "cy": 300, "r": 100}))
        .unwrap();
    let export = |e: &mut Engine| e.execute("file.export_data", &json!({"format": "svg"})).unwrap()["data"].clone();
    let with = export(&mut e);
    e.execute("guide.clear", &json!({})).unwrap();
    assert_eq!(export(&mut e), with);
}
