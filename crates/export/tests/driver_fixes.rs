#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! Where a driver wrote broken output that C writes as well, the driver
//! writes what C meant (docs/differences.md, "Behavior on purpose"). Each
//! test failed before its fix; where a real tool is installed the output
//! was run through it as well (see the CHANGELOG).

mod tex_common;

use tex_common::run_with;

const HDR31: &str = "#FIG 3.1\nLandscape\nCenter\nInches\n1200 2\n";
const HDR32: &str = "#FIG 3.2\nLandscape\nCenter\nInches\nLetter\n100.00\nSingle\n-2\n1200 2\n";

fn conv(lang: &str, hdr: &str, body: &str, opts: &[(char, Option<&str>)]) -> (String, Vec<String>) {
    let (out, msgs, _) = run_with(lang, format!("{hdr}{body}").as_bytes(), None, opts, false).unwrap();
    (out, msgs)
}

// ---- 2. pstricks -------------------------------------------------------

fn bezier_points(out: &str) -> Vec<Vec<f64>> {
    out.lines()
        .filter(|l| l.starts_with("\\psbezier"))
        .map(|l| {
            let nums = l.split(['(', ')', ',']).filter_map(|t| t.trim().parse::<f64>().ok());
            nums.collect()
        })
        .collect()
}

#[test]
fn pstricks_open_approximated_spline_is_continuous() {
    // 4 points: the last curve starts where the one before ends
    let body = "3 0 0 1 0 7 50 0 -1 0.000 0 0 0 4\n\t 600 600 1800 1800 3000 600 4200 2400\n";
    let (out, _) = conv("pstricks", HDR31, body, &[]);
    let b = bezier_points(&out);
    assert_eq!(b.len(), 2, "{out}");
    // the first curve's last point is the last curve's first point
    assert_eq!((b[0][6], b[0][7]), (b[1][0], b[1][1]), "{out}");
}

#[test]
fn pstricks_three_point_spline_is_drawn() {
    let body = "3 0 0 1 0 7 50 0 -1 0.000 0 0 0 3\n\t 600 600 1800 1800 3000 600\n";
    let (out, _) = conv("pstricks", HDR31, body, &[]);
    let b = bezier_points(&out);
    assert_eq!(b.len(), 2, "{out}");
    assert_eq!((b[0][6], b[0][7]), (b[1][0], b[1][1]), "{out}");
    // ends at the last point (3000, 600 Fig units)
    assert_eq!(b[1].len(), 8, "{out}");
    assert!(!out.contains("nan") && !out.contains("inf"), "{out}");
}

#[test]
fn pstricks_degenerate_arrows_write_no_nan_or_inf() {
    // a zero-length line with an arrow
    let body = "2 1 0 1 0 7 50 -1 -1 0.000 0 0 -1 1 0 2\n\t1 1 1.00 60.00 120.00\n\t 600 600 600 600\n";
    let (out, _) = conv("pstricks", HDR32, body, &[]);
    assert!(!out.contains("nan"), "{out}");
    // an arrowhead of width 0, in pstricks' own arrows
    let body = "2 1 0 1 0 7 50 -1 -1 0.000 0 0 -1 1 0 2\n\t1 1 1.00 0.00 120.00\n\t 600 600 1800 600\n";
    let (out, _) = conv("pstricks", HDR32, body, &[('R', Some("1"))]);
    assert!(!out.contains("inf") && !out.contains("nan"), "{out}");
}

// ---- 3. -f with a PostScript font name ----------------------------------

const PS_TEXT: &str = "4 0 0 50 -1 -1 12 0.0000 4 135 600 600 600 hello\\001\n";

#[test]
fn font_option_with_a_postscript_name_selects_its_usefont() {
    for lang in ["pict2e", "tikz"] {
        let (out, msgs) = conv(lang, HDR32, PS_TEXT, &[('f', Some("Helvetica"))]);
        assert!(!out.contains("\\usefontHelvetica"), "{lang}:\n{out}");
        assert!(msgs.is_empty(), "{lang}: {msgs:?}");
        if lang == "pict2e" {
            assert!(out.contains("\\usefont{T1}{phv}{m}{n}"), "{out}");
        }
        // ZapfDingbats is a PostScript font name as well
        let (out, msgs) = conv(lang, HDR32, PS_TEXT, &[('f', Some("ZapfDingbats"))]);
        assert!(msgs.is_empty(), "{lang}: {msgs:?}");
        assert!(!out.contains("usefontZapf"), "{lang}:\n{out}");
    }
}

// ---- 6. splines with huge coordinates -----------------------------------

