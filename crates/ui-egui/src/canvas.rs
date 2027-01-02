//! The drawing canvas: document raster, overlay, grid, page border and
//! pointer input.

use crate::theme::Tokens;
use crate::App;
use egui::{pos2, vec2, Color32, Pos2, Rect, Sense, Shape, Stroke, TextureHandle, TextureOptions};
use rustfig_engine::{Button, Overlay, ToolEvent};
use rustfig_geom::{Affine, Point};
use rustfig_model::{Document, ObjectId, ObjectKind};
use rustfig_render::raster::RasterOptions;
use rustfig_render::{Scene, SceneOptions};

#[derive(Debug, Clone, PartialEq)]
struct DocKey {
    revision: u64,
    zoom: u64,
    ox: u64,
    oy: u64,
    w: usize,
    h: usize,
    hide: Vec<ObjectId>,
}

impl DocKey {
    /// The view the raster was made for.
    fn view(&self, ppp: f32) -> rustfig_engine::View {
        let mut v = rustfig_engine::View {
            zoom: f64::from_bits(self.zoom),
            origin: Point::new(f64::from_bits(self.ox), f64::from_bits(self.oy)),
            ..Default::default()
        };
        v.size = (self.w as f64 / f64::from(ppp), self.h as f64 / f64::from(ppp));
        v
    }

    /// Same drawing, maybe another view.
    fn same_drawing(&self, o: &DocKey) -> bool {
        self.revision == o.revision && self.hide == o.hide
    }

    /// Same view, maybe another drawing or other objects hidden: the
    /// raster can be patched where what it shows changed.
    fn same_view(&self, o: &DocKey) -> bool {
        (self.zoom, self.ox, self.oy, self.w, self.h) == (o.zoom, o.ox, o.oy, o.w, o.h)
    }
}

/// A document raster being made on a background thread (A7).
#[cfg(not(target_arch = "wasm32"))]
struct Job {
    key: DocKey,
    /// The drawing being rendered.
    doc: Document,
    /// The raster and how long it took (ms).
    rx: std::sync::mpsc::Receiver<(egui::ColorImage, f64)>,
}

/// The objects of a Move/Copy drag as one image with a margin, drawn
/// shifted by the pointer's distance from where the image was made: a drag
/// costs one render, not one per pointer move (P6).
struct DragLayer {
    key: DocKey,
    shifted: rustfig_engine::tools::Shifted,
    /// The shift (Fig units) the image was rendered with.
    anchor: Point,
    /// Margin around the canvas (physical pixels).
    margin: (usize, usize),
    tex: TextureHandle,
}

/// A drag layer being rendered on a background thread.
#[cfg(not(target_arch = "wasm32"))]
struct LayerJob {
    key: DocKey,
    shifted: rustfig_engine::tools::Shifted,
    anchor: Point,
    margin: (usize, usize),
    rx: std::sync::mpsc::Receiver<(egui::ColorImage, f64)>,
}

/// Show `img` as the drag layer.
fn set_drag_layer(
    app: &mut App,
    ctx: &egui::Context,
    img: egui::ColorImage,
    key: DocKey,
    shifted: rustfig_engine::tools::Shifted,
    anchor: Point,
    margin: (usize, usize),
) {
    let tex = match app.canvas.drag_layer.take() {
        Some(mut l) => {
            l.tex.set(img, TextureOptions::NEAREST);
            l.tex
        }
        None => ctx.load_texture("drag", img, TextureOptions::NEAREST),
    };
    app.canvas.drag_layer = Some(DragLayer {
        key,
        shifted,
        anchor,
        margin,
        tex,
    });
}

#[derive(Default)]
pub struct CanvasState {
    #[cfg(not(target_arch = "wasm32"))]
    layer_job: Option<LayerJob>,
    /// Milliseconds the last drag layer took (decides on a background thread).
    #[cfg(not(target_arch = "wasm32"))]
    layer_ms: f64,
    doc_tex: Option<TextureHandle>,
    /// What `doc_tex` shows (it may lag behind the view while a new raster
    /// is made; it is then drawn moved and scaled to the current view).
    doc_key: Option<DocKey>,
    /// The drawing `doc_tex` shows, without the hidden objects (its objects
    /// shared with the engine's, so
    /// unchanged ones compare by pointer): what an edit changed is redrawn
    /// alone (gap 36).
    drawn: Option<Document>,
    /// The scene of the current drawing, kept across pans and zooms.
    scene: Option<(DocKey, std::sync::Arc<Scene>)>,
    #[cfg(not(target_arch = "wasm32"))]
    job: Option<Job>,
    ov_tex: Option<TextureHandle>,
    ov_key: Option<(Overlay, DocKey)>,
    /// The objects being dragged, rendered once (P6).
    drag_layer: Option<DragLayer>,
    /// Pointer position in Fig units, if over the canvas.
    pub cursor: Option<Point>,
    last_sent: Option<Point>,
    /// View › Zoom box: the next left press starts a zoom box, as with
    /// Control held (the way on macOS, where Control + click is the right
    /// button).
    pub zoom_box_next: bool,
    /// The tool button of a press that started on the canvas.
    pressing: Option<(egui::PointerButton, Button)>,
    /// Panning with space+drag.
    panning: bool,
    /// Milliseconds the last document render took.
    pub render_ms: f64,
    /// The raster on screen is not the current view yet (a render is running or about to start);
    /// the control channel reports it as `canvas_pending` (speed measurements wait for it).
    pub pending: bool,
    /// A touch held down, waiting to become a right click.
    long_press: LongPress,
    /// Ctrl+wheel notches not yet turned into a zoom step (a trackpad
    /// sends fractions of one).
    wheel_zoom: f32,
}

/// Trackpad points of Ctrl+scroll that make one zoom notch.
const WHEEL_ZOOM_POINTS: f32 = 50.0;

/// Seconds a touch must stay put to count as a right click.
const LONG_PRESS_SECS: f64 = 0.5;
/// Points a touch may drift and still be a long press.
const LONG_PRESS_SLOP: f32 = 8.0;

/// Touch long-press detector: a touch held for `LONG_PRESS_SECS` without
/// moving more than `LONG_PRESS_SLOP` points acts as the right button.
#[derive(Default, Clone, Copy, Debug, PartialEq)]
pub(crate) struct LongPress {
    start: Option<(Pos2, f64)>,
    fired: bool,
}

impl LongPress {
    pub(crate) fn begin(&mut self, pos: Pos2, now: f64) {
        self.start = Some((pos, now));
        self.fired = false;
    }
    pub(crate) fn moved(&mut self, pos: Pos2) {
        if let Some((p0, _)) = self.start {
            if (pos - p0).length() > LONG_PRESS_SLOP {
                self.start = None;
            }
        }
    }
    /// The touch ended; true if the long press had fired (the lift must
    /// then not count as a left click).
    pub(crate) fn end(&mut self) -> bool {
        let f = self.fired;
        *self = Self::default();
        f
    }
    pub(crate) fn cancel(&mut self) {
        self.start = None;
    }
    /// The press position once, when the hold time has passed.
    pub(crate) fn poll(&mut self, now: f64) -> Option<Pos2> {
        let (p, t) = self.start?;
        if now - t >= LONG_PRESS_SECS {
            self.start = None;
            self.fired = true;
            return Some(p);
        }
        None
    }
    pub(crate) fn pending(&self) -> bool {
        self.start.is_some()
    }
}

impl CanvasState {
    /// The document raster on screen is not the current view yet, or nothing was drawn so far.
    pub fn is_pending(&self) -> bool {
        self.pending || self.doc_key.is_none()
    }

    /// Drop cached rasters so the next frame redraws everything.
    pub fn invalidate(&mut self) {
        self.doc_key = None;
        self.ov_key = None;
        self.drag_layer = None;
        self.scene = None;
    }
}

/// Side of an object marker in points.
const MARKER: f32 = 7.0;

fn to_pos(p: Point, origin: Pos2) -> Pos2 {
    pos2(origin.x + p.x as f32, origin.y + p.y as f32)
}

/// The scene of `doc` minus `hide`.
fn build_scene(doc: &Document, opts: &SceneOptions, hide: &[ObjectId]) -> Scene {
    if hide.is_empty() {
        rustfig_render::build_scene(doc, opts)
    } else {
        rustfig_render::build_scene(&shown_doc(doc, hide), opts)
    }
}

/// `doc` minus the objects `hide` names (the dragged ones), as the canvas
/// draws it; its objects stay shared with `doc`.
fn shown_doc(doc: &Document, hide: &[ObjectId]) -> Document {
    if hide.is_empty() {
        return doc.clone();
    }
    let hide: rustfig_model::IdHashSet = hide.iter().copied().collect();
    Document {
        settings: doc.settings.clone(),
        comments: Vec::new(),
        export_on_save: doc.export_on_save.clone(),
        latex_preamble: String::new(),
        bounding_box: None,
        colors: doc.colors.clone(),
        guides: Vec::new(),
        unknown_nodes: Vec::new(),
        packed_pictures: doc.packed_pictures.clone(),
        packed_fonts: doc.packed_fonts.clone(),
        objects: doc.objects.iter().filter(|o| !hide.contains(&o.id)).cloned().collect(),
        next_id: 0,
        open: doc.open.clone(),
    }
}

/// Free `v` on another thread (native): the old scene of a very large
/// drawing takes a quarter of an edit's frame to free (gap 36).
fn drop_later<T: Send + 'static>(v: T) {
    #[cfg(not(target_arch = "wasm32"))]
    {
        // Without a thread it is freed here, as before.
        let _ = std::thread::Builder::new()
            .name("rustfig-free".into())
            .spawn(move || drop(v));
    }
    #[cfg(target_arch = "wasm32")]
    drop(v);
}

