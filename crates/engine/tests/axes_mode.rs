#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! Axes mode (V16): left x/y axes from an origin, middle axes crossing in a
//! box's middle, right 3D axes with an oblique x; arrowheads at the tips and
//! LaTeX labels beyond them, glued into one compound.

use rustfig_engine::geom::Point;
use rustfig_engine::model::{Object, ObjectKind};
use rustfig_engine::{Button, Engine, ToolEvent, ToolKind};
use serde_json::json;

fn press(e: &mut Engine, x: f64, y: f64, button: Button) {
    let pos = Point::new(x, y);
    e.tool_event(ToolEvent::Press {
        pos,
        button,
        shift: false,
    })
    .unwrap();
    e.tool_event(ToolEvent::Release { pos, button }).unwrap();
}

fn engine() -> Engine {
    let mut e = Engine::new();
    e.execute("tool.axes", &json!({})).unwrap();
    e
}

/// An axis line: start, tip, has an arrow.
type Line = (Point, Point, bool);

/// The axis lines and the label texts.
fn parts(o: &Object) -> (Vec<Line>, Vec<(String, Point)>) {
    let ObjectKind::Compound(c) = &o.kind else {
        panic!("not a compound")
    };
    let mut lines = Vec::new();
    let mut texts = Vec::new();
    for m in &c.objects {
        match &m.kind {
            ObjectKind::Polyline(p) => lines.push((p.points[0], p.points[1], p.forward_arrow.is_some())),
            ObjectKind::Text(t) => texts.push((t.text.clone(), t.origin)),
            _ => panic!("unexpected member"),
        }
    }
    (lines, texts)
}

#[test]
fn xy_axes_by_two_clicks() {
    let mut e = engine();
    assert_eq!(e.tool(), ToolKind::Axes);
    let h = e.mouse_hints();
    assert_eq!((h.left, h.middle, h.right), ("x/y axes", "crossing axes", "3D axes"));
    press(&mut e, 1200.0, 4800.0, Button::Left);
    assert_eq!(e.mouse_hints().left, "axes' tips");
    e.tool_event(ToolEvent::Move {
        pos: Point::new(4800.0, 1200.0),
    })
    .unwrap();
    assert_eq!(e.overlay().preview.len(), 1);
    press(&mut e, 4800.0, 1200.0, Button::Left);
    assert_eq!(e.doc().objects.len(), 1);
    let (lines, texts) = parts(&e.doc().objects[0]);
    assert_eq!(
        lines,
        vec![
            (Point::new(1200.0, 4800.0), Point::new(4800.0, 4800.0), true),
            (Point::new(1200.0, 4800.0), Point::new(1200.0, 1200.0), true)
        ]
    );
    assert_eq!(texts.len(), 2);
    assert_eq!(texts[0].0, "$x$");
    assert!(texts[0].1.x > 4800.0);
    assert_eq!(texts[1].0, "$y$");
    assert!(texts[1].1.y < 1200.0);
    let ObjectKind::Compound(c) = &e.doc().objects[0].kind else {
        panic!()
    };
    let ObjectKind::Text(t) = &c.objects[1].kind else {
        panic!()
    };
    assert!(
        t.flags & rustfig_engine::model::text_flags::SPECIAL != 0,
        "a LaTeX text"
    );
    assert!(!e.tool_busy());
    assert!(e.undo());
    assert!(e.doc().objects.is_empty());
}

#[test]
fn xy_axes_by_a_drag_and_without_arrows() {
    let mut e = engine();
    e.execute("indicator.set", &json!({"axes_arrows": false})).unwrap();
    let (a, b) = (Point::new(0.0, 2400.0), Point::new(2400.0, 0.0));
    e.tool_event(ToolEvent::Press {
        pos: a,
        button: Button::Left,
        shift: false,
    })
    .unwrap();
    e.tool_event(ToolEvent::Move { pos: b }).unwrap();
    e.tool_event(ToolEvent::Release {
        pos: b,
        button: Button::Left,
    })
    .unwrap();
    let (lines, _) = parts(&e.doc().objects[0]);
    assert!(lines.iter().all(|l| !l.2));
}

#[test]
fn crossing_axes_and_3d() {
    let mut e = engine();
    press(&mut e, 0.0, 0.0, Button::Middle);
    // Another button does nothing.
    press(&mut e, 2400.0, 1200.0, Button::Left);
    press(&mut e, 2400.0, 1200.0, Button::Middle);
    let (lines, _) = parts(&e.doc().objects[0]);
    assert_eq!(
        lines,
        vec![
            (Point::new(0.0, 600.0), Point::new(2400.0, 600.0), true),
            (Point::new(1200.0, 1200.0), Point::new(1200.0, 0.0), true)
        ]
    );
    // 3D: origin, x (down to the left at 225 degrees), y, z.
    press(&mut e, 3600.0, 3600.0, Button::Right);
    assert_eq!(e.mouse_hints().right, "x tip");
    press(&mut e, 2400.0, 4800.0, Button::Right);
    assert_eq!(e.mouse_hints().right, "y tip");
    press(&mut e, 6000.0, 3600.0, Button::Right);
    assert_eq!(e.mouse_hints().right, "z tip");
    press(&mut e, 3600.0, 1200.0, Button::Right);
    let (lines, texts) = parts(&e.doc().objects[1]);
    assert_eq!(lines.len(), 3);
    assert_eq!(lines[0].1, Point::new(2400.0, 4800.0));
    assert_eq!(lines[1].1, Point::new(6000.0, 3600.0));
    assert_eq!(lines[2].1, Point::new(3600.0, 1200.0));
    assert_eq!(
        texts.iter().map(|t| t.0.as_str()).collect::<Vec<_>>(),
        ["$x$", "$y$", "$z$"]
    );
}

#[test]
fn the_command_checks_its_input() {
    let mut e = Engine::new();
    e.execute("shape.axes", &json!({"axes": [[0, 0, 1200, 0]], "labels": ["$t$"]}))
        .unwrap();
    for bad in [
        json!({"axes": []}),
        json!({"axes": [[0, 0, 0, 0]]}),
        json!({"axes": [[0, 0, 1, 1], [0, 0, 1, 1], [0, 0, 1, 1], [0, 0, 1, 1]]}),
        json!({"axes": [[0, 0, 1]]}),
        json!({"axes": [[0, 0, 100, 0]], "labels": [3]}),
        json!({"axes": "x"}),
    ] {
        assert!(e.execute("shape.axes", &bad).is_err(), "{bad}");
    }
}
