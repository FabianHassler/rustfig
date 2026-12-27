#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! FX5: smaller bugs. Each test failed before its fix (see the CHANGELOG).

mod tex_common;

use fig2dev::{convert, drivers, read::readfp_fig, Ctx};
use tex_common::{run_with, HDR};

fn conv(lang: &str, body: &str, opts: &[(char, Option<&str>)]) -> (String, Vec<String>) {
    let (out, msgs, _) = run_with(lang, format!("{HDR}{body}").as_bytes(), None, opts, false).unwrap();
    (out, msgs)
}

fn bytes(lang: &str, fig: &[u8]) -> Result<Vec<u8>, String> {
    let mut ctx = Ctx {
        lang: lang.into(),
        ..Ctx::default()
    };
    let mut dev = drivers::driver(lang).unwrap();
    ctx.font_size *= ctx.fontmag;
    ctx.keep_splines = dev.keeps_splines();
    let objects = readfp_fig(&mut ctx, fig).map_err(|_| "read".to_string())?;
    Ok(convert(&mut ctx, dev.as_mut(), &objects)?.output)
}

fn no_garbage(out: &str) {
    for w in out.split(|c: char| !c.is_ascii_alphanumeric()) {
        // a number with a unit (`NaNin`) is one token
        let w = ["in", "pt", "bp", "cm", "sp", "mm", "i"]
            .iter()
            .find_map(|u| {
                w.strip_suffix(u)
                    .filter(|r| matches!(*r, "nan" | "NaN" | "inf" | "Inf"))
            })
            .unwrap_or(w);
        assert!(!matches!(w, "nan" | "NaN" | "inf" | "Inf"), "{w} in\n{out}");
    }
}

// ---- gbx ----------------------------------------------------------------

#[test]
fn gbx_three_point_round_join_butt_cap_draws() {
    let (out, _) = conv(
        "gbx",
        "2 1 0 20 0 7 50 -1 -1 0.000 1 0 -1 0 0 3\n\t 0 0 600 100 1200 0\n",
        &[],
    );
    assert!(out.contains("D01*") || out.contains("D02*"), "{out}");
    assert!(out.contains("D03*"), "round join is flashed: {out}");
}

#[test]
fn gbx_zero_size_filled_line_is_skipped() {
    // thickness 0, one place, filled: C aborts ("circular aperture of zero size")
    let r = run_with(
        "gbx",
        format!("{HDR}2 1 0 0 0 7 50 -1 20 0.000 0 0 -1 0 0 2\n\t 600 600 600 600\n").as_bytes(),
        None,
        &[],
        false,
    );
    assert!(r.is_ok(), "{r:?}");
}

// ---- arrows with width 0 -------------------------------------------------
// The reader drops a zero-width arrow ("Zero-width arrow ... ignored"), so the
// objects are built here, as a library user (RustFig's bridge) does.

fn arrow_figure(wid: f64, ht: f64, p2: (i32, i32)) -> fig2dev::object::Compound {
    use fig2dev::object::{Arrow, Compound, Line, Point};
    let line = Line {
        type_: fig2dev::object::T_POLYLINE,
        thickness: 2,
        fill_style: -1,
        depth: 50,
        points: vec![Point::new(600, 600), Point::new(p2.0, p2.1)],
        for_arrow: Some(Arrow {
            type_: 0,
            style: 0,
            thickness: 2.0,
            wid,
            ht,
        }),
        ..Line::default()
    };
    Compound {
        lines: vec![line],
        ..Compound::default()
    }
}

fn convert_objects(lang: &str, objects: &fig2dev::object::Compound) -> Vec<u8> {
    let mut ctx = Ctx {
        lang: lang.into(),
        ..Ctx::default()
    };
    ctx.font_size *= ctx.fontmag;
    let mut dev = drivers::driver(lang).unwrap();
    ctx.keep_splines = dev.keeps_splines();
    convert(&mut ctx, dev.as_mut(), objects).unwrap().output
}

