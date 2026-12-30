#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! Connect mode (V16): press on one object, click on the other; left a
//! straight link, middle an elbow, right a curve.

use rustfig_engine::geom::Point;
use rustfig_engine::model::annotation::{Annotation, LinkEnd, LinkKind};
use rustfig_engine::model::{Object, ObjectKind};
use rustfig_engine::{Button, Engine, Key, ToolEvent, ToolKind};
use serde_json::json;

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

/// Two boxes, 1200 square, at x 0 and x 3600; Connect mode.
fn engine() -> Engine {
    let mut e = Engine::new();
    for x in [0, 3600] {
        e.execute(
            "shape.rectangle",
            &json!({"x": x, "y": 0, "width": 1200, "height": 1200}),
        )
        .unwrap();
    }
    e.execute("tool.connect", &json!({})).unwrap();
    e
}

fn link(e: &Engine) -> (Object, Annotation) {
    let o = (**e.doc().objects.last().unwrap()).clone();
    let a = o.extras.as_ref().and_then(|x| x.annotation.clone()).expect("a link");
    (o, a)
}

fn points(o: &Object) -> Vec<Point> {
    match &o.kind {
        ObjectKind::Polyline(l) => l.points.clone(),
        k => panic!("{k:?}"),
    }
}

#[test]
fn press_and_click_make_a_straight_link() {
    let mut e = engine();
    assert_eq!(e.tool(), ToolKind::Connect);
    let h = e.mouse_hints();
    assert_eq!(
        (h.left, h.middle, h.right),
        ("straight link", "elbow link", "curved link")
    );
    // On the boxes' outlines, away from corners and side middles.
    press(&mut e, 1200.0, 300.0, Button::Left);
    assert_eq!(e.mouse_hints().left, "other end");
    release(&mut e, 1200.0, 300.0, Button::Left);
    e.tool_event(ToolEvent::Move {
        pos: Point::new(3600.0, 900.0),
    })
    .unwrap();
    assert_eq!(e.overlay().preview.len(), 1);
    press(&mut e, 3600.0, 900.0, Button::Left);
    assert_eq!(e.doc().objects.len(), 3);
    let (o, a) = link(&e);
    assert!(matches!(
        a,
        Annotation::Link {
            kind: LinkKind::Straight,
            ..
        }
    ));
    assert_eq!(points(&o), vec![Point::new(1200.0, 600.0), Point::new(3600.0, 600.0)]);
}

#[test]
fn a_drag_makes_an_elbow_and_a_side_middle_fixes_the_end() {
    let mut e = engine();
    press(&mut e, 600.0, 1200.0, Button::Middle);
    release(&mut e, 3600.0, 900.0, Button::Middle);
    let (_, a) = link(&e);
    match a {
        Annotation::Link {
            kind,
            from: LinkEnd::Object { at, .. },
            to: LinkEnd::Object { at: to_at, .. },
        } => {
            assert_eq!(kind, LinkKind::Elbow);
            assert_eq!(at, Some(Point::new(0.5, 1.0)));
            assert_eq!(to_at, None);
        }
        a => panic!("{a:?}"),
    }
}

#[test]
fn other_buttons_wait_and_escape_cancels() {
    let mut e = engine();
    press(&mut e, 1200.0, 300.0, Button::Right);
    release(&mut e, 1200.0, 300.0, Button::Right);
    press(&mut e, 3600.0, 900.0, Button::Left);
    assert_eq!(e.doc().objects.len(), 2);
    e.tool_event(ToolEvent::Key(Key::Escape)).unwrap();
    press(&mut e, 3600.0, 900.0, Button::Right);
    release(&mut e, 3600.0, 900.0, Button::Right);
    assert_eq!(e.doc().objects.len(), 2);
}

#[test]
fn two_free_ends_are_refused() {
    let mut e = engine();
    press(&mut e, 1800.0, 2400.0, Button::Left);
    release(&mut e, 1800.0, 2400.0, Button::Left);
    press(&mut e, 3000.0, 3000.0, Button::Left);
    assert_eq!(e.doc().objects.len(), 2);
    // A free end and an object make a link.
    press(&mut e, 3600.0, 900.0, Button::Left);
    assert_eq!(e.doc().objects.len(), 3);
    let (_, a) = link(&e);
    assert!(matches!(
        a,
        Annotation::Link {
            from: LinkEnd::Free(_),
            ..
        }
    ));
}
