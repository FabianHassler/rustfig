//! The Export panel's options (W10-4, W10-11): which rows xfig shows for a
//! language, the values it keeps, and how they become fig2dev's options.
//!
//! xfig shows only the rows a language can use (`manage_optional`) and hands
//! them to fig2dev as command-line options (`print_export`); the paper size,
//! orientation, justification and single/multiple pages are the figure's own
//! settings (stored in the .fig file); everything else is kept per language
//! in the settings file (`[rustfig.export.<language>]`), never in the figure.
//!
// Ported from xfig src/w_export.c, src/u_print.c, src/f_util.c (xfig license, see LICENSE-xfig).

use crate::{Engine, EngineError};
use rustfig_geom::Rect;
use rustfig_model::{PaperSize, Units};
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};

/// RustFig 0.9's GIF transparent color "background" (old settings files may
/// still hold it as a background color).
const TRANSP_BACKGROUND: &str = "background";

/// A color the panel keeps as text, as typed for any figure: a name or
/// `#rrggbb` (V3). RustFig 0.9 kept xfig's numbers: a negative one is none
/// (`TRANSP_NONE` -2, `TRANSP_BACKGROUND` -3 for the transparent color),
/// 0–31 the standard colors, more the names reading a Fig file gives user
/// colors (`color32`).
pub(crate) fn legacy_color_text(v: &Value) -> Option<String> {
    match v {
        Value::String(s) => Some(s.trim().to_string()),
        Value::Number(n) => match n.as_i64()? {
            -3 => Some(TRANSP_BACKGROUND.into()),
            n @ 0..=31 => rustfig_model::builtin_color_name(n as usize).map(str::to_string),
            n if n >= 32 => Some(format!("color{n}")),
            _ => None,
        },
        _ => None,
    }
}

/// The value of a color field: text, a number or null.
fn color_value<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Value, D::Error> {
    let v = Value::deserialize(d)?;
    if matches!(v, Value::String(_) | Value::Number(_) | Value::Null) {
        Ok(v)
    } else {
        Err(serde::de::Error::custom("a color is a name, #rrggbb or null"))
    }
}

pub(crate) fn de_color_text<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<String>, D::Error> {
    Ok(legacy_color_text(&color_value(d)?).filter(|t| t != TRANSP_BACKGROUND))
}

/// Color text a figure can resolve (a name or a value), not too long.
fn valid_color_text(t: &str) -> bool {
    t.len() <= 2 * rustfig_model::MAX_COLOR_NAME
        && (rustfig_model::valid_color_name(t) || rustfig_model::x_color(t).is_some())
}
/// The most a grid, border or offset text may be (sanity cap).
const MAX_NUMBER: f64 = 1.0e6;

/// The values of the panel kept for a language.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PanelSettings {
    /// Border around the figure: points (1/72 inch), pixels for bitmaps.
    pub border: f64,
    /// Background color (a name or `#rrggbb`), none by default.
    #[serde(deserialize_with = "de_color_text")]
    pub background: Option<String>,
    /// Minor and major grid spacing as the menu gives them ("None", "1/4",
    /// "10" …), in the figure's unit (inches or mm).
    pub grid_minor: String,
    pub grid_major: String,
    /// PDF: a full page of the paper size instead of a figure-sized one.
    pub pdf_page_mode: bool,
    /// Multiple pages overlap.
    pub overlap: bool,
    /// Offsets on the page, in the unit chosen (0 in, 1 cm, 2 fig units).
    pub x_offset: f64,
    pub y_offset: f64,
    pub x_unit: u8,
    pub y_unit: u8,
    /// Bitmaps: resolution (RustFig's addition), smoothing (fig2dev's `-S`:
    /// 1 none, 2 some, 4 more) and JPEG quality.
    pub dpi: f64,
    pub smoothing: Option<u32>,
    pub quality: u32,
    /// PDF, SVG, PNG: store the figure's Fig text in the file (plan E16).
    pub embed: bool,
    /// PDF, SVG and the bitmaps: special (LaTeX) texts typeset by
    /// the installed TeX ([`typesets`]).
    pub typeset_latex: bool,
    /// Asymptote: how splines are written (fig2dev's `-S`): "guide" (the
    /// Fig points kept), "hobby" (Asymptote's own curve through the points
    /// of interpolated splines) or "exact" (within 0.5 Fig units of xfig).
    pub asy_splines: String,
}

