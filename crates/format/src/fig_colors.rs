//! Color numbers for Fig 3.2 and fig2dev's code (V3): RustFig's colors are
//! values or names; xfig's numbers exist only here. The standard colors keep
//! their numbers, the figure's colors and the plain values in use get user
//! color numbers from 32 on, at most 512 of them; past that, a color takes
//! the nearest numbered one. Comment lines, which xfig and fig2dev
//! ignore, say what each user color was, so RustFig reads it back the same:
//! `# RustFigColor <number> <name>` a figure color, `# RustFigBuiltinColor
//! <number> <name>` a built-in gray, `# RustFigValueColor <number>` a plain
//! value.

use rustfig_model::{Color, Document, Object, ObjectKind, Rgb, Transparent, STANDARD_COLORS};
use std::collections::HashMap;

/// The first user color number.
pub const FIRST_USER_COLOR: i32 = 32;
/// The last user color number.
pub const LAST_USER_COLOR: i32 = 543;
/// The comment marker of a figure color's name.
pub const COLOR_NAME_MARKER: &str = "RustFigColor";
/// The comment marker of a built-in color with a user color number.
pub const BUILTIN_COLOR_MARKER: &str = "RustFigBuiltinColor";
/// The comment marker of a plain value with a user color number.
pub const VALUE_COLOR_MARKER: &str = "RustFigValueColor";

/// What a user color number stands for.
#[derive(Debug, Clone, PartialEq)]
pub enum Origin {
    /// A figure color, by its name.
    Figure(String),
    /// A built-in color without an xfig number (the grays).
    Builtin(&'static str),
    /// A plain value.
    Value,
}

/// One numbered user color.
#[derive(Debug, Clone, PartialEq)]
pub struct UserColorNumber {
    pub number: i32,
    pub rgb: Rgb,
    pub origin: Origin,
}

/// The numbers of a document's colors.
#[derive(Debug, Clone, Default)]
pub struct FigColorTable {
    map: HashMap<Color, i32, rustfig_model::BuildIdHasher>,
    /// The user colors, by number.
    pub user: Vec<UserColorNumber>,
    /// How many colors took the nearest numbered one (past 512).
    pub merged: usize,
}

impl FigColorTable {
    pub fn new(doc: &Document) -> Self {
        let mut t = FigColorTable::default();
        let mut next = FIRST_USER_COLOR;
        // The figure's colors first, all of them, so their names survive.
        for f in &doc.colors {
            let c = Color::Named(f.id);
            if next <= LAST_USER_COLOR {
                t.user.push(UserColorNumber {
                    number: next,
                    rgb: f.rgb,
                    origin: Origin::Figure(f.name.clone()),
                });
                t.map.insert(c, next);
                next += 1;
            } else {
                let n = t.nearest(f.rgb);
                t.map.insert(c, n);
                t.merged += 1;
            }
        }
        // Then the plain values and built-in grays, in file order: each the first time it
        // appears (no list of every object's colors: a figure may have hundreds of thousands).
        fn walk<O: AsRef<Object>>(objs: &[O], f: &mut dyn FnMut(Color)) {
            for o in objs {
                let o = o.as_ref();
                match &o.kind {
                    ObjectKind::Text(x) => f(x.color),
                    ObjectKind::Compound(c) => walk(&c.objects, f),
                    _ => {
                        if let Some(s) = o.style() {
                            f(s.pen_color);
                            f(s.fill_color);
                        }
                    }
                }
            }
        }
        let mut add = |c: Color| {
            if c.standard_number().is_some() || c.figure_id().is_some() || t.map.contains_key(&c) {
                return;
            }
            let (rgb, origin) = match c {
                Color::Value(rgb) => (rgb, Origin::Value),
                Color::Named(id) => {
                    let i = id.0 as usize;
                    match (
                        rustfig_model::builtin_color_rgb(i),
                        rustfig_model::builtin_color_name(i),
                    ) {
                        (Some(rgb), Some(name)) => (rgb, Origin::Builtin(name)),
                        _ => return,
                    }
                }
            };
            if let (Origin::Value, Some(i)) = (&origin, STANDARD_COLORS.iter().position(|s| *s == rgb)) {
                t.map.insert(c, i as i32);
            } else if next <= LAST_USER_COLOR {
                t.user.push(UserColorNumber {
                    number: next,
                    rgb,
                    origin,
                });
                t.map.insert(c, next);
                next += 1;
            } else {
                let n = t.nearest(rgb);
                t.map.insert(c, n);
                t.merged += 1;
            }
        };
        walk(&doc.objects, &mut add);
        if let Transparent::Color(c) = doc.settings.transparent_color {
            add(c);
        }
        t
    }

    /// The number of a color: standard colors their own, others from the
    /// table (built-in grays and unknown colors their nearest).
    pub fn number(&self, c: Color) -> i32 {
        if let Some(n) = c.standard_number() {
            return n as i32;
        }
        if let Some(&n) = self.map.get(&c) {
            return n;
        }
        match c {
            Color::Value(rgb) => self.nearest(rgb),
            Color::Named(id) => rustfig_model::builtin_color_rgb(id.0 as usize).map_or(0, |rgb| self.nearest(rgb)),
        }
    }

