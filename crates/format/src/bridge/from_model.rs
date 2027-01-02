//! A RustFig document as fig2dev's objects: the inverse of
//! [`super::to_model`], and the same objects `read.c` returns for the Fig
//! 3.2 text [`crate::write_fig`] writes, without that text.
//!
//! What the conversion does, as the writer and the reader do together:
//! - numbers are rounded as the file prints them (coordinates to integers,
//!   arrowhead sizes to 0.01, style values to 0.001, angles to 0.0001,
//!   arc centers to 0.001), so a figure exports the same through either
//!   path;
//! - thicknesses and corner radii (1/80 inch) and arrowhead thicknesses
//!   are multiplied by the context's `thick_scale` (15 at 1200 ppi);
//! - closed polylines get their first point again at the end, boxes keep
//!   their four corners plus the repeat, arrowheads of closed shapes, of
//!   closed splines and of pie arcs are left out (the file has none);
//! - colors get the numbers [`FigColorTable`] gives them (the writer's),
//!   then user colors become `NUM_STD_COLS` + index in the order of the
//!   color definitions, as the reader makes them;
//! - texts lose `\u{1}` and stop at a NUL, comments split at newlines;
//! - `Ctx::std_color_used`, `pattern_used` and `arrow_used` are noted as
//!   the reader notes them ([`note_usage`]).
//!
//! Not done here, as the reader's repairs are for files: consecutive equal
//! points are not dropped, invalid objects are not rejected, a text keeps
//! its leading blanks, and the unfilled objects' fill color is mapped like
//! any other (the reader leaves it as the file has it). [`super::export`]
//! does what the reader does, for the exports (plan D7).

use crate::fig_colors::{transparent_number, FigColorTable};
use rustfig_export::gendev::{std_color_hex, MAX_USR_COLS, NUM_STD_COLS};
use rustfig_export::object::{self as f, Compound};
use rustfig_export::{Ctx, Figure};
use rustfig_geom::Point;
use rustfig_model::{Arrow, Color, Document, ObjectKind, Orientation, PolyKind, Style, Units};
use std::cell::Cell;

/// Compounds nested deeper than this are cut off (as the reader refuses
/// them), so that a hostile document can't overflow the stack.
const MAX_DEPTH: usize = crate::MAX_NESTING;

/// One converted object, to be added to a [`Compound`] with
/// [`FigObject::push_into`].
#[derive(Clone, Debug, PartialEq)]
pub enum FigObject {
    Arc(f::Arc),
    Compound(Compound),
    Ellipse(f::Ellipse),
    Line(f::Line),
    Spline(f::Spline),
    Text(f::Text),
}

impl FigObject {
    /// Add the object to the list of its type in `com`.
    pub fn push_into(self, com: &mut Compound) {
        match self {
            FigObject::Arc(a) => com.arcs.push(a),
            FigObject::Compound(c) => com.compounds.push(c),
            FigObject::Ellipse(e) => com.ellipses.push(e),
            FigObject::Line(l) => com.lines.push(l),
            FigObject::Spline(s) => com.splines.push(s),
            FigObject::Text(t) => com.texts.push(t),
        }
    }
}

/// `v` as the file prints it with `prec` decimals and the reader parses it
/// back (0 for a value that isn't finite).
fn q(v: f64, prec: usize) -> f64 {
    if !v.is_finite() {
        return 0.0;
    }
    // A whole number prints and reads back as itself (the common case:
    // a solid line's 0, arrowhead sizes).
    if v.fract() == 0.0 && v.abs() < 1e15 {
        return v + 0.0;
    }
    // `+ 0.0` turns "-0.000" into 0, as the writer prints it.
    format!("{v:.prec$}").parse::<f64>().unwrap_or(0.0) + 0.0
}

/// A coordinate as an integer file unit.
fn i(v: f64) -> i32 {
    if v.is_finite() {
        v.round().clamp(-2.0e9, 2.0e9) as i32
    } else {
        0
    }
}

