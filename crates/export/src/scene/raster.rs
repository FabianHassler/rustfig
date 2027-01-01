//! Raster backend (tiny-skia): canvas drawing and bitmap export.

use super::pattern::{coverage, PatternFrame};
use super::{textcache, Fill, Prim, Rgba, Scene, Stroke, SubPath, TextPrim};
use crate::util::pdfpic::PdfPicture;
use rustfig_base::geom::{flatten_cubic, Affine, Point, Rect, Seg};
use rustfig_base::image::RasterImage;
use rustfig_base::style::{CapStyle, JoinStyle, Justify};
use rustfig_base::text::PathOp;
use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::Arc;

pub use tiny_skia::Pixmap;
use tiny_skia::{
    Color, FillRule, IntSize, LineCap, LineJoin, Mask, Paint, Path, PathBuilder, PixmapPaint, Shader, StrokeDash,
    Transform,
};

/// Largest bitmap edge produced by exports, in pixels.
pub const MAX_EDGE: u32 = 20_000;
/// Largest bitmap area produced by exports, in pixels. One limit for the whole
/// pipeline (sizes, smoothing, encoders); on wasm32 it is lower, as memory is.
pub const MAX_PIXELS: u64 = if cfg!(target_arch = "wasm32") {
    1 << 26
} else {
    200_000_000
};

/// A vector of `len` copies of `value`, or an error (never an abort) when the memory
/// is not there.
pub(crate) fn try_vec<T: Clone>(len: usize, value: T) -> Result<Vec<T>, String> {
    let mut v = Vec::new();
    v.try_reserve_exact(len)
        .map_err(|_| "not enough memory for the image")?;
    v.resize(len, value);
    Ok(v)
}

/// An empty vector with room for `len` items, or an error.
pub(crate) fn try_with_capacity<T>(len: usize) -> Result<Vec<T>, String> {
    let mut v = Vec::new();
    v.try_reserve_exact(len)
        .map_err(|_| "not enough memory for the image")?;
    Ok(v)
}

/// A transparent pixmap, or an error when it is over [`MAX_PIXELS`] or its memory is not there.
pub fn new_pixmap(w: u32, h: u32) -> Result<Pixmap, String> {
    if w == 0 || h == 0 || u64::from(w) * u64::from(h) > MAX_PIXELS {
        return Err(format!("image too large or empty ({w}x{h} pixels)"));
    }
    let len = (w as usize)
        .checked_mul(h as usize)
        .and_then(|n| n.checked_mul(4))
        .ok_or("image too large")?;
    let size = IntSize::from_wh(w, h).ok_or("cannot allocate image")?;
    Pixmap::from_vec(try_vec(len, 0u8)?, size).ok_or_else(|| "cannot allocate image".to_string())
}

/// Most dashes a stroke is drawn with: finer ones (tiny-skia gives up at a
/// million) are drawn solid, as the eye sees them.
const MAX_DASHES: f64 = 200_000.0;

/// Cache budgets in bytes: pictures as premultiplied pixmaps, and rendered
/// PDF pages.
const IMAGE_CACHE_BYTES: usize = 256 << 20;
const PDF_CACHE_BYTES: usize = 256 << 20;
/// Most pixels a PDF page is rendered with (the picture is then scaled up when drawn).
const MAX_PDF_RENDER_PIXELS: u64 = 1 << 25;

/// ghostscript's default `fill_adjust` (pixels): hard-edged shapes grow by
/// this much on every side.
const GS_FILL_ADJUST: f64 = 0.3;

/// Hard-edged pictures: the least alpha (of 255) that makes a pixel of a
/// rendered PDF picture opaque; the rest is dropped. Calibrated so that
/// lines and glyphs come out as many black pixels as ghostscript's own
/// hard-edged output (fig2dev's `bitmaps.at` counts them).
const HARD_EDGE_MIN_ALPHA: u8 = 6;

/// Rasterization parameters.
#[derive(Debug, Clone, Copy)]
pub struct RasterOptions {
    /// Fig units → device pixels.
    pub transform: Affine,
    /// Thinnest stroke drawn, in pixels (1.0 on screen so hairlines show).
    pub min_line_px: f64,
    /// Hard-edged output (no smoothing): shapes grow by this many pixels
    /// on every side, as ghostscript's `fill_adjust` makes every pixel a
    /// shape touches black; 0 when smoothed.
    pub adjust_px: f64,
    /// Where fill patterns are anchored and how large their tiles are.
    pub pattern: PatternFrame,
}

fn color(c: Rgba) -> Color {
    Color::from_rgba8(c.r, c.g, c.b, c.a)
}

fn paint(c: Rgba, anti_alias: bool) -> Paint<'static> {
    Paint {
        shader: Shader::SolidColor(color(c)),
        anti_alias,
        ..Paint::default()
    }
}

fn f(v: f64) -> f32 {
    if v.is_finite() {
        v.clamp(-1.0e7, 1.0e7) as f32
    } else {
        0.0
    }
}

fn build_path(subpaths: &[SubPath], t: &Affine) -> Option<Path> {
    let mut pb = PathBuilder::new();
    for s in subpaths {
        // The exact curves where there are some, flattened for the device
        // (`pts` has a fixed step in Fig units: 61 lines for a circle of three
        // pixels). Straight pieces, not tiny-skia's curves: its stroker leaves a
        // hole in a thick outline whose half width exceeds the radius, and its
        // curve hairlines are heavier than the line hairlines.
        if let Some(segs) = s.curve.as_deref().filter(|c| matches!(c.first(), Some(Seg::Move(_)))) {
            let mut at = Point::ZERO;
            for seg in segs {
                match *seg {
                    Seg::Move(p) => {
                        at = t.apply(p);
                        pb.move_to(f(at.x), f(at.y));
                    }
                    Seg::Line(p) => {
                        at = t.apply(p);
                        pb.line_to(f(at.x), f(at.y));
                    }
                    Seg::Cubic(a, b, c) => {
                        let (a, b, c) = (t.apply(a), t.apply(b), t.apply(c));
                        // within 0.2 device pixels
                        for q in flatten_cubic(at, a, b, c, 0.2) {
                            pb.line_to(f(q.x), f(q.y));
                        }
                        at = c;
                    }
                }
            }
            if s.closed {
                pb.close();
            }
            continue;
        }
        let mut it = s.pts.iter().map(|p| t.apply(*p));
        let Some(first) = it.next() else { continue };
        pb.move_to(f(first.x), f(first.y));
        for p in it {
            pb.line_to(f(p.x), f(p.y));
        }
        if s.closed {
            pb.close();
        }
    }
    pb.finish()
}

/// Points along the cubic from `p0` (excluded) to `p3` (included), in device
/// pixels, so that the chords stay within about a fifth of a pixel of the
/// curve: few for a small circle, more for a large one (the number from the
/// control polygon's second differences, a bound on the curvature).
fn device_bbox(subpaths: &[SubPath], t: &Affine) -> Rect {
    let mut r = Rect::EMPTY;
    for s in subpaths {
        for p in &s.pts {
            r.add_point(t.apply(*p));
        }
    }
    r
}

