//! PDF import (plan G5): a PDF page as editable Fig objects.
//!
//! hayro's interpreter walks the page and calls [`Importer`] (a hayro
//! `Device`) for every path, glyph run and image; they become Fig lines,
//! polygons, boxes, ellipses, texts and pictures. Curves are flattened
//! (tolerance one Fig unit) except for axis-aligned ellipses. Convex clip
//! paths cut the shapes; filled paths with holes become keyhole polygons
//! (see [`resolve_holes`]); transparency is dropped with a warning. A PDF is untrusted input:
//! object, point and image sizes are capped and everything returns `Result`.

use hayro::hayro_interpret::font::{FontQuery, Glyph, GlyphRun};
use hayro::hayro_interpret::hayro_syntax::Pdf;
use hayro::hayro_interpret::util::TransformExt;
use hayro::hayro_interpret::{
    interpret_page, BlendMode, ClipPath, Context, Device, DrawMode, DrawProps, Image, ImageDrawProps, InterpreterCache,
    InterpreterSettings, Paint, SoftMask, StrokeProps,
};
use hayro::kurbo::{Affine, BezPath, Cap, Join, PathEl, Point as KPoint, Rect as KRect, Shape};
use rustfig_geom::Point;
use rustfig_model::{
    text_flags, CapStyle, ColorRef, Document, Ellipse, EllipseKind, JoinStyle, Justify, LineKind, Object, ObjectKind,
    Picture, PolyKind, Polyline, Rgb, Style, Text,
};
use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Mutex};

/// A gap between glyphs of more than this many em is a word space. TeX sets
/// no space glyphs: its interword glue shrinks to about 0.2 em on tight lines
/// (0.197 em measured in transfig's manual) while kerns are negative or
/// below 0.1 em.
const WORD_GAP: f64 = 0.12;
/// Most objects one import creates.
pub const MAX_OBJECTS: usize = 200_000;
/// Most points in one path.
pub const MAX_PATH_POINTS: usize = 20_000;
/// Most pages looked at when counting.
const MAX_PAGES: usize = 100_000;
/// Fig units per PDF point (1200 per inch, 72 points per inch).
const K: f64 = 1200.0 / 72.0;
/// Coordinates beyond this (Fig units) are not drawn.
const MAX_COORD: f64 = 1.0e7;
/// Largest picture the import keeps, in pixels per edge.
const MAX_IMAGE_EDGE: u32 = crate::import::MAX_PICTURE_EDGE;
/// Most image pixels one import keeps in all (memory cap).
const MAX_IMAGE_PIXELS: u64 = 100_000_000;

/// What the import made.
pub struct Imported {
    /// The figure: objects and user colors.
    pub doc: Document,
    /// The page's pictures as PNG files: (file name, bytes); the picture
    /// objects name them.
    pub images: Vec<(String, Vec<u8>)>,
    /// What was dropped or approximated.
    pub warnings: Vec<String>,
}

fn open(bytes: &[u8]) -> Result<Pdf, String> {
    Pdf::new(Arc::new(bytes.to_vec())).map_err(|_| "the PDF cannot be read (damaged or encrypted)".to_string())
}

/// Whether the data looks like a PDF (the signature within the first KB).
pub fn is_pdf(bytes: &[u8]) -> bool {
    bytes
        .iter()
        .take(1024)
        .collect::<Vec<_>>()
        .windows(5)
        .any(|w| w.iter().copied().eq(b"%PDF-".iter()))
}

/// The size of page `page` (1-based) in Fig units: what a page maps to when its
/// import is placed (G6).
pub fn page_size(bytes: &[u8], page: usize) -> Result<(f64, f64), String> {
    crate::guard::catch(|| {
        let pdf = open(bytes)?;
        let pages = pdf.pages();
        let p = pages
            .get(page.max(1) - 1)
            .ok_or_else(|| "the PDF has no such page".to_string())?;
        let (w, h) = p.render_dimensions();
        if !(w.is_finite() && h.is_finite() && w >= 1.0 && h >= 1.0 && w <= 200_000.0 && h <= 200_000.0) {
            return Err("the page size is not usable".to_string());
        }
        Ok((f64::from(w) * K, f64::from(h) * K))
    })
    .map_err(|e| format!("the PDF cannot be read ({e})"))?
}

/// The number of pages of a PDF.
pub fn page_count(bytes: &[u8]) -> Result<usize, String> {
    crate::guard::catch(|| {
        let pdf = open(bytes)?;
        let n = pdf.pages().len();
        if n == 0 || n > MAX_PAGES {
            return Err("the PDF has no readable pages".to_string());
        }
        Ok(n)
    })
    .map_err(|e| format!("the PDF cannot be read ({e})"))?
}

/// Page `page` (1-based) of a PDF as Fig objects. `stem` names the pictures
/// (`stem-p1-1.png`).
pub fn import(bytes: &[u8], page: usize, stem: &str) -> Result<Imported, String> {
    crate::guard::catch(|| import_inner(bytes, page, stem)).map_err(|e| format!("the PDF cannot be imported ({e})"))?
}

fn import_inner(bytes: &[u8], page: usize, stem: &str) -> Result<Imported, String> {
    let pdf = open(bytes)?;
    let pages = pdf.pages();
    if pages.len() > MAX_PAGES {
        return Err("the PDF has too many pages".into());
    }
    let p = pages
        .get(page.max(1) - 1)
        .ok_or_else(|| format!("the PDF has {} pages, not {page}", pages.len()))?;
    let (w, h) = p.render_dimensions();
    if !(w.is_finite() && h.is_finite() && w >= 1.0 && h >= 1.0 && w <= 200_000.0 && h <= 200_000.0) {
        return Err("the page size is not usable".into());
    }
    let init = p.initial_transform(true).to_kurbo();
    let cache = InterpreterCache::new();
    // hayro tells a device nothing about fonts it draws from its own copies
    // of the 14 standard fonts (or substitutes); the resolver sees their
    // names when it loads them, in the order the page first uses them.
    let names: Arc<Mutex<VecDeque<String>>> = Arc::default();
    let mut settings = InterpreterSettings::default();
    let inner = settings.font_resolver.clone();
    let seen = names.clone();
    settings.font_resolver = Arc::new(move |q| {
        let name = match q {
            FontQuery::Standard(s) => Some(s.postscript_name().to_string()),
            FontQuery::Fallback(f) => f.post_script_name.clone().or_else(|| f.font_name.clone()),
        };
        if let (Some(n), Ok(mut v)) = (name, seen.lock()) {
            if v.len() < 1000 {
                v.push_back(n);
            }
        }
        inner(q)
    });
    let mut ctx = Context::new(
        init,
        KRect::new(0.0, 0.0, f64::from(w), f64::from(h)),
        &cache,
        p.xref(),
        settings,
    );
    let mut imp = Importer::new(stem, page, KRect::new(0.0, 0.0, f64::from(w), f64::from(h)));
    imp.font_names = names;
    imp.font_info = page_fonts(p);
    imp.latex = page_latex_marks(p, init);
    interpret_page(p, &mut ctx, &mut imp);
    imp.flush_text();
    // The LaTeX texts in place of their glyphs, on top.
    for m in std::mem::take(&mut imp.latex) {
        let color = imp.color(m.rgb);
        imp.objects.push(Object::new(ObjectKind::Text(m.text(color))));
    }
    Ok(imp.finish())
}

/// The points that say where an imported object lies (Fig units).
fn object_points(o: &Object) -> Vec<(f64, f64)> {
    match &o.kind {
        ObjectKind::Polyline(p) => p.points.iter().map(|p| (p.x, p.y)).collect(),
        ObjectKind::Text(t) => vec![(t.origin.x, t.origin.y)],
        ObjectKind::Ellipse(e) => vec![
            (e.center.x - e.radii.x, e.center.y - e.radii.y),
            (e.center.x + e.radii.x, e.center.y + e.radii.y),
        ],
        _ => Vec::new(),
    }
}

/// A LaTeX text RustFig typeset into an export, read back from the source
/// the export keeps (PDF: the page's `/RustFigLaTeX` list; SVG: the
/// `data-rustfig-*` attributes of its group). Fig units, y down.
#[derive(Debug, Clone)]
pub(crate) struct LatexMark {
    pub text: String,
    pub font: i32,
    pub ps: bool,
    pub size: f64,
    pub rgb: Rgb,
    pub origin: (f64, f64),
    pub angle: f64,
    pub justify: Justify,
    /// The typeset page's box: what is drawn inside it is the text's glyphs.
    pub quad: Option<[(f64, f64); 4]>,
}

impl LatexMark {
    /// The special text, its color as `color` gives it.
    pub fn text(&self, color: ColorRef) -> Text {
        Text {
            justify: self.justify,
            color,
            depth: 50,
            pen_style: -1,
            font: self.font,
            size: self.size,
            angle: self.angle,
            flags: text_flags::SPECIAL | if self.ps { text_flags::POSTSCRIPT } else { 0 },
            height: 0.0,
            length: 0.0,
            origin: Point::new(self.origin.0.round(), self.origin.1.round()),
            text: self.text.clone(),
            local_font: None,
        }
    }

