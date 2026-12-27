//! PDF files as picture objects: the first page of the file, kept as a
//! vector picture.
//!
//! fig2dev's C program has no PDF reader of its own: `genps.c` has
//! `pdftops` (readeps.c) turn the file into EPS, and the PDF and bitmap
//! languages get the result through ghostscript. Here the file is read with
//! the `hayro` crates (pure Rust, no unsafe code):
//!
//! - [`PdfPicture::xobject`]: the page as a Form XObject for the PDF writer
//!   (`hayro-write`; stays vector, fonts and images are copied);
//! - [`PdfPicture::render`]: the page as pixels for the bitmap languages
//!   and the canvas;
//! - [`PdfPicture::to_eps`]: the page as EPS for the PostScript writers
//!   (the `pdftops` step of C; see [`super::pdfps`]);
//! - [`PdfPicture::to_svg`]: the page as SVG markup (see [`super::pdfsvg`]).
//!
//! Every call into the PDF crates is guarded: a hostile file gives `None`,
//! never a panic (on wasm a panic aborts, so the crates must not panic
//! there; the guard is the extra line of defense on native).
//
// Ported from fig2dev dev/readeps.c (`read_pdf`, `pdftops`) (xfig license,
// see LICENSE-xfig); the page box comes from the PDF reader instead of
// scanning for `/MediaBox` or running ghostscript.

use hayro::hayro_interpret::InterpreterSettings;
use hayro::hayro_syntax::{DecryptionError, LoadPdfError, Pdf};
use hayro::{PixmapSettings, RenderCache, RenderSettings};
use hayro_write::pdf_writer::{Chunk, Ref};
use hayro_write::{ChunkSettings, ExtractionQuery};
use rustfig_base::image::RasterImage;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::{Arc, OnceLock};

/// Largest edge of a rendered page, in pixels (the pixmap's size is a
/// `u16`).
pub const MAX_RENDER_EDGE: u32 = 16_000;
/// Largest rendered page, in pixels.
pub const MAX_RENDER_PIXELS: u64 = 1 << 27;

/// The most calls into a device one page may make (paths, clips, glyph runs, images, groups): a
/// dense map has a million; a file whose forms call forms a thousand times over, to the nesting
/// limit of 50, has more than the universe can count.
pub const MAX_PAGE_OPS: u64 = 5_000_000;
/// The longest the check of a page's operations may take (not on wasm, which has no clock).
#[cfg(not(target_arch = "wasm32"))]
pub const MAX_PAGE_SECONDS: u64 = 20;
/// Largest image a PDF page's converters decode, in pixels.
pub const MAX_PAGE_IMAGE_PIXELS: usize = 1 << 25;

/// A dash array PostScript and SVG accept: finite, not negative, not all zero (`setdash` gives a
/// `rangecheck` for the others; they mean a solid line).
pub(crate) fn dash_ok(dash: &[f32]) -> bool {
    !dash.is_empty() && dash.iter().all(|d| d.is_finite() && *d >= 0.0) && dash.iter().any(|d| *d > 0.0)
}

/// A number as PostScript and SVG write it: no more than four decimals, no exponent, and
/// bounded (PostScript reals reach 1e38, but nothing on a page needs more than 1e9).
pub(crate) fn num(v: f64) -> String {
    if !v.is_finite() {
        return "0".into();
    }
    let r = (v.clamp(-1.0e9, 1.0e9) * 10000.0).round() / 10000.0;
    if r == 0.0 {
        "0".into()
    } else {
        format!("{r}")
    }
}

/// Run `f`, turning a panic of the PDF crates into `None`.
pub(crate) fn guarded<T>(f: impl FnOnce() -> Option<T>) -> Option<T> {
    catch_unwind(AssertUnwindSafe(f)).ok().flatten()
}