/// A render that took this long or more goes to a background thread next
/// time (native), so pans and zooms never wait for it.
const SYNC_RENDER_MS: f64 = 20.0;

/// Show `img`, the raster of `doc` for `key`.
fn set_doc_texture(app: &mut App, ctx: &egui::Context, img: egui::ColorImage, key: DocKey, doc: Document) {
    match &mut app.canvas.doc_tex {
        Some(tex) => tex.set(img, TextureOptions::NEAREST),
        None => app.canvas.doc_tex = Some(ctx.load_texture("doc", img, TextureOptions::NEAREST)),
    }
    app.canvas.doc_key = Some(key);
    app.canvas.drawn = Some(doc);
}

/// Most changed objects redrawn as a region; more redraw the whole canvas.
const MAX_PATCH_OBJECTS: usize = 5_000;

/// The pixel region (x0, y0, x1, y1; empty when nothing visible changed) of
/// a `w` x `h` raster drawn with `t` that differs between the drawings `old`
/// and `new`, or `None` when the whole raster must be drawn again: the
/// drawing's settings or colors changed, the order of the unchanged objects
/// moved, nothing changed that objects show (the TeX texts or the hidden
/// depths), or the changes cover much of the canvas. Objects compare by
/// pointer: an edit or an undo replaces the objects it changes and shares
/// the others.
fn changed_region(
    old: &Document,
    new: &Document,
    opts: &SceneOptions,
    t: Affine,
    w: usize,
    h: usize,
) -> Option<(usize, usize, usize, usize)> {
    use std::sync::Arc;
    if old.settings != new.settings || old.colors != new.colors {
        return None;
    }
    let mut before: rustfig_model::IdHashMap<&Arc<rustfig_model::Object>> =
        old.objects.iter().map(|o| (o.id, o)).collect();
    let (mut gone, mut came) = (Vec::new(), Vec::new());
    let mut kept_new = Vec::new();
    for o in &new.objects {
        match before.remove(&o.id) {
            Some(b) if Arc::ptr_eq(b, o) => kept_new.push(o.id),
            Some(b) => {
                gone.push(Arc::clone(b));
                came.push(Arc::clone(o));
            }
            None => came.push(Arc::clone(o)),
        }
        if gone.len() + came.len() > MAX_PATCH_OBJECTS {
            return None;
        }
    }
    gone.extend(before.into_values().cloned());
    if (gone.is_empty() && came.is_empty()) || gone.len() + came.len() > MAX_PATCH_OBJECTS {
        return None;
    }
    // Objects of equal depth draw in file order: unchanged ones must keep it.
    let kept: rustfig_model::IdHashSet = kept_new.iter().copied().collect();
    if !old
        .objects
        .iter()
        .map(|o| o.id)
        .filter(|i| kept.contains(i))
        .eq(kept_new.iter().copied())
    {
        return None;
    }
    let bbox = |doc: &Document, objects: Vec<Arc<rustfig_model::Object>>| {
        let d = Document {
            settings: doc.settings.clone(),
            comments: Vec::new(),
            export_on_save: doc.export_on_save.clone(),
            latex_preamble: String::new(),
            bounding_box: None,
            colors: doc.colors.clone(),
            guides: Vec::new(),
            unknown_nodes: Vec::new(),
            packed_pictures: doc.packed_pictures.clone(),
            packed_fonts: doc.packed_fonts.clone(),
            objects,
            next_id: 0,
            open: Vec::new(),
        };
        rustfig_render::build_scene(&d, opts).bbox()
    };
    let fig = bbox(old, gone).union(&bbox(new, came));
    if fig.is_empty() {
        return Some((0, 0, 0, 0));
    }
    let corners = [
        t.apply(Point::new(fig.min.x, fig.min.y)),
        t.apply(Point::new(fig.max.x, fig.min.y)),
        t.apply(Point::new(fig.min.x, fig.max.y)),
        t.apply(Point::new(fig.max.x, fig.max.y)),
    ];
    // A pixel more for antialiasing and the thinnest lines (1 px on screen).
    let x0 = corners.iter().map(|p| p.x).fold(f64::INFINITY, f64::min) - 2.0;
    let x1 = corners.iter().map(|p| p.x).fold(f64::NEG_INFINITY, f64::max) + 2.0;
    let y0 = corners.iter().map(|p| p.y).fold(f64::INFINITY, f64::min) - 2.0;
    let y1 = corners.iter().map(|p| p.y).fold(f64::NEG_INFINITY, f64::max) + 2.0;
    if ![x0, x1, y0, y1].iter().all(|v| v.is_finite()) {
        return None;
    }
    let clip = |v: f64, n: usize| v.floor().clamp(0.0, n as f64) as usize;
    let (x0, x1, y0, y1) = (clip(x0, w), clip(x1.ceil(), w), clip(y0, h), clip(y1.ceil(), h));
    if x1 <= x0 || y1 <= y0 {
        return Some((0, 0, 0, 0));
    }
    // A large change costs about as much as drawing everything.
    if (x1 - x0) * (y1 - y0) * 2 > w * h {
        return None;
    }
    Some((x0, y0, x1, y1))
}

/// Rows and columns drawn around a patched region and thrown away: the
/// rasterizer clips at a pixmap's edge, which changes the antialiasing next
/// to it (as [`rustfig_render::rasterize_banded`]'s bands).
const PATCH_PAD: usize = 8;

/// The pixels (x0, y0)-(x1, y1) of `scene` drawn with `t` on a `w` x `h`
/// raster, as the whole raster has them.
fn rasterize_region(
    scene: &Scene,
    t: Affine,
    (x0, y0, x1, y1): (usize, usize, usize, usize),
    w: usize,
    h: usize,
) -> egui::ColorImage {
    let (ax, ay) = (x0.saturating_sub(PATCH_PAD), y0.saturating_sub(PATCH_PAD));
    let (bx, by) = ((x1 + PATCH_PAD).min(w), (y1 + PATCH_PAD).min(h));
    let big = rasterize_scene(
        scene,
        t.then(&Affine::translate(-(ax as f64), -(ay as f64))),
        bx - ax,
        by - ay,
    );
    let [bw, _] = big.size;
    let (rw, rh) = (x1 - x0, y1 - y0);
    let mut px = Vec::with_capacity(rw * rh);
    for y in (y0 - ay)..(y0 - ay + rh) {
        let start = y * bw + (x0 - ax);
        px.extend_from_slice(big.pixels.get(start..start + rw).unwrap_or_default());
    }
    if px.len() != rw * rh {
        px.resize(rw * rh, Color32::TRANSPARENT);
    }
    egui::ColorImage::new([rw, rh], px)
}

/// The drag layer's margin on each side (pixels) for a canvas side of `n`:
/// a quarter of it, less where `n + 2 * margin` would pass `max_side`.
fn layer_margin(n: usize, max_side: usize) -> usize {
    (max_side.saturating_sub(n) / 2).min(n / 4)
}

/// How far (points) the drag layer, drawn with the objects shifted by `anchor`
/// (Fig units), slides so that they show shifted by `shift`: the view's scale,
/// not its zoom factor (a Fig unit is `zoom / 15` points at 80 dpi).
fn drag_offset(view: &rustfig_engine::View, shift: Point, anchor: Point) -> (f32, f32) {
    let s = view.px_per_fig();
    (((shift.x - anchor.x) * s) as f32, ((shift.y - anchor.y) * s) as f32)
}

fn rasterize_scene(scene: &Scene, t: Affine, w: usize, h: usize) -> egui::ColorImage {
    let (w, h) = (w.clamp(1, 16_384) as u32, h.clamp(1, 16_384) as u32);
    let opts = RasterOptions {
        transform: t,
        min_line_px: 1.0,
        adjust_px: 0.0,
        pattern: rustfig_render::pattern::PatternFrame::screen(),
    };
    let Some(pm) = rustfig_render::rasterize_banded(scene, w, h, &opts) else {
        return egui::ColorImage::new([1, 1], vec![Color32::TRANSPARENT]);
    };
    egui::ColorImage::from_rgba_premultiplied([w as usize, h as usize], pm.data())
}

/// The grid step (Fig units) and its spacing on screen (points). As xfig's
/// `setup_grid` (w_grid.c), a grid too fine for the zoom shows the next
/// coarser one; the caller hides it when even the coarsest is under 5 px.
/// The steps are divided by the user scale, in tenths of an inch when an
/// inch drawing has one or decimal rulers.
fn grid_spacing(
    g: rustfig_engine::SnapMode,
    units: rustfig_model::Units,
    scale: &rustfig_engine::UnitScale,
    px_per_fig: f64,
) -> (f64, f64) {
    let all = rustfig_engine::SnapMode::ALL;
    let from = all.iter().position(|&s| s == g).unwrap_or(0);
    let mut best = (0.0, 0.0);
    for s in all.iter().skip(from) {
        let step = s.scaled_step(units, scale);
        if !(step > 0.0 && step.is_finite()) {
            continue;
        }
        best = (step, step * px_per_fig);
        if best.1 >= 5.0 {
            break;
        }
    }
    best
}