#[test]
fn flattened_splines_have_a_size_budget() {
    // C writes 250 to 350 MB for this figure (and takes seconds to do it)
    let body = "3 0 0 1 0 7 50 0 -1 0.000 0 0 0 4\n\t 0 0 50000000 90000000 100000000 0 150000000 100000000\n\
                3 2 0 1 0 7 50 0 -1 0.000 0 0 0 4\n\t 0 0 50000000 90000000 100000000 0 150000000 100000000\n\
                \t0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0\n";
    // (dxf flattens splines without such a budget: 300 MB here, not yet capped.)
    for lang in ["pict2e", "tikz", "pstricks", "mp", "asy"] {
        let (out, _) = conv(lang, HDR31, body, &[]);
        assert!(out.len() < 8 << 20, "{lang}: {} bytes", out.len());
        assert!(out.len() > 100, "{lang}: {} bytes", out.len());
    }
}

// ---- 7. MetaPost --------------------------------------------------------

fn arrow_figure() -> String {
    let mut s = String::new();
    let mut y = 600;
    for t in 0..=14 {
        for st in 0..=1 {
            s.push_str(&format!(
                "2 1 0 1 0 7 50 -1 -1 0.000 0 0 -1 1 0 2\n\t{t} {st} 1.00 90.00 180.00\n\t 600 {y} 3000 {y}\n"
            ));
            y += 300;
        }
    }
    s
}

#[test]
fn mp_arrowheads_fill_only_closed_paths() {
    let (out, _) = conv("mp", HDR32, &arrow_figure(), &[]);
    // every `fill arr` is preceded by a path that ends in `cycle`
    let mut prev_cycle = false;
    let mut path_open = false;
    let mut checked = 0;
    for l in out.lines() {
        if l.starts_with("  arr = ") || l.starts_with("  arf = ") {
            path_open = true;
        }
        if path_open && l.trim_end().ends_with(';') {
            prev_cycle = l.contains("cycle");
            path_open = false;
        }
        if l.starts_with("  fill arr") || l.starts_with("  fill arf") {
            assert!(prev_cycle, "fill of an open path: {l}");
            checked += 1;
        }
    }
    assert!(checked > 20, "{checked}");
    // the half-filled heads (9 to 12) fill their half
    assert!(out.contains("  fill arf withcolor"), "{out}");
}

#[test]
fn mp_default_color_shade_and_zero_dash_scale() {
    // a box with the default colors, a shade of black (area fill 5) and a dashed line of style value 0
    let body = "2 2 1 1 -1 -1 50 -1 5 0.000 0 0 -1 0 0 5\n\t 600 600 1800 600 1800 1500 600 1500 600 600\n";
    let (out, _) = conv("mp", HDR32, body, &[]);
    // default color shades are black + white, not a negative tint
    assert!(out.contains("withcolor (black + 0.75white)"), "{out}");
    assert!(!out.contains("scaled 0.00"), "{out}");
    assert!(!out.contains("dashed"), "{out}");
}

// ---- 8. Asymptote text size ---------------------------------------------

#[test]
fn asy_text_size_is_genps_size() {
    // genps sets 12 as 12 * ppi/80 Fig units = 10.8 bp; the magnification scales it
    let body = "4 0 0 50 -1 0 12 0.0000 4 135 600 600 600 hello\\001\n";
    let (out, _) = conv("asy", HDR32, body, &[]);
    assert!(out.contains("fontsize(10.8)"), "{out}");
    let (out, _) = conv("asy", HDR32, body, &[('m', Some("2"))]);
    assert!(out.contains("fontsize(21.6)"), "{out}");
}

// ---- 9. the scene SVG writer ---------------------------------------------

#[test]
fn scene_svg_strokes_carry_the_postscript_miter_limit() {
    use rustfig_export::scene::build::{build, TextOptions};
    // a sharp polyline (miter joins, thickness 2)
    let body = "2 1 0 2 0 7 50 -1 -1 0.000 0 0 -1 0 0 3\n\t 600 600 1800 700 600 800\n";
    let mut ctx = rustfig_export::Ctx::default();
    let objects = rustfig_export::read::readfp_fig(&mut ctx, format!("{HDR32}{body}").as_bytes()).unwrap();
    let (scene, _) = build(&mut ctx, &objects, TextOptions::default());
    let bounds = rustfig_export::scene::output::export_bounds(&scene, 0.0);
    let svg = rustfig_export::scene::svg::to_svg(&scene, &bounds, 1.0, None);
    assert!(svg.contains("stroke-miterlimit=\"10\""), "{svg}");
}