/// The first page of a PDF file.
#[derive(Clone)]
pub struct PdfPicture {
    data: Arc<Vec<u8>>,
    /// The page of the file (0 for a picture file; one page of a shared
    /// file for TeX's typeset texts, whose pages share their fonts).
    page: usize,
    /// A hash of the file, to tell pictures apart.
    id: u64,
    /// The page's size in points (rotation and crop box applied).
    width: f64,
    height: f64,
    /// Rendered in gray (fig2dev's `-N`); the file is the same.
    gray: bool,
    /// Whether the page's operations are within [`MAX_PAGE_OPS`] (found out once, shared by the
    /// copies of the picture).
    in_budget: Arc<OnceLock<bool>>,
}

impl std::fmt::Debug for PdfPicture {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "PdfPicture({} bytes, {} x {} pt)",
            self.data.len(),
            self.width,
            self.height
        )
    }
}

impl PartialEq for PdfPicture {
    fn eq(&self, other: &Self) -> bool {
        self.page == other.page && (Arc::ptr_eq(&self.data, &other.data) || self.data == other.data)
    }
}

impl PdfPicture {
    /// Reads `data` as a PDF file; `None` when it is not one the PDF
    /// reader can open or its first page has no usable size.
    pub fn open(data: Vec<u8>) -> Option<PdfPicture> {
        PdfPicture::open_page(Arc::new(data), 0)
    }

    /// Page `page` (from 0) of the PDF file `data`, which several pictures
    /// may share: the PDF writer then copies the objects they have in
    /// common (fonts) once.
    pub fn open_page(data: Arc<Vec<u8>>, page: usize) -> Option<PdfPicture> {
        if data.len() > super::readpics::MAX_PICFILE_BYTES {
            return None;
        }
        let (width, height) = guarded(|| {
            let pdf = Pdf::new(data.clone()).ok()?;
            let page = pdf.pages().get(page)?;
            let (w, h) = page.render_dimensions();
            let (w, h) = (f64::from(w), f64::from(h));
            (w.is_finite() && h.is_finite() && w >= 1.0 && h >= 1.0 && w <= 1.0e6 && h <= 1.0e6).then_some((w, h))
        })?;
        let mut h = std::collections::hash_map::DefaultHasher::new();
        std::hash::Hash::hash(&*data, &mut h);
        std::hash::Hash::hash(&page, &mut h);
        let id = std::hash::Hasher::finish(&h);
        Some(PdfPicture {
            data,
            page,
            id,
            width,
            height,
            gray: false,
            in_budget: Arc::new(OnceLock::new()),
        })
    }

    /// `data` is a PDF file encrypted with a user password (one that
    /// can't be read without it; an empty password is tried).
    pub fn needs_password(data: &[u8]) -> bool {
        guarded(|| {
            let err = Pdf::new(Arc::new(data.to_vec())).err()?;
            matches!(err, LoadPdfError::Decryption(DecryptionError::PasswordProtected)).then_some(())
        })
        .is_some()
    }

    /// The same page, rendered in gray levels (`-N`).
    pub fn grayed(&self) -> PdfPicture {
        PdfPicture {
            gray: true,
            id: self.id ^ 0x6772_6179,
            ..self.clone()
        }
    }

    /// Whether the picture is rendered in gray levels (`-N`).
    pub(crate) fn is_gray(&self) -> bool {
        self.gray
    }

    /// The page's size in points.
    pub fn size(&self) -> (f64, f64) {
        (self.width, self.height)
    }

    /// A hash of the file's bytes (equal files, equal ids).
    pub fn id(&self) -> u64 {
        self.id
    }

    /// The file's bytes.
    pub fn data(&self) -> &[u8] {
        &self.data
    }

    /// The page of the file this picture is.
    pub fn page(&self) -> usize {
        self.page
    }

    /// Whether `other` is a page of the same file in memory.
    pub fn shares_file(&self, other: &PdfPicture) -> bool {
        Arc::ptr_eq(&self.data, &other.data)
    }

