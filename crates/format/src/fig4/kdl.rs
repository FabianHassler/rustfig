//! A KDL 2.0 reader for Fig 4 files (V4): the whole language (comments,
//! slashdash, line continuations, escapes, multi-line and raw strings,
//! typed values, hexadecimal, octal and binary numbers, Unicode spaces and
//! newlines), without keeping the file's formatting: it builds only names,
//! values and children, in one pass over the bytes. The `kdl` crate keeps
//! every space and comment and was about 40 times slower on large figures;
//! the tests compare this reader with it on KDL's own test suite and on
//! random input.
//!
//! Never panics; nesting is capped; errors carry the byte offset.

/// A node: `(type)name entries… { children }`. Names and strings without
/// escapes borrow from the parsed text.
#[derive(Debug, Clone, PartialEq)]
pub struct Node<'a> {
    pub ty: Option<Cow<'a, str>>,
    pub name: Cow<'a, str>,
    /// Byte offset of the node's start in the parsed text.
    pub offset: usize,
    pub entries: Vec<Entry<'a>>,
    /// `None` without a children block, `Some(empty)` for `{}`.
    pub children: Option<Vec<Node<'a>>>,
}

/// An argument (`name` is `None`) or a property.
#[derive(Debug, Clone, PartialEq)]
pub struct Entry<'a> {
    pub name: Option<Cow<'a, str>>,
    pub ty: Option<Cow<'a, str>>,
    pub value: Value<'a>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Value<'a> {
    Str(Cow<'a, str>),
    /// An integer. One outside the `i64` range is read as a [`Value::Float`]
    /// (KDL lets a reader limit integers; a figure writes none that large).
    Int(i64),
    Float(f64),
    Bool(bool),
    Null,
}

/// A syntax error at a byte offset.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KdlError {
    pub offset: usize,
    pub message: String,
}

use std::borrow::Cow;

/// Deepest nesting of children blocks.
pub const MAX_DEPTH: usize = 256;

/// Parse a KDL 2.0 document.
pub fn parse(src: &str) -> Result<Vec<Node<'_>>, KdlError> {
    check_code_points(src)?;
    let mut p = Parser {
        s: src.as_bytes(),
        src,
        i: 0,
        depth: 0,
    };
    if src.starts_with('\u{FEFF}') {
        p.i = 3;
    }
    p.nodes(false)
}

/// Texts at least this long are parsed in pieces on several threads.
pub const PIECES_MIN_BYTES: usize = 1 << 20;

/// [`parse`], on several threads for a large text (native builds): the text
/// is cut where a line starts with a letter, the start of a top-level node
/// unless the cut falls inside a string, a comment, a children block or a
/// node continued over the line break. Each of those leaves the piece before
/// the cut unfinished, which [`parse`] refuses (a continuation `\` or a
/// slashdash `/-` ending the line is never cut after), so a cut in the wrong
/// place only costs a second parse of the whole text in one piece. Same
/// result as [`parse`], offsets included.
pub fn parse_large(src: &str) -> Result<Vec<Node<'_>>, KdlError> {
    #[cfg(not(target_arch = "wasm32"))]
    if src.len() >= PIECES_MIN_BYTES {
        let threads = std::thread::available_parallelism()
            .map_or(1, std::num::NonZero::get)
            .min(16);
        if threads >= 2 {
            if let Some(nodes) = parse_in_pieces(src, threads * 2) {
                return Ok(nodes);
            }
        }
    }
    parse(src)
}

/// The byte offsets where pieces start (0 first): about `pieces` of them,
/// each after a newline followed by an ASCII letter, never after a line
/// ending in `\` or `/-`.
pub fn cut_points(src: &str, pieces: usize) -> Vec<usize> {
    let b = src.as_bytes();
    let mut cuts = vec![0];
    let step = src.len() / pieces.max(1);
    if step == 0 {
        return cuts;
    }
    let mut from = step;
    while from < b.len() {
        let Some(nl) = b.get(from..).and_then(|r| r.iter().position(|&c| c == b'\n')) else {
            break;
        };
        let at = from + nl + 1;
        let line = b.get(cuts.last().copied().unwrap_or(0)..from + nl).unwrap_or(&[]);
        let line = line.rsplit(|&c| c == b'\n').next().unwrap_or(&[]);
        let end = line.trim_ascii_end();
        let joined = end.ends_with(b"\\") || end.ends_with(b"/-");
        if !joined && b.get(at).is_some_and(u8::is_ascii_alphabetic) {
            cuts.push(at);
            from = at + step;
        } else {
            from = at;
        }
    }
    cuts
}

