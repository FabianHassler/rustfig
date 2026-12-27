//! What the dxf driver shares with fig2dev's retired `ibmgl` driver (HP-GL/2),
//! from which it was adapted: the pen, pattern and font tables (replaced
//! from files with `-p`, `-l`, `-f`), the line style state and the spline
//! flattening.
//
// Ported from fig2dev dev/genibmgl.c (xfig license, see LICENSE-xfig).

use crate::gendev::{strtod_prefix, Ctx};
use crate::object::{Arrow, Spline, DASH_LINE, DEFAULT, DOTTED_LINE, SOLID_LINE};
use crate::{fprintf, Out};

pub(crate) const FONTS: usize = 35;
pub(crate) const COLORS: usize = 8;
pub(crate) const PATTERNS: i32 = 21;
const THRESHOLD: f64 = 0.05;
/// Subdivision depth beyond which a spline segment is drawn straight
/// (fig2dev has no limit; it only matters for non-finite coordinates).
const MAX_SUBDIVISION: u32 = 64;

/// C's `%.Nf`, with C's spelling of infinities and NaN.
pub(crate) fn cf(x: f64, prec: usize) -> String {
    if x.is_nan() {
        // macOS prints NaN without its sign.
        "nan".to_string()
    } else if x.is_infinite() {
        if x < 0.0 { "-inf" } else { "inf" }.to_string()
    } else {
        format!("{x:.prec$}")
    }
}

/// A `scanf` over the bytes of a file or an option argument.
pub(crate) struct Scan<'a> {
    s: &'a [u8],
    pos: usize,
    /// A conversion failed: `fscanf` stops there, and later calls fail at
    /// the same place.
    pub failed: bool,
}

impl<'a> Scan<'a> {
    pub fn new(s: &'a [u8]) -> Scan<'a> {
        Scan {
            s,
            pos: 0,
            failed: false,
        }
    }

    fn rest(&self) -> &'a [u8] {
        self.s.get(self.pos..).unwrap_or(&[])
    }

    fn skip_ws(&mut self) {
        while self.rest().first().is_some_and(|b| b.is_ascii_whitespace()) {
            self.pos += 1;
        }
    }

    /// `%d`.
    pub fn int(&mut self) -> Option<i32> {
        if self.failed {
            return None;
        }
        self.skip_ws();
        let r = self.rest();
        let mut i = usize::from(matches!(r.first(), Some(b'+' | b'-')));
        let ds = i;
        while r.get(i).is_some_and(u8::is_ascii_digit) {
            i += 1;
        }
        if i == ds {
            self.failed = true;
            return None;
        }
        let v = std::str::from_utf8(r.get(..i).unwrap_or(&[]))
            .ok()
            .and_then(|t| t.parse::<i64>().ok())
            .unwrap_or(0);
        self.pos += i;
        Some(v.clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32)
    }

    /// `%lf`.
    pub fn float(&mut self) -> Option<f64> {
        if self.failed {
            return None;
        }
        self.skip_ws();
        let r = self.rest();
        let text = match std::str::from_utf8(r) {
            Ok(t) => t,
            Err(e) => std::str::from_utf8(r.get(..e.valid_up_to()).unwrap_or(&[])).unwrap_or(""),
        };
        match strtod_prefix(text) {
            Some((v, n)) => {
                self.pos += n;
                Some(v)
            }
            None => {
                self.failed = true;
                None
            }
        }
    }
}

/// Assign `v` if the conversion succeeded (`fscanf` leaves the variable
/// alone otherwise).
fn set<T>(slot: Option<&mut T>, v: Option<T>) {
    if let (Some(slot), Some(v)) = (slot, v) {
        *slot = v;
    }
}

/// The pen, pattern and font tables of genibmgl.c and gendxf.c.
#[derive(Clone, Debug)]
pub(crate) struct Tables {
    pub pen_number: [i32; COLORS + 1],
    pub pen_thickness: [f64; COLORS + 1],
    pub line_type: [i32; PATTERNS as usize],
    pub line_space: [f64; PATTERNS as usize],
    pub fill_type: [i32; PATTERNS as usize],
    pub fill_space: [f64; PATTERNS as usize],
    pub fill_angle: [f64; PATTERNS as usize],
    pub standard: [i32; FONTS + 1],
    pub alternate: [i32; FONTS + 1],
    pub slant: [f64; FONTS + 1],
    pub wide: [f64; FONTS + 1],
    pub high: [f64; FONTS + 1],
}

