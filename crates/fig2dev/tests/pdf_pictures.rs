#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! PDF and EPS files as picture objects: a PDF page stays a vector picture
//! in PDF output (a Form XObject), becomes EPS in PostScript output (C's
//! `pdftops`), is rendered in the bitmap languages; EPS files go through
//! ghostscript where it is installed. `rich.pdf` (text, a dashed curve, a
//! sampled image, clips) and `shade.pdf` (an axial shading) were written for
//! these tests with ghostscript's `pdfwrite` from `rich.eps` and a `shfill`
//! program; `radial.pdf` (a radial shading by `sh` with a stitched function,
//! and a shading pattern fill) and `trans.pdf` (a half-transparent fill,
//! which PostScript can't draw) by hand; `enc.pdf` (AES-256), `enc-rc4.pdf`
//! (RC4-128) and `locked.pdf` (user password `user`) are `rich.pdf`
//! encrypted with qpdf. `tiling.pdf` (a colored tiling pattern with an
//! inline image in its cell, as fill and stroke, and an uncolored one),
//! `mesh.pdf` (a triangle mesh and a Coons patch mesh), `func.pdf` (a
//! function-based shading), `alpha.pdf` (an image with a binary soft mask
//! and a fill with opacity 0) and `cmyk.pdf` (CMYK fill and stroke) were
//! written by hand (FD2); ghostscript draws each as it draws the EPS
//! fig2dev makes of it.

use fig2dev::util::pdfpic::PdfPicture;
use fig2dev::{convert, drivers, read::readfp_fig, Ctx};
use std::path::PathBuf;

fn fixtures() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/pdf_pictures")
}

fn fig(file: &str, flipped: u8) -> String {
    format!(
        "#FIG 3.2\nLandscape\nCenter\nInches\nLetter\n100.00\nSingle\n-2\n1200 2\n\
2 5 0 1 0 -1 50 -1 -1 0.000 0 0 -1 0 0 5\n\t {flipped} {file}\n\t 1200 1200 3600 1200 3600 3600 1200 3600 1200 1200\n"
    )
}

/// (output bytes, messages)
fn run(lang: &str, file: &str, flipped: u8) -> (Vec<u8>, Vec<String>) {
    let mut ctx = Ctx {
        lang: lang.into(),
        dir: Some(fixtures()),
        ..Ctx::default()
    };
    ctx.font_size *= ctx.fontmag;
    let mut dev = drivers::driver(lang).unwrap();
    let objects = readfp_fig(&mut ctx, fig(file, flipped).as_bytes())
        .map_err(|_| "read")
        .unwrap();
    let out = convert(&mut ctx, dev.as_mut(), &objects).unwrap().output;
    (out, ctx.messages)
}

fn text(b: &[u8]) -> String {
    String::from_utf8_lossy(b).into_owned()
}

/// The pixel (x, y) of a rendering of `pdf`, as RGBA.
fn render(pdf: Vec<u8>, w: u32, h: u32) -> impl Fn(u32, u32) -> [u8; 4] {
    let img = PdfPicture::open(pdf).expect("a PDF").render(w, h).expect("renders");
    move |x, y| {
        let i = ((y * img.width + x) * 4) as usize;
        [img.rgba[i], img.rgba[i + 1], img.rgba[i + 2], img.rgba[i + 3]]
    }
}

#[test]
fn pdf_picture_stays_a_vector_in_pdf_output() {
    let (pdf, msgs) = run("pdf", "rich.pdf", 0);
    assert!(msgs.is_empty(), "{msgs:?}");
    let t = text(&pdf);
    assert!(t.contains("/Subtype /Form"), "the page is a Form XObject");
    assert!(t.contains("Pdf0"));
    // the output is a PDF of its own: the picture's background is there
    let at = render(pdf, 100, 100);
    // the figure is the picture's box (2 in = 144 pt) at 100 px: its light
    // blue ground covers the box
    let px = at(50, 50);
    assert!(px[3] > 0 && px[2] > 200, "{px:?}");
}

