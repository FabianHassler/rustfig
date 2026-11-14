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
/// white, in gray, at `ZOOM` × 80 px per inch.
fn draw(fig: &Path, size: (i32, i32)) -> image::GrayImage {
    let mut e = Engine::new();
    let data = std::fs::read_to_string(fig).unwrap();
    e.execute("file.open_data", &json!({"data": data})).unwrap();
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
        pattern_k: 1,
        pattern: rustfig_render::pattern::PatternFrame::screen(),
    };
    let pm = rustfig_render::rasterize_banded(&scene, w, h, &opts).unwrap();
    let px = pm.data();
    image::GrayImage::from_fn(w, h, |x, y| {
        let i = ((y * w + x) * 4) as usize;
        // Premultiplied RGBA over white.
        let [r, g, b, a] = [px[i], px[i + 1], px[i + 2], px[i + 3]].map(u32::from);
        let gray = (r * 299 + g * 587 + b * 114) / 1000 + (255 - a);
        image::Luma([gray.min(255) as u8])
    })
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
        let cells = cells(cells_path);
        let size = cells.iter().fold((0, 0), |a, (_, c)| (a.0.max(c[2]), a.1.max(c[3])));
        let img = draw(&cells_path.with_extension("fig"), (size.0 + 600, size.1 + 600));
        for (case, [x0, y0, x1, y1]) in cells {
            let key = format!("{group}/{case}");
            let load = |side: &str| {
                let p = dir.join(side).join(&group).join(format!("{case}.png"));
                let b = std::fs::read(&p)
                    .unwrap_or_else(|e| panic!("{}: {e} (run cargo xtask features capture)", p.display()));
                compare::gray(&b).unwrap()
            };
            let (xfig, c) = (load("xfig"), load("c"));
            let px = |v: i32| (f64::from(v) * s).round() as u32;
            let rust = image::imageops::crop_imm(&img, px(x0), px(y0), px(x1) - px(x0), px(y1) - px(y0)).to_image();
            let rx = compare::solid_aligned(&xfig, &rust, 2);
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
            let xc = compare::solid_aligned(&xfig, &c, 4);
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