impl Tables {
    /// The tables with the character sizes `wide` and `high`.
    pub fn new(wide: f64, high: f64) -> Tables {
        let mut slant = [0.0; FONTS + 1];
        for (i, s) in slant.iter_mut().enumerate().take(FONTS - 1) {
            if i % 2 == 1 {
                *s = 10.0;
            }
        }
        Tables {
            pen_number: [1, 2, 3, 4, 5, 6, 7, 8, 1],
            pen_thickness: [0.3; COLORS + 1],
            line_type: [1, 4, 4, 4, 4, 5, 5, 5, 5, 6, 6, 6, 6, -1, -1, -1, -1, -1, -1, -1, -1],
            line_space: [
                0.5, 0.5, 0.5, 0.5, 0.5, 0.5, 0.5, 0.5, 0.5, 0.5, 0.5, 0.5, 0.5, 0.5, 0.5, 0.5, 0.5, 0.5, 0.5, 0.3, 0.3,
            ],
            fill_type: [3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 4, 4, 1, 2],
            fill_space: [0.1; PATTERNS as usize],
            fill_angle: [
                0.0, -45.0, 0.0, 45.0, 90.0, -45.0, 0.0, 45.0, 90.0, -45.0, 0.0, 45.0, 90.0, -45.0, 0.0, 45.0, 90.0,
                0.0, 0.0, 0.0, 0.0,
            ],
            standard: [0; FONTS + 1],
            alternate: [1; FONTS + 1],
            slant,
            wide: [wide; FONTS + 1],
            high: [high; FONTS + 1],
        }
    }

    /// The options that read the tables from files: `-f` (fonts), `-l`
    /// (fill patterns), `-p` (pens). `false` for other options.
    pub fn option(&mut self, ctx: &mut Ctx, opt: char, arg: Option<&str>) -> bool {
        if !matches!(opt, 'f' | 'l' | 'p') {
            return false;
        }
        let name = arg.unwrap_or("");
        let data = match std::fs::read(name) {
            Ok(d) => d,
            Err(_) => {
                // fig2dev then calls fclose(NULL), and crashes.
                ctx.warn(format!("Couldn't open {name}"));
                return true;
            }
        };
        let mut sc = Scan::new(&data);
        match opt {
            'f' => {
                for i in 0..=FONTS {
                    set(self.standard.get_mut(i), sc.int());
                    set(self.alternate.get_mut(i), sc.int());
                    set(self.slant.get_mut(i), sc.float());
                    set(self.wide.get_mut(i), sc.float());
                    set(self.high.get_mut(i), sc.float());
                }
            }
            'l' => {
                for i in 0..PATTERNS as usize {
                    set(self.line_type.get_mut(i), sc.int());
                    set(self.line_space.get_mut(i), sc.float());
                    set(self.fill_type.get_mut(i), sc.int());
                    set(self.fill_space.get_mut(i), sc.float());
                    set(self.fill_angle.get_mut(i), sc.float());
                }
            }
            _ => {
                for i in 0..=COLORS {
                    set(self.pen_number.get_mut(i), sc.int());
                    set(self.pen_thickness.get_mut(i), sc.float());
                }
            }
        }
        true
    }

    /// `FONT(T)`: the font's table index, `FONTS` for others.
    pub fn font(font: i32) -> usize {
        usize::try_from(font).ok().filter(|&f| f < FONTS).unwrap_or(FONTS)
    }
}

/// The current line style (`line_style`, `dash_length`).
#[derive(Clone, Copy, Debug)]
pub(crate) struct LineStyle {
    pub style: i32,
    pub dash_length: f64,
}

impl Default for LineStyle {
    fn default() -> LineStyle {
        LineStyle {
            style: SOLID_LINE,
            dash_length: f64::from(DEFAULT),
        }
    }
}

impl LineStyle {
    /// `set_style`: the `LT` command for `style`, dashes `length` long;
    /// `scale` converts the length to the output's unit.
    pub fn set(&mut self, out: &mut Out, style: i32, length: f64, scale: f64) {
        if style == self.style {
            if (style == DASH_LINE || style == DOTTED_LINE) && self.dash_length != length && length > 0.0 {
                self.dash_length = length;
                let n = if style == DASH_LINE { 2 } else { 1 };
                fprintf!(out, "LT{},{};\n", n, cf(self.dash_length * 2.0 * scale, 4));
            }
            return;
        }
        self.style = style;
        match style {
            SOLID_LINE => out.puts("LT;\n"),
            DASH_LINE | DOTTED_LINE => {
                let n = if style == DASH_LINE { 2 } else { 1 };
                if self.dash_length != length && length > 0.0 {
                    self.dash_length = length;
                }
                if self.dash_length > 0.0 {
                    fprintf!(out, "LT{},{};\n", n, cf(self.dash_length * 2.0 * scale, 4));
                } else {
                    fprintf!(out, "LT{},-1.0;\n", n);
                }
            }
            _ => {}
        }
    }
}

