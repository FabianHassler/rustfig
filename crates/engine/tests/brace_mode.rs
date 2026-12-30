#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! Brace mode (V16): two clicks give the span, the third the height and
//! the side; left a curly brace, middle a square bracket, right a round one.

use rustfig_engine::geom::Point;
use rustfig_engine::model::ObjectKind;
use rustfig_engine::{Button, Engine, Key, ToolEvent, ToolKind};
use serde_json::json;

fn press(e: &mut Engine, x: f64, y: f64, button: Button, shift: bool) {
    e.tool_event(ToolEvent::Press {
        pos: Point::new(x, y),
        button,
        shift,
    })
    .unwrap();
}

fn engine() -> Engine {
    let mut e = Engine::new();
    e.execute("tool.brace", &json!({})).unwrap();
    e
}

fn bbox(e: &Engine, i: usize) -> (Point, Point) {
    let b = e.doc().objects[i].geometry_bbox();
    (b.min, b.max)
}

#[test]
fn a_curly_brace_below_a_span() {
    let mut e = engine();
    assert_eq!(e.tool(), ToolKind::Brace);
    let h = e.mouse_hints();
    assert_eq!(
        (h.left, h.middle, h.right),
        ("curly brace", "square bracket", "round bracket")
    );
    press(&mut e, 1200.0, 1200.0, Button::Left, false);
    assert_eq!(e.mouse_hints().left, "span end");
    press(&mut e, 4800.0, 1200.0, Button::Left, false);
    assert_eq!(e.mouse_hints().left, "set height");
    // The preview follows the pointer.
    e.tool_event(ToolEvent::Move {
        pos: Point::new(3000.0, 1500.0),
    })
    .unwrap();
    assert_eq!(e.overlay().preview.len(), 1);
    press(&mut e, 3000.0, 1500.0, Button::Left, false);
    assert_eq!(e.doc().objects.len(), 1);
    let ObjectKind::Polyline(pl) = &e.doc().objects[0].kind else {
        panic!()
    };
    // From one end to the other, the tip in the middle, 300 below.
    assert_eq!(pl.points.first().copied(), Some(Point::new(1200.0, 1200.0)));
    assert_eq!(pl.points.last().copied(), Some(Point::new(4800.0, 1200.0)));
    assert!(pl.points.contains(&Point::new(3000.0, 1500.0)));
    assert_eq!(pl.style.area_fill, -1);
    let (min, max) = bbox(&e, 0);
    assert_eq!((min.y, max.y), (1200.0, 1500.0));
    // Symmetric about the tip.
    let n = pl.points.len();
    for i in 0..n {
        let (p, q) = (pl.points[i], pl.points[n - 1 - i]);
        assert!(
            (p.x - 3000.0 + (q.x - 3000.0)).abs() <= 1.0 && (p.y - q.y).abs() <= 1.0,
            "{p:?} {q:?}"
        );
    }
    assert!(!e.tool_busy());
    assert!(e.undo());
    assert!(e.doc().objects.is_empty());
}

#[test]
fn the_tip_moves_with_the_bar_and_the_side_with_the_pointer() {
    let mut e = engine();
    e.execute("indicator.set", &json!({"brace_tip": 25})).unwrap();
    press(&mut e, 0.0, 0.0, Button::Left, false);
    press(&mut e, 4800.0, 0.0, Button::Left, false);
    press(&mut e, 2400.0, -450.0, Button::Left, false);
    let ObjectKind::Polyline(pl) = &e.doc().objects[0].kind else {
        panic!()
    };
    assert!(pl.points.contains(&Point::new(1200.0, -450.0)));
}

#[test]
fn square_and_round_brackets() {
    let mut e = engine();
    press(&mut e, 1200.0, 1200.0, Button::Middle, false);
    // Shift: the span is horizontal or vertical.
    // Another button does nothing: the one that started goes on.
    press(&mut e, 1250.0, 3600.0, Button::Left, true);
    assert_eq!(e.mouse_hints().middle, "span end");
    assert_eq!(e.mouse_hints().left, "");
    press(&mut e, 1250.0, 3600.0, Button::Middle, true);
    press(&mut e, 900.0, 2400.0, Button::Middle, false);
    let ObjectKind::Polyline(pl) = &e.doc().objects[0].kind else {
        panic!()
    };
    // Going down the page, the right is to the left of the screen.
    assert_eq!(
        pl.points,
        vec![
            Point::new(1200.0, 1200.0),
            Point::new(900.0, 1200.0),
            Point::new(900.0, 3600.0),
            Point::new(1200.0, 3600.0)
        ]
    );
    press(&mut e, 0.0, 0.0, Button::Right, false);
    press(&mut e, 2400.0, 0.0, Button::Right, false);
    press(&mut e, 1200.0, 600.0, Button::Right, false);
    let ObjectKind::Arc(arc) = &e.doc().objects[1].kind else {
        panic!()
    };
    assert_eq!(arc.points[1], Point::new(1200.0, 600.0));
}

#[test]
fn escape_and_too_small() {
    let mut e = engine();
    press(&mut e, 0.0, 0.0, Button::Left, false);
    // The same point again does not make a span.
    press(&mut e, 0.0, 0.0, Button::Left, false);
    assert_eq!(e.mouse_hints().left, "span end");
    e.tool_event(ToolEvent::Key(Key::Escape)).unwrap();
    assert!(!e.tool_busy());
    // No height: refused with a message, still waiting.
    press(&mut e, 0.0, 0.0, Button::Left, false);
    press(&mut e, 2400.0, 0.0, Button::Left, false);
    press(&mut e, 1200.0, 0.0, Button::Left, false);
    assert!(e.doc().objects.is_empty());
    assert!(e.tool_busy());
    // The command refuses bad input.
    for bad in [
        json!({"x1": 0, "y1": 0, "x2": 0, "y2": 0, "height": 100}),
        json!({"x1": 0, "y1": 0, "x2": 100, "y2": 0, "height": 100, "kind": "wavy"}),
        json!({"x1": 0, "y1": 0, "x2": 100, "y2": 0, "height": 100, "tip": 101}),
        json!({"x1": 0, "y1": 0, "x2": 1e9, "y2": 0, "height": 100}),
    ] {
        assert!(e.execute("shape.brace", &bad).is_err(), "{bad}");
    }
}