    /// Whether `p` lies in the typeset box (with `pad` Fig units around).
    pub fn covers(&self, p: (f64, f64), pad: f64) -> bool {
        let Some(q) = self.quad else { return false };
        // Inside a convex quadrilateral either way round: the same side of
        // every edge, edges moved outwards by `pad`.
        let mut sign = 0.0;
        for i in 0..4 {
            let (a, b) = (q[i], q[(i + 1) % 4]);
            let (ex, ey) = (b.0 - a.0, b.1 - a.1);
            let len = (ex * ex + ey * ey).sqrt();
            if !(len.is_finite() && len > 0.0) {
                return false;
            }
            let cross = (ex * (p.1 - a.1) - ey * (p.0 - a.0)) / len;
            if sign == 0.0 {
                sign = if cross >= 0.0 { 1.0 } else { -1.0 };
                if cross.abs() <= pad {
                    continue;
                }
            }
            if cross * sign < -pad {
                return false;
            }
        }
        true
    }

    /// A mark from the JSON object a RustFig PDF keeps, in PDF points of the
    /// page; `to_fig` maps those to Fig units (y down).
    fn from_pdf_json(v: &serde_json::Value, to_fig: &dyn Fn(f64, f64) -> (f64, f64)) -> Option<LatexMark> {
        let num = |k: &str| v.get(k).and_then(serde_json::Value::as_f64).filter(|x| x.is_finite());
        let text = v.get("text")?.as_str()?.to_string();
        if text.is_empty() || text.len() > 10_000 {
            return None;
        }
        let rgb = v
            .get("color")
            .and_then(serde_json::Value::as_str)
            .and_then(Rgb::from_hex)?;
        let (x, y) = (num("x")?, num("y")?);
        let angle = num("angle").unwrap_or(0.0);
        // The angle through the same mapping: a step along the baseline.
        let o = to_fig(x, y);
        let d = to_fig(x + angle.cos(), y + angle.sin());
        let (dx, dy) = (d.0 - o.0, d.1 - o.1);
        let scale = (dx * dx + dy * dy).sqrt() / K;
        let quad = v.get("box").and_then(serde_json::Value::as_array).and_then(|b| {
            let n: Vec<f64> = b.iter().filter_map(serde_json::Value::as_f64).collect();
            let p = |i: usize| Some(to_fig(*n.get(2 * i)?, *n.get(2 * i + 1)?));
            Some([p(0)?, p(1)?, p(2)?, p(3)?])
        });
        Some(LatexMark {
            text,
            font: i32::try_from(v.get("font").and_then(serde_json::Value::as_i64).unwrap_or(0)).unwrap_or(0),
            ps: v.get("ps").and_then(serde_json::Value::as_bool).unwrap_or(false),
            size: (num("size").unwrap_or(12.0) * if scale.is_finite() && scale > 0.0 { scale } else { 1.0 })
                .clamp(0.1, 1000.0),
            rgb,
            origin: o,
            angle: (-dy).atan2(dx),
            justify: match v.get("justify").and_then(serde_json::Value::as_i64) {
                Some(1) => Justify::Center,
                Some(2) => Justify::Right,
                _ => Justify::Left,
            },
            quad,
        })
    }
}

/// Most LaTeX texts read from one page.
const MAX_LATEX_MARKS: usize = 10_000;

/// The LaTeX texts a RustFig export keeps on the page (`/RustFigLaTeX`).
fn page_latex_marks(page: &hayro::hayro_interpret::hayro_syntax::page::Page<'_>, init: Affine) -> Vec<LatexMark> {
    use hayro::hayro_interpret::hayro_syntax::object::String as PdfString;
    let Some(s) = page.raw().get::<PdfString<'_>>(b"RustFigLaTeX".as_slice()) else {
        return Vec::new();
    };
    let Ok(serde_json::Value::Array(list)) = serde_json::from_slice::<serde_json::Value>(s.as_bytes()) else {
        return Vec::new();
    };
    let to_fig = |x: f64, y: f64| fig(init * KPoint::new(x, y));
    list.iter()
        .take(MAX_LATEX_MARKS)
        .filter_map(|v| LatexMark::from_pdf_json(v, &to_fig))
        .collect()
}

/// A text collected from glyph runs, waiting to be joined with the next run.
struct PendingText {
    text: Text,
    /// Where the next glyph would start, in Fig units.
    next: (f64, f64),
    /// Baseline direction.
    dir: (f64, f64),
    /// Type 3 glyphs have no advance: never joined.
    open: bool,
}

/// What a PDF font dictionary says about the font.
#[derive(Clone)]
struct FontInfo {
    name: String,
    flags: Option<u32>,
}

/// `/BaseFont` and descriptor `/Flags` of the fonts in the page's resources,
/// by the key hayro gives the font (the dictionary's cache key).
fn page_fonts(page: &hayro::hayro_interpret::hayro_syntax::page::Page<'_>) -> HashMap<u128, FontInfo> {
    use hayro::hayro_interpret::hayro_syntax::object::{Dict, Name};
    use hayro::hayro_interpret::CacheKey;
    let mut out = HashMap::new();
    let fonts = &page.resources().fonts;
    for key in fonts.keys().take(1000) {
        let Some(d) = fonts.get::<Dict<'_>>(&key) else {
            continue;
        };
        let Some(base) = d.get::<Name<'_>>(b"BaseFont".as_slice()) else {
            continue;
        };
        let name = base.as_str().to_string();
        let name = name
            .split_once('+')
            .filter(|(p, _)| p.len() == 6)
            .map_or(name.as_str(), |(_, r)| r)
            .to_string();
        let desc = d.get::<Dict<'_>>(b"FontDescriptor".as_slice()).or_else(|| {
            let arr =
                d.get::<hayro::hayro_interpret::hayro_syntax::object::Array<'_>>(b"DescendantFonts".as_slice())?;
            let df = arr.iter::<Dict<'_>>().next()?;
            df.get::<Dict<'_>>(b"FontDescriptor".as_slice())
        });
        let flags = desc
            .and_then(|f| f.get::<i32>(b"Flags".as_slice()))
            .and_then(|f| u32::try_from(f).ok());
        out.insert(d.cache_key(), FontInfo { name, flags });
    }
    out
}

struct Importer {
    doc: Document,
    objects: Vec<Object>,
    images: Vec<(String, Vec<u8>)>,
    warnings: Vec<String>,
    warned: Vec<&'static str>,
    page: KRect,
    stem: String,
    page_no: usize,
    pending: Option<PendingText>,
    image_pixels: u64,
    /// The depth the next object goes to and the highest xfig type rank on it.
    depth: i32,
    rank: u8,
    out_of_colors: bool,
    capped: bool,
    /// Font names the resolver saw and the fig font chosen per hayro font.
    font_names: Arc<Mutex<VecDeque<String>>>,
    fonts: HashMap<u128, (i32, bool)>,
    /// The page's font dictionaries by hayro's font key.
    font_info: HashMap<u128, FontInfo>,
    /// Active clip paths in Fig units: convex polygons (counter-clockwise),
    /// or `None` for one that can't be applied.
    clips: Vec<Option<Vec<(f64, f64)>>>,
    /// The LaTeX texts the page keeps (a RustFig export): their glyphs are
    /// left out and the texts added.
    latex: Vec<LatexMark>,
}

fn fig(p: KPoint) -> (f64, f64) {
    (p.x * K, p.y * K)
}

impl Importer {
    fn new(stem: &str, page_no: usize, page: KRect) -> Importer {
        Importer {
            doc: Document::new(),
            objects: Vec::new(),
            images: Vec::new(),
            warnings: Vec::new(),
            warned: Vec::new(),
            page,
            stem: stem.to_string(),
            page_no,
            pending: None,
            image_pixels: 0,
            depth: 999,
            rank: 0,
            out_of_colors: false,
            capped: false,
            font_names: Arc::default(),
            fonts: HashMap::new(),
            font_info: HashMap::new(),
            clips: Vec::new(),
            latex: Vec::new(),
        }
    }

    fn warn_once(&mut self, key: &'static str, msg: &str) {
        if !self.warned.contains(&key) {
            self.warned.push(key);
            self.warnings.push(msg.to_string());
        }
    }

    fn finish(mut self) -> Imported {
        self.flush_text();
        if self.capped {
            self.warnings
                .push(format!("Only the first {MAX_OBJECTS} objects were imported"));
        }
        self.doc.objects = self.objects.into_iter().map(Arc::new).collect();
        Imported {
            doc: self.doc,
            images: self.images,
            warnings: self.warnings,
        }
    }

    /// Add an object on top of everything so far. Within a depth xfig draws
    /// by type (ellipses, lines, splines, texts), so an object whose type
    /// would come out below an earlier one on the same depth gets a new depth.
    fn push(&mut self, mut o: Object) {
        if self.objects.len() >= MAX_OBJECTS {
            self.capped = true;
            return;
        }
        // Drawn inside a typeset LaTeX text: its glyphs, replaced by the text.
        if !self.latex.is_empty() {
            let pts = object_points(&o);
            if !pts.is_empty() && self.latex.iter().any(|m| pts.iter().all(|p| m.covers(*p, K))) {
                return;
            }
        }
        let r = o.xfig_type_rank();
        if r < self.rank {
            if self.depth > 0 {
                self.depth -= 1;
            } else {
                self.warn_once(
                    "depth",
                    "More stacking levels than Fig has: the stacking order is approximate",
                );
            }
            self.rank = 0;
        }
        self.rank = self.rank.max(r);
        o.set_depth(self.depth);
        self.objects.push(o);
    }

