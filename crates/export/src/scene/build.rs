//! fig2dev's objects as scene primitives: each object as RustFig draws
//! it, from the numbers `read.c` returns.
//!
//! The reader's numbers go back to the file's: coordinates to 1200 per
//! inch (the file's `ppi` scaled), thicknesses and arc-box radii to
//! 1/80 inch (`read.c` multiplied them by `THICK_SCALE`), user colors to
//! their RGB. Then the objects are drawn as RustFig's own document draws
//! them (`rustfig-render`): X-splines, arcs and ellipses flattened by
//! `figbase`, arrowheads as fig2dev shapes them, line widths as fig2dev
//! draws them.
//
// Ported from fig2dev dev/genps.c (`genps_line`: boxes and pictures,
// `PSFONTMAG` text sizes, `-f`) and read.c (closed polylines, old splines)
// (xfig license, see LICENSE-xfig).

use super::{
    fill, picture_corners, picture_prims_dct, shape_prims, stroke, EmbeddedEps, EmbeddedJpeg, Fill, Prim, Rgba, Scene,
    Shape, TextPrim,
};
use crate::gendev::{drawing_order, Obj, FIG_COLOR_NAMES, NUM_STD_COLS};
use crate::object::{self as f, Compound};
use crate::util::pdfpic::PdfPicture;
use crate::util::readpics::{load_picture, load_picture_genps, load_picture_genps_alpha, LoadedPicture};
use crate::Ctx;
use rustfig_base::color::{Rgb, STANDARD_COLORS};
use rustfig_base::geom::{
    arc_from_three_points, arc_path, ellipse_path, flatten_arc, flatten_ellipse, flatten_round_rect, flatten_xspline,
    round_rect_path, ArrowSpec, Point, Rect, FIG_PER_STYLE_UNIT, FLATTEN_TOL,
};
use rustfig_base::style::{CapStyle, JoinStyle, Justify, LineKind};
use std::collections::BTreeMap;
use std::sync::Arc as Shared;

/// How texts are drawn.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TextOptions {
    /// Factor on font sizes: 72/80 without `-F` (fig2dev reads them as
    /// 1/80 inch, `PSFONTMAG`), 76.2/80 with `-F` in metric figures (their
    /// text keeps its point size while the drawing is magnified by
    /// 80/76.2), else 1.
    pub scale: f64,
    /// `-f`: the PostScript font that replaces the default font and
    /// Times-Roman.
    pub font: Option<i32>,
    /// Leave special (LaTeX) texts out, as the graphics half of `pstex`
    /// and `pdftex` does.
    pub skip_special: bool,
    /// Draw an EPS picture's preview image (the bitmap languages) instead
    /// of leaving the PostScript to the EPS writer.
    pub eps_preview: bool,
    /// Draw as genps does (PostScript, EPS, PDF, bitmaps through
    /// ghostscript): hidden texts skipped, no arrowheads on lines and arcs
    /// of thickness 0 nor on pie wedges, single-point polylines as short
    /// segments, polylines with coincident ends closed, pattern fills with
    /// the nonzero rule. Off for SVG (gensvg),
    /// and for the comparison with RustFig's canvas.
    pub genps: bool,
    /// Link pictures as gensvg does (`<image xlink:href="file:NAME">`)
    /// without reading them: no pixels, no messages, no placeholder.
    /// SVG export only; the canvas keeps its placeholder.
    pub link_pictures: bool,
    /// PostScript output (PostScript, EPS, pstex): a PDF picture is
    /// converted to EPS and embedded (fig2dev's `pdftops`). Otherwise a PDF
    /// picture is a [`Prim::PdfPicture`].
    pub ps_pictures: bool,
    /// PDF and bitmap output: an EPS picture is turned into a PDF page by
    /// ghostscript, when it is installed (the C fig2dev has ghostscript draw
    /// the whole PostScript). Without it the preview is used, if the file
    /// has one. Not on wasm.
    pub eps_via_gs: bool,
}

impl Default for TextOptions {
    fn default() -> Self {
        TextOptions {
            scale: 1.0,
            font: None,
            skip_special: false,
            eps_preview: false,
            genps: false,
            link_pictures: false,
            ps_pictures: false,
            eps_via_gs: false,
        }
    }
}