#[cfg(not(target_arch = "wasm32"))]
fn parse_in_pieces(src: &str, pieces: usize) -> Option<Vec<Node<'_>>> {
    fn shift(nodes: &mut [Node<'_>], by: usize) {
        for n in nodes {
            n.offset += by;
            if let Some(c) = &mut n.children {
                shift(c, by);
            }
        }
    }
    let cuts = cut_points(src, pieces);
    if cuts.len() < 2 {
        return None;
    }
    let spans: Vec<(usize, usize)> = cuts
        .iter()
        .zip(cuts.iter().skip(1).chain(std::iter::once(&src.len())))
        .map(|(&a, &b)| (a, b))
        .collect();
    let results: Vec<Option<Vec<Node<'_>>>> = std::thread::scope(|sc| {
        let handles: Vec<_> = spans
            .iter()
            .map(|&(a, b)| {
                sc.spawn(move || {
                    let mut nodes = parse(src.get(a..b)?).ok()?;
                    shift(&mut nodes, a);
                    Some(nodes)
                })
            })
            .collect();
        handles.into_iter().map(|h| h.join().ok().flatten()).collect()
    });
    let mut out = Vec::new();
    for r in results {
        out.extend(r?);
    }
    Some(out)
}

/// The 1-based line of a byte offset.
pub fn line_of(src: &str, offset: usize) -> usize {
    let end = offset.min(src.len());
    1 + src
        .as_bytes()
        .get(..end)
        .map_or(0, |b| b.iter().filter(|&&c| c == b'\n').count())
}

fn err<T>(offset: usize, message: impl Into<String>) -> Result<T, KdlError> {
    Err(KdlError {
        offset,
        message: message.into(),
    })
}

fn disallowed(c: char) -> bool {
    matches!(c as u32,
        0x0000..=0x0008 | 0x000E..=0x001F | 0x007F | 0x200E..=0x200F | 0x202A..=0x202E | 0x2066..=0x2069 | 0xFEFF)
}

/// Code points KDL forbids anywhere (a byte-order mark only at the start).
fn check_code_points(src: &str) -> Result<(), KdlError> {
    let start = if src.starts_with('\u{FEFF}') { 3 } else { 0 };
    let b = src.as_bytes();
    let mut i = start;
    while let Some(&c) = b.get(i) {
        // Skip the run of plain ASCII (printable, tab and line breaks) in
        // one vectorized scan: nearly all of a figure.
        if (0x20..0x7F).contains(&c) || (0x09..=0x0D).contains(&c) {
            i += b
                .get(i..)
                .and_then(|r| {
                    r.iter()
                        .position(|&c| !((0x20..0x7F).contains(&c) || (0x09..=0x0D).contains(&c)))
                })
                .unwrap_or(b.len() - i);
            continue;
        }
        if c < 0x80 {
            if c != b'\t' && c != b'\n' && c != b'\r' && c != 0x0B && c != 0x0C && (c < 0x20 || c == 0x7F) {
                return err(i, "a control character is not allowed here");
            }
            i += 1;
        } else {
            let ch = src.get(i..).and_then(|r| r.chars().next()).unwrap_or(' ');
            if disallowed(ch) {
                return err(i, format!("the character U+{:04X} is not allowed", ch as u32));
            }
            i += ch.len_utf8();
        }
    }
    Ok(())
}

fn is_unicode_space(c: char) -> bool {
    matches!(
        c,
        '\t' | ' ' | '\u{00A0}' | '\u{1680}' | '\u{2000}'..='\u{200A}' | '\u{202F}' | '\u{205F}' | '\u{3000}'
    )
}

fn is_newline_char(c: char) -> bool {
    matches!(
        c,
        '\n' | '\r' | '\u{0085}' | '\u{000B}' | '\u{000C}' | '\u{2028}' | '\u{2029}'
    )
}

/// ASCII characters that may stand in an identifier (a table: the reader's
/// hot loop).
const IDENT_ASCII: [bool; 128] = {
    let mut t = [false; 128];
    let mut c = 0x21;
    while c < 0x7F {
        t[c] = !matches!(
            c as u8,
            b'\\' | b'/' | b'(' | b')' | b'{' | b'}' | b';' | b'[' | b']' | b'"' | b'#' | b'='
        );
        c += 1;
    }
    t
};

fn is_ident_char(c: char) -> bool {
    if let Some(&t) = IDENT_ASCII.get(c as usize) {
        return t;
    }
    !(is_unicode_space(c)
        || is_newline_char(c)
        || matches!(
            c,
            '\\' | '/' | '(' | ')' | '{' | '}' | ';' | '[' | ']' | '"' | '#' | '='
        )
        || disallowed(c))
}

struct Parser<'a> {
    s: &'a [u8],
    src: &'a str,
    i: usize,
    depth: usize,
}

impl<'a> Parser<'a> {
    fn peek(&self) -> Option<u8> {
        self.s.get(self.i).copied()
    }

    fn peek_at(&self, k: usize) -> Option<u8> {
        self.s.get(self.i + k).copied()
    }

