#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! Marks, braces and axes keep their definition (V16, decided 2026-12-30):
//! Fig 4 writes `mark`, `brace` and `axes` nodes and reads the drawing back
//! from them; a drawing edited away from its definition is written as
//! drawn.

use rustfig_engine::model::annotation::Annotation;
use rustfig_engine::model::{Document, Object, ObjectKind};
use rustfig_engine::Engine;
use rustfig_format::fig4::{read_fig4, write_fig4};
use serde_json::json;

fn figure() -> Engine {
    let mut e = Engine::new();
    for (cmd, p) in [
        ("shape.mark", json!({"x": 1200, "y": 1200})),
        (
            "shape.mark",
            json!({"x": 2400, "y": 1200, "kind": "circle", "size": 0.1}),
        ),
        (
            "shape.mark",
            json!({"x": 3600, "y": 1200, "kind": "cross", "pen_color": "red"}),
        ),
        (
            "shape.brace",
            json!({"x1": 0, "y1": 2400, "x2": 3600, "y2": 2400, "height": 300, "tip": 25}),
        ),
        (
            "shape.brace",
            json!({"x1": 0, "y1": 3600, "x2": 3600, "y2": 3600, "height": -300, "kind": "round"}),
        ),
        (
            "shape.axes",
            json!({"axes": [[1200, 6000, 4800, 6000], [1200, 6000, 1200, 3600]], "thickness": 2}),
        ),
        (
            "shape.axes",
            json!({"axes": [[6000, 6000, 8000, 6000]], "labels": ["$t$"], "arrows": false, "kind": "middle"}),
        ),
        (
            "shape.axes",
            json!({"axes": [[1200, 9000, 4800, 9000], [1200, 9000, 1200, 7000]], "ticks": 0.5}),
        ),
        (
            "shape.axes",
            json!({"axes": [[6000, 9000, 9600, 9000], [7800, 10000, 7800, 8000]], "kind": "middle", "ticks": 0.25, "numbers": false}),
        ),
    ] {
        e.execute(cmd, &p).unwrap();
    }
    e
}

fn annotation(o: &Object) -> Option<&Annotation> {
    o.extras.as_ref()?.annotation.as_ref()
}

fn round_trip(doc: &Document) -> (String, Document) {
    let text = write_fig4(doc);
    let (back, warnings) = read_fig4(text.as_bytes()).unwrap();
    assert!(warnings.is_empty(), "{warnings:?}");
    (text, back)
}

#[test]
fn definitions_are_written_and_read_back() {
    let e = figure();
    let (text, back) = round_trip(e.doc());
    for node in [
        "mark 1200 1200 size=60",
        "kind=circle",
        "kind=cross",
        "brace 0 2400 3600 2400 height=300",
        "tip=25",
        "kind=round",
        "axes",
        "axis 1200 6000 4800 6000 label=\"$x$\"",
        "arrows=#false",
        "kind=middle",
        "ticks=600",
        "ticks=300 numbers=#false",
    ] {
        assert!(text.contains(node), "{node} missing in\n{text}");
    }
    // No plain circles, groups or lines: only the definitions.
    assert!(!text.contains("circle 1200"), "{text}");
    assert!(!text.contains("group"), "{text}");
    assert_eq!(back.objects.len(), e.doc().objects.len());
    for (a, b) in e.doc().objects.iter().zip(&back.objects) {
        assert_eq!(annotation(a), annotation(b));
        let def = annotation(b).unwrap();
        assert!(def.matches(b), "{def:?}");
        assert!(def.matches(a));
        assert_eq!(std::mem::discriminant(&a.kind), std::mem::discriminant(&b.kind));
    }
    // Written again: the same text.
    assert_eq!(write_fig4(&back), text);
}

#[test]
fn moved_and_turned_annotations_stay_annotations() {
    let mut e = figure();
    let ids: Vec<u64> = e.doc().objects.iter().map(|o| o.id.0).collect();
    e.execute("transform.move", &json!({"ids": ids, "dx": 600, "dy": -300}))
        .unwrap();
    e.execute(
        "transform.rotate",
        &json!({"ids": ids, "angle": 90, "cx": 3000, "cy": 3000}),
    )
    .unwrap();
    assert!(e.doc().objects.iter().all(|o| annotation(o).is_some()));
    let (text, back) = round_trip(e.doc());
    assert!(!text.contains("group"), "{text}");
    for o in &back.objects {
        assert!(annotation(o).unwrap().matches(o));
    }
}

#[test]
fn a_drawing_changed_inside_is_written_as_drawn() {
    let mut e = figure();
    // The cross's first stroke moved inside the group: a plain group now.
    let cross = e.doc().objects[2].clone();
    let mut changed: Object = (*cross).clone();
    if let ObjectKind::Compound(c) = &mut changed.kind {
        c.objects[0].translate(50.0, 0.0);
    }
    let mut doc = e.doc().clone();
    doc.objects = vec![std::sync::Arc::new(changed)];
    let (text, back) = round_trip(&doc);
    assert!(text.contains("group"), "{text}");
    assert!(!text.contains("mark"), "{text}");
    assert!(annotation(&back.objects[0]).is_none());
    // Moved, it stays a plain group: the edit inside is kept.
    let mut moved = changed_copy(&doc);
    moved.translate(100.0, 0.0);
    assert!(annotation(&moved).is_none());
    let _ = &mut e;
}

fn changed_copy(doc: &Document) -> Object {
    (*doc.objects[0]).clone()
}

#[test]
fn bad_annotations_are_kept_unread() {
    for bad in [
        "mark 0 0 kind=star",
        "mark 0 0 size=-1",
        "brace 0 0 100 0",
        "brace 0 0 0 0 height=10",
        "axes",
        "axes { axis 0 0 0 0 }",
        "mark 0 0 size=1e300",
    ] {
        let src = format!("#FIG 4.0\nfigure {{\n}}\n{bad}\n");
        let (doc, warnings) = read_fig4(src.as_bytes()).unwrap();
        assert!(doc.objects.is_empty(), "{bad}");
        assert!(!warnings.is_empty(), "{bad}");
    }
}
