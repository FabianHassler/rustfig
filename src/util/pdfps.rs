//! A PDF page as EPS: a PostScript device on `hayro-interpret`, standing in
//! for the `pdftops` step of fig2dev's C code (`readeps.c`).
//!
//! Paths, clips, text (as glyph outlines), images and stencil masks stay
//! vectors or image data. So do the paints PostScript has: tiling patterns
//! (`makepattern`, the cell drawn by its `PaintProc`) and shadings
//! (PostScript Level 3 `shfill` or a shading pattern, the EPS then says
//! `%%LanguageLevel: 3`): axial, radial, function-based and the four mesh
//! kinds, their colors as DeviceRGB. Of transparency, what draws nothing
//! (opacity 0) is left out and images whose alpha is only 0 or 1 become
//! masked images (`ImageType 3`). PostScript has no other transparency, so
//! a page with partial opacity, soft masks or blend modes, a shading with a
//! background or a transfer function, or a pattern cell too large for a
//! PostScript procedure, is drawn as one image instead (`PdfEps::raster`,
//! the caller says so).
//
// Ported from fig2dev dev/readeps.c (`pdftops`: the command's role) (xfig
// licence, see LICENSE-xfig).

use super::pdfpic::{dash_ok, num, GlyphDefs, PdfPicture, MAX_PAGE_IMAGE_PIXELS};
use hayro::hayro_interpret::font::{Glyph, GlyphRun};
use hayro::hayro_interpret::pattern::{Pattern, ShadingPattern, TilingPattern};
use hayro::hayro_interpret::shading::{Shading, ShadingFunction, ShadingType};
use hayro::hayro_interpret::{
    interpret_page, BlendMode, ClipPath, Context, Device, DrawMode, DrawProps, FillRule, Image, ImageData,
    ImageDrawProps, InterpreterCache, InterpreterSettings, Paint, SoftMask, TransformExt,
};
use hayro::kurbo::{Affine, BezPath, Cap, Join, PathEl, Point, Rect};
use smallvec::smallvec;
use std::fmt::Write as _;

/// The length of `/picstr` for rows of `n` bytes: a PostScript string holds at
/// most 65535 bytes (wider images would fail with `limitcheck`); the image
/// operators read the data in pieces of any length.
fn picstr(n: usize) -> usize {
    n.clamp(1, 65535)
}

/// Largest EPS written for one page, in bytes.
const MAX_EPS_BYTES: usize = 256 << 20;
/// Resolution of the image a page falls back to: points to pixels.
const RASTER_SCALE: f64 = 3.0;
/// Largest edge of that image, in pixels.
const RASTER_EDGE: f64 = 4000.0;
/// Samples of the color function of a shading (8 bit RGB each).
const SHADING_SAMPLES: usize = 256;
/// Samples per axis of the color function of a function-based shading.
const FUNCTION_GRID: usize = 64;
/// Largest PostScript array or procedure (the Level 2 implementation
/// limit): mesh data and the tokens of a pattern cell.
const MAX_PS_ARRAY: usize = 65_535;
/// Largest PostScript string, in bytes: an image inside a pattern cell.
const MAX_PS_STRING: usize = 65_535;
/// `Decode` of the mask of a masked image: mask sample 255 (opaque) paints.
const MASK_DECODE: &str = "1 0";

/// A PDF page converted to EPS.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PdfEps {
    /// The PostScript, with `%%BoundingBox: 0 0 width height`.
    pub ps: String,
    /// The bounding box: the page's size in points, rounded up.
    pub width: i32,
    pub height: i32,
    /// The page was drawn as an image (see the module's comment).
    pub raster: bool,
}

fn mat(m: Affine) -> String {
    let c = m.as_coeffs().map(num);
    format!("[{}]", c.join(" "))
}

/// `data` as hex digits, a line break every 78.
fn push_hex(out: &mut String, data: impl Iterator<Item = u8>) {
    let mut col = 0;
    for b in data {
        let _ = write!(out, "{b:02x}");
        col += 2;
        if col >= 78 {
            out.push('\n');
            col = 0;
        }
    }
    out.push('\n');
}

/// A color of `sh`'s color space as 8 bit RGB; `None` for one with
/// transparency or that can't be converted.
fn rgb8(sh: &Shading, comps: &[f32]) -> Option<[u8; 3]> {
    let [r, g, b, a] = sh.color_space.to_rgba(comps, 1.0).components();
    if !(a.is_finite() && r.is_finite() && g.is_finite() && b.is_finite()) || a < 0.999 {
        return None;
    }
    Some([r, g, b].map(|v| (v.clamp(0.0, 1.0) * 255.0).round() as u8))
}

