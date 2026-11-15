//! R10: one-feature figures against xfig. Each group in `tests/features` (written by
//! `cargo xtask features`) is drawn as RustFig's canvas draws it, at xfig's zoom for the captures,
//! and every case's cell is compared with the cell the real xfig 3.2.9a drew
//! (`tests/features/xfig/<group>/<case>.png`, made by `cargo xtask features capture`).
//!
//! Cells are compared at the same scale, aligned within a pixel or two: a cell is the same when no
//! more than `compare::SOLID` pixels differ in solid patches (edges a pixel apart pass, a missing
//! or wrong part does not). C fig2dev's drawing of the cell (`tests/features/c`) is the second
//! opinion: where RustFig differs from xfig and xfig and C agree, RustFig is wrong; where xfig and
//! C disagree, the cell needs a judgement. Either way a differing cell fails unless
//! `tests/features/accept.txt` names it with the reason (`group/case reason`); an entry whose
//! cell no longer differs fails too, so the list stays true. The report with xfig, C and RustFig
//! side by side for every differing cell is `target/features/index.html`.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod support;

use rustfig_engine::Engine;
use rustfig_geom::Affine;
use rustfig_render::raster::RasterOptions;
use rustfig_render::SceneOptions;
use serde_json::json;
use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use support::compare;

/// xfig's zoom for the captures (`xtask/src/features.rs`).
const ZOOM: f64 = 3.0;

/// Groups compared with C fig2dev's drawing instead of xfig's screen. xfig draws fill patterns
/// on screen as bitmap tiles of a fixed pixel size, which differ from its own printed patterns
/// (fig2dev's); RustFig's canvas shows them as they print, as it does line widths. Where a
/// pattern starts is arbitrary (C anchors it on its page, the canvas on the screen), so these
/// cells are compared at the best shift within one tile ([`PATTERN_SHIFT`] pixels).
const AS_PRINTED: &[&str] = &["fills-patterns"];
/// Groups whose glyphs depend on the fonts at hand (xfig's X server fonts, RustFig's own or the
/// built-in ones in CI): compared blurred by [`TEXT_BLUR`] pixels, so the place, size, angle and
/// justification of the text count, not the shapes of its glyphs.
const GLYPHS: &[&str] = &["text", "latex-text"];
const TEXT_BLUR: f32 = 6.0;

/// Half the largest pattern tile at the captures' zoom, in pixels (tiles are up to 48 pt wide:
/// 160 pixels at 240 per inch).
const PATTERN_SHIFT: u32 = 80;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// The cells of a group: case, x0, y0, x1, y1 (Fig units).
fn cells(path: &Path) -> Vec<(String, [i32; 4])> {
    std::fs::read_to_string(path)
        .unwrap()
        .lines()
        .filter(|l| !l.starts_with('#') && !l.trim().is_empty())
        .map(|l| {
            let f: Vec<&str> = l.split_whitespace().collect();
            let n: Vec<i32> = f[1..5].iter().map(|v| v.parse().unwrap()).collect();
            (f[0].to_string(), [n[0], n[1], n[2], n[3]])
        })
        .collect()
}

/// The group drawn as the canvas draws it (screen patterns, hairlines at least a pixel), over
/// white, at `ZOOM` × 80 px per inch.
fn draw(fig: &Path, size: (i32, i32)) -> image::RgbImage {
    let mut e = Engine::new();
    // By path: pictures are named relative to the figure.
    e.execute("file.open", &json!({"path": fig.to_str().unwrap()})).unwrap();
    let scene = rustfig_render::build_scene(
        e.doc(),
        &SceneOptions {
            screen: true,
            ..SceneOptions::default()
        },
    );
    let s = ZOOM * 80.0 / 1200.0;
    let (w, h) = (
        (f64::from(size.0) * s).ceil() as u32,
        (f64::from(size.1) * s).ceil() as u32,
    );
    let opts = RasterOptions {
        transform: Affine::scale(s, s),
        min_line_px: 1.0,
        adjust_px: 0.0,
        pattern: rustfig_render::pattern::PatternFrame::screen(),
    };
    let pm = rustfig_render::rasterize_banded(&scene, w, h, &opts).unwrap();
    let px = pm.data();
    image::RgbImage::from_fn(w, h, |x, y| {
        let i = ((y * w + x) * 4) as usize;
        // Premultiplied RGBA over white.
        let a = 255 - u32::from(px[i + 3]);
        image::Rgb([0, 1, 2].map(|k| (u32::from(px[i + k]) + a).min(255) as u8))
    })
}

