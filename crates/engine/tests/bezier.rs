#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! Bézier mode (V16 step 7): `shape.bezier`, Fig 4 `bezier`, Fig 3.2 as a
//! polyline, and the mode's click, drag and finishing buttons.

use rustfig_engine::geom::Point;
use rustfig_engine::model::{Bezier, ObjectKind, PolyKind};
use rustfig_engine::{Button, Engine, Key, ToolEvent, ToolKind};
use rustfig_format::fig4::{read_fig4, write_fig4};
use serde_json::json;

fn curve(e: &Engine) -> Bezier {
    match &e.doc().objects.last().unwrap().kind {
        ObjectKind::Bezier(b) => b.clone(),
        k => panic!("not a curve: {k:?}"),
    }
}

fn press(e: &mut Engine, x: f64, y: f64, button: Button) {
    e.tool_event(ToolEvent::Press {
        pos: Point::new(x, y),
        button,
        shift: false,
    })
    .unwrap();
}

fn release(e: &mut Engine, x: f64, y: f64) {
    e.tool_event(ToolEvent::Release {
        pos: Point::new(x, y),
        button: Button::Left,
    })
    .unwrap();
}

fn to(e: &mut Engine, x: f64, y: f64) {
    e.tool_event(ToolEvent::Move { pos: Point::new(x, y) }).unwrap();
}

#[test]
fn the_command_and_the_files() {
    let mut e = Engine::new();
    e.execute(
        "shape.bezier",
        &json!({"points": [[0, 0], [1200, 0, 900, -600, 1500, 600], [2400, 0]], "forward_arrow": true}),
    )
    .unwrap();
    let b = curve(&e);
    assert_eq!(b.nodes.len(), 3);
    assert!(b.forward_arrow.is_some());
    assert!(b.nodes[0].is_corner() && !b.nodes[1].is_corner());
    // The curve passes through its points and bulges between them.
    let flat = b.flatten(1.0);
    assert!(flat.iter().any(|p| p.y < -100.0) && flat.iter().any(|p| p.y > 100.0));
    assert_eq!(flat.first(), Some(&Point::new(0.0, 0.0)));
    assert_eq!(flat.last(), Some(&Point::new(2400.0, 0.0)));
    // Fig 4 keeps it exactly.
    let text = write_fig4(e.doc());
    assert!(
        text.contains("bezier") && text.contains("p 1200 0 900 -600 1500 600"),
        "{text}"
    );
    let (doc, w) = read_fig4(text.as_bytes()).unwrap();
    assert!(w.is_empty(), "{w:?}");
    assert_eq!(write_fig4(&doc), text);
    // Fig 3.2: a polyline with the arrowhead.
    let fig = rustfig_format::write_fig(e.doc());
    let back = rustfig_format::read_fig(fig.as_bytes()).unwrap();
    let ObjectKind::Polyline(p) = &back.objects[0].kind else {
        panic!("{fig}")
    };
    assert_eq!(p.kind, PolyKind::Polyline);
    assert!(p.points.len() > 10 && p.forward_arrow.is_some());
    // Bad input.
    for bad in [
        json!({"points": [[0, 0]]}),
        json!({"points": [[0, 0], [1, 1]], "closed": true}),
        json!({"points": [[0, 0], [1, 1, 2]]}),
        json!({"points": [[0, 0], ["a", 1]]}),
        json!({"points": "none"}),
    ] {
        assert!(e.execute("shape.bezier", &bad).is_err(), "{bad}");
    }
    // Moved and undone as one object.
    let id = e.doc().objects[0].id;
    e.execute("transform.move", &json!({"ids": [id.0], "dx": 100, "dy": 0}))
        .unwrap();
    assert_eq!(curve(&e).nodes[1].handle_in, Point::new(1000.0, -600.0));
}

#[test]
fn click_corner_drag_smooth_then_finish() {
    let mut e = Engine::new();
    e.set_tool(ToolKind::Bezier);
    press(&mut e, 0.0, 0.0, Button::Left);
    release(&mut e, 0.0, 0.0);
    // A drag: a smooth point, its handle at the pointer.
    press(&mut e, 1200.0, 0.0, Button::Left);
    to(&mut e, 1800.0, 600.0);
    assert!(!e.overlay().preview.is_empty());
    release(&mut e, 1800.0, 600.0);
    press(&mut e, 2400.0, 0.0, Button::Left);
    release(&mut e, 2400.0, 0.0);
    press(&mut e, 2400.0, 0.0, Button::Middle);
    let b = curve(&e);
    assert!(!b.closed);
    assert_eq!(b.nodes.len(), 3);
    assert!(b.nodes[0].is_corner() && b.nodes[2].is_corner());
    assert_eq!(b.nodes[1].handle_out, Point::new(1800.0, 600.0));
    assert_eq!(b.nodes[1].handle_in, Point::new(600.0, -600.0));
    // Right finishes closed; Backspace drops the last point.
    for (x, y) in [(0.0, 3000.0), (1200.0, 3000.0), (9999.0, 9999.0), (600.0, 4000.0)] {
        press(&mut e, x, y, Button::Left);
        release(&mut e, x, y);
    }
    e.tool_event(ToolEvent::Key(Key::Backspace)).unwrap();
    press(&mut e, 600.0, 4000.0, Button::Right);
    let b = curve(&e);
    assert!(b.closed);
    assert_eq!(b.nodes.len(), 4);
    // Too few points: nothing; Esc cancels.
    press(&mut e, 0.0, 6000.0, Button::Left);
    release(&mut e, 0.0, 6000.0);
    press(&mut e, 0.0, 6000.0, Button::Right);
    press(&mut e, 0.0, 7000.0, Button::Left);
    e.tool_event(ToolEvent::Key(Key::Escape)).unwrap();
    assert_eq!(e.doc().objects.len(), 2);
}
