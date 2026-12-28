//! Colors (V3, decided 2026-12-26): a color is a plain value or a named
//! color. Named colors are the built-in names (xfig's 32 standard colors
//! and three grays) or the figure's own colors, which objects use by name:
//! changing a figure color's value recolors every object that uses it.
//! xfig's color numbers live only at the edges (reading and writing Fig
//! 3.2, the exports through fig2dev's code).

use crate::{Document, Object, ObjectKind, Rgb, STANDARD_COLORS};
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::collections::HashSet;
use std::sync::Arc;

/// A named color's handle: below [`BUILTIN_COLORS`]'s length a built-in
/// color, from [`FIRST_FIGURE_COLOR_ID`] on a figure color.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct ColorId(pub u32);

/// The first id of a figure color.
pub const FIRST_FIGURE_COLOR_ID: u32 = 1 << 16;
/// Ids of figure colors from files of RustFig 0.9 (`.rustfig`): 1000 + the
/// old user color number.
const LEGACY_ID_BASE: u32 = 1000;
/// The most colors one figure may define (hostile files stay bounded).
pub const MAX_FIGURE_COLORS: usize = 100_000;
/// The longest color name.
pub const MAX_COLOR_NAME: usize = 64;

/// A color as objects hold it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Color {
    /// A plain value nobody named.
    Value(Rgb),
    /// A built-in or figure color, by its handle.
    Named(ColorId),
}

/// The built-in names: xfig's 32 standard colors under their xfig names in
/// lower case (as `docs/fig4.md` §5), then three grays.
pub const BUILTIN_COLOR_COUNT: usize = 35;

/// The built-in colors' names, in handle order.
pub fn builtin_color_name(i: usize) -> Option<&'static str> {
    const NAMES: [&str; BUILTIN_COLOR_COUNT] = [
        "black", "blue", "green", "cyan", "red", "magenta", "yellow", "white", "blue4", "blue3", "blue2", "ltblue",
        "green4", "green3", "green2", "cyan4", "cyan3", "cyan2", "red4", "red3", "red2", "magenta4", "magenta3",
        "magenta2", "brown4", "brown3", "brown2", "pink4", "pink3", "pink2", "pink", "gold", "gray25", "gray50",
        "gray75",
    ];
    NAMES.get(i).copied()
}

/// The built-in colors' values, in handle order.
pub fn builtin_color_rgb(i: usize) -> Option<Rgb> {
    match i {
        32 => Some(Rgb::new(0x40, 0x40, 0x40)),
        33 => Some(Rgb::new(0x7f, 0x7f, 0x7f)),
        34 => Some(Rgb::new(0xbf, 0xbf, 0xbf)),
        _ => STANDARD_COLORS.get(i).copied(),
    }
}

impl Color {
    pub const BLACK: Color = Color::Named(ColorId(0));
    pub const WHITE: Color = Color::Named(ColorId(7));

    /// xfig's standard color number `n` (0–31; larger numbers give gold,
    /// the last) as its built-in name.
    pub const fn xfig(n: u32) -> Color {
        Color::Named(ColorId(if n < 32 { n } else { 31 }))
    }

    /// xfig's standard color `n` (0–31) as its built-in name.
    pub fn standard(n: usize) -> Option<Color> {
        (n < 32).then_some(Color::Named(ColorId(n as u32)))
    }

    /// The built-in color with this name (any case).
    pub fn builtin(name: &str) -> Option<Color> {
        (0..BUILTIN_COLOR_COUNT)
            .find(|&i| builtin_color_name(i).is_some_and(|n| n.eq_ignore_ascii_case(name)))
            .map(|i| Color::Named(ColorId(i as u32)))
    }

    /// The xfig standard color number when this is one (0–31).
    pub fn standard_number(self) -> Option<usize> {
        match self {
            Color::Named(ColorId(i)) if i < 32 => Some(i as usize),
            _ => None,
        }
    }

    /// xfig's black for area fills (shades only, no tints): the standard
    /// black, or the value black (written as it).
    pub fn is_xfig_black(self) -> bool {
        matches!(self, Color::Named(ColorId(0))) || self == Color::Value(Rgb::new(0, 0, 0))
    }

