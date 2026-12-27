//! B6: fig2dev's bitmap languages from RustFig's renderer, exported as
//! `file.export` exports (Fig text through RustFig's fig2dev, plan B12).
//! Every bitmap format carries the pixels of RustFig's PNG of the same
//! figure, and the PNG matches RustFig's PDF rasterized (when ghostscript is
//! installed): RustFig's own PDF is the reference, not fig2dev's ghostscript
//! output.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod support;

use image::{ImageFormat, RgbImage, RgbaImage};
use rustfig_engine::export::languages::language;
use rustfig_engine::export::options::{parse_options, OptionValue};
use rustfig_engine::model::Document;
use rustfig_engine::Engine;
use serde_json::json;
use std::path::{Path, PathBuf};
use support::{compare, fig2dev};

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures")
}

fn fixture(name: &str) -> Document {
    let fig = std::fs::read(fixtures().join(format!("{name}.fig"))).unwrap();
    rustfig_engine::format::read_fig(&fig).unwrap()
}

const FIXTURES: &[&str] = &["lines", "fills", "arrows", "colors", "text", "metric"];

/// `doc` exported to `lang` by fig2dev with options `items` (letter and
/// argument; "" for a flag), at fig2dev's 80 dpi.
fn render(doc: &Document, lang: &str, items: &[(char, &str)]) -> Vec<u8> {
    let args: Vec<(char, Option<String>)> = items
        .iter()
        .map(|(c, a)| (*c, (!a.is_empty()).then(|| a.to_string())))
        .collect();
    rustfig_engine::export::export(doc, lang, &args, None).unwrap().0
}

fn decode(bytes: &[u8], f: ImageFormat) -> RgbaImage {
    image::load_from_memory_with_format(bytes, f).unwrap().to_rgba8()
}

/// RGBA over white.
fn on_white(img: &RgbaImage) -> RgbImage {
    RgbImage::from_fn(img.width(), img.height(), |x, y| {
        let [r, g, b, a] = img.get_pixel(x, y).0;
        let over = |c: u8| ((u32::from(c) * u32::from(a) + 255 * (255 - u32::from(a)) + 127) / 255) as u8;
        image::Rgb([over(r), over(g), over(b)])
    })
}

/// Mean absolute channel difference, 0–255.
fn mean_diff(a: &RgbImage, b: &RgbImage) -> f64 {
    assert_eq!(a.dimensions(), b.dimensions());
    let sum: u64 = a
        .as_raw()
        .iter()
        .zip(b.as_raw())
        .map(|(x, y)| u64::from(x.abs_diff(*y)))
        .sum();
    sum as f64 / a.as_raw().len() as f64
}

fn colors(img: &RgbImage) -> usize {
    img.pixels()
        .map(|p| p.0)
        .collect::<std::collections::HashSet<_>>()
        .len()
}

#[test]
fn every_bitmap_carries_the_pngs_pixels() {
    for name in FIXTURES {
        let doc = fixture(name);
        for smoothing in [None, Some("1"), Some("4")] {
            let items: Vec<(char, &str)> = smoothing.map(|s| ('S', s)).into_iter().collect();
            let png = on_white(&decode(&render(&doc, "png", &items), ImageFormat::Png));
            let get = |lang: &str| render(&doc, lang, &items);
            let ctx = format!("{name} smoothing {smoothing:?}");
            // Lossless formats: the same pixels.
            let tiff = decode(&get("tiff"), ImageFormat::Tiff);
            assert_eq!(on_white(&tiff), png, "tiff {ctx}");
            // JPEG: lossy.
            let jpeg = on_white(&decode(&get("jpeg"), ImageFormat::Jpeg));
            let d = mean_diff(&jpeg, &png);
            assert!(d < 8.0, "jpeg {ctx}: mean difference {d}");
        }
    }
}

#[test]
fn bitmaps_are_sized_as_genbitmaps_sizes_them() {
    // fig2dev: 80 dpi times the magnification, (int)(size + 0.9) pixels.
    let doc = fixture("lines");
    let size = |items: &[(char, &str)]| decode(&render(&doc, "tiff", items), ImageFormat::Tiff).dimensions();
    let (w, h) = size(&[]);
    // fig2dev's bounds of the figure (1200 units per inch).
    let mut ctx = ::rustfig_export::Ctx::default();
    let fig = rustfig_engine::format::write_fig(&doc);
    let objects = ::rustfig_export::read::readfp_fig(&mut ctx, fig.as_bytes()).unwrap();
    let (llx, lly, urx, ury) = ::rustfig_export::bound::compound_bound(&ctx, &objects, true);
    assert_eq!(w, (f64::from(urx - llx) / 15.0 + 0.9).floor() as u32);
    assert_eq!(h, (f64::from(ury - lly) / 15.0 + 0.9).floor() as u32);
    // -m 2 doubles it; -b 5 adds five pixels on each side.
    let (w2, _) = size(&[('m', "2")]);
    assert!(w2.abs_diff(2 * w) <= 1, "{w2} {w}");
    let (wb, hb) = size(&[('b', "5")]);
    assert_eq!((wb, hb), (w + 10, h + 10));
}