/// Top-left corners of the pages that touch the visible region, in every
/// direction from the origin (multiple-page mode); none above 2,000 pages.
pub(crate) fn page_tiles(page: (f64, f64), vis: rustfig_geom::Rect) -> Vec<(f64, f64)> {
    let (w, h) = page;
    let mut out = Vec::new();
    if !(w.is_finite() && h.is_finite() && w > 0.0 && h > 0.0) {
        return out;
    }
    let (i0, i1) = ((vis.min.x / w).floor(), (vis.max.x / w).ceil());
    let (j0, j1) = ((vis.min.y / h).floor(), (vis.max.y / h).ceil());
    if !(i0.is_finite() && i1.is_finite() && j0.is_finite() && j1.is_finite()) || (i1 - i0) * (j1 - j0) > 2000.0 {
        return out;
    }
    let mut j = j0;
    while j < j1 {
        let mut i = i0;
        while i < i1 {
            out.push((i * w, j * h));
            i += 1.0;
        }
        j += 1.0;
    }
    out
}

/// The raster's pixels per point: the screen's, but no more than fits the
/// biggest texture (`max_side` pixels) for a canvas `longest_side` points long.
pub fn raster_scale(ppp: f32, longest_side: f32, max_side: usize) -> f32 {
    let limit = max_side as f32 / longest_side.max(1.0);
    if ppp.is_finite() && ppp > 0.0 && limit.is_finite() {
        // A little under, so rounding up never passes the limit.
        ppp.min(limit * 0.999)
    } else {
        1.0
    }
}

/// Most objects named in the canvas description.
const MAX_DESCRIBED: usize = 8;
/// Longest text quoted in the description, in characters.
const MAX_QUOTED: usize = 24;

/// What a screen reader says for the canvas (G3): the object count and the
/// first few objects by kind, e.g. `Canvas: 3 objects: polyline, box, text 'Hello'`.
pub fn describe_drawing(doc: &Document) -> String {
    use rustfig_model::{EllipseKind, ObjectKind, PolyKind};
    let n = doc.objects.len();
    if n == 0 {
        return "Canvas: empty drawing".to_string();
    }
    let names: Vec<String> = doc
        .objects
        .iter()
        .take(MAX_DESCRIBED)
        .map(|o| match &o.kind {
            ObjectKind::Ellipse(e) => match e.kind {
                EllipseKind::CircleRadius | EllipseKind::CircleDiameter => "circle".to_string(),
                _ => "ellipse".to_string(),
            },
            ObjectKind::Polyline(p) => match p.kind {
                PolyKind::Polyline => "polyline",
                PolyKind::Box => "box",
                PolyKind::Polygon => "polygon",
                PolyKind::ArcBox => "arc-box",
                PolyKind::Picture => "picture",
            }
            .to_string(),
            ObjectKind::Spline(_) => "spline".to_string(),
            ObjectKind::Arc(_) => "arc".to_string(),
            ObjectKind::Compound(c) => format!("compound of {}", c.objects.len()),
            ObjectKind::Path(p) => format!("path of {} pieces", p.subpaths.len()),
            ObjectKind::Bezier(b) => format!(
                "{} Bézier curve of {} points",
                if b.closed { "closed" } else { "open" },
                b.nodes.len()
            ),
            ObjectKind::Text(t) => {
                let line = t.text.lines().next().unwrap_or("");
                let quoted: String = line.chars().take(MAX_QUOTED).collect();
                let dots = if line.chars().count() > MAX_QUOTED { "..." } else { "" };
                format!("text '{quoted}{dots}'")
            }
        })
        .collect();
    let more = if n > MAX_DESCRIBED {
        format!(", and {} more", n - MAX_DESCRIBED)
    } else {
        String::new()
    };
    let noun = if n == 1 { "object" } else { "objects" };
    format!("Canvas: {n} {noun}: {}{more}", names.join(", "))
}