    /// xfig's white for area fills (tints only), likewise.
    pub fn is_xfig_white(self) -> bool {
        matches!(self, Color::Named(ColorId(7))) || self == Color::Value(Rgb::new(255, 255, 255))
    }

    /// The figure color's handle when this is one.
    pub fn figure_id(self) -> Option<ColorId> {
        match self {
            Color::Named(id) if id.0 as usize >= BUILTIN_COLOR_COUNT => Some(id),
            _ => None,
        }
    }
}

impl Default for Color {
    fn default() -> Self {
        Color::BLACK
    }
}

/// Saved as a string: `#rrggbb`, a built-in name, or `@id` for a figure
/// color (the figure's `colors` list holds its name and value).
impl Serialize for Color {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        match self {
            Color::Value(rgb) => s.serialize_str(&rgb.to_hex()),
            Color::Named(ColorId(i)) => match builtin_color_name(*i as usize) {
                Some(n) => s.serialize_str(n),
                None => s.serialize_str(&format!("@{i}")),
            },
        }
    }
}

impl<'de> Deserialize<'de> for Color {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        #[serde(untagged)]
        enum Raw {
            Text(String),
            // RustFig 0.9's `.rustfig`: xfig's color number.
            Number(i64),
        }
        Ok(match Raw::deserialize(d)? {
            Raw::Text(t) => {
                if let Some(id) = t.strip_prefix('@') {
                    id.parse().ok().map(|i| Color::Named(ColorId(i))).unwrap_or_default()
                } else if t.starts_with('#') {
                    Rgb::from_hex(&t).map(Color::Value).unwrap_or_default()
                } else {
                    Color::builtin(&t).unwrap_or_default()
                }
            }
            Raw::Number(n) => legacy_color(n),
        })
    }
}

/// xfig's color number `n` as RustFig 0.9 saved it: -1 (default) and
/// unknown numbers are black, 0–31 the standard colors, 32–543 user colors
/// (figure colors with legacy ids).
fn legacy_color(n: i64) -> Color {
    match n {
        0..=31 => Color::standard(n as usize).unwrap_or_default(),
        32..=543 => Color::Named(ColorId(LEGACY_ID_BASE + n as u32)),
        _ => Color::BLACK,
    }
}

/// The color GIF export makes transparent (xfig's header value).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Default)]
pub enum Transparent {
    /// The background (xfig's -3).
    Background,
    /// None (xfig's -2).
    #[default]
    None,
    /// The default color (xfig's -1).
    Default,
    Color(Color),
}

impl<'de> Deserialize<'de> for Transparent {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        enum Now {
            Background,
            None,
            Default,
            Color(Color),
        }
        #[derive(Deserialize)]
        #[serde(untagged)]
        enum Raw {
            Now(Now),
            // RustFig 0.9's `.rustfig`: xfig's number.
            Number(i64),
        }
        Ok(match Raw::deserialize(d)? {
            Raw::Now(Now::Background) => Transparent::Background,
            Raw::Now(Now::None) => Transparent::None,
            Raw::Now(Now::Default) => Transparent::Default,
            Raw::Now(Now::Color(c)) => Transparent::Color(c),
            Raw::Number(-3) => Transparent::Background,
            Raw::Number(-1) => Transparent::Default,
            Raw::Number(n) if n >= 0 => Transparent::Color(legacy_color(n)),
            Raw::Number(_) => Transparent::None,
        })
    }
}

/// One of the figure's own colors.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct FigureColor {
    pub id: ColorId,
    pub name: String,
    pub rgb: Rgb,
}

impl<'de> Deserialize<'de> for FigureColor {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        #[serde(untagged)]
        enum Raw {
            Now { id: ColorId, name: String, rgb: Rgb },
            // RustFig 0.9's user color.
            Legacy { number: i32, rgb: Rgb },
        }
        Ok(match Raw::deserialize(d)? {
            Raw::Now { id, name, rgb } => FigureColor { id, name, rgb },
            Raw::Legacy { number, rgb } => FigureColor {
                id: ColorId(LEGACY_ID_BASE + number.clamp(0, 9999) as u32),
                name: format!("color{number}"),
                rgb,
            },
        })
    }
}

