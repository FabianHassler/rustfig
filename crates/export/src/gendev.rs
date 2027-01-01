//! The driver interface (`struct driver`), fig2dev's global state (`Ctx`),
//! its general options (`get_args`), and its main flow after reading:
//! bounds, `-Z`, the metric correction, and the objects handed to the
//! driver deepest first (`gendev_objects`).
//
// Ported from fig2dev fig2dev.c, fig2dev.h and drivers.h (xfig license, see
// LICENSE-xfig).

use crate::object::{Arc, Compound, Ellipse, Line, Spline, Text, NUMPATTERNS};
use crate::Out;

pub const DEFAULT_FONT_SIZE: f64 = 11.0;
pub const NUM_STD_COLS: usize = 32;
pub const MAX_USR_COLS: usize = 512;
/// Synchronized with `arrow_shapes[]` in bound.c.
pub const NUMARROWS: usize = 30;
pub const PROG: &str = "fig2dev";
/// fig2dev's version, which some drivers write into their output.
pub const PACKAGE_VERSION: &str = "3.2.9a";
/// At most this many `-D` ranges (`NUMDEPTHS`).
const NUMDEPTHS: usize = 100;

/// A color with 16-bit channels (`RGB`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Rgb {
    pub red: u16,
    pub green: u16,
    pub blue: u16,
}

/// A user color from the file (`User_color`): number `c`, 8-bit channels.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct UserColor {
    pub c: i32,
    pub r: i32,
    pub g: i32,
    pub b: i32,
}

/// Paper sizes in points (`paperdef[]`): figbase's, shared with RustFig.
pub use rustfig_base::paper::PAPERDEF;

/// The hex name (`#rrggbb`) of standard Fig color `i` (C's
/// `Fig_color_names`, from rustfig-base's table).
pub fn std_color_hex(i: usize) -> Option<String> {
    rustfig_base::color::STANDARD_COLORS.get(i).map(|c| c.to_hex())
}

/// The standard Fig color whose hex name is `name` (compared as C does,
/// lower case).
pub fn std_color_index(name: &str) -> Option<usize> {
    rustfig_base::color::STANDARD_COLORS
        .iter()
        .position(|c| c.to_hex() == name)
}

/// `-D`: keep (`+`) or drop (`-`) the listed depths and ranges.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DepthOpts {
    pub op: char,
    /// `(d1, d2)`; `d2 < 0` for a single depth.
    pub ranges: Vec<(i32, i32)>,
    /// The values given by every `-D` so far (`depth_index`).
    pub index: usize,
}

/// fig2dev's global state (fig2dev.h, read.c): set by the options and the
/// reader, read and partly changed by the drivers.
#[derive(Clone, Debug)]
pub struct Ctx {
    /// Input and output file names (`from`, `to`); `None` for stdin/stdout.
    pub from: Option<String>,
    pub to: Option<String>,
    /// The output is stdout and it can't seek (a pipe or a terminal):
    /// the EMF driver can't rewrite its header (set by the program).
    pub output_unseekable: bool,
    /// `-n`: the name some drivers put into their output.
    pub name: Option<String>,
    pub font_size: f64,
    pub mag: f64,
    pub fontmag: f64,
    /// The file's resolution (e.g. 1200).
    pub ppi: f64,
    /// Bounds of the figure, set before `start` (`llx`, `lly`, `urx`, `ury`).
    pub llx: i32,
    pub lly: i32,
    pub urx: i32,
    pub ury: i32,
    pub landscape: bool,
    pub center: bool,
    pub multi_page: bool,
    pub overlap: bool,
    pub orientspec: bool,
    pub centerspec: bool,
    pub magspec: bool,
    pub transspec: bool,
    pub paperspec: bool,
    pub boundingboxspec: bool,
    /// `-K`.
    pub adjust_boundingbox: bool,
    pub multispec: bool,
    pub metric: bool,
    /// `-N`.
    pub grayonly: bool,
    /// `-g` given.
    pub bgspec: bool,
    pub gif_transparent: String,
    /// The transparent color's number as the header gives it (`-2` none,
    /// `-1` background), which `gif_transparent` cannot say. Not in fig2dev.
    pub header_transparent: i32,
    pub papersize: String,
    pub boundingbox: String,
    /// The language (`-L`).
    pub lang: String,
    /// `-E`: `None`, or "UTF-8", "ISO-8859-1", "ISO-8859-2", or another name.
    pub input_encoding: Option<String>,
    /// The reader reads for an editor, as xfig does, not for the drivers:
    /// Fig 3.2 X-splines stay splines with their shape factors (the drivers
    /// need them as lines, [`crate::trans_spline::splines_to_lines`]), and a
    /// text keeps its leading blanks beyond the one that separates it from
    /// the fields (fig2dev's `sscanf` drops them all). Not in fig2dev.
    pub editing: bool,
    /// The reader leaves Fig 3.2 X-splines as splines (with their shape
    /// factors) and the bounds count them as the curve they draw, for a
    /// driver that draws splines itself ([`Driver::keeps_splines`]; set it
    /// before reading, or before [`crate::trans_spline::splines_to_lines`]).
    /// Unlike `editing` it changes nothing else. Not in fig2dev.
    pub keep_splines: bool,
    /// The figure's own bounds (llx, lly, urx, ury, Fig units), used instead
    /// of the objects' bounds: a program that gives a figure a fixed export
    /// box sets it (RustFig's bounding box). Not in fig2dev; the fig2dev
    /// program never sets it.
    pub user_bounds: Option<(i32, i32, i32, i32)>,
    /// Whether texts need a conversion to UTF-8 (`util::textconvert`).
    pub text_conv: crate::util::textconvert::ConvState,
    /// `-g`.
    pub background: Rgb,
    /// Grid spacings: as given (in `mult` units), then in Fig units.
    pub grid_minor_spacing: f32,
    pub grid_major_spacing: f32,
    /// Multiplier of the `-G` unit to inches.
    pub grid_mult: f32,
    /// Converts line thickness from screen resolution (set by the reader).
    pub thick_scale: f32,
    pub user_colors: Vec<UserColor>,
    /// `user_col_indx[i]`: the file's color number of `user_colors[i]`
    /// (objects use `NUM_STD_COLS + i`, as in fig2dev).
    pub user_col_indx: Vec<i32>,
    pub v2_flag: bool,
    pub v21_flag: bool,
    pub v30_flag: bool,
    pub v32_flag: bool,
    pub pats_used: bool,
    pub pattern_used: [bool; NUMPATTERNS as usize],
    pub std_color_used: [bool; NUM_STD_COLS],
    pub arrows_used: bool,
    pub arrow_used: [bool; NUMARROWS],
    pub depths: Option<DepthOpts>,
    /// `-Z`: 0 none, 1 the larger dimension, 2 width, 3 height.
    pub maxdimspec: i32,
    pub max_dimension: f64,
    /// Lines fig2dev writes on stderr, in order.
    pub messages: Vec<String>,
    /// The last message had no newline in C (`warn_partial`): the next one continues its line.
    pub partial_line: bool,
    /// The directory relative picture names are resolved against when
    /// the figure doesn't come from a file. The reader already prefixes
    /// relative names with the directory of `from` (as read.c does), so
    /// leave this `None` when `from` is set.
    pub dir: Option<std::path::PathBuf>,
    /// creationdate.c's `static struct tm`: the time is read once, and a
    /// bad `SOURCE_DATE_EPOCH` is reported once, per conversion.
    pub creation_cache: Option<Option<crate::util::creationdate::DateTime>>,
    /// Typesets special (LaTeX) texts for the scene languages; set by a
    /// program that can run TeX (see [`crate::scene::typeset`]).
    pub typesetter: Option<std::sync::Arc<dyn crate::scene::typeset::TextTypesetter>>,
    /// Picture files the program holds (a packed figure's pictures, those
    /// a browser gave it), by the name the figure gives them: found before
    /// any file on disk. Not in fig2dev.
    pub pictures: std::collections::HashMap<String, std::sync::Arc<Vec<u8>>>,
}

