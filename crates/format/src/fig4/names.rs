//! Fig 4's names for the model's numbers (`docs/fig4.md` sections 4, 6,
//! 9): dash kinds, caps, joins, fills and patterns, arrowheads, LaTeX
//! looks. Each mapping has its inverse for the reader.

use rustfig_base::text::ps_font_name;
use rustfig_model::{CapStyle, Color, JoinStyle, Justify, LineKind, SplineKind, Style, Text};

/// A LaTeX text's size when none is written: `normalsize` of a 10 pt document.
pub const LATEX_DEFAULT_SIZE: f64 = 10.0;
/// A font text's size when none is written.
pub const FONT_DEFAULT_SIZE: f64 = 12.0;

pub fn dash_name(k: LineKind) -> &'static str {
    match k {
        LineKind::Default | LineKind::Solid => "solid",
        LineKind::Dashed => "dashed",
        LineKind::Dotted => "dotted",
        LineKind::DashDotted => "dash-dot",
        LineKind::DashDoubleDotted => "dash-dot-dot",
        LineKind::DashTripleDotted => "dash-triple-dot",
    }
}

pub fn dash_from(s: &str) -> Option<LineKind> {
    Some(match s {
        "solid" => LineKind::Solid,
        "dashed" => LineKind::Dashed,
        "dotted" => LineKind::Dotted,
        "dash-dot" => LineKind::DashDotted,
        "dash-dot-dot" => LineKind::DashDoubleDotted,
        "dash-triple-dot" => LineKind::DashTripleDotted,
        _ => return None,
    })
}

/// xfig's dash length or dot gap for a dash kind, in 1/80 inch (its
/// `cur_dashlength` 4 and `cur_dotgap` 3).
pub fn default_dash_length(k: LineKind) -> f64 {
    match k {
        LineKind::Default | LineKind::Solid => 0.0,
        LineKind::Dotted => 3.0,
        _ => 4.0,
    }
}

pub fn cap_name(c: CapStyle) -> Option<&'static str> {
    match c {
        CapStyle::Butt => None,
        CapStyle::Round => Some("round"),
        CapStyle::Projecting => Some("square"),
    }
}

pub fn cap_from(s: &str) -> Option<CapStyle> {
    Some(match s {
        "butt" => CapStyle::Butt,
        "round" => CapStyle::Round,
        "square" => CapStyle::Projecting,
        _ => return None,
    })
}

pub fn join_name(j: JoinStyle) -> Option<&'static str> {
    match j {
        JoinStyle::Miter => None,
        JoinStyle::Round => Some("round"),
        JoinStyle::Bevel => Some("bevel"),
    }
}

pub fn join_from(s: &str) -> Option<JoinStyle> {
    Some(match s {
        "miter" => JoinStyle::Miter,
        "round" => JoinStyle::Round,
        "bevel" => JoinStyle::Bevel,
        _ => return None,
    })
}

pub fn align_name(j: Justify) -> Option<&'static str> {
    match j {
        Justify::Left => None,
        Justify::Center => Some("center"),
        Justify::Right => Some("right"),
    }
}

pub fn align_from(s: &str) -> Option<Justify> {
    Some(match s {
        "left" => Justify::Left,
        "center" => Justify::Center,
        "right" => Justify::Right,
        _ => return None,
    })
}

pub fn spline_kind_name(k: SplineKind) -> &'static str {
    match k {
        SplineKind::Approximated => "approximated",
        SplineKind::Interpolated => "interpolated",
        SplineKind::X => "x",
    }
}

pub fn spline_kind_from(s: &str) -> Option<SplineKind> {
    Some(match s {
        "approximated" => SplineKind::Approximated,
        "interpolated" => SplineKind::Interpolated,
        "x" => SplineKind::X,
        _ => return None,
    })
}