#[test]
fn arrow_width_zero_has_no_nan() {
    let fig = arrow_figure(0.0, 120.0, (1800, 1200));
    for lang in [
        "emf", "cgm", "ibmgl", "pstricks", "epic", "pictex", "latex", "tikz", "pic", "asy", "mp", "pict2e",
    ] {
        let out = convert_objects(lang, &fig);
        assert!(!out.is_empty(), "{lang}");
        if lang != "emf" {
            no_garbage(&String::from_utf8_lossy(&out));
        }
    }
}

#[test]
fn emf_and_cgm_arrow_width_zero_keep_the_line() {
    // wid 0 made the line's length NaN and the line vanished (C); a head of
    // width 0 shortens the line as one of ratio 0 does
    for lang in ["emf", "cgm"] {
        let with = convert_objects(lang, &arrow_figure(0.0, 120.0, (1800, 1200)));
        let without = {
            let mut f = arrow_figure(0.0, 120.0, (1800, 1200));
            f.lines[0].for_arrow = None;
            convert_objects(lang, &f)
        };
        assert!(
            with.len() >= without.len(),
            "{lang}: {} vs {}",
            with.len(),
            without.len()
        );
    }
    // no coordinate is the saturated NaN (-2147483645), in the EMF records or in CGM's text
    let emf = convert_objects("emf", &arrow_figure(0.0, 120.0, (1800, 1200)));
    assert!(!emf
        .as_chunks::<4>()
        .0
        .iter()
        .any(|w| i32::from_le_bytes(*w) == i32::MIN + 3));
    let cgm = String::from_utf8(convert_objects("cgm", &arrow_figure(0.0, 120.0, (1800, 1200)))).unwrap();
    assert!(!cgm.contains("-214748"), "{cgm}");
}

#[test]
fn ibmgl_and_pstricks_zero_length_arrow_have_no_nan() {
    // a line whose two points coincide (the reader merges them, a library user may not)
    let fig = arrow_figure(60.0, 120.0, (600, 600));
    for lang in ["ibmgl", "pstricks"] {
        no_garbage(&String::from_utf8_lossy(&convert_objects(lang, &fig)));
    }
}

// ---- EMF text ------------------------------------------------------------

#[test]
fn emf_latin1_text_is_utf16() {
    let mut fig = format!("{HDR}4 0 0 50 -1 0 12 0.0000 4 135 600 600 600 ").into_bytes();
    fig.extend_from_slice(&[0xe4, b'\\', b'0', b'0', b'1', b'\n']);
    let out = bytes("emf", &fig).unwrap();
    assert!(out.windows(2).any(|w| w == [0xe4, 0x00]), "U+00E4 expected");
    assert!(!out.windows(2).any(|w| w == [0xe4, 0xff]), "U+FFE4 is the C bug");
}

#[test]
fn emf_old_spline_writes_no_comment_into_the_stream() {
    use fig2dev::object::{Comment, Compound, Point, Spline};
    // a spline reaches the driver only from a library user (the reader makes lines of them)
    let spline = Spline {
        type_: 1,
        thickness: 1,
        fill_style: -1,
        depth: 50,
        points: vec![Point::new(600, 600), Point::new(1200, 1200), Point::new(1800, 600)],
        comments: vec![Comment {
            raw: b"note about the spline".to_vec(),
            text: "note about the spline".into(),
        }],
        ..Spline::default()
    };
    let objects = Compound {
        splines: vec![spline],
        ..Compound::default()
    };
    let out = convert_objects("emf", &objects);
    assert!(!out.windows(4).any(|w| w == b"note"), "comment text in the EMF");
}

// ---- tk ------------------------------------------------------------------

#[test]
fn tk_thickness_zero_polyline_draws_nothing() {
    for lang in ["tk", "ptk"] {
        let (out, _) = conv(
            lang,
            "2 1 0 0 0 7 50 -1 -1 0.000 0 0 -1 0 0 2\n\t 600 600 1800 1200\n",
            &[],
        );
        assert!(
            !out.contains("create line") && !out.contains("createLine"),
            "{lang}: {out}"
        );
    }
}

// ---- options -------------------------------------------------------------

