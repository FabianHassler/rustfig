//! SVG import (plan G7): an SVG file as editable Fig objects.
//!
//! usvg resolves CSS, transforms, `use` and shapes; this module walks its
//! tree and makes Fig lines, polygons, boxes, arc-boxes, ellipses, texts and
//! pictures from it. User units are CSS pixels (96 per inch) and become Fig
//! units (1200 per inch) with y down, as in SVG. Curves are flattened
//! (tolerance one Fig unit) except exact circles, ellipses and rounded
//! rectangles. Fig has no holes: a filled path with holes becomes a keyhole
//! polygon per outer ring (a zero-width bridge to each hole), with the rings
//! also drawn as lines when stroked. Fully transparent and hidden content is
//! skipped. A convex clip path (a rectangle, mostly) cuts the shapes under
//! it; other clip paths, masks, filters and partial transparency are
//! dropped, one warning each. Gradients become their average color. An SVG is
//! untrusted input: object, point and image sizes are capped, external files
//! are read only from the SVG's own folder, and everything returns `Result`.

use super::pdf::{
    clip_pieces, convex_ccw, inside_clips, map_font, piece_object, resolve_holes, split_subpaths, Holes, LatexMark,
    Ring, SubPath,
};
use hayro::kurbo::{Affine, BezPath, PathEl, Point as KPoint};
use rustfig_geom::Point;
use rustfig_model::{
    text_flags, CapStyle, ColorRef, Document, Ellipse, EllipseKind, JoinStyle, Justify, LineKind, Object, ObjectKind,
    Picture, PolyKind, Polyline, Rgb, Style, Text,
};
use std::io::Read;
use std::sync::{Arc, OnceLock};

/// Most objects one import creates.
const MAX_OBJECTS: usize = super::pdf::MAX_OBJECTS;
/// Largest SVG text after unpacking an svgz, in bytes.
const MAX_SVG_BYTES: u64 = 64 << 20;
/// Fig units per CSS pixel (1200 per inch, 96 pixels per inch).
const K: f64 = 1200.0 / 96.0;
/// Coordinates beyond this (Fig units) are not drawn.
const MAX_COORD: f64 = 1.0e7;
/// Most image pixels one import keeps in all (memory cap).
const MAX_IMAGE_PIXELS: u64 = 100_000_000;
/// Deepest nesting of groups and nested SVG images followed.
const MAX_DEPTH: usize = 200;
/// Deepest element nesting accepted in the XML.
const MAX_NESTING: usize = 256;
/// Largest external image file read next to the SVG, in bytes (none are read on the web).
#[cfg_attr(target_arch = "wasm32", allow(dead_code))]
const MAX_EXTERNAL_BYTES: u64 = 64 << 20;

/// What the import made.
pub struct Imported {
    /// The figure: objects and user colors.
    pub doc: Document,
    /// The SVG's raster images as PNG files: (file name, bytes); the picture
    /// objects name them.
    pub images: Vec<(String, Vec<u8>)>,
    /// What was dropped or approximated.
    pub warnings: Vec<String>,
}

/// Whether the data looks like an SVG or SVGZ file (`<svg` within the first
/// 4 KB, also inside a gzip stream).
pub fn is_svg(bytes: &[u8]) -> bool {
    let has_svg = |head: &[u8]| head.windows(4).any(|w| w == b"<svg");
    if bytes.starts_with(&[0x1f, 0x8b]) {
        let mut head = Vec::new();
        let ok = flate2::read::GzDecoder::new(bytes)
            .take(4096)
            .read_to_end(&mut head)
            .is_ok();
        return ok && has_svg(&head);
    }
    has_svg(bytes.get(..bytes.len().min(4096)).unwrap_or(bytes))
}

/// The SVG text of the file: svgz unpacked up to [`MAX_SVG_BYTES`].
fn unpack(bytes: &[u8]) -> Result<Vec<u8>, String> {
    if !bytes.starts_with(&[0x1f, 0x8b]) {
        return Ok(bytes.to_vec());
    }
    let mut out = Vec::new();
    flate2::read::GzDecoder::new(bytes)
        .take(MAX_SVG_BYTES + 1)
        .read_to_end(&mut out)
        .map_err(|_| "the compressed SVG is damaged".to_string())?;
    if out.len() as u64 > MAX_SVG_BYTES {
        return Err("the SVG is too large".into());
    }
    Ok(out)
}

/// The deepest element nesting of the XML text, counted without parsing it
/// (comments and CDATA skipped). usvg and its XML parser recurse per level,
/// so a very deep document could overflow the stack.
fn nesting(data: &[u8]) -> usize {
    let (mut depth, mut deepest, mut i) = (0usize, 0usize, 0usize);
    while i < data.len() {
        if data[i] != b'<' {
            i += 1;
            continue;
        }
        let rest = &data[i..];
        let skip_to = |end: &[u8]| rest.windows(end.len()).position(|w| w == end).map(|n| n + end.len());
        let adv = if rest.starts_with(b"<!--") {
            skip_to(b"-->")
        } else if rest.starts_with(b"<![CDATA[") {
            skip_to(b"]]>")
        } else if rest.starts_with(b"<?") || rest.starts_with(b"<!") {
            skip_to(b">")
        } else {
            // A tag: ends at the first '>' outside quotes.
            let mut quote = 0u8;
            let mut end = None;
            for (j, &c) in rest.iter().enumerate().skip(1) {
                if quote != 0 {
                    if c == quote {
                        quote = 0;
                    }
                } else if c == b'"' || c == b'\'' {
                    quote = c;
                } else if c == b'>' {
                    end = Some(j);
                    break;
                }
            }
            if let Some(j) = end {
                if rest.get(1) == Some(&b'/') {
                    depth = depth.saturating_sub(1);
                } else if rest.get(j.saturating_sub(1)) != Some(&b'/') {
                    depth += 1;
                    deepest = deepest.max(depth);
                }
                Some(j + 1)
            } else {
                None
            }
        };
        match adv {
            Some(n) => i += n,
            None => break,
        }
    }
    deepest
}

/// The fonts usvg lays text out with: the built-in ones (no system fonts, so
/// the import does not depend on the machine). Only the layout needs them;
/// the Fig text keeps the font family's name, mapped to a Fig font.
fn fontdb() -> Arc<usvg::fontdb::Database> {
    static DB: OnceLock<Arc<usvg::fontdb::Database>> = OnceLock::new();
    DB.get_or_init(|| {
        let mut db = usvg::fontdb::Database::new();
        db.load_font_data(epaint_default_fonts::UBUNTU_LIGHT.to_vec());
        db.load_font_data(epaint_default_fonts::HACK_REGULAR.to_vec());
        let family = |db: &usvg::fontdb::Database, needle: &str| {
            db.faces()
                .find(|f| f.post_script_name.contains(needle))
                .and_then(|f| f.families.first().map(|(n, _)| n.clone()))
        };
        if let Some(n) = family(&db, "Ubuntu") {
            db.set_serif_family(n.clone());
            db.set_sans_serif_family(n.clone());
            db.set_cursive_family(n.clone());
            db.set_fantasy_family(n);
        }
        if let Some(n) = family(&db, "Hack") {
            db.set_monospace_family(n);
        }
        Arc::new(db)
    })
    .clone()
}

/// The usvg options: 96 dpi, built-in fonts, and external images only from
/// `dir` (no absolute paths, no `..`, size capped; none on the web).
fn options(dir: Option<&std::path::Path>) -> usvg::Options<'static> {
    let mut opt = usvg::Options {
        fontdb: fontdb(),
        ..usvg::Options::default()
    };
    opt.font_family = "serif".to_string();
    opt.resources_dir = dir.map(std::path::Path::to_path_buf);
    // Data URIs: raster images only, by their magic bytes. A nested SVG or
    // svgz would be unpacked without a cap and skip the nesting check.
    opt.image_href_resolver.resolve_data = Box::new(|_, data, _| {
        if data.len() as u64 > MAX_EXTERNAL_BYTES {
            return None;
        }
        image_kind(Arc::try_unwrap(data).unwrap_or_else(|a| a.as_ref().clone()))
    });
    #[cfg(not(target_arch = "wasm32"))]
    {
        let base = dir.map(std::path::Path::to_path_buf);
        opt.image_href_resolver.resolve_string = Box::new(move |href, _| {
            let base = base.as_ref()?;
            let rel = std::path::Path::new(href);
            let plain = rel
                .components()
                .all(|c| matches!(c, std::path::Component::Normal(_) | std::path::Component::CurDir));
            if !plain || rel.is_absolute() || href.contains('\0') {
                return None;
            }
            let path = base.join(rel);
            if std::fs::metadata(&path).ok()?.len() > MAX_EXTERNAL_BYTES {
                return None;
            }
            let data = std::fs::read(path).ok()?;
            image_kind(data)
        });
    }
    #[cfg(target_arch = "wasm32")]
    {
        opt.image_href_resolver.resolve_string = Box::new(|_, _| None);
    }
    opt
}

