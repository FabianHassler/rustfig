//! RustFig rendering (layer L3): the scene of a document.
//!
//! [`build_scene`] turns a document into fig2dev's display list
//! ([`Scene`], from `fig2dev`), which the canvas rasterizes
//! ([`raster`], the same rasterizer fig2dev's bitmap languages use). The
//! exports don't come from here: the engine writes the document as Fig
//! text and runs fig2dev (plan B12), whose scene builder draws fig2dev's
//! objects with the same primitives.
//
// Ported from xfig src/u_redraw.c (drawing order, gray depths) and fig2dev
// dev/genps.c (`PSFONTMAG` text sizes, arrows on pie arcs) (xfig license,
// see LICENSE-xfig).

pub use fig2dev::scene::{
    font_px, head_at_end, line_width, pattern, raster, Fill, Prim, Rgba, Scene, Stroke, SubPath, TextPrim,
};

/// Fewer primitives than this are rasterized on one thread: the bands cost
/// more than they save.
#[cfg(not(target_arch = "wasm32"))]
const PARALLEL_MIN_PRIMS: usize = 3000;
/// Thinnest band (device rows) worth a thread of its own.
#[cfg(not(target_arch = "wasm32"))]
const PARALLEL_MIN_BAND: usize = 48;
/// Path points that make a scene worth bands even with few primitives (a
/// few long polylines, like a space-filling curve, cost per point).
#[cfg(not(target_arch = "wasm32"))]
const PARALLEL_MIN_POINTS: usize = 8000;
/// Leaves that make building the scene worth several threads (7,600
/// Penrose tiles take under a millisecond on one).
#[cfg(not(target_arch = "wasm32"))]
const PARALLEL_MIN_LEAVES: usize = 20_000;

/// Points of all paths of `scene`, counting up to `cap`.
#[cfg(not(target_arch = "wasm32"))]
fn path_points(scene: &Scene, cap: usize) -> usize {
    let mut n = 0;
    for p in &scene.prims {
        if let Prim::Path { subpaths, .. } = p {
            n += subpaths.iter().map(|s| s.pts.len()).sum::<usize>();
            if n >= cap {
                break;
            }
        }
    }
    n
}

/// Rasterise `scene` into a new `w` x `h` pixmap, in horizontal bands on
/// several threads when the scene is large (P6): each band is a pixmap of its
/// own, drawn with the transform moved up by its first row and a few rows
/// more on both sides ([`BAND_PAD`]), so the bands join as one render draws
/// them (within one antialiasing step of rounding; the rasterizer culls what
/// is outside its pixmap). Native only; wasm draws on one thread.
pub fn rasterize_banded(scene: &Scene, w: u32, h: u32, opts: &raster::RasterOptions) -> Option<raster::Pixmap> {
    #[cfg(not(target_arch = "wasm32"))]
    {
        let threads = std::thread::available_parallelism().map_or(1, |n| n.get()).min(16);
        let bands = threads.min(h as usize / PARALLEL_MIN_BAND);
        if bands >= 2
            && (scene.prims.len() >= PARALLEL_MIN_PRIMS
                || path_points(scene, PARALLEL_MIN_POINTS) >= PARALLEL_MIN_POINTS)
        {
            // More bands than threads smooths out uneven density.
            let n = (bands * 2).min(h as usize / PARALLEL_MIN_BAND).max(bands);
            return rasterize_in_bands(scene, w, h, opts, n, bands);
        }
    }
    let mut pm = raster::Pixmap::new(w, h)?;
    raster::rasterize(scene, &mut pm, opts);
    Some(pm)
}

/// Rows drawn above and below each band and thrown away: the rasterizer
/// clips at a pixmap's edge, which changes the antialiasing of the rows next
/// to it, so each band is drawn taller and only its own rows are kept.
#[cfg(not(target_arch = "wasm32"))]
const BAND_PAD: usize = 8;