/// An angle as the writer prints it: within -7 to 7 as it is, otherwise
/// turned into 0 to 2 pi (0 when not finite).
fn wrap_angle(a: f64) -> f64 {
    if !a.is_finite() {
        0.0
    } else if (-7.0..=7.0).contains(&a) {
        a
    } else {
        a.rem_euclid(std::f64::consts::TAU)
    }
}

fn fpoint(p: Point) -> f::Point {
    f::Point::new(i(p.x), i(p.y))
}

/// The header values and colors of `doc` as a context for fig2dev (1200
/// ppi, the settings the reader takes from the header, user colors as the
/// reader numbers them).
pub fn context(doc: &Document) -> Ctx {
    context_with(doc, &FigColorTable::new(doc))
}

/// [`context`] with the document's color numbers already made.
pub fn context_with(doc: &Document, colors: &FigColorTable) -> Ctx {
    let list: Vec<(i32, u8, u8, u8)> = colors
        .user
        .iter()
        .take(MAX_USR_COLS)
        .map(|c| (c.number, c.rgb.r, c.rgb.g, c.rgb.b))
        .collect();
    let s = &doc.settings;
    let mut ctx = Ctx::for_figure(1200.0, s.units == Units::Metric, &list);
    ctx.landscape = s.orientation == Orientation::Landscape;
    ctx.center = s.center;
    ctx.papersize = s.paper.name().to_string();
    let mag = q(s.magnification, 2) / 100.0;
    let mag = if mag > 0.0 && mag.is_finite() { mag } else { 1.0 };
    ctx.mag = mag;
    ctx.fontmag = mag;
    ctx.multi_page = s.multiple_pages;
    ctx.gif_transparent = transparent_name(&ctx, transparent_number(s.transparent_color, colors));
    ctx
}

/// What the reader makes of the header's transparent color: a standard
/// color's name, a user color as `#rrggbb` (blank padded, as `read.c`
/// formats it), nothing for none, default and background.
fn transparent_name(ctx: &Ctx, number: i32) -> String {
    if let Some(name) = usize::try_from(number).ok().and_then(std_color_hex) {
        return name;
    }
    ctx.user_colors
        .iter()
        .zip(&ctx.user_col_indx)
        .find(|(_, &n)| n == number)
        .map(|(u, _)| format!("#{:2x}{:2x}{:2x}", u.r, u.g, u.b))
        .unwrap_or_default()
}

/// The whole document as fig2dev's figure: the context and the objects,
/// splines as splines (see [`driver_objects`] for what drivers take).
pub fn from_model(doc: &Document) -> Figure {
    let colors = FigColorTable::new(doc);
    let mut ctx = context_with(doc, &colors);
    let mut objects = compound_of(&doc.objects, &ctx, &colors, 0);
    objects.comments = whole_figure_comments(doc, &colors);
    note_usage(&mut ctx, &objects);
    Figure { ctx, objects }
}

/// `fig`'s objects as the drivers expect them (as `read.c` returns them for
/// a Fig 3.2 file): the splines converted to lines. fig2dev's messages for
/// a spline that can't be converted go to `fig.ctx`.
pub fn driver_objects(fig: &mut Figure) -> Compound {
    driver_compound(&mut fig.ctx, &fig.objects)
}

/// [`driver_objects`] for any compound built by this module (one object
/// wrapped in a compound, for instance): the repairs of `read.c`'s
/// `sanitize_lineobject` (fig2dev's own [`rustfig_export::read::repair_line`]),
/// consecutive equal points dropped, the splines converted to lines. A
/// malformed arc-box or picture box, which the reader rejects, is left as
/// it is.
pub fn driver_compound(ctx: &mut Ctx, com: &Compound) -> Compound {
    let mut objects = com.clone();
    repair_lines(&mut objects);
    rustfig_export::trans_spline::splines_to_lines(ctx, &objects)
}

fn repair_lines(c: &mut Compound) {
    for l in &mut c.lines {
        l.points.dedup();
        let saved = l.clone();
        if rustfig_export::read::repair_line(l, l.points.len() as i64).is_err() {
            *l = saved;
        }
    }
    // `sanitize_arc`: the last point goes onto the circle about the file's
    // center (an arc the reader rejects is left as it is).
    for a in &mut c.arcs {
        let saved = a.clone();
        if rustfig_export::read::repair_arc(a).is_err() {
            *a = saved;
        }
    }
    c.compounds.iter_mut().for_each(repair_lines);
}