/// How a driver draws the arrowheads of old-style splines.
pub(crate) trait SplineArrow {
    /// `draw_arrow_head` from `(x1, y1)` to `(x2, y2)`, output units.
    fn spline_arrow(&mut self, out: &mut Out, x1: f64, y1: f64, x2: f64, y2: f64, a: &Arrow);
}

fn pa(out: &mut Out, x: f64, y: f64) {
    fprintf!(out, "PA{},{};\n", cf(x, 4), cf(y, 4));
}

/// `bezier_spline`: subdivide a cubic Bézier segment.
#[allow(clippy::too_many_arguments)]
fn bezier_spline(out: &mut Out, a0: f64, b0: f64, a1: f64, b1: f64, a2: f64, b2: f64, a3: f64, b3: f64, depth: u32) {
    let (x0, y0, x3, y3) = (a0, b0, a3, b3);
    let near = (x0 - x3).abs() < THRESHOLD && (y0 - y3).abs() < THRESHOLD;
    if near || depth >= MAX_SUBDIVISION || out.curve_full() || !(x0 - x3).is_finite() || !(y0 - y3).is_finite() {
        pa(out, x3, y3);
        return;
    }
    let (tx, ty) = ((a1 + a2) / 2.0, (b1 + b2) / 2.0);
    let (sx1, sy1) = ((x0 + a1) / 2.0, (y0 + b1) / 2.0);
    let (sx2, sy2) = ((sx1 + tx) / 2.0, (sy1 + ty) / 2.0);
    let (tx2, ty2) = ((a2 + x3) / 2.0, (b2 + y3) / 2.0);
    let (tx1, ty1) = ((tx2 + tx) / 2.0, (ty2 + ty) / 2.0);
    let (xmid, ymid) = ((sx2 + tx1) / 2.0, (sy2 + ty1) / 2.0);
    bezier_spline(out, x0, y0, sx1, sy1, sx2, sy2, xmid, ymid, depth + 1);
    bezier_spline(out, xmid, ymid, tx1, ty1, tx2, ty2, x3, y3, depth + 1);
}

/// `quadratic_spline`: subdivide a quadratic B-spline segment.
#[allow(clippy::too_many_arguments)]
fn quadratic_spline(out: &mut Out, a1: f64, b1: f64, a2: f64, b2: f64, a3: f64, b3: f64, a4: f64, b4: f64, depth: u32) {
    let (x1, y1, x4, y4) = (a1, b1, a4, b4);
    let (xmid, ymid) = ((a2 + a3) / 2.0, (b2 + b3) / 2.0);
    let stop = depth >= MAX_SUBDIVISION || out.curve_full() || !(x1 - x4).is_finite() || !(y1 - y4).is_finite();
    if stop || ((x1 - xmid).abs() < THRESHOLD && (y1 - ymid).abs() < THRESHOLD) {
        pa(out, xmid, ymid);
    } else {
        quadratic_spline(
            out,
            x1,
            y1,
            (x1 + a2) / 2.0,
            (y1 + b2) / 2.0,
            fma(3.0, a2, a3) / 4.0,
            fma(3.0, b2, b3) / 4.0,
            xmid,
            ymid,
            depth + 1,
        );
    }
    if stop || ((xmid - x4).abs() < THRESHOLD && (ymid - y4).abs() < THRESHOLD) {
        pa(out, x4, y4);
    } else {
        quadratic_spline(
            out,
            xmid,
            ymid,
            fma(3.0, a3, a2) / 4.0,
            fma(3.0, b3, b2) / 4.0,
            (a3 + x4) / 2.0,
            (b3 + y4) / 2.0,
            x4,
            y4,
            depth + 1,
        );
    }
}