/// The group as File > Export writes a PNG (fig2dev's `-L png` at magnification [`ZOOM`], no
/// border) and the Fig point of its top-left pixel (the drawing's bounds as fig2dev computes them).
fn export(fig: &Path) -> (image::RgbImage, (f64, f64)) {
    let args = ["-L", "png", "-m", "3", "-b", "0", fig.to_str().unwrap()];
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let status = fig2dev::cli::run(
        args.iter().map(|a| a.to_string()).collect(),
        &mut std::io::empty(),
        &mut out,
        &mut err,
    );
    assert_eq!(status, 0, "{}: {}", fig.display(), String::from_utf8_lossy(&err));
    let mut e = Engine::new();
    e.execute("file.open", &json!({"path": fig.to_str().unwrap()})).unwrap();
    let b = rustfig_format::bridge::document_bounds(e.doc());
    (image::load_from_memory(&out).unwrap().to_rgb8(), (b.min.x, b.min.y))
}

/// The pixels differing in solid patches, the worst of the three color channels (a red and a
/// green of one gray must not pass), with `b` shifted by up to `shift` pixels to where its gray
/// matches best.
fn solid(a: &image::RgbImage, b: &image::RgbImage, shift: u32, reach: u32) -> usize {
    let channel = |img: &image::RgbImage, k: Option<usize>| {
        image::GrayImage::from_fn(img.width(), img.height(), |x, y| {
            let p = img.get_pixel(x, y).0;
            image::Luma([match k {
                Some(k) => p[k],
                None => ((u32::from(p[0]) * 299 + u32::from(p[1]) * 587 + u32::from(p[2]) * 114) / 1000) as u8,
            }])
        })
    };
    let at = compare::best_shift(&channel(a, None), &channel(b, None), shift);
    (0..3)
        .map(|k| compare::solid_at(&channel(a, Some(k)), &channel(b, Some(k)), at, shift, reach))
        .max()
        .unwrap_or(0)
}

fn accepted(root: &Path) -> BTreeMap<String, String> {
    let text = std::fs::read_to_string(root.join("tests/features/accept.txt")).unwrap_or_default();
    text.lines()
        .filter(|l| !l.starts_with('#') && !l.trim().is_empty())
        .filter_map(|l| l.split_once(char::is_whitespace))
        .map(|(k, v)| (k.to_string(), v.trim().to_string()))
        .collect()
}