pub fn show(app: &mut App, ui: &mut egui::Ui, tk: &Tokens) {
    let area = ui.available_rect_before_wrap();
    // xfig's rulers: top, right side, and the units box in the corner.
    let (rect, top, side, unit_box) = crate::rulers::layout(area);
    let resp = ui.allocate_rect(rect, Sense::click_and_drag());
    // G3: screen readers get a summary of the drawing (the picture itself is
    // a texture).
    let description = describe_drawing(app.engine.doc());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Other, true, description.clone()));
    let painter = ui.painter_at(rect);
    // Physical pixels per point for the raster, lowered when the canvas would
    // be larger than the graphics driver's biggest texture (a big window on
    // a 4K or 5K screen with a weak GPU: 2048 or 4096 pixels): the picture is
    // then a little soft, but there (P2).
    let ppp = raster_scale(
        ui.ctx().pixels_per_point(),
        rect.width().max(rect.height()),
        ui.ctx().input(|i| i.max_texture_side),
    );
    app.engine.view.size = (f64::from(rect.width()), f64::from(rect.height()));
    let view = app.engine.view;
    let origin = rect.min;
    let to_screen = |p: Point| to_pos(view.to_screen(p), origin);

    painter.rect_filled(rect, 0.0, tk.canvas_bg);

    // Paper and page border, as xfig's `redisplay_pageborder` (u_redraw.c):
    // the page's outline with the paper's name outside its lower-right
    // corner; in multiple-page mode every page's outline. Without the border
    // the canvas is all paper, as in xfig.
    let doc = app.engine.doc();
    let page = doc.page_size();
    let border = app.engine.show_page_border;
    if !border || doc.settings.multiple_pages {
        painter.rect_filled(rect, 0.0, tk.paper);
    } else {
        let paper = Rect::from_two_pos(to_screen(Point::ZERO), to_screen(Point::new(page.0, page.1)));
        painter.rect_filled(paper, 0.0, tk.paper);
    }
    if border {
        let stroke = Stroke::new(1.0_f32, tk.page_border);
        let pages = if doc.settings.multiple_pages {
            page_tiles(page, view.visible())
        } else {
            vec![(0.0, 0.0)]
        };
        for (x, y) in pages {
            let r = Rect::from_two_pos(
                to_screen(Point::new(x, y)),
                to_screen(Point::new(x + page.0, y + page.1)),
            );
            painter.rect_stroke(r, 0.0, stroke, egui::StrokeKind::Middle);
        }
        painter.text(
            to_screen(Point::new(page.0, page.1)) + vec2(3.0, 0.0),
            egui::Align2::LEFT_BOTTOM,
            doc.settings.paper.name(),
            egui::FontId::proportional(11.0),
            tk.page_border,
        );
    }

    // Grid.
    if let Some(g) = app.engine.indicator.grid {
        let (step, px) = grid_spacing(g, doc.settings.units, &app.engine.unit_scale, view.px_per_fig());
        if step > 0.0 && px >= 5.0 {
            let vis = view.visible();
            let stroke = Stroke::new(1.0_f32, tk.grid);
            if app.engine.indicator.grid_iso {
                // xfig's isometric grid (w_grid.c): vertical lines `step * cos 30`
                // apart and diagonals at plus and minus 30 degrees, a step apart.
                let xs = step * 0.75_f64.sqrt();
                let slope = 30.0_f64.to_radians().tan();
                let mut i = (vis.min.x / xs).floor();
                let mut n = 0;
                while i * xs <= vis.max.x && n < 4000 {
                    let sx = to_screen(Point::new(i * xs, 0.0)).x;
                    painter.line_segment([pos2(sx, rect.top()), pos2(sx, rect.bottom())], stroke);
                    i += 1.0;
                    n += 1;
                }
                let (x0, x1) = (vis.min.x, vis.max.x);
                for sign in [1.0, -1.0] {
                    let (lo, hi) = if sign > 0.0 {
                        (vis.min.y - x1 * slope, vis.max.y - x0 * slope)
                    } else {
                        (vis.min.y + x0 * slope, vis.max.y + x1 * slope)
                    };
                    let mut k = (lo / step).floor();
                    let mut n = 0;
                    while k * step <= hi && n < 4000 {
                        let y = k * step;
                        let a = to_screen(Point::new(x0, y + sign * x0 * slope));
                        let b = to_screen(Point::new(x1, y + sign * x1 * slope));
                        painter.line_segment([pos2(a.x, a.y), pos2(b.x, b.y)], stroke);
                        k += 1.0;
                        n += 1;
                    }
                }
            } else {
                let mut x = (vis.min.x / step).floor() * step;
                let mut n = 0;
                while x <= vis.max.x && n < 4000 {
                    let sx = to_screen(Point::new(x, 0.0)).x;
                    painter.line_segment([pos2(sx, rect.top()), pos2(sx, rect.bottom())], stroke);
                    x += step;
                    n += 1;
                }
                let mut y = (vis.min.y / step).floor() * step;
                while y <= vis.max.y && n < 8000 {
                    let sy = to_screen(Point::new(0.0, y)).y;
                    painter.line_segment([pos2(rect.left(), sy), pos2(rect.right(), sy)], stroke);
                    y += step;
                    n += 1;
                }
            }
        }
    }

    // Axis lines through the origin (xfig's "Draw axis lines", pink).
    if app.engine.show_axis_lines() {
        let stroke = Stroke::new(1.0_f32, Color32::from_rgb(255, 192, 203));
        let o = to_screen(Point::new(0.0, 0.0));
        if o.x >= rect.left() && o.x <= rect.right() {
            painter.line_segment([pos2(o.x, rect.top()), pos2(o.x, rect.bottom())], stroke);
        }
        if o.y >= rect.top() && o.y <= rect.bottom() {
            painter.line_segment([pos2(rect.left(), o.y), pos2(rect.right(), o.y)], stroke);
        }
    }

    // Document raster (physical pixels for crisp output).
    let overlay = app.engine.overlay();
    let (w, h) = (
        (rect.width() * ppp).round().max(1.0) as usize,
        (rect.height() * ppp).round().max(1.0) as usize,
    );
    let key = DocKey {
        revision: app.engine.revision(),
        zoom: view.zoom.to_bits(),
        ox: view.origin.x.to_bits(),
        oy: view.origin.y.to_bits(),
        w,
        h,
        hide: overlay.hide.clone(),
    };
    let t = view.transform().then(&Affine::scale(f64::from(ppp), f64::from(ppp)));
    app.engine.poll_latex();
    if app.engine.latex.pending() > 0 {
        ui.ctx().request_repaint_after(std::time::Duration::from_millis(150));
    }
    let scene_opts = SceneOptions {
        typeset: app.engine.latex.typesetter(),
        hidden_depths: app.engine.hidden_depths.clone(),
        gray_hidden: app.engine.gray_hidden_depths,
        screen: true,
        text_scale: None,
        // The canvas shows TeX's own output, never the approximation.
        approx_latex: false,
    };
    // The scene: rebuilt only when the drawing changes, not on pan or zoom.
    let scene = match &app.canvas.scene {
        Some((k, sc)) if k.same_drawing(&key) => std::sync::Arc::clone(sc),
        _ => {
            let sc = std::sync::Arc::new(build_scene(app.engine.doc(), &scene_opts, &overlay.hide));
            let old = app.canvas.scene.replace((key.clone(), std::sync::Arc::clone(&sc)));
            drop_later(old);
            sc
        }
    };
    // A background render that finished: show it (the newest view wins).
    #[cfg(not(target_arch = "wasm32"))]
    if let Some(job) = &app.canvas.job {
        match job.rx.try_recv() {
            Ok((img, ms)) => {
                let k = job.key.clone();
                let doc = job.doc.clone();
                app.canvas.job = None;
                app.canvas.render_ms = ms;
                if k.same_drawing(&key) {
                    set_doc_texture(app, ui.ctx(), img, k, doc);
                }
            }
            Err(std::sync::mpsc::TryRecvError::Disconnected) => app.canvas.job = None,
            Err(std::sync::mpsc::TryRecvError::Empty) => {}
        }
    }
    if app.canvas.doc_key.as_ref() != Some(&key) {
        #[cfg(not(target_arch = "wasm32"))]
        let busy = app.canvas.job.is_some();
        #[cfg(target_arch = "wasm32")]
        let busy = false;
        // An edit in the same view: redraw only where the drawing changed
        // (gap 36: undo on 190,000 objects redrew the whole canvas).
        let region = match (&app.canvas.doc_key, &app.canvas.drawn, &app.canvas.doc_tex) {
            // (Only into a texture of the canvas's size: a render that failed
            // left a 1×1 one, which a region does not fit.)
            (Some(k), Some(old), Some(tex)) if !busy && k.same_view(&key) && tex.size() == [w, h] => {
                let new = shown_doc(app.engine.doc(), &key.hide);
                changed_region(old, &new, &scene_opts, t, w, h).map(|r| (r, new))
            }
            _ => None,
        };
        let patched = region.is_some();
        if let Some((region, new)) = region {
            if region.2 > region.0 && region.3 > region.1 {
                let img = rasterize_region(&scene, t, region, w, h);
                if let Some(tex) = &mut app.canvas.doc_tex {
                    tex.set_partial([region.0, region.1], img, TextureOptions::NEAREST);
                }
            }
            app.canvas.doc_key = Some(key.clone());
            drop_later(app.canvas.drawn.replace(new));
        }
        // Slow drawings render in the background (native); while a render
        // runs, the next starts when it is done.
        let background =
            cfg!(not(target_arch = "wasm32")) && app.canvas.render_ms >= SYNC_RENDER_MS && app.canvas.doc_tex.is_some();
        if patched {
            // Patched above.
        } else if background {
            #[cfg(not(target_arch = "wasm32"))]
            if !busy {
                let (tx, rx) = std::sync::mpsc::channel();
                let (sc, ctx, k) = (std::sync::Arc::clone(&scene), ui.ctx().clone(), key.clone());
                let doc = shown_doc(app.engine.doc(), &key.hide);
                let spawned = std::thread::Builder::new()
                    .name("rustfig-render".into())
                    .spawn(move || {
                        let start = std::time::Instant::now();
                        let img = rasterize_scene(&sc, t, w, h);
                        let ms = start.elapsed().as_secs_f64() * 1000.0;
                        // The canvas may be gone (app closing): nothing to do.
                        let _ = tx.send((img, ms));
                        ctx.request_repaint();
                    });
                match spawned {
                    Ok(_) => app.canvas.job = Some(Job { key: k, doc, rx }),
                    Err(_) => {
                        let img = rasterize_scene(&scene, t, w, h);
                        set_doc_texture(app, ui.ctx(), img, key.clone(), shown_doc(app.engine.doc(), &key.hide));
                    }
                }
            }
            #[cfg(target_arch = "wasm32")]
            let _ = busy;
        } else if !busy {
            let start = web_time_now();
            let img = rasterize_scene(&scene, t, w, h);
            app.canvas.render_ms = web_time_now() - start;
            set_doc_texture(app, ui.ctx(), img, key.clone(), shown_doc(app.engine.doc(), &key.hide));
        }
    }
    #[cfg(not(target_arch = "wasm32"))]
    let render_running = app.canvas.job.is_some();
    #[cfg(target_arch = "wasm32")]
    let render_running = false;
    app.canvas.pending = render_running || app.canvas.doc_key.as_ref() != Some(&key);
    // xfig's object markers, painted under the drawing (the paper is drawn
    // already, the drawing's raster is transparent where it has no ink): on a
    // line with many points they would otherwise hide the line. Hollow squares on
    // what the mode can act on
    // (xfig's 5 pixels at 80 dpi; 7 points here, readable on today's
    // screens); a tagged (selected) object's are filled (`toggle_*highlight`).
    for m in &overlay.markers {
        let p = to_screen(*m);
        if !rect.expand(MARKER).contains(p) {
            continue;
        }
        let r = Rect::from_center_size(p, vec2(MARKER, MARKER));
        painter.rect_stroke(r, 0.0, Stroke::new(1.0_f32, tk.handle_stroke), egui::StrokeKind::Middle);
    }
    for m in &overlay.tagged {
        let p = to_screen(*m);
        if rect.expand(MARKER).contains(p) {
            painter.rect_filled(Rect::from_center_size(p, vec2(MARKER, MARKER)), 0.0, tk.handle_stroke);
        }
    }
    let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
    if let (Some(tex), Some(shown)) = (&app.canvas.doc_tex, &app.canvas.doc_key) {
        // The raster where its view puts it in the current one: exact when
        // the views agree, moved and scaled while a new raster is made.
        let old = shown.view(ppp);
        let tl = view.to_screen(old.to_fig(Point::ZERO));
        let br = view.to_screen(old.to_fig(Point::new(old.size.0, old.size.1)));
        let r = Rect::from_min_max(to_pos(tl, origin), to_pos(br, origin));
        painter.image(tex.id(), r, uv, tk.ink(255));
    }

    // Dragged objects (Move, Copy): one image, slid by the pointer.
    if overlay.shifted.0.is_empty() || overlay.shift.len() <= 0.0 {
        app.canvas.drag_layer = None;
        #[cfg(not(target_arch = "wasm32"))]
        {
            app.canvas.layer_job = None;
        }
    } else {
        let rem = |anchor: Point| drag_offset(&view, overlay.shift, anchor);
        // A layer rendered on a background thread: take it when it is done.
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(job) = &app.canvas.layer_job {
            match job.rx.try_recv() {
                Ok((img, ms)) => {
                    let (key, shifted, anchor, margin) = (job.key.clone(), job.shifted.clone(), job.anchor, job.margin);
                    app.canvas.layer_job = None;
                    app.canvas.layer_ms = ms;
                    set_drag_layer(app, ui.ctx(), img, key, shifted, anchor, margin);
                }
                Err(std::sync::mpsc::TryRecvError::Disconnected) => app.canvas.layer_job = None,
                Err(std::sync::mpsc::TryRecvError::Empty) => {}
            }
        }
        let valid = app.canvas.drag_layer.as_ref().is_some_and(|l| {
            let (dx, dy) = rem(l.anchor);
            l.key == key
                && l.shifted == overlay.shifted
                && dx.abs() * ppp <= l.margin.0 as f32
                && dy.abs() * ppp <= l.margin.1 as f32
        });
        #[cfg(not(target_arch = "wasm32"))]
        let job_running = app.canvas.layer_job.is_some();
        #[cfg(target_arch = "wasm32")]
        let job_running = false;
        if !valid && !job_running {
            // A quarter of the canvas on each side stays drawn for the drag
            // to slide into; very large canvases get less: the layer must stay
            // within the GPU's largest texture (egui aborts on a larger one).
            let max_side = ui.ctx().input(|i| i.max_texture_side);
            let room = |n: usize| layer_margin(n, max_side);
            let margin = (room(w), room(h));
            let doc = app.engine.doc();
            let d = Document {
                settings: doc.settings.clone(),
                comments: Vec::new(),
                export_on_save: doc.export_on_save.clone(),
                latex_preamble: String::new(),
                bounding_box: None,
                colors: doc.colors.clone(),
                guides: Vec::new(),
                unknown_nodes: Vec::new(),
                packed_pictures: doc.packed_pictures.clone(),
                packed_fonts: doc.packed_fonts.clone(),
                objects: overlay.shifted.0.clone(),
                next_id: 0,
                open: Vec::new(),
            };
            let anchor = overlay.shift;
            let typeset = scene_opts.typeset.clone();
            let lt = Affine::translate(anchor.x, anchor.y)
                .then(&t)
                .then(&Affine::translate(margin.0 as f64, margin.1 as f64));
            let render = move || {
                let sc = rustfig_render::build_scene(
                    &d,
                    &SceneOptions {
                        typeset,
                        screen: true,
                        ..SceneOptions::default()
                    },
                );
                rasterize_scene(&sc, lt, w + 2 * margin.0, h + 2 * margin.1)
            };
            // Slow layers (many objects) render in the background (native).
            #[cfg(not(target_arch = "wasm32"))]
            let background = app.canvas.layer_ms >= SYNC_RENDER_MS;
            #[cfg(target_arch = "wasm32")]
            let background = false;
            #[cfg(not(target_arch = "wasm32"))]
            if background {
                let (tx, rx) = std::sync::mpsc::channel();
                let ctx = ui.ctx().clone();
                let spawn = std::thread::Builder::new().name("rustfig-drag".into()).spawn(move || {
                    let start = std::time::Instant::now();
                    let img = render();
                    // The canvas may be gone (drag ended): nothing to do.
                    let _ = tx.send((img, start.elapsed().as_secs_f64() * 1000.0));
                    ctx.request_repaint();
                });
                match spawn {
                    Ok(_) => {
                        app.canvas.layer_job = Some(LayerJob {
                            key: key.clone(),
                            shifted: overlay.shifted.clone(),
                            anchor,
                            margin,
                            rx,
                        });
                    }
                    // No thread: the closure went with the failed spawn; draw
                    // nothing this frame and render synchronously next time.
                    Err(_) => app.canvas.layer_ms = 0.0,
                }
            } else {
                let start = web_time_now();
                let img = render();
                app.canvas.layer_ms = web_time_now() - start;
                set_drag_layer(app, ui.ctx(), img, key.clone(), overlay.shifted.clone(), anchor, margin);
            }
            #[cfg(target_arch = "wasm32")]
            {
                let _ = background;
                let img = render();
                set_drag_layer(app, ui.ctx(), img, key.clone(), overlay.shifted.clone(), anchor, margin);
            }
        }
        if let Some(l) = &app.canvas.drag_layer {
            if l.key == key && l.shifted == overlay.shifted {
                let (dx, dy) = rem(l.anchor);
                let (mx, my) = (l.margin.0 as f32 / ppp, l.margin.1 as f32 / ppp);
                let r = Rect::from_min_size(
                    rect.min + vec2(dx - mx, dy - my),
                    vec2(rect.width() + 2.0 * mx, rect.height() + 2.0 * my),
                );
                painter.image(l.tex.id(), r, uv, tk.ink(230));
            }
        }
    }

    // Overlay raster (previews, text being typed).
    let has_overlay = !overlay.preview.is_empty() || overlay.text.is_some();
    let mut ov_cmp = overlay.clone();
    ov_cmp.shift = Point::ZERO;
    if has_overlay {
        let ok = app.canvas.ov_key.as_ref() == Some(&(ov_cmp.clone(), key.clone()));
        if !ok {
            let doc = app.engine.doc();
            let mut d = Document {
                settings: doc.settings.clone(),
                comments: Vec::new(),
                export_on_save: doc.export_on_save.clone(),
                latex_preamble: String::new(),
                bounding_box: None,
                colors: doc.colors.clone(),
                guides: Vec::new(),
                unknown_nodes: Vec::new(),
                packed_pictures: doc.packed_pictures.clone(),
                packed_fonts: doc.packed_fonts.clone(),
                objects: overlay.preview.iter().cloned().map(std::sync::Arc::new).collect(),
                next_id: 0,
                open: Vec::new(),
            };
            // Objects being placed or moved look as on the canvas (TeX's
            // picture where it has one); the text being typed shows its source.
            let mut scene = rustfig_render::build_scene(
                &d,
                &SceneOptions {
                    typeset: scene_opts.typeset.clone(),
                    screen: true,
                    ..SceneOptions::default()
                },
            );
            if let Some(t) = &overlay.text {
                d.objects = vec![std::sync::Arc::new(t.object.clone())];
                let typed = rustfig_render::build_scene(&d, &SceneOptions::default());
                scene.prims.extend(typed.prims);
            }
            let img = rasterize_scene(&scene, t, w, h);
            match &mut app.canvas.ov_tex {
                Some(tex) => tex.set(img, TextureOptions::NEAREST),
                None => app.canvas.ov_tex = Some(ui.ctx().load_texture("overlay", img, TextureOptions::NEAREST)),
            }
            app.canvas.ov_key = Some((ov_cmp, key));
        }
        if let Some(tex) = &app.canvas.ov_tex {
            painter.image(tex.id(), rect, uv, tk.ink(230));
        }
    }

    // Find mode: the match set outlined.
    if app.engine.tool() == rustfig_engine::ToolKind::Find {
        let stroke = Stroke::new(2.0_f32, tk.selection);
        for id in app.engine.find_matches().iter().take(2000) {
            let Some(b) = app.engine.object_fig_bounds(rustfig_model::ObjectId(*id)) else {
                continue;
            };
            let r = Rect::from_two_pos(to_screen(b.min), to_screen(b.max)).expand(3.0);
            if r.intersects(rect) {
                painter.rect_stroke(r, 0.0, stroke, egui::StrokeKind::Middle);
            }
        }
    }
    draw_bounding_box(app, &painter, rect, tk, &to_screen);
    if app.engine.show_guides {
        draw_kept_guides(&app.engine.doc().guides, &painter, view.visible(), tk, &to_screen);
    }
    // Guides, selection, handles.
    let guide = Stroke::new(1.0_f32, tk.guide);
    for g in &overlay.guides {
        let pts: Vec<Pos2> = g.iter().map(|p| to_screen(*p)).collect();
        painter.extend(Shape::dashed_line(&pts, guide, 4.0, 3.0));
    }
    // Show vertex numbers (xfig's `shownums`): the point's number beside it.
    if app.engine.show_vertex_numbers() {
        let vis = view.visible();
        for (p, n) in app.engine.vertex_numbers() {
            if p.x >= vis.min.x && p.x <= vis.max.x && p.y >= vis.min.y && p.y <= vis.max.y {
                painter.text(
                    to_screen(p) + egui::vec2(3.0, -3.0),
                    egui::Align2::LEFT_BOTTOM,
                    n.to_string(),
                    egui::FontId::monospace(10.0),
                    Color32::from_rgb(255, 0, 0), // xfig draws them in red
                );
            }
        }
    }
    // The crosshair resource: full-window red lines through the pointer.
    if let Some(c) = overlay.crosshair {
        let (p, clip) = (to_screen(c), painter.clip_rect());
        let stroke = egui::Stroke::new(1.0_f32, Color32::from_rgb(255, 0, 0));
        painter.line_segment([egui::pos2(clip.min.x, p.y), egui::pos2(clip.max.x, p.y)], stroke);
        painter.line_segment([egui::pos2(p.x, clip.min.y), egui::pos2(p.x, clip.max.y)], stroke);
    }
    // Show Lengths: the sides' lengths in red (xfig draws them in RED).
    for (p, s) in &overlay.lengths {
        painter.text(
            to_screen(*p),
            egui::Align2::LEFT_BOTTOM,
            s,
            egui::FontId::monospace(10.0),
            Color32::from_rgb(255, 0, 0),
        );
    }
    for h in &overlay.handles {
        let p = to_screen(*h);
        let r = Rect::from_center_size(p, vec2(6.0, 6.0));
        painter.rect_filled(r, 0.0, tk.handle_fill);
        painter.rect_stroke(r, 0.0, Stroke::new(1.0_f32, tk.handle_stroke), egui::StrokeKind::Middle);
    }
    // An object picked for an operation still to finish (Trim's fillet).
    for (h, color) in overlay.picked.iter().map(|h| (h, tk.picked)) {
        let outline: Vec<Pos2> = h.outline.iter().map(|p| to_screen(*p)).collect();
        painter.extend(Shape::dashed_line(&outline, Stroke::new(1.5_f32, color), 5.0, 3.0));
        for m in &h.markers {
            let r = Rect::from_center_size(to_screen(*m), vec2(MARKER, MARKER));
            painter.rect_filled(r, 0.0, color);
        }
    }
    // Join/Split: a magenta square around the first end point (xfig's
    // `draw_join_marker`, 20 pixels).
    if let Some(p) = overlay.join_marker {
        let r = Rect::from_center_size(to_screen(p), vec2(20.0, 20.0));
        painter.rect_stroke(
            r,
            0.0,
            Stroke::new(1.0_f32, Color32::from_rgb(255, 0, 255)),
            egui::StrokeKind::Middle,
        );
    }
    if let Some(ot) = &overlay.text {
        draw_caret(&painter, ot, &to_screen, tk);
    }

    handle_input(app, ui, &resp, rect);
    crate::splash::show(&mut app.splash, ui.ctx(), rect);
    crate::rulers::show(app, ui, tk, rect, top, side, unit_box);
    for r in [top, side, unit_box] {
        app.context_help.zones.push((r, crate::context_help::RULER_TOPIC));
    }
}