struct PsDevice<'g> {
    out: String,
    /// The output file's shared glyphs (`None`: each drawn in place).
    glyphs: Option<&'g mut GlyphDefs>,
    /// Something the device can't express; the page is drawn as an image.
    unsupported: bool,
    /// A Level 3 operator or resource (`shfill`, shadings, masked images)
    /// was written.
    level3: bool,
    /// Drawing a pattern cell: a `PaintProc` can't read `currentfile`, so
    /// images are inline strings.
    inline: bool,
    /// The open transparency groups, `true` for those with opacity 0
    /// (nothing in them is drawn).
    groups: Vec<bool>,
}

impl<'g> PsDevice<'g> {
    fn new(inline: bool, glyphs: Option<&'g mut GlyphDefs>) -> PsDevice<'g> {
        PsDevice {
            out: String::new(),
            glyphs,
            unsupported: false,
            level3: false,
            inline,
            groups: Vec::new(),
        }
    }

    fn over(&mut self) -> bool {
        self.unsupported || self.out.len() > MAX_EPS_BYTES
    }

    /// Inside a transparency group with opacity 0.
    fn hidden(&self) -> bool {
        self.groups.iter().any(|h| *h)
    }

    fn matrix(&mut self, m: Affine) {
        let _ = writeln!(self.out, "{} concat", mat(m));
    }

    fn path(&mut self, p: &BezPath) {
        path_ops(&mut self.out, p);
    }

    /// Fills a glyph `outline` (in glyph space, `transform` to the page's)
    /// by its shared procedure; `false` when it can't (no shared glyphs, a
    /// paint that is not a colour, a full table).
    fn fill_glyph(&mut self, outline: &BezPath, transform: Affine, paint: &Paint<'_>, rule: FillRule) -> bool {
        if !matches!(paint, Paint::Color(_)) {
            return false;
        }
        if self.over() || self.hidden() || Self::invisible(paint) {
            return true;
        }
        let Some(glyphs) = self.glyphs.as_deref_mut() else {
            return false;
        };
        let mut ops = String::new();
        path_ops(&mut ops, outline);
        let Some(id) = glyphs.id(ops) else {
            return false;
        };
        let start = self.out.len();
        self.out.push_str("gsave\n");
        if !self.set_paint(paint, false) {
            self.out.truncate(start);
            return true;
        }
        self.matrix(transform);
        let fill = if rule == FillRule::EvenOdd { "eofill" } else { "fill" };
        let _ = writeln!(self.out, "RFg{id} {fill}\ngrestore");
        true
    }
}

/// `p` as PostScript path operators, from `newpath`.
fn path_ops(out: &mut String, p: &BezPath) {
    {
        out.push_str("newpath\n");
        let mut cur = (0.0, 0.0);
        for el in p.elements() {
            match *el {
                PathEl::MoveTo(q) => {
                    cur = (q.x, q.y);
                    let _ = writeln!(out, "{} {} moveto", num(q.x), num(q.y));
                }
                PathEl::LineTo(q) => {
                    cur = (q.x, q.y);
                    let _ = writeln!(out, "{} {} lineto", num(q.x), num(q.y));
                }
                PathEl::QuadTo(c, q) => {
                    // the quadratic as the cubic with the same curve
                    let c1 = (cur.0 + 2.0 / 3.0 * (c.x - cur.0), cur.1 + 2.0 / 3.0 * (c.y - cur.1));
                    let c2 = (q.x + 2.0 / 3.0 * (c.x - q.x), q.y + 2.0 / 3.0 * (c.y - q.y));
                    let _ = writeln!(
                        out,
                        "{} {} {} {} {} {} curveto",
                        num(c1.0),
                        num(c1.1),
                        num(c2.0),
                        num(c2.1),
                        num(q.x),
                        num(q.y)
                    );
                    cur = (q.x, q.y);
                }
                PathEl::CurveTo(a, b, q) => {
                    cur = (q.x, q.y);
                    let _ = writeln!(
                        out,
                        "{} {} {} {} {} {} curveto",
                        num(a.x),
                        num(a.y),
                        num(b.x),
                        num(b.y),
                        num(q.x),
                        num(q.y)
                    );
                }
                PathEl::ClosePath => out.push_str("closepath\n"),
            }
        }
    }
}

impl PsDevice<'_> {
    /// `paint` draws nothing (opacity 0, an empty shading).
    fn invisible(paint: &Paint<'_>) -> bool {
        match paint {
            Paint::Color(c) => c.to_rgba().components()[3] <= 0.001,
            Paint::Pattern(p) => match &**p {
                Pattern::Shading(sp) => sp.opacity <= 0.001 || matches!(&*sp.shading.shading_type, ShadingType::Dummy),
                Pattern::Tiling(_) => false,
            },
        }
    }