impl Default for Ctx {
    fn default() -> Ctx {
        Ctx {
            from: None,
            to: None,
            output_unseekable: false,
            name: None,
            font_size: 0.0,
            mag: 1.0,
            fontmag: 1.0,
            ppi: 1200.0,
            llx: 0,
            lly: 0,
            urx: 0,
            ury: 0,
            landscape: false,
            center: false,
            multi_page: false,
            overlap: false,
            orientspec: false,
            centerspec: false,
            magspec: false,
            transspec: false,
            paperspec: false,
            boundingboxspec: false,
            adjust_boundingbox: false,
            multispec: false,
            metric: false,
            grayonly: false,
            bgspec: false,
            gif_transparent: String::new(),
            header_transparent: -2,
            papersize: String::new(),
            boundingbox: String::new(),
            lang: String::new(),
            input_encoding: None,
            editing: false,
            keep_splines: false,
            user_bounds: None,
            text_conv: Default::default(),
            background: Rgb::default(),
            grid_minor_spacing: 0.0,
            grid_major_spacing: 0.0,
            grid_mult: 0.0,
            thick_scale: 1.0,
            user_colors: Vec::new(),
            user_col_indx: Vec::new(),
            v2_flag: false,
            v21_flag: false,
            v30_flag: false,
            v32_flag: false,
            pats_used: false,
            pattern_used: [false; NUMPATTERNS as usize],
            std_color_used: [false; NUM_STD_COLS],
            arrows_used: false,
            arrow_used: [false; NUMARROWS],
            depths: None,
            maxdimspec: 0,
            max_dimension: 0.0,
            messages: Vec::new(),
            partial_line: false,
            dir: None,
            creation_cache: None,
            typesetter: None,
            pictures: std::collections::HashMap::new(),
        }
    }
}

impl Ctx {
    /// The context of a figure built in memory (not read from a file), as
    /// the reader leaves it for a Fig 3.2 file of resolution `ppi`:
    /// `thick_scale` (thicknesses and arrowhead thicknesses in the objects
    /// are in file units times it), `metric`, and the user colors
    /// `(file number, r, g, b)` in definition order (objects use
    /// `NUM_STD_COLS` + the index in this list). Everything else is as
    /// [`Ctx::default`]; set the header values (`landscape`, `center`,
    /// `papersize`, `mag`, `fontmag`, `multi_page`, `gif_transparent`) and
    /// the options afterwards. At most [`MAX_USR_COLS`] colors are taken.
    pub fn for_figure(ppi: f64, metric: bool, colors: &[(i32, u8, u8, u8)]) -> Ctx {
        let ppi = if ppi > 1.0 && ppi.is_finite() { ppi } else { 1200.0 };
        let mut ctx = Ctx {
            ppi,
            thick_scale: (ppi / 80.0) as f32,
            metric,
            v2_flag: true,
            v21_flag: true,
            v30_flag: true,
            v32_flag: true,
            ..Ctx::default()
        };
        for (i, &(number, r, g, b)) in colors.iter().take(MAX_USR_COLS).enumerate() {
            ctx.user_colors.push(UserColor {
                c: NUM_STD_COLS as i32 + i as i32,
                r: i32::from(r),
                g: i32::from(g),
                b: i32::from(b),
            });
            ctx.user_col_indx.push(number);
        }
        ctx
    }