/// The figure's bounding box (plan F11): what exports cut off outside it
/// is veiled (grayed out), a box of the figure's own is framed in dashes,
/// and Bounding box mode shows the frame with its eight handles. A
/// multi-page figure with the standard box exports all its pages: no veil.
fn draw_bounding_box(app: &App, painter: &egui::Painter, rect: Rect, tk: &Tokens, to_screen: &dyn Fn(Point) -> Pos2) {
    let doc = app.engine.doc();
    let editing = app.engine.tool() == rustfig_engine::ToolKind::BoundingBox;
    if doc.export_bounds().is_none() && !editing {
        return;
    }
    let b = app.engine.shown_bounding_box();
    let r = b.rect();
    let inner = Rect::from_two_pos(to_screen(r.min), to_screen(r.max));
    // Four bands around the box, inside the canvas.
    let bands = [
        Rect::from_min_max(rect.min, egui::pos2(rect.max.x, inner.min.y.max(rect.min.y))),
        Rect::from_min_max(egui::pos2(rect.min.x, inner.max.y.min(rect.max.y)), rect.max),
        Rect::from_min_max(
            egui::pos2(rect.min.x, inner.min.y.max(rect.min.y)),
            egui::pos2(inner.min.x.max(rect.min.x), inner.max.y.min(rect.max.y)),
        ),
        Rect::from_min_max(
            egui::pos2(inner.max.x.min(rect.max.x), inner.min.y.max(rect.min.y)),
            egui::pos2(rect.max.x, inner.max.y.min(rect.max.y)),
        ),
    ];
    for band in bands {
        if band.is_positive() {
            painter.rect_filled(band, 0.0, tk.outside_box);
        }
    }
    if doc.bounding_box.is_none() && !editing {
        return;
    }
    let frame = [
        inner.left_top(),
        inner.right_top(),
        inner.right_bottom(),
        inner.left_bottom(),
        inner.left_top(),
    ];
    painter.extend(Shape::dashed_line(
        &frame,
        Stroke::new(1.5_f32, tk.bounding_box),
        6.0,
        4.0,
    ));
    if editing {
        for p in [
            inner.left_top(),
            inner.center_top(),
            inner.right_top(),
            inner.right_center(),
            inner.right_bottom(),
            inner.center_bottom(),
            inner.left_bottom(),
            inner.left_center(),
        ] {
            let h = Rect::from_center_size(p, vec2(8.0, 8.0));
            painter.rect_filled(h, 0.0, tk.handle_fill);
            painter.rect_stroke(h, 0.0, Stroke::new(1.0_f32, tk.bounding_box), egui::StrokeKind::Middle);
        }
    }
}

