//! Reading Fig 4 (`docs/fig4.md`) into the model: the header, then the
//! KDL tree ([`super::kdl`]) node by node. What this version does not know
//! is kept and written back (section 12): unknown properties and child
//! nodes with their object, unknown top-level nodes in place. An object
//! with a value this version cannot read is kept the same way, with a
//! warning, and not drawn.

use super::kdl::{self, Entry, Node, Value};
use super::names;
use super::text::string_value;
use crate::FormatError;
use rustfig_geom::Point;
use rustfig_model::annotation::{
    default_label, Annotation, AxesKind, AxesTicks, BraceKind, LinkEnd, LinkKind, MarkKind, MIN_TICK_SPACING,
};
use rustfig_model::{
    parse_color_in, text_flags, Arc, Arrow, Bezier, BezierNode, BoundingBox, BoxFrame, Color, ColorId, Compound,
    Document, Ellipse, EllipseKind, ExportOnSave, Extras, FigureColor, LineWidth, Object, ObjectId, ObjectKind, Path,
    Picture, PolyKind, Polyline, RawNode, Rgb, Spline, Style, Subpath, Text, TextFont, Units, FIRST_FIGURE_COLOR_ID,
    MAX_DEPTH,
};

/// The minor version this reader knows.
pub const KNOWN_MINOR: u32 = 0;
/// Most objects (members of groups counted), as the Fig 3.2 reader.
pub const MAX_OBJECTS: usize = 2_000_000;
/// Most points of one object.
pub const MAX_POINTS: usize = 1_000_000;

/// Read a Fig 4 file: the figure and the warnings (newer minor version,
/// objects kept unread).
pub fn read_fig4(src: &[u8]) -> Result<(Document, Vec<String>), FormatError> {
    if src.len() > crate::MAX_FILE_BYTES {
        return Err(FormatError::new("file is too large"));
    }
    let text = std::str::from_utf8(src).map_err(|e| {
        let line = 1 + src
            .get(..e.valid_up_to())
            .map_or(0, |b| b.iter().filter(|&&c| c == b'\n').count());
        FormatError::at(line, "a Fig 4 file is UTF-8 text")
    })?;
    let text = text.strip_prefix('\u{FEFF}').unwrap_or(text);
    let (header, body) = text.split_once('\n').unwrap_or((text, ""));
    let minor = header_minor(header.trim_end_matches('\r'))?;
    let mut warnings = Vec::new();
    if minor > KNOWN_MINOR {
        warnings.push(format!(
            "This figure uses Fig 4.{minor}; this RustFig reads Fig 4.{KNOWN_MINOR}. What it does not know is kept unchanged."
        ));
    }
    let nodes = kdl::parse_large(body).map_err(|e| FormatError::at(kdl::line_of(body, e.offset) + 1, e.message))?;
    let mut r = Reader {
        body,
        doc: Document::default(),
        warnings,
        count: 0,
        names: std::collections::HashMap::new(),
        file_ids: Vec::new(),
        links: Vec::new(),
        last: (None, false),
    };
    r.doc.settings.units = Units::Metric;
    // Fig 4 has no paper size: the page is A4 (owner 2026-12-31).
    r.doc.settings.paper = rustfig_model::PaperSize::A4;
    let mut rest: &[Node] = &nodes;
    if let Some((first, tail)) = nodes.split_first() {
        if first.name == "figure" {
            r.figure(first)?;
            rest = tail;
        }
    }
    r.objects(rest)?;
    r.doc.assign_ids();
    r.resolve_links();
    Ok((r.doc, r.warnings))
}

/// The minor version from `#FIG 4.N …`.
fn header_minor(h: &str) -> Result<u32, FormatError> {
    let Some(v) = h.strip_prefix("#FIG ") else {
        return Err(FormatError::at(1, "not a Fig file (the first line starts with #FIG)"));
    };
    let ver: String = v
        .trim_start()
        .chars()
        .take_while(|c| c.is_ascii_digit() || *c == '.')
        .collect();
    let (major, minor) = ver.split_once('.').unwrap_or((&ver, "0"));
    match major.parse::<u32>() {
        Ok(4) => Ok(minor.parse::<u32>().unwrap_or(0)),
        Ok(m) if m > 4 => Err(FormatError::at(
            1,
            format!("Fig {ver} is newer than this RustFig reads (Fig 4); a newer RustFig opens it"),
        )),
        _ => Err(FormatError::at(1, format!("Fig {ver} is not Fig 4"))),
    }
}

/// Figures with at least this many top-level nodes are read on several threads.
#[cfg(not(target_arch = "wasm32"))]
const PARALLEL_MIN_OBJECTS: usize = 20_000;

struct Reader<'s> {
    body: &'s str,
    doc: Document,
    warnings: Vec<String>,
    count: usize,
    /// The figure colors by name (the first of a name), so that an object's
    /// color is not looked for in the list (a figure has many objects).
    names: std::collections::HashMap<String, Color>,
    /// The top-level objects' `id=` (V16 links): index in `doc.objects`,
    /// file id.
    file_ids: Vec<(usize, u64)>,
    /// The top-level links, whose ends still hold file ids.
    links: Vec<usize>,
    /// The last object's `id=` and whether it is a link (set by `object`).
    last: (Option<u64>, bool),
}

/// A problem with one object: it is kept unread.
type Bad = String;

/// A node's properties, the last of a name winning (KDL); records which
/// ones were used, so the rest are kept as unknown.
struct Props<'n, 'a> {
    node: &'n Node<'a>,
    /// The named entries (few), each with whether it was used: lookups
    /// never scan an object's coordinates.
    props: Vec<(&'n Entry<'a>, bool)>,
}

impl<'n, 'a> Props<'n, 'a> {
    fn new(node: &'n Node<'a>) -> Self {
        Props {
            node,
            props: node
                .entries
                .iter()
                .filter(|e| e.name.is_some())
                .map(|e| (e, false))
                .collect(),
        }
    }

    fn get(&mut self, key: &str) -> Option<&'n Entry<'a>> {
        let mut found = None;
        for (e, used) in &mut self.props {
            if e.name.as_deref() == Some(key) {
                *used = true;
                found = Some(*e);
            }
        }
        found
    }

    fn args(&self) -> impl Iterator<Item = &'n Entry<'a>> {
        self.node.entries.iter().filter(|e| e.name.is_none())
    }