/// Why a color edit was refused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ColorError {
    /// Not a valid name (see [`valid_color_name`]).
    BadName(String),
    /// The figure already has a color with this name.
    Taken(String),
    /// No figure color with this handle.
    Unknown,
    /// [`MAX_FIGURE_COLORS`] reached.
    Full,
}

impl std::fmt::Display for ColorError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ColorError::BadName(n) => write!(
                f,
                "{n:?} is not a color name (a letter, then letters, digits, '-', '_' or '.'; at most {MAX_COLOR_NAME} characters)"
            ),
            ColorError::Taken(n) => write!(f, "the figure already has a color named {n:?}"),
            ColorError::Unknown => write!(f, "no such figure color"),
            ColorError::Full => write!(f, "the figure has {MAX_FIGURE_COLORS} colors already"),
        }
    }
}

impl std::error::Error for ColorError {}

/// [`Document::parse_color`] with the figure colors `colors`.
pub fn parse_color_in(colors: &[FigureColor], text: &str) -> Option<Color> {
    let t = text.trim();
    if t.is_empty() || t.len() > 2 * MAX_COLOR_NAME {
        return None;
    }
    // `@id`, the stored form of a figure color (settings, plots).
    if let Some(id) = t.strip_prefix('@').and_then(|n| n.parse::<u32>().ok()) {
        let id = ColorId(id);
        let known = (id.0 as usize) < BUILTIN_COLOR_COUNT || colors.iter().any(|f| f.id == id);
        return known.then_some(Color::Named(id));
    }
    // A value: no name starts with `#` (see `valid_color_name`), so the
    // names are not searched (a figure's every object has colors).
    if t.starts_with('#') {
        return crate::x_color(t).map(Color::Value);
    }
    colors
        .iter()
        .find(|f| f.name == t)
        .map(|f| Color::Named(f.id))
        .or_else(|| Color::builtin(t))
        .or_else(|| crate::x_color(t).map(Color::Value))
}

/// A color name: a letter, then letters, digits, `-`, `_` or `.` (names
/// LaTeX's `\definecolor` and the file can carry unquoted).
pub fn valid_color_name(name: &str) -> bool {
    let mut chars = name.chars();
    name.len() <= MAX_COLOR_NAME
        && chars.next().is_some_and(|c| c.is_ascii_alphabetic())
        && chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
}

impl Document {
    /// The value of a color (an unknown figure color is black).
    pub fn rgb(&self, c: Color) -> Rgb {
        match c {
            Color::Value(rgb) => rgb,
            Color::Named(ColorId(i)) => builtin_color_rgb(i as usize)
                .or_else(|| self.figure_color(ColorId(i)).map(|f| f.rgb))
                .unwrap_or(Rgb::BLACK),
        }
    }

    /// The figure color with this handle.
    pub fn figure_color(&self, id: ColorId) -> Option<&FigureColor> {
        self.colors.iter().find(|f| f.id == id)
    }

    /// How a color is shown and saved: its name, or `#rrggbb`.
    pub fn color_name(&self, c: Color) -> String {
        match c {
            Color::Value(rgb) => rgb.to_hex(),
            Color::Named(ColorId(i)) => builtin_color_name(i as usize)
                .map(str::to_string)
                .or_else(|| self.figure_color(ColorId(i)).map(|f| f.name.clone()))
                .unwrap_or_else(|| Rgb::BLACK.to_hex()),
        }
    }

    /// The named color `name`: the figure's colors first (exact), then the
    /// built-in names (any case).
    pub fn find_color(&self, name: &str) -> Option<Color> {
        self.colors
            .iter()
            .find(|f| f.name == name)
            .map(|f| Color::Named(f.id))
            .or_else(|| Color::builtin(name))
    }

    /// A color as typed: a figure or built-in name, `#rrggbb`/`#rgb`, or an
    /// X11 name (a plain value).
    pub fn parse_color(&self, text: &str) -> Option<Color> {
        parse_color_in(&self.colors, text)
    }

    fn next_color_id(&self) -> ColorId {
        let max = self.colors.iter().map(|f| f.id.0).max().unwrap_or(0);
        ColorId(max.saturating_add(1).max(FIRST_FIGURE_COLOR_ID))
    }