fn draw_caret(
    painter: &egui::Painter,
    ot: &rustfig_engine::tools::OverlayText,
    to_screen: &dyn Fn(Point) -> Pos2,
    tk: &Tokens,
) {
    let ObjectKind::Text(t) = &ot.object.kind else { return };
    let em = t.size * rustfig_geom::FIG_PER_POINT;
    let rot = Affine::rotate(t.angle);
    // A wrapped text's lines (its breaks are newlines in the same places).
    let shown = rustfig_engine::display_text(t);
    let lines: Vec<&str> = shown.split('\n').collect();
    // Top and bottom of the caret at character `idx` (screen points).
    let at = |idx: usize| -> (Pos2, Pos2) {
        let mut rest = idx;
        let mut li = 0;
        for (i, l) in lines.iter().enumerate() {
            li = i;
            let n = l.chars().count();
            if rest <= n || i + 1 == lines.len() {
                rest = rest.min(n);
                break;
            }
            rest -= n + 1;
        }
        let line = lines.get(li).copied().unwrap_or("");
        let prefix: String = line.chars().take(rest).collect();
        let pw = rustfig_engine::measure_in_font(t, &prefix).width;
        let lw = rustfig_engine::measure_in_font(t, line).width;
        let x0 = match t.justify {
            rustfig_model::Justify::Left => 0.0,
            rustfig_model::Justify::Center => -lw / 2.0,
            rustfig_model::Justify::Right => -lw,
        };
        let y = li as f64 * em * rustfig_text::LINE_SPACING;
        let a = t.origin + rot.apply_vec(Point::new(x0 + pw, y + em * 0.2));
        let b = t.origin + rot.apply_vec(Point::new(x0 + pw, y - em * 0.8));
        (to_screen(a), to_screen(b))
    };
    // E10: the selection, one quad per line it touches.
    if let Some((s0, s1)) = ot.selection {
        let mut start = 0;
        for l in &lines {
            let n = l.chars().count();
            let (a, b) = (s0.max(start), s1.min(start + n));
            if a < b {
                let (a0, a1) = at(a);
                let (b0, b1) = at(b);
                painter.add(egui::Shape::convex_polygon(
                    vec![a0, b0, b1, a1],
                    tk.caret.gamma_multiply(0.3),
                    Stroke::NONE,
                ));
            }
            start += n + 1;
        }
    }
    // The IME composition, underlined.
    let (ps, pl) = ot.preedit;
    if pl > 0 {
        let (a0, _) = at(ps);
        let (b0, _) = at(ps + pl);
        painter.line_segment([a0, b0], Stroke::new(1.5_f32, tk.caret));
    }
    let (a, b) = at(ot.cursor);
    painter.line_segment([a, b], Stroke::new(1.5_f32, tk.caret));
    // Tell the system where the caret is, for the IME's candidate window.
    let r = Rect::from_two_pos(a, b);
    painter.ctx().output_mut(|o| {
        o.ime = Some(egui::output::IMEOutput {
            rect: r.expand(40.0),
            cursor_rect: r,
        });
    });
}

fn web_time_now() -> f64 {
    #[cfg(not(target_arch = "wasm32"))]
    {
        use std::sync::OnceLock;
        static START: OnceLock<std::time::Instant> = OnceLock::new();
        START.get_or_init(std::time::Instant::now).elapsed().as_secs_f64() * 1000.0
    }
    #[cfg(target_arch = "wasm32")]
    {
        0.0
    }
}

/// The tool button for a press: the modifiers of `map` (Settings › Mouse and
/// trackpad) stand for the middle and the right button, for trackpads and
/// one- or two-button mice (`input::CtrlClick` turns them into those buttons
/// first, so this matters only for input that did not pass it).
pub fn tool_button(b: egui::PointerButton, m: egui::Modifiers, map: crate::input::ClickMap) -> Option<Button> {
    match map.button(b, &m).0 {
        egui::PointerButton::Primary => Some(Button::Left),
        egui::PointerButton::Secondary => Some(Button::Right),
        egui::PointerButton::Middle => Some(Button::Middle),
        _ => None,
    }
}

/// Whether the modifiers hold xfig's Ctrl key: the Control key itself on every
/// system (on macOS too), unless Settings makes Control + click a button.
pub fn ctrl_modifier(_os: crate::platform::Os, m: &egui::Modifiers) -> bool {
    m.ctrl
}

/// End the press the canvas is waiting on (if any) with its release at `pos`.
fn end_press(app: &mut App, pos: Point) {
    if let Some((_, button)) = app.canvas.pressing.take() {
        if let Err(e) = app.engine.tool_event(ToolEvent::Release { pos, button }) {
            app.error(e.message);
        }
    }
}

