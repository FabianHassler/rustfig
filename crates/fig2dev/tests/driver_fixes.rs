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

// ---- 1. tk / ptk -------------------------------------------------------

/// Splines of a Fig 3.1 file: an open, a closed and an interpolated one, with color 4 (red).
const SPLINES31: &str = "0 32 #336699
3 0 0 1 4 7 50 0 -1 0.000 0 0 0 4
\t 600 600 1200 1200 1800 600 2400 1200
3 1 0 1 4 32 50 0 20 0.000 0 0 0 4
\t 600 2600 1200 3200 1800 2600 2400 3200
3 0 0 2 1 7 50 0 -1 0.000 0 1 1 4
\t1 1 1.00 60.00 120.00
\t1 1 1.00 60.00 120.00
\t 3600 4600 4200 5200 4800 4600 5400 5200
";

#[test]
fn tk_control_splines_are_valid_tcl() {
    let (out, _) = conv("tk", HDR31, SPLINES31, &[]);
    let out = out.replace(" \\\n  ", " ");
    assert!(!out.contains(";\n"), "a `;` ends the canvas command:\n{out}");
    let cmds: Vec<&str> = out
        .split("$xfigCanvas ")
        .filter(|c| c.trim_start().starts_with("create"))
        .collect();
    assert_eq!(cmds.len(), 3, "{out}");
    for c in &cmds {
        // every coordinate has a unit
        let words: Vec<&str> = c
            .split_whitespace()
            .skip(2)
            .take_while(|w| !w.starts_with('-'))
            .collect();
        assert!(words.iter().all(|w| w.ends_with('i')), "{c}");
        assert!(!c.contains("-width 15"), "{c}");
        assert!(!c.contains("#000004"), "color numbers are not colors: {c}");
    }
    // red pen
    assert!(cmds[0].contains("-fill #ff0000"), "{}", cmds[0]);
    // the open spline starts at its first point, ends at its last
    let flat = cmds[0];
    assert!(flat.contains("create line 0.450000i 0.450000i"), "{flat}");
    assert!(flat.contains("1.800000i 0.900000i -fill"), "{flat}");
    // closed with fill: user color #336699, outline red, a full fill has no stipple
    assert!(
        cmds[1].contains("-fill #336699") && cmds[1].contains("-outline #ff0000"),
        "{}",
        cmds[1]
    );
    assert!(!cmds[1].contains("-stipple"), "{}", cmds[1]);
    assert!(cmds[2].contains("-arrow both"), "{}", cmds[2]);
}

#[test]
fn ptk_control_splines_are_valid_perl() {
    let (out, _) = conv("ptk", HDR31, SPLINES31, &[]);
    let body = out[out.find("$c->create").unwrap()..].replace("\n    ", " ");
    let body = &body;
    let stmts: Vec<&str> = body.split(";\n").collect();
    // three statements, each closed with `);`
    assert_eq!(body.matches("$c->create").count(), 3, "{body}");
    for s in stmts.iter().filter(|s| s.contains("$c->create")) {
        assert!(s.trim_end().ends_with(')'), "statement not closed: {s}");
        assert!(!s.contains(",)") && !s.contains(", )"), "trailing comma: {s}");
        assert!(!s.contains("qw/0."), "start point without unit: {s}");
        assert!(
            !s.contains("=> last") && !s.contains("=> first") && !s.contains("=> both"),
            "bareword: {s}"
        );
        assert!(!s.contains("#000004"), "{s}");
    }
    assert!(body.contains("-fill => '#ff0000'"), "{body}");
}

