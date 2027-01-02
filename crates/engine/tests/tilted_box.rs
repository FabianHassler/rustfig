#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! Tilted boxes (V16 step 7): a box or rounded box turned by any angle
//! stays a box: drawn with the right button, kept by Rotate, saved in
//! Fig 4 with `angle=`, a polygon in Fig 3.2.

use rustfig_engine::geom::Point;
use rustfig_engine::model::{ObjectKind, PolyKind, Polyline};
use rustfig_engine::{Button, Engine, ToolEvent, ToolKind};
use rustfig_format::fig4::{read_fig4, write_fig4};
use serde_json::json;

fn line(e: &Engine) -> Polyline {
    match &e.doc().objects.last().unwrap().kind {
        ObjectKind::Polyline(p) => p.clone(),
        k => panic!("not a line: {k:?}"),
    }
}

fn deg(p: &Polyline) -> f64 {
    p.box_frame().unwrap().angle.to_degrees()
}

#[test]
fn a_tilted_box_is_a_box_in_fig4_and_a_polygon_in_fig32() {
    let mut e = Engine::new();
    e.execute(
        "shape.rectangle",
        &json!({"x": 0, "y": 0, "width": 2400, "height": 1200, "angle": 30}),
    )
    .unwrap();
    e.execute(
        "shape.rectangle",
        &json!({"x": 0, "y": 3000, "width": 2400, "height": 1200, "angle": -20, "radius": 10}),
    )
    .unwrap();
    let p = line(&e);
    assert_eq!(p.kind, PolyKind::ArcBox);
    assert!((deg(&p) + 20.0).abs() < 1e-9);
    let text = write_fig4(e.doc());
    assert!(text.contains("angle=30") && text.contains("angle=-20"), "{text}");
    let (doc, w) = read_fig4(text.as_bytes()).unwrap();
    assert!(w.is_empty(), "{w:?}");
    assert_eq!(write_fig4(&doc), text);
    let ObjectKind::Polyline(back) = &doc.objects[0].kind else {
        panic!()
    };
    assert_eq!(back.kind, PolyKind::Box);
    assert!((deg(back) - 30.0).abs() < 1e-6);
    // Fig 3.2: polygons (the rounded one with its corners flattened).
    let fig = rustfig_format::write_fig(e.doc());
    let old = rustfig_format::read_fig(fig.as_bytes()).unwrap();
    let kinds: Vec<(PolyKind, usize)> = old
        .objects
        .iter()
        .map(|o| match &o.kind {
            ObjectKind::Polyline(p) => (p.kind, p.points.len()),
            k => panic!("{k:?}"),
        })
        .collect();
    assert_eq!(kinds[0], (PolyKind::Polygon, 4));
    assert!(kinds[1].0 == PolyKind::Polygon && kinds[1].1 > 8, "{kinds:?}");
    assert!(e
        .execute(
            "shape.rectangle",
            &json!({"x": 0, "y": 0, "width": 10, "height": 10, "angle": "steep"})
        )
        .is_err());
}

#[test]
fn rotate_keeps_boxes_stretching_askew_does_not() {
    let mut e = Engine::new();
    e.execute(
        "shape.rectangle",
        &json!({"x": 0, "y": 0, "width": 2400, "height": 1200, "radius": 8}),
    )
    .unwrap();
    let id = e.doc().objects[0].id.0;
    e.execute("transform.rotate", &json!({"ids": [id], "angle": 25}))
        .unwrap();
    let p = line(&e);
    assert_eq!(p.kind, PolyKind::ArcBox);
    assert!((deg(&p) - 25.0).abs() < 1e-6, "{}", deg(&p));
    // Moving a corner keeps the angle.
    let c0 = p.points[0];
    e.execute(
        "point.move",
        &json!({"id": id, "index": 0, "x": c0.x - 300.0, "y": c0.y}),
    )
    .unwrap();
    let q = line(&e);
    assert!((deg(&q) - 25.0).abs() < 1e-6);
    assert_eq!(q.points[2], p.points[2], "the opposite corner stays");
    // Rotated back: along the axes again.
    e.execute("transform.rotate", &json!({"ids": [id], "angle": -25}))
        .unwrap();
    assert!(!line(&e).is_tilted_box());
    // Stretched while tilted: a polygon.
    e.execute("transform.rotate", &json!({"ids": [id], "angle": 10}))
        .unwrap();
    e.execute("transform.scale", &json!({"ids": [id], "sx": 2, "sy": 1}))
        .unwrap();
    assert_eq!(line(&e).kind, PolyKind::Polygon);
}

#[test]
fn the_right_button_draws_tilted_boxes() {
    for (tool, kind) in [(ToolKind::Box, PolyKind::Box), (ToolKind::ArcBox, PolyKind::ArcBox)] {
        let mut e = Engine::new();
        e.set_tool(tool);
        for (x, y) in [(0.0, 0.0), (1200.0, -1200.0), (1800.0, 0.0)] {
            e.tool_event(ToolEvent::Press {
                pos: Point::new(x, y),
                button: Button::Right,
                shift: false,
            })
            .unwrap();
        }
        let p = line(&e);
        assert_eq!(p.kind, kind);
        assert!((deg(&p) - 45.0).abs() < 1e-6, "{}", deg(&p));
    }
}