/// `gen*_itp_spline`: an interpolated spline as Bézier segments between
/// its points; `sx`, `sy` convert Fig coordinates to output units.
pub(crate) fn itp_spline(
    dev: &mut dyn SplineArrow,
    out: &mut Out,
    s: &Spline,
    sx: &dyn Fn(f64) -> f64,
    sy: &dyn Fn(f64) -> f64,
) {
    let (Some(p1), Some(c1)) = (s.points.first(), s.controls.first()) else {
        return;
    };
    out.curve_start();
    let (mut x2, mut y2) = (sx(f64::from(p1.x)), sy(f64::from(p1.y)));
    if s.thickness != 0 {
        if let Some(a) = &s.back_arrow {
            dev.spline_arrow(out, sx(c1.rx), sy(c1.ry), x2, y2, a);
        }
    }
    fprintf!(out, "PA{},{};PD;\n", cf(x2, 4), cf(y2, 4));
    let mut cp1 = *c1;
    for (p2, cp2) in s.points.iter().zip(s.controls.iter()).skip(1) {
        let (x1, y1) = (x2, y2);
        x2 = sx(f64::from(p2.x));
        y2 = sy(f64::from(p2.y));
        bezier_spline(out, x1, y1, sx(cp1.rx), sy(cp1.ry), sx(cp2.lx), sy(cp2.ly), x2, y2, 0);
        cp1 = *cp2;
    }
    out.puts("PU;\n");
    if s.thickness != 0 {
        if let Some(a) = &s.for_arrow {
            dev.spline_arrow(out, sx(cp1.lx), sy(cp1.ly), x2, y2, a);
        }
    }
}

/// `gen*_ctl_spline`: an approximated (B-)spline.
pub(crate) fn ctl_spline(
    dev: &mut dyn SplineArrow,
    out: &mut Out,
    s: &Spline,
    sx: &dyn Fn(f64) -> f64,
    sy: &dyn Fn(f64) -> f64,
) {
    let (Some(p0), Some(p1)) = (s.points.first(), s.points.get(1)) else {
        return;
    };
    let (mut x1, mut y1) = (sx(f64::from(p0.x)), sy(f64::from(p0.y)));
    let (mut x2, mut y2) = (sx(f64::from(p1.x)), sy(f64::from(p1.y)));
    out.curve_start();
    let (mut cx1, mut cy1) = ((x1 + x2) / 2.0, (y1 + y2) / 2.0);
    let (mut cx2, mut cy2) = (fma(3.0, x2, x1) / 4.0, fma(3.0, y2, y1) / 4.0);
    if s.closed_spline() {
        fprintf!(out, "PA{},{};PD;\n ", cf(cx1, 4), cf(cy1, 4));
    } else {
        if s.thickness != 0 {
            if let Some(a) = &s.back_arrow {
                dev.spline_arrow(out, cx1, cy1, x1, y1, a);
            }
        }
        fprintf!(out, "PA{},{};PD{},{};\n", cf(x1, 4), cf(y1, 4), cf(cx1, 4), cf(cy1, 4));
    }
    for p in s.points.iter().skip(2) {
        (x1, y1) = (x2, y2);
        x2 = sx(f64::from(p.x));
        y2 = sy(f64::from(p.y));
        let (cx3, cy3) = (fma(3.0, x1, x2) / 4.0, fma(3.0, y1, y2) / 4.0);
        let (cx4, cy4) = ((x1 + x2) / 2.0, (y1 + y2) / 2.0);
        quadratic_spline(out, cx1, cy1, cx2, cy2, cx3, cy3, cx4, cy4, 0);
        (cx1, cy1) = (cx4, cy4);
        (cx2, cy2) = (fma(3.0, x2, x1) / 4.0, fma(3.0, y2, y1) / 4.0);
    }
    (x1, y1) = (x2, y2);
    x2 = sx(f64::from(p1.x));
    y2 = sy(f64::from(p1.y));
    let (cx3, cy3) = (fma(3.0, x1, x2) / 4.0, fma(3.0, y1, y2) / 4.0);
    let (cx4, cy4) = ((x1 + x2) / 2.0, (y1 + y2) / 2.0);
    if s.closed_spline() {
        quadratic_spline(out, cx1, cy1, cx2, cy2, cx3, cy3, cx4, cy4, 0);
        out.puts("PU;\n");
    } else {
        fprintf!(out, "PA{},{};PU;\n", cf(x1, 4), cf(y1, 4));
        if s.thickness != 0 {
            if let Some(a) = &s.for_arrow {
                dev.spline_arrow(out, cx1, cy1, x1, y1, a);
            }
        }
    }
}

/// `a * b + c` as fig2dev's build computes it: Apple clang contracts it
/// into a fused multiply-add (`-ffp-contract=on`).
fn fma(a: f64, b: f64, c: f64) -> f64 {
    a.mul_add(b, c)
}
