//! Fig's Symbol and ZapfDingbats codes: what each stored byte stands for
//! (the character map, E5), and the reverse, so typing a Unicode character
//! in a Symbol-font text stores its Symbol byte.
//!
// The tables are rustfig-base's (ported from fig2dev's gensvg.c).

pub use rustfig_base::text::{DINGBAT_CHAR, SYMBOL_CHAR};

/// The Fig font numbers of Symbol and ZapfDingbats in PostScript mode.
pub const FONT_SYMBOL: i32 = 32;
/// ZapfDingbats.
pub const FONT_DINGBATS: i32 = 34;

/// The table of a font, if it is Symbol or ZapfDingbats.
pub fn table_for(font: i32) -> Option<&'static [u32; 256]> {
    match font {
        FONT_SYMBOL => Some(&SYMBOL_CHAR),
        FONT_DINGBATS => Some(&DINGBAT_CHAR),
        _ => None,
    }
}

/// Unicode shown for a stored byte of a Symbol or Dingbats text.
pub fn code_to_unicode(font: i32, code: u8) -> Option<char> {
    let t = table_for(font)?;
    t.get(usize::from(code))
        .filter(|&&u| u != 0)
        .and_then(|&u| char::from_u32(u))
}

/// The char that stores `c` for `font`: for Symbol and Dingbats the char
/// whose code is the glyph's byte (the model keeps text bytes below 256 as
/// chars of that value, as fig2dev reads them); `None` when the font has no
/// such glyph. For other fonts `c` stays as it is.
pub fn store_char(font: i32, c: char) -> Option<char> {
    let Some(t) = table_for(font) else {
        return Some(c);
    };
    let u = u32::from(c);
    let pos = t.iter().position(|&x| x != 0 && x == u)?;
    u8::try_from(pos).ok().map(char::from)
}

/// All glyphs of a Symbol or Dingbats font as (stored code, Unicode).
pub fn glyphs(font: i32) -> Vec<(u8, char)> {
    (0..=255u8)
        .filter_map(|b| code_to_unicode(font, b).map(|c| (b, c)))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sum_is_symbol_0xe5() {
        assert_eq!(store_char(FONT_SYMBOL, '∑'), Some('\u{e5}'));
        assert_eq!(code_to_unicode(FONT_SYMBOL, 0xe5), Some('∑'));
        assert_eq!(store_char(0, '∑'), Some('∑'));
        assert_eq!(store_char(FONT_SYMBOL, 'é'), None);
    }
}