/// The bands (of `rows` rows each, `n` in all) each primitive of `scene`
/// touches, as lists of primitive indices in drawing order: a band then
/// draws only those, instead of every band walking every primitive (on
/// 190,000 circles a third of the time). Paths are placed by their box,
/// widened by the band padding and a few pixels for antialiasing and the
/// thinnest lines; texts and pictures, whose ink may pass their box, go to
/// every band.
#[cfg(not(target_arch = "wasm32"))]
fn band_lists(scene: &Scene, t: &rustfig_geom::Affine, rows: usize, n: usize, threads: usize) -> Vec<Vec<u32>> {
    let slack = BAND_PAD as f64 + 4.0;
    let scale = t
        .apply_vec(Point::new(1.0, 0.0))
        .len()
        .max(t.apply_vec(Point::new(0.0, 1.0)).len());
    let range = |p: &Prim| -> (usize, usize) {
        let all = (0, n.saturating_sub(1));
        let Prim::Path { stroke, .. } = p else {
            return all;
        };
        // A sharp miter reaches far past the box's half line width: up to
        // the miter limit (10, PostScript's) times it.
        let miter = stroke.as_ref().map_or(0.0, |s| 5.0 * s.width * scale);
        let b = p.bbox();
        if b.is_empty() {
            return (1, 0);
        }
        let ys = [
            t.apply(b.min).y,
            t.apply(b.max).y,
            t.apply(Point::new(b.min.x, b.max.y)).y,
            t.apply(Point::new(b.max.x, b.min.y)).y,
        ];
        let y0 = ys.iter().copied().fold(f64::INFINITY, f64::min) - slack - miter;
        let y1 = ys.iter().copied().fold(f64::NEG_INFINITY, f64::max) + slack + miter;
        if !(y0.is_finite() && y1.is_finite()) {
            return all;
        }
        let band = |y: f64| ((y.max(0.0) / rows.max(1) as f64) as usize).min(n.saturating_sub(1));
        if y1 < 0.0 || y0 >= (rows * n) as f64 {
            return (1, 0);
        }
        (band(y0), band(y1))
    };
    // The boxes in chunks on all threads; the lists filled in order after.
    let chunk = scene.prims.len().div_ceil(threads.max(1)).max(1);
    let ranges: Vec<(usize, usize)> = std::thread::scope(|sc| {
        let handles: Vec<_> = scene
            .prims
            .chunks(chunk)
            .map(|c| sc.spawn(move || c.iter().map(range).collect::<Vec<_>>()))
            .collect();
        // A chunk whose thread failed puts its primitives in every band.
        handles
            .into_iter()
            .zip(scene.prims.chunks(chunk))
            .flat_map(|(h, c)| h.join().unwrap_or_else(|_| vec![(0, n.saturating_sub(1)); c.len()]))
            .collect()
    });
    let mut lists = vec![Vec::new(); n];
    for (i, (a, b)) in ranges.into_iter().enumerate() {
        for list in lists.iter_mut().take(b.saturating_add(1)).skip(a) {
            list.push(i as u32);
        }
    }
    lists
}

/// [`rasterize_banded`]'s work: `n` bands of rows on `threads` threads, each
/// drawn with [`BAND_PAD`] extra rows on both sides, joined into one pixmap.
#[cfg(not(target_arch = "wasm32"))]
fn rasterize_in_bands(
    scene: &Scene,
    w: u32,
    h: u32,
    opts: &raster::RasterOptions,
    n: usize,
    threads: usize,
) -> Option<raster::Pixmap> {
    let mut pm = raster::Pixmap::new(w, h)?;
    let rows = (h as usize).div_ceil(n.max(1));
    let lists = band_lists(scene, &opts.transform, rows, n.max(1), threads);
    let next = std::sync::atomic::AtomicUsize::new(0);
    let done: std::sync::Mutex<Vec<(usize, usize, raster::Pixmap)>> = std::sync::Mutex::new(Vec::new());
    std::thread::scope(|sc| {
        for _ in 0..threads.max(1) {
            sc.spawn(|| loop {
                let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                let y0 = i * rows;
                if y0 >= h as usize {
                    break;
                }
                let bh = rows.min(h as usize - y0);
                // The band with its padding, clipped to the image.
                let top = y0.saturating_sub(BAND_PAD);
                let bottom = (y0 + bh + BAND_PAD).min(h as usize);
                let Some(mut band) = raster::Pixmap::new(w, (bottom - top) as u32) else {
                    continue;
                };
                let mut o = *opts;
                o.transform = opts
                    .transform
                    .then(&rustfig_geom::Affine::translate(0.0, -(top as f64)));
                let prims = lists
                    .get(i)
                    .map(|l| l.iter().filter_map(|&k| scene.prims.get(k as usize)))
                    .into_iter()
                    .flatten();
                raster::rasterize_prims(prims, &mut band, &o, true);
                if let Ok(mut d) = done.lock() {
                    d.push((y0, y0 - top, band));
                }
            });
        }
    });
    let stride = w as usize * 4;
    let bands = done.into_inner().unwrap_or_default();
    if bands.len() != (h as usize).div_ceil(rows) {
        // A band failed (a poisoned lock or no memory): draw plainly.
        raster::rasterize(scene, &mut pm, opts);
        return Some(pm);
    }
    let dst = pm.data_mut();
    for (y0, skip, band) in bands {
        let bh = rows.min(h as usize - y0);
        let src = band.data().get(skip * stride..(skip + bh) * stride)?;
        if let Some(d) = dst.get_mut(y0 * stride..y0 * stride + src.len()) {
            d.copy_from_slice(src);
        }
    }
    Some(pm)
}

use fig2dev::scene::{fill, picture_prims, shape_prims, stroke, Shape};
use rustfig_geom::{ArrowSpec, Point, Rect, Seg};
use rustfig_model::{flatten_object, Arrow, ColorRef, Document, Object, ObjectKind, PolyKind, Style};
use std::collections::BTreeSet;
use std::sync::Arc;

// Special (LaTeX) texts typeset by TeX (F8): fig2dev's types, shared by the
// canvas and the exports. L3 never starts a process: the engine provides
// the typesetter.
pub use fig2dev::scene::typeset::{TextTypesetter as Typesetter, Typeset, TypesetRequest};

/// Options for building a scene.
#[derive(Debug, Clone, Default)]
pub struct SceneOptions {
    /// Draw special texts as TeX typeset them where the typesetter has them
    /// (canvas only; exports never set it).
    pub typeset: Option<Arc<dyn Typesetter>>,
    /// Depths that are off in the depth manager.
    pub hidden_depths: BTreeSet<i32>,
    /// Draw objects on hidden depths in gray instead of leaving them out
    /// (xfig's depth panel "Gray" setting).
    pub gray_hidden: bool,
    /// Draw for the screen: hidden texts appear as a placeholder.
    pub screen: bool,
    /// Factor on font sizes; `None` is 1. Exports of metric drawings use
    /// 76.2/80 so text keeps its point size while the drawing is magnified
    /// by 80/76.2 (fig2dev with xfig's `-F`, `genps.c` `PSFONTMAG`).
    pub text_scale: Option<f64>,
    /// Show special (LaTeX) texts as a Unicode approximation of their source
    /// (library icons and file previews: fast, no TeX). Never saved.
    pub approx_latex: bool,
}