/// The figure's comment lines as the saved file has them: the user's, then
/// the LaTeX preamble's (`crate::fig_write::latex_preamble_comments`).
pub(super) fn whole_figure_comments_text(doc: &Document, colors: &FigColorTable) -> Vec<String> {
    let mut lines: Vec<String> = crate::fig_write::bounding_box_comment(doc).into_iter().collect();
    lines.extend(doc.comments.iter().cloned());
    lines.extend(crate::fig_write::latex_preamble_comments(doc));
    // The figure colors' names, as the writer puts them after the preamble.
    lines.extend(colors.name_comments());
    lines
}

/// [`whole_figure_comments_text`] for fig2dev.
pub(super) fn whole_figure_comments(doc: &Document, colors: &FigColorTable) -> Vec<f::Comment> {
    comments(&whole_figure_comments_text(doc, colors))
}

pub(super) fn comments(lines: &[String]) -> Vec<f::Comment> {
    lines
        .iter()
        .flat_map(|c| c.split('\n'))
        .map(|l| f::Comment {
            raw: l.as_bytes().to_vec(),
            text: l.to_string(),
        })
        .collect()
}

fn compound_of<O: AsRef<rustfig_model::Object>>(
    objs: &[O],
    ctx: &Ctx,
    colors: &FigColorTable,
    depth: usize,
) -> Compound {
    let mut com = Compound::default();
    if depth > MAX_DEPTH {
        return com;
    }
    for o in rustfig_model::xfig_order(objs) {
        object_below(o, ctx, colors, depth).push_into(&mut com);
    }
    com
}

/// Put the objects of `kids` into `inner` (a compound whose corners and
/// comments are set).
pub(super) fn give_children(inner: &mut Compound, kids: Compound) {
    inner.lines = kids.lines;
    inner.ellipses = kids.ellipses;
    inner.splines = kids.splines;
    inner.texts = kids.texts;
    inner.arcs = kids.arcs;
    inner.compounds = kids.compounds;
}

/// One object as fig2dev's, for the context `ctx` (from [`context`]), for
/// its geometry: colors other than the standard ones become black.
pub fn object_to_fig2dev(o: &rustfig_model::Object, ctx: &Ctx) -> FigObject {
    object_below(o, ctx, &FigColorTable::default(), 0)
}

/// [`object_to_fig2dev`] with the figure's color numbers (`ctx` made by
/// [`context_with`] from the same table), for drawing.
pub fn object_to_fig2dev_with(o: &rustfig_model::Object, ctx: &Ctx, colors: &FigColorTable) -> FigObject {
    object_below(o, ctx, colors, 0)
}

/// [`object_at`] with the children of a compound.
fn object_below(o: &rustfig_model::Object, ctx: &Ctx, colors: &FigColorTable, depth: usize) -> FigObject {
    let mut obj = object_at(o, ctx, colors, &Cell::new(false));
    if let (FigObject::Compound(inner), ObjectKind::Compound(c)) = (&mut obj, &o.kind) {
        give_children(inner, compound_of(&c.objects, ctx, colors, depth + 1));
    }
    obj
}