    fn rest(&self) -> &'a str {
        self.src.get(self.i..).unwrap_or("")
    }

    fn char_at(&self, i: usize) -> Option<char> {
        self.src.get(i..)?.chars().next()
    }

    fn starts(&self, pat: &str) -> bool {
        self.s.get(self.i..).is_some_and(|r| r.starts_with(pat.as_bytes()))
    }

    /// Length of the newline at `i`, if one starts there.
    fn newline_len(&self, i: usize) -> usize {
        match self.s.get(i) {
            Some(b'\r') => {
                if self.s.get(i + 1) == Some(&b'\n') {
                    2
                } else {
                    1
                }
            }
            Some(b'\n' | 0x0B | 0x0C) => 1,
            Some(&c) if c >= 0x80 => match self.char_at(i) {
                Some(ch) if is_newline_char(ch) => ch.len_utf8(),
                _ => 0,
            },
            _ => 0,
        }
    }

    /// Length of a Unicode space at `i`.
    fn space_len(&self, i: usize) -> usize {
        match self.s.get(i) {
            Some(b' ' | b'\t') => 1,
            Some(&c) if c >= 0x80 => match self.char_at(i) {
                Some(ch) if is_unicode_space(ch) => ch.len_utf8(),
                _ => 0,
            },
            _ => 0,
        }
    }

    /// `/* … */`, nested.
    fn block_comment(&mut self) -> Result<(), KdlError> {
        let start = self.i;
        self.i += 2;
        let mut level = 1usize;
        while level > 0 {
            match self.peek() {
                None => return err(start, "unclosed comment"),
                Some(b'/') if self.peek_at(1) == Some(b'*') => {
                    level += 1;
                    self.i += 2;
                }
                Some(b'*') if self.peek_at(1) == Some(b'/') => {
                    level -= 1;
                    self.i += 2;
                }
                Some(_) => self.i += 1,
            }
        }
        Ok(())
    }

    /// `// …` up to (not including) the newline.
    fn line_comment(&mut self) {
        while self.peek().is_some() && self.newline_len(self.i) == 0 {
            self.i += 1;
        }
    }

    /// Unicode spaces and block comments (`ws*`). True if any.
    fn ws(&mut self) -> Result<bool, KdlError> {
        let start = self.i;
        loop {
            let n = self.space_len(self.i);
            if n > 0 {
                self.i += n;
            } else if self.starts("/*") {
                self.block_comment()?;
            } else {
                break;
            }
        }
        Ok(self.i > start)
    }

    /// `plain-node-space+`: spaces, block comments and line continuations.
    fn plain_node_space(&mut self) -> Result<bool, KdlError> {
        let start = self.i;
        loop {
            let moved = self.ws()?;
            if self.peek() == Some(b'\\') {
                // escline: '\' ws* (single-line-comment | newline | eof)
                let save = self.i;
                self.i += 1;
                self.ws()?;
                if self.starts("//") {
                    self.line_comment();
                    self.i += self.newline_len(self.i);
                } else if self.peek().is_none() {
                } else {
                    let n = self.newline_len(self.i);
                    if n == 0 {
                        self.i = save;
                        break;
                    }
                    self.i += n;
                }
                continue;
            }
            if !moved {
                break;
            }
        }
        Ok(self.i > start)
    }

    /// Line space: newlines, spaces, comments (between nodes).
    fn line_space(&mut self) -> Result<(), KdlError> {
        loop {
            let n = self.newline_len(self.i);
            if n > 0 {
                self.i += n;
                continue;
            }
            if self.starts("//") {
                self.line_comment();
                continue;
            }
            if self.plain_node_space()? {
                continue;
            }
            break;
        }
        Ok(())
    }

    /// Nodes up to the end (or up to `}` inside children).
    fn nodes(&mut self, inner: bool) -> Result<Vec<Node<'a>>, KdlError> {
        let mut out = Vec::new();
        loop {
            self.line_space()?;
            match self.peek() {
                None if inner => return err(self.i, "a children block is not closed with }"),
                None => return Ok(out),
                Some(b'}') if inner => return Ok(out),
                Some(b'}') => return err(self.i, "unexpected }"),
                _ => {}
            }
            let skip = if self.starts("/-") {
                self.i += 2;
                self.line_space()?;
                true
            } else {
                false
            };
            let node = self.node(inner)?;
            if !skip {
                out.push(node);
            }
        }
    }

    /// One node and its terminator.
    fn node(&mut self, inner: bool) -> Result<Node<'a>, KdlError> {
        let offset = self.i;
        let ty = if self.peek() == Some(b'(') {
            let t = self.type_annotation()?;
            self.node_space()?;
            Some(t)
        } else {
            None
        };
        let name = match self.string()? {
            Some(n) => n,
            None => return err(self.i, "a node name is expected here"),
        };
        let mut node = Node {
            ty,
            name,
            offset,
            entries: Vec::with_capacity(8),
            children: None,
        };
        let mut children_seen = false;
        loop {
            if !children_seen {
                self.int_run(&mut node.entries);
            }
            let spaced = self.node_space()?;
            // Slashdash: skip the next entry or children block.
            if self.starts("/-") {
                if !spaced && !children_seen {
                    return err(self.i, "space is needed before /-");
                }
                self.i += 2;
                // Spaces, newlines and comments may come between `/-` and
                // what it skips.
                self.line_space()?;
                if self.peek() == Some(b'{') {
                    self.children()?;
                } else {
                    if children_seen {
                        return err(self.i, "only children blocks may follow a children block");
                    }
                    self.entry()?;
                }
                continue;
            }
            match self.peek() {
                None => return Ok(node),
                Some(b';') => {
                    self.i += 1;
                    return Ok(node);
                }
                Some(b'}') if inner => return Ok(node),
                Some(b'}') => return err(self.i, "unexpected }"),
                Some(b'{') => {
                    if children_seen {
                        return err(self.i, "a node has one children block");
                    }
                    node.children = Some(self.children()?);
                    children_seen = true;
                    continue;
                }
                _ => {}
            }
            if self.starts("//") {
                self.line_comment();
                self.i += self.newline_len(self.i);
                return Ok(node);
            }
            let n = self.newline_len(self.i);
            if n > 0 {
                self.i += n;
                return Ok(node);
            }
            if children_seen {
                return err(self.i, "nothing but children blocks may follow a children block");
            }
            if !spaced {
                return err(self.i, "space is needed between a node's entries");
            }
            let e = self.entry()?;
            node.entries.push(e);
        }
    }

    /// Arguments that are one space and a plain decimal integer (a
    /// figure's coordinates, the bulk of a large file), read without the
    /// general entry path. Stops, consuming nothing more, before anything
    /// else: what follows is read as [`Self::entry`] reads it, with the same
    /// values and errors.
    fn int_run(&mut self, out: &mut Vec<Entry<'a>>) {
        while self.s.get(self.i) == Some(&b' ') {
            let mut j = self.i + 1;
            let neg = self.s.get(j) == Some(&b'-');
            if neg {
                j += 1;
            }
            let d0 = j;
            let mut v: i64 = 0;
            while let Some(&c) = self.s.get(j) {
                // 18 digits always fit in an i64.
                if !c.is_ascii_digit() || j - d0 >= 18 {
                    break;
                }
                v = v * 10 + i64::from(c - b'0');
                j += 1;
            }
            if j == d0 {
                return;
            }
            // Ends the value, and no `=`, comment or continuation follows.
            let ends = match (self.s.get(j), self.s.get(j + 1)) {
                (None | Some(b'\n' | b'\r' | b';' | b'}'), _) => true,
                (Some(b' '), Some(&c)) => c < 0x80 && !matches!(c, b' ' | b'\t' | b'=' | b'\\' | b'/'),
                _ => false,
            };
            if !ends {
                return;
            }
            out.push(Entry {
                name: None,
                ty: None,
                value: Value::Int(if neg { -v } else { v }),
            });
            self.i = j;
        }
    }

    /// `node-space*`: true if any space was crossed.
    fn node_space(&mut self) -> Result<bool, KdlError> {
        self.plain_node_space()
    }

    fn children(&mut self) -> Result<Vec<Node<'a>>, KdlError> {
        if self.depth >= MAX_DEPTH {
            return err(self.i, format!("children nested deeper than {MAX_DEPTH} levels"));
        }
        self.i += 1; // '{'
        self.depth += 1;
        let v = self.nodes(true)?;
        self.depth -= 1;
        self.i += 1; // '}'
        Ok(v)
    }

    /// `(type)`.
    fn type_annotation(&mut self) -> Result<Cow<'a, str>, KdlError> {
        self.i += 1;
        self.node_space()?;
        let t = match self.string()? {
            Some(t) => t,
            None => return err(self.i, "a type name is expected"),
        };
        self.node_space()?;
        if self.peek() != Some(b')') {
            return err(self.i, "a type annotation is closed with )");
        }
        self.i += 1;
        Ok(t)
    }

    /// An argument or a property.
    fn entry(&mut self) -> Result<Entry<'a>, KdlError> {
        if self.peek() == Some(b'(') {
            let ty = self.type_annotation()?;
            self.node_space()?;
            let value = self.value()?;
            return Ok(Entry {
                name: None,
                ty: Some(ty),
                value,
            });
        }
        let start = self.i;
        let first = self.value()?;
        // No `=` can follow: the end of the line or node, or one space and
        // then a character that starts no `=`, comment, continuation or
        // further space (the common case, between coordinates).
        let plain = match (self.peek(), self.peek_at(1)) {
            (None | Some(b'\n' | b'\r' | b';' | b'}'), _) => true,
            (Some(b' '), Some(c)) => c < 0x80 && !matches!(c, b' ' | b'\t' | b'=' | b'\\' | b'/'),
            _ => false,
        };
        if plain {
            return Ok(Entry {
                name: None,
                ty: None,
                value: first,
            });
        }
        // A property: a string, then `=`.
        let save = self.i;
        self.node_space()?;
        if self.peek() == Some(b'=') {
            let Value::Str(key) = first else {
                return err(start, "a property name must be a string");
            };
            // A keyword (#true) is no string, `value` gave Bool: covered above.
            self.i += 1;
            self.node_space()?;
            let ty = if self.peek() == Some(b'(') {
                let t = self.type_annotation()?;
                self.node_space()?;
                Some(t)
            } else {
                None
            };
            let value = self.value()?;
            return Ok(Entry {
                name: Some(key),
                ty,
                value,
            });
        }
        self.i = save;
        Ok(Entry {
            name: None,
            ty: None,
            value: first,
        })
    }

    /// A value: string, number or keyword.
    fn value(&mut self) -> Result<Value<'a>, KdlError> {
        match self.peek() {
            Some(b'#') if self.peek_at(1) != Some(b'"') && self.peek_at(1) != Some(b'#') => self.keyword(),
            Some(b'"' | b'#') => match self.string()? {
                Some(s) => Ok(Value::Str(s)),
                None => err(self.i, "a value is expected"),
            },
            _ => {
                let start = self.i;
                let word = self.bare_word();
                if word.is_empty() {
                    return err(start, "a value is expected here");
                }
                if looks_numeric(word) {
                    return number(word).ok_or_else(|| KdlError {
                        offset: start,
                        message: format!("{word:?} is not a number"),
                    });
                }
                ident(word, start).map(Value::Str)
            }
        }
    }

    fn keyword(&mut self) -> Result<Value<'a>, KdlError> {
        let start = self.i;
        self.i += 1;
        let word = self.bare_word();
        let v = match word {
            "true" => Value::Bool(true),
            "false" => Value::Bool(false),
            "null" => Value::Null,
            "inf" => Value::Float(f64::INFINITY),
            "-inf" => Value::Float(f64::NEG_INFINITY),
            "nan" => Value::Float(f64::NAN),
            _ => return err(start, format!("unknown keyword #{word}")),
        };
        Ok(v)
    }

    /// The longest run of identifier characters at the cursor.
    fn bare_word(&mut self) -> &'a str {
        let start = self.i;
        while let Some(c) = self.peek() {
            if c < 0x80 {
                if IDENT_ASCII.get(usize::from(c)).copied().unwrap_or(false) {
                    self.i += 1;
                } else {
                    break;
                }
            } else {
                match self.char_at(self.i) {
                    Some(ch) if is_ident_char(ch) => self.i += ch.len_utf8(),
                    _ => break,
                }
            }
        }
        self.src.get(start..self.i).unwrap_or("")
    }

    /// A string (identifier, quoted or raw); `None` if none starts here.
    fn string(&mut self) -> Result<Option<Cow<'a, str>>, KdlError> {
        match self.peek() {
            Some(b'"') => self.quoted().map(Some),
            Some(b'#') if matches!(self.peek_at(1), Some(b'"' | b'#')) => self.raw().map(Some),
            Some(b'#') => Ok(None),
            _ => {
                let start = self.i;
                let word = self.bare_word();
                if word.is_empty() {
                    return Ok(None);
                }
                if looks_numeric(word) {
                    return err(start, format!("{word:?} looks like a number: quote it"));
                }
                ident(word, start).map(Some)
            }
        }
    }

    /// `"…"` or `"""…"""`.
    fn quoted(&mut self) -> Result<Cow<'a, str>, KdlError> {
        let start = self.i;
        if self.starts("\"\"\"") {
            self.i += 3;
            let body_start = self.i;
            // Find the closing `"""` that is not escaped.
            loop {
                match self.peek() {
                    None => return err(start, "unclosed multi-line string"),
                    Some(b'\\') => self.i += 2,
                    Some(b'"') if self.starts("\"\"\"") => break,
                    Some(_) => self.i += 1,
                }
            }
            let raw = self.src.get(body_start..self.i).unwrap_or("");
            self.i += 3;
            let text = dedent(raw).ok_or(KdlError {
                offset: start,
                message: "a multi-line string's lines must start with the closing line's indentation".into(),
            })?;
            return unescape(&text, true).map(Cow::Owned).ok_or(KdlError {
                offset: start,
                message: "a bad escape in a string".into(),
            });
        }
        self.i += 1;
        let body_start = self.i;
        let mut has_escape = false;
        loop {
            match self.peek() {
                None => return err(start, "unclosed string"),
                Some(b'"') => break,
                Some(b'\\') => {
                    has_escape = true;
                    self.i += 1;
                    // An escaped quote or backslash must not end the string.
                    if matches!(self.peek(), Some(b'"' | b'\\')) {
                        self.i += 1;
                    }
                }
                Some(_) => {
                    if self.newline_len(self.i) > 0 && !has_escape_before_newline(self.s, body_start, self.i) {
                        return err(
                            self.i,
                            "a newline in a single-line string (use \"\"\" for several lines)",
                        );
                    }
                    self.i += 1;
                }
            }
        }
        let body = self.src.get(body_start..self.i).unwrap_or("");
        self.i += 1;
        if !has_escape {
            return Ok(Cow::Borrowed(body));
        }
        unescape(body, false).map(Cow::Owned).ok_or(KdlError {
            offset: start,
            message: "a bad escape in a string".into(),
        })
    }

    /// `#"…"#`, `##"…"##`, `#"""…"""#`.
    fn raw(&mut self) -> Result<Cow<'a, str>, KdlError> {
        let start = self.i;
        let mut hashes = 0usize;
        while self.peek() == Some(b'#') {
            hashes += 1;
            self.i += 1;
        }
        if self.peek() != Some(b'"') {
            return err(start, "a raw string starts with #\"");
        }
        // Three quotes open a multi-line raw string only with a newline
        // right after them (`##""""##` is the two quotes `""`).
        let multi = self.starts("\"\"\"") && self.newline_len(self.i + 3) > 0;
        let quotes = if multi { 3 } else { 1 };
        self.i += quotes;
        let body_start = self.i;
        let mut close = "\"".repeat(quotes);
        close.push_str(&"#".repeat(hashes));
        let Some(rel) = self.rest().find(&close) else {
            return err(start, "unclosed raw string");
        };
        let body = self.src.get(body_start..body_start + rel).unwrap_or("");
        self.i = body_start + rel + close.len();
        if multi {
            return dedent(body).map(Cow::Owned).ok_or(KdlError {
                offset: start,
                message: "a multi-line string's lines must start with the closing line's indentation".into(),
            });
        }
        if body.chars().any(is_newline_char) {
            return err(start, "a newline in a single-line raw string");
        }
        Ok(Cow::Borrowed(body))
    }
}