/// A raster file's bytes as the usvg image kind of its format (never an SVG).
fn image_kind(data: Vec<u8>) -> Option<usvg::ImageKind> {
    let data = Arc::new(data);
    if data.starts_with(b"\x89PNG") {
        Some(usvg::ImageKind::PNG(data))
    } else if data.starts_with(&[0xff, 0xd8]) {
        Some(usvg::ImageKind::JPEG(data))
    } else if data.starts_with(b"GIF8") {
        Some(usvg::ImageKind::GIF(data))
    } else if data.starts_with(b"RIFF") && data.get(8..12) == Some(b"WEBP") {
        Some(usvg::ImageKind::WEBP(data))
    } else {
        None
    }
}

/// An SVG file as Fig objects. `stem` names the pictures (`stem-1.png`);
/// `dir` is the folder external images are read from.
pub fn import(bytes: &[u8], stem: &str, dir: Option<&std::path::Path>) -> Result<Imported, String> {
    crate::guard::catch(|| import_inner(bytes, stem, dir)).map_err(|e| format!("the SVG cannot be imported ({e})"))?
}

fn import_inner(bytes: &[u8], stem: &str, dir: Option<&std::path::Path>) -> Result<Imported, String> {
    let data = unpack(bytes)?;
    if nesting(&data) > MAX_NESTING {
        return Err("the SVG is nested too deeply".into());
    }
    let tree = usvg::Tree::from_data(&data, &options(dir)).map_err(|e| format!("not a usable SVG: {e}"))?;
    let size = tree.size();
    if !(size.width().is_finite() && size.height().is_finite()) || size.width() > 1.0e6 || size.height() > 1.0e6 {
        return Err("the drawing size is not usable".into());
    }
    let mut imp = Importer {
        latex: latex_groups(&data),
        doc: Document::new(),
        objects: Vec::new(),
        images: Vec::new(),
        warnings: Vec::new(),
        warned: Vec::new(),
        stem: stem.to_string(),
        image_pixels: 0,
        depth: 999,
        rank: 0,
        clips: Vec::new(),
        out_of_colors: false,
        capped: false,
    };
    // The root viewport clips everything, as in browsers: a rectangular clip.
    let (pw, ph) = (f64::from(size.width()) * K, f64::from(size.height()) * K);
    if let Some(page) = convex_ccw(&[(0.0, 0.0), (pw, 0.0), (pw, ph), (0.0, ph)]) {
        imp.clips.push(page);
    }
    imp.group(tree.root(), Affine::IDENTITY, 0);
    Ok(imp.finish())
}

struct Importer {
    /// The LaTeX texts RustFig typeset into the SVG, by their group's id.
    latex: std::collections::HashMap<String, LatexMark>,
    doc: Document,
    objects: Vec<Object>,
    images: Vec<(String, Vec<u8>)>,
    warnings: Vec<String>,
    warned: Vec<&'static str>,
    stem: String,
    image_pixels: u64,
    /// The depth the next object goes to and the highest xfig type rank on it.
    depth: i32,
    rank: u8,
    /// The convex clip polygons (Fig units) of the enclosing groups.
    clips: Vec<Vec<(f64, f64)>>,
    out_of_colors: bool,
    capped: bool,
}

/// A usvg transform as a kurbo one.
fn affine(t: usvg::Transform) -> Affine {
    Affine::new([
        f64::from(t.sx),
        f64::from(t.ky),
        f64::from(t.kx),
        f64::from(t.sy),
        f64::from(t.tx),
        f64::from(t.ty),
    ])
}

fn finite(a: Affine) -> bool {
    a.as_coeffs().iter().all(|c| c.is_finite())
}

/// Pixels per user unit of a transform.
fn scale_of(a: Affine) -> f64 {
    let c = a.as_coeffs();
    (c[0] * c[3] - c[1] * c[2]).abs().sqrt()
}

impl Importer {
    fn warn_once(&mut self, key: &'static str, msg: &str) {
        if !self.warned.contains(&key) {
            self.warned.push(key);
            self.warnings.push(msg.to_string());
        }
    }

