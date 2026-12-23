#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! RV4: hostile input ends quickly, without a hang or an abort.

use rustfig_engine::Engine;
use serde_json::json;
use std::sync::Arc;
use std::time::Instant;

fn temp(tag: &str) -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!("rustfig-rv4-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

/// Many names against many objects: one pass, not names × objects.
#[test]
fn many_names_are_looked_up_quickly() {
    let mut e = Engine::new();
    let id = e
        .execute("shape.rectangle", &json!({"x": 0, "y": 0, "width": 100, "height": 100}))
        .unwrap()["id"]
        .as_u64()
        .unwrap();
    let proto = (*e.doc().objects[0]).clone();
    let n = 20_000;
    {
        let doc = e.doc_mut();
        doc.objects.clear();
        for k in 0..n {
            let mut o = proto.clone();
            o.id = rustfig_model::ObjectId(id + 1 + k);
            o.comments = vec![format!("{} n{k}", rustfig_engine::NAME_COMMENT)];
            doc.objects.push(Arc::new(o));
        }
        doc.next_id = id + 2 + n;
    }
    let names: Vec<String> = (0..n).map(|k| format!("n{k}")).collect();
    let t = Instant::now();
    let r = e.target_ids(&json!({"names": names})).unwrap();
    assert_eq!(r.len(), n as usize);
    assert!(t.elapsed().as_secs() < 2, "{:?}", t.elapsed());
}

/// A library figure of one endless line: its comments are read from its top only.
#[cfg(not(target_arch = "wasm32"))]
#[test]
fn a_library_figure_of_one_endless_line_is_not_read_whole() {
    let dir = temp("libline");
    let mut big = b"#FIG 3.2\n# ".to_vec();
    big.extend(std::iter::repeat_n(b'x', 64 * 1024 * 1024));
    std::fs::write(dir.join("big.fig"), &big).unwrap();
    let t = Instant::now();
    let c = rustfig_engine::library::object_comments(&dir, "big.fig");
    assert!(c.iter().all(|l| l.len() <= 64 * 1024), "a whole line was read");
    assert!(t.elapsed().as_millis() < 1000, "{:?}", t.elapsed());
    let _ = std::fs::remove_dir_all(&dir);
}

/// A folder link back to an ancestor is not followed (the scan visited
/// 2^depth folders before).
#[cfg(unix)]
#[test]
fn library_links_back_up_are_not_followed() {
    let dir = temp("libloop");
    let lib = dir.join("lib");
    std::fs::create_dir_all(&lib).unwrap();
    std::fs::write(lib.join("a.fig"), "#FIG 3.2\n").unwrap();
    std::os::unix::fs::symlink(&lib, lib.join("again")).unwrap();
    std::os::unix::fs::symlink(&dir, lib.join("up")).unwrap();
    let roots = [rustfig_engine::library::LibRoot {
        path: dir.clone(),
        user: true,
        name: None,
    }];
    let found = rustfig_engine::library::scan(&roots);
    assert_eq!(
        found.len(),
        1,
        "{:?}",
        found.iter().map(|l| &l.name).collect::<Vec<_>>()
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// Scaling again and again stops before the geometry leaves the coordinates a
/// figure holds; the refused step leaves the figure as it was.
#[test]
fn transforms_keep_geometry_finite() {
    let mut e = Engine::new();
    let id = e
        .execute(
            "shape.rectangle",
            &json!({"x": 100, "y": 100, "width": 100, "height": 100}),
        )
        .unwrap()["id"]
        .as_u64()
        .unwrap();
    let mut refused = false;
    for _ in 0..10 {
        let before = e.doc().objects[0].geometry_bbox();
        if e.execute("transform.scale", &json!({"ids": [id], "sx": 1e6})).is_err() {
            assert_eq!(e.doc().objects[0].geometry_bbox(), before);
            refused = true;
            break;
        }
    }
    assert!(refused, "scaled without end");
    let b = e.doc().objects[0].geometry_bbox();
    assert!(b.max.x.is_finite() && b.max.x.abs() < 1e9, "{b:?}");
    // A move far out is refused too.
    assert!(e
        .execute("transform.move", &json!({"ids": [id], "dx": 9.9e8, "dy": 0}))
        .is_err());
}