    fn color(&mut self, rgb: Rgb) -> ColorRef {
        match self.doc.color_for_rgb(rgb) {
            Some(c) => c,
            None => {
                if !self.out_of_colors {
                    self.out_of_colors = true;
                    self.warnings
                        .push("More than 512 colors: the rest is drawn in black".into());
                }
                ColorRef::BLACK
            }
        }
    }

    /// The color of a paint and whether it is visible; patterns and
    /// gradients become gray with a warning.
    fn paint_rgb(&mut self, paint: &Paint<'_>) -> Option<Rgb> {
        match paint {
            Paint::Color(c) => {
                let [r, g, b, a] = c.to_rgba().to_rgba8();
                if a == 0 {
                    return None;
                }
                if a < 255 {
                    self.warn_once("alpha", "Transparency is ignored: translucent shapes are drawn solid");
                }
                Some(Rgb::new(r, g, b))
            }
            Paint::Pattern(_) => {
                self.warn_once("pattern", "Patterns and gradients are drawn in gray");
                Some(Rgb::new(128, 128, 128))
            }
        }
    }

    fn flush_text(&mut self) {
        if let Some(p) = self.pending.take() {
            if !p.text.text.trim().is_empty() {
                self.push(Object::new(ObjectKind::Text(p.text)));
            }
        }
    }

    fn group_warning(&mut self, props_mask: bool, blend: BlendMode) {
        if props_mask || blend != BlendMode::Normal {
            self.warn_once("alpha", "Transparency is ignored: translucent shapes are drawn solid");
        }
    }

    fn style_of(&mut self, scale: f64, paint: &Paint<'_>, mode: &DrawMode) -> Option<(Style, bool, bool)> {
        let (fill, stroke) = match mode {
            DrawMode::Fill(_) => (true, None),
            DrawMode::Stroke(s) => (false, Some(s)),
            DrawMode::FillAndStroke(_, s) => (true, Some(s)),
            DrawMode::Invisible => return None,
        };
        let rgb = self.paint_rgb(paint)?;
        let color = self.color(rgb);
        let mut st = Style {
            pen_color: color,
            fill_color: color,
            thickness: rustfig_model::LineWidth::ZERO,
            ..Style::default()
        };
        if fill {
            st.area_fill = 20;
        }
        if let Some(s) = stroke {
            apply_stroke(&mut st, s, scale);
        }
        Some((st, fill, stroke.is_some()))
    }

    fn path(&mut self, path: &BezPath, props: &DrawProps<'_>, mode: &DrawMode) {
        self.flush_text();
        let t = props.transform;
        let c = t.as_coeffs();
        let scale = (c[0] * c[3] - c[1] * c[2]).abs().sqrt();
        let Some((style, fill, stroked)) = self.style_of(scale, &props.paint, mode) else {
            return;
        };
        self.group_warning(props.soft_mask.is_some(), props.blend_mode);
        let mut p = path.clone();
        p.apply_affine(Affine::scale(K) * t);
        let (subpaths, ok) = split_subpaths(&p);
        if !ok {
            return;
        }
        let evenodd = matches!(
            mode,
            DrawMode::Fill(hayro::hayro_interpret::FillRule::EvenOdd)
                | DrawMode::FillAndStroke(hayro::hayro_interpret::FillRule::EvenOdd, _)
        );
        self.emit_subpaths(subpaths, style, fill, stroked, evenodd);
    }

    /// The Fig objects of the subpaths of one path: holes joined to their
    /// outer rings, everything cut to the active clip paths.
    fn emit_subpaths(&mut self, subpaths: Vec<SubPath>, style: Style, fill: bool, stroked: bool, evenodd: bool) {
        let clips: Vec<Vec<(f64, f64)>> = self.clips.iter().flatten().cloned().collect();
        let mut rings: Vec<Ring> = Vec::new();
        let mut subs: Vec<Option<SubPath>> = Vec::new();
        if fill && subpaths.len() > 1 {
            match resolve_holes(&subpaths, evenodd, stroked) {
                Holes::Done(r) => rings = r,
                Holes::TooBig => self.warn_once(
                    "holes",
                    "Filled shapes with holes become separate shapes (Fig has no holes)",
                ),
                Holes::None => {}
            }
        }
        if rings.is_empty() {
            rings = (0..subpaths.len()).map(Ring::Plain).collect();
        }
        subs.extend(subpaths.into_iter().map(Some));
        for ring in rings {
            let (sp, f, l) = match ring {
                Ring::Plain(i) => match subs.get_mut(i).and_then(Option::take) {
                    Some(sp) => (sp, fill, stroked),
                    None => continue,
                },
                Ring::Outline(i) => match subs.get(i).and_then(|s| s.as_ref()) {
                    Some(sp) => (sp.clone(), false, true),
                    None => continue,
                },
                Ring::Keyhole(sp) => (sp, true, false),
            };
            for piece in clip_pieces(sp, f, l, fill && f, &clips) {
                if let Some(o) = piece_object(&piece, style) {
                    self.push(o);
                }
            }
        }
    }
    fn glyph_outline(&mut self, outline: &BezPath, m: Affine, props: &DrawProps<'_>, mode: &DrawMode) {
        let mut p = outline.clone();
        p.apply_affine(m);
        let (rgb_style, fill, _) = match self.style_of(1.0, &props.paint, mode) {
            Some(s) => s,
            None => return,
        };
        let (subpaths, ok) = split_subpaths(&{
            let mut q = p;
            q.apply_affine(Affine::scale(K));
            q
        });
        if !ok {
            return;
        }
        for sp in subpaths {
            if let Some(o) = subpath_object(&sp, rgb_style, fill) {
                self.push(o);
            }
        }
    }

    fn text_run(&mut self, run: &GlyphRun<'_, '_>, props: &DrawProps<'_>) -> bool {
        // Text needs a Unicode value for every glyph and only outline fonts.
        struct Piece {
            text: String,
            origin: (f64, f64),
            end: (f64, f64),
            known: bool,
        }
        let mut pieces: Vec<Piece> = Vec::new();
        let mut first: Option<(Affine, Option<hayro::hayro_interpret::font::OutlineFontData>, u128)> = None;
        for g in run.glyphs() {
            let Glyph::Outline(og) = &**g else {
                return false;
            };
            let Some(u) = og.as_unicode() else {
                return false;
            };
            let u: String = match u {
                hayro::hayro_interpret::hayro_cmap::BfString::Char(c) => c.to_string(),
                hayro::hayro_interpret::hayro_cmap::BfString::String(s) => s,
            };
            if u.chars().any(|c| c == '\u{fffd}') {
                return false;
            }
            let mut text = String::new();
            for ch in u.chars() {
                match ch {
                    c if c.is_control() => {}
                    '\u{fb00}' => text.push_str("ff"),
                    '\u{fb01}' => text.push_str("fi"),
                    '\u{fb02}' => text.push_str("fl"),
                    '\u{fb03}' => text.push_str("ffi"),
                    '\u{fb04}' => text.push_str("ffl"),
                    '\u{fb05}' | '\u{fb06}' => text.push_str("st"),
                    '\u{ad}' => text.push('-'),
                    '\u{a0}' | '\u{2009}' | '\u{202f}' | '\u{2002}' | '\u{2003}' => text.push(' '),
                    c => text.push(c),
                }
            }
            let m = props.transform * g.transform();
            if first.is_none() {
                first = Some((m, og.font_data(), og.font_cache_key()));
            }
            let origin = fig(m * KPoint::new(0.0, 0.0));
            let (end, known) = match og.advance_width() {
                Some(a) if a.is_finite() => (fig(m * KPoint::new(f64::from(a), 0.0)), true),
                _ => (origin, false),
            };
            if !text.is_empty() {
                pieces.push(Piece {
                    text,
                    origin,
                    end,
                    known,
                });
            }
        }
        let Some((m, font, key)) = first else {
            return true;
        };
        if pieces.is_empty() {
            return true;
        }
        let Some(rgb) = self.paint_rgb(&props.paint) else {
            return true;
        };
        let c = m.as_coeffs();
        let size = c[0].hypot(c[1]) * 1000.0;
        if !(0.5..=2000.0).contains(&size) {
            return false;
        }
        let angle = (-c[1]).atan2(c[0]);
        let angle = if angle < 0.0 {
            angle + std::f64::consts::TAU
        } else {
            angle
        };
        if pieces
            .iter()
            .any(|p| p.origin.0.abs() > MAX_COORD || p.origin.1.abs() > MAX_COORD)
        {
            return true;
        }
        let (ps_font, ps) = self.font_for(key, font.as_ref());
        let color = self.color(rgb);
        let dir = (angle.cos(), -angle.sin());
        let size = (size * 10.0).round() / 10.0;
        let em = size * K;
        for pc in pieces {
            // (a LaTeX text's glyphs are left out: no warning for them)
            let latex = self.latex.iter().any(|m| m.covers(pc.origin, K));
            if !latex && pc.text.chars().any(|c| c as u32 > 0xFF) {
                self.warn_once(
                    "latin1",
                    "Characters outside Latin-1 are kept, but Fig's PostScript fonts cannot show them",
                );
            }
            // Join onto the text before it when it continues on the same
            // baseline: a gap over WORD_GAP em is a word space (TeX sets none),
            // one over 3 em starts a new text.
            if let Some(p) = &mut self.pending {
                let t = &p.text;
                let same = p.open
                    && t.font == ps_font
                    && (t.size - size).abs() < 0.05
                    && (t.angle - angle).abs() < 1e-3
                    && t.color == color;
                if same {
                    let dx = pc.origin.0 - p.next.0;
                    let dy = pc.origin.1 - p.next.1;
                    let along = dx * p.dir.0 + dy * p.dir.1;
                    let across = -dx * p.dir.1 + dy * p.dir.0;
                    if across.abs() < 0.1 * em && along > -0.5 * em && along < 3.0 * em {
                        if along > WORD_GAP * em && !p.text.text.ends_with(' ') && !pc.text.starts_with(' ') {
                            p.text.text.push(' ');
                        }
                        p.text.text.push_str(&pc.text);
                        p.next = pc.end;
                        p.open = pc.known;
                        continue;
                    }
                }
            }
            self.flush_text();
            let text = Text {
                justify: rustfig_model::Justify::Left,
                color,
                depth: 50,
                pen_style: -1,
                font: ps_font,
                size,
                angle,
                flags: if ps { text_flags::POSTSCRIPT } else { 0 },
                height: 0.0,
                length: 0.0,
                origin: Point::new(pc.origin.0.round(), pc.origin.1.round()),
                text: pc.text,
                local_font: None,
            };
            self.pending = Some(PendingText {
                text,
                next: pc.end,
                dir,
                open: pc.known,
            });
        }
        true
    }