    /// The numbered color nearest to `rgb` (standard or user).
    fn nearest(&self, rgb: Rgb) -> i32 {
        let d = |o: Rgb| {
            let (r, g, b) = (
                i32::from(o.r) - i32::from(rgb.r),
                i32::from(o.g) - i32::from(rgb.g),
                i32::from(o.b) - i32::from(rgb.b),
            );
            r * r + g * g + b * b
        };
        let standard = STANDARD_COLORS.iter().enumerate().map(|(i, s)| (i as i32, *s));
        let user = self.user.iter().map(|u| (u.number, u.rgb));
        standard.chain(user).min_by_key(|&(_, c)| d(c)).map_or(0, |(n, _)| n)
    }

    /// The comment lines (without `# `) saying what each user color was.
    pub fn name_comments(&self) -> Vec<String> {
        self.user
            .iter()
            .map(|u| match &u.origin {
                Origin::Figure(n) => format!("{COLOR_NAME_MARKER} {} {n}", u.number),
                Origin::Builtin(n) => format!("{BUILTIN_COLOR_MARKER} {} {n}", u.number),
                Origin::Value => format!("{VALUE_COLOR_MARKER} {}", u.number),
            })
            .collect()
    }
}

/// The document's color for xfig's color number `n` in a file it read:
/// -1 (default) and unknown numbers black, 0–31 the standard colors, user
/// colors as `users` maps them.
pub fn color_of_number(n: i32, users: &HashMap<i32, Color>) -> Color {
    if let Some(c) = usize::try_from(n).ok().and_then(Color::standard) {
        return c;
    }
    users.get(&n).copied().unwrap_or(Color::BLACK)
}

/// The header's transparent color number.
pub fn transparent_number(t: Transparent, colors: &FigColorTable) -> i32 {
    match t {
        Transparent::Background => -3,
        Transparent::None => -2,
        Transparent::Default => -1,
        Transparent::Color(c) => colors.number(c),
    }
}

/// The transparent color for the header's number `n`.
pub fn transparent_of_number(n: i32, users: &HashMap<i32, Color>) -> Transparent {
    match n {
        -3 => Transparent::Background,
        -1 => Transparent::Default,
        n if n >= 0 => Transparent::Color(color_of_number(n, users)),
        _ => Transparent::None,
    }
}

/// Give the figure colors a Fig file read their names from the
/// `RustFigColor` comment lines (they were read as `color<number>`) and take
/// those lines out of the comments. A line naming no color or an invalid
/// name stays a comment.
pub(crate) fn restore_color_names(doc: &mut Document) {
    let mut kept = Vec::with_capacity(doc.comments.len());
    for line in std::mem::take(&mut doc.comments) {
        if restore_one(doc, &line).is_none() {
            kept.push(line);
        }
    }
    doc.comments = kept;
}

/// One comment line of [`restore_color_names`]; `None` when it is not one
/// (or names no color read as `color<number>`).
fn restore_one(doc: &mut Document, line: &str) -> Option<()> {
    let (marker, rest) = line.split_once(' ')?;
    let mut words = rest.split_whitespace();
    let n: i32 = words.next()?.parse().ok()?;
    let id = doc.colors.iter().find(|f| f.name == format!("color{n}"))?.id;
    match marker {
        COLOR_NAME_MARKER => doc.rename_color(id, words.next()?).ok(),
        VALUE_COLOR_MARKER => doc.delete_color(id).ok(),
        BUILTIN_COLOR_MARKER => {
            let builtin = Color::builtin(words.next()?)?;
            doc.map_colors(&mut |c| {
                if *c == Color::Named(id) {
                    *c = builtin;
                }
            });
            if doc.settings.transparent_color == Transparent::Color(Color::Named(id)) {
                doc.settings.transparent_color = Transparent::Color(builtin);
            }
            doc.colors.retain(|f| f.id != id);
            Some(())
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;
    use rustfig_model::{PolyKind, Polyline, Style};

    fn line(doc: &mut Document, pen: Color) {
        let mut s = Style::default();
        s.pen_color = pen;
        let p = Polyline::new(PolyKind::Polyline, s, vec![Default::default(), Default::default()]);
        doc.objects
            .push(std::sync::Arc::new(Object::new(ObjectKind::Polyline(p))));
    }

    #[test]
    fn numbers_for_names_values_and_overflow() {
        let mut doc = Document::new();
        let signal = doc.define_color("signal", Rgb::new(1, 2, 3)).unwrap();
        line(&mut doc, signal);
        line(&mut doc, Color::Value(Rgb::new(255, 0, 0)));
        line(&mut doc, Color::Value(Rgb::new(9, 9, 9)));
        let t = FigColorTable::new(&doc);
        assert_eq!(t.number(signal), 32);
        assert_eq!(
            t.number(Color::Value(Rgb::new(255, 0, 0))),
            4,
            "a standard value keeps its number"
        );
        assert_eq!(t.number(Color::Value(Rgb::new(9, 9, 9))), 33);
        assert_eq!(t.number(Color::WHITE), 7);
        assert_eq!(
            t.name_comments(),
            vec!["RustFigColor 32 signal".to_string(), "RustFigValueColor 33".to_string()]
        );
        for i in 0..600u32 {
            line(&mut doc, Color::Value(Rgb::new((i % 251) as u8, (i / 251) as u8, 200)));
        }
        let t = FigColorTable::new(&doc);
        assert_eq!(t.user.len(), 512);
        assert!(t.merged > 0);
        assert!((0..=LAST_USER_COLOR).contains(&t.number(Color::Value(Rgb::new(250, 2, 200)))));
    }
}