/// Draws fig2dev's objects one at a time, as a driver receives them.
#[derive(Debug, Default)]
pub struct Builder {
    /// Fig units (1200 per inch) per file unit.
    scale: f64,
    /// `round(THICK_SCALE)`, by which `read.c` multiplied thicknesses and
    /// radii; 0 for Fig 1.3, which keeps them.
    thick_factor: i32,
    thick_scale: f64,
    text: TextOptions,
    pub prims: Vec<Prim>,
    /// The EPS pictures read, by file name, for the EPS writer to embed.
    pub embedded_eps: BTreeMap<String, EmbeddedEps>,
    /// The special texts drawn as typeset pages.
    typeset: Vec<super::TypesetMark>,
    /// With a typesetter: the boxes of the special texts (TeX's, or the
    /// text's own where TeX gave none), which fig2dev's bounds leave out.
    special_bounds: Rect,
    /// The message about missing ghostscript has been given.
    #[cfg_attr(target_arch = "wasm32", allow(dead_code))]
    told_gs: bool,
}

impl Builder {
    pub fn new(ctx: &Ctx, text: TextOptions) -> Builder {
        Builder {
            scale: file_scale(ctx),
            thick_factor: crate::round(f64::from(ctx.thick_scale)),
            thick_scale: f64::from(ctx.thick_scale),
            text,
            prims: Vec::new(),
            embedded_eps: BTreeMap::new(),
            typeset: Vec::new(),
            special_bounds: Rect::EMPTY,
            told_gs: false,
        }
    }

    /// The scene drawn so far.
    pub fn scene(&mut self) -> Scene {
        Scene {
            prims: std::mem::take(&mut self.prims),
            typeset: std::mem::take(&mut self.typeset),
        }
    }

    fn coord(&self, v: f64) -> f64 {
        let v = v * self.scale;
        if v.is_finite() {
            v
        } else {
            0.0
        }
    }

    fn point(&self, p: f::Point) -> Point {
        Point::new(self.coord(f64::from(p.x)), self.coord(f64::from(p.y)))
    }

    fn points(&self, ps: &[f::Point]) -> Vec<Point> {
        ps.iter().map(|&p| self.point(p)).collect()
    }

    /// A thickness or radius back in 1/80 inch.
    fn thickness(&self, t: i32) -> i32 {
        if self.thick_factor > 0 {
            (f64::from(t) / f64::from(self.thick_factor)).round() as i32
        } else {
            t
        }
    }

    fn arrow(&self, a: &Option<f::Arrow>) -> Option<ArrowSpec> {
        let a = a.as_ref()?;
        let ts = self.thick_scale;
        let thickness = if ts > 0.0 { a.thickness / ts } else { 1.0 };
        let finite = |v: f64| if v.is_finite() { v } else { 0.0 };
        Some(ArrowSpec {
            kind: a.type_.clamp(0, 30),
            style: a.style.clamp(0, 1),
            thickness: finite(thickness).clamp(0.0, 10_000.0),
            width: finite(a.wid * self.scale).abs().min(1.0e7),
            height: finite(a.ht * self.scale).abs().min(1.0e7),
        })
    }

    /// The arrowheads of an object of file `thickness`: genps draws them
    /// only above thickness 0.
    fn arrows(
        &self,
        thickness: i32,
        f: &Option<f::Arrow>,
        b: &Option<f::Arrow>,
    ) -> (Option<ArrowSpec>, Option<ArrowSpec>) {
        if self.text.genps && thickness <= 0 {
            return (None, None);
        }
        (self.arrow(f), self.arrow(b))
    }

    /// The line style of an object.
    #[allow(clippy::too_many_arguments)]
    fn style(
        &self,
        ctx: &Ctx,
        line: i32,
        thickness: i32,
        pen: i32,
        fill_color: i32,
        area_fill: i32,
        style_val: f64,
        cap: i32,
        join: i32,
    ) -> Style {
        Style {
            line: LineKind::from_fig(line),
            thickness: self.thickness(thickness).clamp(0, 10_000),
            pen: Rgba::opaque(color(ctx, pen)),
            fill: color(ctx, fill_color),
            fill_default_or_black: color_number(ctx, fill_color) <= 0,
            fill_white: color_number(ctx, fill_color) == 7,
            area_fill: area_fill.clamp(-1, 62),
            style_val: if style_val.is_finite() { style_val } else { 0.0 },
            cap: CapStyle::from_fig(cap),
            join: JoinStyle::from_fig(join),
        }
    }