impl Default for PanelSettings {
    /// What RustFig starts with: xfig's defaults, except that bitmaps are
    /// smoothed (the closest to the antialiased canvas) and have a
    /// resolution.
    fn default() -> Self {
        PanelSettings {
            smoothing: Some(4),
            typeset_latex: true,
            ..PanelSettings::xfig()
        }
    }
}

impl PanelSettings {
    /// xfig's own defaults ("Reset to xfig defaults").
    pub fn xfig() -> PanelSettings {
        PanelSettings {
            border: 0.0,
            background: None,
            grid_minor: "None".into(),
            grid_major: "None".into(),
            pdf_page_mode: false,
            overlap: true,
            x_offset: 0.0,
            y_offset: 0.0,
            x_unit: 0,
            y_unit: 0,
            dpi: 150.0,
            smoothing: Some(1),
            quality: 75,
            embed: false,
            typeset_latex: false,
            asy_splines: "guide".into(),
        }
    }

    /// Clamp what a file or a command gave to what the panel can show.
    pub fn sanitized(mut self) -> PanelSettings {
        let fin = |v: f64, lo: f64, hi: f64| if v.is_finite() { v.clamp(lo, hi) } else { lo.max(0.0) };
        self.border = fin(self.border, 0.0, MAX_NUMBER);
        self.x_offset = fin(self.x_offset, -MAX_NUMBER, MAX_NUMBER);
        self.y_offset = fin(self.y_offset, -MAX_NUMBER, MAX_NUMBER);
        self.dpi = if self.dpi.is_finite() {
            self.dpi.clamp(10.0, 2400.0)
        } else {
            150.0
        };
        self.quality = self.quality.clamp(1, 100);
        self.x_unit = self.x_unit.min(2);
        self.y_unit = self.y_unit.min(2);
        if self.background.as_deref().is_some_and(|t| !valid_color_text(t)) {
            self.background = None;
        }
        if !matches!(self.smoothing, None | Some(1) | Some(2) | Some(4)) {
            self.smoothing = Some(1);
        }
        for g in [&mut self.grid_minor, &mut self.grid_major] {
            if g.len() > 16
                || g.chars().any(|c| !(c.is_ascii_digit() || c == '.' || c == '/')) && !g.eq_ignore_ascii_case("none")
            {
                *g = "None".into();
            }
        }
        self
    }
}

/// The rows of the panel for a language (xfig's `manage_optional`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize)]
pub struct Rows {
    /// JPEG: image quality.
    pub quality: bool,
    /// PDF, SVG, PNG: "Embed the figure" (plan E16).
    pub embed: bool,
    /// "Typeset LaTeX text" ([`typesets`]).
    pub typeset_latex: bool,
    pub border: bool,
    /// The border is in pixels (bitmaps), else points.
    pub border_pixels: bool,
    pub background: bool,
    pub grid: bool,
    /// PDF: page mode.
    pub pdf_page_mode: bool,
    /// Paper size, orientation, justification and offsets: PDF (grayed
    /// unless in page mode).
    pub page: bool,
    /// Single/multiple pages and overlap (PDF).
    pub multiple: bool,
    /// Bitmaps: smoothing and resolution.
    pub bitmap: bool,
    /// Asymptote: the spline mode.
    pub asy: bool,
}

/// The Asymptote spline modes, the default first.
pub const ASY_SPLINES: [&str; 3] = ["guide", "hobby", "exact"];

/// Languages that draw special (LaTeX) texts as TeX typesets them when the
/// export asks for it (`typeset_latex`): PDF, SVG and the bitmaps. The
/// LaTeX languages leave the texts to LaTeX anyway; the CAD languages keep
/// them as text.
pub fn typesets(lang: &str) -> bool {
    matches!(lang, "pdf" | "svg" | "png" | "jpeg" | "tiff")
}

/// The rows of language `id`.
pub fn rows(id: &str) -> Rows {
    let bitmap = matches!(id, "jpeg" | "png" | "tiff");
    let pdf = matches!(id, "pdf" | "pdftex");
    Rows {
        quality: id == "jpeg",
        embed: rustfig_format::embed::can_embed(id),
        typeset_latex: typesets(id),
        border: pdf || bitmap || matches!(id, "pict2e" | "tikz" | "asy"),
        border_pixels: bitmap,
        background: pdf || bitmap,
        grid: pdf || bitmap,
        pdf_page_mode: id == "pdf",
        page: id == "pdf",
        multiple: id == "pdf",
        bitmap,
        asy: id == "asy",
    }
}