fn handle_input(app: &mut App, ui: &egui::Ui, resp: &egui::Response, rect: Rect) {
    const BUTTONS: [egui::PointerButton; 3] = [
        egui::PointerButton::Primary,
        egui::PointerButton::Middle,
        egui::PointerButton::Secondary,
    ];
    let (down, focused, latest) = ui.input(|i| {
        (
            BUTTONS.map(|b| i.pointer.button_down(b)),
            i.focused,
            i.pointer.latest_pos(),
        )
    });
    let (hover, pressed, released, any_down, double, triple, scroll, zoom, space) = ui.input(|i| {
        (
            i.pointer.hover_pos(),
            // Presses with the modifiers held at that moment.
            i.events
                .iter()
                .filter_map(|e| match e {
                    egui::Event::PointerButton {
                        button,
                        pressed: true,
                        modifiers,
                        ..
                    } => Some((*button, *modifiers)),
                    _ => None,
                })
                .collect::<Vec<_>>(),
            BUTTONS.map(|b| i.pointer.button_released(b)),
            i.pointer.any_down(),
            i.pointer.button_double_clicked(egui::PointerButton::Primary),
            i.pointer.button_triple_clicked(egui::PointerButton::Primary),
            i.smooth_scroll_delta,
            // Pinch only: Ctrl+wheel is counted in notches below.
            i.events
                .iter()
                .filter_map(|e| match e {
                    egui::Event::Zoom(f) => Some(*f),
                    _ => None,
                })
                .product::<f32>(),
            i.key_down(egui::Key::Space),
        )
    });
    let over = hover.is_some_and(|p| rect.contains(p)) && resp.hovered();
    let os = crate::platform::Os::current(ui.ctx());
    let view0 = app.engine.view;
    let to_fig = |p: Pos2| view0.to_fig(Point::new(f64::from(p.x - rect.min.x), f64::from(p.y - rect.min.y)));
    app.canvas.cursor = if over { hover.map(to_fig) } else { None };

    // Touch: a long press is the right button; two fingers pan (pinch zoom
    // comes through `zoom_delta`).
    let (touches, now, mt_pan) = ui.input(|i| {
        let t: Vec<(egui::TouchPhase, Pos2)> = i
            .events
            .iter()
            .filter_map(|e| match e {
                egui::Event::Touch { phase, pos, .. } => Some((*phase, *pos)),
                _ => None,
            })
            .collect();
        (t, i.time, i.multi_touch().map(|m| m.translation_delta))
    });
    for (phase, pos) in touches {
        match phase {
            egui::TouchPhase::Start if rect.contains(pos) => app.canvas.long_press.begin(pos, now),
            egui::TouchPhase::Move => app.canvas.long_press.moved(pos),
            egui::TouchPhase::End | egui::TouchPhase::Cancel if app.canvas.long_press.end() => {
                app.canvas.pressing = None;
            }
            egui::TouchPhase::End | egui::TouchPhase::Cancel => {}
            _ => {}
        }
    }
    if let Some(d) = mt_pan {
        app.canvas.long_press.cancel();
        if d != egui::Vec2::ZERO && hover.is_some_and(|p| rect.contains(p)) {
            app.engine.view.pan_pixels(f64::from(d.x), f64::from(d.y));
        }
    }
    if app.canvas.long_press.pending() {
        ui.ctx().request_repaint_after(std::time::Duration::from_millis(100));
    }
    let long_press = app.canvas.long_press.poll(now);

    // Ctrl+wheel in notches: a line is one, a trackpad's points count by
    // WHEEL_ZOOM_POINTS, a page by four.
    let notches: f32 = ui.input(|i| {
        i.events
            .iter()
            .filter_map(|e| match e {
                egui::Event::MouseWheel { unit, delta, modifiers } if modifiers.command => {
                    let d = delta.x + delta.y;
                    Some(match unit {
                        egui::MouseWheelUnit::Line => d,
                        egui::MouseWheelUnit::Point => d / WHEEL_ZOOM_POINTS,
                        egui::MouseWheelUnit::Page => d * 4.0,
                    })
                }
                _ => None,
            })
            .sum()
    });

    // Zoom (pinch, or Ctrl+wheel in xfig's steps) and pan (scroll, space
    // drag, and the middle button when it isn't a tool button).
    if !over || !notches.is_finite() || !app.canvas.wheel_zoom.is_finite() {
        // (A NaN delta would stick and swallow every later notch.)
        app.canvas.wheel_zoom = 0.0;
    }
    if over && notches.is_finite() {
        app.canvas.wheel_zoom += notches;
        if app.canvas.wheel_zoom.abs() >= 1.0 {
            // xfig's wheel_inc_zoom/wheel_dec_zoom (w_indpanel.c): one
            // √2 step per notch, the point under the pointer kept in place.
            let n = app.canvas.wheel_zoom.trunc();
            app.canvas.wheel_zoom -= n;
            if let Some(p) = hover {
                let anchor = Point::new(f64::from(p.x - rect.min.x), f64::from(p.y - rect.min.y));
                let mut z = app.engine.view.zoom;
                for _ in 0..(n.abs() as u32).min(64) {
                    z = rustfig_engine::View::zoom_step(z, n > 0.0);
                }
                app.engine.view.zoom_about(z, anchor);
            }
        } else if (zoom - 1.0).abs() > 1e-4 {
            if let Some(p) = hover {
                let anchor = Point::new(f64::from(p.x - rect.min.x), f64::from(p.y - rect.min.y));
                let z = app.engine.view.zoom * f64::from(zoom);
                app.engine.view.zoom_about(z, anchor);
            }
        } else if let (true, Some(p)) = (ui.input(|i| i.modifiers.alt) && scroll.y != 0.0, hover) {
            // xfig's Alt (Meta) + wheel pops up the drawing (up) or
            // editing (down) modes at the pointer (`Fig*canvas.translations`).
            app.mode_popup = Some((scroll.y > 0.0, p));
        } else if scroll != egui::Vec2::ZERO {
            app.engine.view.pan_pixels(f64::from(scroll.x), f64::from(scroll.y));
        }
    }
    let view1 = app.engine.view;
    let last_fig = |app: &App| -> Option<Point> {
        latest
            .map(|p| view1.to_fig(Point::new(f64::from(p.x - rect.min.x), f64::from(p.y - rect.min.y))))
            .or(app.canvas.last_sent)
    };
    if space && (resp.dragged() || app.canvas.panning) && (over || app.canvas.panning) {
        // A press in progress ends before the view pans (it never got its
        // release before: the tool stayed mid-press).
        if let Some(pos) = last_fig(app) {
            end_press(app, pos);
        }
        app.canvas.panning = true;
        let d = ui.input(|i| i.pointer.delta());
        app.engine.view.pan_pixels(f64::from(d.x), f64::from(d.y));
        if !any_down {
            app.canvas.panning = false;
        }
        return;
    }
    app.canvas.panning = false;

    let send = |app: &mut App, ev: ToolEvent| {
        let moving = matches!(ev, ToolEvent::Move { .. });
        if let Err(e) = app.engine.tool_event(ev) {
            app.error(e.message);
        }
        app.show_tool_status(moving);
    };
    if let Some(p) = hover {
        let fp = to_fig(p);
        if let Some(p) = long_press {
            // The touch's left press ends where it began (the engine has it),
            // then the right button is pressed and released there.
            let fp = to_fig(p);
            end_press(app, fp);
            send(
                app,
                ToolEvent::Press {
                    pos: fp,
                    button: Button::Right,
                    shift: false,
                },
            );
            send(
                app,
                ToolEvent::Release {
                    pos: fp,
                    button: Button::Right,
                },
            );
        }
        for (phys, m) in pressed.iter().filter(|_| over) {
            // xfig's Ctrl key (zoom box, shape factor), the Control key on every system.
            let ctrl = ctrl_modifier(os, m);
            let Some(button) = tool_button(*phys, *m, app.click_map.map()) else {
                continue;
            };
            let ctrl = ctrl || (button == Button::Left && std::mem::take(&mut app.canvas.zoom_box_next));
            // A second button while one is held: the first ends first, so the
            // tool never waits for a release that is not coming.
            end_press(app, fp);
            if button != Button::Right {
                app.canvas.pressing = Some((*phys, button));
            }
            let ev = if ctrl {
                ToolEvent::Ctrl {
                    pos: fp,
                    button,
                    shift: m.shift,
                }
            } else {
                ToolEvent::Press {
                    pos: fp,
                    button,
                    shift: m.shift,
                }
            };
            send(app, ev);
        }
        if (over || app.canvas.pressing.is_some()) && app.canvas.last_sent != Some(fp) {
            app.canvas.last_sent = Some(fp);
            send(app, ToolEvent::Move { pos: fp });
        }
        if let Some((phys, button)) = app.canvas.pressing {
            let i = BUTTONS.iter().position(|b| *b == phys).unwrap_or(0);
            if released.get(i).copied().unwrap_or(false) {
                app.canvas.pressing = None;
                send(app, ToolEvent::Release { pos: fp, button });
            }
        }
        if over && triple {
            send(app, ToolEvent::TripleClick { pos: fp });
        } else if over && double {
            send(app, ToolEvent::DoubleClick { pos: fp });
        }
    }
    // The release came while the pointer was off the canvas or the window,
    // or the window lost the focus: the press ends at the last place seen.
    if let Some((phys, _)) = app.canvas.pressing {
        let i = BUTTONS.iter().position(|b| *b == phys).unwrap_or(0);
        let up = released.get(i).copied().unwrap_or(false) || !down.get(i).copied().unwrap_or(false);
        if up || !focused {
            if let Some(pos) = last_fig(app) {
                end_press(app, pos);
            } else {
                app.canvas.pressing = None;
            }
        }
    }
    if app.engine.tool_busy() {
        ui.ctx().request_repaint();
    }
    if over {
        ui.ctx().set_cursor_icon(cursor_icon(app.engine.cursor_kind()));
    }
}

/// egui's cursor for xfig's per-mode cursors (`w_cursor.c`).
pub(crate) fn cursor_icon(kind: rustfig_engine::CursorKind) -> egui::CursorIcon {
    use rustfig_engine::CursorKind as K;
    match kind {
        K::Arrow => egui::CursorIcon::Default,
        K::Crosshair => egui::CursorIcon::Crosshair,
        K::Pick => egui::CursorIcon::PointingHand,
        K::PickObject => egui::CursorIcon::Cell,
        K::Delete => egui::CursorIcon::NotAllowed,
        K::Text => egui::CursorIcon::Text,
        K::Move => egui::CursorIcon::Move,
        K::Grabbing => egui::CursorIcon::Grabbing,
    }
}