/// Whether a newline inside a single-line string is part of a whitespace
/// escape (`\` then spaces and newlines).
fn has_escape_before_newline(s: &[u8], body_start: usize, nl: usize) -> bool {
    let mut j = nl;
    while j > body_start {
        j -= 1;
        match s.get(j) {
            Some(b' ' | b'\t' | b'\n' | b'\r') => {}
            Some(b'\\') => {
                // The backslash must itself be unescaped.
                let mut k = j;
                let mut n = 0;
                while k > body_start && s.get(k - 1) == Some(&b'\\') {
                    k -= 1;
                    n += 1;
                }
                return n % 2 == 0;
            }
            _ => return false,
        }
    }
    false
}

/// An identifier string: not a keyword, not number-like.
fn ident(word: &str, offset: usize) -> Result<Cow<'_, str>, KdlError> {
    if matches!(word, "true" | "false" | "null" | "inf" | "-inf" | "nan") {
        return err(offset, format!("{word:?} needs a # (#{word}) or quotes"));
    }
    Ok(Cow::Borrowed(word))
}

/// A word that must be a number: a digit first, or a sign or `.` then a
/// digit (`.5` is neither a number nor an identifier in KDL 2).
fn looks_numeric(w: &str) -> bool {
    let b = w.as_bytes();
    match b.first() {
        Some(c) if c.is_ascii_digit() => true,
        Some(b'+' | b'-') => match b.get(1) {
            Some(c) if c.is_ascii_digit() => true,
            Some(b'.') => b.get(2).is_some_and(u8::is_ascii_digit),
            _ => false,
        },
        Some(b'.') => b.get(1).is_some_and(u8::is_ascii_digit),
        _ => false,
    }
}