/// V26: the named export settings of `lang` (every setting it takes, in
/// table order): the kept ones, else the ones RustFig 0.9's panel kept
/// for it (converted), else the defaults (the margin from xfig's
/// `export_margin` resource). A kept value that is no longer
/// valid gives way to the default.
pub fn named_for(e: &Engine, lang: &str) -> Map<String, Value> {
    use crate::export::settings::{check, settings_for};
    let kept = e
        .prefs
        .rustfig
        .export_settings
        .get(lang)
        .cloned()
        .or_else(|| e.prefs.rustfig.export.get(lang).map(|old| from_panel(old, lang)))
        .unwrap_or_else(|| {
            // Without kept values, xfig's `export_margin` resource (points)
            // gives the margin.
            let mut m = Map::new();
            if let Some(b) = e.prefs.int("export_margin").filter(|b| *b > 0) {
                m.insert("margin".into(), json!(format!("{}pt", b.min(10_000))));
            }
            m
        });
    settings_for(lang)
        .map(|s| {
            let v = kept
                .get(s.key)
                .and_then(|v| check(s, v).ok())
                .unwrap_or_else(|| s.default.to_json());
            (s.key.to_string(), v)
        })
        .collect()
}

/// V26: keep `values` (named settings) for `lang` in the settings file,
/// only those that differ from the defaults; they are checked first.
pub fn store_named(e: &mut Engine, lang: &str, values: &Map<String, Value>) -> Result<(), EngineError> {
    use crate::export::settings::{check, setting};
    crate::export::settings::export_params(e, lang, values).map_err(EngineError::bad_params)?;
    let mut keep = Map::new();
    for (k, v) in values {
        if let Some(s) = setting(k) {
            let v = check(s, v).map_err(EngineError::bad_params)?;
            if v != s.default.to_json() {
                keep.insert(k.clone(), v);
            }
        }
    }
    let old = e.prefs.rustfig.export.remove(lang).is_some();
    let changed = match e.prefs.rustfig.export_settings.get(lang) {
        Some(k) => *k != keep,
        None => !keep.is_empty(),
    };
    if keep.is_empty() {
        e.prefs.rustfig.export_settings.remove(lang);
    } else {
        e.prefs.rustfig.export_settings.insert(lang.to_string(), keep);
    }
    if changed || old {
        e.prefs_dirty = true;
    }
    Ok(())
}

/// V26: the `file.export` request of the Export panel and `rustfig-cli
/// convert`: the path, the language and its named settings.
pub fn named_request(lang: &str, values: &Map<String, Value>, path: &str) -> Value {
    json!({ "path": path, "format": lang, "settings": values })
}

/// The named settings RustFig 0.9's Export panel kept for `lang` (V26 step
/// 6: the old keys are read once and converted).
pub fn from_panel(old: &PanelSettings, lang: &str) -> Map<String, Value> {
    let old = old.clone().sanitized();
    let r = rows(lang);
    let mut m = Map::new();
    if r.border && old.border > 0.0 {
        // Pixels of the bitmaps were 1/80 inch at 100 %.
        let v = if r.border_pixels {
            format!("{}in", old.border / 80.0)
        } else {
            format!("{}pt", old.border)
        };
        m.insert("margin".into(), json!(v));
    }
    if let Some(b) = old.background.filter(|_| r.background) {
        m.insert("background".into(), json!(b));
    }
    if r.grid {
        if let Some(g) = grid_spec(&old.grid_minor, &old.grid_major, Units::Inches) {
            m.insert("grid".into(), json!(g));
        }
    }
    if r.pdf_page_mode && old.pdf_page_mode {
        m.insert("page".into(), json!("paper"));
    }
    if r.multiple && !old.overlap {
        m.insert("overlap".into(), json!(false));
    }
    if r.page && (old.x_offset != 0.0 || old.y_offset != 0.0) {
        let len = |v: f64, u: u8| match u {
            0 => format!("{v}in"),
            1 => format!("{v}cm"),
            _ => format!("{}in", v / 1200.0),
        };
        m.insert(
            "offset".into(),
            json!(format!(
                "{},{}",
                len(old.x_offset, old.x_unit),
                len(old.y_offset, old.y_unit)
            )),
        );
    }
    if r.bitmap {
        m.insert("resolution".into(), json!(old.dpi));
        if old.smoothing == Some(1) {
            m.insert("antialias".into(), json!(false));
        }
    }
    if r.quality {
        m.insert("quality".into(), json!(old.quality));
    }
    if r.embed && old.embed {
        m.insert("embed_figure".into(), json!(true));
    }
    if r.typeset_latex && !old.typeset_latex {
        m.insert("latex_text".into(), json!("as_written"));
    }
    if r.asy && old.asy_splines != "guide" {
        m.insert("splines".into(), json!(old.asy_splines));
    }
    m
}

