#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! xfig 3.2.9a's own test suite (`tests/testsuite.at`, `tests/test1.c` to
//! `test4.c`, by Thomas Loimer), ported to RustFig's engine:
//!
//! - "Test round_coords()" (test2.c): points close to, but not exactly half
//!   way between, two grid points round to the nearer one, for every
//!   positioning step and grid unit (mm, 1/16 inch, 1/10 inch), on the
//!   square and the isometric grid, and near `INT_MIN`/`INT_MAX`.
//! - "Allow coordinates equal to INT_MIN, INT_MAX" (test1.c): xfig rounds
//!   compound bounds outward to the grid (`floor_coords`, `ceil_coords`)
//!   without overflowing. RustFig keeps compound bounds exact, so only the
//!   rounding at the extremes is checked, for both grid types.
//! - "Test point_spacing() returning 0" (test4.c, xfig ticket #144): a user
//!   scale large enough that the step is under one Fig unit leaves points
//!   as they are.
//! - "Get the /MediaBox of pdf files" (test3.c): the page box of
//!   `xfig-cross.pdf` (xfig's `tests/data/cross.pdf`, object streams
//!   compressed, MediaBox `[-0.2 -0.9 72.2 72.8]`). xfig reads it as the
//!   whole points (-1, -1, 73, 73); RustFig keeps the fractions.
//! - "ignore too many comment lines, ticket #47" (testsuite.at): a figure
//!   with 102 comment lines before an object reads and keeps them all
//!   (xfig keeps 100, `MAXCOMMENTS`).
//!
//! "Report version" and `xfig -update` are in `apps/rustfig/tests/xfig_cli.rs`,
//! "Validate desktop file" in `xtask/src/package.rs`. xfig's `interactive`
//! checklist (the file panel's directories) is `file_dirs` in
//! `crates/ui-egui/tests/ui_smoke.rs`.
//!
//! Ported from xfig 3.2.9a `tests/` (xfig license, `LICENSE-xfig`).

use rustfig_engine::geom::Point;
use rustfig_engine::model::Units;
use rustfig_engine::{Engine, Indicator, SnapMode, UnitScale};
use serde_json::json;

const INT_MIN: f64 = i32::MIN as f64;
const INT_MAX: f64 = i32::MAX as f64;

/// The positioning steps xfig loops over (`P_MAGNET` to `P_GRID4`).
const STEPS: [SnapMode; 5] = [
    SnapMode::Fine,
    SnapMode::Small,
    SnapMode::Medium,
    SnapMode::Large,
    SnapMode::Coarse,
];

/// xfig's three grid units (`MM_UNIT`, `FRACT_UNIT`, `TENTH_UNIT`) as
/// drawing units and ruler settings.
fn grid_units() -> [(Units, UnitScale); 3] {
    let decimal = UnitScale {
        decimal_inches: true,
        ..UnitScale::default()
    };
    [
        (Units::Metric, UnitScale::default()),
        (Units::Inches, UnitScale::default()),
        (Units::Inches, decimal),
    ]
}

fn indicator(snap: SnapMode, iso: bool) -> Indicator {
    Indicator {
        snap,
        grid: iso.then_some(SnapMode::Small),
        grid_iso: iso,
        ..Indicator::default()
    }
}

/// test2.c: every point in `pts` rounds to `c`.
fn rounds_to(ind: &Indicator, u: Units, s: &UnitScale, c: (f64, f64), pts: &[(f64, f64)]) -> Vec<String> {
    pts.iter()
        .filter_map(|&(x, y)| {
            let r = ind.snap_point(Point::new(x, y), u, s);
            (r != Point::new(c.0, c.1)).then(|| {
                format!(
                    "{:?} {u:?} decimal={} iso={}: ({x}, {y}) rounded to ({}, {}), not {c:?}",
                    ind.snap, s.decimal_inches, ind.grid_iso, r.x, r.y
                )
            })
        })
        .collect()
}