fn sk_stroke(s: &Stroke, scale: f64, min_px: f64, dashed: bool) -> tiny_skia::Stroke {
    let width = (s.width * scale).max(min_px);
    let dash = if s.dash.is_empty() || !dashed {
        None
    } else {
        let d: Vec<f32> = s.dash.iter().map(|v| f((v * scale).max(0.01))).collect();
        StrokeDash::new(d, 0.0)
    };
    tiny_skia::Stroke {
        width: f(width),
        // genps.c: `10 setmiterlimit`.
        miter_limit: 10.0,
        line_cap: match s.cap {
            CapStyle::Butt => LineCap::Butt,
            CapStyle::Round => LineCap::Round,
            CapStyle::Projecting => LineCap::Square,
        },
        line_join: match s.join {
            JoinStyle::Miter => LineJoin::Miter,
            JoinStyle::Round => LineJoin::Round,
            JoinStyle::Bevel => LineJoin::Bevel,
        },
        dash,
    }
}

/// Where a path may be drawn: everywhere but its `exclude` regions (nonzero rule each).
fn exclusion_mask(pm: &Pixmap, exclude: &[Vec<Point>], t: &Affine, aa: bool) -> Option<Mask> {
    if exclude.is_empty() {
        return None;
    }
    let mut mask = Mask::new(pm.width(), pm.height())?;
    for poly in exclude {
        let sub = [SubPath {
            pts: poly.clone(),
            closed: true,
            curve: None,
        }];
        if let Some(p) = build_path(&sub, t) {
            mask.fill_path(&p, FillRule::Winding, aa, Transform::identity());
        }
    }
    mask.invert();
    Some(mask)
}

/// The length of the subpaths' polylines in device pixels (a bound on what is dashed).
fn device_length(subpaths: &[SubPath], t: &Affine) -> f64 {
    let mut len = 0.0;
    for s in subpaths {
        let mut prev: Option<Point> = None;
        for p in s.pts.iter().map(|p| t.apply(*p)) {
            if let Some(q) = prev {
                len += (p - q).len();
            }
            prev = Some(p);
        }
        if let (true, Some(first), Some(last)) = (s.closed, s.pts.first(), prev) {
            len += (t.apply(*first) - last).len();
        }
    }
    len
}

/// The pixels (`x`, `y`, `w`, `h`) of `view` that a shape with the device box `bb` can touch,
/// `margin` pixels around it; `None` if that is all of `view`.
fn touched_region(bb: &Rect, margin: f64, view: &Rect) -> Option<(u32, u32, u32, u32)> {
    let r = bb.expand(margin).intersection_or_empty(view);
    if r.is_empty() {
        return None;
    }
    let (x0, y0) = (r.min.x.floor().max(0.0) as u32, r.min.y.floor().max(0.0) as u32);
    let x1 = (r.max.x.ceil().min(view.max.x) as u32).max(x0 + 1);
    let y1 = (r.max.y.ceil().min(view.max.y) as u32).max(y0 + 1);
    let (w, h) = (x1 - x0, y1 - y0);
    (f64::from(w) * f64::from(h) * 2.0 < view.max.x * view.max.y).then_some((x0, y0, w, h))
}

#[allow(clippy::too_many_arguments)]
fn draw_path(
    pm: &mut Pixmap,
    subpaths: &[SubPath],
    fill: Option<&Fill>,
    stroke: Option<&Stroke>,
    exclude: &[Vec<Point>],
    opts: &RasterOptions,
    aa: bool,
) {
    let t = &opts.transform;
    let scale = t.mean_scale();
    let bb = device_bbox(subpaths, t);
    let sw = stroke.map(|s| (s.width * scale).max(opts.min_line_px)).unwrap_or(0.0);
    let view = Rect::new(Point::ZERO, Point::new(f64::from(pm.width()), f64::from(pm.height())));
    if !bb.expand(sw + 2.0).intersects(&view) {
        return;
    }
    let patterned = matches!(fill, Some(Fill::Pattern { .. }));
    if exclude.is_empty() && !patterned {
        paint_path(pm, subpaths, fill, stroke, exclude, opts, t, aa);
        return;
    }
    // Masks as large as the whole canvas for every arrowed or patterned shape are too much on
    // a big one: draw on the part of the canvas the shape can touch (the miter limit is 10),
    // then put it back.
    let margin = 5.0 * sw + 2.0 * opts.adjust_px + 4.0;
    let Some((x, y, w, h)) = touched_region(&bb, margin, &view) else {
        paint_path(pm, subpaths, fill, stroke, exclude, opts, t, aa);
        return;
    };
    let Some(rect) = tiny_skia::IntRect::from_xywh(x as i32, y as i32, w, h) else {
        return;
    };
    let Some(mut part) = pm.clone_rect(rect) else { return };
    let local = t.then(&Affine::translate(-f64::from(x), -f64::from(y)));
    paint_path(&mut part, subpaths, fill, stroke, exclude, opts, &local, aa);
    let copy = PixmapPaint {
        blend_mode: tiny_skia::BlendMode::Source,
        quality: tiny_skia::FilterQuality::Nearest,
        ..PixmapPaint::default()
    };
    pm.draw_pixmap(x as i32, y as i32, part.as_ref(), &copy, Transform::identity(), None);
}

/// `draw_path` on `pm`, which is the canvas or a part of it: `t` maps Fig units to `pm`'s pixels
/// (`opts.transform` is the canvas's, the part's origin is the offset between them).
#[allow(clippy::too_many_arguments)]
fn paint_path(
    pm: &mut Pixmap,
    subpaths: &[SubPath],
    fill: Option<&Fill>,
    stroke: Option<&Stroke>,
    exclude: &[Vec<Point>],
    opts: &RasterOptions,
    t: &Affine,
    aa: bool,
) {
    let scale = t.mean_scale();
    let Some(path) = build_path(subpaths, t) else {
        return;
    };
    let clip = exclusion_mask(pm, exclude, t, aa);
    let clip = clip.as_ref();
    match fill {
        Some(Fill::Solid(c)) => pm.fill_path(&path, &paint(*c, aa), FillRule::EvenOdd, Transform::identity(), clip),
        Some(Fill::Pattern { kind, fg, bg, nonzero }) => {
            let rule = if *nonzero { FillRule::Winding } else { FillRule::EvenOdd };
            pm.fill_path(&path, &paint(*bg, aa), rule, Transform::identity(), clip);
            if let Some(mut mask) = Mask::new(pm.width(), pm.height()) {
                mask.fill_path(&path, rule, aa, Transform::identity());
                if let Some(c) = clip {
                    for (m, k) in mask.data_mut().iter_mut().zip(c.data()) {
                        *m = ((u16::from(*m) * u16::from(*k)) / 255) as u8;
                    }
                }
                if let Some(inv) = t.invert() {
                    // Pattern lines over the visible part of the shape, in Fig units.
                    let view = Rect::new(Point::ZERO, Point::new(f64::from(pm.width()), f64::from(pm.height())));
                    let bb = device_bbox(subpaths, t);
                    let vis = Rect::from_points(bb.intersection_or_empty(&view).corners().map(|p| inv.apply(p)));
                    let (lines, line_width) = coverage(*kind, &vis, &opts.pattern);
                    let subs: Vec<SubPath> = lines
                        .into_iter()
                        .map(|pts| SubPath {
                            pts,
                            closed: false,
                            curve: None,
                        })
                        .collect();
                    if let Some(lp) = build_path(&subs, t) {
                        let st = tiny_skia::Stroke {
                            width: f((line_width * scale).max(0.5) + opts.adjust_px),
                            ..tiny_skia::Stroke::default()
                        };
                        pm.stroke_path(&lp, &paint(*fg, aa), &st, Transform::identity(), Some(&mask));
                    }
                }
            }
        }
        None => {}
    }
    if let Some(s) = stroke {
        // Dashes too fine to see are drawn solid; tiny-skia gives up on a million of them.
        let period: f64 = s.dash.iter().map(|v| (v * scale).max(0.01)).sum();
        let dashed = period > 0.0 && device_length(subpaths, t) / period <= MAX_DASHES;
        let mut st = sk_stroke(s, scale, opts.min_line_px, dashed);
        st.width += f(2.0 * opts.adjust_px);
        pm.stroke_path(&path, &paint(s.color, aa), &st, Transform::identity(), clip);
    }
}

