#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! F11: the figure's bounding box. Standard fits the objects, as xfig
//! exports (issue #2); a box of the figure's own (the page among them) is
//! saved as a `# RustFigBoundingBox` comment, edited by commands or by
//! dragging in Bounding box mode, and every export covers it.

use rustfig_engine::Engine;
use serde_json::json;
use std::path::PathBuf;

fn temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("rustfig-f11-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// A 1 by 0.5 inch rectangle at (1200, 1200).
fn engine() -> Engine {
    let mut e = Engine::new();
    e.execute(
        "shape.rectangle",
        &json!({"x": 1200, "y": 1200, "width": 1200, "height": 600}),
    )
    .unwrap();
    e
}

fn eps(e: &mut Engine, dir: &std::path::Path, name: &str) -> String {
    let path = dir.join(name);
    e.execute("file.export", &json!({"path": path.to_str().unwrap(), "format": "eps"}))
        .unwrap();
    std::fs::read_to_string(path).unwrap()
}

fn bbox_line(eps: &str) -> &str {
    eps.lines().find(|l| l.starts_with("%%BoundingBox:")).unwrap()
}

/// The figure of issue #2: metric, A4 landscape, 136 % magnification.
const ISSUE_2: &str = "#FIG 3.2  Produced by RustFig
#encoding: UTF-8
Landscape
Center
Metric
A4
136.00
Single
-2
# encoding: UTF-8
1200 2
2 2 0 1 0 7 52 -1 18 0.000 0 0 -1 0 0 5
\t450 5580 2700 5580 2700 6120 450 6120 450 5580
2 2 0 1 0 7 50 -1 -1 0.000 0 0 -1 0 0 5
\t7110 3510 8190 3510 8190 4950 7110 4950 7110 3510
4 0 0 50 -1 18 10 0.0000 4 122 797 90 180 Some text\\001
";

/// The `/MediaBox` of a one-page PDF.
fn media_box(pdf: &[u8]) -> String {
    let text = String::from_utf8_lossy(pdf);
    let at = text.find("/MediaBox [").unwrap() + "/MediaBox [".len();
    text[at..].split(']').next().unwrap().trim().to_string()
}

#[test]
fn standard_box_fits_the_objects_as_in_xfig() {
    let dir = temp_dir("standard");
    let mut e = engine();
    assert!(e.doc().bounding_box.is_none());
    // The rectangle with half its line width around it, not the page.
    let out = eps(&mut e, &dir, "standard.eps");
    assert_eq!(bbox_line(&out), "%%BoundingBox: 0 0 74 38");
    let info = e.execute("doc.info", &json!({})).unwrap();
    assert_eq!(info["bounding_box"]["standard"], true);
    assert!(info["bounding_box"]["x2"].as_i64().unwrap() < 2420, "{info}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn issue_2_pdf_is_the_size_xfig_exports() {
    // C fig2dev -L pdf makes this figure 697 by 522 points (xfig's own
    // export 697 by 527: it measures the text on screen); the page (A4
    // landscape at 136 %) would be 1146 by 810. The text's width and height
    // follow the fonts at hand (the built-in ones give 525), hence the
    // tolerance.
    let dir = temp_dir("issue2");
    let fig = dir.join("issue2.fig");
    std::fs::write(&fig, ISSUE_2).unwrap();
    let mut e = Engine::new();
    e.execute("file.open", &json!({"path": fig.to_str().unwrap()})).unwrap();
    let pdf = dir.join("issue2.pdf");
    e.execute("file.export", &json!({"path": pdf.to_str().unwrap()}))
        .unwrap();
    let mb = media_box(&std::fs::read(&pdf).unwrap());
    let size: Vec<f64> = mb.split_whitespace().map(|v| v.parse().unwrap()).collect();
    assert_eq!(size.len(), 4, "{mb}");
    let (w, h) = (size[2] - size[0], size[3] - size[1]);
    assert!((w - 697.0).abs() <= 2.0 && (h - 522.0).abs() <= 4.0, "{mb}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn page_box_is_the_paper() {
    let dir = temp_dir("page");
    let mut e = engine();
    let r = e.execute("doc.bounding_box_page", &json!({})).unwrap();
    assert_eq!(
        r,
        json!({"standard": false, "x1": 0, "y1": 0, "x2": 13200, "y2": 10200})
    );
    // Letter, landscape: 11 by 8.5 inches.
    assert_eq!(bbox_line(&eps(&mut e, &dir, "page.eps")), "%%BoundingBox: 0 0 792 612");
    // The box stays when the orientation changes; Page again takes the new one.
    e.execute("doc.toggle_orientation", &json!({})).unwrap();
    e.execute("doc.bounding_box_page", &json!({})).unwrap();
    assert_eq!(
        bbox_line(&eps(&mut e, &dir, "portrait.eps")),
        "%%BoundingBox: 0 0 612 792"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn own_box_sizes_and_clips_every_export() {
    let dir = temp_dir("own");
    let mut e = engine();
    // A 2 by 1 inch box over the left part of the rectangle and beyond.
    let r = e
        .execute(
            "doc.set_bounding_box",
            &json!({"x1": 0, "y1": 1200, "x2": 2400, "y2": 0}),
        )
        .unwrap();
    assert_eq!(r, json!({"standard": false, "x1": 0, "y1": 0, "x2": 2400, "y2": 1200}));
    let out = eps(&mut e, &dir, "own.eps");
    assert_eq!(bbox_line(&out), "%%BoundingBox: 0 0 144 72");
    assert!(out.contains("rectclip"), "objects past the box are cut off");
    // SVG: the page is the box.
    let svg = dir.join("own.svg");
    e.execute("file.export", &json!({"path": svg.to_str().unwrap(), "format": "svg"}))
        .unwrap();
    let svg = std::fs::read_to_string(svg).unwrap();
    assert!(svg.contains("viewBox=\"0 0 2400 1200\""), "{svg}");
    // Undo goes back to the standard box.
    e.execute("edit.undo", &json!({})).unwrap();
    assert!(e.doc().bounding_box.is_none());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn bad_boxes_are_refused() {
    let mut e = engine();
    for p in [
        json!({"x1": 0, "y1": 0, "x2": 0, "y2": 100}),
        json!({"x1": 0, "y1": 0, "x2": 100}),
        json!({"x1": 0, "y1": 0, "x2": 1e300, "y2": 100}),
        json!({"x1": "a", "y1": 0, "x2": 10, "y2": 100}),
    ] {
        assert!(e.execute("doc.set_bounding_box", &p).is_err(), "{p}");
    }
    assert!(e.doc().bounding_box.is_none());
    assert!(Engine::new().execute("doc.bounding_box_content", &json!({})).is_err());
}

#[test]
fn content_then_standard() {
    let mut e = engine();
    let r = e.execute("doc.bounding_box_content", &json!({})).unwrap();
    assert_eq!(r["standard"], false);
    let b = e.doc().bounding_box.unwrap();
    // fig2dev's bounds of the rectangle: half the line width around it.
    assert!(b.x1 <= 1200 && b.x1 > 1180 && b.x2 >= 2400 && b.x2 < 2420, "{b:?}");
    assert!(b.y1 <= 1200 && b.y1 > 1180 && b.y2 >= 1800 && b.y2 < 1820, "{b:?}");
    // The box stays when the drawing grows.
    e.execute(
        "shape.rectangle",
        &json!({"x": 6000, "y": 6000, "width": 100, "height": 100}),
    )
    .unwrap();
    assert_eq!(e.doc().bounding_box, Some(b));
    e.execute("doc.bounding_box_standard", &json!({})).unwrap();
    assert!(e.doc().bounding_box.is_none());
}

#[test]
fn saved_as_the_first_comment_and_read_back() {
    let dir = temp_dir("save");
    let fig = dir.join("box.fig");
    let mut e = engine();
    e.execute("file.save", &json!({"path": fig.to_str().unwrap()})).unwrap();
    let text = std::fs::read_to_string(&fig).unwrap();
    assert!(!text.contains("RustFigBoundingBox"), "standard writes nothing: {text}");

    e.execute(
        "doc.set_bounding_box",
        &json!({"x1": -100, "y1": 50, "x2": 3000, "y2": 2000}),
    )
    .unwrap();
    e.execute("file.save", &json!({"path": fig.to_str().unwrap()})).unwrap();
    let text = std::fs::read_to_string(&fig).unwrap();
    let first_comment = text.lines().find(|l| l.starts_with("# ")).unwrap();
    assert_eq!(first_comment, "# RustFigBoundingBox -100 50 3000 2000");

    let mut f = Engine::new();
    f.execute("file.open", &json!({"path": fig.to_str().unwrap()})).unwrap();
    let b = f.doc().bounding_box.unwrap();
    assert_eq!((b.x1, b.y1, b.x2, b.y2), (-100, 50, 3000, 2000));
    assert!(f.doc().comments.iter().all(|c| !c.contains("RustFigBoundingBox")));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn dragging_the_frame_is_one_undo_step() {
    let mut e = engine();
    e.execute("tool.bounding_box", &json!({})).unwrap();
    // The standard box is the drawing's bounds; its bottom-right corner
    // dragged right and down. Point positioning snaps to 1/16 inch (75
    // Fig units).
    let from = e.shown_bounding_box();
    let ev = |e: &mut Engine, t: &str, x: f64, y: f64| {
        e.execute("tool.event", &json!({"type": t, "x": x, "y": y})).unwrap();
    };
    ev(&mut e, "press", f64::from(from.x2), f64::from(from.y2));
    ev(&mut e, "move", 6000.0, 4050.0);
    let shown = e.shown_bounding_box();
    assert!((shown.x2 - 6000).abs() < 75, "the frame follows the pointer: {shown:?}");
    assert!(e.doc().bounding_box.is_none(), "nothing committed during the drag");
    ev(&mut e, "release", 6000.0, 4050.0);
    let b = e.doc().bounding_box.unwrap();
    assert_eq!(b, shown);
    assert_eq!((b.x1, b.y1), (from.x1, from.y1), "only the corner moved");
    // Inside the box: the whole box moves.
    ev(&mut e, "press", 3000.0, 2100.0);
    ev(&mut e, "release", 3600.0, 2700.0);
    let m = e.doc().bounding_box.unwrap();
    assert_eq!(
        (m.x1, m.y1, m.x2, m.y2),
        (b.x1 + 600, b.y1 + 600, b.x2 + 600, b.y2 + 600)
    );
    e.execute("edit.undo", &json!({})).unwrap();
    assert_eq!(e.doc().bounding_box.unwrap().x1, from.x1);
    e.execute("edit.undo", &json!({})).unwrap();
    assert!(e.doc().bounding_box.is_none());
}

#[test]
fn copy_as_picture_and_multiple_pages_keep_the_objects_bounds() {
    let mut e = engine();
    e.execute("doc.set_bounding_box", &json!({"x1": 0, "y1": 0, "x2": 100, "y2": 100}))
        .unwrap();
    let doc = e.doc().clone();
    assert!(doc.export_bounds().is_some());
    let mut standard = doc.clone();
    standard.bounding_box = None;
    assert_eq!(standard.export_bounds(), None);
    standard.settings.multiple_pages = true;
    assert_eq!(standard.export_bounds(), None);
}

#[test]
fn margin_widens_the_svg_page() {
    // SVG has no fig2dev -b: the margin widens the page box instead.
    let dir = temp_dir("margin");
    let mut e = engine();
    e.execute(
        "doc.set_bounding_box",
        &json!({"x1": 1200, "y1": 1200, "x2": 2400, "y2": 1800}),
    )
    .unwrap();
    let svg = dir.join("m.svg");
    e.execute(
        "file.export",
        &json!({"path": svg.to_str().unwrap(), "format": "svg", "margin": 120}),
    )
    .unwrap();
    let svg = std::fs::read_to_string(svg).unwrap();
    assert!(svg.contains("viewBox=\"1080 1080 1440 840\""), "{svg}");
    // EPS keeps fig2dev's -b: 120 units are 7.2 points on every side.
    let path = dir.join("m.eps");
    e.execute(
        "file.export",
        &json!({"path": path.to_str().unwrap(), "format": "eps", "margin": 120}),
    )
    .unwrap();
    let out = std::fs::read_to_string(path).unwrap();
    assert!(
        bbox_line(&out).starts_with("%%BoundingBox: 0 0 8"),
        "{}",
        bbox_line(&out)
    );
    let _ = std::fs::remove_dir_all(&dir);
}