#[test]
fn xfig_test2_round_coords() {
    let cos30 = 0.75_f64.sqrt();
    let mut errors = Vec::new();
    for snap in STEPS {
        for (u, s) in grid_units() {
            let sq = indicator(snap, false);
            let ys = snap.point_spacing(u, &s);
            assert!(ys >= 45.0, "{snap:?} {u:?}: spacing {ys}");
            // C's integer division.
            let dist = (ys / 2.0).trunc() - 2.0;
            for yc in [
                0.0,
                -8.0 * ys,
                ((INT_MAX / ys).trunc() - 1.0) * ys,
                (-(INT_MAX / ys).trunc() + 1.0) * ys,
            ] {
                errors.extend(rounds_to(
                    &sq,
                    u,
                    &s,
                    (yc, yc),
                    &[(yc - dist, yc - dist), (yc + dist, yc + dist)],
                ));
            }
            // Overflow.
            let r = sq.snap_point(Point::new(INT_MIN, INT_MIN), u, &s);
            assert!(r.x <= INT_MIN + ys && r.y <= INT_MIN + ys, "{snap:?} {u:?}: {r:?}");
            let r = sq.snap_point(Point::new(INT_MAX, INT_MAX), u, &s);
            assert!(r.x >= INT_MAX - ys && r.y >= INT_MAX - ys, "{snap:?} {u:?}: {r:?}");

            let iso = indicator(snap, true);
            let xdist = (cos30 * ys / 2.0 - 1.0).trunc();
            let dist = (ys / 2.0).trunc() - 1.0;
            let around = |xc: f64, yc: f64| {
                [
                    (xc - xdist, yc + dist),
                    (xc - xdist, yc - dist),
                    (xc + xdist, yc + dist),
                    (xc + xdist, yc - dist),
                ]
            };
            errors.extend(rounds_to(&iso, u, &s, (0.0, 0.0), &around(0.0, 0.0)));
            // xfig truncates the column's position to an int; RustFig rounds
            // it to the nearer one.
            let yc = -8.0 * ys;
            let xc = (2.0 * yc * cos30).round();
            errors.extend(rounds_to(&iso, u, &s, (xc, yc), &around(xc, yc)));
            // Overflow.
            let r = iso.snap_point(Point::new(INT_MIN, INT_MIN), u, &s);
            assert!(
                r.x <= INT_MIN + ys * cos30 + 1.0 && r.y <= INT_MIN + ys,
                "{snap:?} {u:?}: {r:?}"
            );
            let r = iso.snap_point(Point::new(INT_MAX, INT_MAX), u, &s);
            assert!(
                r.x >= INT_MAX - ys * cos30 - 1.0 && r.y >= INT_MAX - ys,
                "{snap:?} {u:?}: {r:?}"
            );
        }
    }
    assert!(errors.is_empty(), "{}", errors.join("\n"));
}

/// xfig's `posn_rnd` (mode.c): the steps in each grid unit.
#[test]
fn spacings_are_xfigs_posn_rnd() {
    let [mm, sixteenth, tenth] = grid_units();
    let row = |(u, s): &(Units, UnitScale)| STEPS.map(|m| m.point_spacing(*u, s));
    assert_eq!(row(&mm), [45.0, 90.0, 225.0, 450.0, 900.0]);
    assert_eq!(row(&sixteenth), [75.0, 150.0, 300.0, 600.0, 1200.0]);
    assert_eq!(row(&tenth), [60.0, 120.0, 240.0, 600.0, 1200.0]);
    assert_eq!(SnapMode::Any.point_spacing(Units::Inches, &UnitScale::default()), 0.0);
    // A user scale other than 1 in an inch drawing: tenths, divided by the
    // scale and cut to whole Fig units (`point_spacing`).
    let half = UnitScale {
        factor: 2.0,
        ..UnitScale::default()
    };
    assert_eq!(SnapMode::Fine.point_spacing(Units::Inches, &half), 30.0);
    assert_eq!(SnapMode::Fine.point_spacing(Units::Metric, &half), 22.0);
    assert_eq!(SnapMode::Fine.label(rustfig_engine::GridUnit::Tenth), "0.05 in");
}