/// The scene of a document: its objects back to front, as xfig draws them.
///
/// With compounds open (`Document::open`) the scene is the open compound;
/// where it was opened with "keep visible" the rest of the figure is drawn
/// behind it, all gray (`redisplay_objects` in xfig's `u_redraw.c`).
pub fn build_scene(doc: &Document, opts: &SceneOptions) -> Scene {
    let mut backdrop: Vec<std::sync::Arc<Object>> = Vec::new();
    for level in doc.open.iter().rev() {
        if !level.keep_visible {
            break;
        }
        backdrop.extend(level.parent.iter().cloned());
    }
    let mut prims = Vec::new();
    if !backdrop.is_empty() {
        let behind = Document {
            settings: doc.settings.clone(),
            colors: doc.colors.clone(),
            objects: backdrop,
            ..Document::default()
        };
        prims = scene_prims(&behind, opts);
        prims.iter_mut().for_each(Prim::gray_out);
    }
    prims.extend(scene_prims(doc, opts));
    Scene {
        prims,
        typeset: Vec::new(),
    }
}

fn scene_prims(doc: &Document, opts: &SceneOptions) -> Vec<Prim> {
    let leaves = sorted_leaves(doc, opts);
    #[cfg(not(target_arch = "wasm32"))]
    {
        // A large drawing flattens its objects on several threads, in runs
        // of leaves joined in order (P8): the scene is built on the UI
        // thread whenever the drawing changes.
        let threads = std::thread::available_parallelism().map_or(1, |n| n.get()).min(16);
        if threads >= 2 && leaves.len() >= PARALLEL_MIN_LEAVES {
            let run = leaves.len().div_ceil(threads * 4);
            let runs: Vec<&[(&Object, bool)]> = leaves.chunks(run).collect();
            let next = std::sync::atomic::AtomicUsize::new(0);
            let done: std::sync::Mutex<Vec<(usize, Vec<Prim>)>> = std::sync::Mutex::new(Vec::new());
            std::thread::scope(|sc| {
                for _ in 0..threads {
                    sc.spawn(|| loop {
                        let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                        let Some(part) = runs.get(i) else { break };
                        let prims = leaf_prims(doc, part, opts);
                        if let Ok(mut d) = done.lock() {
                            d.push((i, prims));
                        }
                    });
                }
            });
            let mut parts = done.into_inner().unwrap_or_default();
            // Every run is there unless a lock was poisoned: then build plainly.
            if parts.len() == runs.len() {
                parts.sort_by_key(|(i, _)| *i);
                let mut prims = Vec::with_capacity(leaves.len());
                for (_, p) in parts {
                    prims.extend(p);
                }
                return prims;
            }
        }
    }
    leaf_prims(doc, &leaves, opts)
}

/// The leaves to draw in drawing order, each with whether it is gray.
fn sorted_leaves<'a>(doc: &'a Document, opts: &SceneOptions) -> Vec<(&'a Object, bool)> {
    let mut leaves: Vec<(&Object, bool)> = Vec::with_capacity(doc.leaf_count());
    doc.for_each_leaf_xfig_order(&mut |o| {
        let hidden = opts.hidden_depths.contains(&o.depth());
        if !hidden || opts.gray_hidden {
            leaves.push((o, hidden));
        }
    });
    // xfig's order: depths that are off (gray) behind everything, then
    // back to front; within a depth, the stable sort keeps xfig's type
    // order from the walk above (`u_redraw.c` `redisplay_objects`).
    leaves.sort_by_key(|(o, gray)| (!*gray, std::cmp::Reverse(o.depth())));
    leaves
}

/// The primitives of `leaves` in order, gray where marked.
fn leaf_prims(doc: &Document, leaves: &[(&Object, bool)], opts: &SceneOptions) -> Vec<Prim> {
    let mut prims = Vec::with_capacity(leaves.len());
    for &(o, gray) in leaves {
        let first = prims.len();
        object_prims(doc, o, opts, &mut prims);
        if gray {
            if let Some(new) = prims.get_mut(first..) {
                new.iter_mut().for_each(Prim::gray_out);
            }
        }
    }
    prims
}

fn color(doc: &Document, c: ColorRef) -> Rgba {
    Rgba::opaque(doc.rgb(c))
}

fn fill_for(doc: &Document, s: &Style) -> Option<Fill> {
    fill(
        s.area_fill,
        color(doc, s.pen_color),
        doc.rgb(s.fill_color),
        s.fill_color.is_default_or_black(),
        s.fill_color == ColorRef::WHITE,
    )
}

/// The stroke for an object's style. `round_dots`: fig2dev draws dotted
/// ellipses and closed splines with round caps (dots); other objects use
/// their cap style.
fn stroke_for(doc: &Document, s: &Style, round_dots: bool) -> Option<Stroke> {
    stroke(
        s.thickness,
        s.line,
        s.style_val,
        color(doc, s.pen_color),
        s.cap,
        s.join,
        round_dots,
    )
}

