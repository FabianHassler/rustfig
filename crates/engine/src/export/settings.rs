//! V26: export settings named for what they change (`docs/redesign/export-options.md`).
//!
//! One table, [`SETTINGS`], describes every export setting: its key, label,
//! kind, default, the formats it applies to, its group and one line of help.
//! The export panel, `rustfig-cli convert`, the MCP schema and the manual
//! are generated from it. [`export_params`] turns named values into the
//! parameters of `file.export` (fig2dev's option letters among them), so the
//! drivers stay as they are.

use crate::Engine;
use serde_json::{json, Map, Value};

/// The kind of value a setting takes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Kind {
    /// true or false.
    Flag,
    /// One of the names.
    Choice(&'static [&'static str]),
    /// A length with its unit: `0`, `5mm`, `0.1in`, `4pt`, `8px` (a bare
    /// number is points).
    Length,
    /// Two lengths, `x,y`.
    LengthPair,
    /// A number between the bounds.
    Number(f64, f64),
    /// A color: a name, `#rrggbb` or `none`.
    Color,
    /// One line of text.
    Text,
    /// A percentage, or a width or height: `100%`, `12cm w`, `8cm h`.
    Scale,
    /// fig2dev's depth list: `+list` keeps, `-list` drops (`+10,40:50`).
    Depths,
}

/// Where a setting is shown in the panel and listed in the help.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Group {
    Page,
    Text,
    Color,
    Bitmap,
    File,
    Latex,
    /// Format-specific, under "More" in the panel.
    More,
}

impl Group {
    pub fn name(self) -> &'static str {
        match self {
            Group::Page => "Page and size",
            Group::Text => "Text",
            Group::Color => "Color",
            Group::Bitmap => "Bitmaps",
            Group::File => "Kept in the file",
            Group::Latex => "LaTeX languages",
            Group::More => "More",
        }
    }
}

/// A default value.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Def {
    Bool(bool),
    Num(f64),
    Str(&'static str),
}

impl Def {
    pub fn to_json(self) -> Value {
        match self {
            Def::Bool(b) => json!(b),
            Def::Num(n) => json!(n),
            Def::Str(s) => json!(s),
        }
    }
}

/// One export setting.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Setting {
    /// The MCP key, the settings-file key and the CLI flag (`--margin`).
    pub key: &'static str,
    /// The panel's label.
    pub label: &'static str,
    pub kind: Kind,
    pub default: Def,
    /// The export languages it applies to.
    pub formats: &'static [&'static str],
    pub group: Group,
    /// One line: tooltip, `--help`, MCP description, manual row.
    pub help: &'static str,
    /// The fig2dev option letters it replaces.
    pub fig2dev: &'static [char],
}

impl Setting {
    pub fn applies_to(&self, lang: &str) -> bool {
        self.formats.contains(&lang)
    }
}

const PDF: &[&str] = &["pdf"];
const PAGED: &[&str] = &["pdf", "svg"];
const BITMAPS: &[&str] = &["png", "jpeg", "tiff"];
const SCENE: &[&str] = &["pdf", "svg", "png", "jpeg", "tiff"];
const PDF_BITMAPS: &[&str] = &["pdf", "png", "jpeg", "tiff"];
const ALL: &[&str] = &[
    "pdf", "svg", "png", "jpeg", "tiff", "pdftex", "tikz", "pict2e", "asy", "mp", "emf", "dxf",
];
const MARGIN: &[&str] = &["pdf", "png", "jpeg", "tiff", "pdftex", "tikz", "pict2e", "asy"];
const TEX: &[&str] = &["tikz", "pict2e", "asy"];
const FONT: &[&str] = &["pdf", "pdftex", "pict2e", "asy"];

#[allow(clippy::too_many_arguments)]
const fn s(
    key: &'static str,
    label: &'static str,
    kind: Kind,
    default: Def,
    formats: &'static [&'static str],
    group: Group,
    help: &'static str,
    fig2dev: &'static [char],
) -> Setting {
    Setting {
        key,
        label,
        kind,
        default,
        formats,
        group,
        help,
        fig2dev,
    }
}

use Def::{Bool, Num, Str};
use Group::{Bitmap, Color, File, Latex, More, Page, Text};
use Kind::{Choice, Flag, Length, LengthPair, Number, Scale};

/// The page choices: the figure's own size, or a paper size by name (any
/// of xfig's, such as `A4` or `Letter`).
pub const PAGE_CHOICES: &[&str] = &["figure", "paper"];