    /// Runs `f` on the parsed file.
    pub(crate) fn with_pdf<T>(&self, f: impl FnOnce(&Pdf) -> Option<T>) -> Option<T> {
        guarded(|| {
            let pdf = Pdf::new(self.data.clone()).ok()?;
            f(&pdf)
        })
    }

    /// Runs `f` on the parsed file if the page draws within [`MAX_PAGE_OPS`] operations: what
    /// renders or converts it would take forever otherwise.
    pub(crate) fn with_page<T>(&self, f: impl FnOnce(&Pdf) -> Option<T>) -> Option<T> {
        if !*self.in_budget.get_or_init(|| self.count_ops(MAX_PAGE_OPS)) {
            return None;
        }
        self.with_pdf(f)
    }

    /// Interprets the page with a device that only counts, and stops it past the budget.
    fn count_ops(&self, max_ops: u64) -> bool {
        self.with_pdf(|pdf| {
            let page = pdf.pages().get(self.page)?;
            let (w, h) = page.render_dimensions();
            let cache = hayro::hayro_interpret::InterpreterCache::new();
            let mut ctx = hayro::hayro_interpret::Context::new(
                hayro::hayro_interpret::TransformExt::to_kurbo(&page.initial_transform(false)),
                hayro::kurbo::Rect::new(0.0, 0.0, f64::from(w), f64::from(h)),
                &cache,
                page.xref(),
                InterpreterSettings::default(),
            );
            let mut counter = counting::Counter::new(max_ops);
            // The counter ends the interpretation by unwinding (see `counting`).
            hayro::hayro_interpret::interpret_page(page, &mut ctx, &mut counter);
            Some(())
        })
        .is_some()
    }

    /// The page as a Form XObject: the objects to add to the output
    /// (numbered from `first_id` on) and the number of the last one
    /// used, with the XObject's reference. Its coordinate system is the
    /// page's size with the origin at the lower left corner.
    pub fn xobject(&self, first_id: i32) -> Option<(Chunk, Ref, i32)> {
        self.with_pdf(|pdf| {
            let mut next = first_id.max(1);
            let result = hayro_write::extract(
                pdf,
                Box::new(|| {
                    let r = Ref::new(next);
                    next = next.saturating_add(1).min(i32::MAX - 1);
                    r
                }),
                ChunkSettings::default(),
                &[ExtractionQuery::new_xobject(self.page)],
            )
            .ok()?;
            let root = result.root_refs.first()?.as_ref().ok().copied()?;
            Some((result.chunk, root, next))
        })
    }

    /// Several pages of one file (see [`PdfPicture::shares_file`]) as Form
    /// XObjects in one chunk, numbered from `first_id` on: what they share
    /// (fonts) is copied once. The chunk, each page's reference in order
    /// and the next free number; `None` when they are not of one file or a
    /// page can't be copied.
    pub fn xobjects(pics: &[&PdfPicture], first_id: i32) -> Option<(Chunk, Vec<Ref>, i32)> {
        let first = pics.first()?;
        if !pics.iter().all(|p| first.shares_file(p)) {
            return None;
        }
        first.with_pdf(|pdf| {
            let mut next = first_id.max(1);
            let queries: Vec<ExtractionQuery> = pics.iter().map(|p| ExtractionQuery::new_xobject(p.page)).collect();
            let result = hayro_write::extract(
                pdf,
                Box::new(|| {
                    let r = Ref::new(next);
                    next = next.saturating_add(1).min(i32::MAX - 1);
                    r
                }),
                ChunkSettings::default(),
                &queries,
            )
            .ok()?;
            let roots: Option<Vec<Ref>> = result.root_refs.iter().map(|r| r.as_ref().ok().copied()).collect();
            Some((result.chunk, roots?, next))
        })
    }