/// An arrowhead as the geometry draws it.
pub fn arrow_spec(a: &Arrow) -> ArrowSpec {
    ArrowSpec {
        kind: a.kind,
        style: a.style,
        thickness: a.thickness,
        width: a.width,
        height: a.height,
    }
}

/// The corners of a typeset text's box (top-left, top-right, bottom-right,
/// bottom-left of the unrotated text) at the text's anchor, justification
/// and angle; `pad` widens it on every side (Fig units).
pub fn typeset_corners(
    origin: Point,
    angle: f64,
    justify: rustfig_model::Justify,
    ts: &Typeset,
    pad: f64,
) -> [Point; 4] {
    fig2dev::scene::typeset::corners(origin, angle, justify, ts, pad)
}

/// The typeset text as a vector picture at the text's anchor, justification
/// and angle.
fn typeset_prim(origin: Point, angle: f64, justify: rustfig_model::Justify, ts: &Typeset) -> Prim {
    Prim::PdfPicture {
        corners: typeset_corners(origin, angle, justify, ts, ts.margin_pt * 1200.0 / 72.0),
        flipped: false,
        pdf: ts.pdf.clone(),
    }
}

/// A text in an installed font (F7) as glyph outlines, or `None` when it has
/// none or the font is missing (the Fig font is drawn then).
fn local_text_prim(doc: &Document, t: &rustfig_model::Text, text: &str, opts: &SceneOptions) -> Option<Prim> {
    use rustfig_text::PathOp;
    let name = t.local_font.as_deref()?;
    let size = t.size * opts.text_scale.filter(|s| s.is_finite() && *s > 0.0).unwrap_or(1.0);
    let shaped = rustfig_text::shape_local(name, size, text)?;
    let angle = if t.angle.is_finite() { t.angle } else { 0.0 };
    let rot = rustfig_geom::Affine::rotate(angle);
    let mut subpaths: Vec<SubPath> = Vec::new();
    for (line, w) in shaped.lines.iter().zip(shaped.line_widths.iter()) {
        let dx = match t.justify {
            rustfig_model::Justify::Left => 0.0,
            rustfig_model::Justify::Center => -w / 2.0,
            rustfig_model::Justify::Right => -w,
        };
        let map = |x: f64, y: f64| t.origin + rot.apply_vec(Point::new(x + dx, y));
        let mut cur: Option<(Vec<Point>, Vec<Seg>)> = None;
        let mut last = Point::new(0.0, 0.0);
        let mut finish = |c: &mut Option<(Vec<Point>, Vec<Seg>)>| {
            if let Some((pts, curve)) = c.take() {
                if pts.len() > 2 {
                    subpaths.push(SubPath {
                        pts,
                        closed: true,
                        curve: Some(curve),
                    });
                }
            }
        };
        for op in line {
            match *op {
                PathOp::Move(x, y) => {
                    finish(&mut cur);
                    last = map(x, y);
                    cur = Some((vec![last], vec![Seg::Move(last)]));
                }
                PathOp::Line(x, y) => {
                    if let Some((pts, curve)) = cur.as_mut() {
                        last = map(x, y);
                        pts.push(last);
                        curve.push(Seg::Line(last));
                    }
                }
                PathOp::Quad(a, b, x, y) => {
                    if let Some((pts, curve)) = cur.as_mut() {
                        let (q, e) = (map(a, b), map(x, y));
                        // Elevate to a cubic.
                        let c1 = last + (q - last) * (2.0 / 3.0);
                        let c2 = e + (q - e) * (2.0 / 3.0);
                        flatten_cubic(last, c1, c2, e, pts);
                        curve.push(Seg::Cubic(c1, c2, e));
                        last = e;
                    }
                }
                PathOp::Cubic(a, b, c, d, x, y) => {
                    if let Some((pts, curve)) = cur.as_mut() {
                        let (c1, c2, e) = (map(a, b), map(c, d), map(x, y));
                        flatten_cubic(last, c1, c2, e, pts);
                        curve.push(Seg::Cubic(c1, c2, e));
                        last = e;
                    }
                }
                PathOp::Close => finish(&mut cur),
            }
        }
        finish(&mut cur);
    }
    if subpaths.is_empty() {
        return None;
    }
    Some(Prim::Path {
        subpaths,
        fill: Some(Fill::Solid(color(doc, t.color))),
        stroke: None,
        exclude: Vec::new(),
    })
}

fn flatten_cubic(p0: Point, p1: Point, p2: Point, p3: Point, out: &mut Vec<Point>) {
    const STEPS: usize = 8;
    for i in 1..=STEPS {
        let t = i as f64 / STEPS as f64;
        let u = 1.0 - t;
        let (a, b, c, d) = (u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t);
        out.push(Point::new(
            a * p0.x + b * p1.x + c * p2.x + d * p3.x,
            a * p0.y + b * p1.y + c * p2.y + d * p3.y,
        ));
    }
}