/// One object as fig2dev's; `odd` is set where the Fig file the writer
/// makes would draw a message from the reader (a color that doesn't exist,
/// an arrowhead it drops), which an export through objects must not hide.
pub(super) fn object_at(o: &rustfig_model::Object, ctx: &Ctx, colors: &FigColorTable, odd: &Cell<bool>) -> FigObject {
    let c = Conv { ctx, colors, odd };
    let cm = comments(&rustfig_model::comments_for_file(o));
    match &o.kind {
        // A tilted box (V16): fig2dev's boxes cannot turn, so a polygon
        // (a rounded box's corners flattened).
        ObjectKind::Polyline(p) if p.is_tilted_box() => {
            let mut q = o.clone();
            q.kind = ObjectKind::Polyline(tilted_as_polygon(p));
            object_at(&q, ctx, colors, odd)
        }
        // A Bézier curve (V16): fig2dev gets it as a fine polyline.
        ObjectKind::Bezier(b) => {
            let mut q = o.clone();
            q.kind = ObjectKind::Polyline(b.to_polyline());
            object_at(&q, ctx, colors, odd)
        }
        // A path (V16): fig2dev gets its one-polygon outline.
        ObjectKind::Path(p) => {
            let mut q = o.clone();
            q.kind = ObjectKind::Polyline(p.to_polygon());
            object_at(&q, ctx, colors, odd)
        }
        ObjectKind::Ellipse(e) => {
            let st = c.style(&e.style);
            FigObject::Ellipse(f::Ellipse {
                type_: e.kind.to_fig(),
                style: st.line,
                thickness: st.thickness,
                pen_color: st.pen,
                fill_color: st.fill,
                depth: st.depth,
                pen: st.pen_style,
                fill_style: st.area_fill,
                style_val: st.style_val,
                direction: e.direction,
                angle: q(wrap_angle(e.angle), 4),
                center: fpoint(e.center),
                radiuses: f::Point::new(i(e.radii.x).saturating_abs(), i(e.radii.y).saturating_abs()),
                start: fpoint(e.start),
                end: fpoint(e.end),
                comments: cm,
            })
        }
        ObjectKind::Polyline(p) => {
            let st = c.style(&p.style);
            let mut points: Vec<f::Point> = crate::file_points(p.kind, &p.points).into_iter().map(fpoint).collect();
            if p.kind.is_closed() {
                if let Some(&first) = points.first() {
                    points.push(first);
                }
            }
            let open = p.kind == PolyKind::Polyline;
            let pic = (p.kind == PolyKind::Picture).then(|| {
                let (flipped, file) = p
                    .picture
                    .as_ref()
                    .map(|pic| (pic.flipped, pic.file.replace('\n', " ")))
                    .unwrap_or_default();
                Box::new(f::Pic {
                    flipped: i32::from(flipped),
                    file_raw: file.as_bytes().to_vec(),
                    file,
                    ..f::Pic::default()
                })
            });
            FigObject::Line(f::Line {
                type_: p.kind.to_fig(),
                style: st.line,
                thickness: st.thickness,
                pen_color: st.pen,
                fill_color: st.fill,
                depth: st.depth,
                pen: st.pen_style,
                fill_style: st.area_fill,
                style_val: st.style_val,
                for_arrow: c.arrow(open, &p.forward_arrow),
                back_arrow: c.arrow(open, &p.backward_arrow),
                cap_style: p.style.cap.to_fig(),
                join_style: p.style.join.to_fig(),
                radius: p.radius.saturating_mul(c.thick_factor()),
                points,
                pic,
                comments: cm,
            })
        }
        ObjectKind::Spline(s) => {
            let st = c.style(&s.style);
            let points: Vec<f::Point> = s.points.iter().map(|&p| fpoint(p)).collect();
            let controls = (0..points.len())
                .map(|k| f::Control {
                    s: q(s.shapes.get(k).copied().unwrap_or(0.0).clamp(-1.0, 1.0), 3),
                    ..f::Control::default()
                })
                .collect();
            FigObject::Spline(f::Spline {
                type_: s.fig_subtype(),
                style: st.line,
                thickness: st.thickness,
                pen_color: st.pen,
                fill_color: st.fill,
                depth: st.depth,
                pen: st.pen_style,
                fill_style: st.area_fill,
                style_val: st.style_val,
                for_arrow: c.arrow(!s.closed, &s.forward_arrow),
                back_arrow: c.arrow(!s.closed, &s.backward_arrow),
                cap_style: s.style.cap.to_fig(),
                points,
                controls,
                comments: cm,
            })
        }
        // A wrapped text (V16): its lines (in a group), or its parbox.
        ObjectKind::Text(t) if crate::text_layout::wrap_width(t).is_some() => {
            let mut q = o.clone();
            let mut lines = crate::text_layout::line_texts(t);
            if lines.len() == 1 {
                if let Some(l) = lines.pop() {
                    q.kind = ObjectKind::Text(l);
                }
                object_at(&q, ctx, colors, odd)
            } else {
                q.kind = ObjectKind::Compound(rustfig_model::Compound {
                    objects: lines
                        .into_iter()
                        .map(|l| rustfig_model::Object::new(ObjectKind::Text(l)))
                        .collect(),
                });
                object_below(&q, ctx, colors, 0)
            }
        }
        ObjectKind::Text(t) => {
            let mut text = t.text.replace('\u{1}', "");
            if let Some(nul) = text.find('\0') {
                text.truncate(nul);
            }
            FigObject::Text(f::Text {
                type_: t.justify.to_fig(),
                font: t.font,
                size: if t.size.is_finite() { t.size } else { 0.0 },
                color: c.color(t.color),
                depth: t.depth,
                angle: q(wrap_angle(t.angle), 4),
                flags: t.flags,
                height: f64::from(i(t.height).max(0)),
                length: f64::from(i(t.length).max(0)),
                base_x: i(t.origin.x),
                base_y: i(t.origin.y),
                pen: t.pen_style,
                raw: text.as_bytes().to_vec(),
                cstring: text,
                comments: cm,
            })
        }
        ObjectKind::Arc(a) => {
            let st = c.style(&a.style);
            let pts = a.points.map(fpoint);
            FigObject::Arc(f::Arc {
                type_: if a.pie { f::T_PIE_WEDGE_ARC } else { f::T_OPEN_ARC },
                style: st.line,
                thickness: st.thickness,
                pen_color: st.pen,
                fill_color: st.fill,
                depth: st.depth,
                pen: st.pen_style,
                fill_style: st.area_fill,
                style_val: st.style_val,
                for_arrow: c.arrow(true, &a.forward_arrow),
                back_arrow: c.arrow(true, &a.backward_arrow),
                cap_style: a.style.cap.to_fig(),
                direction: i32::from(a.ccw),
                center: f::DPoint {
                    x: q(a.center.x, 3),
                    y: q(a.center.y, 3),
                },
                point: pts,
                comments: cm,
            })
        }
        ObjectKind::Compound(_) => {
            let mut inner = Compound::default();
            let b = o.geometry_bbox();
            let (lo, hi) = if b.is_empty() {
                (Point::ZERO, Point::ZERO)
            } else {
                (b.min, b.max)
            };
            inner.nwcorner = fpoint(lo);
            inner.secorner = fpoint(hi);
            inner.comments = cm;
            FigObject::Compound(inner)
        }
    }
}

