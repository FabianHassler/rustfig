#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! RV12 (review 2026-12-23): tool state that was lost or stuck: a refused
//! Ctrl+click's release flag outliving its click, an arc finished too early,
//! a restored browser copy opened through a command.

use rustfig_engine::geom::Point;
use rustfig_engine::{Button, Engine, Key, ToolEvent, ToolKind};
use serde_json::json;

fn press(e: &mut Engine, x: f64, y: f64) {
    e.tool_event(ToolEvent::Press {
        pos: Point::new(x, y),
        button: Button::Left,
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

fn refused_ctrl_click(e: &mut Engine) {
    // A Ctrl+left while a tool is at work is refused, and so is its release.
    e.tool_event(ToolEvent::Ctrl {
        pos: Point::new(500.0, 500.0),
        button: Button::Left,
        shift: false,
    })
    .unwrap();
}

/// The refused click's release never came (lost); the next click's release
/// must still reach the tool.
#[test]
fn a_lost_release_is_not_swallowed_later() {
    let mut e = Engine::new();
    e.set_tool(ToolKind::Polyline);
    press(&mut e, 0.0, 0.0);
    assert!(e.tool_busy());
    refused_ctrl_click(&mut e);
    // Escape ends the line; a mode switch would too.
    e.escape().unwrap();
    e.set_tool(ToolKind::Box);
    press(&mut e, 0.0, 0.0);
    // Box drags from press to release: the release finishes it.
    e.tool_event(ToolEvent::Move {
        pos: Point::new(1200.0, 900.0),
    })
    .unwrap();
    release(&mut e, 1200.0, 900.0);
    assert_eq!(e.doc().objects.len(), 1, "the box was made on its release");
}

#[test]
fn an_arc_is_not_dropped_before_its_third_point() {
    let mut e = Engine::new();
    e.set_tool(ToolKind::Arc);
    press(&mut e, 0.0, 0.0);
    release(&mut e, 0.0, 0.0);
    press(&mut e, 600.0, 600.0);
    release(&mut e, 600.0, 600.0);
    e.tool_event(ToolEvent::Key(Key::Enter)).unwrap();
    assert!(e.tool_busy(), "two points: the arc is still being drawn");
    press(&mut e, 1200.0, 0.0);
    release(&mut e, 1200.0, 0.0);
    assert_eq!(e.doc().objects.len(), 1);

    // Three points on a line: xfig's message, no arc.
    e.set_tool(ToolKind::Arc);
    for x in [0.0, 600.0, 1200.0] {
        press(&mut e, x, 3000.0);
        release(&mut e, x, 3000.0);
    }
    assert_eq!(e.doc().objects.len(), 1);
    assert_eq!(e.status(), "Invalid ARC geometry");
}

#[test]
fn a_recovered_copy_opens_unsaved_with_its_name() {
    let mut e = Engine::new();
    let fig = "#FIG 3.2\nLandscape\nCenter\nInches\nLetter\n100.00\nSingle\n-2\n1200 2\n\
2 1 0 1 -1 -1 50 -1 -1 0.000 0 0 -1 0 0 2\n\t0 0 100 100\n";
    e.execute(
        "file.open_data",
        &json!({"data": fig, "name": "kept.fig", "recovered": true}),
    )
    .unwrap();
    assert_eq!((e.path(), e.is_modified()), (Some("kept.fig"), true));
    e.execute("file.open_data", &json!({"data": fig, "name": null, "recovered": true}))
        .unwrap();
    assert_eq!((e.path(), e.is_modified()), (None, true));
    e.execute("file.open_data", &json!({"data": fig, "name": "plain.fig"}))
        .unwrap();
    assert!(!e.is_modified());
}