#[test]
fn smoothing_changes_the_edges() {
    let doc = fixture("arrows");
    let img = |s: &str| on_white(&decode(&render(&doc, "tiff", &[('S', s)]), ImageFormat::Tiff));
    let (hard, some, more) = (img("1"), img("2"), img("4"));
    assert_eq!(img("0"), hard, "0 and 1 both mean none");
    // Hard edges keep the figure's few colors; smoothing adds gray levels.
    assert!(colors(&hard) < colors(&some), "{} {}", colors(&hard), colors(&some));
    assert!(colors(&some) < colors(&more), "{} {}", colors(&some), colors(&more));
    assert_ne!(some, more);
    // fig2dev's default (no -S) is hard edges.
    let plain = on_white(&decode(&render(&doc, "tiff", &[]), ImageFormat::Tiff));
    assert_eq!(plain, hard);
}

#[test]
fn background_border_and_grayscale() {
    let doc = fixture("colors");
    let img = |items: &[(char, &str)]| on_white(&decode(&render(&doc, "tiff", items), ImageFormat::Tiff));
    let bg = img(&[('g', "red"), ('b', "4")]);
    assert_eq!(bg.get_pixel(0, 0).0, [255, 0, 0]);
    let plain = img(&[('b', "4")]);
    assert_eq!(plain.get_pixel(0, 0).0, [255, 255, 255], "white without -g");
    let gray = img(&[('N', "")]);
    assert!(gray.pixels().all(|p| p.0[0] == p.0[1] && p.0[1] == p.0[2]));
}

#[test]
fn jpeg_quality_option() {
    let doc = fixture("fills");
    let size = |q: &str| render(&doc, "jpeg", &[('q', q)]).len();
    assert!(size("20") < size("95"));
    // fig2dev clamps the quality; -q has no effect outside JPEG.
    assert_eq!(size("500"), size("100"));
    let png = |items: &[(char, &str)]| render(&doc, "png", items);
    assert_eq!(png(&[('q', "10")]), png(&[]));
    assert!(parse_options(language("svg").unwrap(), &[("S", OptionValue::Text("3"))]).is_err());
}

#[test]
fn bitmaps_flow_through_file_export() {
    let dir = std::env::temp_dir().join(format!("rustfig-export-bitmaps-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut e = Engine::new();
    e.execute(
        "shape.rectangle",
        &json!({"x": 0, "y": 0, "width": 2400, "height": 1200}),
    )
    .unwrap();
    for (name, lang, magic) in [
        ("a.jpg", "jpeg", &[0xff, 0xd8][..]),
        ("a.jpeg", "jpeg", &[0xff, 0xd8][..]),
        ("a.png", "png", &b"\x89PNG"[..]),
        ("a.tif", "tiff", &b"II*\0"[..]),
        ("a.tiff", "tiff", &b"II*\0"[..]),
    ] {
        let path = dir.join(name).to_string_lossy().into_owned();
        let r = e
            .execute(
                "file.export",
                &json!({"path": path, "dpi": 80, "options": {"smoothing": 2, "border": 3}}),
            )
            .unwrap();
        assert_eq!(r["format"], lang);
        let bytes = std::fs::read(&path).unwrap();
        assert!(bytes.starts_with(magic), "{name}");
    }
    // Bitmaps come back as base64; GIF and the other old bitmaps are retired.
    let r = e.execute("file.export_data", &json!({"format": "tiff"})).unwrap();
    assert!(r["base64"].as_str().is_some());
    for retired in ["gif", "pcx", "ppm", "xbm", "xpm", "sld"] {
        assert!(
            e.execute("file.export_data", &json!({"format": retired})).is_err(),
            "{retired}"
        );
    }
    std::fs::remove_dir_all(&dir).unwrap();
}

/// RustFig's PNG against RustFig's PDF rasterized by ghostscript at the
/// same resolution (skipped without ghostscript).
#[test]
fn png_matches_rustfigs_pdf() {
    if fig2dev::ghostscript().is_none() {
        eprintln!("ghostscript not found; skipping");
        return;
    }
    let dpi = 80;
    for name in FIXTURES {
        let doc = fixture(name);
        // At 80 dpi (fig2dev's), on white, smoothed as the export panel does.
        let png = render(&doc, "png", &[('F', ""), ('g', "white"), ('S', "4")]);
        let pdf = render(&doc, "pdf", &[('F', "")]);
        let gs = fig2dev::rasterize(&pdf, true, dpi, true).unwrap();
        let c = compare::compare(&gs, &png).unwrap();
        eprintln!("{name}: mean {:.4} strong {:.4}", c.score.mean, c.score.strong);
        assert!(c.score.mean < 0.04 && c.score.strong < 0.04, "{name}: {:?}", c.score);
    }
}