#[test]
fn bad_magnification_is_refused() {
    for bad in ["0", "-1", "nan", "inf", "1e999", "abc", "1e9"] {
        let mut ctx = Ctx::default();
        ctx.general_option('m', Some(bad)).unwrap();
        assert!(
            ctx.mag.is_finite() && ctx.mag > 0.0 && ctx.mag <= 10000.0,
            "-m {bad}: {}",
            ctx.mag
        );
        assert_eq!(ctx.mag, 1.0, "-m {bad}");
        assert!(!ctx.messages.is_empty(), "-m {bad}");
    }
    let mut ctx = Ctx::default();
    ctx.general_option('m', Some("2.5")).unwrap();
    assert_eq!(ctx.mag, 2.5);
}

#[test]
fn bad_max_size_is_refused() {
    for bad in ["abc", "0", "-2", "1e9"] {
        let mut ctx = Ctx::default();
        ctx.general_option('Z', Some(bad)).unwrap();
        assert_eq!(ctx.maxdimspec, 0, "-Z {bad}");
    }
    assert!(fig2dev::options::MaxSize::parse("1e9").is_err());
}

// ---- scene ---------------------------------------------------------------

#[test]
fn arc_direction_flag_decides_the_way_around() {
    // from (1200,0) via (0,1200) to (0,-1200): clockwise on the screen is 270
    // degrees; the file says counterclockwise for the same points: 90 degrees
    let arc = |dir: u8| format!("{HDR}5 1 0 1 0 7 50 0 -1 0.000 0 {dir} 0 0 0.000 0.000 1200 0 0 1200 0 -1200\n");
    let curves = |dir: u8| {
        let out = String::from_utf8(bytes("eps", arc(dir).as_bytes()).unwrap()).unwrap();
        out.matches("curveto").count()
    };
    let (cw, ccw) = (curves(0), curves(1));
    assert!(cw > ccw, "clockwise {cw} curves, counterclockwise {ccw}");
}

#[test]
fn box_is_drawn_from_its_first_point() {
    // The same dashed box from two corners: the dash pattern starts at the
    // first point (as in C and in the PostScript driver), so the pixels differ.
    // (The reader turns a box that is no rectangle into a polygon.)
    let from = |pts: &str| {
        let fig = format!("{HDR}2 2 1 3 0 7 50 -1 -1 12.000 0 0 -1 0 0 5\n\t {pts}\n");
        bytes("png", fig.as_bytes()).unwrap()
    };
    let a = from("600 600 3000 600 3000 1800 600 1800 600 600");
    let b = from("3000 1800 600 1800 600 600 3000 600 3000 1800");
    assert_ne!(a, b);
}

#[test]
fn wide_image_picstr_fits_a_postscript_string() {
    let img = figbase::image::RasterImage {
        width: 30000,
        height: 1,
        rgba: vec![255; 30000 * 4],
    };
    let eps = fig2dev::scene::eps::raster_eps(&img).unwrap();
    assert!(eps.contains("/picstr 65535 string def"), "{}", &eps[..300]);
}

#[test]
fn eps_bounding_box_has_no_float_noise() {
    let mut bad = Vec::new();
    for i in 1..400 {
        let w = 50 * i;
        let fig = format!("{HDR}2 2 0 0 0 7 50 -1 20 0.000 0 0 -1 0 0 5\n\t 0 0 {w} 0 {w} {w} 0 {w} 0 0\n");
        let out = String::from_utf8(bytes("eps", fig.as_bytes()).unwrap()).unwrap();
        let line = out
            .lines()
            .find(|l| l.starts_with("%%BoundingBox:"))
            .unwrap()
            .to_string();
        let v: Vec<i64> = line.split_whitespace().skip(1).map(|x| x.parse().unwrap()).collect();
        if v[2] != 3 * i + 1 || v[3] != 3 * i + 1 {
            bad.push((i, line));
        }
    }
    assert!(bad.is_empty(), "{:?}", &bad[..bad.len().min(5)]);
}