    /// Add a figure color.
    pub fn define_color(&mut self, name: &str, rgb: Rgb) -> Result<Color, ColorError> {
        if !valid_color_name(name) {
            return Err(ColorError::BadName(name.to_string()));
        }
        if self.colors.iter().any(|f| f.name == name) {
            return Err(ColorError::Taken(name.to_string()));
        }
        if self.colors.len() >= MAX_FIGURE_COLORS {
            return Err(ColorError::Full);
        }
        let id = self.next_color_id();
        self.colors.push(FigureColor {
            id,
            name: name.to_string(),
            rgb,
        });
        Ok(Color::Named(id))
    }

    /// Rename a figure color; its objects keep it.
    pub fn rename_color(&mut self, id: ColorId, name: &str) -> Result<(), ColorError> {
        if !valid_color_name(name) {
            return Err(ColorError::BadName(name.to_string()));
        }
        if self.colors.iter().any(|f| f.name == name && f.id != id) {
            return Err(ColorError::Taken(name.to_string()));
        }
        let f = self.colors.iter_mut().find(|f| f.id == id).ok_or(ColorError::Unknown)?;
        f.name = name.to_string();
        Ok(())
    }

    /// Give a figure color a new value: every object using it changes.
    pub fn set_color(&mut self, id: ColorId, rgb: Rgb) -> Result<(), ColorError> {
        let f = self.colors.iter_mut().find(|f| f.id == id).ok_or(ColorError::Unknown)?;
        f.rgb = rgb;
        Ok(())
    }

    /// Remove a figure color; objects that use it keep its value, unnamed.
    pub fn delete_color(&mut self, id: ColorId) -> Result<(), ColorError> {
        let rgb = self.figure_color(id).ok_or(ColorError::Unknown)?.rgb;
        self.map_colors(&mut |c| {
            if *c == Color::Named(id) {
                *c = Color::Value(rgb);
            }
        });
        if self.settings.transparent_color == Transparent::Color(Color::Named(id)) {
            self.settings.transparent_color = Transparent::Color(Color::Value(rgb));
        }
        self.colors.retain(|f| f.id != id);
        Ok(())
    }

    /// Every color some object uses (pen, fill, text), open compounds'
    /// surroundings included.
    pub fn used_colors(&self) -> HashSet<Color> {
        let mut used = HashSet::new();
        let mut add = |o: &Object| {
            for c in o.colors() {
                used.insert(c);
            }
        };
        fn walk<O: AsRef<Object>>(objs: &[O], f: &mut dyn FnMut(&Object)) {
            for o in objs {
                let o = o.as_ref();
                f(o);
                if let ObjectKind::Compound(c) = &o.kind {
                    walk(&c.objects, f);
                }
            }
        }
        walk(&self.objects, &mut add);
        for level in &self.open {
            walk(&level.parent, &mut add);
        }
        used
    }

    /// Drop figure colors no object uses.
    pub fn remove_unused_colors(&mut self) {
        let used = self.used_colors();
        self.colors.retain(|f| used.contains(&Color::Named(f.id)));
    }

    /// Change every color of every object (open compounds' surroundings
    /// included).
    pub fn map_colors(&mut self, f: &mut dyn FnMut(&mut Color)) {
        fn walk(objs: &mut [Arc<Object>], f: &mut dyn FnMut(&mut Color)) {
            for o in objs {
                if o.colors().is_empty() && !matches!(o.kind, ObjectKind::Compound(_)) {
                    continue;
                }
                Arc::make_mut(o).map_colors(f);
            }
        }
        walk(&mut self.objects, f);
        for level in &mut self.open {
            walk(Arc::make_mut(&mut level.parent).as_mut_slice(), f);
        }
    }

