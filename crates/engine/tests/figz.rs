//! V5: the packed figure, `.figz`: Save packs the linked pictures, Open
//! shows them without the files, Save As a plain `.fig` writes them next to
//! it, a large plain figure suggests packing, the browser's save and open,
//! hostile archives.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use rustfig_engine::{base64, base64_decode, Engine};
use rustfig_model::{Document, ObjectKind, Picture};
use serde_json::json;
use std::path::{Path, PathBuf};

fn png(w: u32, h: u32) -> Vec<u8> {
    let img = image::RgbaImage::from_pixel(w, h, image::Rgba([200, 30, 30, 255]));
    let mut out = std::io::Cursor::new(Vec::new());
    img.write_to(&mut out, image::ImageFormat::Png).unwrap();
    out.into_inner()
}

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("rustfig-v5-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn pictures(doc: &Document) -> Vec<Picture> {
    fn walk(o: &rustfig_model::Object, out: &mut Vec<Picture>) {
        match &o.kind {
            ObjectKind::Polyline(p) => out.extend(p.picture.clone()),
            ObjectKind::Compound(c) => c.objects.iter().for_each(|m| walk(m, out)),
            _ => {}
        }
    }
    let mut out = Vec::new();
    doc.objects.iter().for_each(|o| walk(o, &mut out));
    out
}

fn s(p: &Path) -> String {
    p.to_string_lossy().into_owned()
}

/// A figure in `dir` with two linked pictures: `a.png` beside it and
/// `../b.png` above it.
fn figure_with_pictures(dir: &Path) -> Engine {
    std::fs::write(dir.join("a.png"), png(4, 3)).unwrap();
    std::fs::create_dir_all(dir.join("sub")).unwrap();
    std::fs::write(dir.join("b.png"), png(2, 2)).unwrap();
    let fig = "#FIG 3.2\nLandscape\nCenter\nInches\nLetter\n100.00\nSingle\n-2\n1200 2\n\
        2 5 0 1 0 -1 50 -1 -1 0.000 0 0 -1 0 0 5\n\t0 a.png\n\t 0 0 600 0 600 600 0 600 0 0\n\
        2 5 0 1 0 -1 50 -1 -1 0.000 0 0 -1 0 0 5\n\t0 ../b.png\n\t 900 0 1500 0 1500 600 900 600 900 0\n";
    std::fs::write(dir.join("sub/fig.fig"), fig).unwrap();
    let mut e = Engine::new();
    e.execute("file.open", &json!({"path": s(&dir.join("sub/fig.fig"))}))
        .unwrap();
    // `a.png` is not beside the figure in sub/: one picture missing.
    e
}

#[test]
fn save_packs_the_pictures_and_open_shows_them_without_the_files() {
    let dir = scratch("pack");
    let mut e = figure_with_pictures(&dir);
    let packed = dir.join("sub/fig.figz");
    let r = e.execute("file.save", &json!({"path": s(&packed)})).unwrap();
    // a.png is missing (it lies one folder up): it stays linked, with a note.
    assert_eq!(r["warnings"].as_array().unwrap().len(), 1, "{r}");
    let names: Vec<String> = pictures(e.doc()).into_iter().map(|p| p.file).collect();
    assert_eq!(names, ["a.png", "pictures/b.png"]);
    assert_eq!(e.doc().packed_pictures.len(), 1);
    let bytes = std::fs::read(&packed).unwrap();
    assert!(bytes.starts_with(b"PK"));
    // Moved elsewhere, without the picture files: b.png still shows.
    let elsewhere = scratch("pack-moved");
    std::fs::write(elsewhere.join("m.figz"), &bytes).unwrap();
    let mut f = Engine::new();
    f.execute("file.open", &json!({"path": s(&elsewhere.join("m.figz"))}))
        .unwrap();
    let pics = pictures(f.doc());
    assert_eq!(pics.len(), 2);
    assert!(pics[1].image.is_some(), "the packed picture shows");
    assert_eq!(pics[1].image.as_ref().unwrap().width, 2);
    // Saving it again packs the same bytes.
    f.execute("file.save", &json!({})).unwrap();
    assert_eq!(std::fs::read(elsewhere.join("m.figz")).unwrap(), bytes);
}

#[test]
fn save_as_plain_writes_the_pictures_next_to_the_figure() {
    let dir = scratch("unpack");
    let mut e = figure_with_pictures(&dir);
    e.execute("file.save", &json!({"path": s(&dir.join("sub/fig.figz"))}))
        .unwrap();
    let out = scratch("unpack-out");
    // A different file already has the name: the picture takes another.
    std::fs::create_dir_all(out.join("pictures")).unwrap();
    std::fs::write(out.join("pictures/b.png"), b"other").unwrap();
    e.execute("file.save", &json!({"path": s(&out.join("plain.fig"))}))
        .unwrap();
    assert_eq!(std::fs::read(out.join("pictures/b-2.png")).unwrap(), png(2, 2));
    assert_eq!(std::fs::read(out.join("pictures/b.png")).unwrap(), b"other");
    assert!(e.doc().packed_pictures.is_empty());
    let text = std::fs::read_to_string(out.join("plain.fig")).unwrap();
    assert!(text.contains("pictures/b-2.png"), "{text}");
    let mut f = Engine::new();
    f.execute("file.open", &json!({"path": s(&out.join("plain.fig"))}))
        .unwrap();
    assert!(pictures(f.doc())[1].image.is_some());
}

