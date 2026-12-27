#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! PDF text in the PostScript fonts outside the standard 14 (AvantGarde,
//! Bookman, Helvetica Narrow, New Century Schoolbook, Palatino, Zapf
//! Chancery): the face figbase draws them with is embedded, as C's PDF
//! (through ghostscript) embeds the URW clones. With the built-in fonts the
//! face lacks bold and slant, which the PDF adds as the raster does.

use rustfig_export::{convert, drivers, read::readfp_fig, Ctx};

/// AvantGarde-Book (4), AvantGarde-BookOblique (5), Bookman-Demi (10),
/// ZapfChancery-MediumItalic (33) and Times-Roman (0).
const FIG: &str = "#FIG 3.2\nLandscape\nCenter\nInches\nLetter\n100.00\nSingle\n-2\n1200 2\n\
4 0 0 50 -1 4 12 0.0000 4 150 600 1200 1200 Avant\\001\n\
4 0 0 50 -1 5 12 0.0000 4 150 600 1200 1500 Oblique\\001\n\
4 1 0 50 -1 10 12 0.0000 4 150 600 1200 1800 Demi\\001\n\
4 0 0 50 -1 33 12 0.0000 4 150 600 1200 2100 Chancery\\001\n\
4 0 0 50 -1 0 12 0.0000 4 150 600 1200 2400 Times\\001\n";

fn pdf() -> Vec<u8> {
    rustfig_base::text::set_builtin_fonts(true);
    let mut ctx = Ctx {
        lang: "pdf".into(),
        ..Ctx::default()
    };
    ctx.font_size *= ctx.fontmag;
    let mut dev = drivers::driver("pdf").unwrap();
    let objects = readfp_fig(&mut ctx, FIG.as_bytes()).map_err(|_| "read").unwrap();
    convert(&mut ctx, dev.as_mut(), &objects).unwrap().output
}

/// The PDF with its Flate streams inflated.
fn inflated(pdf: &[u8]) -> String {
    let mut out = String::from_utf8_lossy(pdf).into_owned();
    let mut rest = pdf;
    while let Some(i) = rest.windows(7).position(|w| w == b"stream\n") {
        let body = &rest[i + 7..];
        let Some(j) = body.windows(9).position(|w| w == b"endstream") else {
            break;
        };
        if let Ok(d) = miniz_oxide::inflate::decompress_to_vec_zlib(&body[..j]) {
            out.push_str(&String::from_utf8_lossy(&d));
        }
        rest = &body[j + 9..];
    }
    out
}

#[test]
fn fonts_outside_the_standard_14_are_embedded() {
    let pdf = pdf();
    let s = inflated(&pdf);
    // Only Times is named without being embedded.
    let base: Vec<&str> = s
        .split("/BaseFont /")
        .skip(1)
        .filter_map(|r| r.split_whitespace().next())
        .collect();
    assert!(base.contains(&"Times-Roman"), "{base:?}");
    assert!(!base.iter().any(|b| b.starts_with("Helvetica")), "{base:?}");
    // The built-in face (TrueType) is embedded as a subset, with ToUnicode.
    assert!(s.contains("/FontFile2"), "no embedded TrueType font");
    assert!(s.contains("/ToUnicode"));
    assert!(base.iter().any(|b| b.len() > 7 && b.as_bytes()[6] == b'+'), "{base:?}");
}

#[test]
fn missing_bold_and_slant_are_synthesized() {
    let s = inflated(&pdf());
    // Bookman-Demi: fill and stroke; restored afterwards.
    assert!(s.contains("2 Tr"), "no synthetic bold");
    // AvantGarde-BookOblique: the text matrix skews by 0.2.
    assert!(s.contains("1 0 0.2 1 "), "no synthetic slant");
}