    fn shape(&mut self, st: &Style, round_dots: bool, s: ShapeGeom) {
        let mut fill = fill(st.area_fill, st.pen, st.fill, st.fill_default_or_black, st.fill_white);
        if let (true, Some(Fill::Pattern { nonzero, .. })) = (self.text.genps, fill.as_mut()) {
            // genps fills patterns with `fill`, shades and tints with `eofill`.
            *nonzero = true;
        }
        shape_prims(
            Shape {
                paths: s.paths,
                exact: s.exact,
                fill,
                stroke: st.stroke(round_dots),
                pen: st.pen,
                thickness: f64::from(st.thickness),
                forward_arrow: s.forward,
                backward_arrow: s.backward,
                poly: s.poly,
                pie_arc: s.pie_arc,
            },
            &mut self.prims,
        );
    }

    pub fn arc(&mut self, ctx: &Ctx, a: &f::Arc) {
        let st = self.style(
            ctx,
            a.style,
            a.thickness,
            a.pen_color,
            a.fill_color,
            a.fill_style,
            a.style_val,
            a.cap_style,
            0,
        );
        let pts = a.point.map(|p| self.point(p));
        let pie = a.type_ == f::T_PIE_WEDGE_ARC;
        // genps gives pie wedges no arrowheads (`T_OPEN_ARC` only).
        let (fwd, back) = if pie && self.text.genps {
            (None, None)
        } else {
            self.arrows(a.thickness, &a.for_arrow, &a.back_arrow)
        };
        // Around the circle through the three points in the file's direction
        // (fig2dev draws from the first to the last point that way even when
        // the middle point lies on the other side).
        let geom = arc_from_three_points(pts[0], pts[1], pts[2]).map(|g| g.in_direction(a.direction != 0));
        let (paths, exact, pie_arc) = match geom {
            Some(g) => {
                let open = flatten_arc(&g, FLATTEN_TOL);
                let mut outline = open.clone();
                if pie {
                    outline.push(g.center);
                }
                // Pie wedges carry their arrows on the arc (fig2dev draws them).
                let pie_arc = (pie && (fwd.is_some() || back.is_some())).then_some(open);
                (vec![(outline, pie)], Some(arc_path(&g, pie)), pie_arc)
            }
            None => {
                let pie_arc = (pie && (fwd.is_some() || back.is_some())).then(|| pts.to_vec());
                (vec![(pts.to_vec(), false)], None, pie_arc)
            }
        };
        self.shape(
            &st,
            false,
            ShapeGeom {
                paths,
                exact,
                forward: fwd,
                backward: back,
                poly: false,
                pie_arc,
            },
        );
    }

    pub fn ellipse(&mut self, ctx: &Ctx, e: &f::Ellipse) {
        let st = self.style(
            ctx,
            e.style,
            e.thickness,
            e.pen_color,
            e.fill_color,
            e.fill_style,
            e.style_val,
            0,
            0,
        );
        let center = self.point(e.center);
        let radii = self.point(e.radiuses);
        let (rx, ry) = (radii.x.abs(), radii.y.abs());
        let angle = if e.angle.is_finite() { e.angle } else { 0.0 };
        self.shape(
            &st,
            true,
            ShapeGeom {
                paths: vec![(flatten_ellipse(center, rx, ry, angle, FLATTEN_TOL), true)],
                exact: Some(ellipse_path(center, rx, ry, angle)),
                ..ShapeGeom::default()
            },
        );
    }

