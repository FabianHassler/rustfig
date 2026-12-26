//! How the writer spells strings (`docs/fig4.md` section 2): an identifier
//! where one is safe, a plain string, a raw string when the text holds
//! backslashes or quotes (LaTeX), a multi-line string for text with line
//! breaks, and escapes only where no other form can hold the text.

/// A name (color, style, key) bare when KDL allows it, else quoted.
pub fn bare_or_quoted(s: &str) -> String {
    let mut chars = s.chars();
    let bare = chars.next().is_some_and(|c| c.is_ascii_alphabetic())
        && chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
        && !matches!(s, "true" | "false" | "null" | "inf" | "nan");
    if bare {
        s.to_string()
    } else {
        string_value(s, 0)
    }
}

/// Characters no plain, raw or multi-line form can hold literally.
fn needs_escape(c: char, multi: bool) -> bool {
    if c == '\n' {
        return !multi;
    }
    matches!(c as u32,
        0x0000..=0x0008 | 0x000B..=0x001F | 0x007F | 0x0085 | 0x200E..=0x200F | 0x2028..=0x2029
        | 0x202A..=0x202E | 0x2066..=0x2069 | 0xFEFF)
}

/// The fewest `#` a raw string needs around `s`.
fn hashes_for(s: &str) -> usize {
    let mut best = 0;
    let mut run = 0;
    for c in s.chars() {
        if c == '#' {
            run += 1;
            best = best.max(run);
        } else {
            run = 0;
        }
    }
    best + 1
}

/// A string value; `indent` is the indentation of a multi-line string's
/// lines (its node's children's).
pub fn string_value(s: &str, indent: usize) -> String {
    if s.contains('\n') {
        let lines: Vec<&str> = s.split('\n').collect();
        let blank_but_not_empty = lines
            .iter()
            .any(|l| !l.is_empty() && l.chars().all(|c| c == ' ' || c == '\t'));
        if !blank_but_not_empty && !s.chars().any(|c| needs_escape(c, true)) {
            let raw = s.contains('\\') || s.contains("\"\"\"");
            let h = if raw { "#".repeat(hashes_for(s)) } else { String::new() };
            let pad = " ".repeat(indent);
            let mut out = format!("{h}\"\"\"\n");
            for l in &lines {
                if !l.is_empty() {
                    out.push_str(&pad);
                    out.push_str(l);
                }
                out.push('\n');
            }
            out.push_str(&pad);
            out.push_str("\"\"\"");
            out.push_str(&h);
            return out;
        }
        return escaped(s);
    }
    if s.chars().any(|c| needs_escape(c, false)) {
        return escaped(s);
    }
    if s.contains(['\\', '"']) {
        let h = "#".repeat(hashes_for(s));
        return format!("{h}\"{s}\"{h}");
    }
    format!("\"{s}\"")
}

/// A quoted string with escapes.
fn escaped(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if needs_escape(c, false) => {
                out.push_str(&format!("\\u{{{:x}}}", c as u32));
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
mod tests {
    use super::super::kdl::{parse, Value};
    use super::*;

    fn back(s: &str) -> String {
        let doc = format!("n {}\n", string_value(s, 4));
        let v = parse(&doc).unwrap_or_else(|e| panic!("{doc:?}: {e:?}"));
        match &v[0].entries[0].value {
            Value::Str(t) => t.to_string(),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn every_form_reads_back() {
        for s in [
            "",
            "plain",
            "$E_1 \\to E_2$",
            "quote \" inside",
            "\"#",
            "##\"##",
            "two\nlines",
            "ends with\n",
            "\nstarts",
            "  indented\n\tline",
            "blank\n  \nline",
            "latex \\\\\nnext \"\"\" line",
            "nul \u{0} and cr \r and nel \u{85}",
            "\"\"",
            "\"",
        ] {
            assert_eq!(back(s), s, "{s:?} as {}", string_value(s, 4));
        }
    }

    #[test]
    fn names() {
        assert_eq!(bare_or_quoted("skyblue"), "skyblue");
        assert_eq!(bare_or_quoted("true"), "\"true\"");
        assert_eq!(bare_or_quoted("my color"), "\"my color\"");
    }
}