    /// A message on stderr (`fprintf(stderr, …)`, `put_msg`).
    pub fn warn(&mut self, msg: impl Into<String>) {
        let msg = msg.into();
        if self.partial_line {
            self.partial_line = false;
            if let Some(last) = self.messages.last_mut() {
                last.push_str(&msg);
                return;
            }
        }
        self.messages.push(msg);
    }

    /// A message C writes without a trailing newline: the next message
    /// lands on the same line.
    pub fn warn_partial(&mut self, msg: impl Into<String>) {
        self.warn(msg);
        self.partial_line = true;
    }

    /// `depth_filter`: whether objects at `depth` are drawn.
    pub fn depth_filter(&self, depth: i32) -> bool {
        let Some(d) = &self.depths else {
            return true;
        };
        if d.ranges.is_empty() {
            return true;
        }
        for &(d1, d2) in &d.ranges {
            let hit = if d2 >= 0 {
                depth >= d1 && depth <= d2
            } else {
                d1 == depth
            };
            if hit {
                return d.op == '+';
            }
        }
        d.op == '-'
    }

    /// fig2dev's general options (the first switch of `get_args`). Returns
    /// `Ok(true)` when the option is fully handled, `Ok(false)` when it
    /// goes on to the driver too (`-G`, `-L` and the driver's own).
    /// `-h`, `-V` and `-L`'s language lookup are the caller's.
    pub fn general_option(&mut self, c: char, arg: Option<&str>) -> Result<bool, String> {
        let a = arg.unwrap_or("");
        match c {
            'D' => {
                self.depths.get_or_insert_with(DepthOpts::default).add(a)?;
                Ok(true)
            }
            'E' => {
                self.input_encoding = Some(
                    match a {
                        "0" | "utf8" | "UTF8" | "utf-8" => "UTF-8",
                        "1" => "ISO-8859-1",
                        "2" => "ISO-8859-2",
                        other => other,
                    }
                    .to_string(),
                );
                Ok(true)
            }
            'K' => {
                self.adjust_boundingbox = true;
                Ok(true)
            }
            'G' => {
                self.grid_option(a);
                Ok(false)
            }
            'L' => {
                self.lang = a.chars().take(11).collect();
                Ok(false)
            }
            'm' => {
                // C takes any atof value; 0, negative, NaN and infinity make
                // every driver divide by zero or print "inf", so they are
                // refused like an unparsable -Z (the figure keeps its scale).
                let v = atof(a);
                let inf_nan = a
                    .trim_start()
                    .trim_start_matches(['+', '-'])
                    .get(..3)
                    .is_some_and(|w| w.eq_ignore_ascii_case("inf") || w.eq_ignore_ascii_case("nan"));
                if inf_nan || !v.is_finite() || v <= 0.0 || v > MAX_MAGNIFICATION {
                    self.warn(format!("Unable to parse magnification (-m {a})"));
                } else {
                    self.mag = v;
                    self.fontmag = v;
                    self.magspec = true;
                }
                Ok(true)
            }
            's' => {
                self.font_size = atof(a);
                if self.font_size <= 0.0 || !self.font_size.is_finite() {
                    self.font_size = DEFAULT_FONT_SIZE;
                }
                Ok(true)
            }
            'Z' => {
                let height = a.ends_with('h') || a.starts_with(':');
                let num = a.strip_prefix(':').unwrap_or(a);
                if height {
                    self.maxdimspec = 3;
                } else {
                    self.maxdimspec = if a.ends_with('w') || a.ends_with(':') { 2 } else { 1 };
                }
                // strtod: no number is 0 without an error; infinity, NaN
                // and overflow (ERANGE) are errors. The message has no
                // newline in fig2dev.
                let t = num.trim_start();
                let t = t.strip_prefix(['+', '-']).unwrap_or(t);
                let inf_nan = t
                    .get(..3)
                    .is_some_and(|w| w.eq_ignore_ascii_case("inf") || w.eq_ignore_ascii_case("nan"));
                let v = atof(num);
                if inf_nan || !v.is_finite() || v <= 0.0 || v > MAX_MAGNIFICATION {
                    self.warn(format!("Unable to parse dimension specification (-Z {a})"));
                    self.maxdimspec = 0;
                } else {
                    self.max_dimension = v;
                }
                Ok(true)
            }
            _ => Ok(false),
        }
    }