    pub fn line(&mut self, ctx: &mut Ctx, l: &f::Line) {
        let st = self.style(
            ctx,
            l.style,
            l.thickness,
            l.pen_color,
            l.fill_color,
            l.fill_style,
            l.style_val,
            l.cap_style,
            l.join_style,
        );
        let kind = l.type_;
        if kind == f::T_PIC_BOX && self.text.link_pictures {
            // gensvg_line: the file is not read; the box's first and third points.
            let pts = self.points(&l.points);
            if let (Some(a), Some(c)) = (pts.first(), pts.get(2)) {
                self.prims.push(Prim::LinkedImage {
                    file: l.pic.as_deref().map(|p| p.file.clone()).unwrap_or_default(),
                    p1: (crate::round(a.x), crate::round(a.y)),
                    p3: (crate::round(c.x), crate::round(c.y)),
                    flipped: l.pic.as_deref().is_some_and(|p| p.flipped != 0),
                });
            }
            return;
        }
        // Unknown types draw as polylines.
        let closed = matches!(kind, f::T_BOX | f::T_POLYGON | f::T_ARC_BOX | f::T_PIC_BOX);
        // A box is drawn through its points as fig2dev does (the corner it starts at
        // decides where a dash pattern starts; a hand-made box need not be a rectangle).
        let rect = matches!(kind, f::T_ARC_BOX | f::T_PIC_BOX) || (kind == f::T_BOX && l.points.len() < 4);
        let mut points = self.points(&l.points);
        if self.text.genps && l.points.len() == 1 {
            self.single_point_line(l, &st, points[0]);
            return;
        }
        // Closed polylines repeat their first point in the file.
        if closed && points.len() > 1 && points.first() == points.last() {
            points.pop();
        }
        if rect && !points.is_empty() {
            let mut lo = Point::new(f64::INFINITY, f64::INFINITY);
            let mut hi = Point::new(f64::NEG_INFINITY, f64::NEG_INFINITY);
            for p in &points {
                lo = Point::new(lo.x.min(p.x), lo.y.min(p.y));
                hi = Point::new(hi.x.max(p.x), hi.y.max(p.y));
            }
            let rect = vec![lo, Point::new(hi.x, lo.y), hi, Point::new(lo.x, hi.y)];
            // A picture keeps its turn: the same rectangle from the corner the file starts at.
            points = match (kind == f::T_PIC_BOX).then(|| picture_corners(&points)) {
                Some(Some(c)) => c.to_vec(),
                _ => rect,
            };
        }
        if kind == f::T_PIC_BOX {
            self.picture(ctx, l, &points);
            return;
        }
        let (paths, exact) = if kind == f::T_ARC_BOX {
            let r = Rect::from_points(points.iter().copied());
            let radius = f64::from(self.thickness(l.radius).clamp(0, 100_000)) * FIG_PER_STYLE_UNIT;
            (
                vec![(flatten_round_rect(&r, radius), true)],
                Some(round_rect_path(&r, radius)),
            )
        } else {
            // genps closes a polyline whose first and last points coincide,
            // so that the line join is drawn (when no arrowhead shortens it).
            let coincident = self.text.genps
                && kind == f::T_POLYLINE
                && l.for_arrow.is_none()
                && l.back_arrow.is_none()
                && l.points.len() > 1
                && l.points.first() == l.points.last();
            (vec![(points, closed || coincident)], None)
        };
        let (forward, backward) = if !closed {
            self.arrows(l.thickness, &l.for_arrow, &l.back_arrow)
        } else {
            (None, None)
        };
        self.shape(
            &st,
            false,
            ShapeGeom {
                paths,
                exact,
                forward,
                backward,
                poly: true,
                pie_arc: None,
            },
        );
    }

    /// A line object of one point (genps): a horizontal segment of
    /// half-length `hf_wid` drawn with the line's cap.
    fn single_point_line(&mut self, l: &f::Line, st: &Style, p: Point) {
        let t = f64::from(l.thickness);
        let hf = if l.cap_style > 0 {
            1.0
        } else if t <= self.thick_scale {
            t / 4.0
        } else {
            (t - self.thick_scale) / 2.0
        } * self.scale;
        let mut stroke = st.stroke(false);
        if let Some(s) = stroke.as_mut() {
            s.dash.clear();
        }
        shape_prims(
            Shape {
                paths: vec![(vec![Point::new(p.x - hf, p.y), Point::new(p.x + hf, p.y)], false)],
                stroke,
                pen: st.pen,
                thickness: f64::from(st.thickness),
                ..Shape::default()
            },
            &mut self.prims,
        );
    }

