#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! Mark mode (V16): left a vertex dot, middle an open circle, right a
//! cross, of the indicator's Mark Size, at the snapped point.

use rustfig_engine::geom::Point;
use rustfig_engine::model::{Color, ObjectKind};
use rustfig_engine::{Button, Engine, ToolEvent, ToolKind};
use serde_json::json;

fn press(e: &mut Engine, x: f64, y: f64, button: Button) {
    e.tool_event(ToolEvent::Press {
        pos: Point::new(x, y),
        button,
        shift: false,
    })
    .unwrap();
}

#[test]
fn the_three_marks() {
    let mut e = Engine::new();
    e.execute("indicator.set", &json!({"snap": "none"})).ok();
    e.execute("tool.mark", &json!({})).unwrap();
    assert_eq!(e.tool(), ToolKind::Mark);
    let h = e.mouse_hints();
    assert_eq!((h.left, h.middle, h.right), ("vertex dot", "open circle", "cross"));
    press(&mut e, 1200.0, 1200.0, Button::Left);
    press(&mut e, 2400.0, 1200.0, Button::Middle);
    press(&mut e, 3600.0, 1200.0, Button::Right);
    let objs = &e.doc().objects;
    assert_eq!(objs.len(), 3);
    // The dot: a circle of 0.05 in (60 Fig units) filled in the pen color.
    let ObjectKind::Ellipse(dot) = &objs[0].kind else {
        panic!("dot")
    };
    assert_eq!(dot.radii, Point::new(30.0, 30.0));
    assert_eq!(dot.center, Point::new(1200.0, 1200.0));
    assert_eq!(dot.style.fill_color, dot.style.pen_color);
    assert_eq!(dot.style.area_fill, 20);
    // The open circle: filled white.
    let ObjectKind::Ellipse(c) = &objs[1].kind else {
        panic!("circle")
    };
    assert_eq!(c.style.fill_color, Color::WHITE);
    // The cross: two strokes grouped, as wide as the mark.
    let ObjectKind::Compound(x) = &objs[2].kind else {
        panic!("cross")
    };
    assert_eq!(x.objects.len(), 2);
    let bb = objs[2].geometry_bbox();
    assert!((bb.width() - 2.0 * (30.0f64 / 2f64.sqrt()).round()).abs() < 1e-9);
    // Each mark is one undo step.
    assert!(e.undo());
    assert_eq!(e.doc().objects.len(), 2);
}

#[test]
fn the_size_follows_the_bar_and_the_units() {
    let mut e = Engine::new();
    e.execute("indicator.set", &json!({"mark_size": 0.5})).unwrap();
    e.execute("shape.mark", &json!({"x": 0, "y": 0})).unwrap();
    let ObjectKind::Ellipse(dot) = &e.doc().objects[0].kind else {
        panic!()
    };
    assert_eq!(dot.radii.x, 300.0);
    // An explicit size, and bad ones refused.
    e.execute("shape.mark", &json!({"x": 0, "y": 0, "size": 1.0, "kind": "circle"}))
        .unwrap();
    let ObjectKind::Ellipse(c) = &e.doc().objects[1].kind else {
        panic!()
    };
    assert_eq!(c.radii.x, 600.0);
    for bad in [
        json!({"x": 0, "y": 0, "size": 0}),
        json!({"x": 0, "y": 0, "size": 11}),
        json!({"x": 0, "y": 0, "kind": "star"}),
    ] {
        assert!(e.execute("shape.mark", &bad).is_err());
    }
    // A bad bar value falls back to the default.
    e.execute("indicator.set", &json!({"mark_size": -3})).unwrap();
    assert!(e.indicator.mark_size > 0.0);
}