/// Text outlines in Fig units, justified, rotated and placed at the origin.
pub(crate) fn text_ops_fig(t: &TextPrim) -> (Vec<PathOp>, bool, f64) {
    let shaped = textcache::shaped(t);
    let rot = Affine::rotate(t.angle);
    let mut ops = Vec::new();
    let map = |x: f64, y: f64, dx: f64| {
        let p = t.origin + rot.apply_vec(Point::new(x + dx, y));
        (p.x, p.y)
    };
    for (line, w) in shaped.lines.iter().zip(shaped.line_widths.iter()) {
        let dx = match t.justify {
            Justify::Left => 0.0,
            Justify::Center => -w / 2.0,
            Justify::Right => -w,
        };
        for op in line {
            ops.push(match *op {
                PathOp::Move(x, y) => {
                    let (x, y) = map(x, y, dx);
                    PathOp::Move(x, y)
                }
                PathOp::Line(x, y) => {
                    let (x, y) = map(x, y, dx);
                    PathOp::Line(x, y)
                }
                PathOp::Quad(a, b, x, y) => {
                    let (a, b) = map(a, b, dx);
                    let (x, y) = map(x, y, dx);
                    PathOp::Quad(a, b, x, y)
                }
                PathOp::Cubic(a, b, c, d, x, y) => {
                    let (a, b) = map(a, b, dx);
                    let (c, d) = map(c, d, dx);
                    let (x, y) = map(x, y, dx);
                    PathOp::Cubic(a, b, c, d, x, y)
                }
                PathOp::Close => PathOp::Close,
            });
        }
    }
    (ops, shaped.synthetic_bold, super::font_px(t.size) * 0.04)
}

fn draw_text(pm: &mut Pixmap, t: &TextPrim, opts: &RasterOptions, aa: bool) {
    let tr = &opts.transform;
    let view = Rect::new(Point::ZERO, Point::new(f64::from(pm.width()), f64::from(pm.height())));
    let bb = Rect::from_points(super::Prim::Text(t.clone()).bbox().corners().map(|p| tr.apply(p)));
    if !bb.intersects(&view) {
        return;
    }
    let (ops, bold, bold_w) = text_ops_fig(t);
    let mut pb = PathBuilder::new();
    let m = |x: f64, y: f64| {
        let p = tr.apply(Point::new(x, y));
        (f(p.x), f(p.y))
    };
    for op in ops {
        match op {
            PathOp::Move(x, y) => {
                let (x, y) = m(x, y);
                pb.move_to(x, y);
            }
            PathOp::Line(x, y) => {
                let (x, y) = m(x, y);
                pb.line_to(x, y);
            }
            PathOp::Quad(a, b, x, y) => {
                let (a, b) = m(a, b);
                let (x, y) = m(x, y);
                pb.quad_to(a, b, x, y);
            }
            PathOp::Cubic(a, b, c, d, x, y) => {
                let (a, b) = m(a, b);
                let (c, d) = m(c, d);
                let (x, y) = m(x, y);
                pb.cubic_to(a, b, c, d, x, y);
            }
            PathOp::Close => pb.close(),
        }
    }
    let Some(path) = pb.finish() else { return };
    pm.fill_path(
        &path,
        &paint(t.color, aa),
        FillRule::Winding,
        Transform::identity(),
        None,
    );
    if bold {
        let st = tiny_skia::Stroke {
            width: f(bold_w * tr.mean_scale()),
            line_join: LineJoin::Round,
            ..tiny_skia::Stroke::default()
        };
        pm.stroke_path(&path, &paint(t.color, aa), &st, Transform::identity(), None);
    }
}

/// Premultiplied pixmaps of images, by identity, with their total size in bytes.
#[derive(Default)]
struct ImageCache {
    entries: HashMap<usize, (Arc<RasterImage>, Arc<Pixmap>)>,
    bytes: usize,
}

thread_local! {
    static IMAGES: RefCell<ImageCache> = RefCell::new(ImageCache::default());
}

/// Premultiplied pixmap for an image (cached by identity, up to [`IMAGE_CACHE_BYTES`]).
fn image_pixmap(img: &Arc<RasterImage>) -> Option<Arc<Pixmap>> {
    let key = Arc::as_ptr(img) as usize;
    if let Some(pm) = IMAGES.with(|c| c.borrow().entries.get(&key).map(|e| e.1.clone())) {
        return Some(pm);
    }
    let size = IntSize::from_wh(img.width, img.height)?;
    let expected = (img.width as usize).checked_mul(img.height as usize)?.checked_mul(4)?;
    if img.rgba.len() != expected {
        return None;
    }
    let mut data = try_with_capacity::<u8>(expected).ok()?;
    data.extend_from_slice(&img.rgba);
    for [r, g, b, a] in data.as_chunks_mut::<4>().0.iter_mut() {
        let al = u16::from(*a);
        *r = ((u16::from(*r) * al + 127) / 255) as u8;
        *g = ((u16::from(*g) * al + 127) / 255) as u8;
        *b = ((u16::from(*b) * al + 127) / 255) as u8;
    }
    let pm = Arc::new(Pixmap::from_vec(data, size)?);
    if expected <= IMAGE_CACHE_BYTES {
        IMAGES.with(|c| {
            let mut c = c.borrow_mut();
            if c.bytes + expected > IMAGE_CACHE_BYTES {
                c.entries.clear();
                c.bytes = 0;
            }
            c.bytes += expected;
            c.entries.insert(key, (img.clone(), pm.clone()));
        });
    }
    Some(pm)
}