    /// The Fig font of a hayro font: by the PDF's own font dictionary
    /// (`/BaseFont`, descriptor flags), else by the name the resolver saw
    /// (non-embedded fonts), else by what the font data says.
    fn font_for(&mut self, key: u128, font: Option<&hayro::hayro_interpret::font::OutlineFontData>) -> (i32, bool) {
        if let Some(f) = self.fonts.get(&key) {
            return *f;
        }
        let info = self.font_info.get(&key).cloned();
        let queued = if font.is_none() && info.is_none() {
            self.font_names.lock().ok().and_then(|mut q| q.pop_front())
        } else {
            None
        };
        let name = info
            .as_ref()
            .map(|i| i.name.clone())
            .or_else(|| font.and_then(|f| f.postscript_name.clone()))
            .or(queued);
        let f = map_font(name.as_deref(), info.and_then(|i| i.flags), font);
        self.fonts.insert(key, f);
        f
    }

    /// Image pixels this import may still keep.
    fn pixels_left(&self) -> u64 {
        MAX_IMAGE_PIXELS.saturating_sub(self.image_pixels)
    }

    fn picture(&mut self, rgba: image::RgbaImage, t: Affine) {
        self.flush_text();
        let (w, h) = (rgba.width(), rgba.height());
        if w == 0 || h == 0 || w > MAX_IMAGE_EDGE || h > MAX_IMAGE_EDGE {
            self.warn_once("imgsize", "Images that are too large were skipped");
            return;
        }
        self.image_pixels += u64::from(w) * u64::from(h);
        if self.image_pixels > MAX_IMAGE_PIXELS {
            self.warn_once("imgsize", "Images that are too large were skipped");
            return;
        }
        let m = Affine::scale(K) * t;
        let pts = [
            m * KPoint::new(0.0, 0.0),
            m * KPoint::new(f64::from(w), 0.0),
            m * KPoint::new(f64::from(w), f64::from(h)),
            m * KPoint::new(0.0, f64::from(h)),
        ];
        if pts
            .iter()
            .any(|p| !(p.x.is_finite() && p.y.is_finite()) || p.x.abs() > MAX_COORD || p.y.abs() > MAX_COORD)
        {
            return;
        }
        let c = m.as_coeffs();
        let mut flipped = false;
        let mut img = rgba;
        // Axis-aligned images only: a mirrored one is flipped, a turned one
        // is drawn in its bounding box.
        if c[1].abs() > 1e-6 * c[0].abs().max(1e-9) || c[2].abs() > 1e-6 * c[3].abs().max(1e-9) {
            self.warn_once("rotimg", "Rotated or skewed images are placed in their bounding box");
        } else {
            if c[0] < 0.0 {
                flipped = true;
            }
            if c[3] < 0.0 {
                image::imageops::flip_vertical_in_place(&mut img);
            }
        }
        let mut png = Vec::new();
        if image::DynamicImage::ImageRgba8(img)
            .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
            .is_err()
        {
            return;
        }
        let name = format!("{}-p{}-{}.png", self.stem, self.page_no, self.images.len() + 1);
        let xs = pts.iter().map(|p| p.x);
        let ys = pts.iter().map(|p| p.y);
        let (x0, x1) = (xs.clone().fold(f64::MAX, f64::min), xs.fold(f64::MIN, f64::max));
        let (y0, y1) = (ys.clone().fold(f64::MAX, f64::min), ys.fold(f64::MIN, f64::max));
        let st = Style {
            thickness: rustfig_model::LineWidth::ZERO,
            ..Style::default()
        };
        let mut pl = Polyline::rect(
            st,
            Point::new(x0.round(), y0.round()),
            Point::new(x1.round(), y1.round()),
        );
        pl.kind = PolyKind::Picture;
        pl.picture = Some(Picture {
            flipped,
            file: name.clone(),
            image: None,
        });
        self.images.push((name, png));
        self.push(Object::new(ObjectKind::Polyline(pl)));
    }
}

impl<'a> Device<'a> for Importer {
    fn draw_path(&mut self, path: &BezPath, props: DrawProps<'a>, draw_mode: &DrawMode) {
        self.path(path, &props, draw_mode);
    }

    fn push_clip_path(&mut self, clip_path: &ClipPath) {
        let bbox = clip_path.path.bounding_box();
        let p = self.page;
        let covers = bbox.x0 <= p.x0 + 1.0 && bbox.y0 <= p.y0 + 1.0 && bbox.x1 >= p.x1 - 1.0 && bbox.y1 >= p.y1 - 1.0;
        if covers {
            self.clips.push(None);
            return;
        }
        // The clip is in page points: Fig units, flattened, convex only.
        let mut path = clip_path.path.clone();
        path.apply_affine(Affine::scale(K));
        let (subs, ok) = split_subpaths(&path);
        let poly = match subs.as_slice() {
            [one] if ok => convex_ccw(&one.points),
            _ => None,
        };
        if poly.is_none() {
            self.warn_once(
                "clip",
                "Clipping to a concave shape is ignored: clipped drawings are shown whole",
            );
        }
        self.clips.push(poly);
    }

    fn push_clip_rect(&mut self, rect: &KRect) {
        self.push_clip_path(&ClipPath {
            path: rect.to_path(0.1),
            fill: hayro::hayro_interpret::FillRule::NonZero,
        });
    }

    fn push_transparency_group(&mut self, opacity: f32, mask: Option<SoftMask<'a>>, blend_mode: BlendMode) {
        if opacity < 1.0 || mask.is_some() || blend_mode != BlendMode::Normal {
            self.warn_once("alpha", "Transparency is ignored: translucent shapes are drawn solid");
        }
    }

    fn draw_glyph_run(&mut self, glyph_run: &GlyphRun<'_, 'a>, props: DrawProps<'a>, draw_mode: &DrawMode) {
        if matches!(draw_mode, DrawMode::Invisible) {
            return;
        }
        if matches!(draw_mode, DrawMode::Fill(_)) && self.text_run(glyph_run, &props) {
            return;
        }
        self.flush_text();
        self.warn_once("glyphs", "Text without readable characters became outlines");
        for g in glyph_run.glyphs() {
            match &**g {
                Glyph::Outline(og) => {
                    let m = props.transform * g.transform();
                    self.glyph_outline(&og.outline(), m, &props, draw_mode);
                }
                Glyph::Type3(t3) => {
                    t3.interpret(self, props.transform, g.transform(), &props.paint);
                }
            }
        }
    }