/// xfig's patterns 41–62 by name.
pub const PATTERNS: [&str; 22] = [
    "left30",
    "right30",
    "crosshatch30",
    "left45",
    "right45",
    "crosshatch45",
    "bricks",
    "vertical-bricks",
    "horizontal",
    "vertical",
    "crosshatch",
    "shingles-right",
    "shingles-left",
    "vertical-shingles-1",
    "vertical-shingles-2",
    "fish-scales",
    "small-fish-scales",
    "circles",
    "hexagons",
    "octagons",
    "treads",
    "vertical-treads",
];

/// A fill as Fig 4 writes it.
pub enum Fill {
    None,
    Level { color: Color, level: i32 },
    Pattern { color: Color, pattern: &'static str },
}

/// The fill of a style (section 6): xfig's area fill as a level. For
/// black, xfig's 0–20 run from white to black; for white, from black to
/// white (both become `fill=black` with a level); for other colors 0–19
/// are shades (levels 200…105), 20 the color, 21–40 tints (95…0).
pub fn fill_of(s: &Style) -> Fill {
    let af = s.area_fill;
    if af < 0 {
        return Fill::None;
    }
    if (41..=62).contains(&af) {
        let pattern = PATTERNS.get((af - 41) as usize).copied().unwrap_or("left30");
        return Fill::Pattern {
            color: s.fill_color,
            pattern,
        };
    }
    let af = af.min(40);
    if s.fill_color.is_xfig_black() {
        return Fill::Level {
            color: Color::BLACK,
            level: af.min(20) * 5,
        };
    }
    if s.fill_color.is_xfig_white() {
        if af >= 20 {
            return Fill::Level {
                color: Color::WHITE,
                level: 100,
            };
        }
        return Fill::Level {
            color: Color::BLACK,
            level: 100 - af * 5,
        };
    }
    let level = if af <= 20 { 200 - af * 5 } else { 100 - (af - 20) * 5 };
    Fill::Level {
        color: s.fill_color,
        level,
    }
}

/// The inverse of [`fill_of`]: the style's fill color and area fill.
pub fn style_fill(color: Color, level: i32, pattern: Option<usize>) -> (Color, i32) {
    if let Some(p) = pattern {
        return (color, 41 + p as i32);
    }
    let level = level.clamp(0, 200);
    let fifth = |v: i32| (f64::from(v) / 5.0).round() as i32;
    if color.is_xfig_black() {
        return (Color::BLACK, fifth(level.min(100)));
    }
    if color.is_xfig_white() {
        if level <= 100 {
            return (Color::WHITE, 20);
        }
        // White mixed with black: a gray.
        return (Color::BLACK, fifth(200 - level));
    }
    if level >= 100 {
        (color, fifth(200 - level).clamp(0, 20))
    } else {
        (color, (20 + fifth(100 - level)).clamp(20, 40))
    }
}

/// The arrowhead names by xfig's types 0–14 (`u_draw.c`'s `arrow_shapes`),
/// for the types whose style picks a shape.
const FIXED: [(&str, i32, i32); 7] = [
    ("stick", 0, 0),
    ("circle", 5, 0),
    ("dot", 5, 1),
    ("wye", 13, 0),
    ("bar", 13, 1),
    ("fork", 14, 0),
    ("backward-fork", 14, 1),
];

/// Types whose style is hollow (0) or filled (1).
const FILLABLE: [(&str, i32); 11] = [
    ("triangle", 1),
    ("concave", 2),
    ("convex", 3),
    ("diamond", 4),
    ("half-circle", 6),
    ("square", 7),
    ("reverse-triangle", 8),
    ("half-filled-concave", 9),
    ("half-triangle", 10),
    ("half-concave", 11),
    ("half-convex", 12),
];

/// An arrowhead's `kind` and, where the style means filled, `filled`.
pub fn arrow_kind(kind: i32, style: i32) -> (String, Option<bool>) {
    let style = i32::from(style != 0);
    if kind == 0 {
        return ("stick".into(), None);
    }
    if let Some((n, _, _)) = FIXED.iter().find(|(_, k, s)| *k == kind && *s == style) {
        return ((*n).into(), None);
    }
    if let Some((n, _)) = FILLABLE.iter().find(|(_, k)| *k == kind) {
        return ((*n).into(), Some(style == 1));
    }
    (kind.to_string(), Some(style == 1))
}

/// The inverse of [`arrow_kind`]: type and style.
pub fn arrow_from(kind: &str, filled: bool) -> Option<(i32, i32)> {
    if let Some((_, k, s)) = FIXED.iter().find(|(n, _, _)| *n == kind) {
        return Some((*k, *s));
    }
    FILLABLE
        .iter()
        .find(|(n, _)| *n == kind)
        .map(|(_, k)| (*k, i32::from(filled)))
}

/// A LaTeX text's family, bold and italic, from its Fig font.
pub fn latex_look(t: &Text) -> (&'static str, bool, bool) {
    if !t.is_postscript() {
        return match t.font {
            1 => ("roman", false, false),
            2 => ("document", true, false),
            3 => ("document", false, true),
            4 => ("sans", false, false),
            5 => ("mono", false, false),
            _ => ("document", false, false),
        };
    }
    if t.font < 0 {
        return ("document", false, false);
    }
    let name = ps_font_name(t.font);
    let family = if name.starts_with("Helvetica") || name.starts_with("AvantGarde") {
        "sans"
    } else if name.starts_with("Courier") {
        "mono"
    } else {
        "roman"
    };
    let bold = name.contains("Bold") || name.contains("Demi");
    let italic = name.contains("Italic") || name.contains("Oblique");
    (family, bold, italic)
}

/// The Fig font for a LaTeX look: a LaTeX font where one fits, else the
/// PostScript font of the family (Times, Helvetica, Courier). Returns
/// the font number and whether it is a PostScript font.
pub fn latex_font(family: &str, bold: bool, italic: bool) -> Option<(i32, bool)> {
    Some(match (family, bold, italic) {
        ("document", false, false) => (0, false),
        ("document", true, false) => (2, false),
        ("document", false, true) => (3, false),
        ("roman", false, false) => (1, false),
        ("sans", false, false) => (4, false),
        ("mono", false, false) => (5, false),
        ("document" | "roman", b, i) => (b as i32 * 2 + i as i32, true),
        ("sans", b, i) => (16 + b as i32 * 2 + i as i32, true),
        ("mono", b, i) => (12 + b as i32 * 2 + i as i32, true),
        _ => return None,
    })
}

/// LaTeX's size names in points for a 10 pt document.
pub fn latex_size(name: &str) -> Option<f64> {
    Some(match name {
        "tiny" => 5.0,
        "scriptsize" => 7.0,
        "footnotesize" => 8.0,
        "small" => 9.0,
        "normalsize" => 10.0,
        "large" => 12.0,
        "Large" => 14.4,
        "LARGE" => 17.28,
        "huge" => 20.74,
        "Huge" => 24.88,
        _ => return None,
    })
}

/// The PostScript font number drawn for the system font `font` where it is
/// missing: its `fallback` (a standard font by name, or a generic `serif`,
/// `sans-serif`, `monospace` with the style taken from the font's name; an
/// unknown name counts as `serif`); without one, Times Roman.
pub fn fallback_font(font: &str, fallback: Option<&str>) -> i32 {
    use rustfig_model::{nearest_ps_font, FontKind, TextFont};
    let Some(f) = fallback else {
        return 0;
    };
    if let Some(TextFont::PostScript(n)) = TextFont::builtin(f) {
        return n.max(0);
    }
    let lower = font.to_lowercase();
    let bold = lower.contains("bold");
    let italic = lower.contains("italic") || lower.contains("oblique");
    let kind = match f.to_lowercase().as_str() {
        "sans-serif" | "helvetica" => FontKind::Sans,
        "monospace" | "courier" => FontKind::Mono,
        _ => FontKind::Serif,
    };
    nearest_ps_font(kind, bold, italic)
}