#[test]
fn pdf_picture_in_postscript_is_converted_to_eps() {
    let (ps, msgs) = run("eps", "rich.pdf", 0);
    assert!(msgs.is_empty(), "{msgs:?}");
    let t = text(&ps);
    assert!(t.contains("%%BeginDocument: rich.pdf"));
    assert!(t.contains("%%BoundingBox: 0 0 200 150"));
    assert!(t.contains("curveto") && t.contains("setdash") && t.contains("colorimage"));
}

#[test]
fn an_axial_shading_stays_a_vector_in_postscript() {
    let (ps, msgs) = run("eps", "shade.pdf", 0);
    assert!(msgs.is_empty(), "{msgs:?}");
    let t = text(&ps);
    assert!(t.contains("%%LanguageLevel: 3"));
    assert!(t.contains("/ShadingType 2") && t.contains("shfill"));
    assert!(!t.contains("colorimage"), "not drawn as an image");
}

#[test]
fn radial_shadings_and_shading_patterns_stay_vectors_in_postscript() {
    let (ps, msgs) = run("eps", "radial.pdf", 0);
    assert!(msgs.is_empty(), "{msgs:?}");
    let t = text(&ps);
    // the `sh` operator (radial, with a stitched function and an
    // extension) and a pattern fill (axial)
    assert!(t.contains("/ShadingType 3") && t.contains("/Coords [100 75 0 100 75 70]"));
    assert!(t.contains("/Extend [false true]"));
    assert!(t.contains("/ShadingType 2") && t.contains("/Extend [true true]"));
    assert_eq!(t.matches("shfill").count(), 2);
    assert!(!t.contains("colorimage"));
}

#[test]
fn transparency_still_makes_postscript_draw_the_page_as_an_image_with_a_message() {
    let (ps, msgs) = run("eps", "trans.pdf", 0);
    assert_eq!(msgs.len(), 1, "{msgs:?}");
    assert!(msgs[0].contains("trans.pdf") && msgs[0].contains("image"));
    assert!(text(&ps).contains("colorimage"));
}

#[test]
fn tiling_patterns_stay_vectors_in_postscript() {
    let (ps, msgs) = run("eps", "tiling.pdf", 0);
    assert!(msgs.is_empty(), "{msgs:?}");
    let t = text(&ps);
    // the colored pattern as fill and as stroke, the uncolored one
    assert_eq!(t.matches("makepattern setpattern").count(), 3);
    assert!(t.contains("/PatternType 1 /PaintType 1 /TilingType 1 /BBox [0 0 25 25] /XStep 25 /YStep 25"));
    // the uncolored pattern's cell drawn in its color (0 0.6 0)
    assert!(t.contains("0 0.6 0 setrgbcolor"));
    // the cell's inline image is a string: a PaintProc can't read the file
    assert!(t.contains("{<\nff8000"), "{t}");
    assert!(!t.contains("%%LanguageLevel: 3"));
}

#[test]
fn mesh_and_function_shadings_stay_vectors_in_postscript() {
    let (ps, msgs) = run("eps", "mesh.pdf", 0);
    assert!(msgs.is_empty(), "{msgs:?}");
    let t = text(&ps);
    assert!(t.contains("%%LanguageLevel: 3"));
    assert!(t.contains("<< /ShadingType 4 /ColorSpace /DeviceRGB\n/DataSource ["));
    assert!(t.contains("<< /ShadingType 6 /ColorSpace /DeviceRGB\n/DataSource ["));
    assert_eq!(t.matches("shfill").count(), 2);
    assert!(!t.contains("colorimage"));
    let (ps, msgs) = run("eps", "func.pdf", 0);
    assert!(msgs.is_empty(), "{msgs:?}");
    let t = text(&ps);
    assert!(t.contains("<< /ShadingType 1 /ColorSpace /DeviceRGB /Domain [0 1 0 1] /Matrix [180 0 0 130 10 10]"));
    assert!(t.contains("/Size [64 64]") && t.contains("shfill"));
}

#[test]
fn binary_alpha_is_a_masked_image_and_opacity_zero_draws_nothing_in_postscript() {
    let (ps, msgs) = run("eps", "alpha.pdf", 0);
    assert!(msgs.is_empty(), "{msgs:?}");
    let t = text(&ps);
    assert!(t.contains("<< /ImageType 3 /InterleaveType 1"));
    assert!(t.contains("%%LanguageLevel: 3"));
    // the red fill with opacity 0 is left out
    assert!(!t.contains("1 0 0 setrgbcolor"));
    assert!(!t.contains("colorimage"));
}