    /// Sets `paint` for the next fill or stroke (inside a `gsave`, in page
    /// space: before the path's matrix); `false`, with `unsupported` set,
    /// for a paint PostScript can't express.
    fn set_paint(&mut self, paint: &Paint<'_>, stroke: bool) -> bool {
        let ok = match paint {
            Paint::Color(c) => {
                let [r, g, b, a] = c.to_rgba().components();
                if a < 0.999 {
                    false
                } else {
                    let _ = writeln!(
                        self.out,
                        "{} {} {} setrgbcolor",
                        num(r.into()),
                        num(g.into()),
                        num(b.into())
                    );
                    true
                }
            }
            Paint::Pattern(p) => match &**p {
                Pattern::Shading(sp) => self.shading_pattern(sp),
                Pattern::Tiling(tp) => self.tiling_pattern(tp, stroke),
            },
        };
        if !ok {
            self.unsupported = true;
        }
        ok
    }

    /// A shading as a PostScript pattern (`PatternType 2`), for strokes
    /// and stencil masks; fills use `shfill` (`shading_fill`).
    fn shading_pattern(&mut self, sp: &ShadingPattern) -> bool {
        let Some(dict) = shading_ok(sp).then(|| shading_dict(&sp.shading)).flatten() else {
            return false;
        };
        if let Some(clip) = &sp.shading.clip_path {
            // the shading's BBox, in page space
            self.path(clip);
            self.out.push_str("clip\nnewpath\n");
        }
        self.level3 = true;
        let _ = writeln!(
            self.out,
            "<< /PatternType 2 /Shading {dict} >>\n{} makepattern setpattern",
            mat(sp.matrix)
        );
        true
    }

    /// A tiling pattern as a PostScript one: the cell drawn by the
    /// `PaintProc`, its colors fixed (an uncolored pattern's color is part
    /// of the cell, as `hayro-interpret` draws it).
    fn tiling_pattern(&mut self, tp: &TilingPattern<'_>, stroke: bool) -> bool {
        let mut cell = PsDevice::new(true, None);
        if tp.interpret(&mut cell, Affine::IDENTITY, stroke).is_none() {
            return false;
        }
        if cell.unsupported
            || cell.out.len() > MAX_EPS_BYTES / 4
            || cell.out.split_ascii_whitespace().count() > MAX_PS_ARRAY
        {
            return false;
        }
        self.level3 |= cell.level3;
        let b = tp.bbox;
        let _ = writeln!(
            self.out,
            "<< /PatternType 1 /PaintType 1 /TilingType 1 /BBox [{} {} {} {}] /XStep {} /YStep {}\n\
             /PaintProc {{ pop\n{}}} >>\n{} makepattern setpattern",
            num(b.x0),
            num(b.y0),
            num(b.x1),
            num(b.y1),
            num(tp.x_step.into()),
            num(tp.y_step.into()),
            cell.out,
            mat(tp.matrix)
        );
        true
    }

    fn stroke_style(&mut self, s: &hayro::hayro_interpret::StrokeProps) {
        let cap = match s.line_cap {
            Cap::Butt => 0,
            Cap::Round => 1,
            Cap::Square => 2,
        };
        let join = match s.line_join {
            Join::Miter => 0,
            Join::Round => 1,
            Join::Bevel => 2,
        };
        let _ = writeln!(
            self.out,
            "{} setlinewidth {cap} setlinecap {join} setlinejoin {} setmiterlimit",
            num(s.line_width.into()),
            num(s.miter_limit.max(1.0).into())
        );
        if dash_ok(&s.dash_array) {
            let dash: Vec<String> = s.dash_array.iter().map(|d| num((*d).into())).collect();
            let _ = writeln!(self.out, "[{}] {} setdash", dash.join(" "), num(s.dash_offset.into()));
        } else {
            self.out.push_str("[] 0 setdash\n");
        }
    }

