//! Installed fonts in the output (RustFig plan F7): subsets of a font named by
//! a text's `rustfig-font:` comment, and the pieces drivers need to embed
//! them.

use rustfig_base::text::Embedding;
use rustfig_base::text::LocalFont;
use std::sync::Arc;
use subsetter::GlyphRemapper;

/// The glyphs of one font that a document uses, numbered from 1 in order of
/// first use (0 is `.notdef`); a font that may only be embedded whole keeps
/// every glyph under its own number.
pub(crate) struct GlyphSet {
    pub font: Arc<LocalFont>,
    remap: GlyphRemapper,
    /// (new glyph id, character, advance in 1/1000 em)
    pub used: Vec<(u16, char, f64)>,
}

impl GlyphSet {
    pub fn new(font: Arc<LocalFont>) -> GlyphSet {
        let mut remap = GlyphRemapper::new();
        remap.remap(0);
        if font.embedding == Embedding::Whole {
            let n = font.face().map_or(0, |f| f.number_of_glyphs());
            for g in 1..n {
                remap.remap(g);
            }
        }
        GlyphSet {
            font,
            remap,
            used: Vec::new(),
        }
    }

    /// The new glyph id and advance of `ch`, registering it. `None` when the
    /// font can't be read, or the set holds `max` glyphs already.
    pub fn code(&mut self, ch: char, max: usize) -> Option<(u16, f64)> {
        if let Some(&(g, _, a)) = self.used.iter().find(|u| u.1 == ch) {
            return Some((g, a));
        }
        if self.used.len() >= max {
            return None;
        }
        let face = self.font.face()?;
        let old = self.font.glyph(&face, ch);
        let adv = self.font.advance_1000(&face, old);
        let new = self.remap.remap(old);
        self.used.push((new, ch, adv));
        Some((new, adv))
    }

    /// The font reduced to the used glyphs (glyph ids renumbered, no `cmap`);
    /// every glyph, unrenumbered, for a font embedded whole.
    pub fn subset(&self) -> Option<Vec<u8>> {
        subsetter::subset(&self.font.data, self.font.index, &self.remap).ok()
    }
}

/// A subset's tag for the PDF font name (`ABCDEF+`), from the used glyphs.
pub(crate) fn subset_tag(name: &str, used: &[(u16, char, f64)]) -> String {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in name
        .bytes()
        .chain(used.iter().flat_map(|u| u.1.to_string().into_bytes()))
    {
        h = (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3);
    }
    (0..6)
        .map(|i| char::from(b'A' + u8::try_from((h >> (i * 5)) % 26).unwrap_or(0)))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use rustfig_base::text::{ps_face, Embedding, LocalFont};

    /// A built-in face with the font file `data` (its own when `None`),
    /// marked as allowing `embedding`.
    fn face_as(embedding: Embedding, data: Option<Vec<u8>>) -> Option<Arc<LocalFont>> {
        let f = ps_face(0)?.font;
        // A subset is a single font: face 0.
        let index = if data.is_some() { 0 } else { f.index };
        Some(Arc::new(LocalFont {
            name: f.name.clone(),
            family: f.family.clone(),
            post_script_name: f.post_script_name.clone(),
            data: data.unwrap_or_else(|| f.data.clone()),
            index,
            cff: f.cff,
            embedding,
            bold: f.bold,
            italic: f.italic,
        }))
    }

    fn glyph_count(data: Vec<u8>) -> u16 {
        face_as(Embedding::Subset, Some(data))
            .and_then(|f| f.face().map(|x| x.number_of_glyphs()))
            .unwrap_or(0)
    }

    #[test]
    fn a_font_embedded_whole_keeps_its_glyph_numbers() {
        let (Some(whole), Some(part)) = (face_as(Embedding::Whole, None), face_as(Embedding::Subset, None)) else {
            return; // no built-in face in this build
        };
        let face = whole.face().unwrap();
        let old = whole.glyph(&face, 'R');
        let all = face.number_of_glyphs();
        let mut w = GlyphSet::new(whole.clone());
        assert_eq!(w.code('R', 1000).unwrap().0, old);
        assert_eq!(glyph_count(w.subset().unwrap()), all);
        let mut p = GlyphSet::new(part);
        assert_eq!(p.code('R', 1000).unwrap().0, 1);
        let n = glyph_count(p.subset().unwrap());
        assert!(n > 1 && n < all, "{n} of {all}");
    }
}