    /// `-G minor[:major][unit]`.
    fn grid_option(&mut self, a: &str) {
        let usage = "Can't parse grid spec. Format is -G [minor_tick][:major_tick]unit e.g. -G .5:2cm or -G 1/16:1/2in\nAllowable units are: 'i', 'in', 'ft', 'feet', 'c', 'cm', 'mm', 'm'.  Ignoring grid.";
        // Parses one spacing into `slot`; the unit text after it.
        let one = |this: &mut Ctx, s: &'_ str, minor: bool| -> String {
            match parse_gridspec(s) {
                GridSpec::Value(v, n) => {
                    if minor {
                        this.grid_minor_spacing = v;
                    } else {
                        this.grid_major_spacing = v;
                    }
                    s.get(n..).unwrap_or("").to_string()
                }
                GridSpec::Rejected(n) => s.get(n..).unwrap_or("").to_string(),
                GridSpec::Bad => {
                    this.warn(usage);
                    String::new()
                }
            }
        };
        let rest = if let Some((minor, major)) = a.split_once(':') {
            if !minor.is_empty() {
                one(self, minor, true);
            }
            one(self, major, false)
        } else {
            one(self, a, true)
        };
        let rest = rest.as_str();
        // C's `mult` is static: "inch" passes the unit check but is never
        // assigned (the test repeats "in"), a bad unit leaves it alone.
        match rest {
            "" => self.grid_mult = 1.0,
            "i" | "in" => self.grid_mult = 1.0,
            "inch" => {}
            "f" | "ft" | "feet" => self.grid_mult = 12.0,
            "c" | "cm" => self.grid_mult = 1.0 / 2.54,
            "mm" => self.grid_mult = 1.0 / 25.4,
            "m" => self.grid_mult = 1.0 / 0.0254,
            _ => {
                self.warn(usage);
                self.grid_major_spacing = 0.0;
                self.grid_minor_spacing = 0.0;
            }
        }
    }

    /// The RGB of color number `c` (0..31 standard, then user colors),
    /// 8-bit channels; `None` for DEFAULT and unknown numbers.
    pub fn color_rgb(&self, c: i32) -> Option<(u8, u8, u8)> {
        if (0..NUM_STD_COLS as i32).contains(&c) {
            let c = rustfig_base::color::STANDARD_COLORS.get(c as usize)?;
            return Some((c.r, c.g, c.b));
        }
        let u = self.user_colors.iter().find(|u| u.c == c)?;
        Some((
            u.r.clamp(0, 255) as u8,
            u.g.clamp(0, 255) as u8,
            u.b.clamp(0, 255) as u8,
        ))
    }
}

/// Largest magnification (-m) and size (-Z) accepted: more only overflows the drivers.
pub const MAX_MAGNIFICATION: f64 = 10000.0;

/// `atof`: the longest numeric prefix, 0 if none.
pub fn atof(s: &str) -> f64 {
    strtod(s).unwrap_or(0.0)
}

/// `strtod` without the end pointer: the longest prefix that is a number.
pub fn strtod(s: &str) -> Option<f64> {
    strtod_prefix(s).map(|(v, _)| v)
}

/// `strtod`: the value and the number of bytes it used.
pub fn strtod_prefix(s: &str) -> Option<(f64, usize)> {
    let t = s.trim_start();
    let skip = s.len() - t.len();
    let b = t.as_bytes();
    let mut i = 0;
    if matches!(b.first(), Some(b'+') | Some(b'-')) {
        i += 1;
    }
    let digits_start = i;
    while b.get(i).is_some_and(u8::is_ascii_digit) {
        i += 1;
    }
    if b.get(i) == Some(&b'.') {
        i += 1;
        while b.get(i).is_some_and(u8::is_ascii_digit) {
            i += 1;
        }
    }
    if i == digits_start || (i == digits_start + 1 && b.get(digits_start) == Some(&b'.')) {
        return None;
    }
    if matches!(b.get(i), Some(b'e') | Some(b'E')) {
        let mut j = i + 1;
        if matches!(b.get(j), Some(b'+') | Some(b'-')) {
            j += 1;
        }
        if b.get(j).is_some_and(u8::is_ascii_digit) {
            while b.get(j).is_some_and(u8::is_ascii_digit) {
                j += 1;
            }
            i = j;
        }
    }
    t.get(..i)?.parse::<f64>().ok().map(|v| (v, skip + i))
}

/// What `parse_gridspec` made of one spacing.
enum GridSpec {
    /// The spacing and the bytes used.
    Value(f32, usize),
    /// Read, but zero or negative: no message, the spacing stays.
    Rejected(usize),
    /// Not a number (C prints the usage).
    Bad,
}

/// `parse_gridspec`: `numer/denom` or a number.
fn parse_gridspec(s: &str) -> GridSpec {
    let Some((v, n)) = strtod_prefix(s) else {
        return GridSpec::Bad;
    };
    if let Some(after) = s.get(n..).and_then(|r| r.strip_prefix('/')) {
        if let Some((d, m)) = strtod_prefix(after) {
            if v < 0.0 || d <= 0.0 {
                return GridSpec::Rejected(n + 1 + m);
            }
            return GridSpec::Value((v / d) as f32, n + 1 + m);
        }
    }
    if v > 0.0 {
        GridSpec::Value(v as f32, n)
    } else {
        GridSpec::Rejected(n)
    }
}

const DEPTH_USAGE: &str = "fig2dev: help for -D option:
  -D +rangelist  means keep only depths in rangelist.
  -D -rangelist  means keep all depths but those in rangelist.
  Rangelist can be a list of numbers or ranges of numbers, e.g.:
    10,40,55,60:70,99";

/// `depth_option`: `+list` or `-list` of depths and `d1:d2` ranges.
pub fn depth_option(s: &str) -> Result<DepthOpts, String> {
    let mut d = DepthOpts::default();
    d.add(s)?;
    Ok(d)
}