    /// Fills and/or strokes `path` (given in the space `transform` maps to
    /// the page's).
    fn paint_path(&mut self, path: &BezPath, transform: Affine, paint: &Paint<'_>, mode: &DrawMode) {
        if matches!(mode, DrawMode::Invisible) || self.over() || self.hidden() || Self::invisible(paint) {
            return;
        }
        if let (Paint::Pattern(p), DrawMode::Fill(rule)) = (paint, mode) {
            if let Pattern::Shading(sp) = &**p {
                self.shading_fill(&(transform * path.clone()), *rule, sp);
                return;
            }
        }
        let start = self.out.len();
        self.out.push_str("gsave\n");
        if !self.set_paint(paint, matches!(mode, DrawMode::Stroke(_))) {
            self.out.truncate(start);
            return;
        }
        self.matrix(transform);
        self.path(path);
        let rule = |r: &FillRule| if *r == FillRule::EvenOdd { "eofill" } else { "fill" };
        match mode {
            DrawMode::Fill(r) => {
                let _ = writeln!(self.out, "{}", rule(r));
            }
            DrawMode::Stroke(s) => {
                self.stroke_style(s);
                self.out.push_str("stroke\n");
            }
            DrawMode::FillAndStroke(r, s) => {
                self.stroke_style(s);
                let _ = writeln!(self.out, "gsave {} grestore stroke", rule(r));
            }
            DrawMode::Invisible => {}
        }
        self.out.push_str("grestore\n");
    }

    /// Fills `path` (in page space) with a shading: the path becomes the
    /// clip and `shfill` paints it; the shading's space is the pattern's
    /// matrix. Anything else sets `unsupported`.
    fn shading_fill(&mut self, path: &BezPath, rule: FillRule, sp: &ShadingPattern) {
        let Some(dict) = shading_ok(sp).then(|| shading_dict(&sp.shading)).flatten() else {
            self.unsupported = true;
            return;
        };
        self.level3 = true;
        self.out.push_str("gsave\n");
        self.path(path);
        self.out.push_str(if rule == FillRule::EvenOdd {
            "eoclip\n"
        } else {
            "clip\n"
        });
        if let Some(clip) = &sp.shading.clip_path {
            // the shading's BBox, in page space
            self.path(clip);
            self.out.push_str("clip\n");
        }
        self.out.push_str("newpath\n");
        self.matrix(sp.matrix);
        let _ = writeln!(self.out, "{dict} shfill\ngrestore");
    }

    fn hex(&mut self, data: impl Iterator<Item = u8>) {
        push_hex(&mut self.out, data);
    }

    /// The source of an image's samples and what follows the image
    /// operator: a procedure reading the file and the samples after the
    /// operator, or (in a pattern cell, whose `PaintProc` can't read the
    /// file) a procedure returning one string; `None`, with `unsupported`
    /// set, when that string would be too long.
    fn image_source(&mut self, data: &[u8]) -> Option<(String, String)> {
        let mut hex = String::new();
        push_hex(&mut hex, data.iter().copied());
        if self.inline {
            if data.len() > MAX_PS_STRING {
                self.unsupported = true;
                return None;
            }
            Some((format!("{{<\n{}>}}", hex), String::new()))
        } else {
            Some(("{currentfile picstr readhexstring pop}".into(), hex))
        }
    }

    /// An image whose pixel `(x, y)` is the unit square at `(x, y)` in the
    /// space `transform` maps to the page's.
    fn image_data(&mut self, transform: Affine, w: u32, h: u32, comps: u32, data: &[u8]) {
        let n = (w as usize).saturating_mul(h as usize);
        if w == 0 || h == 0 || n > MAX_PAGE_IMAGE_PIXELS || data.len() < n.saturating_mul(comps as usize) {
            return;
        }
        let Some((source, samples)) = self.image_source(data) else {
            return;
        };
        let _ = writeln!(self.out, "gsave");
        self.matrix(transform);
        let _ = writeln!(self.out, "/picstr {} string def", picstr(w as usize * comps as usize));
        let op = if comps == 3 { "false 3 colorimage" } else { "image" };
        let _ = writeln!(self.out, "{w} {h} 8 [1 0 0 1 0 0] {source} {op}");
        self.out.push_str(&samples);
        self.out.push_str("grestore\n");
    }