    fn finish(mut self) -> Imported {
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

    /// The color of a paint; gradients become the average of their stops,
    /// patterns gray, each with a warning.
    fn paint_rgb(&mut self, paint: &usvg::Paint, opacity: f32) -> Option<Rgb> {
        if opacity <= 0.0 {
            return None;
        }
        if opacity < 1.0 {
            self.warn_once("alpha", "Transparency is ignored: translucent shapes are drawn solid");
        }
        match paint {
            usvg::Paint::Color(c) => Some(Rgb::new(c.red, c.green, c.blue)),
            usvg::Paint::LinearGradient(g) => self.gradient(g.stops()),
            usvg::Paint::RadialGradient(g) => self.gradient(g.stops()),
            usvg::Paint::Pattern(p) => {
                self.warn_once("pattern", "Patterns are drawn in their ink color, solid");
                Some(pattern_ink(p.root(), 0).unwrap_or(Rgb::new(128, 128, 128)))
            }
        }
    }

    fn gradient(&mut self, stops: &[usvg::Stop]) -> Option<Rgb> {
        self.warn_once("gradient", "Gradients are drawn in their average color");
        if stops.is_empty() {
            return None;
        }
        let n = stops.len() as f64;
        let avg =
            |f: fn(&usvg::Color) -> u8| (stops.iter().map(|s| f64::from(f(&s.color()))).sum::<f64>() / n).round() as u8;
        Some(Rgb::new(avg(|c| c.red), avg(|c| c.green), avg(|c| c.blue)))
    }

    fn group(&mut self, g: &usvg::Group, base: Affine, depth: usize) {
        if self.capped {
            return;
        }
        if depth > MAX_DEPTH {
            self.warn_once("deep", "Groups nested too deeply were skipped");
            return;
        }
        if g.opacity().get() <= 0.0 {
            return;
        }
        // A LaTeX text RustFig typeset: the text instead of its glyphs.
        if let Some(m) = self.latex.get(g.id()).cloned() {
            self.latex_text(&m, base * affine(g.abs_transform()));
            return;
        }
        let mut clipped = false;
        if let Some(c) = g.clip_path() {
            match self.clip_polygon(c, g, base) {
                Some(poly) => {
                    self.clips.push(poly);
                    clipped = true;
                }
                None => self.warn_once(
                    "clip",
                    "Clipping to a shape that is not convex is ignored: clipped drawings are shown whole",
                ),
            }
        }
        if g.mask().is_some() {
            self.warn_once("mask", "Masks are ignored");
        }
        if !g.filters().is_empty() {
            self.warn_once("filter", "Filters are ignored");
        }
        if g.opacity().get() < 1.0 {
            self.warn_once("alpha", "Transparency is ignored: translucent shapes are drawn solid");
        }
        for n in g.children() {
            if self.objects.len() >= MAX_OBJECTS {
                self.capped = true;
                return;
            }
            match n {
                usvg::Node::Group(g) => self.group(g, base, depth + 1),
                usvg::Node::Path(p) => self.path(p, base),
                usvg::Node::Text(t) => self.text(t, base, depth),
                usvg::Node::Image(i) => self.image(i, base, depth),
            }
        }
        if clipped {
            self.clips.pop();
        }
    }

    /// `m` (in the group's user units) as a special text; `t` maps user
    /// units to CSS pixels.
    fn latex_text(&mut self, m: &LatexMark, t: Affine) {
        if !finite(t) {
            return;
        }
        let at = |x: f64, y: f64| {
            let p = t * KPoint::new(x, y);
            (p.x * K, p.y * K)
        };
        let (x, y) = m.origin;
        let o = at(x, y);
        // The baseline direction through the transform (y down).
        let d = at(x + m.angle.cos(), y - m.angle.sin());
        let (dx, dy) = (d.0 - o.0, d.1 - o.1);
        let scale = (dx * dx + dy * dy).sqrt();
        let mut m = m.clone();
        m.origin = o;
        m.angle = (-dy).atan2(dx);
        if scale.is_finite() && scale > 0.0 {
            m.size = (m.size * scale).clamp(0.1, 1000.0);
        }
        let color = self.color(m.rgb);
        self.push(Object::new(ObjectKind::Text(m.text(color))));
    }

    /// Whether a box (Fig units) lies wholly outside one of the active clips.
    fn box_outside_clips(&self, x0: f64, y0: f64, x1: f64, y1: f64) -> bool {
        self.clips.iter().any(|c| {
            let (mut cx0, mut cy0, mut cx1, mut cy1) = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
            for &(x, y) in c {
                cx0 = cx0.min(x);
                cy0 = cy0.min(y);
                cx1 = cx1.max(x);
                cy1 = cy1.max(y);
            }
            x1 < cx0 || x0 > cx1 || y1 < cy0 || y0 > cy1
        })
    }

    /// The clip path as one convex polygon in Fig units; `None` when it is
    /// more than one convex shape (or has a clip path of its own).
    fn clip_polygon(&self, c: &usvg::ClipPath, g: &usvg::Group, base: Affine) -> Option<Vec<(f64, f64)>> {
        if c.clip_path().is_some() {
            return None;
        }
        let mut shapes = c.root().children().iter();
        let (Some(usvg::Node::Path(p)), None) = (shapes.next(), shapes.next()) else {
            return None;
        };
        // The clip lives in the user space of the clipped element (its own transform included).
        let t = Affine::scale(K) * base * affine(g.abs_transform()) * affine(c.transform()) * affine(p.abs_transform());
        if !finite(t) {
            return None;
        }
        let (subs, ok) = split_subpaths(&bez(p.data(), t));
        match subs.as_slice() {
            [one] if ok => convex_ccw(&one.points),
            // A convex region with small holes (fig2dev's SVG clips a line
            // under its arrowhead: the page minus the arrow's tip): the
            // region without its holes; the arrowhead is drawn over the line.
            [outer, holes @ ..] if ok => {
                let ring = convex_ccw(&outer.points)?;
                let (mut x0, mut y0, mut x1, mut y1) = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
                for (x, y) in &ring {
                    (x0, y0, x1, y1) = (x0.min(*x), y0.min(*y), x1.max(*x), y1.max(*y));
                }
                let inside = holes
                    .iter()
                    .flat_map(|h| h.points.iter())
                    .all(|(x, y)| (x0..=x1).contains(x) && (y0..=y1).contains(y));
                inside.then_some(ring)
            }
            _ => None,
        }
    }

    // ------------------------------------------------------------ paths

    fn path(&mut self, p: &usvg::Path, base: Affine) {
        if !p.is_visible() {
            return;
        }
        let t = base * affine(p.abs_transform());
        if !finite(t) {
            return;
        }
        let fill = p.fill().and_then(|f| self.paint_rgb(f.paint(), f.opacity().get()));
        let stroke = p
            .stroke()
            .and_then(|s| self.paint_rgb(s.paint(), s.opacity().get()).map(|c| (s, c)));
        if fill.is_none() && stroke.is_none() {
            return;
        }
        let pen = stroke.map_or_else(|| fill.unwrap_or(Rgb::new(0, 0, 0)), |(_, c)| c);
        let pen_color = self.color(pen);
        let fill_color = fill.map_or(pen_color, |c| self.color(c));
        let mut style = Style {
            pen_color,
            fill_color,
            thickness: rustfig_model::LineWidth::ZERO,
            area_fill: if fill.is_some() { 20 } else { -1 },
            ..Style::default()
        };
        if let Some((s, _)) = stroke {
            apply_stroke(&mut style, s, scale_of(t));
        }
        let m = Affine::scale(K) * t;
        let path = bez(p.data(), m);
        let groups = split_groups(&path);
        let stroked = stroke.is_some();
        let evenodd = p.fill().is_some_and(|f| f.rule() == usvg::FillRule::EvenOdd);
        let mut rings: Vec<Ring> = (0..groups.len()).map(Ring::Plain).collect();
        if fill.is_some() && groups.len() > 1 {
            let (subs, ok) = split_subpaths(&path);
            if ok && subs.len() == groups.len() {
                match resolve_holes(&subs, evenodd, stroked) {
                    Holes::Done(r) => rings = r,
                    Holes::TooBig => self.warn_once(
                        "holes",
                        "Filled shapes with holes become separate shapes (Fig has no holes)",
                    ),
                    Holes::None => {}
                }
            }
        }
        let outline = Style { area_fill: -1, ..style };
        for ring in rings {
            match ring {
                Ring::Plain(i) => {
                    if let Some(g) = groups.get(i) {
                        self.subpath(g, style, fill.is_some(), stroked);
                    }
                }
                Ring::Outline(i) => {
                    if let Some(g) = groups.get(i) {
                        self.subpath(g, outline, false, true);
                    }
                }
                Ring::Keyhole(sp) => self.emit(sp, true, false, true, style),
            }
        }
    }

    /// A subpath as objects, cut to the clip paths.
    fn emit(&mut self, sp: SubPath, fill: bool, line: bool, close: bool, style: Style) {
        let clips = self.clips.clone();
        for piece in clip_pieces(sp, fill, line, close, &clips) {
            if let Some(o) = piece_object(&piece, style) {
                self.push(o);
            }
        }
    }

    /// One subpath: an exact rounded box or ellipse (when not cut by a
    /// clip path), else flattened.
    fn subpath(&mut self, g: &[PathEl], style: Style, fill: bool, stroked: bool) {
        if g.iter().any(|el| !el_finite(el)) {
            return;
        }
        let (subs, ok) = split_subpaths(&BezPath::from_vec(g.to_vec()));
        if !ok {
            return;
        }
        // An open path stays a polyline: Fig fills it as if closed and
        // strokes only the open line, as SVG does.
        let closed = matches!(g.last(), Some(PathEl::ClosePath));
        let cut = !self.clips.is_empty() && subs.iter().any(|sp| !inside_clips(sp, &self.clips));
        if !cut {
            if let Some(o) = round_box(g, style) {
                self.push(o);
                return;
            }
            if let Some(o) = ellipse_object(g, style) {
                self.push(o);
                return;
            }
        }
        for sp in subs {
            if cut {
                self.emit(sp, fill, stroked || !fill, fill && closed, style);
            } else if let Some(o) = piece_object(
                &super::pdf::Piece {
                    sp,
                    fill,
                    line: true,
                    close: fill && closed,
                },
                style,
            ) {
                self.push(o);
            }
        }
    }

    // ------------------------------------------------------------- text

    fn text(&mut self, t: &usvg::Text, base: Affine, depth: usize) {
        if self.simple_text(t, base) {
            return;
        }
        self.warn_once("glyphs", "Text that Fig cannot lay out became outlines");
        self.group(t.flattened(), base, depth + 1);
    }

    /// Texts made from the chunks of `t`; `false` when the layout is too
    /// complex (text on a path, vertical, mixed styles in one chunk,
    /// per-letter rotation), then the caller draws the outlines.
    fn simple_text(&mut self, t: &usvg::Text, base: Affine) -> bool {
        if t.writing_mode() != usvg::WritingMode::LeftToRight
            || t.rotate().iter().any(|r| *r != 0.0)
            || t.chunks().is_empty()
        {
            return false;
        }
        let m = base * affine(t.abs_transform());
        if !finite(m) {
            return true;
        }
        let mut out: Vec<Text> = Vec::new();
        for ch in t.chunks() {
            if !matches!(ch.text_flow(), usvg::TextFlow::Linear) {
                return false;
            }
            let Some(first) = ch.spans().first() else {
                continue;
            };
            let same = ch.spans().iter().all(|s| {
                s.font().families() == first.font().families()
                    && s.font().weight() == first.font().weight()
                    && s.font().style() == first.font().style()
                    && s.font_size() == first.font_size()
                    && s.fill().map(|f| f.paint().clone()) == first.fill().map(|f| f.paint().clone())
                    && s.letter_spacing() == 0.0
            });
            if !same || first.small_caps() {
                return false;
            }
            let Some(f) = first.fill() else {
                continue;
            };
            let Some(rgb) = self.paint_rgb(f.paint(), f.opacity().get()) else {
                continue;
            };
            if ch.spans().iter().any(|s| {
                let d = s.decoration();
                d.underline().is_some() || d.overline().is_some() || d.line_through().is_some()
            }) {
                self.warn_once("decoration", "Underlines and strike-through are dropped");
            }
            let c = m.as_coeffs();
            let size = f64::from(first.font_size().get()) * c[0].hypot(c[1]) * 0.75;
            if !(0.5..=4000.0).contains(&size) {
                return false;
            }
            let angle = (-c[1]).atan2(c[0]);
            let angle = if angle < 0.0 {
                angle + std::f64::consts::TAU
            } else {
                angle
            };
            let at = m * KPoint::new(f64::from(ch.x().unwrap_or(0.0)), f64::from(ch.y().unwrap_or(0.0)));
            let (x, y) = (at.x * K, at.y * K);
            if !(x.is_finite() && y.is_finite()) || x.abs() > MAX_COORD || y.abs() > MAX_COORD {
                continue;
            }
            let text: String = ch
                .text()
                .chars()
                .map(|c| if c.is_control() { ' ' } else { c })
                .collect();
            if text.trim().is_empty() {
                continue;
            }
            let (font, ps) = fig_font(first.font());
            // Symbol and ZapfDingbats texts store the glyph's code, not Unicode.
            let text: String = if font == 32 || font == 34 {
                text.chars()
                    .map(|c| rustfig_text::symbol_tables::store_char(font, c).unwrap_or(c))
                    .collect()
            } else {
                text
            };
            if text.chars().any(|c| c as u32 > 0xFF) {
                self.warn_once(
                    "latin1",
                    "Characters outside Latin-1 are kept, but Fig's PostScript fonts cannot show them",
                );
            }
            let color = self.color(rgb);
            out.push(Text {
                justify: match ch.anchor() {
                    usvg::TextAnchor::Start => Justify::Left,
                    usvg::TextAnchor::Middle => Justify::Center,
                    usvg::TextAnchor::End => Justify::Right,
                },
                color,
                depth: 50,
                pen_style: -1,
                font,
                size: (size * 10.0).round() / 10.0,
                angle,
                flags: if ps { text_flags::POSTSCRIPT } else { 0 },
                height: 0.0,
                length: 0.0,
                origin: Point::new(x.round(), y.round()),
                text,
                local_font: None,
            });
        }
        if t.dx().iter().chain(t.dy()).any(|d| *d != 0.0) {
            self.warn_once("dxdy", "Letter offsets (dx, dy) in text are ignored");
        }
        for x in out {
            // About how far the text reaches from its origin (Fig units).
            let reach = x.text.chars().count() as f64 * x.size * 10.0 + x.size * 17.0;
            let (ox, oy) = (x.origin.x, x.origin.y);
            if self.box_outside_clips(ox - reach, oy - reach, ox + reach, oy + reach) {
                continue;
            }
            self.push(Object::new(ObjectKind::Text(x)));
        }
        true
    }

    // ----------------------------------------------------------- images

    fn image(&mut self, im: &usvg::Image, base: Affine, depth: usize) {
        if !im.is_visible() {
            return;
        }
        let t = base * affine(im.abs_transform());
        if !finite(t) {
            return;
        }
        let kind = match im.kind() {
            usvg::ImageKind::SVG(tree) => {
                if depth + 1 > MAX_DEPTH / 10 {
                    self.warn_once("deep", "Groups nested too deeply were skipped");
                } else {
                    self.group(tree.root(), t, depth + 10);
                }
                return;
            }
            usvg::ImageKind::JPEG(d) | usvg::ImageKind::PNG(d) | usvg::ImageKind::GIF(d) | usvg::ImageKind::WEBP(d) => {
                d.clone()
            }
        };
        let (w, h) = (f64::from(im.size().width()), f64::from(im.size().height()));
        let Some(rgba) = decode(&kind) else {
            self.warn_once("imgfmt", "Images in a format Fig cannot read were skipped");
            return;
        };
        self.picture(rgba, t, w, h);
    }

    fn picture(&mut self, rgba: image::RgbaImage, t: Affine, w: f64, h: f64) {
        let max = f64::from(crate::import::MAX_PICTURE_EDGE);
        let (pw, ph) = (rgba.width(), rgba.height());
        self.image_pixels += u64::from(pw) * u64::from(ph);
        if pw == 0 || ph == 0 || f64::from(pw) > max || f64::from(ph) > max || self.image_pixels > MAX_IMAGE_PIXELS {
            self.warn_once("imgsize", "Images that are too large were skipped");
            return;
        }
        let m = Affine::scale(K) * t;
        let pts = [
            m * KPoint::new(0.0, 0.0),
            m * KPoint::new(w, 0.0),
            m * KPoint::new(w, h),
            m * KPoint::new(0.0, h),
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
            flipped = c[0] < 0.0;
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
        let name = format!("{}-{}.png", self.stem, self.images.len() + 1);
        let xs = pts.iter().map(|p| p.x);
        let ys = pts.iter().map(|p| p.y);
        let (x0, x1) = (xs.clone().fold(f64::MAX, f64::min), xs.fold(f64::MIN, f64::max));
        let (y0, y1) = (ys.clone().fold(f64::MAX, f64::min), ys.fold(f64::MIN, f64::max));
        if self.box_outside_clips(x0, y0, x1, y1) {
            return;
        }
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

/// Raster bytes (PNG, JPEG, GIF) as RGBA, within the picture size cap.
fn decode(data: &[u8]) -> Option<image::RgbaImage> {
    let reader = image::ImageReader::new(std::io::Cursor::new(data))
        .with_guessed_format()
        .ok()?;
    let (w, h) = reader.into_dimensions().ok()?;
    if w == 0 || h == 0 || w > crate::import::MAX_PICTURE_EDGE || h > crate::import::MAX_PICTURE_EDGE {
        return None;
    }
    Some(image::load_from_memory(data).ok()?.to_rgba8())
}

/// The Fig font of an SVG font: the first family that names a known font
/// (Times, Helvetica, Courier, ... or the generic serif, sans-serif,
/// monospace), with bold and italic from weight and style.
fn fig_font(f: &usvg::Font) -> (i32, bool) {
    let name_of = |fam: &usvg::FontFamily| match fam {
        usvg::FontFamily::Serif => "serif".to_string(),
        usvg::FontFamily::SansSerif => "sans-serif".to_string(),
        usvg::FontFamily::Monospace => "monospace".to_string(),
        usvg::FontFamily::Cursive => "chancery".to_string(),
        usvg::FontFamily::Fantasy => "serif".to_string(),
        usvg::FontFamily::Named(n) => n.clone(),
    };
    // A name is known when the descriptor flags do not change its font.
    let known = |n: &str| map_font(Some(n), Some(1), None).0 == map_font(Some(n), Some(0), None).0;
    let family = f
        .families()
        .iter()
        .map(name_of)
        .find(|n| known(n))
        .unwrap_or_else(|| "times".to_string());
    let bold = f.weight() >= 600;
    let italic = f.style() != usvg::FontStyle::Normal;
    let name = format!(
        "{family}{}{}",
        if bold { " bold" } else { "" },
        if italic { " italic" } else { "" }
    );
    map_font(Some(&name), None, None)
}

/// The color of the first solid fill or stroke in a pattern's tile.
fn pattern_ink(g: &usvg::Group, depth: usize) -> Option<Rgb> {
    if depth > 20 {
        return None;
    }
    for n in g.children() {
        let solid = |p: &usvg::Paint| match p {
            usvg::Paint::Color(c) => Some(Rgb::new(c.red, c.green, c.blue)),
            _ => None,
        };
        let found = match n {
            usvg::Node::Group(g) => pattern_ink(g, depth + 1),
            usvg::Node::Path(p) => p
                .stroke()
                .and_then(|s| solid(s.paint()))
                .or_else(|| p.fill().and_then(|f| solid(f.paint()))),
            _ => None,
        };
        if found.is_some() {
            return found;
        }
    }
    None
}

/// Stroke width, dashes, caps and joins as Fig attributes. `scale` takes the
/// line width from user units to pixels.
fn apply_stroke(st: &mut Style, s: &usvg::Stroke, scale: f64) {
    let w_px = f64::from(s.width().get()) * scale;
    let w_in = if w_px.is_finite() { w_px / 96.0 } else { 0.0 };
    // geom::stroke_width: thickness 1 is 1/160 inch, t above 1 is (t - 1)/80.
    st.thickness = if w_in <= 0.0 || w_in < 1.5 / 160.0 {
        rustfig_model::LineWidth::ONE
    } else {
        rustfig_model::LineWidth::whole(((w_in * 80.0).round() as i32 + 1).clamp(1, 500))
    };
    st.cap = match s.linecap() {
        usvg::LineCap::Butt => CapStyle::Butt,
        usvg::LineCap::Round => CapStyle::Round,
        usvg::LineCap::Square => CapStyle::Projecting,
    };
    st.join = match s.linejoin() {
        usvg::LineJoin::Miter | usvg::LineJoin::MiterClip => JoinStyle::Miter,
        usvg::LineJoin::Round => JoinStyle::Round,
        usvg::LineJoin::Bevel => JoinStyle::Bevel,
    };
    let dash: Vec<f64> = s
        .dasharray()
        .unwrap_or(&[])
        .iter()
        .map(|d| f64::from(*d) * scale)
        .filter(|d| d.is_finite() && *d > 0.0)
        .collect();
    if let Some(&d) = dash.first() {
        let gap = dash.get(1).copied().unwrap_or(d);
        let wp = w_px.max(0.01);
        let to_80 = |px: f64| (px / 96.0 * 80.0).clamp(1.0, 10_000.0);
        if d <= 1.5 * wp {
            st.line = LineKind::Dotted;
            st.style_val = to_80(d + gap).round();
        } else {
            st.line = LineKind::Dashed;
            st.style_val = to_80(d).round();
        }
    }
}

// --------------------------------------------------------------- geometry

fn kp(p: usvg::tiny_skia_path::Point, m: Affine) -> KPoint {
    m * KPoint::new(f64::from(p.x), f64::from(p.y))
}

/// A usvg path as a kurbo path, transformed by `m`.
fn bez(path: &usvg::tiny_skia_path::Path, m: Affine) -> BezPath {
    use usvg::tiny_skia_path::PathSegment as S;
    let mut out = BezPath::new();
    for s in path.segments() {
        match s {
            S::MoveTo(p) => out.move_to(kp(p, m)),
            S::LineTo(p) => out.line_to(kp(p, m)),
            S::QuadTo(a, b) => out.quad_to(kp(a, m), kp(b, m)),
            S::CubicTo(a, b, c) => out.curve_to(kp(a, m), kp(b, m), kp(c, m)),
            S::Close => out.close_path(),
        }
    }
    out
}

fn el_finite(el: &PathEl) -> bool {
    let ok = |p: &KPoint| p.x.is_finite() && p.y.is_finite() && p.x.abs() <= MAX_COORD && p.y.abs() <= MAX_COORD;
    match el {
        PathEl::MoveTo(p) | PathEl::LineTo(p) => ok(p),
        PathEl::QuadTo(a, b) => ok(a) && ok(b),
        PathEl::CurveTo(a, b, c) => ok(a) && ok(b) && ok(c),
        PathEl::ClosePath => true,
    }
}

/// The path split at its `MoveTo`s.
fn split_groups(path: &BezPath) -> Vec<Vec<PathEl>> {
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
    }
    groups
}

fn end_of(el: &PathEl) -> Option<KPoint> {
    match el {
        PathEl::MoveTo(p) | PathEl::LineTo(p) | PathEl::QuadTo(_, p) | PathEl::CurveTo(_, _, p) => Some(*p),
        PathEl::ClosePath => None,
    }
}

/// A rectangle with equal round corners (the arcs as one cubic each) as an
/// arc-box; `None` for anything else.
fn round_box(g: &[PathEl], style: Style) -> Option<Object> {
    let mut pts = vec![];
    let mut curves = 0;
    let mut cur = None;
    let mut segs: Vec<(KPoint, &PathEl)> = Vec::new();
    for el in g {
        match el {
            PathEl::MoveTo(p) => {
                if cur.is_some() {
                    return None;
                }
                cur = Some(*p);
                pts.push(*p);
            }
            PathEl::LineTo(p) => {
                let from = cur?;
                // A zero-length closing line is no side.
                if (p.x - from.x).hypot(p.y - from.y) >= 0.5 {
                    segs.push((from, el));
                }
                cur = Some(*p);
            }
            PathEl::CurveTo(_, _, p) => {
                segs.push((cur?, el));
                curves += 1;
                cur = Some(*p);
            }
            PathEl::QuadTo(..) => return None,
            PathEl::ClosePath => {}
        }
    }
    if curves != 4 || segs.len() > 8 || segs.len() < 5 {
        return None;
    }
    let (mut x0, mut y0, mut x1, mut y1) = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
    let mut radius = 0.0;
    for (from, el) in &segs {
        let to = end_of(el)?;
        for p in [from, &to] {
            x0 = x0.min(p.x);
            y0 = y0.min(p.y);
            x1 = x1.max(p.x);
            y1 = y1.max(p.y);
        }
        match el {
            PathEl::LineTo(_) => {
                if (to.x - from.x).abs() > 1.0 && (to.y - from.y).abs() > 1.0 {
                    return None;
                }
            }
            PathEl::CurveTo(a, b, _) => {
                let (dx, dy) = ((to.x - from.x).abs(), (to.y - from.y).abs());
                if (dx - dy).abs() > 1.5 || dx < 1.0 {
                    return None;
                }
                let kappa = 0.552_284_75 * dx;
                let ca = (
                    (a.x - from.x).abs().max((a.y - from.y).abs()),
                    (a.x - from.x).abs().min((a.y - from.y).abs()),
                );
                let cb = (
                    (b.x - to.x).abs().max((b.y - to.y).abs()),
                    (b.x - to.x).abs().min((b.y - to.y).abs()),
                );
                for c in [ca, cb] {
                    if (c.0 - kappa).abs() > 0.04 * dx + 1.0 || c.1 > 1.0 {
                        return None;
                    }
                }
                if radius == 0.0 {
                    radius = dx;
                } else if (radius - dx).abs() > 1.5 {
                    return None;
                }
            }
            _ => return None,
        }
    }
    let _ = pts;
    if radius < 1.0 || x1 - x0 < 2.0 * radius - 1.5 || y1 - y0 < 2.0 * radius - 1.5 {
        return None;
    }
    // Every side and arc starts and ends on the bounding box.
    let on_box = |p: KPoint| {
        ((p.x - x0).abs() < 1.0 || (p.x - x1).abs() < 1.0) || ((p.y - y0).abs() < 1.0 || (p.y - y1).abs() < 1.0)
    };
    if !segs.iter().all(|(f, e)| on_box(*f) && end_of(e).is_some_and(on_box)) {
        return None;
    }
    let mut pl = Polyline::rect(
        style,
        Point::new(x0.round(), y0.round()),
        Point::new(x1.round(), y1.round()),
    );
    pl.kind = PolyKind::ArcBox;
    // Fig's radius is in 1/80 inch (15 Fig units).
    pl.radius = ((radius / 15.0).round() as i32).max(1);
    Some(Object::new(ObjectKind::Polyline(pl)))
}

/// A closed path of curves only that is an ellipse (any rotation) as an
/// ellipse object; `None` for anything else.
fn ellipse_object(g: &[PathEl], style: Style) -> Option<Object> {
    let mut curves = 0;
    let mut start = None;
    let mut last = None;
    for el in g {
        match el {
            PathEl::MoveTo(p) => {
                if start.is_some() {
                    return None;
                }
                start = Some(*p);
                last = Some(*p);
            }
            PathEl::CurveTo(_, _, p) | PathEl::QuadTo(_, p) => {
                curves += 1;
                last = Some(*p);
            }
            PathEl::LineTo(p) => {
                // Only a zero-length closing line.
                let from = last?;
                if (p.x - from.x).hypot(p.y - from.y) >= 0.5 {
                    return None;
                }
                last = Some(*p);
            }
            PathEl::ClosePath => {}
        }
    }
    let (start, last) = (start?, last?);
    if curves < 4 || (start.x - last.x).hypot(start.y - last.y) > 1.0 {
        return None;
    }
    let mut pts: Vec<(f64, f64)> = Vec::new();
    hayro::kurbo::flatten(g.iter().copied(), 0.1, |el| {
        if let PathEl::MoveTo(p) | PathEl::LineTo(p) = el {
            if pts.len() < 20_000 {
                pts.push((p.x, p.y));
            }
        }
    });
    if pts.len() < 8 {
        return None;
    }
    let (x0, x1) = pts
        .iter()
        .fold((f64::MAX, f64::MIN), |a, p| (a.0.min(p.0), a.1.max(p.0)));
    let (y0, y1) = pts
        .iter()
        .fold((f64::MAX, f64::MIN), |a, p| (a.0.min(p.1), a.1.max(p.1)));
    let (cx, cy) = ((x0 + x1) / 2.0, (y0 + y1) / 2.0);
    // Least squares for a x^2 + 2 b x y + c y^2 = 1 around the center.
    let (mut s, mut r) = ([[0.0f64; 3]; 3], [0.0f64; 3]);
    for &(px, py) in &pts {
        let (u, v) = (px - cx, py - cy);
        let f = [u * u, 2.0 * u * v, v * v];
        for i in 0..3 {
            for j in 0..3 {
                s[i][j] += f[i] * f[j];
            }
            r[i] += f[i];
        }
    }
    let sol = solve3(s, r)?;
    let (a, b, c) = (sol[0], sol[1], sol[2]);
    let mean = (a + c) / 2.0;
    let disc = (((a - c) / 2.0).powi(2) + b * b).sqrt();
    let (l_big, l_small) = (mean + disc, mean - disc);
    if !(l_small > 0.0 && l_big.is_finite()) {
        return None;
    }
    let (r_major, r_minor) = (1.0 / l_small.sqrt(), 1.0 / l_big.sqrt());
    // Major axis direction (eigenvector of the small eigenvalue), y down.
    let phi = if b.abs() < 1e-18 && a <= c {
        0.0
    } else if b.abs() < 1e-18 {
        std::f64::consts::FRAC_PI_2
    } else {
        (l_small - a).atan2(b)
    };
    // Every point lies on the fitted ellipse.
    for &(px, py) in &pts {
        let (u, v) = (px - cx, py - cy);
        let q = a * u * u + 2.0 * b * u * v + c * v * v;
        if !q.is_finite() || (q.sqrt() - 1.0).abs() * u.hypot(v) > 1.2 {
            return None;
        }
    }
    let (mut rx, mut ry, mut angle) = (r_major, r_minor, (-phi).rem_euclid(std::f64::consts::PI));
    // Axis-aligned: x radius first, no angle.
    let snap = 0.002;
    if angle < snap || angle > std::f64::consts::PI - snap {
        angle = 0.0;
    } else if (angle - std::f64::consts::FRAC_PI_2).abs() < snap {
        angle = 0.0;
        std::mem::swap(&mut rx, &mut ry);
    }
    let (rx, ry) = (rx.round().max(1.0), ry.round().max(1.0));
    let circle = (rx - ry).abs() <= 1.0;
    let center = Point::new(cx.round(), cy.round());
    Some(Object::new(ObjectKind::Ellipse(Ellipse {
        kind: if circle {
            EllipseKind::CircleRadius
        } else {
            EllipseKind::EllipseRadii
        },
        style,
        direction: 1,
        angle: if circle { 0.0 } else { (angle * 1024.0).round() / 1024.0 },
        center,
        radii: if circle { Point::new(rx, rx) } else { Point::new(rx, ry) },
        start: center,
        end: Point::new(center.x + rx, center.y + if circle { rx } else { ry }),
    })))
}

/// Cramer's rule for a 3x3 system; `None` when it is singular.
fn solve3(m: [[f64; 3]; 3], r: [f64; 3]) -> Option<[f64; 3]> {
    let det = |a: &[[f64; 3]; 3]| {
        a[0][0] * (a[1][1] * a[2][2] - a[1][2] * a[2][1]) - a[0][1] * (a[1][0] * a[2][2] - a[1][2] * a[2][0])
            + a[0][2] * (a[1][0] * a[2][1] - a[1][1] * a[2][0])
    };
    let d = det(&m);
    if !d.is_finite() || d.abs() < 1e-30 {
        return None;
    }
    let mut out = [0.0; 3];
    for (k, o) in out.iter_mut().enumerate() {
        let mut t = m;
        for i in 0..3 {
            t[i][k] = r[i];
        }
        *o = det(&t) / d;
    }
    Some(out)
}

/// The `name="value"` (or `'value'`) attributes of a tag's text, in order.
fn tag_attributes(tag: &str) -> Vec<(&str, &str)> {
    let mut out = Vec::new();
    let mut rest = tag.get(2..).unwrap_or("");
    while out.len() < 64 {
        rest = rest.trim_start();
        let Some(eq) = rest.find('=') else { break };
        let name = rest.get(..eq).unwrap_or("").trim();
        let after = rest.get(eq + 1..).unwrap_or("").trim_start();
        let Some(q) = after.chars().next().filter(|c| *c == '"' || *c == '\'') else {
            break;
        };
        let body = after.get(1..).unwrap_or("");
        let Some(end) = body.find(q) else { break };
        if !name.is_empty() && !name.contains(char::is_whitespace) {
            out.push((name, body.get(..end).unwrap_or("")));
        }
        rest = body.get(end + 1..).unwrap_or("");
    }
    out
}

/// Most LaTeX groups read from one SVG.
const MAX_LATEX_GROUPS: usize = 10_000;

/// The groups RustFig writes around a typeset LaTeX text
/// (`<g id="rustfig-latex-N" class="rustfig-latex" data-rustfig-…>`), by id.
/// usvg keeps only the id, so their attributes are read from the file.
/// Coordinates stay in the group's user units ([`Importer::latex_text`]).
fn latex_groups(data: &[u8]) -> std::collections::HashMap<String, LatexMark> {
    let mut out = std::collections::HashMap::new();
    let text = String::from_utf8_lossy(data);
    let mut pos = 0;
    // Each tag is read once and the scan goes on after it: linear.
    while let Some(rel) = text.get(pos..).and_then(|t| t.find("<g ")) {
        let start = pos + rel;
        let Some(len) = text.get(start..).and_then(|t| t.find('>')) else {
            break;
        };
        pos = start + len + 1;
        let Some(tag) = text.get(start..start + len) else {
            continue;
        };
        if !tag.contains("rustfig-latex") {
            continue;
        }
        let pairs = tag_attributes(tag);
        let attr =
            |name: &str| -> Option<String> { pairs.iter().find(|(n, _)| *n == name).map(|(_, v)| xml_unescape(v)) };
        let num = |name: &str| {
            attr(name)
                .and_then(|v| v.trim().parse::<f64>().ok())
                .filter(|v| v.is_finite())
        };
        let (Some(id), Some(text), Some(rgb)) = (
            attr("id"),
            attr("data-rustfig-text"),
            attr("data-rustfig-color").and_then(|c| Rgb::from_hex(&c)),
        ) else {
            continue;
        };
        if id.is_empty() || text.is_empty() || text.len() > 10_000 {
            continue;
        }
        out.insert(
            id,
            LatexMark {
                text,
                font: num("data-rustfig-font").map_or(0, |f| f as i32),
                ps: attr("data-rustfig-ps").as_deref() == Some("1"),
                size: num("data-rustfig-size").unwrap_or(12.0).clamp(0.1, 1000.0),
                rgb,
                origin: (
                    num("data-rustfig-x").unwrap_or(0.0),
                    num("data-rustfig-y").unwrap_or(0.0),
                ),
                angle: num("data-rustfig-angle").unwrap_or(0.0),
                justify: match num("data-rustfig-justify").map(|j| j as i32) {
                    Some(1) => Justify::Center,
                    Some(2) => Justify::Right,
                    _ => Justify::Left,
                },
                quad: None,
            },
        );
        if out.len() >= MAX_LATEX_GROUPS {
            break;
        }
    }
    out
}

/// XML's character references and the five named entities.
fn xml_unescape(s: &str) -> String {
    let mut o = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(i) = rest.find('&') {
        o.push_str(rest.get(..i).unwrap_or_default());
        let tail = rest.get(i..).unwrap_or_default();
        let Some(end) = tail.find(';').filter(|e| *e <= 10) else {
            o.push('&');
            rest = tail.get(1..).unwrap_or_default();
            continue;
        };
        let ent = tail.get(1..end).unwrap_or_default();
        let ch = match ent {
            "amp" => Some('&'),
            "lt" => Some('<'),
            "gt" => Some('>'),
            "quot" => Some('"'),
            "apos" => Some('\''),
            _ => ent
                .strip_prefix("#x")
                .and_then(|h| u32::from_str_radix(h, 16).ok())
                .or_else(|| ent.strip_prefix('#').and_then(|d| d.parse().ok()))
                .and_then(char::from_u32),
        };
        match ch {
            Some(c) => o.push(c),
            None => o.push_str(tail.get(..=end).unwrap_or_default()),
        }
        rest = tail.get(end + 1..).unwrap_or_default();
    }
    o.push_str(rest);
    o
}

#[cfg(test)]
mod tests {
    use super::*;

    /// fig2dev's SVG clips a line under its arrowhead with the page minus
    /// the arrow's tip: read as the page, without a warning.
    #[test]
    fn convex_clip_with_holes_is_its_outer_ring() {
        let svg = br#"<svg xmlns="http://www.w3.org/2000/svg" width="200" height="200">
<defs><clipPath id="cp0"><path clip-rule="evenodd" d="M 0,0 H 200 V 200 H 0 z M 150,90 170,100 150,110z"/></clipPath></defs>
<g clip-path="url(#cp0)"><path d="M 10 100 L 170 100" stroke="black" fill="none"/></g>
</svg>"#;
        let r = import(svg, "x", None).unwrap();
        assert_eq!(r.doc.objects.len(), 1);
        assert!(r.warnings.iter().all(|w| !w.contains("not convex")), "{:?}", r.warnings);
        // A hole reaching outside the region is no such clip.
        let svg = br#"<svg xmlns="http://www.w3.org/2000/svg" width="200" height="200">
<defs><clipPath id="cp0"><path clip-rule="evenodd" d="M 0,0 H 100 V 100 H 0 z M 150,90 170,100 150,110z"/></clipPath></defs>
<g clip-path="url(#cp0)"><path d="M 10 50 L 90 50" stroke="black" fill="none"/></g>
</svg>"#;
        let r = import(svg, "x", None).unwrap();
        assert!(r.warnings.iter().any(|w| w.contains("not convex")), "{:?}", r.warnings);
    }

    /// A nested SVG in a data URI is never decompressed or followed (gzip bomb).
    #[test]
    fn data_resolver_takes_only_rasters() {
        let opt = options(None);
        let svg = Arc::new(b"<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"1\" height=\"1\"/>".to_vec());
        for mime in ["image/svg+xml", "text/plain", "image/svgz"] {
            assert!(
                (opt.image_href_resolver.resolve_data)(mime, svg.clone(), &opt).is_none(),
                "{mime}"
            );
        }
        let gz = {
            use std::io::Write;
            let mut enc = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
            enc.write_all(&vec![b' '; 1 << 20]).unwrap();
            enc.write_all(b"<svg xmlns=\"http://www.w3.org/2000/svg\"/>").unwrap();
            Arc::new(enc.finish().unwrap())
        };
        assert!((opt.image_href_resolver.resolve_data)("image/svg+xml", gz.clone(), &opt).is_none());
        assert!((opt.image_href_resolver.resolve_data)("text/plain", gz, &opt).is_none());
        let png = Arc::new(b"\x89PNG....".to_vec());
        assert!((opt.image_href_resolver.resolve_data)("image/png", png, &opt).is_some());
    }

    /// A LaTeX group with an empty id does not stand for the root group.
    #[test]
    fn latex_group_with_empty_id_is_ignored() {
        let svg = br##"<svg xmlns="http://www.w3.org/2000/svg" width="200" height="200">
<g id="" class="rustfig-latex" data-rustfig-text="x" data-rustfig-color="#000000"><rect x="10" y="10" width="50" height="50" fill="none" stroke="black"/></g></svg>"##;
        let r = import(svg, "x", None).unwrap();
        assert!(r.doc.objects.iter().all(|o| !matches!(o.kind, ObjectKind::Text(_))));
        assert!(!r.doc.objects.is_empty());
        let marks = latex_groups(svg);
        assert!(marks.is_empty(), "{}", marks.len());
    }

    /// The id is read as an attribute, not from inside another value.
    #[test]
    fn latex_group_id_is_an_exact_attribute() {
        let svg = br##"<g data-rustfig-text="a id='z'" class="rustfig-latex" data-rustfig-color="#000000" xid="no" id="g1">"##;
        let marks = latex_groups(svg);
        assert_eq!(marks.keys().collect::<Vec<_>>(), ["g1"]);
    }

    /// Many unclosed tags read in linear time.
    #[test]
    fn latex_groups_is_linear() {
        let data = "<g ".repeat(2_000_000);
        let t = std::time::Instant::now();
        assert!(latex_groups(data.as_bytes()).is_empty());
        let data = "<g class=\"rustfig-latex\" ".repeat(200_000) + ">";
        assert!(latex_groups(data.as_bytes()).is_empty());
        assert!(t.elapsed().as_secs() < 5, "{:?}", t.elapsed());
    }

    #[test]
    fn garbage_is_an_error() {
        assert!(import(b"<svg", "x", None).is_err());
        assert!(import(b"\x1f\x8bnot gzip", "x", None).is_err());
        assert!(!is_svg(b"#FIG 3.2"));
        assert!(is_svg(
            b"<?xml version=\"1.0\"?>\n<svg xmlns=\"http://www.w3.org/2000/svg\"/>"
        ));
    }

    #[test]
    fn a_rect_and_a_circle() {
        let svg = br##"<svg xmlns="http://www.w3.org/2000/svg" width="96" height="96">
            <rect x="10" y="10" width="20" height="10" fill="#ff0000"/>
            <circle cx="50" cy="50" r="10" fill="none" stroke="#000"/></svg>"##;
        let r = import(svg, "t", None).unwrap();
        assert_eq!(r.doc.objects.len(), 2);
    }

    // ------------------------------------------------ holes, hidden, clips

    fn svg(body: &str) -> String {
        format!(r#"<svg xmlns="http://www.w3.org/2000/svg" width="96" height="96">{body}</svg>"#)
    }

    fn polys(r: &Imported) -> Vec<&Polyline> {
        r.doc
            .objects
            .iter()
            .filter_map(|o| match &o.kind {
                ObjectKind::Polyline(p) => Some(p),
                _ => None,
            })
            .collect()
    }

    /// Whether the point lies in the polygon by the even-odd rule.
    fn even_odd(p: &Polyline, x: f64, y: f64) -> bool {
        let n = p.points.len();
        let mut inside = false;
        for i in 0..n {
            let (a, b) = (p.points[i], p.points[(i + 1) % n]);
            if (a.y > y) != (b.y > y) && x < (b.x - a.x) * (y - a.y) / (b.y - a.y) + a.x {
                inside = !inside;
            }
        }
        inside
    }

    const OUTER: &str = "M10,10 L80,10 L80,80 L10,80 Z";
    const HOLE_SAME: &str = "M30,30 L60,30 L60,60 L30,60 Z";
    const HOLE_REV: &str = "M30,30 L30,60 L60,60 L60,30 Z";

    fn donut_check(r: &Imported, count: usize) {
        let ps = polys(r);
        assert_eq!(ps.len(), count, "{ps:?}");
        let k = &ps[0];
        assert_eq!(k.kind, PolyKind::Polygon);
        assert!(k.points.len() >= 10, "the keyhole polygon joins both rings");
        // The hole (center 45,45 px = 562,562 Fig) is empty, the ring is filled.
        assert!(!even_odd(k, 45.0 * K, 45.0 * K));
        assert!(even_odd(k, 20.0 * K, 20.0 * K));
        assert!(even_odd(k, 70.0 * K, 45.0 * K));
    }

    #[test]
    fn evenodd_donut_keeps_its_hole() {
        let r = import(
            svg(&format!(
                r##"<path fill-rule="evenodd" fill="#000" d="{OUTER} {HOLE_SAME}"/>"##
            ))
            .as_bytes(),
            "t",
            None,
        )
        .unwrap();
        donut_check(&r, 1);
    }

    #[test]
    fn nonzero_donut_with_reversed_hole() {
        let r = import(
            svg(&format!(r##"<path fill="#000" d="{OUTER} {HOLE_REV}"/>"##)).as_bytes(),
            "t",
            None,
        )
        .unwrap();
        donut_check(&r, 1);
    }

    #[test]
    fn nonzero_same_direction_is_no_hole() {
        let r = import(
            svg(&format!(r##"<path fill="#000" d="{OUTER} {HOLE_SAME}"/>"##)).as_bytes(),
            "t",
            None,
        )
        .unwrap();
        assert_eq!(polys(&r).len(), 2, "both rings stay filled");
    }

    #[test]
    fn stroked_donut_has_keyhole_fill_and_unfilled_rings() {
        let r = import(
            svg(&format!(
                r##"<path fill-rule="evenodd" fill="#f00" stroke="#00f" stroke-width="2" d="{OUTER} {HOLE_SAME}"/>"##
            ))
            .as_bytes(),
            "t",
            None,
        )
        .unwrap();
        let ps = polys(&r);
        assert_eq!(ps.len(), 3);
        assert_eq!(
            ps[0].style.thickness,
            rustfig_model::LineWidth::ZERO,
            "the keyhole polygon has no line"
        );
        assert!(ps[0].style.area_fill >= 0);
        for ring in &ps[1..] {
            assert_eq!(ring.style.area_fill, -1);
            assert!(!ring.style.thickness.is_zero());
        }
    }

    #[test]
    fn island_in_a_hole_stays_filled() {
        let island = "M40,40 L50,40 L50,50 L40,50 Z";
        let r = import(
            svg(&format!(
                r##"<path fill-rule="evenodd" fill="#000" d="{OUTER} {HOLE_SAME} {island}"/>"##
            ))
            .as_bytes(),
            "t",
            None,
        )
        .unwrap();
        let ps = polys(&r);
        assert_eq!(ps.len(), 2, "keyhole polygon and island");
        assert!(!even_odd(ps[0], 55.0 * K, 55.0 * K));
    }

    #[test]
    fn invisible_content_is_skipped() {
        for body in [
            r#"<circle cx="50" cy="50" r="10" style="opacity:0"/>"#,
            r#"<g opacity="0"><rect width="10" height="10"/></g>"#,
            r#"<circle cx="50" cy="50" r="10" display="none"/>"#,
            r#"<circle cx="50" cy="50" r="10" visibility="hidden"/>"#,
            r#"<circle cx="50" cy="50" r="10" fill-opacity="0" stroke="none"/>"#,
            r#"<circle cx="50" cy="50" r="10" fill="none" stroke="none"/>"#,
        ] {
            let r = import(svg(body).as_bytes(), "t", None).unwrap();
            assert!(r.doc.objects.is_empty(), "{body}");
        }
        let r = import(
            svg(r#"<circle cx="50" cy="50" r="10" opacity="0.5"/>"#).as_bytes(),
            "t",
            None,
        )
        .unwrap();
        assert_eq!(r.doc.objects.len(), 1, "partial transparency is drawn solid");
    }

    fn bounds(p: &Polyline) -> (f64, f64, f64, f64) {
        p.points.iter().fold((f64::MAX, f64::MAX, f64::MIN, f64::MIN), |b, q| {
            (b.0.min(q.x), b.1.min(q.y), b.2.max(q.x), b.3.max(q.y))
        })
    }

    #[test]
    fn rectangular_clip_cuts_polygon_and_polyline() {
        let clip = r#"<clipPath id="c"><rect x="0" y="0" width="50" height="96"/></clipPath>"#;
        let r = import(
            svg(&format!(
                r##"<defs>{clip}</defs><g clip-path="url(#c)">
                <polygon points="20,20 80,20 80,80 20,80" fill="#00f"/>
                <polyline points="10,90 90,90" fill="none" stroke="#000"/>
                <polygon points="60,10 90,10 90,40" fill="#00f"/></g>"##
            ))
            .as_bytes(),
            "t",
            None,
        )
        .unwrap();
        let ps = polys(&r);
        assert_eq!(ps.len(), 2, "the polygon outside is dropped: {ps:?}");
        let b = bounds(ps[0]);
        assert!((b.2 - 50.0 * K).abs() <= 1.0 && (b.0 - 20.0 * K).abs() <= 1.0, "{b:?}");
        let b = bounds(ps[1]);
        assert!((b.2 - 50.0 * K).abs() <= 1.0 && (b.0 - 10.0 * K).abs() <= 1.0, "{b:?}");
        assert!(!r.warnings.iter().any(|w| w.contains("Clipping")));
    }

    #[test]
    fn clip_keeps_shapes_inside_and_cuts_circles() {
        let r = import(
            svg(
                r##"<defs><clipPath id="c"><rect width="60" height="96"/></clipPath></defs>
                <g clip-path="url(#c)"><circle cx="20" cy="20" r="10"/><circle cx="60" cy="50" r="10"/></g>"##,
            )
            .as_bytes(),
            "t",
            None,
        )
        .unwrap();
        assert_eq!(r.doc.objects.len(), 2);
        assert!(
            matches!(r.doc.objects[0].kind, ObjectKind::Ellipse(_)),
            "inside stays exact"
        );
        let ObjectKind::Polyline(p) = &r.doc.objects[1].kind else {
            panic!("a cut circle becomes a polygon");
        };
        assert!(bounds(p).2 <= 60.0 * K + 1.0);
    }

    #[test]
    fn non_convex_clip_is_ignored_with_a_warning() {
        let r = import(
            svg(
                r##"<defs><clipPath id="c"><path d="M0,0 L96,0 L48,48 L96,96 L0,96 Z"/></clipPath></defs>
                <rect x="60" y="10" width="30" height="30" clip-path="url(#c)"/>"##,
            )
            .as_bytes(),
            "t",
            None,
        )
        .unwrap();
        assert_eq!(r.doc.objects.len(), 1);
        assert!(r.warnings.iter().any(|w| w.contains("Clipping")));
    }

    #[test]
    fn clip_follows_the_transforms_of_its_element() {
        // The clip (0..50 in user space) is under a flip and scale: it covers x 0..100 and y 50..100 px.
        let r = import(
            svg(
                r##"<defs><clipPath id="c"><rect width="50" height="25"/></clipPath></defs>
                <g transform="matrix(2,0,0,-2,0,100)"><g clip-path="url(#c)">
                <polygon points="-10,-10 100,-10 100,100 -10,100" fill="#00f"/></g></g>"##,
            )
            .as_bytes(),
            "t",
            None,
        )
        .unwrap();
        let ps = polys(&r);
        assert_eq!(ps.len(), 1);
        let b = bounds(ps[0]);
        let near = |a: f64, v: f64| (a - v * K).abs() <= 1.5;
        assert!(
            near(b.0, 0.0) && near(b.2, 96.0) && near(b.1, 50.0) && near(b.3, 96.0),
            "{b:?}"
        );
    }

    #[test]
    fn the_page_clips_everything() {
        // 96 px square page: a line from far outside to inside is cut at the edge; shapes outside vanish.
        let r = import(
            svg(r##"<polyline points="-500,48 48,48" fill="none" stroke="#000"/>
                <polygon points="-50,-50 200,-50 200,200 -50,200" fill="#00f"/>
                <rect x="300" y="10" width="20" height="20"/>
                <circle cx="-300" cy="10" r="5"/>
                <text x="500" y="20">far away</text>"##)
            .as_bytes(),
            "t",
            None,
        )
        .unwrap();
        let ps = polys(&r);
        assert_eq!(r.doc.objects.len(), 2, "{:?}", r.doc.objects.len());
        let b = bounds(ps[0]);
        assert!(
            (b.0 - 0.0).abs() <= 1.0 && (b.2 - 48.0 * K).abs() <= 1.0,
            "line cut at the left edge: {b:?}"
        );
        let b = bounds(ps[1]);
        assert!(
            b.0 >= -1.0 && b.2 <= 96.0 * K + 1.0 && b.1 >= -1.0 && b.3 <= 96.0 * K + 1.0,
            "{b:?}"
        );
    }
}