/// The figure's kept guides (Guide mode, V16): thin lines across the
/// visible part of the canvas, endless; circles; at most a few thousand.
fn draw_kept_guides(
    guides: &[rustfig_model::Guide],
    painter: &egui::Painter,
    vis: rustfig_geom::Rect,
    tk: &crate::theme::Tokens,
    to_screen: &dyn Fn(Point) -> Pos2,
) {
    use rustfig_model::Guide;
    let stroke = Stroke::new(1.0_f32, tk.kept_guide);
    let (w, h) = (vis.max.x - vis.min.x, vis.max.y - vis.min.y);
    let reach = w.hypot(h);
    if !(reach.is_finite() && reach > 0.0) {
        return;
    }
    let c = Point::new((vis.min.x + vis.max.x) / 2.0, (vis.min.y + vis.max.y) / 2.0);
    for g in guides.iter().take(5000) {
        match *g {
            Guide::Line { x1, y1, x2, y2 } => {
                let (dx, dy) = (x2 - x1, y2 - y1);
                let len = dx.hypot(dy);
                if len <= 0.0 {
                    continue;
                }
                let (ux, uy) = (dx / len, dy / len);
                // The point of the line nearest the view's center.
                let t = (c.x - x1) * ux + (c.y - y1) * uy;
                let f = Point::new(x1 + ux * t, y1 + uy * t);
                if f.dist(c) > reach {
                    continue;
                }
                let a = Point::new(f.x - ux * reach, f.y - uy * reach);
                let b = Point::new(f.x + ux * reach, f.y + uy * reach);
                painter.line_segment([to_screen(a), to_screen(b)], stroke);
            }
            Guide::Horizontal { y } if y >= vis.min.y && y <= vis.max.y => {
                painter.line_segment(
                    [to_screen(Point::new(vis.min.x, y)), to_screen(Point::new(vis.max.x, y))],
                    stroke,
                );
            }
            Guide::Vertical { x } if x >= vis.min.x && x <= vis.max.x => {
                painter.line_segment(
                    [to_screen(Point::new(x, vis.min.y)), to_screen(Point::new(x, vis.max.y))],
                    stroke,
                );
            }
            Guide::Circle { cx, cy, r } => {
                let center = Point::new(cx, cy);
                let d = center.dist(c);
                // Not when it lies wholly outside the view or round it.
                if d > r + reach || r > d + reach {
                    continue;
                }
                let sc = to_screen(center);
                let rs = (to_screen(Point::new(cx + r, cy)) - sc).length();
                if rs.is_finite() && rs > 0.5 && rs < 1.0e6 {
                    painter.circle_stroke(sc, rs, stroke);
                }
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{describe_drawing, drag_offset, grid_spacing, layer_margin, LongPress};

    /// An edit redraws only the region it changed (gap 36), and the patched
    /// raster is the raster drawn whole; changes it cannot place redraw all.
    #[test]
    fn a_patched_raster_equals_the_whole_one() {
        use super::{changed_region, rasterize_region, rasterize_scene};
        use rustfig_engine::Engine;
        use rustfig_render::SceneOptions;
        use serde_json::json;
        let mut e = Engine::new();
        for i in 0..40 {
            let (x, y) = (300 + (i % 8) * 700, 300 + (i / 8) * 700);
            e.execute(
                "shape.circle",
                &json!({"cx": x, "cy": y, "r": 400, "area_fill": 20, "fill_color": i % 8}),
            )
            .unwrap();
        }
        let before = e.doc().clone();
        let id = e.doc().objects.get(17).unwrap().id.0;
        e.execute("transform.move", &json!({"ids": [id], "dx": 150, "dy": 90}))
            .unwrap();
        let after = e.doc().clone();
        let opts = SceneOptions {
            screen: true,
            ..Default::default()
        };
        let (w, h) = (640, 480);
        let t = rustfig_geom::Affine::scale(0.1, 0.1);
        let region = changed_region(&before, &after, &opts, t, w, h).expect("one object moved");
        assert!(region.2 > region.0 && (region.2 - region.0) < w / 2, "{region:?}");
        let scene = rustfig_render::build_scene(&after, &opts);
        let mut patched = rasterize_scene(&rustfig_render::build_scene(&before, &opts), t, w, h);
        let part = rasterize_region(&scene, t, region, w, h);
        for y in 0..part.size[1] {
            for x in 0..part.size[0] {
                patched.pixels[(region.1 + y) * w + region.0 + x] = part.pixels[y * part.size[0] + x];
            }
        }
        let whole = rasterize_scene(&scene, t, w, h);
        let worst = patched
            .pixels
            .iter()
            .zip(&whole.pixels)
            .map(|(a, b)| {
                a.to_array()
                    .iter()
                    .zip(b.to_array())
                    .map(|(p, q)| p.abs_diff(q))
                    .max()
                    .unwrap_or(0)
            })
            .max()
            .unwrap();
        assert!(worst <= 1, "patched raster differs by {worst}");
        // Nothing changed, or the colors: the whole raster.
        assert_eq!(changed_region(&after, &after, &opts, t, w, h), None);
        let mut recolored = after.clone();
        recolored
            .define_color("c32", rustfig_model::Rgb { r: 1, g: 2, b: 3 })
            .unwrap();
        assert_eq!(changed_region(&after, &recolored, &opts, t, w, h), None);
    }

    /// The drag layer (canvas plus a margin each side) never exceeds the GPU's
    /// largest texture: egui aborts on a larger one (2048 and 4096 are common).
    #[test]
    fn drag_layer_fits_the_texture_limit() {
        for max_side in [2048, 4096, 8192, 16384] {
            for n in [1, 100, 1000, 2000, 2048, 3000, 4000, 8000, 16000] {
                let m = layer_margin(n, max_side);
                assert!(
                    n > max_side || n + 2 * m <= max_side,
                    "n {n} limit {max_side}: margin {m}"
                );
                assert!(m <= n / 4);
            }
        }
    }
    use rustfig_geom::Point;

    /// The dragged objects slide with the pointer: a shift of d Fig units is
    /// d * zoom / 15 points on screen, as the view draws everything else
    /// (the layer moved by d * zoom, 15 times too far, before 2026-11-03).
    #[test]
    fn drag_layer_follows_the_pointer() {
        for zoom in [0.5, 1.0, 2.0, 4.0] {
            let view = rustfig_engine::View {
                zoom,
                ..rustfig_engine::View::default()
            };
            let (anchor, shift) = (Point::new(300.0, 150.0), Point::new(1200.0, 600.0));
            let (dx, dy) = drag_offset(&view, shift, anchor);
            let (a, b) = (
                view.to_screen(Point::new(0.0, 0.0)),
                view.to_screen(Point::new(shift.x - anchor.x, shift.y - anchor.y)),
            );
            assert!(
                (f64::from(dx) - (b.x - a.x)).abs() < 1e-3 && (f64::from(dy) - (b.y - a.y)).abs() < 1e-3,
                "zoom {zoom}: {dx}, {dy}"
            );
        }
    }

    #[test]
    fn canvas_description_names_the_objects_and_is_capped() {
        let mut e = rustfig_engine::Engine::new();
        assert_eq!(describe_drawing(e.doc()), "Canvas: empty drawing");
        e.execute(
            "shape.rectangle",
            &serde_json::json!({"x":0,"y":0,"width":100,"height":50}),
        )
        .unwrap();
        assert_eq!(describe_drawing(e.doc()), "Canvas: 1 object: box");
        e.execute("shape.text", &serde_json::json!({"x":0,"y":0,"text":"Hello"}))
            .unwrap();
        assert_eq!(describe_drawing(e.doc()), "Canvas: 2 objects: box, text 'Hello'");
        let long = "x".repeat(100);
        e.execute("shape.text", &serde_json::json!({"x":0,"y":0,"text":long}))
            .unwrap();
        for _ in 0..10 {
            e.execute(
                "shape.rectangle",
                &serde_json::json!({"x":0,"y":0,"width":10,"height":10}),
            )
            .unwrap();
        }
        let d = describe_drawing(e.doc());
        assert!(d.starts_with("Canvas: 13 objects: box, text 'Hello', text 'xxxxxxxxxxxxxxxxxxxxxxxx...'"));
        assert!(d.ends_with(", and 5 more"), "{d}");
    }

    #[test]
    fn long_press_fires_once_after_half_a_second() {
        let p = egui::pos2(10.0, 10.0);
        let mut l = LongPress::default();
        l.begin(p, 1.0);
        assert_eq!(l.poll(1.3), None);
        assert_eq!(l.poll(1.5), Some(p));
        assert_eq!(l.poll(2.0), None);
        assert!(l.end());
    }

    #[test]
    fn long_press_canceled_by_movement_or_early_lift() {
        let p = egui::pos2(10.0, 10.0);
        let mut l = LongPress::default();
        l.begin(p, 0.0);
        l.moved(egui::pos2(30.0, 10.0));
        assert_eq!(l.poll(1.0), None);
        l.begin(p, 0.0);
        l.moved(egui::pos2(12.0, 11.0));
        assert!(!l.end());
        assert_eq!(l.poll(1.0), None);
    }

    #[test]
    fn metric_pages_use_450_units_per_cm() {
        let mut doc = rustfig_model::Document::default();
        doc.settings.paper = rustfig_model::PaperSize::A4;
        doc.settings.orientation = rustfig_model::Orientation::Portrait;
        doc.settings.units = rustfig_model::Units::Inches;
        let (wi, _) = doc.page_size();
        doc.settings.units = rustfig_model::Units::Metric;
        let (wm, hm) = doc.page_size();
        assert!((wi / wm - 1200.0 / 1143.0).abs() < 1e-9);
        // A4 is 21 cm wide: 21 × 450 units (the paper table's whole points, 595, are 0.1 mm less).
        assert!((wm - 21.0 * 450.0).abs() < 5.0, "{wm}");
        doc.settings.orientation = rustfig_model::Orientation::Landscape;
        assert_eq!(doc.page_size(), (hm, wm));
    }

    #[test]
    fn multiple_pages_tile_the_view_in_every_direction() {
        use rustfig_geom::{Point, Rect};
        let t = super::page_tiles(
            (100.0, 50.0),
            Rect::new(Point::new(-150.0, -20.0), Point::new(120.0, 60.0)),
        );
        assert!(t.contains(&(-200.0, -50.0)) && t.contains(&(100.0, 50.0)) && t.contains(&(0.0, 0.0)));
        assert_eq!(t.len(), 4 * 3);
        assert!(super::page_tiles((0.0, 50.0), Rect::new(Point::ZERO, Point::new(1.0, 1.0))).is_empty());
        assert!(super::page_tiles((1.0, 1.0), Rect::new(Point::ZERO, Point::new(1e6, 1e6))).is_empty());
    }
    use rustfig_engine::SnapMode;
    use rustfig_model::Units;

    #[test]
    fn a_grid_too_fine_for_the_zoom_shows_a_coarser_one() {
        let base = 80.0 / 1200.0;
        // 1/16 in at 100% is 5 points: shown as it is.
        assert_eq!(
            grid_spacing(SnapMode::Fine, Units::Inches, &Default::default(), base).0,
            75.0
        );
        // At 50% it would be 2.5 points: 1/8 in (5 points) instead.
        assert_eq!(
            grid_spacing(SnapMode::Fine, Units::Inches, &Default::default(), base * 0.5).0,
            150.0
        );
        // Far out, even 1 in is too fine: the caller hides it.
        assert!(grid_spacing(SnapMode::Fine, Units::Inches, &Default::default(), base * 0.01).1 < 5.0);
    }
}