/// The decompressed streams of a PDF file, concatenated.
fn inflated_streams(pdf: &[u8]) -> String {
    let mut out = String::new();
    let mut rest = pdf;
    while let Some(i) = rest.windows(7).position(|w| w == b"stream\n") {
        rest = &rest[i + 7..];
        let end = rest.windows(9).position(|w| w == b"endstream").unwrap_or(rest.len());
        let data = rest[..end].strip_suffix(b"\n").unwrap_or(&rest[..end]);
        match miniz_oxide::inflate::decompress_to_vec_zlib(data) {
            Ok(d) => out.push_str(&String::from_utf8_lossy(&d)),
            Err(_) => out.push_str(&String::from_utf8_lossy(data)),
        }
        rest = rest.get(end + 9..).unwrap_or_default();
    }
    out
}

#[test]
fn cmyk_is_kept_in_pdf_output() {
    let (pdf, msgs) = run("pdf", "cmyk.pdf", 0);
    assert!(msgs.is_empty(), "{msgs:?}");
    let t = inflated_streams(&pdf);
    assert!(t.contains("0.1 0.2 0.9 0 k") && t.contains("0 1 0 0 K"), "{t}");
}

#[test]
fn encrypted_pdfs_with_an_empty_user_password_are_read() {
    // AES-256 and RC4-128 (made with qpdf from rich.pdf)
    for file in ["enc.pdf", "enc-rc4.pdf"] {
        let data = std::fs::read(fixtures().join(file)).unwrap();
        assert!(PdfPicture::open(data).is_some(), "{file}");
        let (ps, msgs) = run("eps", file, 0);
        assert!(msgs.is_empty(), "{file}: {msgs:?}");
        let t = text(&ps);
        assert!(t.contains("curveto") && t.contains("setdash"), "{file}");
        let (pdf, msgs) = run("pdf", file, 0);
        assert!(msgs.is_empty(), "{file}: {msgs:?}");
        assert!(text(&pdf).contains("/Subtype /Form"), "{file}");
        let px = render(pdf, 100, 100)(50, 50);
        assert!(px[3] > 0 && px[2] > 200, "{file}: {px:?}");
        let (png, _) = run("png", file, 0);
        let img = image::load_from_memory(&png).unwrap().to_rgba8();
        let p = img.get_pixel(img.width() / 2, img.height() / 2).0;
        assert!(p[2] > 200 && p[0] < 250, "{file}: {p:?}");
    }
}

#[test]
fn a_pdf_that_needs_a_password_is_left_out_with_a_message() {
    let data = std::fs::read(fixtures().join("locked.pdf")).unwrap();
    assert!(PdfPicture::open(data.clone()).is_none());
    assert!(PdfPicture::needs_password(&data));
    assert!(!PdfPicture::needs_password(
        &std::fs::read(fixtures().join("enc.pdf")).unwrap()
    ));
    let (pdf, msgs) = run("pdf", "locked.pdf", 0);
    assert_eq!(msgs.len(), 1, "{msgs:?}");
    assert!(
        msgs[0].contains("locked.pdf") && msgs[0].contains("password"),
        "{msgs:?}"
    );
    assert!(pdf.starts_with(b"%PDF-"));
    assert!(!text(&pdf).contains("/Subtype /Form"));
}

#[test]
fn pdf_picture_is_drawn_in_bitmaps() {
    let (png, msgs) = run("png", "rich.pdf", 0);
    assert!(msgs.is_empty(), "{msgs:?}");
    let img = image::load_from_memory(&png).unwrap().to_rgba8();
    // the light blue ground of the page fills the middle of the box
    let p = img.get_pixel(img.width() / 2, img.height() / 2).0;
    assert!(p[2] > 200 && p[0] < 250, "{p:?}");
    // and a flipped picture is drawn too
    let (png2, _) = run("png", "rich.pdf", 1);
    assert_ne!(png, png2);
}

