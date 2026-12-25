#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! RV22 (review 2026-12-23): the indicator takes xfig's ranges, the same
//! the panel's pop-ups offer.

use rustfig_engine::Engine;
use serde_json::json;

#[test]
fn the_indicator_takes_xfigs_ranges() {
    let mut e = Engine::new();
    e.execute(
        "indicator.set",
        &json!({"thickness": 900, "font_size": 900.0, "box_radius": 5000, "text_step": 500.0}),
    )
    .unwrap();
    let i = &e.indicator;
    assert_eq!((i.thickness.rounded(), i.box_radius), (500, 1000));
    assert_eq!((i.font_size, i.text_step), (500.0, 500.0));
}