fn draw_image(pm: &mut Pixmap, corners: &[Point; 4], img: &Arc<RasterImage>, flipped: bool, opts: &RasterOptions) {
    let t = &opts.transform;
    let view = Rect::new(Point::ZERO, Point::new(f64::from(pm.width()), f64::from(pm.height())));
    let bb = Rect::from_points(corners.iter().map(|p| t.apply(*p)));
    if !bb.intersects(&view) || img.width == 0 || img.height == 0 {
        return;
    }
    let Some(src) = image_pixmap(img) else { return };
    let [tl, tr, _br, bl] = corners.map(|p| t.apply(p));
    // Image x axis → top edge, y axis → left edge (swapped when flipped).
    let (ex, ey) = if flipped {
        (bl - tl, tr - tl)
    } else {
        (tr - tl, bl - tl)
    };
    let sx = ex * (1.0 / f64::from(img.width));
    let sy = ey * (1.0 / f64::from(img.height));
    let ts = Transform::from_row(f(sx.x), f(sx.y), f(sy.x), f(sy.y), f(tl.x), f(tl.y));
    // An enlarged picture shows its pixels as squares, as xfig and C's PostScript images do; a
    // reduced one is smoothed.
    let enlarged = sx.len() >= 1.0 && sy.len() >= 1.0;
    let paint = PixmapPaint {
        quality: if enlarged {
            tiny_skia::FilterQuality::Nearest
        } else {
            tiny_skia::FilterQuality::Bilinear
        },
        ..PixmapPaint::default()
    };
    pm.draw_pixmap(0, 0, src.as_ref().as_ref(), &paint, ts, None);
}

/// A rendered PDF picture: (file id, width, height, hard edges) and the pixels.
type PdfPage = ((u64, u32, u32, bool), Arc<RasterImage>);

thread_local! {
    /// Rendered PDF pictures, by file, pixel size and edges (the canvas draws the same page
    /// every frame), up to [`PDF_CACHE_BYTES`] in all. The same `Arc` comes back for every draw,
    /// so [`image_pixmap`] finds its premultiplied copy too.
    static PDF_PAGES: RefCell<Vec<PdfPage>> = const { RefCell::new(Vec::new()) };
}

fn page_bytes(img: &RasterImage) -> usize {
    img.rgba.len()
}

fn cache_page(key: (u64, u32, u32, bool), img: &Arc<RasterImage>) {
    if page_bytes(img) > PDF_CACHE_BYTES {
        return;
    }
    PDF_PAGES.with(|c| {
        let mut c = c.borrow_mut();
        let mut total: usize = c.iter().map(|e| page_bytes(&e.1)).sum::<usize>() + page_bytes(img);
        while total > PDF_CACHE_BYTES && !c.is_empty() {
            total -= page_bytes(&c.remove(0).1);
        }
        c.push((key, img.clone()));
    });
}

/// A PDF picture: its first page rendered to the box's size in pixels (at most
/// [`MAX_PDF_RENDER_PIXELS`]), then drawn like an image.
fn draw_pdf(pm: &mut Pixmap, corners: &[Point; 4], flipped: bool, pdf: &Arc<PdfPicture>, opts: &RasterOptions) {
    let t = &opts.transform;
    let view = Rect::new(Point::ZERO, Point::new(f64::from(pm.width()), f64::from(pm.height())));
    if !Rect::from_points(corners.iter().map(|p| t.apply(*p))).intersects(&view) {
        return;
    }
    let [tl, tr, _br, bl] = corners.map(|p| t.apply(p));
    let (ex, ey) = if flipped {
        (bl - tl, tr - tl)
    } else {
        (tr - tl, bl - tl)
    };
    let px = |v: f64| {
        if v.is_finite() {
            v.abs().ceil().clamp(1.0, 16_000.0)
        } else {
            1.0
        }
    };
    let (mut w, mut h) = (px(ex.len()), px(ey.len()));
    if w * h > MAX_PDF_RENDER_PIXELS as f64 {
        let k = (MAX_PDF_RENDER_PIXELS as f64 / (w * h)).sqrt();
        w = (w * k).floor().max(1.0);
        h = (h * k).floor().max(1.0);
    }
    let (w, h) = (w as u32, h as u32);
    let hard = opts.adjust_px > 0.0;
    let find = |key| PDF_PAGES.with(|c| c.borrow().iter().find(|e| e.0 == key).map(|e| e.1.clone()));
    let Some(img) = find((pdf.id(), w, h, hard)).or_else(|| {
        let soft = match find((pdf.id(), w, h, false)) {
            Some(i) => i,
            None => {
                let i = Arc::new(pdf.render(w, h)?);
                cache_page((pdf.id(), w, h, false), &i);
                i
            }
        };
        if !hard {
            return Some(soft);
        }
        // Hard edges, as ghostscript draws the embedded picture: almost
        // every pixel the picture's shapes touch is black.
        let mut data = try_with_capacity::<u8>(soft.rgba.len()).ok()?;
        data.extend_from_slice(&soft.rgba);
        for px in data.as_chunks_mut::<4>().0.iter_mut() {
            px[3] = if px[3] >= HARD_EDGE_MIN_ALPHA { 255 } else { 0 };
        }
        let i = Arc::new(RasterImage {
            width: soft.width,
            height: soft.height,
            rgba: data,
        });
        cache_page((pdf.id(), w, h, true), &i);
        Some(i)
    }) else {
        return;
    };
    draw_image(pm, corners, &img, flipped, opts);
}

/// Draw a scene onto a pixmap, antialiased.
pub fn rasterize(scene: &Scene, pm: &mut Pixmap, opts: &RasterOptions) {
    rasterize_aa(scene, pm, opts, true);
}

/// Draw a scene onto a pixmap, antialiased or not (fig2dev's bitmaps
/// without smoothing are not).
pub fn rasterize_aa(scene: &Scene, pm: &mut Pixmap, opts: &RasterOptions, aa: bool) {
    rasterize_prims(scene.prims.iter(), pm, opts, aa);
}

/// Draw some of a scene's primitives, in the order given (a caller that
/// draws a large scene in bands passes each band only the primitives that
/// touch it, so no band walks them all).
pub fn rasterize_prims<'a>(prims: impl IntoIterator<Item = &'a Prim>, pm: &mut Pixmap, opts: &RasterOptions, aa: bool) {
    for p in prims {
        match p {
            Prim::Path {
                subpaths,
                fill,
                stroke,
                exclude,
            } => draw_path(pm, subpaths, fill.as_ref(), stroke.as_ref(), exclude, opts, aa),
            Prim::Text(t) => draw_text(pm, t, opts, aa),
            Prim::PictureRef { .. } | Prim::LinkedImage { .. } => {}
            Prim::PdfPicture { corners, flipped, pdf } => draw_pdf(pm, corners, *flipped, pdf, opts),
            Prim::Image {
                corners,
                image,
                flipped,
                ..
            } => draw_image(pm, corners, image, *flipped, opts),
        }
    }
}

/// Render the region `bounds` (Fig units) at `px_per_fig` into a pixmap,
/// with fill patterns in `pattern`.
pub fn render_region(
    scene: &Scene,
    bounds: &Rect,
    px_per_fig: f64,
    background: Option<Rgba>,
    pattern: PatternFrame,
) -> Result<Pixmap, String> {
    if bounds.is_empty() || !(px_per_fig.is_finite() && px_per_fig > 0.0) {
        return Err("nothing to render".into());
    }
    let w = (bounds.width() * px_per_fig).ceil();
    let h = (bounds.height() * px_per_fig).ceil();
    let (w, h) = checked_size(w, h)?;
    render_sized(
        scene,
        bounds,
        px_per_fig,
        (w, h),
        background,
        pattern,
        Smoothing::Antialias,
    )
}