#[test]
fn set_bbox_keeps_embedded_hires_comments() {
    let ps = b"%!PS-Adobe-3.0 EPSF-3.0\n%%BoundingBox: 0 0 10 10\n%%HiResBoundingBox: 0 0 10.5 10.5\n%%EndComments\n%%BeginDocument: x.eps\n%%BoundingBox: 0 0 5 5\n%%HiResBoundingBox: 0 0 4.5 4.5\n%%EndDocument\n";
    let out = fig2dev::scene::preview::set_bbox(ps, [1, 2, 3, 4]);
    let s = String::from_utf8(out).unwrap();
    assert!(s.contains("%%BoundingBox: 1 2 3 4\n"));
    assert!(!s.contains("10.5"));
    assert!(s.contains("%%HiResBoundingBox: 0 0 4.5 4.5"), "{s}");
    assert!(s.contains("%%BoundingBox: 0 0 5 5"), "{s}");
}

#[test]
fn latex_box_with_bad_scale_is_finite() {
    let r = fig2dev::scene::latex_box::to_box(
        &[],
        &figbase::geom::Rect::new(figbase::geom::Point::ZERO, figbase::geom::Point::new(1200.0, 1200.0)),
        f64::NAN,
    );
    let s = String::from_utf8(r).unwrap();
    no_garbage(&s);
}

fn conv_in(lang: &str, dir: &std::path::Path, fig: &[u8], opts: &[(char, Option<&str>)]) -> Result<Vec<u8>, String> {
    let mut ctx = Ctx {
        lang: lang.into(),
        dir: Some(dir.to_path_buf()),
        ..Ctx::default()
    };
    let mut dev = drivers::driver(lang).unwrap();
    for &(c, a) in opts {
        if !ctx.general_option(c, a)? {
            dev.option(&mut ctx, c, a)?;
        }
    }
    ctx.font_size *= ctx.fontmag;
    ctx.keep_splines = dev.keeps_splines();
    let objects = readfp_fig(&mut ctx, fig).map_err(|_| "read".to_string())?;
    Ok(convert(&mut ctx, dev.as_mut(), &objects)?.output)
}

fn scratch(name: &str) -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!("fx5-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    d
}

#[test]
fn tikz_w_cuts_only_the_file_suffix() {
    let d = scratch("tikzw");
    std::fs::create_dir_all(d.join("my.dir")).unwrap();
    std::fs::write(d.join("my.dir/pic"), b"P6\n1 1\n255\n\xff\x00\x00").unwrap();
    std::fs::write(d.join("my.dir/pic2.ppm"), b"P6\n1 1\n255\n\xff\x00\x00").unwrap();
    let fig = format!(
        "{HDR}2 5 0 1 0 -1 50 -1 -1 0.000 0 0 -1 0 0 5\n\t0 my.dir/pic\n\t 0 0 1200 0 1200 1200 0 1200 0 0\n\
         2 5 0 1 0 -1 50 -1 -1 0.000 0 0 -1 0 0 5\n\t0 my.dir/pic2.ppm\n\t 0 0 1200 0 1200 1200 0 1200 0 0\n"
    );
    let out = String::from_utf8(conv_in("tikz", &d, fig.as_bytes(), &[('w', None)]).unwrap()).unwrap();
    assert!(out.contains("{my.dir/pic}") && out.contains("{my.dir/pic2}"), "{out}");
    assert!(!out.contains("{my}"), "{out}");
    std::fs::remove_dir_all(&d).ok();
}

#[test]
fn latex_and_tpic_turn_ellipses() {
    // an ellipse (type 1) with angle pi/2: rx 1200, ry 600 is drawn 600 wide, 1200 high
    let turned = "1 1 0 1 0 7 50 -1 -1 0.000 1 1.5708 3000 3000 1200 600 3000 3000 4200 3600\n";
    let plain = "1 1 0 1 0 7 50 -1 -1 0.000 1 0.0000 3000 3000 600 1200 3000 3000 4200 3600\n";
    for lang in ["latex", "tpic"] {
        let (a, _) = conv(lang, turned, &[]);
        let (b, _) = conv(lang, plain, &[]);
        assert_eq!(a, b, "{lang}: a quarter turn swaps the radii");
        // 45 degrees: a polygon, not an oval
        let (c, _) = conv(
            lang,
            "1 1 0 1 0 7 50 -1 -1 0.000 1 0.7854 3000 3000 1200 600 3000 3000 4200 3600\n",
            &[],
        );
        assert!(!c.contains("\\oval") && !c.contains("ellipse"), "{lang}: {c}");
    }
}