    /// A picture: its pixels, or (EPS, PDF, unreadable files) a reference
    /// and a crossed box; EPS files are kept for the EPS writer to embed.
    fn picture(&mut self, ctx: &mut Ctx, l: &f::Line, points: &[Point]) {
        let r = Rect::from_points(points.iter().copied());
        if r.is_empty() {
            return;
        }
        let pic = l.pic.as_deref();
        let file = pic.map(|p| p.file.as_str()).unwrap_or_default();
        let mut image = None;
        let mut dct = false;
        // a PDF page to draw as a vector picture
        let mut pdf_vector: Option<Shared<PdfPicture>> = None;
        if !file.is_empty() {
            let loaded = if self.text.genps && self.text.ps_pictures {
                // PostScript has no alpha channel: genps composites over white
                load_picture_genps(ctx, file)
            } else if self.text.genps {
                load_picture_genps_alpha(ctx, file)
            } else {
                load_picture(ctx, file)
            };
            // A JPEG whose pixels can't be had (over the pixel cap, or a
            // variant the decoder lacks) is a bad picture for every output
            // that draws pixels, as a PNG that can't be read is; the
            // PostScript writers pass the compressed data on undecoded, as
            // genps does, and need no pixels.
            let loaded = match loaded {
                Ok(LoadedPicture::Jpeg { raster: None, .. }) if !self.text.ps_pictures => {
                    Err(format!("{file}: Bad JPEG format"))
                }
                other => other,
            };
            match loaded {
                Ok(LoadedPicture::Raster(img)) => image = Some(Shared::new(img)),
                Ok(LoadedPicture::Eps {
                    llx,
                    lly,
                    urx,
                    ury,
                    ps,
                    preview,
                }) => {
                    // The bitmap languages draw the file's preview, where
                    // fig2dev has ghostscript run the PostScript.
                    if self.text.eps_preview {
                        image = preview.map(Shared::new);
                    }
                    if self.text.eps_via_gs {
                        pdf_vector = self.eps_by_gs(ctx, &ps, image.is_some());
                    }
                    self.embedded_eps.insert(
                        file.to_string(),
                        EmbeddedEps {
                            title: file.to_string(),
                            llx,
                            lly,
                            urx,
                            ury,
                            ps,
                            jpeg: None,
                        },
                    );
                }
                // genps passes the compressed data of a JPEG on; the other
                // outputs get the pixels (none when they can't be decoded)
                Ok(LoadedPicture::Jpeg { raster, info, data }) => {
                    image = raster.map(Shared::new);
                    if self.text.genps && !self.text.eps_preview {
                        dct = true;
                        self.embedded_eps.insert(
                            file.to_string(),
                            EmbeddedEps {
                                title: file.to_string(),
                                llx: 0,
                                lly: 0,
                                urx: info.width,
                                ury: info.height,
                                ps: Vec::new(),
                                jpeg: Some(EmbeddedJpeg { info, data }),
                            },
                        );
                    }
                }
                Ok(LoadedPicture::Pdf(Some(_))) if self.text.ps_pictures && self.embedded_eps.contains_key(file) => {}
                Ok(LoadedPicture::Pdf(Some(pdf))) if self.text.ps_pictures => match pdf.to_eps() {
                    Some(e) => {
                        if e.raster {
                            ctx.warn(format!(
                                "{file}: the PDF page uses transparency PostScript can't draw; it is written as an image"
                            ));
                        }
                        self.embedded_eps.insert(
                            file.to_string(),
                            EmbeddedEps {
                                title: file.to_string(),
                                llx: 0,
                                lly: 0,
                                urx: e.width,
                                ury: e.height,
                                ps: e.ps.into_bytes(),
                                jpeg: None,
                            },
                        );
                    }
                    None => ctx.warn(format!("Cannot convert a pdf to eps: {file}")),
                },
                Ok(LoadedPicture::Pdf(Some(pdf))) => pdf_vector = Some(Shared::new(pdf)),
                Ok(LoadedPicture::Pdf(None)) => {}
                // fig2dev's message. genps then draws nothing (not even a
                // frame); the canvas keeps a crossed box as placeholder.
                Err(e) => {
                    ctx.warn(e);
                    if self.text.genps {
                        return;
                    }
                }
            }
        }
        // No frame around a picture, whatever its line thickness: genps ("pic object has no line
        // thickness") and gensvg (the `<image>` alone) draw none, and xfig shows none.
        if let Some(pdf) = pdf_vector {
            let corners = picture_corners(points).unwrap_or_else(|| r.corners());
            self.prims.push(Prim::PdfPicture {
                corners,
                flipped: pic.is_some_and(|p| p.flipped != 0),
                pdf,
            });
            return;
        }
        picture_prims_dct(
            picture_corners(points).unwrap_or_else(|| r.corners()),
            image,
            pic.is_some_and(|p| p.flipped != 0),
            dct,
            file,
            None,
            &mut self.prims,
        );
    }