    fn draw_image(&mut self, image: Image<'a, '_>, props: ImageDrawProps<'a>) {
        self.group_warning(props.soft_mask.is_some(), props.blend_mode);
        match image {
            Image::Raster(r) => {
                let mut out: Option<(image::RgbaImage, Affine)> = None;
                // Checked before the RGBA copy is made, not after (it was
                // allocated first).
                let room = self.pixels_left();
                let mut too_large = false;
                r.with_rgba(
                    |data, alpha| {
                        let (sx, sy) = data.scale_factors();
                        let t = props.transform * Affine::scale_non_uniform(f64::from(sx), f64::from(sy));
                        let (w, h) = (data.width(), data.height());
                        if w == 0
                            || h == 0
                            || w > MAX_IMAGE_EDGE
                            || h > MAX_IMAGE_EDGE
                            || u64::from(w) * u64::from(h) > room
                        {
                            too_large = true;
                            return;
                        }
                        let n = (w as usize) * (h as usize);
                        let mut buf = Vec::with_capacity(n * 4);
                        let alpha = alpha.filter(|a| a.width == w && a.height == h && a.data.len() == n);
                        match &data {
                            hayro::hayro_interpret::ImageData::Rgb(d) if d.data.len() == n * 3 => {
                                for (i, px) in d.data.as_chunks::<3>().0.iter().enumerate() {
                                    let a = alpha.as_ref().and_then(|a| a.data.get(i)).copied().unwrap_or(255);
                                    buf.extend_from_slice(&[px[0], px[1], px[2], a]);
                                }
                            }
                            hayro::hayro_interpret::ImageData::Luma(d) if d.data.len() == n => {
                                for (i, g) in d.data.iter().enumerate() {
                                    let a = alpha.as_ref().and_then(|a| a.data.get(i)).copied().unwrap_or(255);
                                    buf.extend_from_slice(&[*g, *g, *g, a]);
                                }
                            }
                            _ => return,
                        }
                        if let Some(img) = image::RgbaImage::from_raw(w, h, buf) {
                            out = Some((img, t));
                        }
                    },
                    None,
                );
                if too_large {
                    self.warn_once("imgsize", "Images that are too large were skipped");
                }
                if let Some((img, t)) = out {
                    self.picture(img, t);
                }
            }
            Image::Stencil(s) => {
                let mut out: Option<(image::RgbaImage, Affine)> = None;
                let mut color = None;
                if let Some(c) = match &s_paint(&s) {
                    Some(p) => self.paint_rgb(p),
                    None => None,
                } {
                    color = Some(c);
                }
                let Some(color) = color else {
                    return;
                };
                let room = self.pixels_left();
                let mut too_large = false;
                s.with_stencil(
                    |luma, _| {
                        let t = props.transform
                            * Affine::scale_non_uniform(
                                f64::from(luma.scale_factors.0),
                                f64::from(luma.scale_factors.1),
                            );
                        let (w, h) = (luma.width, luma.height);
                        let n = (w as usize) * (h as usize);
                        if w == 0 || h == 0 || w > MAX_IMAGE_EDGE || h > MAX_IMAGE_EDGE || luma.data.len() != n {
                            return;
                        }
                        if n as u64 > room {
                            too_large = true;
                            return;
                        }
                        let mut buf = Vec::with_capacity(n * 4);
                        for v in &luma.data {
                            buf.extend_from_slice(&[color.r, color.g, color.b, *v]);
                        }
                        if let Some(img) = image::RgbaImage::from_raw(w, h, buf) {
                            out = Some((img, t));
                        }
                    },
                    None,
                );
                if too_large {
                    self.warn_once("imgsize", "Images that are too large were skipped");
                }
                if let Some((img, t)) = out {
                    self.picture(img, t);
                }
            }
        }
    }

    fn pop_clip(&mut self) {
        self.clips.pop();
    }

    fn pop_transparency_group(&mut self) {}

    fn draw_rect(&mut self, rect: &KRect, props: DrawProps<'a>, draw_mode: &DrawMode) {
        self.path(&rect.to_path(0.1), &props, draw_mode);
    }
}

/// The polygon (without a repeated end point) as counter-clockwise when it
/// is convex, else `None`.
pub(crate) fn convex_ccw(pts: &[(f64, f64)]) -> Option<Vec<(f64, f64)>> {
    let mut p: Vec<(f64, f64)> = pts.to_vec();
    if p.len() > 1 && p.first() == p.last() {
        p.pop();
    }
    if p.len() < 3 {
        return None;
    }
    let n = p.len();
    let cross = |i: usize| {
        let (a, b, c) = (p[i], p[(i + 1) % n], p[(i + 2) % n]);
        (b.0 - a.0) * (c.1 - b.1) - (b.1 - a.1) * (c.0 - b.0)
    };
    let (mut pos, mut neg) = (false, false);
    for i in 0..n {
        let c = cross(i);
        if c > 1e-6 {
            pos = true;
        } else if c < -1e-6 {
            neg = true;
        }
    }
    if pos && neg {
        return None;
    }
    // y grows downwards, but only consistency matters: make `cross > 0` the inside.
    if neg {
        p.reverse();
    }
    Some(p)
}

/// Signed distance-like side of `p` from edge a->b: >= 0 is inside.
fn side(a: (f64, f64), b: (f64, f64), p: (f64, f64)) -> f64 {
    (b.0 - a.0) * (p.1 - a.1) - (b.1 - a.1) * (p.0 - a.0)
}

fn inside_convex(c: &[(f64, f64)], p: (f64, f64)) -> bool {
    let n = c.len();
    (0..n).all(|i| side(c[i], c[(i + 1) % n], p) >= -1e-6)
}

fn clip_polygon(pts: &[(f64, f64)], c: &[(f64, f64)]) -> Vec<(f64, f64)> {
    let mut out = pts.to_vec();
    let n = c.len();
    for i in 0..n {
        let (a, b) = (c[i], c[(i + 1) % n]);
        let input = std::mem::take(&mut out);
        let m = input.len();
        for j in 0..m {
            let (p, q) = (input[j], input[(j + 1) % m]);
            let (sp, sq) = (side(a, b, p), side(a, b, q));
            if sp >= 0.0 {
                out.push(p);
            }
            if (sp >= 0.0) != (sq >= 0.0) {
                let t = sp / (sp - sq);
                out.push((p.0 + t * (q.0 - p.0), p.1 + t * (q.1 - p.1)));
            }
        }
        if out.is_empty() {
            break;
        }
    }
    out
}

fn clip_polyline(pts: &[(f64, f64)], c: &[(f64, f64)]) -> Vec<Vec<(f64, f64)>> {
    let mut lines: Vec<Vec<(f64, f64)>> = Vec::new();
    let n = c.len();
    for w in pts.windows(2) {
        let (p, q) = (w[0], w[1]);
        let (mut t0, mut t1) = (0.0f64, 1.0f64);
        let mut ok = true;
        for i in 0..n {
            let (a, b) = (c[i], c[(i + 1) % n]);
            let (sp, sq) = (side(a, b, p), side(a, b, q));
            if sp < 0.0 && sq < 0.0 {
                ok = false;
                break;
            }
            if sp < 0.0 {
                t0 = t0.max(sp / (sp - sq));
            } else if sq < 0.0 {
                t1 = t1.min(sp / (sp - sq));
            }
        }
        if !ok || t0 > t1 {
            continue;
        }
        let at = |t: f64| (p.0 + t * (q.0 - p.0), p.1 + t * (q.1 - p.1));
        let (a, b) = (at(t0), at(t1));
        match lines.last_mut() {
            Some(l) if t0 == 0.0 && l.last() == Some(&p) => l.push(b),
            _ => lines.push(vec![a, b]),
        }
    }
    lines
}

/// The paint of a stencil image.
fn s_paint<'a>(s: &hayro::hayro_interpret::StencilImage<'a, '_>) -> Option<Paint<'a>> {
    let mut p = None;
    s.with_stencil(|_, paint| p = Some(paint.clone()), Some((1, 1)));
    p
}

/// Stroke width, dashes, caps and joins as Fig attributes. `scale` takes the
/// line width from user space to points.
fn apply_stroke(st: &mut Style, s: &StrokeProps, scale: f64) {
    let w_pt = f64::from(s.line_width) * scale;
    let w_in = if w_pt.is_finite() { w_pt / 72.0 } else { 0.0 };
    // geom::stroke_width: thickness 1 is 1/160 inch, t above 1 is (t - 1)/80.
    st.thickness = if w_in <= 0.0 {
        rustfig_model::LineWidth::ONE
    } else {
        rustfig_model::LineWidth::whole(((w_in * 80.0).round() as i32 + 1).clamp(1, 500))
    };
    if w_in < 1.5 / 160.0 {
        st.thickness = rustfig_model::LineWidth::ONE;
    }
    st.cap = match s.line_cap {
        Cap::Butt => CapStyle::Butt,
        Cap::Round => CapStyle::Round,
        Cap::Square => CapStyle::Projecting,
    };
    st.join = match s.line_join {
        Join::Miter => JoinStyle::Miter,
        Join::Round => JoinStyle::Round,
        Join::Bevel => JoinStyle::Bevel,
    };
    let dash: Vec<f64> = s
        .dash_array
        .iter()
        .map(|d| f64::from(*d) * scale)
        .filter(|d| d.is_finite() && *d > 0.0)
        .collect();
    if let Some(&d) = dash.first() {
        let gap = dash.get(1).copied().unwrap_or(d);
        let wp = w_pt.max(0.01);
        let to_80 = |pt: f64| (pt / 72.0 * 80.0).clamp(1.0, 10_000.0);
        if d <= 1.5 * wp {
            st.line = LineKind::Dotted;
            st.style_val = to_80(d + gap).round();
        } else {
            st.line = LineKind::Dashed;
            st.style_val = to_80(d).round();
        }
    }
}

/// A subpath in Fig units: its flattened points, whether it was closed and
/// the ellipse it draws when it is an axis-aligned one.
#[derive(Clone)]
pub(crate) struct SubPath {
    pub(crate) points: Vec<(f64, f64)>,
    pub(crate) closed: bool,
    ellipse: Option<((f64, f64), f64, f64)>,
}

