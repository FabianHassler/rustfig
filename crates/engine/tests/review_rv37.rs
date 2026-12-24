#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! RV37 (review 2026-12-23): `object.cut_all` on many objects.

use rustfig_engine::Engine;
use serde_json::json;

/// 6000 short lines in a row, each crossing only its neighbors: the cut
/// finishes quickly (each object was cut against all the others) and cuts
/// what crosses.
#[test]
fn cut_all_on_a_large_drawing_is_quick() {
    let mut e = Engine::new();
    let mut ids = Vec::new();
    for i in 0..6000 {
        let x = f64::from(i) * 300.0;
        let r = e
            .execute("shape.polyline", &json!({"points": [[x, 0], [x + 400.0, 300]]}))
            .unwrap();
        ids.push(r["id"].clone());
    }
    // one vertical line through the first two
    let r = e
        .execute("shape.polyline", &json!({"points": [[350, -100], [350, 400]]}))
        .unwrap();
    ids.push(r["id"].clone());
    let t = std::time::Instant::now();
    let r = e.execute("object.cut_all", &json!({"ids": ids})).unwrap();
    let took = t.elapsed();
    assert!(took.as_secs_f64() < 10.0, "took {took:?}");
    assert!(e.doc().objects.len() > 6001, "nothing was cut: {r}");
}
