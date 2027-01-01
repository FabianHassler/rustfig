//! Laying out a text (V16 wrapped text, modes.md A12): its measure in its
//! font, and a wrapped text's lines. A font text with a width breaks at
//! spaces ([`rustfig_text::wrap_text`]) and is drawn and exported as one
//! text per line; a LaTeX text is set in a `\parbox` of the width.

use rustfig_geom::{Affine, Point, FIG_PER_INCH, FIG_PER_POINT};
use rustfig_model::{Justify, Text};

/// The text's measure in its font (an installed font first, else its Fig
/// font).
pub fn measure(t: &Text, s: &str) -> rustfig_text::Metrics {
    if let Some(m) = t
        .local_font
        .as_deref()
        .and_then(|n| rustfig_text::measure_local(n, t.size, s))
    {
        return m;
    }
    let req = rustfig_text::FontRequest::for_fig(t.font, t.is_postscript());
    rustfig_text::measure(&req, t.size, s)
}

/// The width a wrapped text breaks within, if it has a usable one.
pub fn wrap_width(t: &Text) -> Option<f64> {
    t.wrap.filter(|w| w.is_finite() && *w > 0.0)
}

/// The text as it is laid out: a wrapped font text with a newline where
/// each line breaks (the same characters, so positions in it are the
/// text's); any other text as it is.
pub fn display_text(t: &Text) -> String {
    match wrap_width(t) {
        Some(w) if !t.is_special() => rustfig_text::wrap_text(&t.text, w, &|s| measure(t, s).width),
        _ => t.text.clone(),
    }
}

/// The distance from one line's baseline to the next (as `Text::corners`).
pub fn line_step(t: &Text) -> f64 {
    let s = t.size.max(0.0) * FIG_PER_POINT * rustfig_text::LINE_SPACING;
    if s.is_finite() {
        s
    } else {
        0.0
    }
}

/// A wrapped LaTeX text's source: a top-aligned `\parbox` of the width,
/// the lines set flush as the text's justification says.
pub fn parbox(t: &Text, width: f64) -> String {
    let bp = width / FIG_PER_INCH * 72.0;
    let align = match t.justify {
        Justify::Left => "\\raggedright",
        Justify::Center => "\\centering",
        Justify::Right => "\\raggedleft",
    };
    format!("\\parbox[t]{{{bp:.2}bp}}{{{align} {}}}", t.text)
}

/// What draws and exports a text: a wrapped font text's lines (each a
/// plain text one line step below the one before, along the angle, with
/// its measure), a wrapped LaTeX text as one text in a `\parbox`, any other
/// text as it is.
pub fn line_texts(t: &Text) -> Vec<Text> {
    let Some(w) = wrap_width(t) else {
        return vec![t.clone()];
    };
    let mut plain = t.clone();
    plain.wrap = None;
    plain.wrapped_lines = 0;
    if t.is_special() {
        plain.text = parbox(t, w);
        return vec![plain];
    }
    let rot = Affine::rotate(if t.angle.is_finite() { t.angle } else { 0.0 });
    let step = line_step(t);
    let shown = display_text(t);
    let mut out = Vec::new();
    for (i, line) in shown.split('\n').enumerate() {
        if line.is_empty() {
            continue;
        }
        let mut l = plain.clone();
        l.text = line.to_string();
        l.origin = t.origin + rot.apply_vec(Point::new(0.0, step * i as f64));
        let m = measure(&l, line);
        l.length = m.width;
        l.height = m.ascent;
        out.push(l);
    }
    out
}

/// Set the stored measure: the width of the widest line, the first line's
/// ascent, and for a wrapped text the number of lines (a wrapped LaTeX
/// text: the width, its lines guessed from the source).
pub fn fix_metrics(t: &mut Text) {
    match wrap_width(t) {
        None => {
            let m = measure(t, &t.text);
            t.length = m.width;
            t.height = m.ascent;
            t.wrapped_lines = 0;
        }
        Some(w) => {
            let shown = rustfig_text::wrap_text(&t.text, w, &|s| measure(t, s).width);
            let mut widest: f64 = 0.0;
            for line in shown.split('\n') {
                widest = widest.max(measure(t, line).width);
            }
            t.length = if t.is_special() { w } else { widest };
            t.height = measure(t, &t.text).ascent;
            t.wrapped_lines = u32::try_from(shown.split('\n').count()).unwrap_or(u32::MAX);
        }
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;

    fn text(s: &str, wrap: Option<f64>) -> Text {
        let mut t = rustfig_model::annotation::default_label(&rustfig_model::Style::default());
        t.text = s.to_string();
        t.flags = rustfig_model::text_flags::POSTSCRIPT;
        t.wrap = wrap;
        t
    }

    #[test]
    fn a_wrapped_font_text_is_its_lines() {
        let t = text("one two three four five six", Some(1200.0));
        let lines = line_texts(&t);
        assert!(lines.len() > 1, "{lines:?}");
        assert!(lines.iter().all(|l| l.wrap.is_none() && l.length <= 1200.0));
        let joined: Vec<&str> = lines.iter().map(|l| l.text.as_str()).collect();
        assert_eq!(joined.join(" "), t.text);
        assert_eq!(lines[1].origin.y - lines[0].origin.y, line_step(&t));
        let mut m = t.clone();
        fix_metrics(&mut m);
        assert_eq!(m.wrapped_lines as usize, lines.len());
        assert_eq!(display_text(&t).chars().count(), t.text.chars().count());
        // Not wrapped: itself.
        assert_eq!(line_texts(&text("a b", None)), vec![text("a b", None)]);
    }

    #[test]
    fn a_wrapped_latex_text_is_a_parbox() {
        let mut t = text("$x$ and $y$", Some(2400.0));
        t.flags = rustfig_model::text_flags::SPECIAL;
        t.justify = Justify::Center;
        let lines = line_texts(&t);
        assert_eq!(lines.len(), 1);
        assert_eq!(lines[0].text, "\\parbox[t]{144.00bp}{\\centering $x$ and $y$}");
    }
}