/// Split a path (already in Fig units) into flattened subpaths. `false`
/// when it has coordinates that are not finite or too large.
pub(crate) fn split_subpaths(path: &BezPath) -> (Vec<SubPath>, bool) {
    let mut groups: Vec<Vec<PathEl>> = Vec::new();
    for el in path.elements() {
        match el {
            PathEl::MoveTo(_) => groups.push(vec![*el]),
            _ => {
                if let Some(g) = groups.last_mut() {
                    g.push(*el);
                }
            }
        }
        let pts: &[KPoint] = match el {
            PathEl::MoveTo(p) | PathEl::LineTo(p) => std::slice::from_ref(p),
            PathEl::QuadTo(a, b) => &[*a, *b],
            PathEl::CurveTo(a, b, c) => &[*a, *b, *c],
            PathEl::ClosePath => &[],
        };
        if pts
            .iter()
            .any(|p| !(p.x.is_finite() && p.y.is_finite()) || p.x.abs() > MAX_COORD || p.y.abs() > MAX_COORD)
        {
            return (Vec::new(), false);
        }
    }
    let mut out = Vec::new();
    for g in groups {
        let closed = matches!(g.last(), Some(PathEl::ClosePath));
        let ellipse = ellipse_of(&g);
        let mut points: Vec<(f64, f64)> = Vec::new();
        let mut capped = false;
        hayro::kurbo::flatten(g.iter().copied(), 1.0, |el| match el {
            PathEl::MoveTo(p) | PathEl::LineTo(p) => {
                if points.len() < MAX_PATH_POINTS {
                    points.push((p.x, p.y));
                } else {
                    capped = true;
                }
            }
            _ => {}
        });
        out.push(SubPath {
            points,
            closed,
            ellipse,
        });
    }
    (out, true)
}

/// An axis-aligned ellipse drawn as four cubic segments (the usual
/// Bezier circle, control points at 0.5523 of the radius).
fn ellipse_of(g: &[PathEl]) -> Option<((f64, f64), f64, f64)> {
    let mut curves = Vec::new();
    let mut start = None;
    for el in g {
        match el {
            PathEl::MoveTo(p) => start = Some(*p),
            PathEl::CurveTo(a, b, c) => curves.push((*a, *b, *c)),
            PathEl::ClosePath => {}
            _ => return None,
        }
    }
    let start = start?;
    if curves.len() != 4 {
        return None;
    }
    let ends: Vec<KPoint> = curves.iter().map(|c| c.2).collect();
    let all = [start, ends[0], ends[1], ends[2]];
    let (x0, x1) = (
        all.iter().map(|p| p.x).fold(f64::MAX, f64::min),
        all.iter().map(|p| p.x).fold(f64::MIN, f64::max),
    );
    let (y0, y1) = (
        all.iter().map(|p| p.y).fold(f64::MAX, f64::min),
        all.iter().map(|p| p.y).fold(f64::MIN, f64::max),
    );
    let (rx, ry) = ((x1 - x0) / 2.0, (y1 - y0) / 2.0);
    let (cx, cy) = ((x0 + x1) / 2.0, (y0 + y1) / 2.0);
    if rx < 1.0 || ry < 1.0 || (ends[2].x - start.x).abs() > 1.0 && (ends[3].x - start.x).abs() > 1.0 {
        return None;
    }
    if (ends[3].x - start.x).hypot(ends[3].y - start.y) > 1.0 {
        return None;
    }
    // Every segment end sits at an extreme point.
    let on_axis = |p: KPoint| {
        ((p.x - cx).abs() < 1.0 && ((p.y - cy).abs() - ry).abs() < 1.0)
            || ((p.y - cy).abs() < 1.0 && ((p.x - cx).abs() - rx).abs() < 1.0)
    };
    if !all.iter().all(|p| on_axis(*p)) {
        return None;
    }
    // Control points: 0.5523 of the radius along the tangent.
    let kappa = 0.552_284_75;
    let mut prev = start;
    for (a, b, c) in &curves {
        let horizontal_first = (prev.y - cy).abs() < 1.0 && (prev.x - cx).abs() > 1.0;
        let (da, db) = if horizontal_first {
            // leaves along y at a left/right extreme
            ((a.y - prev.y).abs(), (b.x - c.x).abs())
        } else {
            ((a.x - prev.x).abs(), (b.y - c.y).abs())
        };
        let (ra, rb) = if horizontal_first { (ry, rx) } else { (rx, ry) };
        if (da - kappa * ra).abs() > 0.03 * ra + 1.0 || (db - kappa * rb).abs() > 0.03 * rb + 1.0 {
            return None;
        }
        prev = *c;
    }
    Some(((cx, cy), rx, ry))
}

/// The Fig object a subpath makes, if it makes one.
pub(crate) fn subpath_object(sp: &SubPath, style: Style, fill: bool) -> Option<Object> {
    if let Some(((cx, cy), rx, ry)) = sp.ellipse {
        let center = Point::new(cx.round(), cy.round());
        let (rx, ry) = (rx.round().max(1.0), ry.round().max(1.0));
        let circle = (rx - ry).abs() <= 1.0;
        return Some(Object::new(ObjectKind::Ellipse(Ellipse {
            kind: if circle {
                EllipseKind::CircleRadius
            } else {
                EllipseKind::EllipseRadii
            },
            style,
            direction: 1,
            angle: 0.0,
            center,
            radii: if circle { Point::new(rx, rx) } else { Point::new(rx, ry) },
            start: center,
            end: Point::new(center.x + rx, center.y + if circle { rx } else { ry }),
        })));
    }
    let mut pts: Vec<(f64, f64)> = Vec::with_capacity(sp.points.len());
    for &(x, y) in &sp.points {
        let q = (x.round(), y.round());
        if pts.last() != Some(&q) {
            pts.push(q);
        }
    }
    let closed = sp.closed || fill || (pts.len() > 3 && pts.first() == pts.last());
    if closed && pts.len() > 1 && pts.first() == pts.last() {
        pts.pop();
    }
    if pts.len() < 2 {
        return None;
    }
    let p: Vec<Point> = pts.iter().map(|&(x, y)| Point::new(x, y)).collect();
    if closed && pts.len() == 4 {
        let near = |a: f64, b: f64| (a - b).abs() <= 1.0;
        let (a, b, c, d) = (pts[0], pts[1], pts[2], pts[3]);
        let rect = (near(a.0, b.0) && near(b.1, c.1) && near(c.0, d.0) && near(d.1, a.1))
            || (near(a.1, b.1) && near(b.0, c.0) && near(c.1, d.1) && near(d.0, a.0));
        if rect {
            return Some(Object::new(ObjectKind::Polyline(Polyline::rect(style, p[0], p[2]))));
        }
    }
    let kind = if closed && p.len() >= 3 {
        PolyKind::Polygon
    } else {
        PolyKind::Polyline
    };
    Some(Object::new(ObjectKind::Polyline(Polyline::new(kind, style, p))))
}

// ------------------------------------------------- clipping and holes

/// A subpath ready to become one object: its fill (area fill) and line
/// (pen) and whether a fill closes an open path.
pub(crate) struct Piece {
    pub(crate) sp: SubPath,
    pub(crate) fill: bool,
    pub(crate) line: bool,
    pub(crate) close: bool,
}

/// The object of a piece in `style` (the style of the whole path).
pub(crate) fn piece_object(p: &Piece, mut style: Style) -> Option<Object> {
    if !p.line {
        style.thickness = rustfig_model::LineWidth::ZERO;
    }
    if !p.fill {
        style.area_fill = -1;
    }
    subpath_object(&p.sp, style, p.close)
}

/// Whether the subpath lies inside every (convex) clip polygon.
pub(crate) fn inside_clips(sp: &SubPath, clips: &[Vec<(f64, f64)>]) -> bool {
    let (mut x0, mut y0, mut x1, mut y1) = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
    for &(x, y) in &sp.points {
        x0 = x0.min(x);
        y0 = y0.min(y);
        x1 = x1.max(x);
        y1 = y1.max(y);
    }
    clips.iter().all(|c| {
        // Inside when the bounding box's corners are all inside the convex clip.
        [(x0, y0), (x1, y0), (x1, y1), (x0, y1)]
            .iter()
            .all(|&p| inside_convex(c, p))
    })
}