    /// An EPS picture drawn by ghostscript: its PDF page. `None`, with the
    /// reason as a message, when ghostscript is missing or fails (a file
    /// with a preview says nothing about a missing ghostscript).
    #[cfg(not(target_arch = "wasm32"))]
    fn eps_by_gs(&mut self, ctx: &mut Ctx, ps: &[u8], has_preview: bool) -> Option<Shared<PdfPicture>> {
        match crate::util::gs::eps_to_pdf(ps).map(|pdf| PdfPicture::open(pdf.to_vec())) {
            Ok(Some(p)) => Some(Shared::new(p)),
            Ok(None) => {
                ctx.warn("ghostscript gave a PDF that can't be read");
                None
            }
            Err(m) => {
                if m == crate::util::gs::MISSING_MESSAGE {
                    if !has_preview && !self.told_gs {
                        ctx.warn(m);
                    }
                    self.told_gs = true;
                } else {
                    ctx.warn(m);
                }
                None
            }
        }
    }

    #[cfg(target_arch = "wasm32")]
    fn eps_by_gs(&mut self, _ctx: &mut Ctx, _ps: &[u8], _has_preview: bool) -> Option<Shared<PdfPicture>> {
        None
    }

    pub fn spline(&mut self, ctx: &Ctx, s: &f::Spline) {
        let st = self.style(
            ctx,
            s.style,
            s.thickness,
            s.pen_color,
            s.fill_color,
            s.fill_style,
            s.style_val,
            s.cap_style,
            0,
        );
        let closed = s.closed_spline();
        // Shape factors: the file's for Fig 3.2 X-splines (fig2dev turned
        // those into polylines already), else those of the spline's kind.
        let default_shape = if s.x_spline() {
            0.5
        } else if s.int_spline() {
            -1.0
        } else {
            1.0
        };
        let mut points = self.points(&s.points);
        let mut shapes: Vec<f64> = if s.controls.len() == s.points.len() && ctx.v32_flag {
            s.controls.iter().map(|c| c.s.clamp(-1.0, 1.0)).collect()
        } else {
            let mut v = vec![default_shape; points.len()];
            if !closed {
                if let Some(first) = v.first_mut() {
                    *first = 0.0;
                }
                if let Some(last) = v.last_mut() {
                    *last = 0.0;
                }
            }
            v
        };
        if closed && points.len() > 2 && points.first() == points.last() && !ctx.v32_flag {
            points.pop();
        }
        shapes.truncate(points.len());
        let (forward, backward) = if closed {
            (None, None)
        } else {
            self.arrows(s.thickness, &s.for_arrow, &s.back_arrow)
        };
        self.shape(
            &st,
            closed,
            ShapeGeom {
                paths: vec![(flatten_xspline(&points, &shapes, closed, FLATTEN_TOL * 2.0), closed)],
                exact: None,
                forward,
                backward,
                // Heads along the curve's end tangent, as genps.c (the last leg of the control
                // polygon) and xfig (its drawn curve's last points): the last flattened segment.
                poly: true,
                pie_arc: None,
            },
        );
    }

