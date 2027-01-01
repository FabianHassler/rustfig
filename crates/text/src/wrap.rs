//! Wrapped text (V16, Text mode's right button; modes.md A12): a text given
//! a width breaks at spaces into lines no wider than that (a word wider
//! than the width keeps a line of its own). RustFig's own.

/// The wrapped form of `text`: each space where a line breaks becomes a
/// newline, so character positions stay the same (the caret, the
/// selection). `width` in the units `measure` gives; newlines already in
/// the text stay.
pub fn wrap_text(text: &str, width: f64, measure: &dyn Fn(&str) -> f64) -> String {
    if !(width.is_finite() && width > 0.0) {
        return text.to_string();
    }
    let mut out = String::with_capacity(text.len());
    for (k, para) in text.split('\n').enumerate() {
        if k > 0 {
            out.push('\n');
        }
        // The line so far, and the last space in it (a byte in `line`).
        let mut line = String::new();
        let mut space: Option<usize> = None;
        for c in para.chars() {
            line.push(c);
            if c == ' ' {
                space = Some(line.len() - 1);
                continue;
            }
            if measure(line.trim_end()) > width {
                if let Some(s) = space.take() {
                    // Break at the last space: it becomes the newline.
                    let rest = line.split_off(s + 1);
                    line.pop();
                    out.push_str(&line);
                    out.push('\n');
                    line = rest;
                    space = line.rfind(' ');
                }
            }
        }
        out.push_str(&line);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One unit per character.
    fn chars(s: &str) -> f64 {
        s.chars().count() as f64
    }

    #[test]
    fn breaks_at_spaces_keeping_positions() {
        let w = wrap_text("the quick brown fox", 10.0, &chars);
        assert_eq!(w, "the quick\nbrown fox");
        assert_eq!(w.chars().count(), "the quick brown fox".chars().count());
        assert_eq!(wrap_text("a b c d", 3.0, &chars), "a b\nc d");
        // A word wider than the width keeps its own line.
        assert_eq!(wrap_text("a verylongword b", 4.0, &chars), "a\nverylongword\nb");
        // Newlines stay; no width: nothing changes.
        assert_eq!(wrap_text("ab cd\nef", 2.0, &chars), "ab\ncd\nef");
        assert_eq!(wrap_text("ab cd", f64::NAN, &chars), "ab cd");
        assert_eq!(wrap_text("", 5.0, &chars), "");
        assert_eq!(wrap_text("äö üß", 2.0, &chars), "äö\nüß");
    }
}