/// A subpath cut to the clip polygons (convex, counter-clockwise as
/// [`convex_ccw`] makes them): the fill by Sutherland-Hodgman and the line,
/// kept apart so that no line runs along the cut, by parametric clipping.
/// Nothing is cut when the subpath is inside; nothing is left when it is
/// outside. `close` is whether a fill closes an open subpath.
pub(crate) fn clip_pieces(sp: SubPath, fill: bool, line: bool, close: bool, clips: &[Vec<(f64, f64)>]) -> Vec<Piece> {
    if clips.is_empty() || inside_clips(&sp, clips) {
        return vec![Piece { sp, fill, line, close }];
    }
    let mut out = Vec::new();
    if fill {
        let mut pts = sp.points.clone();
        for c in clips {
            pts = clip_polygon(&pts, c);
            if pts.len() < 3 {
                break;
            }
        }
        if pts.len() >= 3 {
            out.push(Piece {
                sp: SubPath {
                    points: pts,
                    closed: true,
                    ellipse: None,
                },
                fill: true,
                line: false,
                close: true,
            });
        }
    }
    if line {
        let mut ring = sp.points;
        if sp.closed {
            if let Some(&first) = ring.first() {
                ring.push(first);
            }
        }
        let mut parts = vec![ring];
        for c in clips {
            parts = parts.iter().flat_map(|p| clip_polyline(p, c)).collect();
        }
        for points in parts {
            out.push(Piece {
                sp: SubPath {
                    points,
                    closed: false,
                    ellipse: None,
                },
                fill: false,
                line: true,
                close: false,
            });
        }
    }
    out
}

/// Most rings and ring points one path's holes are worked out for.
const MAX_RINGS: usize = 2_000;
const MAX_RING_POINTS: usize = 60_000;
/// Most point pairs looked at in all when joining holes to outer rings.
const MAX_BRIDGE_WORK: usize = 400_000_000;

/// What to draw for one ring of a path with holes.
pub(crate) enum Ring {
    /// The subpath as it is (index into the subpaths).
    Plain(usize),
    /// The subpath's line only, without fill.
    Outline(usize),
    /// An outer ring with its holes joined by zero-width bridges: fill only.
    Keyhole(SubPath),
}

pub(crate) enum Holes {
    /// No ring is a hole.
    None,
    /// Too many rings or points to work out.
    TooBig,
    /// Holes joined; draw these.
    Done(Vec<Ring>),
}

fn signed_area(p: &[(f64, f64)]) -> f64 {
    let n = p.len();
    (0..n)
        .map(|i| {
            let (a, b) = (p[i], p[(i + 1) % n]);
            a.0 * b.1 - b.0 * a.1
        })
        .sum::<f64>()
        / 2.0
}

/// The winding number of a polygon around a point.
fn winding(poly: &[(f64, f64)], p: (f64, f64)) -> i32 {
    let n = poly.len();
    let mut w = 0;
    for i in 0..n {
        let (a, b) = (poly[i], poly[(i + 1) % n]);
        let left = (b.0 - a.0) * (p.1 - a.1) - (p.0 - a.0) * (b.1 - a.1);
        if a.1 <= p.1 {
            if b.1 > p.1 && left > 0.0 {
                w += 1;
            }
        } else if b.1 <= p.1 && left < 0.0 {
            w -= 1;
        }
    }
    w
}

/// Whether the open segments a-b and c-d cross in a point of both interiors.
fn segments_cross(a: (f64, f64), b: (f64, f64), c: (f64, f64), d: (f64, f64)) -> bool {
    let o = |p: (f64, f64), q: (f64, f64), r: (f64, f64)| (q.0 - p.0) * (r.1 - p.1) - (q.1 - p.1) * (r.0 - p.0);
    let (d1, d2, d3, d4) = (o(a, b, c), o(a, b, d), o(c, d, a), o(c, d, b));
    d1 * d2 < 0.0 && d3 * d4 < 0.0
}

/// Which rings of a filled path are holes (even-odd: odd nesting depth;
/// non-zero: the winding drops to zero inside them) and the pieces to draw
/// instead: each outer ring with its holes joined to it by a zero-width
/// bridge from the nearest vertex and back, so that one polygon fills
/// around the holes. With a stroke the rings are also drawn as lines
/// without fill, so the bridge shows no line. A hole that cannot be joined
/// without crossing another ring stays a separate ring.
pub(crate) fn resolve_holes(subs: &[SubPath], evenodd: bool, stroked: bool) -> Holes {
    if subs.len() > MAX_RINGS || subs.iter().map(|s| s.points.len()).sum::<usize>() > MAX_RING_POINTS {
        return Holes::TooBig;
    }
    // Each ring as a polygon without a repeated end point.
    let polys: Vec<Option<Vec<(f64, f64)>>> = subs
        .iter()
        .map(|s| {
            let mut p = s.points.clone();
            if p.len() > 1 && p.first() == p.last() {
                p.pop();
            }
            (p.len() >= 3 && signed_area(&p).abs() > 1e-9).then_some(p)
        })
        .collect();
    let bbox = |p: &[(f64, f64)]| {
        p.iter().fold((f64::MAX, f64::MAX, f64::MIN, f64::MIN), |b, q| {
            (b.0.min(q.0), b.1.min(q.1), b.2.max(q.0), b.3.max(q.1))
        })
    };
    let boxes: Vec<(f64, f64, f64, f64)> = polys
        .iter()
        .map(|p| p.as_deref().map_or((0.0, 0.0, 0.0, 0.0), bbox))
        .collect();
    let areas: Vec<f64> = polys.iter().map(|p| p.as_deref().map_or(0.0, signed_area)).collect();
    let test: Vec<(f64, f64)> = polys
        .iter()
        .map(|p| p.as_deref().and_then(|p| p.first().copied()).unwrap_or((0.0, 0.0)))
        .collect();
    let near = |j: usize, p: (f64, f64)| {
        let b = boxes[j];
        p.0 >= b.0 && p.0 <= b.2 && p.1 >= b.1 && p.1 <= b.3
    };
    #[derive(Clone, Copy, PartialEq)]
    enum Kind {
        Outer,
        Hole,
        Other,
    }
    let kinds: Vec<Kind> = (0..polys.len())
        .map(|i| {
            if polys[i].is_none() {
                return Kind::Other;
            }
            let w: i32 = (0..polys.len())
                .filter(|&j| j != i && near(j, test[i]))
                .filter_map(|j| polys[j].as_deref().map(|p| (j, p)))
                .map(|(_, p)| {
                    if evenodd {
                        i32::from(winding(p, test[i]) != 0)
                    } else {
                        winding(p, test[i])
                    }
                })
                .sum();
            let s = if areas[i] > 0.0 { 1 } else { -1 };
            if evenodd {
                if w % 2 == 0 {
                    Kind::Outer
                } else {
                    Kind::Hole
                }
            } else if w == 0 {
                Kind::Outer
            } else if w + s == 0 {
                Kind::Hole
            } else {
                Kind::Other
            }
        })
        .collect();
    // The smallest outer ring around each hole.
    let mut holes_of: Vec<Vec<usize>> = vec![Vec::new(); polys.len()];
    let mut parent: Vec<Option<usize>> = vec![None; polys.len()];
    for i in (0..polys.len()).filter(|&i| kinds[i] == Kind::Hole) {
        let best = (0..polys.len())
            .filter(|&j| j != i && kinds[j] == Kind::Outer && near(j, test[i]))
            .filter(|&j| polys[j].as_deref().is_some_and(|p| winding(p, test[i]) != 0))
            .min_by(|&a, &b| areas[a].abs().total_cmp(&areas[b].abs()));
        if let Some(j) = best {
            parent[i] = Some(j);
            holes_of[j].push(i);
        }
    }
    if parent.iter().all(Option::is_none) {
        return Holes::None;
    }
    let mut work = 0usize;
    let mut joined = vec![false; polys.len()];
    let mut keyholes: Vec<Option<Vec<(f64, f64)>>> = vec![None; polys.len()];
    for o in 0..polys.len() {
        if holes_of[o].is_empty() {
            continue;
        }
        let Some(outer) = polys[o].as_deref() else {
            continue;
        };
        let mut cur: Vec<(f64, f64)> = outer.to_vec();
        let sign = areas[o].signum();
        let mut any = false;
        for &h in &holes_of[o] {
            let Some(hp) = polys[h].as_deref() else {
                continue;
            };
            // The hole runs against the outer ring (needed for non-zero).
            let mut hole: Vec<(f64, f64)> = hp.to_vec();
            if areas[h].signum() == sign {
                hole.reverse();
            }
            // Candidate bridges: from a few hole vertices to the nearest
            // vertex of the polygon so far, nearest first.
            let step = (hole.len() / 4).max(1);
            let mut best: Vec<(f64, usize, usize)> = Vec::new();
            for j in (0..hole.len()).step_by(step) {
                let b = hole[j];
                let near = cur
                    .iter()
                    .enumerate()
                    .map(|(i, a)| ((a.0 - b.0).powi(2) + (a.1 - b.1).powi(2), i))
                    .min_by(|x, y| x.0.total_cmp(&y.0));
                if let Some((d, i)) = near {
                    best.push((d, i, j));
                }
            }
            best.sort_by(|x, y| x.0.total_cmp(&y.0));
            work = work.saturating_add(cur.len().saturating_mul(best.len() + 2));
            if work > MAX_BRIDGE_WORK {
                break;
            }
            // The first of them whose bridge crosses no ring edge (only
            // holes whose box meets the bridge's are looked at).
            let clear = |a: (f64, f64), b: (f64, f64)| {
                let edges_ok = |ring: &[(f64, f64)]| {
                    let n = ring.len();
                    (0..n).all(|k| {
                        let (c, d) = (ring[k], ring[(k + 1) % n]);
                        c == a || c == b || d == a || d == b || !segments_cross(a, b, c, d)
                    })
                };
                let (bx0, by0, bx1, by1) = (a.0.min(b.0), a.1.min(b.1), a.0.max(b.0), a.1.max(b.1));
                edges_ok(&cur)
                    && edges_ok(&hole)
                    && holes_of[o].iter().filter(|&&k| k != h).all(|&k| {
                        let q = boxes[k];
                        q.0 > bx1 || q.2 < bx0 || q.1 > by1 || q.3 < by0 || polys[k].as_deref().is_none_or(edges_ok)
                    })
            };
            let pick = best.iter().find(|&&(_, i, j)| clear(cur[i], hole[j]));
            let Some(&(_, i, j)) = pick else {
                continue;
            };
            let m = hole.len();
            let mut merged: Vec<(f64, f64)> = Vec::with_capacity(cur.len() + m + 2);
            merged.extend_from_slice(&cur[..=i]);
            merged.extend((0..=m).map(|k| hole[(j + k) % m]));
            merged.extend_from_slice(&cur[i..]);
            cur = merged;
            joined[h] = true;
            any = true;
        }
        if any {
            keyholes[o] = Some(cur);
        }
    }
    if !joined.iter().any(|&j| j) {
        return Holes::None;
    }
    let mut out = Vec::new();
    for i in 0..polys.len() {
        if let Some(points) = keyholes[i].take() {
            out.push(Ring::Keyhole(SubPath {
                points,
                closed: true,
                ellipse: None,
            }));
            if stroked {
                out.push(Ring::Outline(i));
            }
        } else if joined[i] {
            if stroked {
                out.push(Ring::Outline(i));
            }
        } else {
            out.push(Ring::Plain(i));
        }
    }
    Holes::Done(out)
}