    fn str(&mut self, key: &str) -> Result<Option<&'n str>, Bad> {
        match self.get(key) {
            None => Ok(None),
            Some(Entry {
                value: Value::Str(s), ..
            }) => Ok(Some(s)),
            Some(_) => Err(format!("{key}= takes a name or a text")),
        }
    }

    fn bool(&mut self, key: &str) -> Result<bool, Bad> {
        match self.get(key) {
            None => Ok(false),
            Some(Entry {
                value: Value::Bool(b), ..
            }) => Ok(*b),
            Some(_) => Err(format!("{key}= takes #true or #false")),
        }
    }

    fn num(&mut self, key: &str) -> Result<Option<f64>, Bad> {
        match self.get(key) {
            None => Ok(None),
            Some(e) => number(e).map(Some).map_err(|m| format!("{key}=: {m}")),
        }
    }

    fn length(&mut self, key: &str) -> Result<Option<f64>, Bad> {
        match self.get(key) {
            None => Ok(None),
            Some(e) => length(e).map(Some).map_err(|m| format!("{key}=: {m}")),
        }
    }

    fn length_exact(&mut self, key: &str) -> Result<Option<f64>, Bad> {
        match self.get(key) {
            None => Ok(None),
            Some(e) => length_exact(e).map(Some).map_err(|m| format!("{key}=: {m}")),
        }
    }

    /// The properties nobody used, as a nameless raw node.
    fn unknown(&self) -> Option<RawNode> {
        let props: Vec<(String, String)> = self
            .props
            .iter()
            .filter(|(_, used)| !used)
            .map(|(e, _)| (e.name.as_deref().unwrap_or("").to_string(), value_text(e)))
            .collect();
        (!props.is_empty()).then(|| RawNode {
            props,
            ..RawNode::default()
        })
    }
}

/// A plain number.
fn number(e: &Entry) -> Result<f64, Bad> {
    let v = match e.value {
        Value::Int(i) => i as f64,
        Value::Float(f) => f,
        _ => return Err("a number is expected".into()),
    };
    if !v.is_finite() {
        return Err("the number is not finite".into());
    }
    Ok(v)
}

/// A length in Fig units: plain, or typed `(mm)`, `(cm)`, `(in)`, `(pt)`;
/// rounded to whole Fig units (coordinates).
fn length(e: &Entry) -> Result<f64, Bad> {
    length_exact(e).map(f64::round)
}

/// A length in Fig units, not rounded (arrowhead sizes keep decimals).
fn length_exact(e: &Entry) -> Result<f64, Bad> {
    let v = number(e)?;
    let scale = match e.ty.as_deref() {
        None => 1.0,
        Some("in") => 1200.0,
        Some("cm") => 1200.0 / 2.54,
        Some("mm") => 1200.0 / 25.4,
        Some("pt") => 1200.0 / 72.0,
        Some(t) => return Err(format!("unknown unit ({t})")),
    };
    let v = v * scale;
    if v.abs() > 1e12 {
        return Err("the length is too large".into());
    }
    Ok(v)
}

/// A value as KDL text, for content kept unread.
fn value_text(e: &Entry) -> String {
    let ty =
        e.ty.as_deref()
            .map(|t| format!("({})", super::text::bare_or_quoted(t)))
            .unwrap_or_default();
    let v = match &e.value {
        // On one line: kept content is written back where its node is.
        Value::Str(s) => {
            let one = string_value(s, 0);
            if one.contains('\n') {
                format!("{:?}", s.as_ref()).replace("\\'", "'")
            } else {
                one
            }
        }
        Value::Int(i) => i.to_string(),
        Value::Float(f) if f.is_nan() => "#nan".into(),
        Value::Float(f) if f.is_infinite() => if *f > 0.0 { "#inf" } else { "#-inf" }.into(),
        Value::Float(f) => {
            let s = format!("{f:?}");
            if s.contains(['.', 'e', 'E']) {
                s
            } else {
                format!("{s}.0")
            }
        }
        Value::Bool(b) => if *b { "#true" } else { "#false" }.into(),
        Value::Null => "#null".into(),
    };
    format!("{ty}{v}")
}

/// A node kept as it is.
fn raw(n: &Node) -> RawNode {
    RawNode {
        name: super::text::bare_or_quoted(&n.name),
        args: n.entries.iter().filter(|e| e.name.is_none()).map(value_text).collect(),
        props: n
            .entries
            .iter()
            .filter_map(|e| Some((super::text::bare_or_quoted(e.name.as_deref()?), value_text(e))))
            .collect(),
        children: n.children.iter().flatten().map(raw).collect(),
    }
}

/// Positional numbers as points (Fig units, typed lengths allowed).
fn points(p: &Props) -> Result<Vec<Point>, Bad> {
    let v: Vec<f64> = p.args().map(length).collect::<Result<_, _>>()?;
    if v.len() % 2 != 0 {
        return Err("coordinates come in x y pairs".into());
    }
    if v.len() / 2 > MAX_POINTS {
        return Err(format!("more than {MAX_POINTS} points"));
    }
    Ok(v.as_chunks::<2>().0.iter().map(|[x, y]| Point::new(*x, *y)).collect())
}

/// Exactly `n` positional numbers.
fn fixed<const N: usize>(p: &Props) -> Result<[f64; N], Bad> {
    let v: Vec<f64> = p.args().map(length).collect::<Result<_, _>>()?;
    v.try_into()
        .map_err(|v: Vec<f64>| format!("{N} numbers are expected, not {}", v.len()))
}