fn object_prims(doc: &Document, o: &Object, opts: &SceneOptions, out: &mut Vec<Prim>) {
    match &o.kind {
        ObjectKind::Text(t) => {
            let text = if opts.screen && t.is_hidden() {
                "<<>>".to_string()
            } else if opts.approx_latex && t.is_special() {
                rustfig_text::latex_approx(&t.text)
            } else {
                t.text.clone()
            };
            if opts.screen && t.is_special() && !t.is_hidden() {
                if let Some(ts) = opts.typeset.as_ref().and_then(|ty| {
                    ty.typeset(&TypesetRequest {
                        text: &t.text,
                        font: t.font,
                        postscript: t.is_postscript(),
                        size: t.size,
                        color: color(doc, t.color),
                    })
                }) {
                    out.push(typeset_prim(t.origin, t.angle, t.justify, &ts));
                    return;
                }
            }
            if let Some(prim) = local_text_prim(doc, t, &text, opts) {
                out.push(prim);
                return;
            }
            out.push(Prim::Text(TextPrim {
                origin: t.origin,
                angle: if t.angle.is_finite() { t.angle } else { 0.0 },
                size: t.size * opts.text_scale.filter(|s| s.is_finite() && *s > 0.0).unwrap_or(1.0),
                justify: t.justify,
                font: t.font,
                postscript: t.is_postscript(),
                text,
                color: color(doc, t.color),
                special: t.is_special(),
                // An installed font is drawn above (`local_text_prim`); here
                // it is missing, so the Fig font stands in.
                local_font: None,
            }));
        }
        ObjectKind::Polyline(p) if p.kind == PolyKind::Picture => {
            let r = Rect::from_points(p.points.iter().copied());
            if r.is_empty() {
                return;
            }
            let pic = p.picture.as_ref();
            let frame = if p.style.thickness > 0 {
                stroke_for(doc, &p.style, false)
            } else {
                None
            };
            picture_prims(
                r.corners(),
                pic.and_then(|pic| pic.image.clone()),
                pic.is_some_and(|pic| pic.flipped),
                pic.map(|pic| pic.file.as_str()).unwrap_or_default(),
                frame,
                out,
            );
        }
        ObjectKind::Compound(_) => {}
        _ => {
            let Some(style) = o.style() else { return };
            let round_dots = match &o.kind {
                ObjectKind::Ellipse(_) => true,
                ObjectKind::Spline(s) => s.closed,
                _ => false,
            };
            let (fwd, back) = match &o.kind {
                ObjectKind::Polyline(p) if p.kind == PolyKind::Polyline => (p.forward_arrow, p.backward_arrow),
                ObjectKind::Spline(s) if !s.closed => (s.forward_arrow, s.backward_arrow),
                ObjectKind::Arc(a) => (a.forward_arrow, a.backward_arrow),
                _ => (None, None),
            };
            // Pie wedges carry their arrows on the arc (fig2dev draws them).
            let pie_arc = match &o.kind {
                ObjectKind::Arc(a) if a.pie && (fwd.is_some() || back.is_some()) => {
                    let mut open = o.clone();
                    if let ObjectKind::Arc(oa) = &mut open.kind {
                        oa.pie = false;
                    }
                    flatten_object(&open).into_iter().next().map(|p| p.pts)
                }
                _ => None,
            };
            shape_prims(
                Shape {
                    paths: flatten_object(o).into_iter().map(|p| (p.pts, p.closed)).collect(),
                    exact: exact_outline(o),
                    fill: fill_for(doc, style),
                    stroke: stroke_for(doc, style, round_dots),
                    pen: color(doc, style.pen_color),
                    thickness: f64::from(style.thickness),
                    forward_arrow: fwd.as_ref().map(arrow_spec),
                    backward_arrow: back.as_ref().map(arrow_spec),
                    // Splines aim their heads along the end tangent, as polylines along the
                    // last segment (genps.c and xfig); arcs along a chord.
                    poly: matches!(&o.kind, ObjectKind::Polyline(_) | ObjectKind::Spline(_)),
                    pie_arc,
                },
                out,
            );
        }
    }
}

