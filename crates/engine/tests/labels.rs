#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! Attached labels (V16, Text mode's middle button): a text that keeps its
//! place beside the object it labels, in the same undo step; saved in Fig 4
//! as `to=` with `id=` on the labeled object.

use rustfig_engine::geom::Point;
use rustfig_engine::model::{Object, ObjectId, ObjectKind};
use rustfig_engine::{Button, Engine, ToolEvent};
use rustfig_format::fig4::{read_fig4, write_fig4};
use serde_json::json;

fn add(e: &mut Engine, cmd: &str, p: serde_json::Value) -> u64 {
    e.execute(cmd, &p).unwrap()["id"].as_u64().unwrap()
}

fn object(e: &Engine, id: u64) -> Object {
    (*e.doc().objects.iter().find(|o| o.id.0 == id).unwrap().clone()).clone()
}

fn origin(e: &Engine, id: u64) -> Point {
    match object(e, id).kind {
        ObjectKind::Text(t) => t.origin,
        k => panic!("not a text: {k:?}"),
    }
}

/// A 1200 box at the origin and a text labeling it, right of it.
fn labeled_box() -> (Engine, u64, u64) {
    let mut e = Engine::new();
    let b = add(
        &mut e,
        "shape.rectangle",
        json!({"x": 0, "y": 0, "width": 1200, "height": 1200}),
    );
    let t = add(
        &mut e,
        "shape.text",
        json!({"x": 1500, "y": 600, "text": "A", "anchor": "baseline", "to": b}),
    );
    (e, b, t)
}

#[test]
fn a_label_follows_its_object_in_the_same_undo_step() {
    let (mut e, b, t) = labeled_box();
    assert_eq!(object(&e, t).label_of(), Some(ObjectId(b)));
    e.execute("transform.move", &json!({"ids": [b], "dx": 240, "dy": -120}))
        .unwrap();
    assert_eq!(origin(&e, t), Point::new(1740.0, 480.0));
    e.execute("edit.undo", &json!({})).unwrap();
    assert_eq!(origin(&e, t), Point::new(1500.0, 600.0));
    // Scaled about its corner: the label keeps its offset from the middle.
    e.execute(
        "transform.scale",
        &json!({"ids": [b], "sx": 2, "sy": 2, "cx": 0, "cy": 0}),
    )
    .unwrap();
    assert_eq!(origin(&e, t), Point::new(2100.0, 1200.0));
}

#[test]
fn a_label_moved_with_its_object_or_by_itself_keeps_that_place() {
    let (mut e, b, t) = labeled_box();
    e.execute("transform.move", &json!({"ids": [b, t], "dx": 100, "dy": 0}))
        .unwrap();
    assert_eq!(origin(&e, t), Point::new(1600.0, 600.0));
    e.execute("transform.move", &json!({"ids": [t], "dx": 0, "dy": 300}))
        .unwrap();
    assert_eq!(origin(&e, t), Point::new(1600.0, 900.0));
    // Still attached, at the new offset.
    e.execute("transform.move", &json!({"ids": [b], "dx": -100, "dy": 0}))
        .unwrap();
    assert_eq!(origin(&e, t), Point::new(1500.0, 900.0));
}

#[test]
fn deleting_the_object_leaves_a_plain_text() {
    let (mut e, b, t) = labeled_box();
    e.execute("edit.delete", &json!({"ids": [b]})).unwrap();
    assert_eq!(object(&e, t).label_of(), None);
    assert!(object(&e, t).extras.is_none());
    e.execute("edit.undo", &json!({})).unwrap();
    assert_eq!(object(&e, t).label_of(), Some(ObjectId(b)));
}

#[test]
fn a_label_of_a_label_follows_too() {
    let (mut e, b, t) = labeled_box();
    let u = add(
        &mut e,
        "shape.text",
        json!({"x": 1500, "y": 900, "text": "B", "anchor": "baseline", "to": t}),
    );
    e.execute("transform.move", &json!({"ids": [b], "dx": 60, "dy": 0}))
        .unwrap();
    assert_eq!(origin(&e, t), Point::new(1560.0, 600.0));
    assert_eq!(origin(&e, u), Point::new(1560.0, 900.0));
}

#[test]
fn labels_are_saved_with_ids_and_read_back() {
    let (e, _, _) = labeled_box();
    let text = write_fig4(e.doc());
    assert!(text.contains(" id=1"), "{text}");
    assert!(text.contains(" to=1"), "{text}");
    let (doc, warnings) = read_fig4(text.as_bytes()).unwrap();
    assert!(warnings.is_empty(), "{warnings:?}");
    let label = doc.objects.last().unwrap();
    let to = label.label_of().unwrap();
    assert!(matches!(doc.get(to).unwrap().kind, ObjectKind::Polyline(_)));
    assert_eq!(write_fig4(&doc), text);
}

#[test]
fn a_label_of_a_missing_object_reads_as_a_plain_text() {
    let text = "#FIG 4.0\nbox 0 0 1200 1200 id=1\ntext 1500 600 \"A\" to=7\n";
    let (doc, warnings) = read_fig4(text.as_bytes()).unwrap();
    assert_eq!(doc.objects.len(), 2);
    assert!(doc.objects[1].label_of().is_none());
    assert_eq!(warnings.len(), 1, "{warnings:?}");
    let bad = "#FIG 4.0\nbox 0 0 1200 1200 id=1\ntext 1500 600 \"A\" to=1.5\n";
    let (doc, _) = read_fig4(bad.as_bytes()).unwrap();
    assert!(doc.objects.iter().all(|o| o.label_of().is_none()));
}

#[test]
fn bad_to_params_are_refused() {
    let (mut e, _, _) = labeled_box();
    for to in [json!(999), json!("a"), json!(-1), json!(1.5)] {
        let p = json!({"x": 0, "y": 0, "text": "x", "to": to});
        assert!(e.execute("shape.text", &p).is_err(), "{p}");
    }
}

#[test]
fn text_modes_middle_button_labels_the_object_clicked() {
    let mut e = Engine::new();
    let b = add(
        &mut e,
        "shape.rectangle",
        json!({"x": 0, "y": 0, "width": 1200, "height": 1200}),
    );
    e.execute("tool.text", &json!({})).unwrap();
    let press = |e: &mut Engine, x: f64, y: f64, button: Button| {
        e.tool_event(ToolEvent::Press {
            pos: Point::new(x, y),
            button,
            shift: false,
        })
        .unwrap();
    };
    // On the box's edge: a label of it.
    press(&mut e, 1200.0, 600.0, Button::Middle);
    e.tool_event(ToolEvent::Text("ab".into())).unwrap();
    // The middle button finishes it, as in xfig.
    press(&mut e, 6000.0, 6000.0, Button::Middle);
    let label = e.doc().objects.last().unwrap().clone();
    assert!(matches!(label.kind, ObjectKind::Text(_)));
    assert_eq!(label.label_of(), Some(ObjectId(b)));
    // Nowhere near an object (and nothing to paste): no text starts.
    press(&mut e, 6000.0, 6000.0, Button::Middle);
    e.tool_event(ToolEvent::Text("cd".into())).unwrap();
    assert_eq!(e.doc().objects.len(), 2);
    // The left button makes a plain text.
    press(&mut e, 3000.0, 3000.0, Button::Left);
    e.tool_event(ToolEvent::Text("ef".into())).unwrap();
    press(&mut e, 6000.0, 6000.0, Button::Middle);
    assert_eq!(e.doc().objects.last().unwrap().label_of(), None);
}