    /// The page as `width` x `height` pixels (straight alpha, transparent
    /// where nothing is drawn); `None` when it can't be rendered or the
    /// size is out of range.
    pub fn render(&self, width: u32, height: u32) -> Option<RasterImage> {
        if width == 0
            || height == 0
            || width > MAX_RENDER_EDGE
            || height > MAX_RENDER_EDGE
            || u64::from(width) * u64::from(height) > MAX_RENDER_PIXELS
        {
            return None;
        }
        self.with_page(|pdf| {
            let page = pdf.pages().get(self.page)?;
            let (pw, ph) = page.render_dimensions();
            let settings = PixmapSettings {
                x_scale: (width as f32 + 0.999) / pw,
                y_scale: (height as f32 + 0.999) / ph,
                ..PixmapSettings::default()
            };
            let cache = RenderCache::new();
            let pm = hayro::render(
                page,
                &cache,
                &InterpreterSettings::default(),
                &RenderSettings::default(),
                &settings,
            );
            let (w, h) = (u32::from(pm.width()), u32::from(pm.height()));
            if w == 0 || h == 0 {
                return None;
            }
            let mut rgba = pm.take_rgba8(hayro::vello_cpu::peniko::ImageAlphaType::Alpha);
            if self.gray {
                for px in rgba.as_chunks_mut::<4>().0.iter_mut() {
                    // the luminance of fig2dev's `-N` colors
                    let v = (0.3 * f64::from(px[0]) + 0.59 * f64::from(px[1]) + 0.11 * f64::from(px[2])).round() as u8;
                    px[..3].fill(v);
                }
            }
            (rgba.len() == (w as usize) * (h as usize) * 4).then_some(RasterImage {
                width: w,
                height: h,
                rgba,
            })
        })
    }

    /// The page as EPS (the `pdftops` of fig2dev's C code), its bounding
    /// box `0 0 W H` with W and H the page's size rounded up; `None` when
    /// the page can't be converted.
    pub fn to_eps(&self) -> Option<super::pdfps::PdfEps> {
        super::pdfps::to_eps(self, None)
    }

    /// [`Self::to_eps`], its glyphs drawn by the procedures of `glyphs`
    /// (`RFg<n>`), which the output file defines in its prolog
    /// ([`GlyphDefs::ps_prolog`]): a glyph used by many typeset texts is
    /// written once.
    pub fn to_eps_shared(&self, glyphs: &mut GlyphDefs) -> Option<super::pdfps::PdfEps> {
        super::pdfps::to_eps(self, Some(glyphs))
    }

    /// The page as SVG markup in points (y down), vectors where it can
    /// (see [`super::pdfsvg`]); `id_prefix` starts the ids it defines.
    pub fn to_svg(&self, id_prefix: &str) -> Option<super::pdfsvg::PdfSvg> {
        super::pdfsvg::to_svg(self, id_prefix, None)
    }

    /// [`Self::to_svg`], its glyphs drawn by `<use>` of the paths of
    /// `glyphs` (ids `rfglyph<n>`), which the output file defines
    /// ([`GlyphDefs::svg_defs`]).
    pub fn to_svg_shared(&self, id_prefix: &str, glyphs: &mut GlyphDefs) -> Option<super::pdfsvg::PdfSvg> {
        super::pdfsvg::to_svg(self, id_prefix, Some(glyphs))
    }
}

/// Most glyphs one output file defines; further ones are drawn in place.
const MAX_GLYPHS: usize = 100_000;
/// Most bytes of glyph outlines one output file defines.
const MAX_GLYPH_BYTES: usize = 64 << 20;
/// Longest outline defined as one glyph, in bytes (a PostScript procedure
/// holds at most 65535 objects).
const MAX_GLYPH_LEN: usize = 64 << 10;

/// The glyph outlines of the PDF pages (typeset texts) of one output file,
/// each defined once and drawn by reference: every text of a figure used to
/// write each of its glyphs in full (about 6 KB of EPS per text). The key is
/// the outline as the format writes it (in glyph space), so the same glyph
/// of two TeX runs is one entry. Ids count from 0 in the order of first use.
#[derive(Debug, Default)]
pub struct GlyphDefs {
    ids: std::collections::HashMap<String, usize>,
    bytes: usize,
}