    /// An image with a mask (alpha only 0 or 255): `ImageType 3`, mask and
    /// color samples interleaved per pixel.
    fn masked_image(&mut self, transform: Affine, w: u32, h: u32, comps: u32, data: &[u8], alpha: &[u8]) {
        let (wu, hu, cu) = (w as usize, h as usize, comps as usize);
        if w == 0
            || h == 0
            || wu.saturating_mul(hu) > MAX_PAGE_IMAGE_PIXELS
            || data.len() < wu * hu * cu
            || alpha.len() < wu * hu
        {
            return;
        }
        let mut px = Vec::with_capacity(wu * hu * (cu + 1));
        for (a, c) in alpha.iter().zip(data.chunks_exact(cu)).take(wu * hu) {
            px.push(if *a == 255 { 255 } else { 0 });
            px.extend_from_slice(c);
        }
        let Some((source, samples)) = self.image_source(&px) else {
            return;
        };
        self.level3 = true;
        let (space, decode) = if comps == 3 {
            ("DeviceRGB", "0 1 0 1 0 1")
        } else {
            ("DeviceGray", "0 1")
        };
        let _ = writeln!(self.out, "gsave");
        self.matrix(transform);
        let _ = writeln!(
            self.out,
            "/picstr {} string def\n/{space} setcolorspace\n\
             << /ImageType 3 /InterleaveType 1\n\
             /DataDict << /ImageType 1 /Width {w} /Height {h} /BitsPerComponent 8 /Decode [{decode}] \
             /ImageMatrix [1 0 0 1 0 0] /DataSource {source} >>\n\
             /MaskDict << /ImageType 1 /Width {w} /Height {h} /BitsPerComponent 8 /Decode [{MASK_DECODE}] \
             /ImageMatrix [1 0 0 1 0 0] >> >> image",
            picstr(wu * (cu + 1))
        );
        self.out.push_str(&samples);
        self.out.push_str("grestore\n");
    }
}

/// The shading pattern can be drawn by PostScript (no opacity, transfer
/// function or background).
fn shading_ok(sp: &ShadingPattern) -> bool {
    sp.opacity >= 0.999 && sp.transfer_function.is_none() && sp.shading.background.is_none()
}

/// A Level 3 shading dictionary for `sh`, its colors as DeviceRGB;
/// `None` when a color can't be converted or the data is too large.
fn shading_dict(sh: &Shading) -> Option<String> {
    let mut out = String::new();
    match &*sh.shading_type {
        ShadingType::RadialAxial {
            coords,
            domain,
            function,
            extend,
            axial,
        } => {
            let data = sample_function(function, sh, *domain)?;
            let c = coords.map(|v| num(v.into()));
            let (kind, coords) = if *axial {
                (2, format!("{} {} {} {}", c[0], c[1], c[2], c[3]))
            } else {
                (3, c.join(" "))
            };
            let _ = write!(
                out,
                "<< /ShadingType {kind} /ColorSpace /DeviceRGB /Coords [{coords}] /Domain [0 1] \
                 /Extend [{} {}]\n/Function ",
                extend[0], extend[1]
            );
            push_function(&mut out, [0.0, 1.0], &data);
            out.push_str(" >>");
        }
        ShadingType::FunctionBased {
            domain,
            matrix,
            function,
        } => {
            let n = FUNCTION_GRID;
            let mut data = Vec::with_capacity(n * n * 3);
            let at = |lo: f32, hi: f32, i: usize| lo + (hi - lo) * (i as f32 / (n - 1) as f32);
            for j in 0..n {
                for i in 0..n {
                    let x = at(domain[0], domain[1], i);
                    let y = at(domain[2], domain[3], j);
                    let v = function.eval(&smallvec![x, y])?;
                    data.extend(rgb8(sh, &v)?);
                }
            }
            let d = domain.map(|v| num(v.into())).join(" ");
            let _ = write!(
                out,
                "<< /ShadingType 1 /ColorSpace /DeviceRGB /Domain [{d}] /Matrix {}\n\
                 /Function << /FunctionType 0 /Domain [{d}] /Range [0 1 0 1 0 1] /Size [{n} {n}] \
                 /BitsPerSample 8 /DataSource <",
                mat(*matrix)
            );
            push_hex(&mut out, data.into_iter());
            out.push_str("> >> >>");
        }
        ShadingType::TriangleMesh { triangles, function } => {
            let vertices: Vec<(Point, &[f32])> = triangles
                .iter()
                .flat_map(|t| [&t.p0, &t.p1, &t.p2])
                .map(|v| (v.point, &v.colors[..]))
                .collect();
            let pts: Vec<Point> = vertices.iter().map(|v| v.0).collect();
            let cols: Vec<&[f32]> = vertices.iter().map(|v| v.1).collect();
            mesh(&mut out, sh, 4, function.as_ref(), 1, &pts, &cols)?;
        }
        ShadingType::CoonsPatchMesh { patches, function } => {
            let pts: Vec<Point> = patches.iter().flat_map(|p| p.control_points).collect();
            let cols: Vec<&[f32]> = patches.iter().flat_map(|p| p.colors.iter().map(|c| &c[..])).collect();
            mesh(&mut out, sh, 6, function.as_ref(), 12, &pts, &cols)?;
        }
        ShadingType::TensorProductPatchMesh { patches, function } => {
            let pts: Vec<Point> = patches.iter().flat_map(|p| p.control_points).collect();
            let cols: Vec<&[f32]> = patches.iter().flat_map(|p| p.colors.iter().map(|c| &c[..])).collect();
            mesh(&mut out, sh, 7, function.as_ref(), 16, &pts, &cols)?;
        }
        ShadingType::Dummy => return None,
    }
    Some(out)
}