/// test1.c, the part RustFig has: rounding at `INT_MIN`/`INT_MAX` stays
/// within one step and finite, for both grid types.
#[test]
fn xfig_test1_extremes() {
    for iso in [false, true] {
        for snap in [SnapMode::Small, SnapMode::Medium] {
            let ind = indicator(snap, iso);
            let s = UnitScale::default();
            let sp = snap.point_spacing(Units::Inches, &s);
            for (x, y) in [(INT_MIN, 0.0), (0.0, INT_MIN), (INT_MAX, 0.0), (0.0, INT_MAX)] {
                let r = ind.snap_point(Point::new(x, y), Units::Inches, &s);
                assert!(r.is_finite(), "{r:?}");
                assert!(
                    (r.x - x).abs() <= sp && (r.y - y).abs() <= sp,
                    "iso={iso} {snap:?}: ({x}, {y}) -> {r:?}"
                );
            }
        }
    }
}

/// test4.c (ticket #144): `-userscale 100` makes the 1/10 inch step 1.2
/// Fig units, `point_spacing` 1: the point is not rounded, and nothing
/// divides by zero.
#[test]
fn xfig_test4_point_spacing_zero() {
    let s = UnitScale {
        factor: 100.0,
        ..UnitScale::default()
    };
    let ind = indicator(SnapMode::Small, false);
    assert_eq!(SnapMode::Small.point_spacing(Units::Inches, &s), 1.0);
    assert_eq!(
        ind.snap_point(Point::new(1.0, 1.0), Units::Inches, &s),
        Point::new(1.0, 1.0)
    );
    assert_eq!(ind.magnet(Units::Inches, &s), 1);
    let huge = UnitScale {
        factor: 1e6,
        ..UnitScale::default()
    };
    for iso in [false, true] {
        let ind = indicator(SnapMode::Coarse, iso);
        let p = Point::new(7.0, -3.0);
        assert_eq!(ind.snap_point(p, Units::Inches, &huge), p);
        assert_eq!(ind.snap_point(p, Units::Metric, &huge), p);
    }
    // Through the engine: the Unit/Scale setting changes the magnet.
    let mut e = Engine::new();
    e.execute("view.set_snap", &json!({ "snap": "small" })).unwrap();
    assert_eq!(e.snap(Point::new(100.0, 100.0)), Point::new(150.0, 150.0));
    e.execute("view.set_scale", &json!({ "decimal": true })).unwrap();
    assert_eq!(e.snap(Point::new(100.0, 100.0)), Point::new(120.0, 120.0));
    e.execute("view.set_scale", &json!({ "scale": 100.0 })).unwrap();
    assert_eq!(e.snap(Point::new(70.0, 70.0)), Point::new(70.0, 70.0));
}

/// test3.c: the page box of xfig's test PDF.
#[test]
fn xfig_test3_pdf_mediabox() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/xfig-cross.pdf");
    let pdf = rustfig_engine::fig2dev::PdfPicture::open(std::fs::read(&path).unwrap()).expect("PDF reads");
    let (w, h) = pdf.size();
    assert!((w - 72.4).abs() < 1e-3 && (h - 73.7).abs() < 1e-3, "{w} x {h}");
    // Inside xfig's whole-point box (-1, -1, 73, 73).
    assert!(w <= 74.0 && h <= 74.0);
}

/// testsuite.at, ticket #47: 102 comment lines before an object.
#[test]
fn xfig_ticket47_many_comment_lines() {
    let mut src = String::from("#FIG 3.2\nLandscape\nCenter\nInches\nLetter\n100.\nSingle\n-2\n");
    for _ in 0..102 {
        src.push_str("#\n");
    }
    src.push_str("1200 2\n2 1 0 1 -1 -1 50 -1 -1 0.0 0 0 -1 0 0 2\n        0 0 100 100\n");
    let doc = rustfig_engine::format::read_fig(src.as_bytes()).unwrap();
    assert_eq!(doc.objects.len(), 1);
    let o = &doc.objects[0];
    assert_eq!(o.points().unwrap(), &[Point::new(0.0, 0.0), Point::new(100.0, 100.0)]);
    // Comments before the resolution line are the figure's (xfig's
    // `read_fig`). xfig keeps the first 100 (`MAXCOMMENTS`, a fixed array in
    // f_read.c) and ignores the rest; RustFig keeps them all, also in the
    // file written back.
    assert_eq!(doc.comments.len(), 102);
    let again = rustfig_engine::format::read_fig(rustfig_engine::format::write_fig(&doc).as_bytes()).unwrap();
    assert_eq!(again.objects.len(), 1);
    assert_eq!(again.comments, doc.comments);
}