/// Every export setting, in panel order.
#[rustfmt::skip]
pub const SETTINGS: &[Setting] = &[
    // Page and size.
    s("page", "Page", Kind::Text, Str("figure"), PAGED, Page,
      "figure (as big as the figure), paper (the figure's paper size) or a paper size such as A4 or Letter", &['P', 'z']),
    s("orientation", "Orientation", Choice(&["auto", "portrait", "landscape"]), Str("auto"), PDF, Page,
      "on a paper page: auto follows the figure's setting", &['l', 'p']),
    s("placement", "Placement", Choice(&["figure", "center", "left"]), Str("figure"), PDF, Page,
      "on a paper page: as the figure says, centered, or at the left edge", &['c', 'e']),
    s("offset", "Offset", LengthPair, Str("0,0"), PDF, Page,
      "on a paper page: shift the figure by x,y (lengths with units)", &['x', 'y']),
    s("fit", "Fit", Choice(&["none", "shrink", "fill"]), Str("none"), PDF, Page,
      "on a paper page: scale as set, shrink to the page if larger, or fill the page", &[]),
    s("pages", "Pages", Choice(&["figure", "one", "tile"]), Str("figure"), PDF, Page,
      "on a paper page: as the figure says, one page, or tiles over several pages", &['M', 'o']),
    s("overlap", "Overlap tiles", Flag, Bool(true), PDF, Page,
      "tiled pages overlap", &['O']),
    s("scale", "Scale", Scale, Str("figure"), ALL, Page,
      "figure (the figure's magnification), a percentage, or a target width or height such as 12cm w or 8cm h", &['m', 'Z']),
    s("margin", "Margin", Length, Str("0"), MARGIN, Page,
      "blank margin around the figure: 0, 5mm, 0.1in, 4pt, 8px", &['b']),
    s("area", "Area", Choice(&["whole", "visible"]), Str("whole"), ALL, Page,
      "the whole figure, or only the depths that are shown", &[]),
    s("bounds", "Size by", Choice(&["area", "whole"]), Str("area"), ALL, Page,
      "with area visible: size the result by what is exported, or by the whole figure", &['K']),
    s("depths", "Depths", Kind::Depths, Str(""), ALL, More,
      "keep (+list) or drop (-list) depths, such as +10,40:50", &['D']),
    // Text.
    s("latex_text", "LaTeX text", Choice(&["typeset", "as_written"]), Str("typeset"), SCENE, Text,
      "LaTeX texts typeset by TeX, or drawn as written", &[]),
    s("text_style", "Text style", Choice(&["figure", "size_only", "document"]), Str("figure"), TEX, Text,
      "the figure's font and size, only its size, or the document's font and size", &['F', 'o']),
    s("tex_fonts_only", "TeX fonts only", Flag, Bool(false), TEX, Text,
      "only TeX fonts, even where the figure names standard fonts", &['T']),
    s("escape_tex", "Escape TeX characters", Flag, Bool(true), &["tikz", "asy"], Text,
      "quote characters special to TeX; off passes them through", &['O']),
    s("font_size", "Font size", Number(0.1, 1000.0), Num(0.0), ALL, More,
      "every text at this size in points (0: as the figure says)", &['s']),
    s("default_font", "Default font", Kind::Text, Str(""), FONT, More,
      "the font replacing the default font", &['f']),
    // Color.
    s("background", "Background", Kind::Color, Str("none"), PDF_BITMAPS, Color,
      "none (transparent in PNG and TIFF, white in JPEG) or a color", &['g']),
    s("grayscale", "Grayscale", Flag, Bool(false), PDF_BITMAPS, Color,
      "convert all colors to gray", &['N']),
    s("grid", "Grid", Kind::Text, Str("none"), PDF_BITMAPS, Color,
      "a light gray grid: minor[:major] with a unit, such as 0.25:1in or 5:10mm", &['G']),
    s("black_from_document", "Black from the document", Flag, Bool(false), &["pict2e", "tikz"], Color,
      "black lines and texts take the document's text color", &['C']),
    // Bitmaps.
    s("resolution", "Resolution (dpi)", Number(10.0, 2400.0), Num(300.0), BITMAPS, Bitmap,
      "dots per inch", &[]),
    s("antialias", "Antialias", Flag, Bool(true), BITMAPS, Bitmap,
      "smooth edges", &['S']),
    s("quality", "Quality", Number(1.0, 100.0), Num(90.0), &["jpeg"], Bitmap,
      "JPEG quality, 1 to 100", &['q']),
    // Kept in the file.
    s("embed_figure", "Embed the figure", Flag, Bool(false), &["pdf", "svg", "png"], File,
      "store the figure in the file, so File > Open reads it back", &[]),
    s("title", "Title", Kind::Text, Str(""), PDF, File,
      "the document title (the figure's name when empty)", &['n']),
    // LaTeX languages.
    s("standalone", "Standalone document", Flag, Bool(false), &["pict2e", "tikz"], Latex,
      "a complete LaTeX document", &['P']),
    s("graphics_path", "Graphics path", Kind::Text, Str(""), TEX, Latex,
      "folder prefix for included pictures", &['i']),
    s("strip_extension", "Strip picture extensions", Flag, Bool(false), TEX, Latex,
      "include pictures without their file extension", &['w']),
    s("arrowheads", "Arrowheads", Kind::Text, Str("figure"), &["pict2e"], Latex,
      "figure (as drawn), latex (LaTeX's for all), or an arrow type number for LaTeX's on that type", &['r', 'R']),
    s("splines", "Splines", Choice(&["guide", "hobby", "exact"]), Str("guide"), &["asy"], Latex,
      "guide (the figure's points), hobby (Hobby's curve), exact (within 0.5 units)", &['S']),
    // Format-specific.
    s("pdf_version", "PDF version", Number(1.0, 7.0), Num(0.0), PDF, More,
      "the PDF minor version, 1 to 7 (0: the default)", &['Y']),
    s("tex_scaling", "Scalable from TeX", Flag, Bool(true), &["tikz"], More,
      "code that lets the TeX file scale the figure", &['W']),
    s("comments", "Comments", Flag, Bool(false), &["pict2e", "tikz"], More,
      "comments in the output", &['v']),
    s("mp_multipage", "One figure per depth", Flag, Bool(false), &["mp"], More,
      "MetaPost: one figure for each depth", &['M']),
    s("mp_old_mode", "Without LaTeX", Flag, Bool(false), &["mp"], More,
      "MetaPost: old mode, no LaTeX", &['o']),
    s("mp_prologues", "Prologues", Number(0.0, 3.0), Num(-1.0), &["mp"], More,
      "MetaPost: add prologues:=number (-1: none)", &['p']),
    s("mp_header", "Header file", Kind::Text, Str(""), &["mp"], More,
      "MetaPost: a file whose content becomes an additional header", &['d']),
    s("mp_input", "Input file", Kind::Text, Str(""), &["mp"], More,
      "MetaPost: a file included with \\input", &['i']),
    s("emf_level", "Compatibility", Choice(&["winnt", "win98", "win95"]), Str("winnt"), &["emf"], More,
      "EMF: the Windows version to be compatible with", &['l']),
    s("emf_round_arrows", "Arrowheads for rounding viewers", Flag, Bool(false), &["emf"], More,
      "EMF: place arrowheads for viewers that draw them rounded", &['r']),
    s("dxf_font_table", "Font table", Kind::Text, Str(""), &["dxf"], More,
      "DXF: a file with text character specifications", &['f']),
];