    pub fn text(&mut self, ctx: &mut Ctx, t: &f::Text) {
        // RustFig's flags: bits, even for −1.
        if self.text.genps && t.hidden_text() {
            return;
        }
        let special = t.flags & f::SPECIAL_TEXT != 0;
        if self.text.skip_special && special {
            return;
        }
        let mut postscript = t.flags & f::PSFONT_TEXT != 0;
        let mut font = t.font;
        if let Some(fnum) = self.text.font {
            // PostScript fonts −1 and 0, LaTeX fonts 0 and 1.
            let replaced = if postscript { font <= 0 } else { font <= 1 };
            if replaced {
                font = fnum;
                postscript = true;
            }
        }
        let finite = |v: f64, d: f64| if v.is_finite() { v } else { d };
        // RustFig's `rustfig-font:` comment: an installed font, unless the
        // font was replaced by an option or is not installed.
        let local_font = if self.text.font.is_some() && font != t.font {
            None
        } else {
            t.comments
                .iter()
                .find_map(|c| rustfig_base::text::parse_local_font_comment(&c.text))
                .and_then(|name| {
                    if let Some(lf) = rustfig_base::text::find_local_font(name) {
                        if !lf.embeddable {
                            ctx.warn(format!(
                                "Font '{name}' does not allow embedding; PDF and PostScript output draws its text as outlines"
                            ));
                        }
                        Some(name.to_string())
                    } else {
                        ctx.warn(format!(
                            "Font '{name}' (comment of a text) is not installed, using the Fig font instead"
                        ));
                        None
                    }
                })
        };
        let scale = Some(self.text.scale)
            .filter(|s| s.is_finite() && *s > 0.0)
            .unwrap_or(1.0);
        let origin = Point::new(self.coord(f64::from(t.base_x)), self.coord(f64::from(t.base_y)));
        let size = finite(t.size, 12.0).clamp(0.1, 5000.0) * scale;
        let justify = Justify::from_fig(t.type_);
        if special {
            // TeX's page for the text, where a typesetter has one.
            let typeset = ctx.typesetter.clone().and_then(|ty| {
                ty.typeset(&super::typeset::TypesetRequest {
                    text: &t.cstring,
                    font: t.font,
                    postscript: t.flags & f::PSFONT_TEXT != 0,
                    size,
                    color: Rgba::opaque(color(ctx, t.color)),
                })
            });
            if let Some(ts) = typeset {
                let corners = super::typeset::page_corners(origin, finite(t.angle, 0.0), justify, &ts);
                // TeX's box and half a point for ink that passes it.
                let ink = super::typeset::corners(origin, finite(t.angle, 0.0), justify, &ts, 600.0 / 72.0);
                self.special_bounds = self.special_bounds.union(&Rect::from_points(ink));
                self.prims.push(Prim::PdfPicture {
                    corners,
                    flipped: false,
                    pdf: ts.pdf,
                });
                self.typeset.push(super::TypesetMark {
                    text: t.cstring.clone(),
                    font: t.font,
                    postscript: t.flags & f::PSFONT_TEXT != 0,
                    size: finite(t.size, 12.0),
                    color: Rgba::opaque(color(ctx, t.color)),
                    origin,
                    angle: finite(t.angle, 0.0),
                    justify,
                    corners,
                });
                return;
            }
        }
        let prim = Prim::Text(TextPrim {
            origin,
            angle: finite(t.angle, 0.0),
            size,
            justify,
            font,
            postscript,
            text: t.cstring.clone(),
            color: Rgba::opaque(color(ctx, t.color)),
            special: t.special_text(),
            local_font,
        });
        if special && ctx.typesetter.is_some() {
            self.special_bounds = self.special_bounds.union(&prim.bbox());
        }
        self.prims.push(prim);
    }

    /// What [`Builder::text`] will ask the typesetter for, for every special
    /// text of `objects` (in their compounds too).
    pub fn typeset_requests<'a>(&self, ctx: &Ctx, objects: &'a Compound) -> Vec<super::typeset::TypesetRequest<'a>> {
        fn walk<'a>(b: &Builder, ctx: &Ctx, c: &'a Compound, out: &mut Vec<super::typeset::TypesetRequest<'a>>) {
            for t in &c.texts {
                if t.flags & f::SPECIAL_TEXT == 0 || b.text.skip_special || (b.text.genps && t.hidden_text()) {
                    continue;
                }
                let scale = Some(b.text.scale).filter(|s| s.is_finite() && *s > 0.0).unwrap_or(1.0);
                let size = if t.size.is_finite() { t.size } else { 12.0 }.clamp(0.1, 5000.0) * scale;
                out.push(super::typeset::TypesetRequest {
                    text: &t.cstring,
                    font: t.font,
                    postscript: t.flags & f::PSFONT_TEXT != 0,
                    size,
                    color: Rgba::opaque(color(ctx, t.color)),
                });
            }
            for sub in &c.compounds {
                walk(b, ctx, sub, out);
            }
        }
        let mut out = Vec::new();
        walk(self, ctx, objects, &mut out);
        out
    }

    /// The boxes of the special texts fig2dev's bounds left out (see
    /// [`Builder::special_bounds`]'s field); empty without a typesetter.
    pub fn special_bounds(&self) -> Rect {
        self.special_bounds
    }

    /// One object, as `convert` hands it to a driver.
    pub fn object(&mut self, ctx: &mut Ctx, o: Obj<'_>) {
        match o {
            Obj::Arc(a) => self.arc(ctx, a),
            Obj::Ellipse(e) => self.ellipse(ctx, e),
            Obj::Line(l) => self.line(ctx, l),
            Obj::Spline(s) => self.spline(ctx, s),
            Obj::Text(t) => self.text(ctx, t),
        }
    }
}