#[test]
fn tk_picture_names_are_quoted() {
    use fig2dev::util::textconvert::byte_view;
    let _ = byte_view;
    let dir = std::env::temp_dir().join(format!("fig2dev_tkpic_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let gif = dir.join("a b{c}$x.gif");
    std::fs::write(&gif, b"GIF89a\x01\0\x01\0\0\0\0;").unwrap();
    let plain = dir.join("pic.gif");
    std::fs::write(&plain, b"GIF89a\x01\0\x01\0\0\0\0;").unwrap();
    let body = |p: &std::path::Path| {
        format!(
            "2 5 0 1 0 -1 50 -1 -1 0.000 0 0 -1 0 0 5\n\t0 {}\n\t 0 0 600 0 600 600 0 600 0 0\n",
            p.display()
        )
    };
    let (t, _) = conv("tk", HDR32, &body(&gif), &[]);
    let (pt, _) = conv("ptk", HDR32, &body(&gif), &[]);
    let (t2, _) = conv("tk", HDR32, &body(&plain), &[]);
    let _ = std::fs::remove_dir_all(&dir);
    let name = gif.display().to_string();
    // Tcl in double quotes escapes \ $ { }; Perl in single quotes doubles \
    // (Windows paths have backslashes).
    let tcl = |s: &str| {
        s.replace('\\', "\\\\")
            .replace('$', "\\$")
            .replace('{', "\\{")
            .replace('}', "\\}")
    };
    assert!(!t.contains(&format!("-file {name}")), "unquoted:\n{t}");
    assert!(t.contains(&format!("-file \"{}\"", tcl(&name))), "{t}");
    assert!(
        pt.contains(&format!("-file => '{}'", name.replace('\\', "\\\\"))),
        "{pt}"
    );
    // the image name is a plain word
    let l = t.lines().find(|l| l.starts_with("image create photo ")).unwrap();
    let n = l.split_whitespace().nth(3).unwrap();
    assert!(
        n.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '/'),
        "{l}"
    );
    // an ordinary name is written as before
    let name2 = plain.display().to_string();
    if name2.contains('\\') {
        assert!(t2.contains(&format!("-file \"{}\"\n", tcl(&name2))), "{t2}");
    } else {
        assert!(t2.contains(&format!("-file {name2}\n")), "{t2}");
    }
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

// ---- 4. epic -R ---------------------------------------------------------

#[test]
fn epic_rotated_text_has_balanced_braces() {
    // texts at 0 and 45 degrees
    let body = "4 0 0 50 -1 0 12 0.7854 4 135 600 600 600 turned\\001\n4 0 0 50 -1 0 12 0.0000 4 135 600 600 1200 plain\\001\n";
    for lang in ["epic", "eepic"] {
        let (out, _) = conv(lang, HDR32, body, &[('R', None)]);
        assert!(out.contains("\\rotatebox"), "{lang}: {out}");
        for l in out.lines().filter(|l| l.starts_with("\\put(") && l.contains("turned")) {
            let open = l.matches('{').count();
            let close = l.matches('}').count();
            assert_eq!(open, close, "{lang}: unbalanced: {l}");
        }
    }
}

// ---- 5. latex: dotted and dashed lines with a style value of 0 ----------

#[test]
fn latex_dotted_and_dashed_with_style_value_zero() {
    for st in [1, 2] {
        let body = format!(
            "2 1 {st} 1 0 7 50 -1 -1 0.000 0 0 -1 0 0 2\n\t 600 600 3000 600\n2 2 {st} 1 0 7 50 -1 -1 0.000 0 0 -1 0 0 5\n\t 600 1200 3000 1200 3000 2000 600 2000 600 1200\n"
        );
        let (out, _) = conv("latex", HDR32, &body, &[]);
        assert!(!out.contains("-2147483648"), "style {st}:\n{out}");
        assert!(!out.contains("{0}{\\line"), "style {st}:\n{out}");
        assert!(!out.contains("\\dashbox{0}"), "style {st}:\n{out}");
        assert!(out.contains("put("), "{out}");
    }
}

// ---- 6. splines with huge coordinates -----------------------------------

#[test]
fn flattened_splines_have_a_size_budget() {
    // C writes 250 to 350 MB for this figure (and takes seconds to do it)
    let body = "3 0 0 1 0 7 50 0 -1 0.000 0 0 0 4\n\t 0 0 50000000 90000000 100000000 0 150000000 100000000\n\
                3 2 0 1 0 7 50 0 -1 0.000 0 0 0 4\n\t 0 0 50000000 90000000 100000000 0 150000000 100000000\n\
                \t0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0\n";
    for lang in ["epic", "tpic", "pictex", "pic"] {
        let (out, _) = conv(lang, HDR31, body, &[]);
        assert!(out.len() < 8 << 20, "{lang}: {} bytes", out.len());
        assert!(out.len() > 1000, "{lang}: {} bytes", out.len());
    }
}

#[test]
fn epic_negative_magnification_stops() {
    let body = "3 0 0 1 0 7 50 0 -1 0.000 0 0 0 4\n\t 600 600 1800 1800 3000 600 4200 2400\n";
    let (out, _) = conv("epic", HDR31, body, &[('m', Some("-1"))]);
    assert!(out.len() < 1 << 20);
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
    use fig2dev::scene::build::{build, TextOptions};
    // a sharp polyline (miter joins, thickness 2)
    let body = "2 1 0 2 0 7 50 -1 -1 0.000 0 0 -1 0 0 3\n\t 600 600 1800 700 600 800\n";
    let mut ctx = fig2dev::Ctx::default();
    let objects = fig2dev::read::readfp_fig(&mut ctx, format!("{HDR32}{body}").as_bytes()).unwrap();
    let (scene, _) = build(&mut ctx, &objects, TextOptions::default());
    let bounds = fig2dev::scene::output::export_bounds(&scene, 0.0);
    let svg = fig2dev::scene::svg::to_svg(&scene, &bounds, 1.0, None);
    assert!(svg.contains("stroke-miterlimit=\"10\""), "{svg}");
}