impl DepthOpts {
    /// `depth_option` for one more `-D`: as in fig2dev, its values fill
    /// the slots from the first one again while the count (`depth_index`)
    /// goes on, and all of them together may not reach `NUMDEPTHS`.
    /// Something that isn't a number or a delimiter makes no progress, so
    /// fig2dev fills every slot with it and stops with "Too many -D
    /// values!".
    pub fn add(&mut self, s: &str) -> Result<(), String> {
        let mut chars = s.chars();
        self.op = match chars.next() {
            Some(c @ ('+' | '-')) => c,
            _ => return Err(DEPTH_USAGE.into()),
        };
        let mut rest = chars.as_str();
        let mut slot = 0;
        while self.index < NUMDEPTHS && !rest.is_empty() {
            rest = rest.strip_prefix(',').unwrap_or(rest);
            let (d1, n) = strtol(rest);
            if d1 < 0 {
                return Err(DEPTH_USAGE.into());
            }
            rest = rest.get(n..).unwrap_or("");
            let mut d2 = -1;
            if let Some(r) = rest.strip_prefix(':') {
                let (v, n) = strtol(r);
                if v < d1 {
                    return Err(DEPTH_USAGE.into());
                }
                d2 = v;
                rest = r.get(n..).unwrap_or("");
            } else if let Some(r) = rest.strip_prefix(',') {
                rest = r;
            }
            match self.ranges.get_mut(slot) {
                Some(r) => *r = (d1, d2),
                None => self.ranges.push((d1, d2)),
            }
            slot += 1;
            self.index += 1;
        }
        if self.index >= NUMDEPTHS {
            return Err(format!("{PROG}: Too many -D values!"));
        }
        Ok(())
    }
}

/// `strtol(s, &end, 10)`: the value (0 if none) and the bytes used.
pub fn strtol(s: &str) -> (i32, usize) {
    let b = s.as_bytes();
    let mut i = 0;
    while b.get(i).is_some_and(|c| c.is_ascii_whitespace()) {
        i += 1;
    }
    let start = i;
    if matches!(b.get(i), Some(b'+') | Some(b'-')) {
        i += 1;
    }
    let ds = i;
    while b.get(i).is_some_and(u8::is_ascii_digit) {
        i += 1;
    }
    if i == ds {
        return (0, 0);
    }
    let v = s.get(start..i).and_then(|t| t.parse::<i64>().ok()).unwrap_or(0);
    (v.clamp(i32::MIN as i64, i32::MAX as i64) as i32, i)
}

/// A fig2dev driver (`struct driver`). Each method gets fig2dev's global
/// state and the output; `Err` is fig2dev's `exit(1)` with that message.
pub trait Driver {
    /// A driver-specific option (`-L` and `-G` come here too).
    fn option(&mut self, ctx: &mut Ctx, opt: char, arg: Option<&str>) -> Result<(), String>;
    /// The header.
    fn start(&mut self, ctx: &mut Ctx, out: &mut Out, objects: &Compound) -> Result<(), String>;
    /// The grid (`-G`), spacings in Fig units; most drivers draw none.
    fn grid(&mut self, _ctx: &mut Ctx, _out: &mut Out, _major: f32, _minor: f32) -> Result<(), String> {
        Ok(())
    }
    fn arc(&mut self, ctx: &mut Ctx, out: &mut Out, a: &Arc) -> Result<(), String>;
    fn ellipse(&mut self, ctx: &mut Ctx, out: &mut Out, e: &Ellipse) -> Result<(), String>;
    fn line(&mut self, ctx: &mut Ctx, out: &mut Out, l: &Line) -> Result<(), String>;
    fn spline(&mut self, ctx: &mut Ctx, out: &mut Out, s: &Spline) -> Result<(), String>;
    fn text(&mut self, ctx: &mut Ctx, out: &mut Out, t: &Text) -> Result<(), String>;
    /// The trailer; returns the exit status.
    fn end(&mut self, ctx: &mut Ctx, out: &mut Out) -> Result<i32, String>;
    /// Whether texts count in the bounding box (`INCLUDE_TEXT`).
    fn text_include(&self) -> bool;
    /// Whether the driver draws splines itself: the reader then leaves Fig
    /// 3.2 X-splines alone instead of turning them into lines (set
    /// `Ctx::keep_splines` from this before reading the figure).
    fn keeps_splines(&self) -> bool {
        false
    }
}

/// The result of a conversion: the output and fig2dev's exit status (its
/// messages are in `Ctx::messages`).
#[derive(Debug)]
pub struct Status {
    pub output: Vec<u8>,
    pub exit: i32,
}