/// A bitmap size in pixels, checked against the export limits.
pub fn checked_size(w: f64, h: f64) -> Result<(u32, u32), String> {
    if !(w.is_finite() && h.is_finite()) || w < 1.0 || h < 1.0 {
        return Err("image would be empty".into());
    }
    if w > f64::from(MAX_EDGE) || h > f64::from(MAX_EDGE) || w * h > MAX_PIXELS as f64 {
        return Err(format!("image too large ({w}x{h} pixels); lower the resolution"));
    }
    Ok((w as u32, h as u32))
}

/// Ghostscript with `-dGraphicsAlphaBits=k` draws strokes wider than
/// PostScript says, by `k/(k*k-1)` pixel in all (measured on 1..8 thick
/// lines for k = 2 and 4); in pixels of the `k`-times raster, per side.
fn gs_smooth_adjust(k: u32) -> f64 {
    let k = f64::from(k);
    if k <= 1.0 {
        return 0.0;
    }
    0.5 * k * k / (k * k - 1.0)
}

/// How a bitmap's edges are smoothed (fig2dev's `-S`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Smoothing {
    /// tiny-skia's antialiasing (RustFig's default).
    Antialias,
    /// Hard edges (fig2dev without `-S`, or `-S 1`).
    None,
    /// Hard edges drawn at this many times the resolution, then averaged
    /// (`-S 2`, `-S 4`: ghostscript's `TextAlphaBits`/`GraphicsAlphaBits`).
    Supersample(u32),
}

/// Render the region `bounds` (Fig units) at `px_per_fig` into a pixmap of
/// `size` pixels, smoothed as asked.
pub fn render_sized(
    scene: &Scene,
    bounds: &Rect,
    px_per_fig: f64,
    size: (u32, u32),
    background: Option<Rgba>,
    pattern: PatternFrame,
    smoothing: Smoothing,
) -> Result<Pixmap, String> {
    render_banded(
        scene,
        bounds,
        px_per_fig,
        size,
        background,
        pattern,
        smoothing,
        BAND_PIXELS,
    )
}

/// [`render_sized`], a smoothed bitmap over `band_pixels` pixels of the `k`-times raster drawn
/// in bands.
#[allow(clippy::too_many_arguments)]
fn render_banded(
    scene: &Scene,
    bounds: &Rect,
    px_per_fig: f64,
    size: (u32, u32),
    background: Option<Rgba>,
    pattern: PatternFrame,
    smoothing: Smoothing,
    band_pixels: u64,
) -> Result<Pixmap, String> {
    if bounds.is_empty() || !(px_per_fig.is_finite() && px_per_fig > 0.0) {
        return Err("nothing to render".into());
    }
    let (w, h) = checked_size(f64::from(size.0), f64::from(size.1))?;
    let (k, aa) = match smoothing {
        Smoothing::Antialias => (1, true),
        Smoothing::None => (1, false),
        Smoothing::Supersample(k) => (k.clamp(1, 4), false),
    };
    let (kw, kh) = (w.saturating_mul(k), h.saturating_mul(k));
    let ks = f64::from(k);
    let base = Affine::translate(-bounds.min.x, -bounds.min.y).then(&Affine::scale(px_per_fig * ks, px_per_fig * ks));
    let opts = |transform: Affine| RasterOptions {
        transform,
        min_line_px: 0.5 * ks,
        adjust_px: match smoothing {
            Smoothing::None => GS_FILL_ADJUST,
            Smoothing::Supersample(_) => gs_smooth_adjust(k),
            Smoothing::Antialias => 0.0,
        },
        pattern,
    };
    let fresh = |w: u32, h: u32| -> Result<Pixmap, String> {
        let mut pm = new_pixmap(w, h)?;
        if let Some(bg) = background {
            pm.fill(color(bg));
        }
        Ok(pm)
    };
    if k == 1 || u64::from(kw) * u64::from(kh) <= band_pixels {
        let mut pm = fresh(kw, kh)?;
        rasterize_aa(scene, &mut pm, &opts(base), aa);
        return if k == 1 { Ok(pm) } else { downsample(&pm, k, w, h) };
    }
    render_bands(w, h, k, band_pixels, |y0, rows| {
        // The band's rows of the `k`-times raster, drawn as the whole would draw them.
        let mut band = fresh(kw, rows * k)?;
        let shift = Affine::translate(0.0, -f64::from(y0 * k));
        rasterize_aa(scene, &mut band, &opts(base.then(&shift)), aa);
        Ok(band)
    })
}

/// Pixels of the `k`-times raster drawn at once: a smoothed bitmap larger than this is drawn
/// in horizontal bands, each averaged into its rows of the result, so that smoothing a large
/// bitmap needs no more memory than this (and the result itself).
const BAND_PIXELS: u64 = MAX_PIXELS / 4;

/// A `w`×`h` pixmap smoothed `k` times, drawn in bands of at most `band_pixels` pixels of the
/// `k`-times raster: `draw(y0, rows)` gives the raster of the result's rows `y0..y0 + rows`.
fn render_bands(
    w: u32,
    h: u32,
    k: u32,
    band_pixels: u64,
    mut draw: impl FnMut(u32, u32) -> Result<Pixmap, String>,
) -> Result<Pixmap, String> {
    let mut out = new_pixmap(w, h)?;
    let row_pixels = u64::from(w) * u64::from(k) * u64::from(k);
    let rows = u32::try_from((band_pixels / row_pixels.max(1)).max(1)).unwrap_or(u32::MAX);
    let mut y0 = 0;
    while y0 < h {
        let n = rows.min(h - y0);
        let band = draw(y0, n)?;
        downsample_into(&band, k, &mut out, y0);
        y0 += n;
    }
    Ok(out)
}

/// Average `k`×`k` blocks of premultiplied pixels into a `w`×`h` pixmap.
fn downsample(src: &Pixmap, k: u32, w: u32, h: u32) -> Result<Pixmap, String> {
    let mut out = new_pixmap(w, h)?;
    downsample_into(src, k, &mut out, 0);
    Ok(out)
}

/// Average `k`×`k` blocks of premultiplied pixels of `src` into the rows of `out` from `y0` on
/// (as many as `src` holds).
fn downsample_into(src: &Pixmap, k: u32, out: &mut Pixmap, y0: u32) {
    let sw = src.width() as usize;
    let rows = (src.height() / k.max(1)) as usize;
    let data = src.data();
    let (k, w) = (k.max(1) as usize, out.width() as usize);
    let n = (k * k) as u32;
    let dst = out.data_mut();
    let start_row = y0 as usize;
    for (y, row) in dst.chunks_exact_mut(w * 4).skip(start_row).take(rows).enumerate() {
        for (x, px) in row.as_chunks_mut::<4>().0.iter_mut().enumerate() {
            let mut sum = [0u32; 4];
            for sy in y * k..(y + 1) * k {
                let start = (sy * sw + x * k) * 4;
                let Some(block) = data.get(start..start + k * 4) else {
                    continue;
                };
                for p in block.as_chunks::<4>().0 {
                    for (s, v) in sum.iter_mut().zip(p) {
                        *s += u32::from(*v);
                    }
                }
            }
            for (d, s) in px.iter_mut().zip(sum) {
                // Averages of premultiplied values stay premultiplied.
                *d = ((s + n / 2) / n) as u8;
            }
        }
    }
}