/// A style's numbers in fig2dev's units.
struct Common {
    line: i32,
    thickness: i32,
    pen: i32,
    fill: i32,
    depth: i32,
    pen_style: i32,
    area_fill: i32,
    style_val: f64,
}

struct Conv<'a> {
    ctx: &'a Ctx,
    colors: &'a FigColorTable,
    odd: &'a Cell<bool>,
}

impl Conv<'_> {
    fn thick_factor(&self) -> i32 {
        rustfig_export::round(f64::from(self.ctx.thick_scale))
    }

    /// A color number as the objects carry it: user colors become
    /// `NUM_STD_COLS` + their index, an undefined one the default.
    fn color(&self, c: Color) -> i32 {
        let n = self.colors.number(c);
        if n < NUM_STD_COLS as i32 {
            return n.max(-1);
        }
        match self.ctx.user_col_indx.iter().position(|&u| u == n) {
            Some(idx) => NUM_STD_COLS as i32 + idx as i32,
            None => {
                self.odd.set(true);
                f::DEFAULT
            }
        }
    }

    fn style(&self, s: &Style) -> Common {
        Common {
            line: s.line.to_fig(),
            thickness: rustfig_export::round(s.thickness.units() * f64::from(self.thick_factor())),
            pen: self.color(s.pen_color),
            fill: self.color(s.fill_color),
            depth: s.depth,
            pen_style: s.pen_style,
            area_fill: s.area_fill,
            style_val: q(s.style_val, 3),
        }
    }

    /// The arrowhead, or none where the file has none (`allowed` false).
    fn arrow(&self, allowed: bool, a: &Option<Arrow>) -> Option<f::Arrow> {
        let a = a.as_ref().filter(|_| allowed)?;
        let (thickness, wid, ht) = (q(a.thickness, 2), q(a.width, 2), q(a.height, 2));
        if rustfig_export::read::arrow_fault(a.kind, a.style, thickness, wid, ht).is_some() {
            self.odd.set(true);
        }
        Some(f::Arrow {
            type_: a.kind,
            style: a.style,
            thickness: thickness * f64::from(self.ctx.thick_scale),
            wid,
            ht,
        })
    }
}