#[test]
fn feature_figures_match_xfig() {
    let root = root();
    let dir = root.join("tests/features");
    let accept = accepted(&root);
    let out = std::env::var_os("CARGO_TARGET_DIR")
        .map_or_else(|| root.join("target"), PathBuf::from)
        .join("features");
    let _ = std::fs::remove_dir_all(&out);
    std::fs::create_dir_all(&out).unwrap();
    let mut groups: Vec<PathBuf> = std::fs::read_dir(&dir)
        .unwrap()
        .filter_map(|e| Some(e.ok()?.path()))
        .filter(|p| p.extension().is_some_and(|e| e == "cells"))
        .collect();
    groups.sort();
    assert!(!groups.is_empty(), "no feature groups in {}", dir.display());
    let s = ZOOM * 80.0 / 1200.0;
    let mut failing = Vec::new();
    let mut seen = Vec::new();
    let mut report = String::from(
        "<!doctype html><meta charset=utf-8><title>Feature figures</title><style>body{font:14px system-ui}\
         td{border:1px solid #ccc;padding:4px;vertical-align:top}</style>\
         <h1>Feature figures: RustFig against xfig (and C fig2dev)</h1><p>RustFig wrong: differs from xfig where xfig and C agree. \
         Judge: xfig and C disagree.</p><table><tr><th>case</th><th>verdict</th><th>RustFig/xfig</th><th>C/xfig</th>\
         <th>xfig</th><th>C fig2dev</th><th>RustFig</th><th>accepted</th></tr>",
    );
    let (mut total, mut same) = (0, 0);
    for cells_path in &groups {
        let group = cells_path.file_stem().unwrap().to_string_lossy().into_owned();
        // With only the built-in fonts (CI) text has other widths: the text group needs the
        // fonts xfig's are compared with (font widths are an environment limit, not parity).
        if GLYPHS.contains(&group.as_str()) && std::env::var_os("FIG2DEV_BUILTIN_FONTS").is_some_and(|v| !v.is_empty())
        {
            eprintln!("feature figures: {group} skipped (FIG2DEV_BUILTIN_FONTS: glyph widths differ)");
            for k in accept
                .keys()
                .filter(|k| k.starts_with(&format!("{group}/")) || k.starts_with(&format!("export:{group}/")))
            {
                seen.push(k.clone());
            }
            continue;
        }
        let cells = cells(cells_path);
        let size = cells.iter().fold((0, 0), |a, (_, c)| (a.0.max(c[2]), a.1.max(c[3])));
        let img = draw(&cells_path.with_extension("fig"), (size.0 + 600, size.1 + 600));
        let (exported, origin) = export(&cells_path.with_extension("fig"));
        for (case, [x0, y0, x1, y1]) in cells {
            let key = format!("{group}/{case}");
            let load = |side: &str| {
                let p = dir.join(side).join(&group).join(format!("{case}.png"));
                let b = std::fs::read(&p)
                    .unwrap_or_else(|e| panic!("{}: {e} (run cargo xtask features capture)", p.display()));
                image::load_from_memory(&b).unwrap().to_rgb8()
            };
            let (xfig, c) = (load("xfig"), load("c"));
            let printed = AS_PRINTED.contains(&group.as_str());
            // The reference: xfig's screen, or C fig2dev's print for `AS_PRINTED` groups.
            let (xfig, c) = if printed { (c, xfig) } else { (xfig, c) };
            let glyphs = GLYPHS.contains(&group.as_str());
            let soften = |img: image::RgbImage| {
                if glyphs {
                    image::imageops::blur(&img, TEXT_BLUR)
                } else {
                    img
                }
            };
            let (xfig, c) = (soften(xfig), soften(c));
            let px = |v: i32| (f64::from(v) * s).round() as u32;
            let rust =
                soften(image::imageops::crop_imm(&img, px(x0), px(y0), px(x1) - px(x0), px(y1) - px(y0)).to_image());
            let (shift, reach) = (if printed { PATTERN_SHIFT } else { 2 }, compare::REACH);
            // The exported PNG, cut the same way: it must look as the canvas reference too.
            let ex = |v: i32, o: f64| ((f64::from(v) - o) * s).round().max(0.0) as u32;
            let (ex0, ey0) = (ex(x0, origin.0), ex(y0, origin.1));
            let (ew, eh) = (
                (ex(x1, origin.0).min(exported.width())).saturating_sub(ex0),
                (ex(y1, origin.1).min(exported.height())).saturating_sub(ey0),
            );
            let png = soften(image::imageops::crop_imm(&exported, ex0, ey0, ew, eh).to_image());
            let export_key = format!("export:{key}");
            // An export is a print: it matches C fig2dev's print (xfig's screen draws text 80/72
            // larger and shows tints of black that C prints black), or, where C's print differs
            // from xfig (depth ties, some arrowheads), RustFig's canvas, which matches xfig.
            let print_ref = if printed { &xfig } else { &c };
            let rp = solid(print_ref, &png, shift.max(4), reach).min(solid(&rust, &png, shift.max(4), reach));
            let why_export = accept.get(&export_key);
            if why_export.is_some() {
                seen.push(export_key.clone());
            }
            if rp > compare::SOLID && why_export.is_none() {
                failing.push(format!(
                    "{export_key}: the exported PNG differs ({rp} pixels from C's print and the canvas)"
                ));
                std::fs::write(
                    out.join(format!("{}-png.png", key.replace('/', "-"))),
                    compare::png(&png).unwrap(),
                )
                .unwrap();
            } else if rp <= compare::SOLID && why_export.is_some() {
                failing.push(format!("{export_key}: accepted in accept.txt but now the same"));
            }
            let rx = solid(&xfig, &rust, shift, reach);
            total += 1;
            let why = accept.get(&key);
            if why.is_some() {
                seen.push(key.clone());
            }
            if rx <= compare::SOLID {
                same += 1;
                if why.is_some() {
                    failing.push(format!("{key}: accepted in accept.txt but now the same as xfig"));
                }
                continue;
            }
            let xc = solid(&xfig, &c, shift.max(4), reach);
            let verdict = if xc <= compare::SOLID { "RustFig wrong" } else { "judge" };
            if why.is_none() {
                failing.push(format!(
                    "{key}: {verdict} ({rx} pixels differ from xfig; C differs by {xc})"
                ));
            }
            let name = key.replace('/', "-");
            for (img, side) in [(&xfig, "x"), (&c, "c"), (&rust, "r")] {
                std::fs::write(out.join(format!("{name}-{side}.png")), compare::png(img).unwrap()).unwrap();
            }
            let _ = write!(
                report,
                "<tr><td>{key}</td><td>{verdict}</td><td>{rx}</td><td>{xc}</td><td><img src={name}-x.png></td>\
                 <td><img src={name}-c.png></td><td><img src={name}-r.png></td><td>{}</td></tr>",
                why.map_or("<b>no</b>", String::as_str)
            );
        }
    }
    for k in accept.keys().filter(|k| !seen.contains(k)) {
        failing.push(format!("{k}: in accept.txt but no such case"));
    }
    report.push_str("</table>");
    std::fs::write(out.join("index.html"), report).unwrap();
    eprintln!(
        "feature figures: {same} of {total} cells as xfig; report {}",
        out.join("index.html").display()
    );
    assert!(failing.is_empty(), "{} cells:\n{}", failing.len(), failing.join("\n"));
}