#[test]
fn a_large_plain_figure_suggests_packing() {
    let dir = scratch("suggest");
    let mut e = Engine::new();
    for k in 0..400 {
        e.execute(
            "shape.rectangle",
            &json!({"x": k * 10, "y": 0, "width": 5, "height": 5}),
        )
        .unwrap();
    }
    e.execute("prefs.set", &json!({"resource": "suggest_pack_kb", "value": 1}))
        .unwrap();
    let r = e
        .execute("file.save", &json!({"path": s(&dir.join("big.fig"))}))
        .unwrap();
    assert_eq!(r["suggest_packing"], true);
    assert!(e.status().contains(".figz"), "{}", e.status());
    // Packed, or the setting at 0: no suggestion.
    let r = e
        .execute("file.save", &json!({"path": s(&dir.join("big.figz"))}))
        .unwrap();
    assert!(r.get("suggest_packing").is_none());
    e.execute("prefs.set", &json!({"resource": "suggest_pack_kb", "value": 0}))
        .unwrap();
    let r = e
        .execute("file.save", &json!({"path": s(&dir.join("big.fig"))}))
        .unwrap();
    assert!(r.get("suggest_packing").is_none());
}

#[test]
fn the_browser_saves_and_opens_packed_bytes() {
    let mut e = Engine::new();
    let name = "v5-browser-picture.png";
    e.execute("picture.store", &json!({"name": name, "base64": base64(&png(5, 4))}))
        .unwrap();
    e.execute("shape.picture", &json!({"path": name, "x": 0, "y": 0}))
        .unwrap();
    let r = e.execute("file.save_data", &json!({"format": "figz"})).unwrap();
    let bytes = base64_decode(r["base64"].as_str().unwrap());
    assert!(bytes.starts_with(b"PK"));
    let mut f = Engine::new();
    f.execute("file.open_data", &json!({"base64": base64(&bytes), "name": "x.figz"}))
        .unwrap();
    let pics = pictures(f.doc());
    assert_eq!(pics[0].file, name);
    assert_eq!(pics[0].image.as_ref().unwrap().width, 5);
}

#[test]
fn hostile_packed_files_fail_cleanly() {
    let dir = scratch("hostile");
    for (n, bytes) in [
        ("empty.figz", b"PK\x05\x06".to_vec()),
        ("garbage.figz", b"PK\x03\x04\x00\x00garbage".to_vec()),
        ("text.figz", b"not a zip".to_vec()),
    ] {
        let p = dir.join(n);
        std::fs::write(&p, bytes).unwrap();
        let mut e = Engine::new();
        assert!(e.execute("file.open", &json!({"path": s(&p)})).is_err(), "{n}");
        assert!(e
            .execute(
                "file.open_data",
                &json!({"base64": base64(&std::fs::read(&p).unwrap())})
            )
            .is_err());
    }
}

/// V25/V5: exports of a packed figure contain its pictures, though no
/// picture file is on disk (the drivers take the figure's bytes).
#[test]
fn exports_of_a_packed_figure_contain_its_pictures() {
    let dir = scratch("export");
    let mut e = figure_with_pictures(&dir);
    let packed = dir.join("sub/fig.figz");
    e.execute("file.save", &json!({"path": s(&packed)})).unwrap();
    let bytes = std::fs::read(&packed).unwrap();
    let elsewhere = scratch("export-moved");
    std::fs::write(elsewhere.join("m.figz"), &bytes).unwrap();
    let mut f = Engine::new();
    f.execute("file.open", &json!({"path": s(&elsewhere.join("m.figz"))}))
        .unwrap();
    // SVG embeds the packed picture instead of linking a missing file.
    let r = f.execute("file.export_data", &json!({"format": "svg"})).unwrap();
    let svg = r["data"].as_str().unwrap();
    assert!(svg.contains("data:image/png;base64"), "{svg}");
    assert!(!svg.contains("pictures/b.png"), "{svg}");
    for format in ["pdf", "png", "emf"] {
        let r = f.execute("file.export_data", &json!({"format": format})).unwrap();
        let w = r.get("warnings").map(ToString::to_string).unwrap_or_default();
        assert!(!w.contains("pictures/b.png"), "{format}: {w}");
    }
    // The PNG shows the picture's red where it lies.
    let r = f.execute("file.export_data", &json!({"format": "png"})).unwrap();
    let png_bytes = base64_decode(r["base64"].as_str().unwrap());
    let img = image::load_from_memory(&png_bytes).unwrap().to_rgba8();
    assert!(
        img.pixels().any(|p| p.0[0] > 150 && p.0[1] < 80 && p.0[2] < 80),
        "no red pixel"
    );
}

/// V6: the recovery copy of a packed figure is packed too, so its pictures
/// come back without their files.
#[test]
fn the_recovery_copy_of_a_packed_figure_keeps_its_pictures() {
    let dir = scratch("pack-recover");
    let mut e = figure_with_pictures(&dir);
    let packed = dir.join("sub/fig.figz");
    e.execute("file.save", &json!({"path": s(&packed)})).unwrap();
    let mut f = Engine::new();
    f.execute("file.open", &json!({"path": s(&packed)})).unwrap();
    let rec = dir.join("recovery");
    let r = rustfig_engine::recovery::Recovery::new(rec.clone());
    r.save(f.doc(), None).unwrap();
    let copy = rec.join(format!("{}.recovery", r.id()));
    assert!(std::fs::read(&copy).unwrap().starts_with(b"PK"));
    // Recovered in a fresh engine (the instance is gone: its lock released).
    let id = r.id().to_string();
    drop(r);
    std::fs::remove_dir_all(dir.join("sub")).unwrap();
    let mut g = Engine::new();
    g.recovery_dir = Some(rec);
    g.execute("file.recover", &json!({"id": id})).unwrap();
    let pics = pictures(g.doc());
    assert_eq!(pics.len(), 2);
    assert!(pics[1].image.is_some(), "the packed picture shows");
}
