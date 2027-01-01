//! Fonts by name (V3, decided 2026-12-26): a text's font is one of the two
//! built-in font sets, the PostScript 35 (`Times-Roman`, `Helvetica-Bold`, …)
//! and xfig's six LaTeX fonts (`LaTeX Roman`, `LaTeX Sans Serif`, …), or an
//! installed font (`Family Style`). The text keeps xfig's number, PostScript
//! flag and installed font underneath; [`Text::text_font`] and
//! [`Text::set_text_font`] read and set them as one name.

use crate::{text_flags, Text};
use rustfig_base::text::{latex_font_name, ps_font_display_name, ps_font_name, LATEX_FONT_COUNT, PS_FONT_COUNT};

/// The longest font name taken (installed font names included).
pub const MAX_FONT_NAME: usize = 128;

/// A text's font.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TextFont {
    /// xfig's PostScript font: -1 the default (drawn as Times-Roman), 0–34
    /// the PostScript 35.
    PostScript(i32),
    /// xfig's LaTeX font 0–5: Default, Roman, Bold, Italic, Sans Serif,
    /// Typewriter.
    Latex(i32),
    /// An installed font, `Family Style`; drawn with its nearest PostScript
    /// font where it is missing.
    Installed(String),
}

impl TextFont {
    /// The font's name: a PostScript name, `Default`, `LaTeX …`, or the
    /// installed font's.
    pub fn name(&self) -> String {
        match self {
            TextFont::PostScript(n) if *n < 0 => "Default".to_string(),
            TextFont::PostScript(n) => ps_font_name(*n).to_string(),
            TextFont::Latex(n) => format!("LaTeX {}", latex_font_name(*n)),
            TextFont::Installed(s) => s.clone(),
        }
    }

    /// A built-in font by name, any case and blanks or hyphens alike:
    /// `Default`, a PostScript name (`Times-Roman`) or its display name
    /// (`Times Roman`), `LaTeX Bold`. Installed fonts are not looked up here.
    pub fn builtin(name: &str) -> Option<TextFont> {
        // Compared without building strings: called for every text read.
        fn key(s: &str) -> impl Iterator<Item = char> + '_ {
            s.chars()
                .filter(|c| !matches!(c, ' ' | '-' | '_'))
                .flat_map(char::to_lowercase)
        }
        // The exact names first: what RustFig writes.
        if let Some(n) = (0..PS_FONT_COUNT).find(|&n| ps_font_name(n) == name) {
            return Some(TextFont::PostScript(n));
        }
        let same = |a: &str| key(a).eq(key(name));
        if key(name).next().is_none() || name.len() > MAX_FONT_NAME {
            return None;
        }
        if same("default") {
            return Some(TextFont::PostScript(-1));
        }
        if let Some(n) = (0..PS_FONT_COUNT).find(|&n| same(ps_font_name(n)) || same(ps_font_display_name(n))) {
            return Some(TextFont::PostScript(n));
        }
        let latex: String = key(name).collect();
        let latex = latex.strip_prefix("latex")?;
        (0..LATEX_FONT_COUNT)
            .find(|&n| key(latex_font_name(n)).eq(latex.chars()))
            .map(TextFont::Latex)
    }

    /// The names of a built-in font set: `"postscript"` or `"latex"`.
    pub fn set_names(set: &str) -> Vec<String> {
        match set {
            "postscript" => (0..PS_FONT_COUNT).map(|n| TextFont::PostScript(n).name()).collect(),
            "latex" => (0..LATEX_FONT_COUNT).map(|n| TextFont::Latex(n).name()).collect(),
            _ => Vec::new(),
        }
    }
}

impl Text {
    /// The text's font by name.
    pub fn text_font(&self) -> TextFont {
        match &self.local_font {
            Some(s) => TextFont::Installed(s.clone()),
            None if self.is_postscript() => TextFont::PostScript(self.font.clamp(-1, PS_FONT_COUNT - 1)),
            None => TextFont::Latex(self.font.clamp(0, LATEX_FONT_COUNT - 1)),
        }
    }

    /// Set the font. An installed font keeps the PostScript font number as
    /// its stand-in (the caller sets the nearest one).
    pub fn set_text_font(&mut self, f: TextFont) {
        match f {
            TextFont::PostScript(n) => {
                self.font = n.clamp(-1, PS_FONT_COUNT - 1);
                self.flags |= text_flags::POSTSCRIPT;
                self.local_font = None;
            }
            TextFont::Latex(n) => {
                self.font = n.clamp(0, LATEX_FONT_COUNT - 1);
                self.flags &= !text_flags::POSTSCRIPT;
                self.local_font = None;
            }
            TextFont::Installed(s) => {
                self.flags |= text_flags::POSTSCRIPT;
                self.local_font = Some(s);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_both_ways() {
        for set in ["postscript", "latex"] {
            for n in TextFont::set_names(set) {
                assert_eq!(TextFont::builtin(&n).map(|f| f.name()), Some(n.clone()), "{n}");
            }
        }
        assert_eq!(TextFont::set_names("postscript").len(), 35);
        assert_eq!(TextFont::builtin("times roman"), Some(TextFont::PostScript(0)));
        assert_eq!(TextFont::builtin("Helvetica-Bold"), Some(TextFont::PostScript(18)));
        assert_eq!(TextFont::builtin("latex sans serif"), Some(TextFont::Latex(4)));
        assert_eq!(TextFont::builtin("DEFAULT"), Some(TextFont::PostScript(-1)));
        assert_eq!(TextFont::builtin("Comic Sans"), None);
        assert_eq!(TextFont::builtin(""), None);
        let mut t = Text {
            justify: crate::Justify::Left,
            color: crate::Color::BLACK,
            depth: 50,
            pen_style: -1,
            font: 0,
            size: 12.0,
            angle: 0.0,
            flags: 0,
            height: 0.0,
            length: 0.0,
            origin: rustfig_geom::Point::new(0.0, 0.0),
            text: "x".into(),
            local_font: None,
            wrap: None,
            wrapped_lines: 0,
        };
        assert_eq!(t.text_font(), TextFont::Latex(0));
        t.set_text_font(TextFont::PostScript(16));
        assert_eq!(
            (t.font, t.is_postscript(), t.text_font().name()),
            (16, true, "Helvetica".to_string())
        );
        t.set_text_font(TextFont::Installed("Andale Mono Regular".into()));
        assert_eq!(t.text_font().name(), "Andale Mono Regular");
        t.set_text_font(TextFont::Latex(5));
        assert_eq!((t.is_postscript(), t.local_font.as_deref()), (false, None));
    }
}