/// Un-premultiplied RGBA bytes of a pixmap.
pub fn pixmap_rgba(pm: &Pixmap) -> Result<Vec<u8>, String> {
    let mut out = try_with_capacity(pm.data().len())?;
    for p in pm.pixels() {
        let c = p.demultiply();
        out.extend_from_slice(&[c.red(), c.green(), c.blue(), c.alpha()]);
    }
    Ok(out)
}

/// Encode a pixmap as PNG: RGB (color type 2) when every pixel is opaque,
/// RGBA otherwise; see [`write_png`]. One copy of the pixels at most.
pub fn encode_png(pm: &Pixmap) -> Result<Vec<u8>, String> {
    if pm.data().as_chunks::<4>().0.iter().all(|p| p[3] == 255) {
        let mut rgb = try_with_capacity(pm.data().len() / 4 * 3)?;
        for p in pm.data().as_chunks::<4>().0 {
            rgb.extend_from_slice(&[p[0], p[1], p[2]]);
        }
        return png_bytes(pm.width(), pm.height(), true, &rgb);
    }
    png_bytes(pm.width(), pm.height(), false, &pixmap_rgba(pm)?)
}

/// Encode the pixmap composed over white as an RGB PNG.
pub fn encode_png_over_white(pm: &Pixmap) -> Result<Vec<u8>, String> {
    png_bytes(pm.width(), pm.height(), true, &super::bitmaps::rgb_over_white(pm)?)
}

/// Writes straight RGBA pixels as a PNG: color type RGB when no pixel is
/// transparent (a third smaller before compression), RGBA otherwise; best
/// compression with an adaptive filter. The output depends on the pixels
/// only.
pub fn write_png(width: u32, height: u32, rgba: &[u8]) -> Result<Vec<u8>, String> {
    let expected = (width as usize)
        .checked_mul(height as usize)
        .and_then(|n| n.checked_mul(4))
        .ok_or("image too large")?;
    if width == 0 || height == 0 || rgba.len() != expected {
        return Err("pixel buffer has the wrong size".into());
    }
    if rgba.as_chunks::<4>().0.iter().all(|p| p[3] == 255) {
        let mut rgb = try_with_capacity(rgba.len() / 4 * 3)?;
        for p in rgba.as_chunks::<4>().0 {
            rgb.extend_from_slice(&[p[0], p[1], p[2]]);
        }
        return png_bytes(width, height, true, &rgb);
    }
    png_bytes(width, height, false, rgba)
}

/// The PNG of `data`: RGB or RGBA 8-bit pixels, best compression with an adaptive filter.
fn png_bytes(width: u32, height: u32, rgb: bool, data: &[u8]) -> Result<Vec<u8>, String> {
    let mut out = Vec::new();
    let mut enc = png::Encoder::new(&mut out, width, height);
    enc.set_depth(png::BitDepth::Eight);
    enc.set_compression(png::Compression::High);
    enc.set_filter(png::Filter::Adaptive);
    enc.set_color(if rgb { png::ColorType::Rgb } else { png::ColorType::Rgba });
    let mut w = enc.write_header().map_err(|e| e.to_string())?;
    w.write_image_data(data).map_err(|e| e.to_string())?;
    w.finish().map_err(|e| e.to_string())?;
    Ok(out)
}

/// Encode straight (un-premultiplied) RGBA pixels as PNG.
pub fn encode_rgba_png(width: u32, height: u32, rgba: &[u8]) -> Result<Vec<u8>, String> {
    write_png(width, height, rgba)
}

#[cfg(test)]
mod tests {
    use super::*;
    use rustfig_base::color::Rgb;

    fn color_type(png_bytes: &[u8]) -> png::ColorType {
        png::Decoder::new(std::io::Cursor::new(png_bytes))
            .read_info()
            .unwrap()
            .info()
            .color_type
    }

    #[test]
    fn png_is_rgb_unless_a_pixel_is_transparent() {
        let opaque: Vec<u8> = (0..16 * 16).flat_map(|i| [i as u8, 7, 200, 255]).collect();
        let a = write_png(16, 16, &opaque).unwrap();
        assert_eq!(color_type(&a), png::ColorType::Rgb);
        assert_eq!(a, write_png(16, 16, &opaque).unwrap(), "deterministic");
        let mut clear = opaque.clone();
        clear[3] = 0;
        clear[7] = 128;
        let b = write_png(16, 16, &clear).unwrap();
        assert_eq!(color_type(&b), png::ColorType::Rgba);
        // the alpha channel round-trips (straight, not premultiplied)
        let mut r = png::Decoder::new(std::io::Cursor::new(&b)).read_info().unwrap();
        let mut buf = vec![0; r.output_buffer_size().unwrap()];
        r.next_frame(&mut buf).unwrap();
        assert_eq!(buf, clear);
        assert!(write_png(2, 2, &[0; 4]).is_err());
    }

    fn square_path(
        x: f64,
        y: f64,
        side: f64,
        fill: Option<Fill>,
        stroke: Option<Stroke>,
        exclude: Vec<Vec<Point>>,
    ) -> Prim {
        Prim::Path {
            subpaths: vec![SubPath {
                pts: vec![
                    Point::new(x, y),
                    Point::new(x + side, y),
                    Point::new(x + side, y + side),
                    Point::new(x, y + side),
                ],
                closed: true,
                curve: None,
            }],
            fill,
            stroke,
            exclude,
        }
    }

    fn opts_at(scale: f64, shift: f64) -> RasterOptions {
        RasterOptions {
            transform: Affine::translate(shift, shift).then(&Affine::scale(scale, scale)),
            min_line_px: 1.0,
            adjust_px: 0.0,
            pattern: PatternFrame::screen(),
        }
    }

    #[test]
    fn masked_paths_use_a_part_of_the_canvas() {
        let view = Rect::new(Point::ZERO, Point::new(4000.0, 4000.0));
        let bb = Rect::new(Point::new(100.0, 100.0), Point::new(160.0, 160.0));
        let (x, y, w, h) = touched_region(&bb, 10.0, &view).expect("a part");
        assert!(w * h < 100 * 100 && x <= 100 && y <= 100, "{x} {y} {w} {h}");
        // a shape over the canvas is the canvas
        let all = Rect::new(Point::ZERO, Point::new(4000.0, 4000.0));
        assert!(touched_region(&all, 10.0, &view).is_none());
    }