/// An object's outline as lines and curves, where it has curves (ellipses,
/// arcs, rounded boxes); others are exact as their points.
fn exact_outline(o: &Object) -> Option<Vec<Seg>> {
    match &o.kind {
        ObjectKind::Ellipse(e) => Some(rustfig_geom::ellipse_path(e.center, e.radii.x, e.radii.y, e.angle)),
        ObjectKind::Arc(a) => {
            let g = rustfig_geom::arc_from_three_points(a.points[0], a.points[1], a.points[2])?;
            Some(rustfig_geom::arc_path(&rustfig_model::arc_geom(a, g), a.pie))
        }
        // Radius 0 is a plain box: its points, so dashes start at the same
        // corner as before (the curve path starts at another).
        ObjectKind::Polyline(p) if p.kind == PolyKind::ArcBox && p.radius > 0 => {
            let r = Rect::from_points(p.points.iter().copied());
            Some(rustfig_geom::round_rect_path(
                &r,
                f64::from(p.radius.max(0)) * rustfig_geom::FIG_PER_STYLE_UNIT,
            ))
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rustfig_geom::Point;
    use rustfig_model::{Polyline, Style};

    fn circle(x: f64, y: f64, r: f64, depth: i32, fill: i32) -> Object {
        let mut style = Style::default();
        style.area_fill = fill;
        style.depth = depth;
        Object::new(ObjectKind::Ellipse(rustfig_model::Ellipse {
            kind: rustfig_model::EllipseKind::CircleRadius,
            style,
            direction: 1,
            angle: 0.0,
            center: Point::new(x, y),
            radii: Point::new(r, r),
            start: Point::new(x, y),
            end: Point::new(x + r, y),
        }))
    }

    /// A scene built on several threads is the one a single thread builds,
    /// primitive for primitive, gray depths and xfig's order included (P8).
    #[test]
    fn parallel_scene_equals_one_thread() {
        let mut doc = Document::new();
        for i in 0..(PARALLEL_MIN_LEAVES as i32 + 3000) {
            let (x, y) = (f64::from(i % 150) * 80.0, f64::from(i / 150) * 80.0);
            let o = if i % 3 == 0 {
                circle(
                    x,
                    y,
                    30.0 + f64::from(i % 7),
                    40 + i % 5,
                    [-1, 20, 41][(i % 3) as usize],
                )
            } else {
                let mut style = Style::default();
                style.depth = 40 + i % 5;
                let pts = vec![
                    Point::new(x, y),
                    Point::new(x + 50.0, y + 20.0),
                    Point::new(x + 10.0, y + 60.0),
                ];
                Object::new(ObjectKind::Polyline(Polyline::new(
                    rustfig_model::PolyKind::Polyline,
                    style,
                    pts,
                )))
            };
            doc.objects.push(std::sync::Arc::new(o));
        }
        let opts = SceneOptions {
            hidden_depths: [42].into_iter().collect(),
            gray_hidden: true,
            ..SceneOptions::default()
        };
        let parallel = build_scene(&doc, &opts);
        let one = leaf_prims(&doc, &sorted_leaves(&doc, &opts), &opts);
        assert_eq!(parallel.prims.len(), one.len());
        assert!(parallel.prims == one, "the parallel scene differs from one thread's");
    }

    /// Curves are drawn from their exact outline (fig2dev 0.9.9), which
    /// differs from the flattened one only at edge pixels.
    #[test]
    fn exact_curves_draw_like_their_flattening() {
        let mut doc = Document::new();
        for (i, r) in [20.0, 45.0, 90.0, 300.0, 1200.0].into_iter().enumerate() {
            let x = 400.0 + i as f64 * 2700.0;
            doc.objects
                .push(std::sync::Arc::new(circle(x + r, 1500.0, r, 50, [-1, 20][i % 2])));
        }
        let exact = build_scene(&doc, &SceneOptions::default());
        assert!(exact
            .prims
            .iter()
            .any(|p| matches!(p, Prim::Path { subpaths, .. } if subpaths.iter().any(|s| s.curve.is_some()))));
        let mut flat = exact.clone();
        for p in &mut flat.prims {
            if let Prim::Path { subpaths, .. } = p {
                subpaths.iter_mut().for_each(|s| s.curve = None);
            }
        }
        let opts = raster::RasterOptions {
            transform: rustfig_geom::Affine::scale(0.06, 0.06),
            min_line_px: 1.0,
            adjust_px: 0.0,
            pattern_k: 1,
            pattern: pattern::PatternFrame::screen(),
        };
        let (w, h) = (900, 220);
        let mut a = raster::Pixmap::new(w, h).unwrap();
        let mut b = raster::Pixmap::new(w, h).unwrap();
        raster::rasterize(&exact, &mut a, &opts);
        raster::rasterize(&flat, &mut b, &opts);
        let drawn = a.data().chunks(4).filter(|p| p[3] > 0).count();
        let off = a
            .data()
            .chunks(4)
            .zip(b.data().chunks(4))
            .filter(|(p, q)| p.iter().zip(q.iter()).any(|(x, y)| x.abs_diff(*y) > 96))
            .count();
        assert!(drawn > 1000, "nothing drawn");
        assert!(off * 100 < drawn, "{off} of {drawn} pixels differ by more than 96");
    }

    /// Every test figure (arcs, arrows, ellipses, splines, text, patterns, …)
    /// drawn in padded bands has the pixels of one render: without the
    /// padding, curves and thin lines had kinks (whole pixels flipped) at the
    /// band edges.
    #[test]
    fn bands_equal_one_render_on_every_fixture() {
        rustfig_text::set_builtin_fonts(true);
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../engine/tests/fixtures");
        let mut n = 0;
        for e in std::fs::read_dir(dir).unwrap() {
            let p = e.unwrap().path();
            if p.extension().is_none_or(|x| x != "fig") {
                continue;
            }
            let doc = rustfig_format::read_any(&std::fs::read(&p).unwrap()).unwrap();
            let scene = build_scene(&doc, &SceneOptions::default());
            for zoom in [0.05, 0.1, 0.3] {
                let (w, h) = (640, 480);
                let opts = raster::RasterOptions {
                    transform: rustfig_geom::Affine::scale(zoom, zoom),
                    min_line_px: 1.0,
                    adjust_px: 0.0,
                    pattern_k: 1,
                    pattern: pattern::PatternFrame::screen(),
                };
                let banded = rasterize_in_bands(&scene, w, h, &opts, 7, 3).unwrap();
                let mut single = raster::Pixmap::new(w, h).unwrap();
                raster::rasterize(&scene, &mut single, &opts);
                let diff = banded.data().iter().zip(single.data()).filter(|(a, b)| a != b).count();
                let worst = banded
                    .data()
                    .iter()
                    .zip(single.data())
                    .map(|(a, b)| a.abs_diff(*b))
                    .max()
                    .unwrap_or(0);
                // No pixel flips at a band edge (unpadded bands differed by up
                // to 255); what remains is rounding of the shifted coordinates,
                // one antialiasing step (64) on a few edge pixels.
                assert!(
                    worst <= 64 && diff * 1000 <= banded.data().len(),
                    "{} at zoom {zoom}: {diff} bytes differ, by up to {worst}",
                    p.display()
                );
            }
            n += 1;
        }
        assert!(n >= 10, "fixtures found: {n}");
    }

    /// Bands join exactly as one render draws them (P6).
    #[test]
    fn banded_raster_equals_single_render() {
        let mut doc = Document::new();
        for i in 0..4000 {
            let x = f64::from(i % 80) * 150.0;
            let y = f64::from(i / 80) * 150.0;
            let mut style = Style::default();
            style.area_fill = [-1, 20, 41, 45, 50, 62][(i % 6) as usize]; // none, tint, patterns
            style.fill_color = ColorRef::BLACK;
            style.thickness = 1 + i % 3;
            let p = Polyline::new(
                rustfig_model::PolyKind::Box,
                style,
                vec![
                    Point::new(x, y),
                    Point::new(x + 120.0, y),
                    Point::new(x + 120.0, y + 120.0),
                    Point::new(x, y + 120.0),
                    Point::new(x, y),
                ],
            );
            doc.objects
                .push(std::sync::Arc::new(Object::new(ObjectKind::Polyline(p))));
        }
        let scene = build_scene(&doc, &SceneOptions::default());
        let opts = raster::RasterOptions {
            transform: rustfig_geom::Affine::scale(0.06, 0.06),
            min_line_px: 1.0,
            adjust_px: 0.0,
            pattern_k: 1,
            pattern: pattern::PatternFrame::screen(),
        };
        let banded = rasterize_banded(&scene, 700, 500, &opts).unwrap();
        let mut single = raster::Pixmap::new(700, 500).unwrap();
        raster::rasterize(&scene, &mut single, &opts);
        assert!(banded.data() == single.data(), "bands differ from a single render");
    }

    #[test]
    fn few_long_polylines_are_banded_and_match_a_single_render() {
        let mut doc = Document::new();
        for i in 0..20 {
            let mut style = Style::default();
            style.thickness = 2;
            let pts: Vec<Point> = (0..500)
                .map(|k| {
                    let f = f64::from(k);
                    Point::new(f * 20.0, 4000.0 + f64::from(i) * 300.0 + (f * 0.7).sin() * 200.0)
                })
                .collect();
            let p = Polyline::new(rustfig_model::PolyKind::Polyline, style, pts);
            doc.objects
                .push(std::sync::Arc::new(Object::new(ObjectKind::Polyline(p))));
        }
        let scene = build_scene(&doc, &SceneOptions::default());
        assert!(scene.prims.len() < PARALLEL_MIN_PRIMS && path_points(&scene, usize::MAX) >= PARALLEL_MIN_POINTS);
        let opts = raster::RasterOptions {
            transform: rustfig_geom::Affine::scale(0.1, 0.1),
            min_line_px: 1.0,
            adjust_px: 0.0,
            pattern_k: 1,
            pattern: pattern::PatternFrame::screen(),
        };
        let banded = rasterize_banded(&scene, 1000, 800, &opts).unwrap();
        let mut single = raster::Pixmap::new(1000, 800).unwrap();
        raster::rasterize(&scene, &mut single, &opts);
        // Strokes are not bit-identical across band edges (the stroker
        // works in floats from a moved origin): a few edge pixels differ in
        // coverage by a few percent.
        let (mut n, mut mx) = (0, 0i32);
        for (a, b) in banded.data().iter().zip(single.data()) {
            if a != b {
                n += 1;
                mx = mx.max((i32::from(*a) - i32::from(*b)).abs());
            }
        }
        assert!(
            n < 2000 && mx <= 32,
            "bands differ from a single render: {n} bytes, max {mx}"
        );
    }

    #[test]
    fn approx_latex_applies_to_special_text_only_when_asked() {
        use rustfig_model::{text_flags, Justify, Text};
        let mut doc = Document::new();
        doc.objects.push(std::sync::Arc::new(Object::new(ObjectKind::Text(Text {
            justify: Justify::Left,
            color: ColorRef::BLACK,
            depth: 50,
            pen_style: -1,
            font: 0,
            size: 12.0,
            angle: 0.0,
            flags: text_flags::SPECIAL,
            height: 100.0,
            length: 300.0,
            origin: Point::new(100.0, 100.0),
            text: r"$\lambda/2$".into(),
            local_font: None,
        }))));
        let text_of = |opts: &SceneOptions| {
            let sc = build_scene(&doc, opts);
            sc.prims
                .iter()
                .find_map(|p| match p {
                    Prim::Text(t) => Some(t.text.clone()),
                    _ => None,
                })
                .unwrap_or_default()
        };
        assert_eq!(text_of(&SceneOptions::default()), r"$\lambda/2$");
        let opts = SceneOptions {
            approx_latex: true,
            ..SceneOptions::default()
        };
        assert_eq!(text_of(&opts), "λ/2");
    }

    #[test]
    fn depth_order() {
        let mut doc = Document::new();
        let mut front = Style::default();
        front.depth = 10;
        let mut back = Style::default();
        back.depth = 90;
        back.pen_color = ColorRef(4);
        doc.objects
            .push(std::sync::Arc::new(Object::new(ObjectKind::Polyline(Polyline::rect(
                front,
                Point::ZERO,
                Point::new(10.0, 10.0),
            )))));
        doc.objects
            .push(std::sync::Arc::new(Object::new(ObjectKind::Polyline(Polyline::rect(
                back,
                Point::ZERO,
                Point::new(10.0, 10.0),
            )))));
        let s = build_scene(&doc, &SceneOptions::default());
        assert_eq!(s.prims.len(), 2);
        let Prim::Path { stroke: Some(st), .. } = &s.prims[0] else {
            panic!()
        };
        assert_eq!(st.color.r, 255);
    }

    fn rect_at(depth: i32, pen: i32, x: f64) -> Object {
        let mut st = Style::default();
        st.depth = depth;
        st.pen_color = ColorRef(pen);
        Object::new(ObjectKind::Polyline(Polyline::rect(
            st,
            Point::new(x, 0.0),
            Point::new(x + 10.0, 10.0),
        )))
    }

    fn stroke_pens(s: &Scene) -> Vec<u8> {
        s.prims
            .iter()
            .filter_map(|p| match p {
                Prim::Path { stroke: Some(st), .. } => Some(st.color.r),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn xfig_draw_order_within_a_depth() {
        use rustfig_model::{Arc as FigArc, Compound};
        // Same depth: a line listed before an arc, and a compound holding a
        // line. xfig draws arcs, then compounds, then lines.
        let mut doc = Document::new();
        doc.objects.push(std::sync::Arc::new(rect_at(50, 4, 0.0))); // red line
        let mut st = Style::default();
        st.depth = 50;
        st.pen_color = ColorRef(1); // blue arc
        let arc = FigArc::through(
            st,
            Point::new(0.0, 0.0),
            Point::new(5.0, 5.0),
            Point::new(10.0, 0.0),
            false,
        )
        .unwrap();
        doc.objects.push(std::sync::Arc::new(Object::new(ObjectKind::Arc(arc))));
        doc.objects
            .push(std::sync::Arc::new(Object::new(ObjectKind::Compound(Compound {
                objects: vec![rect_at(50, 2, 20.0)], // green line in a compound
            }))));
        let s = build_scene(&doc, &SceneOptions::default());
        // Red channel of each stroke: blue arc 0, green compound member 0, red line 255.
        let order: Vec<u8> = s
            .prims
            .iter()
            .filter_map(|p| match p {
                Prim::Path { stroke: Some(st), .. } => Some(if st.color.b == 255 {
                    1
                } else if st.color.g == 255 {
                    2
                } else {
                    4
                }),
                _ => None,
            })
            .collect();
        assert_eq!(order, vec![1, 2, 4]);
    }

    #[test]
    fn gray_depths_are_drawn_behind_active_ones() {
        let mut doc = Document::new();
        doc.objects.push(std::sync::Arc::new(rect_at(90, 4, 0.0))); // active, at the back
        doc.objects.push(std::sync::Arc::new(rect_at(10, 4, 0.0))); // off, in front
        let opts = SceneOptions {
            hidden_depths: [10].into_iter().collect(),
            gray_hidden: true,
            ..SceneOptions::default()
        };
        let pens = stroke_pens(&build_scene(&doc, &opts));
        // The gray (r == g == b, light) one comes first.
        assert!(pens[0] >= 170 && pens[0] < 255, "{pens:?}");
        assert_eq!(pens[1], 255);
    }

    #[test]
    fn hidden_depths_blank_or_gray() {
        let mut doc = Document::new();
        let mut st = Style::default();
        st.depth = 30;
        st.pen_color = ColorRef(4);
        doc.objects
            .push(std::sync::Arc::new(Object::new(ObjectKind::Polyline(Polyline::rect(
                st,
                Point::ZERO,
                Point::new(10.0, 10.0),
            )))));
        let mut opts = SceneOptions {
            hidden_depths: [30].into_iter().collect(),
            ..SceneOptions::default()
        };
        assert!(build_scene(&doc, &opts).prims.is_empty());
        opts.gray_hidden = true;
        let s = build_scene(&doc, &opts);
        let Prim::Path { stroke: Some(st), .. } = &s.prims[0] else {
            panic!()
        };
        let c = st.color;
        assert!(c.r == c.g && c.g == c.b && c.r >= 170, "{c:?} is not a light gray");
    }

    #[test]
    fn arrows_clip_the_line() {
        let mut doc = Document::new();
        let mut p = Polyline::new(
            PolyKind::Polyline,
            Style::default(),
            vec![Point::ZERO, Point::new(1000.0, 0.0)],
        );
        p.forward_arrow = Some(Arrow::default());
        doc.objects
            .push(std::sync::Arc::new(Object::new(ObjectKind::Polyline(p))));
        let s = build_scene(&doc, &SceneOptions::default());
        assert_eq!(s.prims.len(), 2);
        // As xfig: the line keeps its end and is not drawn in the head's clip area.
        let Prim::Path { subpaths, exclude, .. } = &s.prims[0] else {
            panic!()
        };
        assert_eq!(subpaths[0].pts[1].x, 1000.0);
        assert_eq!(exclude.len(), 1);
        assert!(exclude[0].iter().any(|q| q.x > 1000.0));
    }
}