/// A sampled 1-in, RGB-out function (`FunctionType 0`) over `domain`.
fn push_function(out: &mut String, domain: [f32; 2], data: &[u8]) {
    let _ = write!(
        out,
        "<< /FunctionType 0 /Domain [{} {}] /Range [0 1 0 1 0 1] /Size [{}] /BitsPerSample 8 /DataSource <",
        num(domain[0].into()),
        num(domain[1].into()),
        data.len() / 3
    );
    push_hex(out, data.iter().copied());
    out.push_str("> >>");
}

/// A mesh shading (types 4, 6, 7) with its data as an array: per element
/// (a vertex for type 4, a patch for 6 and 7) the flag 0, `per` points and
/// the colors (one per vertex or patch corner): RGB, or the parameter `t`
/// of a function sampled over the range of `t` in the mesh.
fn mesh(
    out: &mut String,
    sh: &Shading,
    kind: u8,
    function: Option<&ShadingFunction>,
    per: usize,
    pts: &[Point],
    cols: &[&[f32]],
) -> Option<()> {
    let corners = if per == 1 { 1 } else { 4 };
    let elements = pts.len() / per;
    if elements == 0 || cols.len() < elements * corners {
        return None;
    }
    let width = if function.is_some() { 1 } else { 3 };
    if elements * (1 + 2 * per + corners * width) > MAX_PS_ARRAY {
        return None;
    }
    let colors: Vec<String> = match function {
        Some(f) => {
            let ts: Vec<f32> = cols.iter().map(|c| c.first().copied()).collect::<Option<_>>()?;
            let lo = ts.iter().copied().fold(f32::INFINITY, f32::min);
            let hi = ts.iter().copied().fold(f32::NEG_INFINITY, f32::max);
            if !(lo.is_finite() && hi.is_finite()) {
                return None;
            }
            let hi = if hi > lo { hi } else { lo + 1.0 };
            let data = sample_function(f, sh, [lo, hi])?;
            let _ = write!(out, "<< /ShadingType {kind} /ColorSpace /DeviceRGB /Function ");
            push_function(out, [lo, hi], &data);
            ts.iter().map(|t| num((*t).into())).collect()
        }
        None => {
            let _ = write!(out, "<< /ShadingType {kind} /ColorSpace /DeviceRGB");
            cols.iter()
                .map(|c| rgb8(sh, c).map(|v| v.map(|b| num(f64::from(b) / 255.0)).join(" ")))
                .collect::<Option<_>>()?
        }
    };
    out.push_str("\n/DataSource [\n");
    for e in 0..elements {
        out.push('0');
        for p in pts.get(e * per..(e + 1) * per)? {
            let _ = write!(out, " {} {}", num(p.x), num(p.y));
        }
        for c in colors.get(e * corners..(e + 1) * corners)? {
            let _ = write!(out, " {c}");
        }
        out.push('\n');
    }
    out.push_str("] >>");
    Some(())
}

/// The color function of a shading as 8 bit RGB samples over `domain`;
/// `None` when it can't be evaluated or has transparency.
pub(super) fn sample_function(
    function: &ShadingFunction,
    sh: &hayro::hayro_interpret::shading::Shading,
    domain: [f32; 2],
) -> Option<Vec<u8>> {
    let mut data = Vec::with_capacity(SHADING_SAMPLES * 3);
    for i in 0..SHADING_SAMPLES {
        let t = domain[0] + (domain[1] - domain[0]) * (i as f32 / (SHADING_SAMPLES - 1) as f32);
        let out = function.eval(&smallvec![t])?;
        data.extend(rgb8(sh, &out)?);
    }
    Some(data)
}