/// One object of the figure, as the drivers receive it.
#[derive(Clone, Copy, Debug)]
pub enum Obj<'a> {
    Arc(&'a Arc),
    Ellipse(&'a Ellipse),
    Line(&'a Line),
    Spline(&'a Spline),
    Text(&'a Text),
}

/// Whether `com` holds any object (`compound_dump` finds one).
pub fn has_objects(com: &Compound) -> bool {
    !(com.arcs.is_empty()
        && com.ellipses.is_empty()
        && com.lines.is_empty()
        && com.splines.is_empty()
        && com.texts.is_empty())
        || com.compounds.iter().any(has_objects)
}

/// Every object with its depth in xfig's list order (`u_redraw.c`
/// `redisplay_objects`): arcs, compounds (their objects in the same order),
/// ellipses, lines, splines, texts, each list in file order. (fig2dev's
/// `compound_dump` puts compounds first.)
fn xfig_dump<'a>(com: &'a Compound, out: &mut Vec<(i32, Obj<'a>)>) {
    out.extend(com.arcs.iter().map(|a| (a.depth, Obj::Arc(a))));
    for c in &com.compounds {
        xfig_dump(c, out);
    }
    out.extend(com.ellipses.iter().map(|e| (e.depth, Obj::Ellipse(e))));
    out.extend(com.lines.iter().map(|l| (l.depth, Obj::Line(l))));
    out.extend(com.splines.iter().map(|s| (s.depth, Obj::Spline(s))));
    out.extend(com.texts.iter().map(|t| (t.depth, Obj::Text(t))));
}

/// Every object with its depth in the order the drivers draw them: deepest
/// first, and objects of one depth in xfig's order ([`xfig_dump`]), so
/// every output shows what xfig shows on the screen. This departs from
/// fig2dev 3.2.9a, whose `gendev_objects` sorts `compound_dump`'s list
/// with the C library's `qsort`; that sort is not stable, so the order of
/// objects sharing a depth there depends on the C library.
pub fn drawing_order(objects: &Compound) -> Vec<(i32, Obj<'_>)> {
    let mut recs = Vec::new();
    xfig_dump(objects, &mut recs);
    recs.sort_by_key(|r| std::cmp::Reverse(r.0));
    recs
}

/// A driver for `lang` and fig2dev's state with `options` (letter and
/// argument, in order) applied as fig2dev's `get_args` applies them: the
/// general options, then the driver's own. `dir` is the figure's folder,
/// where its pictures are looked for.
pub fn prepare(
    lang: &str,
    options: &[(char, Option<String>)],
    dir: Option<&std::path::Path>,
) -> Result<(Box<dyn Driver>, Ctx), String> {
    let mut dev = crate::drivers::driver(lang).ok_or_else(|| format!("no driver for {lang}"))?;
    let mut ctx = Ctx {
        lang: lang.to_string(),
        dir: dir.map(std::path::Path::to_path_buf),
        ..Ctx::default()
    };
    let l = Some(lang.to_string());
    for (c, arg) in std::iter::once(&('L', l)).chain(options) {
        let arg = arg.as_deref();
        if !ctx.general_option(*c, arg)? {
            dev.option(&mut ctx, *c, arg)?;
        }
    }
    // After the options, so that -m counts (fig2dev's get_args).
    ctx.font_size *= ctx.fontmag;
    // The Asymptote driver draws splines as curves: they reach it as splines.
    ctx.keep_splines = dev.keeps_splines();
    Ok((dev, ctx))
}

/// The Fig text `fig` in `lang` with `options` (see [`prepare`]): the
/// output and the messages. An error when the figure cannot be read, or
/// when the driver fails before writing anything.
pub fn convert_fig(
    fig: &[u8],
    lang: &str,
    options: &[(char, Option<String>)],
    dir: Option<&std::path::Path>,
) -> Result<(Vec<u8>, Vec<String>), String> {
    let (mut dev, mut ctx) = prepare(lang, options, dir)?;
    let objects = match crate::read::readfp_fig(&mut ctx, fig) {
        Ok(objects) => objects,
        Err(_) if ctx.messages.is_empty() => return Err("the figure cannot be read".into()),
        Err(_) => return Err(std::mem::take(&mut ctx.messages).join("\n")),
    };
    let status = convert(&mut ctx, dev.as_mut(), &objects)?;
    let messages = std::mem::take(&mut ctx.messages);
    if status.exit != 0 && status.output.is_empty() {
        return Err(if messages.is_empty() {
            format!("the {lang} driver failed")
        } else {
            messages.join("\n")
        });
    }
    Ok((status.output, messages))
}

/// fig2dev's `main` after reading the figure, and `gendev_objects`: the
/// bounds, `-Z`, the metric correction, then the driver's header, grid,
/// objects deepest first and trailer.
pub fn convert(ctx: &mut Ctx, dev: &mut dyn Driver, objects: &Compound) -> Result<Status, String> {
    let (output, exit) = convert_partial(ctx, dev, objects);
    match exit {
        Ok(exit) => Ok(Status { output, exit }),
        Err(msg) => Err(msg),
    }
}

/// [`convert`] that also returns what the driver had written when it failed:
/// fig2dev's `exit(1)` in a driver flushes stdio, so the output file keeps
/// the partial output. The second element is the exit status or the
/// message of the failure (`exit(1)`).
pub fn convert_partial(ctx: &mut Ctx, dev: &mut dyn Driver, objects: &Compound) -> (Vec<u8>, Result<i32, String>) {
    let mut out = Out::new();
    let r = convert_into(ctx, dev, objects, &mut out);
    (out.buf, r)
}

fn convert_into(ctx: &mut Ctx, dev: &mut dyn Driver, objects: &Compound, out: &mut Out) -> Result<i32, String> {
    // Grid spacing in Fig units.
    ctx.grid_minor_spacing *= ctx.grid_mult * ctx.ppi as f32;
    ctx.grid_major_spacing *= ctx.grid_mult * ctx.ppi as f32;

    let (mut llx, mut lly, mut urx, mut ury) = match ctx.user_bounds {
        Some(b) => b,
        None => crate::bound::compound_bound(ctx, objects, dev.text_include()),
    };
    let recs = drawing_order(objects);
    // "Nothing yet" (-K with -D dropping every object) is C's inverted
    // (10,000,000, -10,000,000), which gave pages of negative size. When no
    // object is drawn at all it is an empty box.
    if (llx > urx || lly > ury) && !recs.iter().any(|(d, _)| ctx.depth_filter(*d)) {
        (llx, lly, urx, ury) = (0, 0, 0, 0);
    }
    ctx.llx = llx;
    ctx.lly = lly;
    ctx.urx = urx;
    ctx.ury = ury;
    // Give the box width and height (a figure of only LaTeX special text
    // may have none).
    if ctx.urx.saturating_sub(ctx.llx) == 0 {
        ctx.urx = ctx.llx.saturating_add(100);
    }
    if ctx.ury.saturating_sub(ctx.lly) == 0 {
        ctx.ury = ctx.lly.saturating_add(100);
    }
    if ctx.maxdimspec != 0 {
        let figdim = match ctx.maxdimspec {
            2 => ctx.urx as f64 - ctx.llx as f64,
            3 => ctx.ury as f64 - ctx.lly as f64,
            _ => (ctx.urx as f64 - ctx.llx as f64).max(ctx.ury as f64 - ctx.lly as f64),
        };
        let mut max_dimension = ctx.max_dimension;
        if ctx.metric {
            max_dimension /= 2.54;
        }
        if figdim != 0.0 {
            ctx.mag = max_dimension * ctx.ppi / figdim;
        }
    }
    // Metric figures: 450 Fig units per cm, but 472.44 really; font sizes
    // are in points and stay.
    if ctx.metric {
        ctx.mag *= 80.0 / 76.2;
    }

    if recs.is_empty() {
        ctx.warn("fig2dev: No objects in Fig file");
        return Ok(-1);
    }
    dev.start(ctx, out, objects)?;
    let (major, minor) = (ctx.grid_major_spacing, ctx.grid_minor_spacing);
    dev.grid(ctx, out, major, minor)?;
    for (depth, obj) in &recs {
        if !ctx.depth_filter(*depth) {
            continue;
        }
        match obj {
            Obj::Arc(a) => dev.arc(ctx, out, a)?,
            Obj::Ellipse(e) => dev.ellipse(ctx, out, e)?,
            Obj::Line(l) => dev.line(ctx, out, l)?,
            Obj::Spline(s) => dev.spline(ctx, out, s)?,
            Obj::Text(t) => dev.text(ctx, out, t)?,
        }
    }
    dev.end(ctx, out)
}

/// A comment as one line of output: a carriage return, line feed or form
/// feed inside it becomes a blank. C copies them, and TeX, PostScript and
/// troff take a carriage return or form feed as the end of the comment, so
/// the rest of the text would run as source (`\input`, `\write18`, PostScript
/// operators). The reader already takes the carriage return of a DOS line
/// end off, so ordinary comments come back unchanged.
pub fn one_line(raw: &[u8]) -> std::borrow::Cow<'_, [u8]> {
    let bad = |b: &u8| matches!(b, b'\r' | b'\n' | 0x0c);
    if !raw.iter().any(bad) {
        return std::borrow::Cow::Borrowed(raw);
    }
    std::borrow::Cow::Owned(raw.iter().map(|b| if bad(b) { b' ' } else { *b }).collect())
}

/// [`one_line`] for text.
pub fn one_line_str(s: &str) -> std::borrow::Cow<'_, str> {
    match one_line(s.as_bytes()) {
        std::borrow::Cow::Borrowed(_) => std::borrow::Cow::Borrowed(s),
        // only ASCII bytes changed, so the text stays UTF-8
        std::borrow::Cow::Owned(v) => {
            String::from_utf8(v).map_or(std::borrow::Cow::Borrowed(s), std::borrow::Cow::Owned)
        }
    }
}

/// Print the comments (`print_comments`): `"{pre} {comment} {post}"` per
/// comment.
pub fn print_comments(out: &mut Out, pre: &str, comments: &[crate::object::Comment], post: &str) {
    for c in comments {
        crate::fprintf!(out, "{pre} ");
        out.bytes(&one_line(&c.raw));
        crate::fprintf!(out, " {post}\n");
    }
}

/// The whole-figure comment lines that carry the figure's LaTeX preamble
/// (RustFig writes them; C fig2dev prints them as comments only).
pub const LATEX_PREAMBLE_MARKER: &str = "RustFigLaTeXPreamble";

/// The figure's LaTeX preamble lines from its whole-figure comments
/// (`# RustFigLaTeXPreamble <line>`; the marker alone is an empty line).
/// Only output that C fig2dev does not write uses it, so what C writes
/// stays the same.
pub fn latex_preamble(comments: &[crate::object::Comment]) -> Vec<String> {
    let mut lines = Vec::new();
    for c in comments {
        for line in c.text.split('\n') {
            match line.strip_prefix(LATEX_PREAMBLE_MARKER) {
                Some("") => lines.push(String::new()),
                Some(rest) => {
                    if let Some(l) = rest.strip_prefix(' ') {
                        lines.push(l.trim_end_matches('\r').to_string());
                    }
                }
                None => {}
            }
        }
    }
    while lines.last().is_some_and(String::is_empty) {
        lines.pop();
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn latex_preamble_lines_from_the_comments() {
        let c = |s: &str| crate::object::Comment::from(s);
        let comments = [
            c("made by hand"),
            c("RustFigLaTeXPreamble \\usepackage{amsmath}"),
            c("RustFigLaTeXPreamble"),
            c("RustFigLaTeXPreambles are not lines"),
            c("RustFigLaTeXPreamble \\newcommand{\\R}{\\mathbb{R}}"),
            c("RustFigLaTeXPreamble"),
        ];
        assert_eq!(
            latex_preamble(&comments),
            ["\\usepackage{amsmath}", "", "\\newcommand{\\R}{\\mathbb{R}}"]
        );
        assert!(latex_preamble(&[c("plain")]).is_empty());
    }

    #[test]
    fn depth_options_as_fig2dev() {
        let d = depth_option("+10,40:50,99").unwrap();
        assert_eq!(d.ranges, vec![(10, -1), (40, 50), (99, -1)]);
        let ctx = Ctx {
            depths: Some(d),
            ..Ctx::default()
        };
        assert!(ctx.depth_filter(45) && ctx.depth_filter(99) && !ctx.depth_filter(51));
        let ctx = Ctx {
            depths: Some(depth_option("-0:10").unwrap()),
            ..Ctx::default()
        };
        assert!(!ctx.depth_filter(5) && ctx.depth_filter(11));
        assert!(depth_option("x").is_err());
        assert!(depth_option("+5:2").is_err());
        // Junk makes no progress: fig2dev fills every slot.
        for junk in ["+a", "+10x", "+5;6"] {
            assert_eq!(
                depth_option(junk).unwrap_err(),
                "fig2dev: Too many -D values!",
                "{junk}"
            );
        }
        let ninety_nine = format!("+{}", vec!["1"; 99].join(","));
        assert!(depth_option(&ninety_nine).is_ok());
        let hundred = format!("+{}", vec!["1"; 100].join(","));
        assert!(depth_option(&hundred).is_err(), "NUMDEPTHS values are too many");
        // "-D +" sets no filter.
        let ctx = Ctx {
            depths: Some(depth_option("+").unwrap()),
            ..Ctx::default()
        };
        assert!(ctx.depth_filter(7));
        // A second -D refills the slots from the first one.
        let mut ctx = Ctx::default();
        ctx.general_option('D', Some("+1,2")).unwrap();
        ctx.general_option('D', Some("-3")).unwrap();
        let d = ctx.depths.clone().unwrap();
        assert_eq!((d.op, d.ranges, d.index), ('-', vec![(3, -1), (2, -1)], 3));
    }

    #[test]
    fn grid_and_numbers() {
        let mut ctx = Ctx::default();
        ctx.general_option('G', Some(".25:1cm")).unwrap();
        assert_eq!((ctx.grid_minor_spacing, ctx.grid_major_spacing), (0.25, 1.0));
        assert!((ctx.grid_mult - 1.0 / 2.54).abs() < 1e-6);
        let mut ctx = Ctx::default();
        ctx.general_option('G', Some("1/16:1/2in")).unwrap();
        assert_eq!((ctx.grid_minor_spacing, ctx.grid_major_spacing), (1.0 / 16.0, 0.5));
        assert_eq!(strtod_prefix("2.5e1x"), Some((25.0, 5)));
        assert_eq!(strtod("."), None);
        assert_eq!(strtol("-12:3"), (-12, 3));
        let mut ctx = Ctx::default();
        ctx.general_option('Z', Some("4w")).unwrap();
        assert_eq!((ctx.maxdimspec, ctx.max_dimension), (2, 4.0));
        ctx.general_option('Z', Some(":3")).unwrap();
        assert_eq!((ctx.maxdimspec, ctx.max_dimension), (3, 3.0));
        // strtod: a prefix counts, no number is 0 without a message.
        ctx.general_option('Z', Some("4in")).unwrap();
        assert_eq!((ctx.maxdimspec, ctx.max_dimension), (1, 4.0));
        for bad in ["abc", "0", "-3", "inf", "-NaN", "1e999"] {
            ctx.general_option('Z', Some(bad)).unwrap();
            assert_eq!(ctx.maxdimspec, 0, "{bad}");
        }
        assert_eq!(ctx.messages.len(), 6);
        ctx.general_option('s', Some("0")).unwrap();
        assert_eq!(ctx.font_size, DEFAULT_FONT_SIZE);
        ctx.general_option('s', Some("12pt")).unwrap();
        assert_eq!(ctx.font_size, 12.0);
        ctx.general_option('m', Some("x")).unwrap();
        assert!(!ctx.magspec && ctx.mag == 1.0);
    }
}
#[cfg(test)]
mod grid_zero_tests {
    use super::*;
    #[test]
    fn zero_spacing_is_silent() {
        let mut ctx = Ctx::default();
        ctx.general_option('G', Some("1:0")).unwrap();
        assert!(ctx.messages.is_empty(), "{:?}", ctx.messages);
    }
}

/// A figure in memory: the objects and the context they were made for
/// (what the reader returns, as one value).
#[derive(Clone, Debug, Default)]
pub struct Figure {
    pub ctx: Ctx,
    pub objects: crate::object::Compound,
}

impl Figure {
    /// [`convert`] the figure with `dev` (the options already given to
    /// `ctx`).
    pub fn convert(&mut self, dev: &mut dyn Driver) -> Result<Status, String> {
        convert(&mut self.ctx, dev, &self.objects)
    }
}

/// The standard colors as `0xrrggbb`, as gensvg.c and gentk.c have them (`rgbColors[]`, the
/// same table in both; C's own rounding, e.g. `0x8f` for xfig's 144).
pub const RGB_COLORS: [u32; NUM_STD_COLS] = [
    0x000000, 0x0000ff, 0x00ff00, 0x00ffff, 0xff0000, 0xff00ff, 0xffff00, 0xffffff, 0x00008f, 0x0000b0, 0x0000d1,
    0x87cfff, 0x008f00, 0x00b000, 0x00d100, 0x008f8f, 0x00b0b0, 0x00d1d1, 0x8f0000, 0xb00000, 0xd10000, 0x8f008f,
    0xb000b0, 0xd100d1, 0x803000, 0xa14000, 0xb46100, 0xff8080, 0xffa1a1, 0xffbfbf, 0xffe0e0, 0xffd600,
];