/// A KDL number.
fn number(w: &str) -> Option<Value<'static>> {
    // The common case first: a plain decimal integer.
    if w.len() < 19
        && w.bytes()
            .enumerate()
            .all(|(k, c)| c.is_ascii_digit() || (k == 0 && c == b'-' && w.len() > 1))
    {
        return w.parse::<i64>().ok().map(Value::Int);
    }
    let (neg, body) = match w.as_bytes().first()? {
        b'-' => (true, w.get(1..)?),
        b'+' => (false, w.get(1..)?),
        _ => (false, w),
    };
    let radix = if body.starts_with("0x") {
        Some(16)
    } else if body.starts_with("0o") {
        Some(8)
    } else if body.starts_with("0b") {
        Some(2)
    } else {
        None
    };
    if let Some(r) = radix {
        let digits = body.get(2..)?;
        // A digit first, then digits or underscores.
        if !digits.chars().next()?.is_digit(r) || !digits.chars().all(|c| c == '_' || c.is_digit(r)) {
            return None;
        }
        let clean: String = digits.chars().filter(|&c| c != '_').collect();
        let signed = if neg { format!("-{clean}") } else { clean };
        if let Ok(v) = i64::from_str_radix(&signed, r) {
            return Some(Value::Int(v));
        }
        // Beyond i64: a float.
        let v = digits
            .chars()
            .filter_map(|c| c.to_digit(r))
            .fold(0.0, |a, d| a * f64::from(r) + f64::from(d));
        return Some(Value::Float(if neg { -v } else { v }));
    }
    // decimal: integer ('.' integer)? exponent?; integer: digit (digit | _)*
    let b = body.as_bytes();
    let mut i = 0;
    let int_part = |i: &mut usize| -> bool {
        if !b.get(*i).is_some_and(u8::is_ascii_digit) {
            return false;
        }
        while b.get(*i).is_some_and(|c| c.is_ascii_digit() || *c == b'_') {
            *i += 1;
        }
        true
    };
    if !int_part(&mut i) {
        return None;
    }
    let mut float = false;
    if b.get(i) == Some(&b'.') {
        i += 1;
        if !int_part(&mut i) {
            return None;
        }
        float = true;
    }
    if matches!(b.get(i), Some(b'e' | b'E')) {
        i += 1;
        if matches!(b.get(i), Some(b'+' | b'-')) {
            i += 1;
        }
        if !int_part(&mut i) {
            return None;
        }
        float = true;
    }
    if i != b.len() {
        return None;
    }
    let clean: String = w.chars().filter(|&c| c != '_' && c != '+').collect();
    if float {
        clean.parse::<f64>().ok().map(Value::Float)
    } else {
        // Beyond i64: a float.
        match clean.parse::<i64>() {
            Ok(v) => Some(Value::Int(v)),
            Err(_) => clean.parse::<f64>().ok().map(Value::Float),
        }
    }
}