#[test]
fn svg_still_links_the_file() {
    let (svg, _) = run("svg", "rich.pdf", 0);
    assert!(text(&svg).contains("<image xlink:href=\"file:rich.pdf\""));
}

#[test]
fn eps_in_postscript_is_copied_as_before() {
    let (ps, msgs) = run("eps", "rich.eps", 0);
    assert!(msgs.is_empty(), "{msgs:?}");
    assert!(text(&ps).contains("%%BeginDocument: rich.eps"));
}

#[test]
fn eps_in_pdf_and_bitmaps_goes_through_ghostscript_when_installed() {
    let (pdf, msgs) = run("pdf", "rich.eps", 0);
    if fig2dev::util::gs::find().is_none() {
        assert!(!text(&pdf).contains("/Subtype /Form"));
        return;
    }
    assert!(msgs.is_empty(), "{msgs:?}");
    assert!(text(&pdf).contains("/Subtype /Form"));
    let (png, _) = run("png", "rich.eps", 0);
    let img = image::load_from_memory(&png).unwrap().to_rgba8();
    let p = img.get_pixel(img.width() / 2, img.height() / 2).0;
    assert!(p[2] > 200 && p[0] < 250, "{p:?}");
}

#[test]
fn a_page_that_is_not_a_pdf_leaves_the_picture_out() {
    let dir = std::env::temp_dir().join(format!("pdfpic-bad-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("bad.pdf"), b"%PDF-1.4\nthis is not a PDF\n").unwrap();
    let mut ctx = Ctx {
        lang: "pdf".into(),
        dir: Some(dir.clone()),
        ..Ctx::default()
    };
    ctx.font_size *= ctx.fontmag;
    let mut dev = drivers::driver("pdf").unwrap();
    let objects = readfp_fig(&mut ctx, fig("bad.pdf", 0).as_bytes())
        .map_err(|_| "read")
        .unwrap();
    let out = convert(&mut ctx, dev.as_mut(), &objects).unwrap().output;
    std::fs::remove_dir_all(&dir).ok();
    assert!(out.starts_with(b"%PDF-"));
    assert!(!text(&out).contains("/Subtype /Form"));
}

/// Hostile files: the PDF crates must give `None` or a picture, never
/// bring the program down.
#[test]
fn mutated_pdfs_never_panic() {
    for file in [
        "radial.pdf",
        "enc.pdf",
        "tiling.pdf",
        "mesh.pdf",
        "func.pdf",
        "alpha.pdf",
    ] {
        mutate_and_convert(&std::fs::read(fixtures().join(file)).unwrap(), 100);
    }
    let original = std::fs::read(fixtures().join("rich.pdf")).unwrap();
    mutate_and_convert(&original, 400);
    // sizes that make no sense
    let p = PdfPicture::open(original).unwrap();
    assert!(p.render(0, 5).is_none());
    assert!(p.render(1_000_000, 1_000_000).is_none());
}

fn mutate_and_convert(original: &[u8], rounds: usize) {
    let mut seed = 0x9e3779b97f4a7c15u64;
    let mut next = move || {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (seed >> 33) as usize
    };
    for _ in 0..rounds {
        let mut f = original.to_vec();
        for _ in 0..1 + next() % 6 {
            let i = next() % f.len();
            match next() % 3 {
                0 => f[i] = next() as u8,
                1 => f.truncate(i.max(8)),
                _ => {
                    f.remove(i);
                }
            }
        }
        if let Some(p) = PdfPicture::open(f) {
            let _ = p.to_eps();
            let _ = p.render(20, 20);
            let _ = p.xobject(10);
        }
    }
}

/// A JPEG picture is carried as it is in PDF output (DCTDecode), where it
/// was decoded pixels before.
#[test]
fn jpeg_in_pdf_keeps_its_data() {
    let dir = std::env::temp_dir().join(format!("pdfpic-jpg-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let px: Vec<u8> = (0..16 * 16 * 3).map(|i| (i * 7 % 256) as u8).collect();
    let mut jpg = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpg, 80)
        .encode(&px, 16, 16, image::ExtendedColorType::Rgb8)
        .unwrap();
    std::fs::write(dir.join("p.jpg"), &jpg).unwrap();
    let mut ctx = Ctx {
        lang: "pdf".into(),
        dir: Some(dir.clone()),
        ..Ctx::default()
    };
    ctx.font_size *= ctx.fontmag;
    let mut dev = drivers::driver("pdf").unwrap();
    let objects = readfp_fig(&mut ctx, fig("p.jpg", 0).as_bytes())
        .map_err(|_| "read")
        .unwrap();
    let out = convert(&mut ctx, dev.as_mut(), &objects).unwrap().output;
    std::fs::remove_dir_all(&dir).ok();
    assert!(text(&out).contains("/DCTDecode"));
    assert!(
        out.windows(jpg.len()).any(|w| w == jpg.as_slice()),
        "the file's bytes are in the PDF"
    );
}

/// RustFig's SVG export (the scene writer) of a figure with the picture.
fn scene_svg(file: &str, flipped: u8) -> String {
    use fig2dev::scene::build::{build, TextOptions};
    let mut ctx = Ctx {
        dir: Some(fixtures()),
        ..Ctx::default()
    };
    let objects = readfp_fig(&mut ctx, fig(file, flipped).as_bytes())
        .map_err(|_| "read")
        .unwrap();
    let (scene, _) = build(&mut ctx, &objects, TextOptions::default());
    let bounds = fig2dev::scene::output::export_bounds(&scene, 0.0);
    fig2dev::scene::svg::to_svg(&scene, &bounds, 1.0, None)
}

/// The numbers of the first `<g transform="matrix(...)">` of the picture.
fn picture_matrix(svg: &str) -> [f64; 6] {
    let at = svg.find("<g transform=\"matrix(").expect("a picture group") + "<g transform=\"matrix(".len();
    let end = at + svg[at..].find(')').unwrap();
    let v: Vec<f64> = svg[at..end].split(' ').map(|x| x.parse().unwrap()).collect();
    v.try_into().unwrap()
}

#[test]
fn scene_svg_draws_pdf_pictures_as_vectors() {
    let t = scene_svg("rich.pdf", 0);
    // the page (200 x 150 pt) onto the 2400 x 2400 box at (1200, 1200)
    let m = picture_matrix(&t);
    let at = |x: f64, y: f64| (m[0] * x + m[2] * y + m[4], m[1] * x + m[3] * y + m[5]);
    let close = |a: (f64, f64), b: (f64, f64)| (a.0 - b.0).abs() < 0.01 && (a.1 - b.1).abs() < 0.01;
    assert!(close(at(0.0, 0.0), (1200.0, 1200.0)), "{m:?}");
    assert!(close(at(200.0, 150.0), (3600.0, 3600.0)), "{m:?}");
    assert!(t.contains("id=\"pdf1_page\""));
    // glyph outlines and the curve are paths, the dashes a stroke style
    assert!(t.matches("<path ").count() > 10, "{}", t.matches("<path ").count());
    assert!(t.contains("stroke-dasharray") && t.contains("clip-path=\"url(#pdf1_c"));
    // the sampled image is embedded, the page is not one image
    assert_eq!(t.matches("<image ").count(), 1);
    assert!(t.contains("data:image/png;base64,"));
    assert_eq!(t.matches("<g").count(), t.matches("</g>").count(), "balanced groups");
}

#[test]
fn scene_svg_flipped_pdf_picture_swaps_the_axes() {
    let m = picture_matrix(&scene_svg("rich.pdf", 1));
    // flipped: the page's x runs down the box, its y across
    assert!(
        m[0].abs() < 1e-9 && m[3].abs() < 1e-9 && m[1] > 0.0 && m[2] > 0.0,
        "{m:?}"
    );
    assert_eq!((m[4], m[5]), (1200.0, 1200.0));
}

#[test]
fn scene_svg_gradients_and_fallback() {
    let t = scene_svg("shade.pdf", 0);
    assert!(t.contains("<linearGradient") && t.contains("<stop ") && !t.contains("<image "));
    let t = scene_svg("radial.pdf", 0);
    // the `sh` shading doesn't extend at one end: the page is one image
    assert!(t.contains("<image ") && !t.contains("Gradient"));
    let t = scene_svg("trans.pdf", 0);
    assert!(t.contains("fill-opacity") || t.contains("<image "));
}
