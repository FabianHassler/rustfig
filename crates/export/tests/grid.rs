#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! fig2dev's `-G` grid (genps.c `genps_grid`, fig2dev.c `get_args`): drawn
//! by PDF and the bitmap languages, not by SVG.

use rustfig_export::{convert, drivers, read::readfp_fig, Ctx};

const FIG: &str = "#FIG 3.2\nLandscape\nFlush left\nInches\nLetter\n100.00\nSingle\n-2\n1200 2\n2 2 0 1 0 7 50 -1 -1 0.000 0 0 -1 0 0 5\n\t 1200 1200 3600 1200 3600 2400 1200 2400 1200 1200\n";

/// The output and fig2dev's messages.
fn run(lang: &str, grid: Option<&str>) -> (Vec<u8>, Vec<String>) {
    let mut ctx = Ctx {
        lang: lang.into(),
        ..Ctx::default()
    };
    let mut dev = drivers::driver(lang).unwrap();
    if let Some(g) = grid {
        assert!(!ctx.general_option('G', Some(g)).unwrap());
        dev.option(&mut ctx, 'G', Some(g)).unwrap();
    }
    ctx.font_size *= ctx.fontmag;
    let objects = readfp_fig(&mut ctx, FIG.as_bytes()).unwrap();
    let out = convert(&mut ctx, dev.as_mut(), &objects).unwrap().output;
    // Without the clock: two runs a second apart must compare equal.
    let dated = |l: &[u8]| l.starts_with(b"%%CreationDate") || l.windows(14).any(|w| w == b"CreationDate (");
    let out = out
        .split(|&b| b == b'\n')
        .filter(|l| !dated(l))
        .collect::<Vec<_>>()
        .join(&b'\n');
    (out, std::mem::take(&mut ctx.messages))
}

/// The gray pixels of a PNG (the grid's color, 50 % gray) and the image's
/// width and height.
fn gray_pixels(png: &[u8]) -> (Vec<(u32, u32)>, u32, u32) {
    let img = image::load_from_memory(png).unwrap().to_rgb8();
    let gray = img
        .enumerate_pixels()
        .filter(|(_, _, p)| p.0.iter().all(|&c| (100..=160).contains(&c)))
        .map(|(x, y, _)| (x, y))
        .collect();
    (gray, img.width(), img.height())
}

#[test]
fn drawn_where_genps_draws_it() {
    for lang in ["pdf", "pdftex", "png", "jpeg", "tiff"] {
        let (plain, _) = run(lang, None);
        let (grid, msgs) = run(lang, Some("0.25:1"));
        assert_ne!(plain, grid, "{lang}");
        assert!(msgs.is_empty(), "{lang}: {msgs:?}");
    }
    assert_eq!(run("svg", None).0, run("svg", Some("0.25:1")).0, "svg");
}

#[test]
fn grid_covers_the_figure_box() {
    let (plain, _) = run("png", None);
    assert!(gray_pixels(&plain).0.is_empty());
    let (g, _) = run("png", Some("0.5:1"));
    // Lines every 0.5 inch over the figure's 2 by 1 inch: gray reaches all
    // four quarters of the image.
    let (gray, w, h) = gray_pixels(&g);
    for (qx, qy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
        assert!(
            gray.iter().any(|&(x, y)| x * 2 / w == qx && y * 2 / h == qy),
            "quarter ({qx}, {qy})"
        );
    }
}

#[test]
fn units() {
    // "i" and "in" are inches; "inch" never sets C's multiplier: no grid.
    let base = run("pdf", None).0;
    for (spec, drawn) in [
        ("1", true),
        ("1i", true),
        ("1in", true),
        ("1inch", false),
        ("1:2in", true),
        ("5mm:1cm", true),
        ("0.5ft", true),
        ("0.01m", true),
        ("1/4:1", true),
        ("0:1", true),
        ("1:0", true),
        ("0", false),
        ("0:0", false),
        ("-1", false),
    ] {
        let (o, _) = run("pdf", Some(spec));
        assert_eq!(o != base, drawn, "-G {spec}");
    }
}

#[test]
fn bad_specs_warn_and_draw_nothing() {
    let base = run("pdf", None).0;
    for spec in ["1xyz", "abc", "1:2furlong", "", ":"] {
        let (o, msgs) = run("pdf", Some(spec));
        assert_eq!(o, base, "-G {spec:?}");
        assert!(
            msgs.iter().any(|m| m.contains("Can't parse grid spec")),
            "-G {spec:?}: {msgs:?}"
        );
    }
}

#[test]
fn hostile_spacings_do_not_hang() {
    for spec in [
        "1e-30",
        "0.000001",
        "1e38",
        "1e400",
        "nan",
        "inf",
        "1/1e-30",
        "1e-30:1e-30m",
    ] {
        for lang in ["pdf", "png"] {
            let _ = run(lang, Some(spec));
        }
    }
    // Too fine for the figure: no grid, one message.
    let (o, msgs) = run("pdf", Some("0.00001"));
    assert_eq!(o, run("pdf", None).0);
    assert!(msgs.iter().any(|m| m.contains("grid spacing is too small")), "{msgs:?}");
}