#[test]
fn pstricks_t_version_survives_later_options() {
    // join style 1 (round), version 1.40 (has linejoin) then another option
    let body = "2 1 0 2 0 7 50 -1 -1 0.000 1 0 -1 0 0 2\n\t 600 600 1800 1200\n";
    let (a, ma) = conv("pstricks", body, &[('t', Some("1.40"))]);
    let (b, mb) = conv("pstricks", body, &[('t', Some("1.40")), ('x', Some("0.5"))]);
    let a = a
        .lines()
        .filter(|l| !l.contains("margin"))
        .collect::<Vec<_>>()
        .join("\n");
    assert!(a.contains("linejoin=1"), "{a}");
    assert!(b.contains("linejoin=1"), "{b}");
    assert_eq!(ma, mb);
}

#[test]
fn asy_unitsize_never_rounds_to_zero() {
    let (out, _) = conv(
        "asy",
        "2 1 0 1 0 7 50 -1 -1 0.000 0 0 -1 0 0 2\n\t 0 0 1200 1200\n",
        &[('m', Some("0.000001"))],
    );
    let line = out.lines().find(|l| l.starts_with("unitsize(")).unwrap();
    assert_ne!(line, "unitsize(0bp);", "{line}");
}

#[test]
fn mp_ellipse_with_radius_zero_has_no_inf() {
    use fig2dev::object::{Compound, Ellipse, Point};
    // the reader refuses a radius of 0; a library user may not
    let e = Ellipse {
        type_: 1,
        thickness: 1,
        fill_style: -1,
        depth: 50,
        center: Point::new(3000, 3000),
        radiuses: Point::new(0, 600),
        ..Ellipse::default()
    };
    let objects = Compound {
        ellipses: vec![e],
        ..Compound::default()
    };
    let out = String::from_utf8(convert_objects("mp", &objects)).unwrap();
    no_garbage(&out);
}

#[test]
fn pict2e_steep_long_dashed_line_keeps_its_length() {
    // dashes of 20000 Fig units on a line that is nearly vertical: the dash
    // slope is scaled down and the length of the dash must stay
    let (out, _) = conv(
        "pict2e",
        "2 1 1 1 0 7 50 -1 -1 20000.000 0 0 -1 0 0 2\n\t 0 0 8 1000000\n",
        &[],
    );
    eprintln!("{out}");
    assert!(out.contains("\\multiput"), "{out}");
    let len: f64 = out
        .split("\\line(")
        .nth(1)
        .unwrap()
        .split('{')
        .nth(1)
        .unwrap()
        .split('}')
        .next()
        .unwrap()
        .parse()
        .unwrap();
    assert!(len > 1000.0, "the dash has length {len}:\n{out}");
}

#[test]
fn svg_drops_xml_noncharacters() {
    let mut fig = format!("{HDR}4 0 0 50 -1 0 12 0.0000 4 135 600 600 600 a").into_bytes();
    fig.extend_from_slice("\u{fffe}b\u{ffff}c".as_bytes());
    fig.extend_from_slice(b"\\001\n");
    let out = bytes("svg", &fig).unwrap();
    let s = String::from_utf8_lossy(&out);
    assert!(!s.contains('\u{fffe}') && !s.contains('\u{ffff}'));
    assert!(s.contains("abc"));
    // comments with a double hyphen stay well-formed
    let fig = format!("{HDR}# a--b---c\n2 1 0 1 0 7 50 -1 -1 0.000 0 0 -1 0 0 2\n\t 0 0 600 600\n");
    let s = String::from_utf8(bytes("svg", fig.as_bytes()).unwrap()).unwrap();
    for part in s.split("<!--").skip(1) {
        let body = part.split("-->").next().unwrap();
        assert!(!body.contains("--") && !body.ends_with('-'), "{body}");
    }
}

#[test]
fn reader_octal_escape_skips_only_its_digits() {
    // "\1ab": one octal digit, then "ab" stay
    let fig = format!("{HDR}4 0 0 50 -1 0 12 0.0000 4 135 600 600 600 x\\1abz\\001\n");
    let mut ctx = Ctx::default();
    let objects = readfp_fig(&mut ctx, fig.as_bytes()).unwrap();
    assert_eq!(objects.texts[0].raw, b"x\x01abz");
}