    /// The part-of-the-canvas drawing gives the pixels of the whole-canvas drawing.
    #[test]
    fn part_drawing_equals_whole_canvas_drawing() {
        let stroke = Stroke {
            width: 30.0,
            color: Rgba::opaque(Rgb::new(0, 0, 200)),
            dash: Vec::new(),
            cap: CapStyle::Butt,
            join: JoinStyle::Miter,
        };
        let fill = Fill::Pattern {
            kind: 45,
            fg: Rgba::opaque(Rgb::new(200, 0, 0)),
            bg: Rgba::opaque(Rgb::new(250, 250, 0)),
            nonzero: false,
        };
        let hole = vec![
            Point::new(100.0, 100.0),
            Point::new(200.0, 100.0),
            Point::new(200.0, 200.0),
        ];
        let prim = square_path(300.0, 300.0, 1500.0, Some(fill), Some(stroke), vec![hole]);
        let scene = Scene {
            typeset: Vec::new(),
            prims: vec![prim],
        };
        // 0.1 px per unit: the square covers (30..180)² of a 400x400 canvas (a part), and the same
        // shape alone on a 220x220 canvas (the canvas)
        let (mut big, mut small) = (Pixmap::new(400, 400).unwrap(), Pixmap::new(220, 220).unwrap());
        rasterize(&scene, &mut big, &opts_at(0.1, 0.0));
        rasterize(&scene, &mut small, &opts_at(0.1, 0.0));
        for y in 0..220 {
            for x in 0..220 {
                assert_eq!(big.pixel(x, y), small.pixel(x, y), "({x}, {y})");
            }
        }
        // nothing outside the part was touched
        assert_eq!(big.pixel(300, 300).map(|p| p.alpha()), Some(0));
        assert!(big.pixel(100, 100).is_some_and(|p| p.alpha() == 255));
    }

    /// Dashes too fine for tiny-skia (over a million) are drawn solid, not dropped.
    #[test]
    fn a_long_finely_dashed_line_is_drawn() {
        let stroke = Stroke {
            width: 40.0,
            color: Rgba::opaque(Rgb::new(0, 0, 0)),
            dash: vec![1.0, 1.0],
            cap: CapStyle::Butt,
            join: JoinStyle::Miter,
        };
        let line = Prim::Path {
            subpaths: vec![SubPath {
                pts: vec![Point::new(0.0, 500.0), Point::new(5.0e6, 500.0)],
                closed: false,
                curve: None,
            }],
            fill: None,
            stroke: Some(stroke),
            exclude: Vec::new(),
        };
        let scene = Scene {
            typeset: Vec::new(),
            prims: vec![line],
        };
        let mut pm = Pixmap::new(100, 100).unwrap();
        rasterize(&scene, &mut pm, &opts_at(0.1, 0.0));
        assert!(pm.pixel(50, 50).is_some_and(|p| p.alpha() > 200));
    }

    #[test]
    fn allocations_over_the_cap_are_errors() {
        assert!(new_pixmap(20_000, 20_000).is_err());
        assert!(new_pixmap(0, 5).is_err());
        assert!(new_pixmap(10, 10).is_ok());
        assert!(try_vec::<u8>(usize::MAX, 0).is_err());
        assert!(checked_size(20_001.0, 5.0).is_err());
    }

    #[test]
    fn pictures_are_cached_by_bytes_and_shared() {
        let img = Arc::new(RasterImage {
            width: 2,
            height: 2,
            rgba: vec![255; 16],
        });
        let a = image_pixmap(&img).unwrap();
        let b = image_pixmap(&img).unwrap();
        assert!(Arc::ptr_eq(&a, &b), "the cached pixmap is shared, not cloned");
        IMAGES.with(|c| assert!(c.borrow().bytes <= IMAGE_CACHE_BYTES));
    }

    #[test]
    fn opaque_png_encodes_without_a_second_copy_of_the_pixels() {
        let mut pm = Pixmap::new(8, 8).unwrap();
        pm.fill(Color::from_rgba8(10, 20, 30, 255));
        let a = encode_png(&pm).unwrap();
        assert_eq!(color_type(&a), png::ColorType::Rgb);
        assert_eq!(a, encode_png_over_white(&pm).unwrap());
        assert_eq!(a, write_png(8, 8, &pixmap_rgba(&pm).unwrap()).unwrap());
    }

    /// Drawing a subset draws those primitives, as the whole scene draws them.
    #[test]
    fn a_subset_draws_as_the_scene_does() {
        let square = |x: f64, rgb: Rgb| Prim::Path {
            subpaths: vec![SubPath {
                pts: vec![
                    Point::new(x, 100.0),
                    Point::new(x + 400.0, 100.0),
                    Point::new(x + 400.0, 500.0),
                    Point::new(x, 500.0),
                ],
                closed: true,
                curve: None,
            }],
            fill: Some(Fill::Solid(Rgba::opaque(rgb))),
            stroke: None,
            exclude: Vec::new(),
        };
        let scene = Scene {
            typeset: Vec::new(),
            prims: vec![square(100.0, Rgb::new(255, 0, 0)), square(800.0, Rgb::new(0, 0, 255))],
        };
        let opts = RasterOptions {
            transform: Affine::scale(0.1, 0.1),
            min_line_px: 1.0,
            adjust_px: 0.0,
            pattern: PatternFrame::screen(),
        };
        let (mut all, mut first) = (Pixmap::new(140, 60).unwrap(), Pixmap::new(140, 60).unwrap());
        rasterize(&scene, &mut all, &opts);
        rasterize_prims(scene.prims.first(), &mut first, &opts, true);
        let px = |pm: &Pixmap, x: u32| pm.pixel(x, 30).unwrap();
        assert_eq!(px(&first, 30), px(&all, 30));
        assert_eq!(px(&first, 100).alpha(), 0);
        assert!(px(&all, 100).alpha() > 0);
    }

    /// Ink (alpha sum) of a circle's outline drawn with or without its exact curve.
    fn circle_ink(r: f64, width: f64, scale: f64, exact: bool) -> f64 {
        let c = Point::new(2000.0, 2000.0);
        let scene = Scene {
            typeset: Vec::new(),
            prims: vec![Prim::Path {
                subpaths: vec![SubPath {
                    // the reference: a fine flattening (0.5 Fig units)
                    pts: rustfig_base::geom::flatten_ellipse(c, r, r, 0.0, 0.5),
                    closed: true,
                    curve: exact.then(|| rustfig_base::geom::ellipse_path(c, r, r, 0.0)),
                }],
                fill: None,
                stroke: Some(Stroke {
                    width,
                    color: Rgba::opaque(Rgb::new(0, 0, 0)),
                    dash: Vec::new(),
                    cap: CapStyle::Butt,
                    join: JoinStyle::Miter,
                }),
                exclude: Vec::new(),
            }],
        };
        let area = Rect::new(Point::new(0.0, 0.0), Point::new(4000.0, 4000.0));
        let pm = render_region(&scene, &area, scale, None, PatternFrame::screen()).unwrap();
        pm.data().chunks(4).map(|p| f64::from(p[3])).sum()
    }