impl<'a> Device<'a> for PsDevice<'_> {
    fn draw_path(&mut self, path: &BezPath, props: DrawProps<'a>, mode: &DrawMode) {
        if props.soft_mask.is_some() || props.blend_mode != BlendMode::Normal {
            if !self.hidden() {
                self.unsupported = true;
            }
            return;
        }
        self.paint_path(path, props.transform, &props.paint, mode);
    }

    fn push_clip_path(&mut self, clip: &ClipPath) {
        if self.over() {
            return;
        }
        self.out.push_str("gsave\n");
        self.path(&clip.path);
        self.out.push_str(if clip.fill == FillRule::EvenOdd {
            "eoclip\n"
        } else {
            "clip\n"
        });
        self.out.push_str("newpath\n");
    }

    fn push_transparency_group(&mut self, opacity: f32, mask: Option<SoftMask<'a>>, blend: BlendMode) {
        let hidden = opacity <= 0.001;
        if !hidden && !self.hidden() && (opacity < 0.999 || mask.is_some() || blend != BlendMode::Normal) {
            self.unsupported = true;
        }
        self.groups.push(hidden);
    }

    fn draw_glyph_run(&mut self, run: &GlyphRun<'_, 'a>, props: DrawProps<'a>, mode: &DrawMode) {
        if matches!(mode, DrawMode::Invisible) || self.hidden() {
            return;
        }
        if props.soft_mask.is_some() || props.blend_mode != BlendMode::Normal {
            self.unsupported = true;
            return;
        }
        for g in run.glyphs() {
            if self.over() {
                return;
            }
            let gt = g.transform();
            match &**g {
                Glyph::Outline(o) => {
                    let outline = o.outline();
                    match mode {
                        DrawMode::Fill(rule) => {
                            let t = props.transform * gt;
                            if !self.fill_glyph(&outline, t, &props.paint, *rule) {
                                self.paint_path(&outline, t, &props.paint, mode);
                            }
                        }
                        _ => self.paint_path(&(gt * outline), props.transform, &props.paint, mode),
                    }
                }
                Glyph::Type3(t3) => {
                    t3.interpret(self, props.transform, gt, &props.paint);
                }
            }
        }
    }

    fn draw_image(&mut self, image: Image<'a, '_>, props: ImageDrawProps<'a>) {
        if self.over() || self.hidden() {
            return;
        }
        if props.soft_mask.is_some() || props.blend_mode != BlendMode::Normal {
            self.unsupported = true;
            return;
        }
        match image {
            Image::Raster(r) => {
                r.with_rgba(
                    |data, alpha| {
                        let (sx, sy) = data.scale_factors();
                        let t = props.transform * Affine::scale_non_uniform(f64::from(sx), f64::from(sy));
                        let (w, h, comps, px) = match &data {
                            ImageData::Rgb(d) => (d.width, d.height, 3, &d.data),
                            ImageData::Luma(d) => (d.width, d.height, 1, &d.data),
                        };
                        let Some(a) = alpha.filter(|a| a.data.iter().any(|v| *v < 255)) else {
                            self.image_data(t, w, h, comps, px);
                            return;
                        };
                        if a.data.iter().all(|v| *v == 0) {
                            return;
                        }
                        if a.width != w || a.height != h || a.data.iter().any(|v| *v != 0 && *v != 255) {
                            // partial transparency
                            self.unsupported = true;
                            return;
                        }
                        self.masked_image(t, w, h, comps, px, &a.data);
                    },
                    None,
                );
            }
            Image::Stencil(s) => {
                s.with_stencil(
                    |luma, paint| {
                        if Self::invisible(paint) {
                            return;
                        }
                        let (sx, sy) = luma.scale_factors;
                        let t = props.transform * Affine::scale_non_uniform(f64::from(sx), f64::from(sy));
                        let (w, h) = (luma.width as usize, luma.height as usize);
                        if w == 0 || h == 0 || luma.data.len() < w * h {
                            return;
                        }
                        // sample 0 paints: bit 0 where the stencil is 255
                        let row = w.div_ceil(8);
                        let mut bytes = Vec::with_capacity(row * h);
                        for y in 0..h {
                            for bx in 0..row {
                                let mut b = 0xffu8;
                                for k in 0..8 {
                                    let x = bx * 8 + k;
                                    if x < w && luma.data.get(y * w + x) == Some(&255) {
                                        b &= !(0x80 >> k);
                                    }
                                }
                                bytes.push(b);
                            }
                        }
                        let Some((source, samples)) = self.image_source(&bytes) else {
                            return;
                        };
                        let start = self.out.len();
                        self.out.push_str("gsave\n");
                        if !self.set_paint(paint, false) {
                            self.out.truncate(start);
                            return;
                        }
                        self.matrix(t);
                        let _ = writeln!(self.out, "/picstr {} string def", picstr(row));
                        let _ = writeln!(self.out, "{w} {h} false [1 0 0 1 0 0] {source} imagemask");
                        self.out.push_str(&samples);
                        self.out.push_str("grestore\n");
                    },
                    None,
                );
            }
        }
    }

    fn pop_clip(&mut self) {
        if !self.over() {
            self.out.push_str("grestore\n");
        }
    }

    fn pop_transparency_group(&mut self) {
        self.groups.pop();
    }
}