/// fig2dev options of kept languages that no setting replaces, and why
/// (driver, letter, reason).
pub const FIG2DEV_ONLY: &[(&str, char, &str)] = &[
    ("pdf", 'F', "true font sizes are always on, as xfig passes -F"),
    ("png", 'F', "true font sizes are always on, as xfig passes -F"),
    ("jpeg", 'F', "true font sizes are always on, as xfig passes -F"),
    ("tiff", 'F', "true font sizes are always on, as xfig passes -F"),
    ("png", 'g', "replaced by background for every bitmap"),
    ("pdftex_t", 'p', "RustFig names the graphics file itself"),
    ("pdftex_t", 'F', "the combined export keeps the figure's fonts"),
    (
        "pdftex_t",
        'f',
        "the combined export passes default_font to the graphics",
    ),
];

/// The setting `key`.
pub fn setting(key: &str) -> Option<&'static Setting> {
    SETTINGS.iter().find(|s| s.key == key)
}

/// The settings of export language `lang`, in panel order.
pub fn settings_for(lang: &str) -> impl Iterator<Item = &'static Setting> + '_ {
    SETTINGS.iter().filter(move |s| s.applies_to(lang))
}

/// The kind as the MCP schema and `file.export_formats` describe it.
pub fn kind_json(k: Kind) -> Value {
    match k {
        Kind::Flag => json!({"type": "flag"}),
        Kind::Choice(names) => json!({"type": "choice", "choices": names}),
        Kind::Length => json!({"type": "length"}),
        Kind::LengthPair => json!({"type": "length_pair"}),
        Kind::Number(lo, hi) => json!({"type": "number", "min": lo, "max": hi}),
        Kind::Color => json!({"type": "color"}),
        Kind::Text => json!({"type": "text"}),
        Kind::Scale => json!({"type": "scale"}),
        Kind::Depths => json!({"type": "depths"}),
    }
}

/// The manual's table of the settings (`docs/manual/export.md`, between
/// its `settings-table` markers), in table order.
pub fn manual_table() -> String {
    let mut out = String::from("| Setting | Flag | Values | Formats | What it does |\n|---|---|---|---|---|\n");
    for s in SETTINGS {
        let values = match s.kind {
            Kind::Flag => "on, off".to_string(),
            Kind::Choice(c) => c.iter().map(|n| n.replace('_', " ")).collect::<Vec<_>>().join(", "),
            Kind::Number(lo, hi) => format!("{lo} to {hi}"),
            Kind::Length => "a length".into(),
            Kind::LengthPair => "two lengths x,y".into(),
            Kind::Color => "a color or none".into(),
            Kind::Text => "text".into(),
            Kind::Scale => "figure, a percentage, a width or height".into(),
            Kind::Depths => "+list or -list".into(),
        };
        let default = match s.default {
            Def::Bool(b) => if b { "on" } else { "off" }.to_string(),
            Def::Num(n) => format!("{n}"),
            Def::Str("") => "empty".into(),
            Def::Str(t) => t.replace('_', " "),
        };
        out.push_str(&format!(
            "| {} ({}) | `--{}` | {values}; default {default} | {} | {} |\n",
            s.label,
            s.group.name(),
            s.key.replace('_', "-"),
            s.formats.join(", "),
            s.help.replace('|', "\\|"),
        ));
    }
    out
}