impl Reader<'_> {
    fn line(&self, n: &Node) -> usize {
        kdl::line_of(self.body, n.offset) + 1
    }

    fn color(&self, s: &str) -> Result<Color, Bad> {
        if let Some(&c) = self.names.get(s.trim()) {
            return Ok(c);
        }
        parse_color_in(&self.doc.colors, s).ok_or_else(|| format!("unknown color {s:?}"))
    }

    fn figure(&mut self, f: &Node) -> Result<(), FormatError> {
        let mut p = Props::new(f);
        match p.str("units") {
            Ok(Some("inches")) => self.doc.settings.units = Units::Inches,
            Ok(Some("metric") | None) => {}
            Ok(Some(u)) => return Err(FormatError::at(self.line(f), format!("unknown units {u:?}"))),
            Err(m) => return Err(FormatError::at(self.line(f), m)),
        }
        for c in f.children.iter().flatten() {
            let (body, offset) = (self.body, c.offset);
            let bad = move |m: String| FormatError::at(kdl::line_of(body, offset) + 1, m);
            let mut cp = Props::new(c);
            match c.name.as_ref() {
                "export" => {
                    if let Some(s) = cp.num("scale").map_err(bad)? {
                        self.doc.settings.magnification = s;
                    }
                }
                "colors" => {
                    for (k, col) in c.children.iter().flatten().enumerate() {
                        let line = || kdl::line_of(self.body, col.offset) + 1;
                        let args: Vec<&str> = col
                            .entries
                            .iter()
                            .filter_map(|e| match (&e.name, &e.value) {
                                (None, Value::Str(s)) => Some(s.as_ref()),
                                _ => None,
                            })
                            .collect();
                        let (Some(name), Some(hex)) = (args.first(), args.get(1)) else {
                            return Err(FormatError::at(line(), "a color is: color NAME \"#rrggbb\""));
                        };
                        let rgb = rustfig_model::x_color(hex)
                            .ok_or_else(|| FormatError::at(line(), format!("{hex:?} is not a color value")))?;
                        if self.doc.colors.len() >= rustfig_model::MAX_FIGURE_COLORS {
                            return Err(FormatError::at(line(), "too many colors"));
                        }
                        let id = ColorId(FIRST_FIGURE_COLOR_ID + k as u32);
                        self.names.entry((*name).to_string()).or_insert(Color::Named(id));
                        self.doc.colors.push(FigureColor {
                            id,
                            name: (*name).to_string(),
                            rgb,
                        });
                    }
                }
                "preamble" => {
                    if let Some(Entry {
                        value: Value::Str(s), ..
                    }) = cp.args().next()
                    {
                        self.doc.latex_preamble = s.to_string();
                    }
                }
                "bounding-box" => {
                    let [x1, y1, x2, y2] = fixed::<4>(&cp).map_err(bad)?;
                    self.doc.bounding_box = BoundingBox::new((x1 as i32, y1 as i32), (x2 as i32, y2 as i32));
                }
                "export-on-save" => {
                    let Some(Entry {
                        value: Value::Str(path),
                        ..
                    }) = cp.args().next()
                    else {
                        return Err(bad("export-on-save names a file".into()));
                    };
                    self.doc.export_on_save = Some(ExportOnSave {
                        path: path.to_string(),
                        params: json_of(c),
                    });
                }
                "guides" => {
                    for g in c.children.iter().flatten() {
                        let gp = Props::new(g);
                        let (gb, go) = (self.body, g.offset);
                        let gbad = move |m: String| FormatError::at(kdl::line_of(gb, go) + 1, m);
                        let guide = match g.name.as_ref() {
                            "line" => {
                                let [x1, y1, x2, y2] = fixed::<4>(&gp).map_err(gbad)?;
                                rustfig_model::Guide::Line { x1, y1, x2, y2 }
                            }
                            "circle" => {
                                let [cx, cy, r] = fixed::<3>(&gp).map_err(gbad)?;
                                rustfig_model::Guide::Circle { cx, cy, r }
                            }
                            "horizontal" => {
                                let [y] = fixed::<1>(&gp).map_err(gbad)?;
                                rustfig_model::Guide::Horizontal { y }
                            }
                            "vertical" => {
                                let [x] = fixed::<1>(&gp).map_err(gbad)?;
                                rustfig_model::Guide::Vertical { x }
                            }
                            // A guide kind of a later version: left out
                            // (guides are help lines, not the drawing).
                            _ => continue,
                        };
                        if guide.is_valid() && self.doc.guides.len() < rustfig_model::MAX_GUIDES {
                            self.doc.guides.push(guide);
                        }
                    }
                }
                "comment" => {
                    if let Some(Entry {
                        value: Value::Str(s), ..
                    }) = cp.args().next()
                    {
                        self.doc.comments.push(s.to_string());
                    }
                }
                // size, palette, document-size, styles …: later
                // tasks; kept as unknown so nothing is lost.
                _ => self.doc.unknown_nodes.push((usize::MAX, raw(c))),
            }
        }
        // Figure children kept unknown come back inside the figure node
        // only when the writer learns them; until then they go first.
        for u in &mut self.doc.unknown_nodes {
            u.0 = 0;
        }
        Ok(())
    }

    /// An object, or `None` when the node is kept unread (with a warning
    /// where it should have been readable).
    /// The top-level objects, in runs on several threads for a large figure
    /// (native builds): each run has a reader of its own with the figure's
    /// colors; the runs join in order (the positions of kept unknown nodes
    /// moved, warnings in the file's order, the object cap over all).
    fn objects(&mut self, nodes: &[Node]) -> Result<(), FormatError> {
        #[cfg(not(target_arch = "wasm32"))]
        {
            let threads = std::thread::available_parallelism()
                .map_or(1, std::num::NonZero::get)
                .min(16);
            if threads >= 2 && nodes.len() >= PARALLEL_MIN_OBJECTS {
                let run = nodes.len().div_ceil(threads * 2);
                let (body, colors, names) = (self.body, &self.doc.colors, &self.names);
                let parts: Vec<Result<Reader, FormatError>> = std::thread::scope(|sc| {
                    let handles: Vec<_> = nodes
                        .chunks(run)
                        .map(|part| {
                            sc.spawn(move || {
                                let mut r = Reader {
                                    body,
                                    doc: Document {
                                        colors: colors.clone(),
                                        ..Document::default()
                                    },
                                    warnings: Vec::new(),
                                    count: 0,
                                    names: names.clone(),
                                    file_ids: Vec::new(),
                                    links: Vec::new(),
                                    last: (None, false),
                                };
                                r.objects_here(part)?;
                                Ok(r)
                            })
                        })
                        .collect();
                    handles
                        .into_iter()
                        .map(|h| h.join().unwrap_or_else(|_| Err(FormatError::new("reading failed"))))
                        .collect()
                });
                for part in parts {
                    let part = part?;
                    self.count += part.count;
                    if self.count > MAX_OBJECTS {
                        return Err(FormatError::new(format!("more than {MAX_OBJECTS} objects")));
                    }
                    let base = self.doc.objects.len();
                    self.file_ids
                        .extend(part.file_ids.iter().map(|(i, id)| (i + base, *id)));
                    self.links.extend(part.links.iter().map(|i| i + base));
                    self.doc
                        .unknown_nodes
                        .extend(part.doc.unknown_nodes.into_iter().map(|(at, raw)| (at + base, raw)));
                    self.doc.objects.extend(part.doc.objects);
                    self.warnings.extend(part.warnings);
                }
                return Ok(());
            }
        }
        self.objects_here(nodes)
    }

    fn objects_here(&mut self, nodes: &[Node]) -> Result<(), FormatError> {
        for n in nodes {
            self.last = (None, false);
            if let Some(o) = self.object_or_keep(n, true)? {
                let at = self.doc.objects.len();
                if let Some(id) = self.last.0 {
                    self.file_ids.push((at, id));
                }
                if self.last.1 {
                    self.links.push(at);
                }
                self.doc.objects.push(std::sync::Arc::new(o));
            }
        }
        Ok(())
    }

    fn object_or_keep(&mut self, n: &Node, top: bool) -> Result<Option<Object>, FormatError> {
        self.count += 1;
        if self.count > MAX_OBJECTS {
            return Err(FormatError::at(
                self.line(n),
                format!("more than {MAX_OBJECTS} objects"),
            ));
        }
        match self.object(n) {
            Ok(Some(o)) => Ok(Some(o)),
            Ok(None) => {
                self.keep(n, top);
                Ok(None)
            }
            Err(m) => {
                let line = self.line(n);
                self.warnings.push(format!("line {line}: {} kept unread: {m}", n.name));
                self.keep(n, top);
                Ok(None)
            }
        }
    }

    fn keep(&mut self, n: &Node, top: bool) {
        if top {
            let at = self.doc.objects.len();
            self.doc.unknown_nodes.push((at, raw(n)));
        }
    }

    /// `Ok(None)`: a node this version does not draw.
    fn object(&mut self, n: &Node) -> Result<Option<Object>, Bad> {
        let mut p = Props::new(n);
        // A link's target (V16); a member's is read and not used.
        let file_id = match p.num("id")? {
            Some(v) if v.fract() == 0.0 && (1.0..=1e15).contains(&v) => Some(v as u64),
            Some(_) => return Err("an id is a whole number from 1".into()),
            None => None,
        };
        let mut is_link = false;
        // An annotation (V16): its definition, and the drawing built from it.
        let mut annotation = None;
        let kind = match n.name.as_ref() {
            "mark" | "brace" | "axes" => {
                let a = self.annotation(n, &mut p)?;
                let style = self.style(&mut p)?;
                let mut label = default_label(&style);
                if let Annotation::Axes { label_size, .. } = &a {
                    label.size = *label_size;
                }
                let drawn = a.build(style, &label).ok_or("the annotation draws nothing")?;
                annotation = Some(a);
                drawn.kind
            }
            "link" => {
                let pts = points(&p)?;
                if pts.len() < 2 {
                    return Err("a link needs two points".into());
                }
                let kind = match p.str("kind")? {
                    None => LinkKind::Straight,
                    Some(k) => LinkKind::from_name(k).ok_or_else(|| format!("unknown link kind {k:?}"))?,
                };
                let mut end = |key: &str, at_key: &str, free: Point| -> Result<LinkEnd, Bad> {
                    let at = match p.str(at_key)? {
                        None => None,
                        Some(s) => {
                            let v: Vec<f64> = s
                                .split(',')
                                .map(|t| t.trim().parse::<f64>())
                                .collect::<Result<_, _>>()
                                .map_err(|_| format!("{at_key} is \"fx,fy\""))?;
                            match v.as_slice() {
                                [x, y] if (0.0..=1.0).contains(x) && (0.0..=1.0).contains(y) => {
                                    Some(Point::new(*x, *y))
                                }
                                _ => return Err(format!("{at_key} is \"fx,fy\", each 0 to 1")),
                            }
                        }
                    };
                    match p.num(key)? {
                        None => Ok(LinkEnd::Free(free)),
                        Some(v) if v.fract() == 0.0 && (1.0..=1e15).contains(&v) => Ok(LinkEnd::Object {
                            id: rustfig_model::ObjectId(v as u64),
                            at,
                        }),
                        Some(_) => Err(format!("{key} is an object's id")),
                    }
                };
                let first = pts.first().copied().unwrap_or_default();
                let last = pts.last().copied().unwrap_or_default();
                let from = end("from", "from-at", first)?;
                let to = end("to", "to-at", last)?;
                let mut style = self.style(&mut p)?;
                style.area_fill = -1;
                let mut l = Polyline::new(PolyKind::Polyline, style, pts);
                l.radius = -1;
                self.arrows(n, &mut l.forward_arrow, &mut l.backward_arrow)?;
                is_link = true;
                annotation = Some(Annotation::Link { from, to, kind });
                ObjectKind::Polyline(l)
            }
            "polyline" => {
                let pts = points(&p)?;
                if pts.is_empty() {
                    return Err("a polyline needs points".into());
                }
                let closed = p.bool("closed")?;
                let mut l = Polyline::new(
                    if closed { PolyKind::Polygon } else { PolyKind::Polyline },
                    self.style(&mut p)?,
                    pts,
                );
                l.radius = -1;
                self.arrows(n, &mut l.forward_arrow, &mut l.backward_arrow)?;
                ObjectKind::Polyline(l)
            }
            "bezier" => {
                let mut nodes = Vec::new();
                for c in n.children.iter().flatten().filter(|c| c.name == "p") {
                    if nodes.len() >= MAX_POINTS {
                        return Err(format!("more than {MAX_POINTS} points"));
                    }
                    let pts = points(&Props::new(c))?;
                    nodes.push(match pts.as_slice() {
                        [at] => BezierNode::corner(*at),
                        [at, i, o] => BezierNode {
                            at: *at,
                            handle_in: *i,
                            handle_out: *o,
                        },
                        _ => return Err("a bezier point is x y, or x y in-x in-y out-x out-y".into()),
                    });
                }
                let closed = p.bool("closed")?;
                if nodes.len() < if closed { 3 } else { 2 } {
                    return Err("a bezier needs two points (closed: three)".into());
                }
                let mut b = Bezier {
                    style: self.style(&mut p)?,
                    nodes,
                    closed,
                    forward_arrow: None,
                    backward_arrow: None,
                };
                if !closed {
                    self.arrows(n, &mut b.forward_arrow, &mut b.backward_arrow)?;
                }
                ObjectKind::Bezier(b)
            }
            "path" => {
                let even_odd = match p.str("fill-rule")? {
                    None | Some("even-odd") => true,
                    Some("nonzero") => false,
                    Some(o) => return Err(format!("fill-rule={o:?}: even-odd or nonzero")),
                };
                let mut subpaths = Vec::new();
                let mut total = 0usize;
                for c in n.children.iter().flatten().filter(|c| c.name == "sub") {
                    let mut sp = Props::new(c);
                    let pts = points(&sp)?;
                    total += pts.len();
                    if total > MAX_POINTS {
                        return Err(format!("more than {MAX_POINTS} points"));
                    }
                    let closed = match sp.get("closed") {
                        None => true,
                        Some(Entry {
                            value: Value::Bool(b), ..
                        }) => *b,
                        Some(_) => return Err("closed= takes #true or #false".into()),
                    };
                    if !pts.is_empty() {
                        subpaths.push(Subpath { points: pts, closed });
                    }
                }
                if subpaths.is_empty() {
                    return Err("a path needs a sub with points".into());
                }
                ObjectKind::Path(Path {
                    style: self.style(&mut p)?,
                    subpaths,
                    even_odd,
                })
            }
            "box" | "picture" => {
                let [x1, y1, x2, y2] = fixed::<4>(&p)?;
                let pts = vec![
                    Point::new(x1, y1),
                    Point::new(x2, y1),
                    Point::new(x2, y2),
                    Point::new(x1, y2),
                ];
                let (kind, radius, picture) = if n.name == "picture" {
                    let file = p.str("file")?.unwrap_or("").to_string();
                    let flipped = p.bool("flipped")?;
                    (
                        PolyKind::Picture,
                        -1,
                        Some(Picture {
                            flipped,
                            file,
                            image: None,
                        }),
                    )
                } else {
                    match p.length("radius")? {
                        Some(r) => (PolyKind::ArcBox, (r.max(0.0) / 15.0).round().min(1e6) as i32, None),
                        None => (PolyKind::Box, -1, None),
                    }
                };
                // V16: a box turned about its center (pictures do not turn).
                let angle = p.num("angle")?.unwrap_or(0.0);
                let pts = match (n.name == "box", BoxFrame::of(&pts)) {
                    (true, Some(mut f)) if angle.rem_euclid(360.0) != 0.0 => {
                        f.angle = angle.to_radians();
                        f.corners()
                    }
                    _ => pts,
                };
                let mut l = Polyline::new(kind, self.style(&mut p)?, pts);
                l.radius = radius;
                l.picture = picture;
                ObjectKind::Polyline(l)
            }
            "polygon" => {
                let [cx, cy, x, y] = fixed::<4>(&p)?;
                let sides = p.num("sides")?.unwrap_or(0.0);
                if !(3.0..=1000.0).contains(&sides) || sides.fract() != 0.0 {
                    return Err("sides= is a whole number from 3 to 1000".into());
                }
                let k = sides as usize;
                let (dx, dy) = (x - cx, y - cy);
                let pts = (0..k)
                    .map(|i| {
                        let a = std::f64::consts::TAU * i as f64 / sides;
                        Point::new(cx + dx * a.cos() - dy * a.sin(), cy + dx * a.sin() + dy * a.cos())
                    })
                    .collect();
                let mut l = Polyline::new(PolyKind::Polygon, self.style(&mut p)?, pts);
                l.radius = -1;
                ObjectKind::Polyline(l)
            }
            "xfig-spline" | "spline" => {
                let pts = points(&p)?;
                if pts.len() < 2 {
                    return Err("a spline needs two points".into());
                }
                let kind_name = p.str("kind")?.unwrap_or("approximated");
                let kind = match (n.name.as_ref(), kind_name) {
                    // RustFig's own splines (V16) are drawn as xfig's until then.
                    ("spline", "smooth") => rustfig_model::SplineKind::Approximated,
                    ("spline", "through") => rustfig_model::SplineKind::Interpolated,
                    (_, k) => names::spline_kind_from(k).ok_or_else(|| format!("unknown spline kind {k:?}"))?,
                };
                let closed = p.bool("closed")?;
                let mut s = Spline::new(kind, closed, self.style(&mut p)?, pts);
                if let Some(shape) = p.str("shape")? {
                    let v: Vec<f64> = shape
                        .split_whitespace()
                        .map(|t| {
                            t.parse::<f64>()
                                .ok()
                                .filter(|f| f.is_finite())
                                .map(|f| f.clamp(-1.0, 1.0))
                        })
                        .collect::<Option<_>>()
                        .ok_or("shape= holds numbers from -1 to 1")?;
                    if v.len() != s.points.len() {
                        return Err("shape= has one number per point".into());
                    }
                    s.shapes = v;
                }
                self.arrows(n, &mut s.forward_arrow, &mut s.backward_arrow)?;
                ObjectKind::Spline(s)
            }
            "arc" => {
                let [x1, y1, x2, y2, x3, y3] = fixed::<6>(&p)?;
                let (a, b, c) = (Point::new(x1, y1), Point::new(x2, y2), Point::new(x3, y3));
                let pie = p.bool("pie")?;
                let style = self.style(&mut p)?;
                let mut arc = Arc::through(style, a, b, c, pie).unwrap_or(Arc {
                    pie,
                    style,
                    ccw: false,
                    forward_arrow: None,
                    backward_arrow: None,
                    center: Point::new((x1 + x3) / 2.0, (y1 + y3) / 2.0),
                    points: [a, b, c],
                });
                self.arrows(n, &mut arc.forward_arrow, &mut arc.backward_arrow)?;
                ObjectKind::Arc(arc)
            }
            "circle" => {
                let [cx, cy, r] = fixed::<3>(&p)?;
                let style = self.style(&mut p)?;
                let c = Point::new(cx, cy);
                ObjectKind::Ellipse(Ellipse {
                    kind: EllipseKind::CircleRadius,
                    style,
                    direction: 1,
                    angle: 0.0,
                    center: c,
                    radii: Point::new(r, r),
                    start: c,
                    end: Point::new(cx + r, cy),
                })
            }
            "ellipse" => {
                let [cx, cy, rx, ry] = fixed::<4>(&p)?;
                let angle = p.num("angle")?.unwrap_or(0.0).to_radians();
                let style = self.style(&mut p)?;
                let c = Point::new(cx, cy);
                ObjectKind::Ellipse(Ellipse {
                    kind: EllipseKind::EllipseRadii,
                    style,
                    direction: 1,
                    angle,
                    center: c,
                    radii: Point::new(rx, ry),
                    start: c,
                    end: Point::new(cx + rx, cy + ry),
                })
            }
            "text" => ObjectKind::Text(self.text(&mut p)?),
            "group" => {
                let mut members = Vec::new();
                for c in n.children.iter().flatten() {
                    if c.name == "comment" {
                        continue;
                    }
                    match self.object(c) {
                        Ok(Some(mut o)) => {
                            // Only a top-level object labels another.
                            o.set_label_of(None);
                            self.count += 1;
                            if self.count > MAX_OBJECTS {
                                return Err(format!("more than {MAX_OBJECTS} objects"));
                            }
                            members.push(o);
                        }
                        // A member this version cannot draw stays with the
                        // group (written back after the members).
                        Ok(None) => {}
                        Err(m) => return Err(m),
                    }
                }
                ObjectKind::Compound(Compound { objects: members })
            }
            _ => return Ok(None),
        };
        let mut o = Object::new(kind);
        // A label (V16): the file id of the object it labels, resolved with
        // the links' ends (a link's own `to` is its end, read above).
        if n.name != "link" {
            match p.num("to")? {
                Some(v) if v.fract() == 0.0 && (1.0..=1e15).contains(&v) => {
                    o.set_label_of(Some(ObjectId(v as u64)));
                    is_link = true;
                }
                Some(_) => return Err("to is an object's id, a whole number from 1".into()),
                None => {}
            }
        }
        let annotated = annotation.is_some();
        if annotated {
            o.extras_mut().annotation = annotation;
        }
        if let Some(name) = p.str("name")? {
            o.set_name(Some(name.to_string()));
        }
        if let Some(style) = p.str("style")? {
            o.extras_mut().style = Some(style.to_string());
        }
        // Children: comments, arrows (read above), group members (read
        // above); the rest is kept.
        let mut unknown: Vec<RawNode> = p.unknown().into_iter().collect();
        for c in n.children.iter().flatten() {
            match c.name.as_ref() {
                "comment" => {
                    if let Some(Entry {
                        value: Value::Str(s), ..
                    }) = c.entries.iter().find(|e| e.name.is_none())
                    {
                        o.comments.push(s.to_string());
                    }
                }
                // An annotation's arrow and axes, read above.
                "arrow" | "axis" if annotated => {}
                // A path's pieces and a curve's points, read above.
                "sub" if matches!(o.kind, ObjectKind::Path(_)) => {}
                "p" if matches!(o.kind, ObjectKind::Bezier(_)) => {}
                "arrow"
                    if matches!(
                        o.kind,
                        ObjectKind::Polyline(_) | ObjectKind::Spline(_) | ObjectKind::Arc(_) | ObjectKind::Bezier(_)
                    ) => {}
                _ if matches!(o.kind, ObjectKind::Compound(_)) && is_object_kind(&c.name) => {}
                _ => unknown.push(raw(c)),
            }
        }
        if !unknown.is_empty() {
            o.extras_mut().unknown = unknown;
        }
        o.drop_empty_extras();
        self.last = (file_id, is_link);
        Ok(Some(o))
    }

    /// Links' ends from file ids to the objects' ids; a link whose object
    /// is missing becomes a plain line (with a warning).
    fn resolve_links(&mut self) {
        if self.links.is_empty() {
            return;
        }
        let mut by_file = std::collections::HashMap::new();
        for (at, file_id) in &self.file_ids {
            if let Some(o) = self.doc.objects.get(*at) {
                by_file.entry(*file_id).or_insert(o.id);
            }
        }
        let mut lost = 0;
        let mut lost_labels = 0;
        for at in std::mem::take(&mut self.links) {
            let Some(slot) = self.doc.objects.get_mut(at) else {
                continue;
            };
            let o = std::sync::Arc::make_mut(slot);
            let own = o.id;
            if let Some(file_id) = o.label_of() {
                match by_file.get(&file_id.0) {
                    Some(real) if *real != own => o.set_label_of(Some(*real)),
                    _ => {
                        o.set_label_of(None);
                        lost_labels += 1;
                    }
                }
            }
            let Some(x) = o.extras.as_mut() else { continue };
            let Some(Annotation::Link { from, to, .. }) = x.annotation.as_mut() else {
                continue;
            };
            let mut ok = true;
            for e in [from, to] {
                if let LinkEnd::Object { id, .. } = e {
                    match by_file.get(&id.0) {
                        Some(real) if *real != own => *id = *real,
                        _ => ok = false,
                    }
                }
            }
            let same = matches!((from_obj(x.annotation.as_ref()), to_obj(x.annotation.as_ref())), (Some(a), Some(b)) if a == b);
            if !ok || same {
                x.annotation = None;
                o.drop_empty_extras();
                lost += 1;
            }
        }
        if lost > 0 {
            self.warnings.push(format!(
                "{lost} link(s) point to an object the figure does not have: read as plain lines"
            ));
        }
        if lost_labels > 0 {
            self.warnings.push(format!(
                "{lost_labels} label(s) point to an object the figure does not have: read as plain objects"
            ));
        }
    }

    /// An annotation's definition (`mark`, `brace`, `axes`; V16).
    fn annotation(&self, n: &Node, p: &mut Props) -> Result<Annotation, Bad> {
        let finite = |v: f64, what: &str| -> Result<f64, Bad> {
            if v.is_finite() && v.abs() <= 1.0e7 {
                Ok(v)
            } else {
                Err(format!("{what} is out of range"))
            }
        };
        Ok(match n.name.as_ref() {
            "mark" => {
                let [x, y] = fixed::<2>(p)?;
                let kind = match p.str("kind")? {
                    None => MarkKind::Dot,
                    Some(k) => MarkKind::from_name(k).ok_or_else(|| format!("unknown mark kind {k:?}"))?,
                };
                let size = finite(p.num("size")?.unwrap_or(60.0), "size=")?;
                if size <= 0.0 {
                    return Err("size= is above 0".into());
                }
                let angle = finite(p.num("angle")?.unwrap_or(0.0), "angle=")?.to_radians();
                Annotation::Mark {
                    at: Point::new(x, y),
                    kind,
                    size,
                    angle,
                }
            }
            "brace" => {
                let [x1, y1, x2, y2] = fixed::<4>(p)?;
                let height = finite(p.num("height")?.ok_or("a brace needs height=")?, "height=")?;
                let kind = match p.str("kind")? {
                    None => BraceKind::Curly,
                    Some(k) => BraceKind::from_name(k).ok_or_else(|| format!("unknown brace kind {k:?}"))?,
                };
                let tip = finite(p.num("tip")?.unwrap_or(50.0), "tip=")?.clamp(0.0, 100.0) / 100.0;
                Annotation::Brace {
                    from: Point::new(x1, y1),
                    to: Point::new(x2, y2),
                    height,
                    kind,
                    tip,
                }
            }
            _ => {
                let kind = match p.str("kind")? {
                    None => AxesKind::Corner,
                    Some(k) => AxesKind::from_name(k).ok_or_else(|| format!("unknown axes kind {k:?}"))?,
                };
                let label_size = finite(p.num("label-size")?.unwrap_or(12.0), "label-size=")?.clamp(1.0, 2000.0);
                let arrows_on = !matches!(
                    p.get("arrows"),
                    Some(Entry {
                        value: Value::Bool(false),
                        ..
                    })
                );
                let mut arrow = None;
                let mut none = None;
                self.arrows(n, &mut arrow, &mut none)?;
                if arrows_on && arrow.is_none() {
                    arrow = Some(Arrow::default());
                }
                if !arrows_on {
                    arrow = None;
                }
                let mut axes = Vec::new();
                let mut labels = Vec::new();
                for c in n.children.iter().flatten().filter(|c| c.name == "axis") {
                    let mut cp = Props::new(c);
                    let [x1, y1, x2, y2] = fixed::<4>(&cp)?;
                    axes.push((Point::new(x1, y1), Point::new(x2, y2)));
                    labels.push(cp.str("label")?.unwrap_or("").to_string());
                    if axes.len() > 3 {
                        return Err("axes have at most 3 axis lines".into());
                    }
                }
                if axes.is_empty() {
                    return Err("axes need an axis line".into());
                }
                let ticks = match p.num("ticks")? {
                    None => None,
                    Some(v) if v.is_finite() && (MIN_TICK_SPACING..=1e7).contains(&v) => Some(AxesTicks {
                        spacing: v,
                        numbers: !matches!(
                            p.get("numbers"),
                            Some(Entry {
                                value: Value::Bool(false),
                                ..
                            })
                        ),
                    }),
                    Some(_) => {
                        return Err(format!(
                            "ticks= is a spacing of {MIN_TICK_SPACING} to 10000000 Fig units"
                        ))
                    }
                };
                Annotation::Axes {
                    kind,
                    axes,
                    labels,
                    label_size,
                    arrow,
                    ticks,
                }
            }
        })
    }

    /// Section 4's common properties and section 6's fill.
    fn style(&self, p: &mut Props) -> Result<Style, Bad> {
        let mut s = Style::default();
        if let Some(c) = p.str("pen")? {
            s.pen_color = self.color(c)?;
        }
        if let Some(w) = p.num("width")? {
            if w < 0.0 {
                return Err("width= is 0 or more".into());
            }
            s.thickness = LineWidth::from_units(w);
        }
        if let Some(d) = p.str("dash")? {
            s.line = names::dash_from(d).ok_or_else(|| format!("unknown dash {d:?}"))?;
        }
        s.style_val = match p.num("dash-length")? {
            Some(v) => v.clamp(0.0, 1e6),
            None => names::default_dash_length(s.line),
        };
        if let Some(c) = p.str("cap")? {
            s.cap = names::cap_from(c).ok_or_else(|| format!("unknown cap {c:?}"))?;
        }
        if let Some(j) = p.str("join")? {
            s.join = names::join_from(j).ok_or_else(|| format!("unknown join {j:?}"))?;
        }
        let fill = p.str("fill")?;
        let level = p.num("level")?;
        let pattern = match p.str("pattern")? {
            Some(name) => Some(
                names::PATTERNS
                    .iter()
                    .position(|x| *x == name)
                    .ok_or_else(|| format!("unknown pattern {name:?}"))?,
            ),
            None => None,
        };
        if fill.is_some() || pattern.is_some() {
            let color = match fill {
                Some(c) => self.color(c)?,
                None => Color::WHITE,
            };
            let level = level.unwrap_or(100.0).round().clamp(0.0, 200.0) as i32;
            let (fc, af) = names::style_fill(color, level, pattern);
            s.fill_color = fc;
            s.area_fill = af;
        }
        if let Some(d) = p.num("depth")? {
            if d < 0.0 || d > f64::from(MAX_DEPTH) || d.fract() != 0.0 {
                return Err(format!("depth= is a whole number from 0 to {MAX_DEPTH}"));
            }
            s.depth = d as i32;
        }
        Ok(s)
    }

    fn arrows(&self, n: &Node, fwd: &mut Option<Arrow>, back: &mut Option<Arrow>) -> Result<(), Bad> {
        for c in n.children.iter().flatten().filter(|c| c.name == "arrow") {
            let mut p = Props::new(c);
            let at = match p.args().next() {
                Some(Entry {
                    value: Value::Str(s), ..
                }) => s.to_string(),
                _ => return Err("an arrow is at start or end".into()),
            };
            let filled = p.bool("filled")?;
            let (kind, style) = match p.get("kind") {
                None => (0, 0),
                Some(Entry {
                    value: Value::Str(k), ..
                }) => names::arrow_from(k, filled).ok_or_else(|| format!("unknown arrow kind {k:?}"))?,
                Some(Entry {
                    value: Value::Int(k), ..
                }) => ((*k).clamp(0, 100) as i32, i32::from(filled)),
                Some(_) => return Err("kind= names an arrowhead".into()),
            };
            let d = Arrow::default();
            let a = Arrow {
                kind,
                style,
                thickness: p.num("line")?.unwrap_or(d.thickness).clamp(0.0, 1e4),
                width: p.length_exact("width")?.unwrap_or(d.width).clamp(0.0, 1e7),
                height: p.length_exact("length")?.unwrap_or(d.height).clamp(0.0, 1e7),
            };
            match at.as_str() {
                "end" => *fwd = Some(a),
                "start" => *back = Some(a),
                other => return Err(format!("an arrow is at start or end, not {other:?}")),
            }
        }
        Ok(())
    }

    fn text(&self, p: &mut Props) -> Result<Text, Bad> {
        let mut args = p.args();
        let (Some(x), Some(y), Some(s)) = (args.next(), args.next(), args.next()) else {
            return Err("a text is: text X Y \"string\"".into());
        };
        let (x, y) = (length(x)?, length(y)?);
        let Value::Str(s) = &s.value else {
            return Err("the text's string is in quotes".into());
        };
        if s.len() > crate::MAX_TEXT_BYTES {
            return Err("the text is too long".into());
        }
        let mut t = Text {
            justify: rustfig_model::Justify::Left,
            color: Color::BLACK,
            depth: 50,
            pen_style: -1,
            font: 0,
            size: names::FONT_DEFAULT_SIZE,
            angle: 0.0,
            flags: 0,
            height: 0.0,
            length: 0.0,
            origin: Point::new(x, y),
            text: s.to_string(),
            local_font: None,
            wrap: None,
            wrapped_lines: 0,
        };
        if let Some(a) = p.str("align")? {
            t.justify = names::align_from(a).ok_or_else(|| format!("unknown align {a:?}"))?;
        }
        t.angle = p.num("angle")?.unwrap_or(0.0).to_radians();
        if let Some(font) = p.str("font")? {
            match TextFont::builtin(font) {
                Some(f) => t.set_text_font(f),
                None => {
                    if font.len() > rustfig_model::MAX_FONT_NAME {
                        return Err("the font name is too long".into());
                    }
                    let stand_in = names::fallback_font(font, p.str("fallback")?);
                    t.set_text_font(TextFont::PostScript(stand_in));
                    t.local_font = Some(font.to_string());
                }
            }
            t.size = names::FONT_DEFAULT_SIZE;
        } else {
            let family = p.str("family")?.unwrap_or("document");
            let (bold, italic) = (p.bool("bold")?, p.bool("italic")?);
            let (font, ps) =
                names::latex_font(family, bold, italic).ok_or_else(|| format!("unknown family {family:?}"))?;
            t.font = font;
            t.flags |= text_flags::SPECIAL;
            if ps {
                t.flags |= text_flags::POSTSCRIPT;
            }
            t.size = names::LATEX_DEFAULT_SIZE;
        }
        match p.get("size") {
            None => {}
            Some(Entry {
                value: Value::Str(n), ..
            }) => t.size = names::latex_size(n).ok_or_else(|| format!("unknown size {n:?}"))?,
            Some(e) => {
                let v = number(e)?;
                t.size = match e.ty.as_deref() {
                    None | Some("pt") => v,
                    Some("mm") => v * 72.0 / 25.4,
                    Some("cm") => v * 72.0 / 2.54,
                    Some("in") => v * 72.0,
                    Some(u) => return Err(format!("unknown unit ({u})")),
                };
                if !(0.0..=10_000.0).contains(&t.size) {
                    return Err("size= is out of range".into());
                }
            }
        }
        if p.bool("rigid")? {
            t.flags |= text_flags::RIGID;
        }
        if p.bool("hidden")? {
            t.flags |= text_flags::HIDDEN;
        }
        // Wrapped text (V16): the width.
        if let Some(w) = p.length("wrap")? {
            if !(w > 0.0 && w <= 1.0e7) {
                return Err("wrap= is a length above 0".into());
            }
            t.wrap = Some(w);
        }
        if let Some(c) = p.str("pen")? {
            t.color = self.color(c)?;
        }
        if let Some(d) = p.num("depth")? {
            if d < 0.0 || d > f64::from(MAX_DEPTH) || d.fract() != 0.0 {
                return Err(format!("depth= is a whole number from 0 to {MAX_DEPTH}"));
            }
            t.depth = d as i32;
        }
        Ok(t)
    }
}