/// xfig's grid spec for fig2dev: `minor:major` with the unit, or `None`.
pub fn grid_spec(minor: &str, major: &str, units: Units) -> Option<String> {
    let clean = |g: &str| {
        let g = g.trim();
        if g.eq_ignore_ascii_case("none") { "" } else { g }.to_string()
    };
    let (minor, major) = (clean(minor), clean(major));
    let mut spec = minor;
    if !major.is_empty() {
        spec.push(':');
        spec.push_str(&major);
    }
    if spec.is_empty() {
        return None;
    }
    spec.push_str(if units == Units::Metric { "mm" } else { "in" });
    Some(spec)
}

/// An offset in points (1/72 inch) for fig2dev, from the panel's unit
/// (xfig's `offset_unit_conv`).
pub fn offset_points(value: f64, unit: u8) -> i64 {
    let conv = match unit {
        0 => 72.0,
        1 => 72.0 / 2.54,
        _ => 72.0 / 1200.0,
    };
    let v = (value * conv).round();
    if v.is_finite() {
        v.clamp(-1.0e9, 1.0e9) as i64
    } else {
        0
    }
}

/// The color text's value in the figure (black when it names no color).
fn hex(e: &Engine, text: &str) -> String {
    let c = e
        .doc()
        .parse_color(text)
        .map_or(rustfig_model::Rgb::BLACK, |c| e.doc().rgb(c));
    c.to_hex()
}

/// The `file.export` parameters (the export's `options`, `background`,
/// `dpi`) for language `id` from the panel's values, as xfig's
/// `print_export` builds fig2dev's command line. The figure's paper size,
/// orientation, justification and single/multiple pages come from the
/// figure itself; fig2dev reads them from its header.
pub fn params(e: &Engine, id: &str, s: &PanelSettings) -> Map<String, Value> {
    let r = rows(id);
    let units = e.doc().settings.units;
    let mut options = Map::new();
    let mut out = Map::new();
    if r.border && s.border > 0.0 {
        options.insert("b".into(), json!(s.border));
    }
    if let Some(b) = s.background.as_deref().filter(|_| r.background) {
        out.insert("background".into(), json!(hex(e, b)));
    }
    if r.grid {
        if let Some(g) = grid_spec(&s.grid_minor, &s.grid_major, units) {
            options.insert("G".into(), json!(g));
        }
    }
    let page_mode = id == "pdf" && s.pdf_page_mode;
    if page_mode {
        options.insert("P".into(), json!(true));
    }
    if page_mode {
        let (x, y) = (offset_points(s.x_offset, s.x_unit), offset_points(s.y_offset, s.y_unit));
        if x != 0 {
            options.insert("x".into(), json!(x));
        }
        if y != 0 {
            options.insert("y".into(), json!(y));
        }
        if e.doc().settings.multiple_pages {
            options.insert("M".into(), json!(true));
            if s.overlap {
                options.insert("O".into(), json!(true));
            }
        }
    }
    if r.asy && ASY_SPLINES.contains(&s.asy_splines.as_str()) && s.asy_splines != "guide" {
        options.insert("S".into(), json!(s.asy_splines));
    }
    if r.bitmap {
        out.insert("dpi".into(), json!(s.dpi));
        if let Some(sm) = s.smoothing {
            options.insert("smoothing".into(), json!(sm));
        }
    }
    if r.embed && s.embed {
        out.insert("embed".into(), json!(true));
    }
    if r.typeset_latex && s.typeset_latex {
        out.insert("typeset_latex".into(), json!(true));
    }
    if r.quality {
        options.insert("quality".into(), json!(s.quality));
    }
    if !options.is_empty() {
        out.insert("options".into(), Value::Object(options));
    }
    out
}

/// `p` (a `file.export` parameter object) with the panel's settings added
/// as named settings (V26): `"panel": true` the kept ones, `"panel": {…}`
/// these laid over them; the request's own `settings` win.
pub fn apply(e: &Engine, p: &Value, id: &str) -> Result<Value, EngineError> {
    let mut named = match crate::cmd::param(p, "panel") {
        None | Some(Value::Null) | Some(Value::Bool(false)) => return Ok(p.clone()),
        Some(Value::Bool(true)) => named_for(e, id),
        Some(Value::Object(m)) => {
            let mut n = named_for(e, id);
            n.extend(m.clone());
            n
        }
        Some(_) => return Err(EngineError::bad_params("panel must be true or an object")),
    };
    let mut out = p.clone();
    let Some(obj) = out.as_object_mut() else {
        return Ok(p.clone());
    };
    obj.remove("panel");
    if let Some(Value::Object(mine)) = obj.get("settings") {
        named.extend(mine.clone());
    }
    obj.insert("settings".into(), Value::Object(named));
    Ok(out)
}