/// A length in inches; `px` is a pixel at `dpi`, a bare number points.
pub fn parse_length(text: &str, dpi: f64) -> Result<f64, String> {
    let t = text.trim();
    let err = || format!("{text:?} is not a length (such as 0, 5mm, 0.1in, 4pt or 8px)");
    let split = t.find(|c: char| c.is_ascii_alphabetic()).unwrap_or(t.len());
    let (num, unit) = (
        t.get(..split).ok_or_else(err)?.trim(),
        t.get(split..).ok_or_else(err)?.trim(),
    );
    let v: f64 = num.parse().map_err(|_| err())?;
    let per_inch = match unit.to_ascii_lowercase().as_str() {
        "" | "pt" => 72.0,
        "in" => 1.0,
        "cm" => 2.54,
        "mm" => 25.4,
        "px" if dpi > 0.0 => dpi,
        _ => return Err(err()),
    };
    let inches = v / per_inch;
    if inches.is_finite() && inches.abs() <= 1000.0 {
        Ok(inches)
    } else {
        Err(err())
    }
}

/// `v` as text (strings as they are, numbers written out).
fn text_of(v: &Value) -> Option<String> {
    match v {
        Value::String(s) => Some(s.clone()),
        Value::Number(n) => Some(n.to_string()),
        _ => None,
    }
}

/// Check `v` against the setting's kind; the value normalized.
pub fn check(set: &Setting, v: &Value) -> Result<Value, String> {
    let key = set.key;
    let text = || text_of(v).ok_or_else(|| format!("{key} takes text"));
    match set.kind {
        Kind::Flag => match v {
            Value::Bool(b) => Ok(json!(b)),
            Value::String(t) if matches!(t.as_str(), "on" | "true" | "yes") => Ok(json!(true)),
            Value::String(t) if matches!(t.as_str(), "off" | "false" | "no") => Ok(json!(false)),
            _ => Err(format!("{key} takes on or off")),
        },
        Kind::Choice(names) => {
            let t = text()?;
            let t = t.trim().replace([' ', '-'], "_").to_ascii_lowercase();
            names
                .iter()
                .find(|n| **n == t)
                .map(|n| json!(n))
                .ok_or_else(|| format!("{key} is one of {}", names.join(", ")))
        }
        Kind::Number(lo, hi) => {
            let n = match v {
                Value::Number(n) => n.as_f64(),
                Value::String(t) => t.trim().parse().ok(),
                _ => None,
            }
            .filter(|n: &f64| n.is_finite());
            match n {
                Some(n) if (lo..=hi).contains(&n) || Def::Num(n) == set.default => Ok(json!(n)),
                _ => Err(format!("{key} takes a number from {lo} to {hi}")),
            }
        }
        Kind::Length => {
            let t = text()?;
            parse_length(&t, 300.0)?;
            Ok(json!(t.trim()))
        }
        Kind::LengthPair => {
            let t = text()?;
            let (a, b) = t.split_once(',').ok_or_else(|| format!("{key} takes x,y lengths"))?;
            parse_length(a, 300.0)?;
            parse_length(b, 300.0)?;
            Ok(json!(t.trim()))
        }
        Kind::Text | Kind::Color | Kind::Scale | Kind::Depths => {
            let t = text()?;
            if t.len() > 4096 || t.chars().any(char::is_control) {
                return Err(format!("{key} must be one line"));
            }
            Ok(json!(t.trim()))
        }
    }
}

fn str_of(v: &Value) -> &str {
    v.as_str().unwrap_or("")
}

/// A number as an option argument (`2`, not `2.0`, for whole numbers).
fn num_text(v: f64) -> String {
    if v.fract() == 0.0 && v.abs() < 1e15 {
        format!("{}", v as i64)
    } else {
        format!("{}", (v * 1000.0).round() / 1000.0)
    }
}