/// Note the standard colors, fill patterns and arrowheads `objects` use
/// in `ctx`, as the reader does (`fix_and_note_color`, `note_fill`,
/// `make_arrow`); drivers write only what is noted.
pub fn note_usage(ctx: &mut Ctx, objects: &Compound) {
    objects.arcs.iter().for_each(|a| note_arc(ctx, a));
    objects.ellipses.iter().for_each(|e| note_ellipse(ctx, e));
    objects.lines.iter().for_each(|l| note_line(ctx, l));
    objects.splines.iter().for_each(|s| note_spline(ctx, s));
    objects.texts.iter().for_each(|t| note_text(ctx, t));
    objects.compounds.iter().for_each(|c| note_usage(ctx, c));
}

fn note_color(ctx: &mut Ctx, c: i32) {
    if let Some(u) = usize::try_from(c).ok().and_then(|i| ctx.std_color_used.get_mut(i)) {
        *u = true;
    }
}

fn note_fill(ctx: &mut Ctx, style: i32, c: i32) {
    if style == f::UNFILLED {
        return;
    }
    note_color(ctx, c);
    if style >= f::NUMSHADES + f::NUMTINTS {
        if let Some(p) = usize::try_from(style - f::NUMSHADES - f::NUMTINTS)
            .ok()
            .and_then(|i| ctx.pattern_used.get_mut(i))
        {
            *p = true;
        }
        ctx.pats_used = true;
    }
}

fn note_arrows(ctx: &mut Ctx, list: [&Option<f::Arrow>; 2]) {
    for a in list.into_iter().flatten() {
        ctx.arrows_used = true;
        if let Some(u) = usize::try_from(2 * a.type_ + a.style)
            .ok()
            .and_then(|i| ctx.arrow_used.get_mut(i))
        {
            *u = true;
        }
    }
}

/// What the reader notes for one arc.
pub(super) fn note_arc(ctx: &mut Ctx, a: &f::Arc) {
    note_color(ctx, a.pen_color);
    note_fill(ctx, a.fill_style, a.fill_color);
    note_arrows(ctx, [&a.for_arrow, &a.back_arrow]);
}

/// What the reader notes for one ellipse.
pub(super) fn note_ellipse(ctx: &mut Ctx, e: &f::Ellipse) {
    note_color(ctx, e.pen_color);
    note_fill(ctx, e.fill_style, e.fill_color);
}

/// What the reader notes for one line (as read, before its repairs: the
/// fill of a short polyline counts although the repair removes it).
pub(super) fn note_line(ctx: &mut Ctx, l: &f::Line) {
    note_color(ctx, l.pen_color);
    note_fill(ctx, l.fill_style, l.fill_color);
    note_arrows(ctx, [&l.for_arrow, &l.back_arrow]);
}

/// What the reader notes for one spline.
pub(super) fn note_spline(ctx: &mut Ctx, s: &f::Spline) {
    note_color(ctx, s.pen_color);
    note_fill(ctx, s.fill_style, s.fill_color);
    note_arrows(ctx, [&s.for_arrow, &s.back_arrow]);
}

/// What the reader notes for one text.
pub(super) fn note_text(ctx: &mut Ctx, t: &f::Text) {
    note_color(ctx, t.color);
}

/// A tilted box as the polygon Fig 3.2 and fig2dev can hold (V16).
pub(crate) fn tilted_as_polygon(p: &rustfig_model::Polyline) -> rustfig_model::Polyline {
    let mut q = rustfig_model::Polyline::new(rustfig_model::PolyKind::Polygon, p.style, p.outline());
    q.radius = -1;
    q
}
