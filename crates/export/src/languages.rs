//! The export languages: the output formats of fig2dev that RustFig 1.0
//! keeps, in the order of xfig's Export panel, with the status of the port.
//! The other languages of xfig and fig2dev are retired (the 0.9 line keeps
//! them).
//
// Ported from xfig src/mode.c (`lang_items`, `lang_texts`) and the default
// file suffixes in src/w_export.c (xfig license, see LICENSE-xfig).

/// How RustFig writes a language today.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    /// Written by RustFig.
    Available,
    /// Written, but parts of fig2dev's driver are still missing (the plan
    /// task names them).
    Partial(&'static str),
    /// Not ported yet; the plan task that ports it.
    Planned(&'static str),
}

/// Kinds of output, as xfig's Export panel groups them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// PDF.
    PostScript,
    /// LaTeX and TeX picture languages.
    Latex,
    /// Other vector formats.
    Vector,
    /// Bitmaps.
    Bitmap,
}

/// One export language.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Language {
    /// fig2dev's `-L` name, also used as the `format` of `file.export`.
    pub id: &'static str,
    /// The description in xfig's Export panel.
    pub description: &'static str,
    /// xfig's default file suffix (without the dot).
    pub extension: &'static str,
    /// Other suffixes that select this language when exporting to a path.
    pub aliases: &'static [&'static str],
    pub kind: Kind,
    pub status: Status,
}

impl Language {
    /// Whether RustFig can write it.
    pub fn available(&self) -> bool {
        !matches!(self.status, Status::Planned(_))
    }

    /// The plan task porting or completing it, if any.
    pub fn task(&self) -> Option<&'static str> {
        match self.status {
            Status::Available => None,
            Status::Partial(t) | Status::Planned(t) => Some(t),
        }
    }
}

const fn lang(
    id: &'static str,
    description: &'static str,
    extension: &'static str,
    aliases: &'static [&'static str],
    kind: Kind,
    status: Status,
) -> Language {
    Language {
        id,
        description,
        extension,
        aliases,
        kind,
        status,
    }
}

use Kind::{Bitmap, Latex, PostScript, Vector};
use Status::Available;

/// The export languages in the order of xfig's Export panel.
pub const LANGUAGES: &[Language] = &[
    lang(
        "pdf",
        "PDF (Portable Document Format)",
        "pdf",
        &[],
        PostScript,
        Available,
    ),
    lang(
        "pict2e",
        "LaTeX picture + pict2e macros",
        "pict2e",
        &[],
        Latex,
        Available,
    ),
    lang("tikz", "TeX/LaTeX + tikz macros", "tikz", &[], Latex, Available),
    lang(
        "pdftex",
        "Combined PDF/LaTeX (both parts)",
        "pdf",
        &[],
        Latex,
        Available,
    ),
    lang("emf", "EMF (Enhanced Metafile)", "emf", &[], Vector, Available),
    lang("dxf", "DXF (Drawing Interchange Format)", "dxf", &[], Vector, Available),
    lang("mp", "MP (MetaPost)", "mp", &[], Vector, Available),
    lang("svg", "SVG (Scalable Vector Graphics)", "svg", &[], Vector, Available),
    lang("asy", "Asymptote vector graphics", "asy", &[], Vector, Available),
    lang(
        "jpeg",
        "JPEG (Joint Photo. Expert Group)",
        "jpg",
        &["jpeg"],
        Bitmap,
        Available,
    ),
    lang("png", "PNG (Portable Network Graphics)", "png", &[], Bitmap, Available),
    lang("tiff", "TIFF (no compression)", "tif", &["tiff"], Bitmap, Available),
    // RustFig's Save as Fig 3.2 (V6): written by the program, not a driver.
    lang("fig32", "Fig 3.2 (xfig)", "fig", &[], Vector, Available),
];

/// The language with this id (fig2dev's `-L` name), ignoring case.
pub fn language(id: &str) -> Option<&'static Language> {
    let id = id.trim().trim_start_matches('.');
    LANGUAGES.iter().find(|l| l.id.eq_ignore_ascii_case(id))
}

/// The language a file name asks for, from its suffix. Suffixes several
/// languages share (`.tex`, `.pdf` of pdftex) give the plain language or,
/// for `.tex`, none: the caller must name the format.
pub fn language_for_path(path: &str) -> Option<&'static Language> {
    let name = path.rsplit(['/', '\\']).next().unwrap_or(path);
    let (_, ext) = name.rsplit_once('.')?;
    if ext.eq_ignore_ascii_case("tex") {
        return None;
    }
    let by_id = LANGUAGES
        .iter()
        .find(|l| l.id.eq_ignore_ascii_case(ext) && l.extension.eq_ignore_ascii_case(ext));
    by_id.or_else(|| {
        LANGUAGES.iter().find(|l| {
            l.extension.eq_ignore_ascii_case(ext) && l.id != "pdftex"
                || l.aliases.iter().any(|a| a.eq_ignore_ascii_case(ext))
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_are_unique_and_found() {
        for (i, l) in LANGUAGES.iter().enumerate() {
            assert!(LANGUAGES.iter().skip(i + 1).all(|o| o.id != l.id), "{}", l.id);
            assert_eq!(language(l.id), Some(l));
            assert_eq!(language(&l.id.to_uppercase()), Some(l));
        }
        assert!(language("bogus").is_none());
    }

    #[test]
    fn suffixes_pick_the_plain_language() {
        let id = |p: &str| language_for_path(p).map(|l| l.id);
        assert_eq!(id("a/b.pdf"), Some("pdf"));
        assert_eq!(id("x.EPS"), None);
        assert_eq!(id("x.tif"), Some("tiff"));
        assert_eq!(id("x.tiff"), Some("tiff"));
        assert_eq!(id("x.jpg"), Some("jpeg"));
        assert_eq!(id("x.hpgl"), None);
        assert_eq!(id("x.tikz"), Some("tikz"));
        assert_eq!(id("x.asy"), Some("asy"));
        assert_eq!(id("x.tex"), None);
        assert_eq!(id("noext"), None);
        assert_eq!(id("dir.d/noext"), None);
    }

    #[test]
    fn statuses_name_their_task() {
        for l in LANGUAGES {
            assert_eq!(l.available(), !matches!(l.status, Status::Planned(_)));
            if l.status != Status::Available {
                assert!(l.task().is_some_and(|t| t.starts_with('B')), "{}", l.id);
            }
        }
    }
}
