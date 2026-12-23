#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! RV11 (review 2026-12-23): caps on work an untrusted request can ask for:
//! a huge bitmap export, NaN or huge pointer positions, Copy array's total.

use rustfig_engine::geom::Point;
use rustfig_engine::{Button, Engine, ToolEvent, ToolKind};
use serde_json::json;

fn with_box() -> Engine {
    let mut e = Engine::new();
    e.execute(
        "shape.rectangle",
        &json!({"x": 0, "y": 0, "width": 1200, "height": 1200}),
    )
    .unwrap();
    e
}

/// Magnification and dpi at their limits ask for ~10^16 pixels: refused
/// quickly, nothing allocated.
#[test]
fn a_huge_bitmap_export_is_refused() {
    let mut e = with_box();
    let t = std::time::Instant::now();
    let r = e.execute(
        "file.export_data",
        &json!({"format": "png", "magnification": 100000, "dpi": 100000}),
    );
    assert!(r.is_err(), "{r:?}");
    assert!(t.elapsed().as_secs() < 10, "{:?}", t.elapsed());
}

#[test]
fn pointer_positions_must_be_finite_and_in_range() {
    let mut e = with_box();
    e.set_tool(ToolKind::Box);
    for pos in [
        Point::new(f64::NAN, 0.0),
        Point::new(0.0, f64::INFINITY),
        Point::new(1e12, 0.0),
    ] {
        let press = ToolEvent::Press {
            pos,
            button: Button::Left,
            shift: false,
        };
        assert!(e.tool_event(press).is_err());
        assert!(e.tool_event(ToolEvent::Move { pos }).is_err());
    }
    assert!(!e.tool_busy(), "no tool took a bad position");
    assert_eq!(e.doc().objects.len(), 1);
}

#[test]
fn copy_array_has_a_total_cap() {
    let mut e = Engine::new();
    for i in 0..30 {
        e.execute(
            "shape.rectangle",
            &json!({"x": i * 100, "y": 0, "width": 50, "height": 50}),
        )
        .unwrap();
    }
    e.execute("edit.select_all", &json!({})).unwrap();
    e.execute("object.group", &json!({})).unwrap();
    // 30 objects × 99 × 99 = 294,030 > 200,000.
    let r = e.execute("edit.copy_array", &json!({"nx": 99, "ny": 99, "dx": 2000, "dy": 2000}));
    assert!(r.is_err(), "{r:?}");
    assert_eq!(e.doc().objects.len(), 1, "nothing was added");
    let r = e.execute("edit.copy_array", &json!({"nx": 3, "ny": 2, "dx": 2000, "dy": 2000}));
    assert!(r.is_ok(), "{r:?}");
}