/// A multi-line string's body (from after the opening quotes to before the
/// closing ones): the first line must be empty, the last holds only the
/// indentation, which every other line starts with (whitespace-only lines
/// become empty). Lines are joined with `\n`.
fn dedent(body: &str) -> Option<String> {
    let lines = split_lines(body);
    // lines[0] is what follows the opening quotes on their line: nothing.
    let (first, rest) = lines.split_first()?;
    if !first.chars().all(is_unicode_space) || rest.is_empty() {
        return None;
    }
    // Only spaces between the opening quotes and the newline are allowed,
    // and only when nothing else follows: KDL requires a newline at once.
    if !first.is_empty() {
        return None;
    }
    let (last, content) = rest.split_last()?;
    if !last.chars().all(is_unicode_space) {
        return None;
    }
    let mut out = String::with_capacity(body.len());
    for (k, line) in content.iter().enumerate() {
        if k > 0 {
            out.push('\n');
        }
        if line.chars().all(is_unicode_space) {
            continue;
        }
        out.push_str(line.strip_prefix(last)?);
    }
    Some(out)
}

/// Split at every KDL newline.
fn split_lines(s: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut start = 0;
    let mut it = s.char_indices().peekable();
    while let Some((i, c)) = it.next() {
        if is_newline_char(c) {
            out.push(s.get(start..i).unwrap_or(""));
            let mut end = i + c.len_utf8();
            if c == '\r' {
                if let Some(&(_, '\n')) = it.peek() {
                    it.next();
                    end += 1;
                }
            }
            start = end;
        }
    }
    out.push(s.get(start..).unwrap_or(""));
    out
}