impl GlyphDefs {
    pub fn new() -> GlyphDefs {
        GlyphDefs::default()
    }

    /// Whether no glyph is defined.
    pub fn is_empty(&self) -> bool {
        self.ids.is_empty()
    }

    /// The id of `outline`, defined now if new; `None` when it is too long
    /// or the table is full (the caller draws it in place).
    pub(crate) fn id(&mut self, outline: String) -> Option<usize> {
        if let Some(&i) = self.ids.get(&outline) {
            return Some(i);
        }
        if outline.len() > MAX_GLYPH_LEN
            || self.ids.len() >= MAX_GLYPHS
            || self.bytes.saturating_add(outline.len()) > MAX_GLYPH_BYTES
        {
            return None;
        }
        let i = self.ids.len();
        self.bytes += outline.len();
        self.ids.insert(outline, i);
        Some(i)
    }

    /// The number of glyphs defined: a mark for [`Self::rollback`].
    pub(crate) fn mark(&self) -> usize {
        self.ids.len()
    }

    /// Forget the glyphs defined since `mark` (their page was drawn as an
    /// image after all).
    pub(crate) fn rollback(&mut self, mark: usize) {
        if self.ids.len() > mark {
            self.ids.retain(|_, i| *i < mark);
            self.bytes = self.ids.keys().map(String::len).sum();
        }
    }

    /// The outlines in id order.
    fn in_order(&self) -> Vec<&str> {
        let mut v: Vec<(usize, &str)> = self.ids.iter().map(|(k, &i)| (i, k.as_str())).collect();
        v.sort_unstable_by_key(|(i, _)| *i);
        v.into_iter().map(|(_, k)| k).collect()
    }

    /// The PostScript procedures (`/RFg<n> {newpath ...} def`), for the
    /// prolog of the file whose pages used them.
    pub fn ps_prolog(&self) -> String {
        let mut out = String::new();
        for (i, path) in self.in_order().into_iter().enumerate() {
            out.push_str(&format!("/RFg{i} {{\n{path}}} bind def\n"));
        }
        out
    }

    /// The SVG paths (`<path id="rfglyph<n>" d="..."/>`), for a `<defs>`
    /// of the file whose pages used them; empty when there are none.
    pub fn svg_defs(&self) -> String {
        if self.is_empty() {
            return String::new();
        }
        let mut out = String::from("<defs>\n");
        for (i, d) in self.in_order().into_iter().enumerate() {
            out.push_str(&format!("<path id=\"rfglyph{i}\" d=\"{d}\"/>\n"));
        }
        out.push_str("</defs>\n");
        out
    }
}

/// The device that counts a page's operations.
mod counting {
    use hayro::hayro_interpret::font::GlyphRun;
    use hayro::hayro_interpret::{BlendMode, ClipPath, Device, DrawMode, DrawProps, Image, ImageDrawProps, SoftMask};
    use hayro::kurbo::BezPath;

    /// Marks the unwinding that ends an interpretation past its budget.
    #[cfg_attr(target_arch = "wasm32", allow(dead_code))]
    struct OverBudget;

    pub(super) struct Counter {
        ops: u64,
        max_ops: u64,
        #[cfg(not(target_arch = "wasm32"))]
        started: std::time::Instant,
    }

    impl Counter {
        pub(super) fn new(max_ops: u64) -> Counter {
            Counter {
                ops: 0,
                max_ops,
                #[cfg(not(target_arch = "wasm32"))]
                started: std::time::Instant::now(),
            }
        }