/// The geometry of a line object.
#[derive(Debug, Default)]
struct ShapeGeom {
    paths: Vec<(Vec<Point>, bool)>,
    exact: Option<Vec<rustfig_base::geom::Seg>>,
    forward: Option<ArrowSpec>,
    backward: Option<ArrowSpec>,
    poly: bool,
    pie_arc: Option<Vec<Point>>,
}

/// An object's line and fill style, resolved.
#[derive(Debug, Clone, Copy)]
struct Style {
    line: LineKind,
    /// 1/80 inch.
    thickness: i32,
    pen: Rgba,
    fill: Rgb,
    fill_default_or_black: bool,
    fill_white: bool,
    area_fill: i32,
    style_val: f64,
    cap: CapStyle,
    join: JoinStyle,
}

impl Style {
    fn stroke(&self, round_dots: bool) -> Option<super::Stroke> {
        stroke(
            self.thickness,
            self.line,
            self.style_val,
            self.pen,
            self.cap,
            self.join,
            round_dots,
        )
    }
}

/// Fig units (1200 per inch) per unit of the file.
pub fn file_scale(ctx: &Ctx) -> f64 {
    if ctx.ppi.is_finite() && ctx.ppi > 0.0 {
        1200.0 / ctx.ppi
    } else {
        1.0
    }
}

/// The color number as the file gives it: −1 default, 0–31 standard, the
/// file's number for user colors (−1 if unknown).
fn color_number(ctx: &Ctx, c: i32) -> i32 {
    if c < NUM_STD_COLS as i32 {
        return c.max(-1);
    }
    let idx = usize::try_from(c - NUM_STD_COLS as i32).ok();
    idx.and_then(|i| ctx.user_col_indx.get(i)).copied().unwrap_or(-1)
}

/// The RGB of color `c` as the reader numbers it (user colors after the
/// standard ones); default and unknown colors are black.
pub fn color(ctx: &Ctx, c: i32) -> Rgb {
    if (0..NUM_STD_COLS as i32).contains(&c) {
        return STANDARD_COLORS.get(c as usize).copied().unwrap_or(Rgb::BLACK);
    }
    let Some(i) = usize::try_from(c - NUM_STD_COLS as i32).ok() else {
        return Rgb::BLACK;
    };
    // The file's number; the first color defined with it counts.
    let Some(&n) = ctx.user_col_indx.get(i) else {
        return Rgb::BLACK;
    };
    if !(32..=543).contains(&n) {
        return Rgb::BLACK;
    }
    ctx.user_col_indx
        .iter()
        .position(|&m| m == n)
        .and_then(|j| ctx.user_colors.get(j))
        .map_or(Rgb::BLACK, |u| Rgb::new(byte(u.r), byte(u.g), byte(u.b)))
}

fn byte(v: i32) -> u8 {
    v.clamp(0, 255) as u8
}

/// The figure's GIF transparent color (`read.c` keeps its name in
/// `gif_transparent`): a standard color, or a user color the figure
/// defines; none for "none", "default" and "background".
pub fn transparent_color(ctx: &Ctx) -> Option<Rgb> {
    let name = ctx.gif_transparent.as_str();
    if name.is_empty() {
        return None;
    }
    if let Some(i) = FIG_COLOR_NAMES.iter().position(|n| *n == name) {
        return STANDARD_COLORS.get(i).copied();
    }
    ctx.user_colors
        .iter()
        .find(|u| format!("#{:2x}{:2x}{:2x}", u.r, u.g, u.b) == name)
        .map(|u| Rgb::new(byte(u.r), byte(u.g), byte(u.b)))
}

/// The scene of a whole figure as fig2dev reads it: the objects `-D`
/// keeps, deepest first ([`drawing_order`]), and the EPS pictures to embed.
pub fn build(ctx: &mut Ctx, objects: &Compound, text: TextOptions) -> (Scene, BTreeMap<String, EmbeddedEps>) {
    let mut b = Builder::new(ctx, text);
    for (depth, o) in drawing_order(objects) {
        if ctx.depth_filter(depth) {
            b.object(ctx, o);
        }
    }
    (b.scene(), std::mem::take(&mut b.embedded_eps))
}