/// The `file.export` parameters for export language `lang` from named
/// settings (`values`: key to value). Unknown keys, settings `lang` does
/// not take and bad values are errors.
pub fn export_params(e: &Engine, lang: &str, values: &Map<String, Value>) -> Result<Map<String, Value>, String> {
    let mut v: Map<String, Value> = Map::new();
    for (k, val) in values {
        let set = setting(k).ok_or_else(|| {
            let known: Vec<&str> = settings_for(lang).map(|s| s.key).collect();
            format!("no export setting {k:?}; {lang} takes: {}", known.join(", "))
        })?;
        if !set.applies_to(lang) {
            return Err(format!("{k} does not apply to {lang}"));
        }
        v.insert(k.clone(), check(set, val)?);
    }
    let get = |k: &str| {
        v.get(k)
            .cloned()
            .or_else(|| setting(k).filter(|s| s.applies_to(lang)).map(|s| s.default.to_json()))
    };
    let mut out = Map::new();
    let mut opts = Map::new();
    let bitmap = BITMAPS.contains(&lang);
    let settings = &e.doc().settings;
    let metric = settings.units == rustfig_model::Units::Metric;

    // Resolution first: lengths in px and the bitmap margin depend on it.
    let dpi = get("resolution").and_then(|r| r.as_f64()).unwrap_or(300.0);
    if bitmap {
        out.insert("dpi".into(), json!(dpi));
    }

    // Page.
    let paper = match get("page").as_ref().map(str_of) {
        None | Some("") | Some("figure") => None,
        Some("paper") => Some(settings.paper),
        Some(name) => Some(
            rustfig_model::PaperSize::from_name(name.trim())
                .ok_or_else(|| format!("page is figure or a paper size such as A4 or Letter (got {name:?})"))?,
        ),
    };
    let mut scale_pct = None;
    if let Some(p) = paper {
        if lang == "pdf" {
            opts.insert("P".into(), json!(true));
        }
        opts.insert("z".into(), json!(p.name()));
        let landscape = match get("orientation").as_ref().map(str_of) {
            Some("portrait") => {
                opts.insert("p".into(), json!("1"));
                false
            }
            Some("landscape") => {
                opts.insert("l".into(), json!("1"));
                true
            }
            _ => settings.orientation == rustfig_model::Orientation::Landscape,
        };
        match get("placement").as_ref().map(str_of) {
            Some("center") => {
                opts.insert("c".into(), json!(true));
            }
            Some("left") => {
                opts.insert("e".into(), json!(true));
            }
            _ => {}
        }
        if let Some(off) = get("offset").as_ref().map(str_of) {
            if let Some((a, b)) = off.split_once(',') {
                let (x, y) = (parse_length(a, dpi)? * 72.0, parse_length(b, dpi)? * 72.0);
                if x.round() != 0.0 {
                    opts.insert("x".into(), json!(x.round()));
                }
                if y.round() != 0.0 {
                    opts.insert("y".into(), json!(y.round()));
                }
            }
        }
        let fit = get("fit");
        if let Some(f @ ("shrink" | "fill")) = fit.as_ref().map(str_of) {
            if let Some(b) = e.doc().export_bounds() {
                let r = rustfig_geom::Rect::new(
                    rustfig_geom::Point::new(f64::from(b.x1.min(b.x2)), f64::from(b.y1.min(b.y2))),
                    rustfig_geom::Point::new(f64::from(b.x1.max(b.x2)), f64::from(b.y1.max(b.y2))),
                );
                if let Some(m) = crate::export_panel::fit_page(&r, p, landscape, settings.units) {
                    scale_pct = Some(if f == "shrink" { m.min(100.0) } else { m });
                }
            }
        }
        match get("pages").as_ref().map(str_of) {
            Some("one") => {
                opts.insert("o".into(), json!(true));
            }
            Some("tile") => {
                opts.insert("M".into(), json!(true));
            }
            _ if settings.multiple_pages && lang == "pdf" => {
                opts.insert("M".into(), json!(true));
            }
            _ => {}
        }
        if opts.contains_key("M") && get("overlap").and_then(|o| o.as_bool()).unwrap_or(true) {
            opts.insert("O".into(), json!(true));
        }
    }

    // Scale: a percentage, or -Z for a width or height.
    let mut mag_frac = 1.0;
    if let Some(t) = get("scale")
        .as_ref()
        .map(str_of)
        .filter(|t| !t.trim().eq_ignore_ascii_case("figure"))
    {
        let t = t.trim().to_ascii_lowercase();
        let compact: String = t.chars().filter(|c| !c.is_whitespace()).collect();
        let dim = compact.chars().last().filter(|c| matches!(c, 'w' | 'h'));
        if let Some(d) = dim {
            let len = compact.get(..compact.len() - 1).unwrap_or("");
            let inches = parse_length(len, dpi)?;
            if inches <= 0.0 {
                return Err("scale: the width or height must be positive".into());
            }
            let size = if metric { inches * 2.54 } else { inches };
            opts.insert("Z".into(), json!(format!("{}{d}", num_text(size))));
        } else {
            let pct: f64 = compact
                .trim_end_matches('%')
                .parse()
                .ok()
                .filter(|p: &f64| p.is_finite() && *p > 0.0 && *p <= 100_000.0)
                .ok_or_else(|| format!("scale is a percentage, or a width or height such as 12cm w (got {t:?})"))?;
            if scale_pct.is_none() {
                scale_pct = Some(pct);
            }
        }
    }
    if let Some(pct) = scale_pct {
        mag_frac = pct / 100.0;
        out.insert("magnification".into(), json!(pct));
    }

    // Margin: points, or 1/80 inch before magnification in bitmaps.
    if let Some(m) = get("margin").as_ref().map(str_of) {
        let inches = parse_length(m, dpi)?;
        if inches != 0.0 {
            let b = if bitmap {
                inches * 80.0 / mag_frac
            } else {
                inches * 72.0
            };
            opts.insert("b".into(), json!(num_text(b)));
        }
    }

    // Area.
    if get("area").as_ref().map(str_of) == Some("visible") {
        out.insert("active_layers_only".into(), json!(true));
        out.insert(
            "whole_figure_bounds".into(),
            json!(get("bounds").as_ref().map(str_of) == Some("whole")),
        );
    }
    if let Some(d) = get("depths").as_ref().map(str_of).filter(|d| !d.is_empty()) {
        rustfig_export::options::DepthFilter::parse(d)?;
        opts.insert("D".into(), json!(d));
        if get("bounds").as_ref().map(str_of) != Some("whole") {
            opts.insert("K".into(), json!(true));
        }
    }

    // Text.
    if let Some(t) = get("latex_text") {
        out.insert("typeset_latex".into(), json!(str_of(&t) == "typeset"));
    }
    match get("text_style").as_ref().map(str_of) {
        Some("size_only") => {
            opts.insert("F".into(), json!(true));
        }
        Some("document") => {
            opts.insert("F".into(), json!(true));
            opts.insert("o".into(), json!(true));
        }
        _ => {}
    }
    let flag = |k: &str| get(k).and_then(|f| f.as_bool()).unwrap_or(false);
    if flag("tex_fonts_only") {
        opts.insert("T".into(), json!(true));
    }
    if v.contains_key("escape_tex") && !flag("escape_tex") {
        opts.insert("O".into(), json!(true));
    }
    if let Some(n) = get("font_size").and_then(|n| n.as_f64()).filter(|n| *n > 0.0) {
        opts.insert("s".into(), json!(n));
    }
    if let Some(f) = get("default_font").as_ref().map(str_of).filter(|f| !f.is_empty()) {
        opts.insert("f".into(), json!(f));
    }

    // Color.
    if let Some(bg) = get("background").as_ref().map(str_of) {
        if !bg.eq_ignore_ascii_case("none") && !bg.is_empty() {
            let c = e
                .doc()
                .parse_color(bg)
                .map(|c| e.doc().rgb(c))
                .ok_or_else(|| format!("background: {bg:?} is not a color"))?;
            out.insert("background".into(), json!(c.to_hex()));
        }
    }
    if flag("grayscale") {
        opts.insert("N".into(), json!(true));
    }
    if let Some(g) = get("grid").as_ref().map(str_of) {
        if !g.eq_ignore_ascii_case("none") && !g.is_empty() {
            opts.insert("G".into(), json!(g));
        }
    }
    if flag("black_from_document") {
        opts.insert("C".into(), json!("0"));
    }

    // Bitmaps.
    if bitmap {
        let on = get("antialias").and_then(|a| a.as_bool()).unwrap_or(true);
        opts.insert("smoothing".into(), json!(if on { 4 } else { 1 }));
    }
    if let Some(q) = get("quality").and_then(|q| q.as_f64()) {
        opts.insert("quality".into(), json!(q.round()));
    }

    // Kept in the file.
    if flag("embed_figure") {
        out.insert("embed".into(), json!(true));
    }
    if let Some(t) = get("title").as_ref().map(str_of).filter(|t| !t.is_empty()) {
        opts.insert("n".into(), json!(t));
    }

    // LaTeX languages.
    if flag("standalone") {
        opts.insert("P".into(), json!(true));
    }
    if let Some(p) = get("graphics_path").as_ref().map(str_of).filter(|p| !p.is_empty()) {
        opts.insert("i".into(), json!(p));
    }
    if flag("strip_extension") {
        opts.insert("w".into(), json!(true));
    }
    match get("arrowheads").as_ref().map(str_of) {
        None | Some("") | Some("figure") => {}
        Some("latex") => {
            opts.insert("r".into(), json!(true));
        }
        Some(n) => {
            let t: u32 = n
                .parse()
                .ok()
                .filter(|t| *t <= 14)
                .ok_or_else(|| format!("arrowheads is figure, latex or an arrow type 0 to 14 (got {n:?})"))?;
            opts.insert("R".into(), json!(t.to_string()));
        }
    }
    if let Some(sp) = get("splines").as_ref().map(str_of).filter(|s| *s != "guide") {
        opts.insert("S".into(), json!(sp));
    }

    // Format-specific.
    if let Some(n) = get("pdf_version").and_then(|n| n.as_f64()).filter(|n| *n >= 1.0) {
        opts.insert("Y".into(), json!(n.round()));
    }
    if v.contains_key("tex_scaling") && !flag("tex_scaling") {
        opts.insert("W".into(), json!(true));
    }
    if flag("comments") {
        opts.insert("v".into(), json!(true));
    }
    if flag("mp_multipage") {
        opts.insert("M".into(), json!(true));
    }
    if flag("mp_old_mode") {
        opts.insert("o".into(), json!(true));
    }
    if let Some(n) = get("mp_prologues").and_then(|n| n.as_f64()).filter(|n| *n >= 0.0) {
        opts.insert("p".into(), json!(num_text(n.round())));
    }
    for (k, letter) in [("mp_header", "d"), ("mp_input", "i"), ("dxf_font_table", "f")] {
        if let Some(f) = get(k).as_ref().map(str_of).filter(|f| !f.is_empty()) {
            opts.insert(letter.into(), json!(f));
        }
    }
    if let Some(l) = get("emf_level").as_ref().map(str_of).filter(|l| *l != "winnt") {
        opts.insert("l".into(), json!(l));
    }
    if flag("emf_round_arrows") {
        opts.insert("r".into(), json!(true));
    }

    if !opts.is_empty() {
        out.insert("options".into(), Value::Object(opts));
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use rustfig_export::drivers::help::help;
    use rustfig_export::options::OPTIONS;

    /// The drivers of the kept languages and the export language each
    /// belongs to.
    const DRIVERS: &[(&str, &str)] = &[
        ("pdf", "pdf"),
        ("svg", "svg"),
        ("png", "png"),
        ("jpeg", "jpeg"),
        ("tiff", "tiff"),
        ("tikz", "tikz"),
        ("pict2e", "pict2e"),
        ("asy", "asy"),
        ("pdftex_t", "pdftex"),
        ("mp", "mp"),
        ("emf", "emf"),
        ("dxf", "dxf"),
    ];

    #[test]
    fn every_fig2dev_option_of_a_kept_language_has_a_setting_or_a_reason() {
        for &(drv, lang) in DRIVERS {
            let mut letters: Vec<char> = OPTIONS
                .iter()
                .filter(|o| o.applies_to(drv) && o.effective_for(drv))
                .map(|o| o.letter)
                .collect();
            letters.extend(help(drv).map_or(&[][..], |h| h.options).iter().map(|o| o.letter));
            for c in letters {
                let set = SETTINGS.iter().any(|s| s.fig2dev.contains(&c) && s.applies_to(lang));
                let only = FIG2DEV_ONLY.iter().any(|(d, l, _)| *d == drv && *l == c);
                assert!(set || only, "{drv} -{c}: no setting and no reason");
            }
        }
    }

    #[test]
    fn keys_unique_and_defaults_valid() {
        for (i, a) in SETTINGS.iter().enumerate() {
            assert!(SETTINGS.iter().skip(i + 1).all(|b| b.key != a.key), "{}", a.key);
            assert!(!a.formats.is_empty() && !a.help.is_empty(), "{}", a.key);
            for f in a.formats {
                assert!(rustfig_export::languages::language(f).is_some(), "{}: {f}", a.key);
            }
            check(a, &a.default.to_json()).unwrap_or_else(|e| panic!("{}: {e}", a.key));
        }
    }

    #[test]
    fn defaults_export_without_options_but_the_bitmap_basics() {
        let e = Engine::new();
        for &(_, lang) in DRIVERS {
            let defaults: Map<String, Value> = settings_for(lang)
                .map(|s| (s.key.to_string(), s.default.to_json()))
                .collect();
            let p = export_params(&e, lang, &defaults).unwrap_or_else(|err| panic!("{lang}: {err}"));
            let opts = p.get("options").and_then(Value::as_object).cloned().unwrap_or_default();
            let expected: Vec<&str> = match lang {
                "png" | "jpeg" | "tiff" => vec!["smoothing"],
                _ => vec![],
            };
            let mut got: Vec<&str> = opts.keys().map(String::as_str).filter(|k| *k != "quality").collect();
            got.sort_unstable();
            assert_eq!(got, expected, "{lang}");
            assert_eq!(p.get("dpi").is_some(), BITMAPS.contains(&lang), "{lang}");
        }
    }

    /// The manual's table is the one this table makes.
    #[test]
    fn the_manual_lists_every_setting() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/manual/export.md");
        let text = std::fs::read_to_string(&path).unwrap_or_default();
        let start = "<!-- settings-table: generated from crates/engine/src/export/settings.rs -->\n";
        let i = text.find(start).map(|i| i + start.len()).unwrap_or(0);
        let j = text.find("<!-- /settings-table -->").unwrap_or(0);
        let table = manual_table();
        // `RUSTFIG_WRITE_MANUAL=1` writes the table into the manual.
        if std::env::var_os("RUSTFIG_WRITE_MANUAL").is_some() && i > 0 && j >= i {
            let new = format!("{}{table}{}", text.get(..i).unwrap_or(""), text.get(j..).unwrap_or(""));
            std::fs::write(&path, new).unwrap_or_default();
            return;
        }
        assert_eq!(
            text.get(i..j).unwrap_or(""),
            table,
            "docs/manual/export.md: replace the table between the markers with export::settings::manual_table()"
        );
    }

    #[test]
    fn lengths_with_units() {
        let near = |a: f64, b: f64| (a - b).abs() < 1e-9;
        assert!(near(parse_length("72", 300.0).unwrap(), 1.0));
        assert!(near(parse_length("2.54cm", 300.0).unwrap(), 1.0));
        assert!(near(parse_length("25.4 mm", 300.0).unwrap(), 1.0));
        assert!(near(parse_length("300px", 300.0).unwrap(), 1.0));
        assert!(near(parse_length("0.5in", 300.0).unwrap(), 0.5));
        assert!(parse_length("5furlongs", 300.0).is_err());
        assert!(parse_length("1e9in", 300.0).is_err());
        assert!(parse_length("NaNin", 300.0).is_err());
    }

    #[test]
    fn named_settings_become_fig2dev_letters() {
        let mut e = Engine::new();
        e.execute(
            "shape.rectangle",
            &json!({"x": 0, "y": 0, "width": 2400, "height": 1200}),
        )
        .unwrap_or_default();
        let p = |lang: &str, v: Value| {
            let m = v.as_object().cloned().unwrap_or_default();
            export_params(&e, lang, &m)
        };
        let r = p(
            "pdf",
            json!({"page": "A4", "orientation": "landscape", "placement": "center",
            "margin": "5mm", "pages": "tile", "background": "red", "offset": "1in,0"}),
        )
        .unwrap();
        let o = &r["options"];
        assert_eq!(o["P"], json!(true));
        assert_eq!(o["z"], json!("A4"));
        assert_eq!(o["l"], json!("1"));
        assert_eq!(o["c"], json!(true));
        assert_eq!(o["M"], json!(true));
        assert_eq!(o["O"], json!(true));
        assert_eq!(o["x"], json!(72.0));
        assert_eq!(o["b"], json!("14.173"));
        assert_eq!(r["background"], json!("#ff0000"));
        // 5mm in a 300 dpi PNG: 1/80 inch units before magnification.
        let r = p("png", json!({"margin": "0.5in", "resolution": 150})).unwrap();
        assert_eq!(r["options"]["b"], json!("40"));
        assert_eq!(r["dpi"], json!(150.0));
        let r = p("png", json!({"antialias": false})).unwrap();
        assert_eq!(r["options"]["smoothing"], json!(1));
        // Scale.
        assert_eq!(
            p("svg", json!({"scale": "150%"})).unwrap()["magnification"],
            json!(150.0)
        );
        assert_eq!(
            p("svg", json!({"scale": "4in w"})).unwrap()["options"]["Z"],
            json!("4w")
        );
        assert!(p("svg", json!({"scale": "big"})).is_err());
        // Fit: the page decides the magnification.
        let r = p("pdf", json!({"page": "Letter", "fit": "fill"})).unwrap();
        // The figure's box (a Letter page here) on Letter with half an inch all round.
        let m = r["magnification"].as_f64().unwrap_or(0.0);
        assert!((m - 1500.0 / 17.0).abs() < 1e-6, "{m}");
        let r = p("pdf", json!({"page": "Letter", "fit": "shrink"})).unwrap();
        assert_eq!(r["magnification"], json!(m));
        assert!(p("pdf", json!({"page": "Letter"}))
            .unwrap()
            .get("magnification")
            .is_none());
        // LaTeX languages.
        let r = p(
            "tikz",
            json!({"text_style": "document", "escape_tex": false, "standalone": true}),
        )
        .unwrap();
        for c in ["F", "o", "O", "P"] {
            assert_eq!(r["options"][c], json!(true), "{c}");
        }
        assert_eq!(
            p("pict2e", json!({"arrowheads": "3"})).unwrap()["options"]["R"],
            json!("3")
        );
        assert!(p("pict2e", json!({"arrowheads": "99"})).is_err());
        assert_eq!(
            p("asy", json!({"splines": "hobby"})).unwrap()["options"]["S"],
            json!("hobby")
        );
        // Errors: unknown, not for this language, bad values.
        assert!(p("pdf", json!({"wobble": 1})).is_err());
        assert!(p("svg", json!({"quality": 50})).is_err());
        assert!(p("jpeg", json!({"quality": 500})).is_err());
        assert!(p("pdf", json!({"page": "Napkin"})).is_err());
        assert!(p("pdf", json!({"margin": "lots"})).is_err());
        assert!(p("pdf", json!({"title": "a\nb"})).is_err());
        assert!(p("pdf", json!({"depths": "+x"})).is_err());
    }
}