        /// Counts one call. Past the budget the interpretation is ended by unwinding
        /// (`resume_unwind` runs no panic hook and prints nothing), which [`super::guarded`]
        /// catches: the interpreter has no other way to stop. On wasm, where a panic aborts the
        /// program, nothing is stopped.
        fn tick(&mut self) {
            self.ops += 1;
            #[cfg_attr(target_arch = "wasm32", allow(unused_mut))]
            let mut over = self.ops > self.max_ops;
            #[cfg(not(target_arch = "wasm32"))]
            {
                over |= self.ops.is_multiple_of(4096) && self.started.elapsed().as_secs() >= super::MAX_PAGE_SECONDS;
                if over {
                    std::panic::resume_unwind(Box::new(OverBudget));
                }
            }
            #[cfg(target_arch = "wasm32")]
            let _ = over;
        }
    }

    impl<'a> Device<'a> for Counter {
        fn draw_path(&mut self, _: &BezPath, _: DrawProps<'a>, _: &DrawMode) {
            self.tick();
        }
        fn push_clip_path(&mut self, _: &ClipPath) {
            self.tick();
        }
        fn push_transparency_group(&mut self, _: f32, _: Option<SoftMask<'a>>, _: BlendMode) {
            self.tick();
        }
        fn draw_glyph_run(&mut self, _: &GlyphRun<'_, 'a>, _: DrawProps<'a>, _: &DrawMode) {
            self.tick();
        }
        fn draw_image(&mut self, _: Image<'a, '_>, _: ImageDrawProps<'a>) {
            self.tick();
        }
        fn pop_clip(&mut self) {
            self.tick();
        }
        fn pop_transparency_group(&mut self) {
            self.tick();
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// A one-page PDF with a red triangle, written by hand.
    pub(crate) fn sample_pdf() -> Vec<u8> {
        let content = b"1 0 0 rg 10 10 m 90 10 l 50 90 l f 0 0 1 RG 4 w 10 10 80 80 re S";
        let mut out = b"%PDF-1.4\n".to_vec();
        let mut offs = Vec::new();
        let objs: Vec<Vec<u8>> = vec![
            b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
            b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
            b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Contents 4 0 R /Resources << >> >>".to_vec(),
            [
                format!("<< /Length {} >>\nstream\n", content.len()).as_bytes(),
                content,
                b"\nendstream",
            ]
            .concat(),
        ];
        for (i, o) in objs.iter().enumerate() {
            offs.push(out.len());
            out.extend_from_slice(format!("{} 0 obj\n", i + 1).as_bytes());
            out.extend_from_slice(o);
            out.extend_from_slice(b"\nendobj\n");
        }
        let xref = out.len();
        out.extend_from_slice(format!("xref\n0 {}\n0000000000 65535 f \n", objs.len() + 1).as_bytes());
        for o in &offs {
            out.extend_from_slice(format!("{o:010} 00000 n \n").as_bytes());
        }
        out.extend_from_slice(
            format!(
                "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n",
                objs.len() + 1
            )
            .as_bytes(),
        );
        out
    }

    #[test]
    fn grayed_page_renders_in_gray() {
        let p = PdfPicture::open(sample_pdf()).expect("sample opens");
        let color = p.render(20, 20).expect("renders");
        assert!(color.rgba.as_chunks::<4>().0.iter().any(|px| px[0] != px[2]));
        let gray = p.grayed().render(20, 20).expect("renders");
        assert!(gray
            .rgba
            .as_chunks::<4>()
            .0
            .iter()
            .all(|px| px[0] == px[1] && px[1] == px[2]));
        assert_ne!(p.id(), p.grayed().id());
    }

    #[test]
    fn opens_and_renders() {
        let p = PdfPicture::open(sample_pdf()).expect("sample opens");
        assert_eq!(p.size(), (100.0, 100.0));
        let img = p.render(50, 50).expect("renders");
        assert!(img.width >= 50 && img.height >= 50);
        // the triangle's middle is red, the corner is empty
        let at = |x: u32, y: u32| {
            let i = ((y * img.width + x) * 4) as usize;
            [img.rgba[i], img.rgba[i + 1], img.rgba[i + 2], img.rgba[i + 3]]
        };
        assert_eq!(at(25, 35), [255, 0, 0, 255]);
        assert_eq!(at(1, 1)[3], 0);
    }

    /// A page whose forms call forms a hundred times over, four deep: 10^8 calls.
    fn fan_out_pdf() -> Vec<u8> {
        let mut objs: Vec<Vec<u8>> = vec![
            b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
            b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
            b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Contents 4 0 R \
              /Resources << /XObject << /F 5 0 R >> >> >>"
                .to_vec(),
        ];
        let stream = |dict: &str, body: &[u8]| {
            [
                format!("<< {dict} /Length {} >>\nstream\n", body.len()).as_bytes(),
                body,
                b"\nendstream",
            ]
            .concat()
        };
        objs.push(stream("", b"/F Do"));
        for level in 0..5 {
            let body: Vec<u8> = if level < 4 {
                b"/F Do ".repeat(100)
            } else {
                b"0 0 10 10 re f".to_vec()
            };
            let res = if level < 4 {
                format!("/Resources << /XObject << /F {} 0 R >> >>", 6 + level)
            } else {
                String::new()
            };
            objs.push(stream(
                &format!("/Type /XObject /Subtype /Form /BBox [0 0 100 100] {res}"),
                &body,
            ));
        }
        let mut out = b"%PDF-1.4\n".to_vec();
        let mut offs = Vec::new();
        for (i, o) in objs.iter().enumerate() {
            offs.push(out.len());
            out.extend_from_slice(format!("{} 0 obj\n", i + 1).as_bytes());
            out.extend_from_slice(o);
            out.extend_from_slice(b"\nendobj\n");
        }
        let xref = out.len();
        out.extend_from_slice(format!("xref\n0 {}\n0000000000 65535 f \n", objs.len() + 1).as_bytes());
        for o in &offs {
            out.extend_from_slice(format!("{o:010} 00000 n \n").as_bytes());
        }
        out.extend_from_slice(
            format!(
                "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n",
                objs.len() + 1
            )
            .as_bytes(),
        );
        out
    }

    #[test]
    fn a_page_with_too_many_operations_is_refused_quickly() {
        let t = std::time::Instant::now();
        let p = PdfPicture::open(fan_out_pdf()).expect("opens");
        assert!(!p.count_ops(10_000), "10^8 calls are over any budget");
        assert!(t.elapsed().as_secs() < 10, "{:?}", t.elapsed());
        let ok = PdfPicture::open(sample_pdf()).expect("opens");
        assert!(ok.count_ops(MAX_PAGE_OPS));
        assert!(!ok.count_ops(1), "the counter counts");
        assert!(ok.render(10, 10).is_some());
    }

    #[test]
    fn dashes_and_numbers_are_safe_for_postscript() {
        assert!(dash_ok(&[3.0, 2.0]) && dash_ok(&[0.0, 2.0]));
        assert!(!dash_ok(&[]) && !dash_ok(&[0.0, 0.0]) && !dash_ok(&[-1.0, 2.0]) && !dash_ok(&[f32::NAN]));
        assert_eq!(num(1.5), "1.5");
        assert_eq!(num(f64::INFINITY), "0");
        assert_eq!(num(1e300), "1000000000");
        assert_eq!(num(-1e300), "-1000000000");
        assert!(num(f64::MAX).len() < 20);
    }

    #[test]
    fn xobject_is_extracted() {
        let p = PdfPicture::open(sample_pdf()).expect("sample opens");
        let (chunk, _root, next) = p.xobject(10).expect("xobject");
        assert!(chunk.len() > 0 && next > 10);
    }

    #[test]
    fn hostile_data_is_refused() {
        assert!(PdfPicture::open(Vec::new()).is_none());
        assert!(PdfPicture::open(b"%PDF-1.4\n garbage".to_vec()).is_none());
        let mut bad = sample_pdf();
        bad.truncate(bad.len() / 2);
        let _ = PdfPicture::open(bad);
    }
}