    /// A circle's outline drawn from its exact curve covers what the geometry
    /// says, an annulus (a disc when the half width exceeds the radius: no
    /// hole), within antialiasing; thin outlines are not heavier.
    #[test]
    fn curve_outlines_cover_their_geometry() {
        for (r, width, scale) in [
            (30.0_f64, 80.0_f64, 0.3_f64), // half width 12 px > radius 9 px: a disc
            (60.0, 300.0, 0.3),            // half width 45 px > radius 18 px
            (200.0, 60.0, 0.3),            // thick, half width below the radius
            (1000.0, 100.0, 0.06),
            (200.0, 40.0, 0.06), // a line of about 2.4 px
        ] {
            let (outer, inner) = (r + width / 2.0, (r - width / 2.0).max(0.0));
            let want = std::f64::consts::PI * (outer * outer - inner * inner) * scale * scale * 255.0;
            let got = circle_ink(r, width, scale, true);
            assert!(
                (got - want).abs() <= 0.04 * want,
                "r {r} width {width} scale {scale}: {got} vs {want}"
            );
        }
    }

    #[test]
    fn draws_a_filled_box() {
        let corners = [
            Point::new(0.0, 0.0),
            Point::new(1200.0, 0.0),
            Point::new(1200.0, 1200.0),
            Point::new(0.0, 1200.0),
        ];
        let scene = Scene {
            typeset: Vec::new(),
            prims: vec![Prim::Path {
                subpaths: vec![SubPath {
                    pts: corners.to_vec(),
                    closed: true,
                    curve: None,
                }],
                fill: Some(Fill::Solid(Rgba::opaque(Rgb::new(255, 0, 0)))),
                stroke: None,
                exclude: Vec::new(),
            }],
        };
        let pm = render_region(
            &scene,
            &Rect::from_points(corners),
            0.05,
            Some(Rgba::opaque(Rgb::WHITE)),
            PatternFrame::screen(),
        )
        .unwrap();
        let mid = pm.pixel(pm.width() / 2, pm.height() / 2).unwrap();
        assert_eq!((mid.red(), mid.green(), mid.blue()), (255, 0, 0));
        assert!(!encode_png(&pm).unwrap().is_empty());
    }

    /// Pattern lines are smoothed like the rest of the drawing (ghostscript
    /// draws them hard at the bitmap's resolution whatever `-S` says, which
    /// is not imitated): a smoothed bitmap has in-between colors inside the
    /// shape where the unsmoothed one has only the two.
    #[test]
    fn pattern_lines_are_smoothed_when_smoothed() {
        let corners = [
            Point::new(0.0, 0.0),
            Point::new(2400.0, 0.0),
            Point::new(2400.0, 2400.0),
            Point::new(0.0, 2400.0),
        ];
        let scene = Scene {
            typeset: Vec::new(),
            prims: vec![Prim::Path {
                subpaths: vec![SubPath {
                    pts: corners.to_vec(),
                    closed: true,
                    curve: None,
                }],
                fill: Some(Fill::Pattern {
                    kind: 44,
                    fg: Rgba::opaque(Rgb::new(0, 0, 0)),
                    bg: Rgba::opaque(Rgb::new(255, 0, 0)),
                    nonzero: false,
                }),
                stroke: None,
                exclude: Vec::new(),
            }],
        };
        let r = Rect::from_points(corners);
        let render = |sm| {
            render_sized(
                &scene,
                &r,
                0.1,
                (240, 240),
                Some(Rgba::opaque(Rgb::WHITE)),
                PatternFrame::screen(),
                sm,
            )
            .unwrap()
        };
        let two_colors = |pm: &Pixmap| {
            (8..232).all(|y| {
                (8..232).all(|x| {
                    let p = pm.pixel(x, y).unwrap();
                    matches!((p.red(), p.green(), p.blue()), (255, 0, 0) | (0, 0, 0))
                })
            })
        };
        assert!(two_colors(&render(Smoothing::None)));
        for k in [2, 4] {
            assert!(!two_colors(&render(Smoothing::Supersample(k))), "k = {k}");
        }
    }

    #[test]
    fn bands_give_the_same_picture() {
        let scene = Scene {
            typeset: Vec::new(),
            prims: vec![Prim::Path {
                subpaths: vec![SubPath {
                    pts: vec![
                        Point::new(100.0, 50.0),
                        Point::new(2300.0, 1300.0),
                        Point::new(300.0, 2350.0),
                    ],
                    closed: true,
                    curve: None,
                }],
                fill: Some(Fill::Pattern {
                    kind: 44,
                    fg: Rgba::opaque(Rgb::new(0, 0, 0)),
                    bg: Rgba::opaque(Rgb::new(255, 0, 0)),
                    nonzero: false,
                }),
                stroke: Some(Stroke {
                    color: Rgba::opaque(Rgb::new(0, 0, 255)),
                    width: 30.0,
                    dash: vec![60.0, 40.0],
                    cap: CapStyle::Round,
                    join: JoinStyle::Round,
                }),
                exclude: Vec::new(),
            }],
        };
        let r = Rect::new(Point::ZERO, Point::new(2400.0, 2400.0));
        for k in [2, 4] {
            let draw = |band| {
                render_banded(
                    &scene,
                    &r,
                    0.1,
                    (240, 240),
                    Some(Rgba::opaque(Rgb::WHITE)),
                    PatternFrame::screen(),
                    Smoothing::Supersample(k),
                    band,
                )
                .unwrap()
            };
            let whole = draw(u64::MAX);
            // Bands of 7 rows (not a divisor of 240) and of one row.
            for rows in [7, 1] {
                let band = u64::from(240 * k * k) * rows;
                // tiny-skia computes in f32: a band's shifted origin rounds an edge pixel's
                // sub-samples now and then the other way, nowhere a seam.
                let b = draw(band);
                let pairs = whole.data().as_chunks::<4>().0.iter().zip(b.data().as_chunks::<4>().0);
                let differ = pairs.clone().filter(|(a, b)| a != b).count();
                let most = pairs
                    .flat_map(|(a, b)| a.iter().zip(b).map(|(a, b)| a.abs_diff(*b)))
                    .max();
                assert!(
                    differ * 200 < 240 * 240,
                    "k = {k}, {rows} rows a band: {differ} pixels differ"
                );
                assert!(most <= Some(128), "k = {k}, {rows} rows a band: by {most:?}");
            }
        }
    }

    #[test]
    fn refuses_huge_images() {
        let scene = Scene::default();
        let r = Rect::new(Point::ZERO, Point::new(1e9, 1e9));
        assert!(render_region(&scene, &r, 1.0, None, PatternFrame::screen()).is_err());
    }
}

#[cfg(test)]
mod miter_tests {
    use super::*;

    #[test]
    fn miter_limit_is_the_postscript_one() {
        // genps.c: `10 setmiterlimit`.
        let s = Stroke {
            color: Rgba::default(),
            width: 1.0,
            dash: Vec::new(),
            cap: CapStyle::Butt,
            join: JoinStyle::Miter,
        };
        assert!((sk_stroke(&s, 1.0, 0.0, true).miter_limit - 10.0).abs() < f32::EPSILON);
    }
}