/// The page as EPS (`PdfPicture::to_eps`).
pub(crate) fn to_eps(p: &PdfPicture, glyphs: Option<&mut GlyphDefs>) -> Option<PdfEps> {
    let (w, h) = p.size();
    let (bw, bh) = (w.ceil() as i32, h.ceil() as i32);
    let head = |level3: bool| {
        format!(
            "%!PS-Adobe-3.0 EPSF-3.0\n%%BoundingBox: 0 0 {bw} {bh}\n%%Creator: {}, from a PDF page\n{}%%EndComments\n",
            crate::scene::CREATOR,
            if level3 { "%%LanguageLevel: 3\n" } else { "" }
        )
    };
    let device = p.with_page(|pdf| {
        let page = pdf.pages().get(p.page())?;
        let cache = InterpreterCache::new();
        let initial = page.initial_transform(false);
        let mut ctx = Context::new(
            initial.to_kurbo(),
            Rect::new(0.0, 0.0, w, h),
            &cache,
            page.xref(),
            InterpreterSettings::default(),
        );
        let mark = glyphs.as_deref().map(GlyphDefs::mark);
        let mut dev = PsDevice::new(false, glyphs);
        interpret_page(page, &mut ctx, &mut dev);
        if dev.over() {
            // drawn as an image: its glyphs are not used
            if let (Some(g), Some(m)) = (dev.glyphs.as_deref_mut(), mark) {
                g.rollback(m);
            }
        }
        (!dev.over() || dev.unsupported).then_some((dev.out, dev.unsupported, dev.level3))
    });
    match device {
        Some((body, false, level3)) => Some(PdfEps {
            ps: format!("{}{body}%%EOF\n", head(level3)),
            width: bw,
            height: bh,
            raster: false,
        }),
        _ => raster_eps(p, &head(false), bw, bh),
    }
}

/// The page as one image (over white, as PostScript has no alpha).
fn raster_eps(p: &PdfPicture, head: &str, bw: i32, bh: i32) -> Option<PdfEps> {
    let (w, h) = p.size();
    let s = RASTER_SCALE.min(RASTER_EDGE / w.max(h));
    let img = p.render((w * s).ceil() as u32, (h * s).ceil() as u32)?;
    let mut dev = PsDevice::new(false, None);
    let rgb = img.rgba.as_chunks::<4>().0.iter().flat_map(|px| {
        let a = u16::from(px[3]);
        let over = |c: u8| ((u16::from(c) * a + 255 * (255 - a) + 127) / 255) as u8;
        [over(px[0]), over(px[1]), over(px[2])]
    });
    let _ = writeln!(dev.out, "gsave");
    let _ = writeln!(
        dev.out,
        "[{} 0 0 {} 0 {}] concat",
        num(w / f64::from(img.width)),
        num(-h / f64::from(img.height)),
        num(h)
    );
    let _ = writeln!(dev.out, "/picstr {} string def", picstr(img.width as usize * 3));
    let _ = writeln!(
        dev.out,
        "{} {} 8 [1 0 0 1 0 0] {{currentfile picstr readhexstring pop}} false 3 colorimage",
        img.width, img.height
    );
    dev.hex(rgb);
    dev.out.push_str("grestore\n");
    Some(PdfEps {
        ps: format!("{head}{}%%EOF\n", dev.out),
        width: bw,
        height: bh,
        raster: true,
    })
}

#[cfg(test)]
mod tests {
    use super::super::pdfpic::tests::sample_pdf;
    use super::*;

    #[test]
    fn page_becomes_vector_eps() {
        let p = PdfPicture::open(sample_pdf()).expect("opens");
        let e = to_eps(&p, None).expect("converts");
        assert!(!e.raster);
        assert_eq!((e.width, e.height), (100, 100));
        assert!(e
            .ps
            .starts_with("%!PS-Adobe-3.0 EPSF-3.0\n%%BoundingBox: 0 0 100 100\n"));
        assert!(e.ps.contains("1 0 0 setrgbcolor"));
        assert!(e.ps.contains("lineto") && e.ps.contains("fill"));
        assert!(e.ps.contains("0 0 1 setrgbcolor") && e.ps.contains("stroke"));
    }
}

#[cfg(test)]
mod picstr_tests {
    #[test]
    fn picstr_fits_a_postscript_string() {
        assert_eq!(super::picstr(30_000 * 3), 65535);
        assert_eq!(super::picstr(300), 300);
        assert_eq!(super::picstr(0), 1);
    }
}