/// Resolve escapes. `multi`: newlines in the text are literal.
fn unescape(s: &str, multi: bool) -> Option<String> {
    let mut out = String::with_capacity(s.len());
    let mut it = s.chars().peekable();
    while let Some(c) = it.next() {
        if c != '\\' {
            if !multi && is_newline_char(c) {
                return None;
            }
            out.push(c);
            continue;
        }
        match it.next()? {
            '"' => out.push('"'),
            '\\' => out.push('\\'),
            'b' => out.push('\u{8}'),
            'f' => out.push('\u{C}'),
            'n' => out.push('\n'),
            'r' => out.push('\r'),
            't' => out.push('\t'),
            's' => out.push(' '),
            'u' => {
                if it.next()? != '{' {
                    return None;
                }
                let mut hex = String::new();
                loop {
                    let h = it.next()?;
                    if h == '}' {
                        break;
                    }
                    if !h.is_ascii_hexdigit() || hex.len() >= 6 {
                        return None;
                    }
                    hex.push(h);
                }
                let v = u32::from_str_radix(&hex, 16).ok()?;
                let ch = char::from_u32(v)?;
                out.push(ch);
            }
            w if is_unicode_space(w) || is_newline_char(w) => {
                // A whitespace escape: drop all following whitespace.
                while it.peek().is_some_and(|&n| is_unicode_space(n) || is_newline_char(n)) {
                    it.next();
                }
            }
            _ => return None,
        }
    }
    Some(out)
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
mod tests {
    use super::*;

    /// What a cut in the wrong place leaves before it is refused, so the
    /// pieces fall back to one parse ([`parse_large`]).
    #[test]
    fn an_unfinished_piece_is_an_error() {
        for piece in [
            "a {\n",
            "a \"x\n",
            "a \"\"\"\nx\n",
            "/* x\n",
            "a #\"x\n",
            "a /-\n",
            "/-\n",
        ] {
            assert!(parse(piece).is_err(), "{piece:?} parsed");
        }
    }

    #[test]
    fn pieces_give_the_same_nodes() {
        let mut src = String::new();
        for i in 0..20_000 {
            src.push_str(&format!(
                "polyline {i} {} pen=red {{\n  comment \"line\\nnext\"\n}}\n",
                i * 2
            ));
            if i % 1000 == 0 {
                src.push_str("text 0 0 \"\"\"\nmulti\nline\n\"\"\"\n/* a\nb */\nbox 1 \\\n  2\n");
            }
        }
        assert!(src.len() >= PIECES_MIN_BYTES);
        let one = parse(&src).unwrap();
        let cuts = cut_points(&src, 32);
        assert!(cuts.len() > 8, "{}", cuts.len());
        assert_eq!(parse_in_pieces(&src, 32).unwrap(), one);
        assert_eq!(parse_large(&src).unwrap(), one);
        // A text that cannot be cut (one long block) still parses.
        let block = format!("figure {{\n{}}}\n", "  x 1\n".repeat(300_000));
        assert_eq!(parse_large(&block).unwrap(), parse(&block).unwrap());
    }

    fn one(s: &str) -> Node<'_> {
        let mut v = parse(s).unwrap();
        assert_eq!(v.len(), 1, "{v:?}");
        v.remove(0)
    }

    /// The integer run stops before what only the general path reads:
    /// properties, comments, continuations, other numbers.
    #[test]
    fn integer_runs() {
        let n = one("p 1 -2 30 /* c */ 4 \\\n 5 x=6 7_0 0x1F 1.5 8;");
        let v: Vec<_> = n.entries.iter().map(|e| (e.name.as_deref(), e.value.clone())).collect();
        assert_eq!(
            v,
            [
                (None, Value::Int(1)),
                (None, Value::Int(-2)),
                (None, Value::Int(30)),
                (None, Value::Int(4)),
                (None, Value::Int(5)),
                (Some("x"), Value::Int(6)),
                (None, Value::Int(70)),
                (None, Value::Int(31)),
                (None, Value::Float(1.5)),
                (None, Value::Int(8)),
            ]
        );
        assert!(parse("p 1 =2\n").is_err());
        assert!(parse("p 1- 2\n").is_err());
        // Integers beyond i64 are floats; i64's ends stay integers.
        let n = one("p 9223372036854775807 -9223372036854775808 9223372036854775808 0x10000000000000000 1234567890123456789012\n");
        assert_eq!(n.entries[0].value, Value::Int(i64::MAX));
        assert_eq!(n.entries[1].value, Value::Int(i64::MIN));
        assert_eq!(n.entries[2].value, Value::Float(2f64.powi(63)));
        assert_eq!(n.entries[3].value, Value::Float(2f64.powi(64)));
        assert_eq!(
            n.entries[4].value,
            Value::Float("1234567890123456789012".parse().unwrap())
        );
    }

    #[test]
    fn basic_forms() {
        let n = one("polyline 0 -1 2.5 pen=blue (pt)12 closed=#true { arrow end }\n");
        assert_eq!(n.name, "polyline");
        assert_eq!(n.entries.len(), 6);
        assert_eq!(n.entries[1].value, Value::Int(-1));
        assert_eq!(n.entries[2].value, Value::Float(2.5));
        assert_eq!(n.entries[3].name.as_deref(), Some("pen"));
        assert_eq!(n.entries[4].ty.as_deref(), Some("pt"));
        assert_eq!(n.entries[5].value, Value::Bool(true));
        assert_eq!(n.children.as_ref().unwrap()[0].name, "arrow");
    }

    #[test]
    fn strings() {
        assert_eq!(one(r#"t "a\"b\n""#).entries[0].value, Value::Str("a\"b\n".into()));
        assert_eq!(one(r##"t #"$\to$"#"##).entries[0].value, Value::Str("$\\to$".into()));
        let m = one("t \"\"\"\n    one\n      two\n\n    \"\"\"\n");
        assert_eq!(m.entries[0].value, Value::Str("one\n  two\n".into()));
        assert!(
            parse("t \"\"\"\n  one\n    \"\"\"\n").is_err(),
            "a line without the indentation"
        );
    }

    #[test]
    fn comments_and_slashdash() {
        let v = parse("// c\na 1 /* x */ 2 /-3 { /- b; c }\n/- d\ne").unwrap();
        assert_eq!(v.len(), 2);
        assert_eq!(v[0].entries.len(), 2);
        assert_eq!(v[0].children.as_ref().unwrap().len(), 1);
    }

    #[test]
    fn hostile_input_fails_cleanly() {
        assert!(parse(&"a {".repeat(10_000)).is_err());
        assert!(parse("a \"unclosed").is_err());
        assert!(parse("a #\"x").is_err());
        assert!(parse("a .5").is_err());
        assert!(parse("a true").is_err());
        assert!(parse("a \u{0}").is_err());
        assert!(parse("}").is_err());
    }
}