/// The figure's size in the current unit (inches or cm) at `magnification`
/// percent, and the unit's name (xfig's `export_update_figure_size`).
pub fn figure_size(bounds: &Rect, units: Units, magnification: f64) -> (f64, f64, &'static str) {
    let (mult, unit) = match units {
        Units::Inches => (1200.0, "in"),
        Units::Metric => (450.0, "cm"),
    };
    if bounds.is_empty() {
        return (0.0, 0.0, unit);
    }
    (
        bounds.width() / mult * magnification / 100.0,
        bounds.height() / mult * magnification / 100.0,
        unit,
    )
}

/// The magnification that fits the figure on the paper, a half inch of
/// margin all round (xfig's `fit_page`); `None` for an empty figure.
pub fn fit_page(bounds: &Rect, paper: PaperSize, landscape: bool, units: Units) -> Option<f64> {
    if bounds.is_empty() || bounds.width() <= 0.0 || bounds.height() <= 0.0 {
        return None;
    }
    let (w, h) = paper.inches();
    let (mut pw, mut ph) = (w * 1200.0 - 1200.0, h * 1200.0 - 1200.0);
    if landscape {
        std::mem::swap(&mut pw, &mut ph);
    }
    let (fw, fh) = (bounds.width(), bounds.height());
    let mut m = if pw / fw < ph / fh {
        100.0 * pw / fw
    } else {
        100.0 * ph / fh
    };
    if units == Units::Metric {
        m *= 450.0 * 2.54 / 1200.0;
    }
    (m.is_finite() && m > 0.0).then_some(m.clamp(0.1, 100_000.0))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grid_spec_like_xfig() {
        assert_eq!(grid_spec("None", "None", Units::Inches), None);
        assert_eq!(grid_spec("1/4", "None", Units::Inches).as_deref(), Some("1/4in"));
        assert_eq!(grid_spec("None", "1", Units::Metric).as_deref(), Some(":1mm"));
        assert_eq!(grid_spec("2", "10", Units::Metric).as_deref(), Some("2:10mm"));
    }

    #[test]
    fn offsets_in_points() {
        assert_eq!(offset_points(1.0, 0), 72);
        assert_eq!(offset_points(2.54, 1), 72);
        assert_eq!(offset_points(1200.0, 2), 72);
        assert_eq!(offset_points(f64::NAN, 0), 0);
    }

    #[test]
    fn rows_per_language() {
        assert!(rows("jpeg").quality && rows("png").bitmap && rows("png").border_pixels);
        assert!(rows("pdf").pdf_page_mode && rows("pdf").multiple && !rows("svg").multiple);
        assert!(rows("pdf").background && !rows("svg").background);
        assert!(!rows("emf").border && rows("tikz").border);
    }

    #[test]
    fn fit_page_letter_landscape() {
        let b = Rect::new(
            rustfig_geom::Point::new(0.0, 0.0),
            rustfig_geom::Point::new(12000.0, 6000.0),
        );
        // 10.5 in x 8 in usable (landscape) over 10 in x 5 in: width wins? 10.5/10 = 1.05, 7.5/5 = 1.5
        let m = fit_page(&b, PaperSize::LETTER, true, Units::Inches).unwrap_or(0.0);
        assert!((m - 100.0 * (11.0 - 1.0) / 10.0).abs() < 1e-9, "{m}");
    }

    #[test]
    fn the_asymptote_spline_mode_is_fig2devs_s() {
        let e = Engine::new();
        let opts = |mode: &str| {
            let s = PanelSettings {
                asy_splines: mode.into(),
                ..PanelSettings::xfig()
            };
            params(&e, "asy", &s)
                .get("options")
                .and_then(Value::as_object)
                .cloned()
                .unwrap_or_default()
        };
        assert!(rows("asy").asy && !rows("pdf").asy);
        assert!(opts("guide").get("S").is_none(), "the default goes without -S");
        assert_eq!(opts("hobby").get("S"), Some(&json!("hobby")));
        assert_eq!(opts("exact").get("S"), Some(&json!("exact")));
        assert!(opts("wavy").get("S").is_none());
    }
}