    /// The figure color named like `other`'s figure color `c`, added when
    /// missing (an existing name with a different value gets the next free
    /// name `name-2`…); built-in names and values stay as they are. For
    /// Merge, Paste and library symbols.
    pub fn adopt_color(&mut self, other: &Document, c: Color) -> Color {
        let Some(f) = c.figure_id().and_then(|id| other.figure_color(id)) else {
            return match c.figure_id() {
                // A figure color `other` does not define: its value.
                Some(_) => Color::Value(other.rgb(c)),
                None => c,
            };
        };
        for k in 1..=MAX_FIGURE_COLORS {
            let name = if k == 1 {
                f.name.clone()
            } else {
                format!("{}-{k}", f.name)
            };
            match self.colors.iter().find(|g| g.name == name) {
                Some(g) if g.rgb == f.rgb => return Color::Named(g.id),
                Some(_) => continue,
                None => return self.define_color(&name, f.rgb).unwrap_or(Color::Value(f.rgb)),
            }
        }
        Color::Value(f.rgb)
    }
}

impl Object {
    /// The colors this object uses itself (not its members').
    pub fn colors(&self) -> Vec<Color> {
        match &self.kind {
            ObjectKind::Text(t) => vec![t.color],
            ObjectKind::Compound(_) => Vec::new(),
            _ => self
                .style()
                .map(|s| vec![s.pen_color, s.fill_color])
                .unwrap_or_default(),
        }
    }

    /// Change every color of this object and its members.
    pub fn map_colors(&mut self, f: &mut dyn FnMut(&mut Color)) {
        match &mut self.kind {
            ObjectKind::Text(t) => f(&mut t.color),
            ObjectKind::Compound(c) => {
                for m in &mut c.objects {
                    m.map_colors(f);
                }
            }
            _ => {
                if let Some(s) = self.style_mut() {
                    f(&mut s.pen_color);
                    f(&mut s.fill_color);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;

    #[test]
    fn names_values_and_links() {
        let mut d = Document::new();
        assert_eq!(d.rgb(Color::BLACK), Rgb::BLACK);
        assert_eq!(d.find_color("Red"), Color::standard(4));
        assert_eq!(d.color_name(Color::standard(11).unwrap()), "ltblue");
        let s = d.define_color("signal", Rgb::new(0xc1, 0x12, 0x1f)).unwrap();
        assert_eq!(d.color_name(s), "signal");
        assert_eq!(d.parse_color("signal"), Some(s));
        assert_eq!(d.parse_color("#00ff00"), Some(Color::Value(Rgb::new(0, 255, 0))));
        assert_eq!(d.parse_color("orange"), Some(Color::Value(Rgb::new(255, 165, 0))));
        assert_eq!(
            d.define_color("signal", Rgb::BLACK),
            Err(ColorError::Taken("signal".into()))
        );
        assert!(d.define_color("2x", Rgb::BLACK).is_err());
        // A figure color may reuse a built-in name; the figure's wins.
        let red = d.define_color("red", Rgb::new(200, 0, 0)).unwrap();
        assert_eq!(d.find_color("red"), Some(red));
        let id = s.figure_id().unwrap();
        d.set_color(id, Rgb::new(1, 2, 3)).unwrap();
        assert_eq!(d.rgb(s), Rgb::new(1, 2, 3));
        d.rename_color(id, "accent").unwrap();
        assert_eq!(d.color_name(s), "accent");
        assert!(d.rename_color(id, "red").is_err());
    }

    #[test]
    fn serde_forms_and_legacy_numbers() {
        let c: Color = serde_json::from_str("\"#0a0b0c\"").unwrap();
        assert_eq!(c, Color::Value(Rgb::new(10, 11, 12)));
        let c: Color = serde_json::from_str("\"gold\"").unwrap();
        assert_eq!(c, Color::standard(31).unwrap());
        assert_eq!(serde_json::from_str::<Color>("-1").unwrap(), Color::BLACK);
        assert_eq!(serde_json::from_str::<Color>("4").unwrap(), Color::standard(4).unwrap());
        let legacy: Color = serde_json::from_str("40").unwrap();
        let f: FigureColor = serde_json::from_str(r##"{"number": 40, "rgb": {"r": 1, "g": 2, "b": 3}}"##).unwrap();
        assert_eq!(legacy, Color::Named(f.id));
        assert_eq!(f.name, "color40");
        for c in [
            Color::Value(Rgb::new(9, 8, 7)),
            Color::WHITE,
            Color::Named(ColorId(70_000)),
        ] {
            let s = serde_json::to_string(&c).unwrap();
            assert_eq!(serde_json::from_str::<Color>(&s).unwrap(), c);
        }
    }
}