fn is_object_kind(name: &str) -> bool {
    matches!(
        name,
        "polyline"
            | "link"
            | "box"
            | "picture"
            | "polygon"
            | "spline"
            | "xfig-spline"
            | "arc"
            | "circle"
            | "ellipse"
            | "text"
            | "group"
            | "mark"
            | "brace"
            | "axes"
            | "path"
            | "bezier"
    )
}

/// The export parameters of `export-on-save` (the writer's inverse).
fn json_of(n: &Node) -> serde_json::Map<String, serde_json::Value> {
    use serde_json::Value as J;
    let scalar = |v: &Value| -> J {
        match v {
            Value::Str(s) => J::String(s.to_string()),
            Value::Int(i) => J::from(*i),
            Value::Float(f) => serde_json::Number::from_f64(*f).map(J::Number).unwrap_or(J::Null),
            Value::Bool(b) => J::Bool(*b),
            Value::Null => J::Null,
        }
    };
    let mut m = serde_json::Map::new();
    for e in &n.entries {
        if let Some(k) = &e.name {
            m.insert(k.to_string(), scalar(&e.value));
        }
    }
    for c in n.children.iter().flatten() {
        let args: Vec<&Entry> = c.entries.iter().filter(|e| e.name.is_none()).collect();
        let is_list = !args.is_empty()
            || c.entries
                .iter()
                .any(|e| e.name.as_deref() == Some("list") && e.value == Value::Bool(true));
        let v = if is_list {
            J::Array(args.iter().map(|e| scalar(&e.value)).collect())
        } else {
            J::Object(json_of(c))
        };
        m.insert(c.name.to_string(), v);
    }
    m
}