/// The Fig font nearest to a PDF font and whether it is a PostScript font:
/// by the font's name (`/BaseFont`, subset prefix removed), then by the
/// descriptor flags (FixedPitch 1, Serif 2, Italic 64, ForceBold 1<<18), then
/// by what the font program says.
pub(crate) fn map_font(
    name: Option<&str>,
    flags: Option<u32>,
    font: Option<&hayro::hayro_interpret::font::OutlineFontData>,
) -> (i32, bool) {
    let name = name
        .map(|n| {
            n.split_once('+')
                .filter(|(p, _)| p.len() == 6)
                .map_or(n, |(_, r)| r)
                .to_ascii_lowercase()
        })
        .unwrap_or_default();
    let has = |s: &[&str]| s.iter().any(|k| name.contains(k));
    let flag = |bit: u32| flags.is_some_and(|f| f & bit != 0);
    // Symbol fonts only where they really are (CMMI letters are italic text).
    if has(&["symbol", "cmsy", "cmex", "msam", "msbm", "stix-math"]) && !has(&["symbolneu"]) {
        return (32, true);
    }
    if has(&["dingbats"]) {
        return (34, true);
    }
    if has(&["chancery"]) {
        return (33, true);
    }
    let bold = has(&["bold", "black", "heavy", "demi", "cmbx", "cmssbx", "cmb10", "extrabold"])
        || (has(&["medi"]) && !has(&["medium"]))
        || flag(1 << 18)
        || font.and_then(|f| f.weight).is_some_and(|w| w >= 600);
    let italic = has(&[
        "italic", "ital", "oblique", "slant", "cmti", "cmsl", "cmmi", "cmitt", "cmbxti", "cmssi",
    ]) || flag(64)
        || font.is_some_and(|f| f.is_italic);
    let named: Option<i32> = if has(&["avantgarde", "gothic"]) {
        Some(4)
    } else if has(&["bookman"]) {
        Some(8)
    } else if has(&[
        "courier",
        "mono",
        "nimbusmon",
        "consolas",
        "typewriter",
        "cmtt",
        "cmitt",
        "menlo",
        "inconsolata",
        "lmmono",
    ]) {
        Some(12)
    } else if has(&["narrow"]) {
        Some(20)
    } else if has(&["newcentury", "century"]) {
        Some(24)
    } else if has(&["palatino", "palladio", "palat", "pagella"]) {
        Some(28)
    } else if has(&[
        "helvetica",
        "arial",
        "sans",
        "cmss",
        "calibri",
        "verdana",
        "swiss",
        "tahoma",
        "segoe",
        "lato",
        "roboto",
        "nimbussan",
        "lmsans",
        "heros",
    ]) {
        Some(16)
    } else if has(&[
        "times",
        "cmr",
        "cmmi",
        "cmbx",
        "cmti",
        "cmsl",
        "serif",
        "roman",
        "georgia",
        "garamond",
        "minion",
        "cambria",
        "nimbusrom",
        "termes",
        "lmroman",
    ]) {
        Some(0)
    } else {
        None
    };
    let base = named.unwrap_or_else(|| {
        if flag(1) || font.is_some_and(|f| f.is_monospace) {
            12
        } else if flags.is_some_and(|f| f & 2 == 0) || font.is_some_and(|f| !f.is_serif) {
            16
        } else {
            0
        }
    });
    (base + if bold { 2 } else { 0 } + i32::from(italic), true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn garbage_is_an_error() {
        assert!(import(b"%PDF-1.4 garbage", 1, "x").is_err());
        assert!(page_count(b"nothing").is_err());
        assert!(!is_pdf(b"#FIG 3.2"));
        assert!(is_pdf(b"%PDF-1.7\n"));
    }

    #[test]
    fn fonts_map_by_name_and_flags() {
        let m = |n: &str, f: Option<u32>| map_font(Some(n), f, None).0;
        assert_eq!(m("ABCDEF+CMR10", None), 0);
        assert_eq!(m("ABCDEF+CMBX12", Some(4)), 2);
        assert_eq!(m("CMTI10", None), 1);
        assert_eq!(m("NimbusRomNo9L-Medi", Some(6)), 2);
        assert_eq!(m("NimbusRomNo9L-ReguItal", Some(70)), 1);
        assert_eq!(m("NimbusMonL-Regu", Some(6)), 12);
        assert_eq!(m("CMMI10", None), 1, "math italic letters stay Times Italic");
        assert_eq!(m("CMSY10", None), 32);
        assert_eq!(m("CMTT10", None), 12);
        assert_eq!(m("CMSS10", None), 16);
        assert_eq!(m("Helvetica-BoldOblique", None), 19);
        assert_eq!(m("Courier-Bold", None), 14);
        assert_eq!(m("Mystery", Some(1)), 12, "FixedPitch");
        assert_eq!(m("Mystery", Some(2 | 64)), 1, "serif italic");
        assert_eq!(m("Mystery", Some(0)), 16, "no serif flag: sans");
        assert_eq!(m("Mystery", Some(1 << 18)), 18, "ForceBold on a sans fallback");
    }

    #[test]
    fn stroke_widths_follow_fig() {
        let mut st = Style::default();
        apply_stroke(
            &mut st,
            &StrokeProps {
                line_width: 1.0,
                ..StrokeProps::default()
            },
            1.0,
        );
        // 1 pt = 1.11 / 80 inch: thickness 2.
        assert_eq!(st.thickness, rustfig_model::LineWidth::whole(2));
        apply_stroke(
            &mut st,
            &StrokeProps {
                line_width: 0.45,
                ..StrokeProps::default()
            },
            1.0,
        );
        assert_eq!(st.thickness, rustfig_model::LineWidth::ONE);
    }

    /// A one-page PDF with the content stream, the xref left to the reader's
    /// reconstruction.
    fn pdf_with(content: &str) -> Vec<u8> {
        format!(
            "%PDF-1.4\n1 0 obj<</Type/Catalog/Pages 2 0 R>>endobj\n\
             2 0 obj<</Type/Pages/Kids[3 0 R]/Count 1>>endobj\n\
             3 0 obj<</Type/Page/Parent 2 0 R/MediaBox[0 0 100 100]/Contents 4 0 R/Resources<<>>>>endobj\n\
             4 0 obj<</Length {}>>stream\n{content}\nendstream endobj\ntrailer<</Root 1 0 R/Size 5>>\n%%EOF\n",
            content.len()
        )
        .into_bytes()
    }

    #[test]
    fn evenodd_donut_in_a_pdf_keeps_its_hole() {
        let pdf = pdf_with("0 g 10 10 m 90 10 l 90 90 l 10 90 l h 30 30 m 70 30 l 70 70 l 30 70 l h f*");
        let r = import(&pdf, 1, "t").unwrap();
        assert_eq!(r.doc.objects.len(), 1, "{:?}", r.warnings);
        let ObjectKind::Polyline(p) = &r.doc.objects[0].kind else {
            panic!("a polygon");
        };
        assert!(p.points.len() >= 10, "outer ring, bridge and hole in one polygon");
    }

    #[test]
    fn rectangular_clip_in_a_pdf_cuts_the_shape() {
        let pdf = pdf_with("0 0 50 100 re W n 0 g 20 20 m 80 20 l 80 80 l 20 80 l h f");
        let r = import(&pdf, 1, "t").unwrap();
        let ObjectKind::Polyline(p) = &r.doc.objects[0].kind else {
            panic!("a polygon");
        };
        assert!(
            p.points.iter().all(|q| q.x <= 50.0 * 1200.0 / 72.0 + 1.0),
            "{:?}",
            p.points
        );
    }
}