#[test]
fn editing_mode_clamps_a_texts_depth() {
    let fig = format!("{HDR}4 0 0 5000 -1 0 12 0.0000 4 135 600 600 600 x\\001\n");
    let mut ctx = Ctx {
        editing: true,
        ..Ctx::default()
    };
    let objects = readfp_fig(&mut ctx, fig.as_bytes()).unwrap();
    assert_eq!(objects.texts[0].depth, 999);
    assert!(
        ctx.messages.iter().any(|m| m.contains("Depth > Maximum")),
        "{:?}",
        ctx.messages
    );
}

#[test]
fn comments_are_budgeted_per_file() {
    // the per-object limit counts anew for every object: three objects with
    // 400,000 comment lines each
    let mut fig = HDR.as_bytes().to_vec();
    let each = fig2dev::read::MAX_COMMENT_LINES * 2 / 5;
    for _ in 0..3 {
        for _ in 0..each {
            fig.extend_from_slice(b"#\n");
        }
        fig.extend_from_slice(b"1 3 0 1 0 7 50 -1 -1 0.000 1 0.0000 600 600 100 100 600 600 700 700\n");
    }
    let mut ctx = Ctx::default();
    let objects = readfp_fig(&mut ctx, &fig).unwrap();
    let kept: usize = objects.ellipses.iter().map(|e| e.comments.len()).sum();
    assert!(kept <= fig2dev::read::MAX_COMMENT_LINES, "{kept}");
    assert!(
        ctx.messages.iter().any(|m| m.contains("Too many comments")),
        "{:?}",
        ctx.messages
    );
}

#[test]
fn objects_are_budgeted_per_file() {
    let mut fig = HDR.as_bytes().to_vec();
    for _ in 0..(fig2dev::read::MAX_OBJECTS + 1) {
        fig.extend_from_slice(b"6 0 0 0 0\n-6\n");
    }
    let mut ctx = Ctx::default();
    assert!(readfp_fig(&mut ctx, &fig).is_err());
    assert!(
        ctx.messages.iter().any(|m| m.contains("Too many objects")),
        "{:?}",
        ctx.messages
    );
}

#[test]
fn k_with_everything_dropped_has_sane_bounds() {
    let fig = format!("{HDR}2 1 0 1 0 7 50 -1 -1 0.000 0 0 -1 0 0 2\n\t 0 0 600 600\n");
    let out = String::from_utf8(
        run_with("eps", fig.as_bytes(), None, &[('K', None), ('D', Some("+100"))], false)
            .unwrap()
            .0
            .into_bytes(),
    )
    .unwrap();
    let line = out.lines().find(|l| l.starts_with("%%BoundingBox:")).unwrap();
    let v: Vec<i64> = line.split_whitespace().skip(1).map(|x| x.parse().unwrap()).collect();
    assert!(v[2] >= v[0] && v[3] >= v[1] && v[2] < 1000, "{line}");
    let svg = run_with("svg", fig.as_bytes(), None, &[('K', None), ('D', Some("+100"))], false)
        .unwrap()
        .0;
    assert!(!svg.contains("width=\"-"), "{}", &svg[..svg.len().min(600)]);
}

/// FX8: a negative `-b` larger than half the figure is an error in every
/// language (EPS and PDF wrote a page of 1 x 1 point); a smaller one cuts.
#[test]
fn a_border_that_leaves_nothing_is_refused() {
    let fig = format!("{HDR}2 2 0 1 0 7 50 -1 20 0.000 0 0 -1 0 0 5\n\t0 0 1200 0 1200 1200 0 1200 0 0\n");
    for lang in ["eps", "pdf", "png"] {
        let e = run_with(lang, fig.as_bytes(), None, &[('b', Some("-1000"))], false);
        let msg = e.err().unwrap_or_default();
        assert!(msg.contains("leaves nothing"), "{lang}: {msg}");
        assert!(
            run_with(lang, fig.as_bytes(), None, &[('b', Some("-10"))], false).is_ok(),
            "{lang}"
        );
    }
}