#[allow(dead_code)]
fn _uses(_: Rgb, _: Extras) {}

fn from_obj(a: Option<&Annotation>) -> Option<rustfig_model::ObjectId> {
    match a {
        Some(Annotation::Link { from, .. }) => from.object(),
        _ => None,
    }
}

fn to_obj(a: Option<&Annotation>) -> Option<rustfig_model::ObjectId> {
    match a {
        Some(Annotation::Link { to, .. }) => to.object(),
        _ => None,
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
mod tests {
    use super::*;

    /// The runs on several threads read what one reader reads: objects,
    /// kept unknown nodes at their places, warnings in the file's order.
    #[test]
    fn threads_read_what_one_reader_reads() {
        let mut body = String::from("figure units=inches {\n  colors {\n    color mine \"#123456\"\n  }\n}\n");
        for i in 0..(PARALLEL_MIN_OBJECTS + 5000) {
            match i % 997 {
                0 => body.push_str("hologram 1 2 shiny=#true\n"),
                1 => body.push_str("polyline pen=mine\n"),
                2 => body.push_str("compound {\n  polyline 0 0 5 5\n  ellipse 10 10 3 2\n}\n"),
                _ => body.push_str(&format!("polyline {i} 0 {} 7 pen=mine depth={}\n", i + 9, i % 70)),
            }
        }
        let nodes = kdl::parse(&body).unwrap();
        let read = |threads: bool| {
            let mut r = Reader {
                body: &body,
                doc: Document::default(),
                warnings: Vec::new(),
                count: 0,
                names: std::collections::HashMap::new(),
                file_ids: Vec::new(),
                links: Vec::new(),
                last: (None, false),
            };
            let (first, rest) = nodes.split_first().unwrap();
            r.figure(first).unwrap();
            if threads {
                r.objects(rest).unwrap();
            } else {
                r.objects_here(rest).unwrap();
            }
            (r.doc.objects, r.doc.unknown_nodes, r.warnings, r.count)
        };
        let (a, b) = (read(true), read(false));
        assert!(
            b.1.len() > 10 && b.2.len() > 10,
            "unknown nodes and warnings to compare"
        );
        assert_eq!(a.0.len(), b.0.len());
        assert!(a.0.iter().zip(&b.0).all(|(x, y)| x == y), "the same objects");
        assert_eq!(a.1, b.1);
        assert_eq!(a.2, b.2);
        assert_eq!(a.3, b.3);
    }
}
