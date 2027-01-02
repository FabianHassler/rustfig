//! Writing Fig 4 (`docs/fig4.md`): the header line, then one KDL 2.0
//! document. Properties at their default are left out; numbers are
//! rounded as the spec says (coordinates to Fig units, angles to two
//! decimals), so writing what was read writes the same text.

use super::names;
use super::text::{bare_or_quoted, string_value};
use rustfig_model::annotation::{Annotation, AxesKind, BraceKind, LinkEnd, LinkKind, MarkKind};
use rustfig_model::ObjectId;
use rustfig_model::{
    Arc, Arrow, Color, Document, Ellipse, Object, ObjectKind, PolyKind, Polyline, RawNode, Spline, Style, Text,
    TextFont, Units,
};
use std::collections::HashMap;
use std::fmt::Write as _;

/// The header's version: the lowest minor version that holds what the
/// figure uses (only 4.0 so far).
pub const VERSION: &str = "4.0";

/// A value as written: preformatted KDL text, or a string formatted with
/// the indentation of its node (multi-line strings need it).
enum Val {
    Raw(String),
    Str(String),
}

struct N {
    name: String,
    args: Vec<Val>,
    props: Vec<(String, Val)>,
    children: Vec<N>,
}

impl N {
    fn new(name: &str) -> N {
        N {
            name: name.to_string(),
            args: Vec::new(),
            props: Vec::new(),
            children: Vec::new(),
        }
    }
    fn arg(mut self, v: String) -> N {
        self.args.push(Val::Raw(v));
        self
    }
    fn arg_str(mut self, v: &str) -> N {
        self.args.push(Val::Str(v.to_string()));
        self
    }
    fn prop(&mut self, k: &str, v: String) {
        self.props.push((k.to_string(), Val::Raw(v)));
    }
    fn prop_str(&mut self, k: &str, v: &str) {
        self.props.push((k.to_string(), Val::Str(v.to_string())));
    }
    fn child(&mut self, n: N) {
        self.children.push(n);
    }
}

/// The figure as Fig 4 text.
pub fn write_fig4(doc: &Document) -> String {
    let mut out = String::with_capacity(64 + doc.objects.len() * 48);
    let _ = writeln!(out, "#FIG {VERSION}  Produced by RustFig {}", env!("CARGO_PKG_VERSION"));
    render(&mut out, &figure_node(doc), 0);
    let ids = link_ids(doc);
    let mut unknown = doc.unknown_nodes.iter().peekable();
    for (k, o) in doc.objects.iter().enumerate() {
        while let Some((_, raw)) = unknown.next_if(|(at, _)| *at <= k) {
            render(&mut out, &raw_node(raw), 0);
        }
        render(&mut out, &object_node(doc, o, &ids), 0);
    }
    for (_, raw) in unknown {
        render(&mut out, &raw_node(raw), 0);
    }
    out
}

fn render(out: &mut String, n: &N, indent: usize) {
    let pad = " ".repeat(indent);
    out.push_str(&pad);
    out.push_str(&n.name);
    let inner = indent + 2;
    for a in &n.args {
        out.push(' ');
        push_val(out, a, inner);
    }
    for (k, v) in &n.props {
        out.push(' ');
        out.push_str(k);
        out.push('=');
        push_val(out, v, inner);
    }
    if n.children.is_empty() {
        out.push('\n');
        return;
    }
    out.push_str(" {\n");
    for c in &n.children {
        render(out, c, inner);
    }
    out.push_str(&pad);
    out.push_str("}\n");
}

fn push_val(out: &mut String, v: &Val, indent: usize) {
    match v {
        Val::Raw(s) => out.push_str(s),
        Val::Str(s) => out.push_str(&string_value(s, indent)),
    }
}

/// A number with at most `decimals` decimals, without trailing zeros.
pub(super) fn num(v: f64, decimals: usize) -> String {
    if !v.is_finite() {
        return "0".into();
    }
    let s = format!("{v:.decimals$}");
    let s = if s.contains('.') {
        s.trim_end_matches('0').trim_end_matches('.').to_string()
    } else {
        s
    };
    if s == "-0" {
        "0".into()
    } else {
        s
    }
}

/// A coordinate or length in Fig units: a whole number.
fn coord(v: f64) -> String {
    coord_i64(v).to_string()
}

/// [`coord`] as a number.
fn coord_i64(v: f64) -> i64 {
    if v.is_finite() {
        v.round().clamp(-1e15, 1e15) as i64
    } else {
        0
    }
}

fn color(doc: &Document, c: Color) -> String {
    let name = doc.color_name(c);
    bare_or_quoted(&name)
}

fn figure_node(doc: &Document) -> N {
    let mut f = N::new("figure");
    if doc.settings.units == Units::Inches {
        f.prop("units", "inches".into());
    }
    if (doc.settings.magnification - 100.0).abs() > 1e-9 {
        let mut e = N::new("export");
        e.prop("scale", num(doc.settings.magnification, 2));
        f.child(e);
    }
    if !doc.colors.is_empty() {
        let mut cs = N::new("colors");
        for c in &doc.colors {
            cs.child(N::new("color").arg(bare_or_quoted(&c.name)).arg_str(&c.rgb.to_hex()));
        }
        f.child(cs);
    }
    if !doc.latex_preamble.is_empty() {
        f.child(N::new("preamble").arg_str(&doc.latex_preamble));
    }
    if let Some(b) = doc.bounding_box {
        // Not in the spec yet: the export box of F11 (V4 note in fig4.md).
        f.child(
            N::new("bounding-box")
                .arg(b.x1.to_string())
                .arg(b.y1.to_string())
                .arg(b.x2.to_string())
                .arg(b.y2.to_string()),
        );
    }
    if !doc.guides.is_empty() {
        let mut gs = N::new("guides");
        for g in &doc.guides {
            let n = match *g {
                rustfig_model::Guide::Line { x1, y1, x2, y2 } => N::new("line")
                    .arg(num(x1, 2))
                    .arg(num(y1, 2))
                    .arg(num(x2, 2))
                    .arg(num(y2, 2)),
                rustfig_model::Guide::Circle { cx, cy, r } => {
                    N::new("circle").arg(num(cx, 2)).arg(num(cy, 2)).arg(num(r, 2))
                }
                rustfig_model::Guide::Horizontal { y } => N::new("horizontal").arg(num(y, 2)),
                rustfig_model::Guide::Vertical { x } => N::new("vertical").arg(num(x, 2)),
            };
            gs.child(n);
        }
        f.child(gs);
    }
    if let Some(e) = &doc.export_on_save {
        let mut n = N::new("export-on-save").arg_str(&e.path);
        json_into(&mut n, &e.params);
        f.child(n);
    }
    for c in &doc.comments {
        f.child(N::new("comment").arg_str(c));
    }
    f
}

/// JSON parameters as properties (scalars), child nodes (objects, as
/// properties again) and argument lists (arrays of scalars).
fn json_into(n: &mut N, m: &serde_json::Map<String, serde_json::Value>) {
    use serde_json::Value as J;
    for (k, v) in m {
        match v {
            J::Object(o) => {
                let mut c = N::new(&bare_or_quoted(k));
                json_into(&mut c, o);
                n.child(c);
            }
            J::Array(a) => {
                let mut c = N::new(&bare_or_quoted(k));
                for x in a {
                    match json_scalar(x) {
                        Some(Val::Raw(s)) => c.args.push(Val::Raw(s)),
                        Some(Val::Str(s)) => c.args.push(Val::Str(s)),
                        None => c.args.push(Val::Str(x.to_string())),
                    }
                }
                // An empty list is marked, so it reads back as a list.
                if a.is_empty() {
                    c.prop("list", "#true".into());
                }
                n.child(c);
            }
            _ => {
                if let Some(v) = json_scalar(v) {
                    let key = bare_or_quoted(k);
                    n.props.push((key, v));
                }
            }
        }
    }
}

fn json_scalar(v: &serde_json::Value) -> Option<Val> {
    use serde_json::Value as J;
    Some(match v {
        J::Null => Val::Raw("#null".into()),
        J::Bool(b) => Val::Raw(if *b { "#true" } else { "#false" }.into()),
        J::Number(n) => {
            if let Some(i) = n.as_i64() {
                Val::Raw(i.to_string())
            } else {
                let f = n.as_f64().unwrap_or(0.0);
                // Always with a point, so it reads back as a float.
                let mut s = format!("{f:?}");
                if !s.contains(['.', 'e', 'E']) {
                    s.push_str(".0");
                }
                Val::Raw(s)
            }
        }
        J::String(s) => Val::Str(s.clone()),
        _ => return None,
    })
}

/// Unknown content, written back as it was read.
fn raw_node(r: &RawNode) -> N {
    let mut n = N::new(&r.name);
    n.args = r.args.iter().map(|a| Val::Raw(a.clone())).collect();
    n.props = r.props.iter().map(|(k, v)| (k.clone(), Val::Raw(v.clone()))).collect();
    n.children = r.children.iter().map(raw_node).collect();
    n
}

/// An annotation's node (`mark`, `brace`, `axes`), when the object draws
/// exactly what its definition builds.
fn annotation_node(doc: &Document, o: &Object) -> Option<N> {
    let a = o.extras.as_ref()?.annotation.as_ref()?.synced(o);
    if !a.matches(o) {
        return None;
    }
    let (mut style, _) = Annotation::parts_of(o)?;
    // Fills follow the kind (a dot is filled in the pen color).
    style.area_fill = -1;
    let mut n = N::new(a.node_name());
    match &a {
        // Written by `link_node`.
        Annotation::Link { .. } => return None,
        Annotation::Mark { at, kind, size, angle } => {
            points(&mut n, &[*at]);
            if *kind != MarkKind::Dot {
                n.prop("kind", kind.name().into());
            }
            n.prop("size", num(*size, 2));
            let deg = num(angle.to_degrees(), 2);
            if deg != "0" {
                n.prop("angle", deg);
            }
        }
        Annotation::Brace {
            from,
            to,
            height,
            kind,
            tip,
        } => {
            points(&mut n, &[*from, *to]);
            n.prop("height", num(*height, 2));
            if *kind != BraceKind::Curly {
                n.prop("kind", kind.name().into());
            }
            if (tip - 0.5).abs() > 1e-9 {
                n.prop("tip", num(tip * 100.0, 2));
            }
        }
        Annotation::Axes {
            kind,
            axes,
            labels,
            label_size,
            arrow,
            ticks,
        } => {
            if *kind != AxesKind::Corner {
                n.prop("kind", kind.name().into());
            }
            if let Some(t) = ticks {
                n.prop("ticks", num(t.spacing, 0));
                if !t.numbers {
                    n.prop("numbers", "#false".into());
                }
            }
            if (label_size - 12.0).abs() > 1e-9 {
                n.prop("label-size", num(*label_size, 2));
            }
            match arrow {
                Some(a) => arrows(&mut n, Some(a), None),
                None => n.prop("arrows", "#false".into()),
            }
            for (i, (p, q)) in axes.iter().enumerate() {
                let mut c = N::new("axis");
                points(&mut c, &[*p, *q]);
                if let Some(l) = labels.get(i) {
                    c.prop_str("label", l);
                }
                n.child(c);
            }
        }
    }
    style_props(doc, &mut n, &style);
    Some(n)
}

/// The file ids (`id=`, from 1 in the figure's order) of the top-level
/// objects a link or a label refers to.
fn link_ids(doc: &Document) -> HashMap<ObjectId, u64> {
    let mut wanted = std::collections::HashSet::new();
    for o in &doc.objects {
        if let Some(Annotation::Link { from, to, .. }) = o.extras.as_ref().and_then(|x| x.annotation.as_ref()) {
            wanted.extend([from.object(), to.object()].into_iter().flatten());
        }
        wanted.extend(o.label_of());
    }
    let mut ids = HashMap::new();
    if wanted.is_empty() {
        return ids;
    }
    for o in &doc.objects {
        if wanted.contains(&o.id) {
            let n = ids.len() as u64 + 1;
            ids.insert(o.id, n);
        }
    }
    ids
}

/// A link's node: its drawn points, kind, ends and arrows.
fn link_node(doc: &Document, o: &Object, ids: &HashMap<ObjectId, u64>) -> Option<N> {
    let Some(Annotation::Link { from, to, kind }) = o.extras.as_ref()?.annotation.as_ref() else {
        return None;
    };
    let ObjectKind::Polyline(l) = &o.kind else {
        return None;
    };
    if l.kind != PolyKind::Polyline || l.points.len() < 2 {
        return None;
    }
    let mut n = N::new("link");
    points(&mut n, &l.points);
    if *kind != LinkKind::Straight {
        n.prop("kind", kind.name().into());
    }
    for (key, at_key, e) in [("from", "from-at", from), ("to", "to-at", to)] {
        // A free end is the line's first or last point.
        if let LinkEnd::Object { id, at } = e {
            let file_id = ids.get(id)?;
            n.prop(key, file_id.to_string());
            if let Some(f) = at {
                n.prop_str(at_key, &format!("{},{}", num(f.x, 4), num(f.y, 4)));
            }
        }
    }
    style_props(doc, &mut n, &l.style);
    arrows(&mut n, l.forward_arrow.as_ref(), l.backward_arrow.as_ref());
    Some(n)
}

fn object_node(doc: &Document, o: &Object, ids: &HashMap<ObjectId, u64>) -> N {
    let mut n = object_node_inner(doc, o, ids);
    if let Some(file_id) = ids.get(&o.id) {
        n.prop("id", file_id.to_string());
    }
    // A label: the object it labels (a link's `to` is its end instead).
    if let Some(file_id) = o.label_of().filter(|t| *t != o.id).and_then(|t| ids.get(&t)) {
        if n.name != "link" {
            n.prop("to", file_id.to_string());
        }
    }
    n
}

fn object_node_inner(doc: &Document, o: &Object, ids: &HashMap<ObjectId, u64>) -> N {
    if let Some(n) = link_node(doc, o, ids) {
        return finish_node(n, o);
    }
    if let Some(n) = annotation_node(doc, o) {
        return finish_node(n, o);
    }
    let n = match &o.kind {
        ObjectKind::Polyline(p) => polyline(doc, p),
        ObjectKind::Spline(s) => spline(doc, s),
        ObjectKind::Arc(a) => arc(doc, a),
        ObjectKind::Ellipse(e) => ellipse(doc, e),
        ObjectKind::Text(t) => text(doc, t),
        ObjectKind::Path(p) => path(doc, p),
        ObjectKind::Bezier(b) => bezier(doc, b),
        ObjectKind::Compound(c) => {
            let mut g = N::new("group");
            for m in &c.objects {
                g.child(object_node(doc, m, ids));
            }
            g
        }
    };
    finish_node(n, o)
}

/// The properties and children every object has: name, style, comments,
/// unknown content.
fn finish_node(mut n: N, o: &Object) -> N {
    if let Some(x) = &o.extras {
        if let Some(name) = &x.name {
            n.prop_str("name", name);
        }
        if let Some(style) = &x.style {
            n.prop("style", bare_or_quoted(style));
        }
    }
    for c in &o.comments {
        n.child(N::new("comment").arg_str(c));
    }
    if let Some(x) = &o.extras {
        for u in &x.unknown {
            if u.name.is_empty() {
                // The object's unknown properties.
                n.props
                    .extend(u.props.iter().map(|(k, v)| (k.clone(), Val::Raw(v.clone()))));
            } else {
                n.child(raw_node(u));
            }
        }
    }
    n
}

/// The coordinates as one argument text (`x1 y1 x2 y2 …`): written as
/// separate arguments, without a string for each number (a map's coastline
/// has hundreds of thousands).
fn points(n: &mut N, pts: &[rustfig_geom::Point]) {
    if pts.is_empty() {
        return;
    }
    let mut s = String::with_capacity(pts.len() * 12);
    for (k, p) in pts.iter().enumerate() {
        if k > 0 {
            s.push(' ');
        }
        let _ = write!(s, "{} {}", coord_i64(p.x), coord_i64(p.y));
    }
    n.args.push(Val::Raw(s));
}

/// The common properties of section 4 and the fill of section 6.
fn style_props(doc: &Document, n: &mut N, s: &Style) {
    if !s.pen_color.is_xfig_black() {
        n.prop("pen", color(doc, s.pen_color));
    }
    if s.thickness != rustfig_model::LineWidth::ONE {
        n.prop("width", s.thickness.to_string());
    }
    let dash = names::dash_name(s.line);
    if dash != "solid" {
        n.prop("dash", dash.into());
        if (s.style_val - names::default_dash_length(s.line)).abs() > 1e-9 {
            n.prop("dash-length", num(s.style_val, 2));
        }
    }
    if let Some(cap) = names::cap_name(s.cap) {
        n.prop("cap", cap.into());
    }
    if let Some(join) = names::join_name(s.join) {
        n.prop("join", join.into());
    }
    match names::fill_of(s) {
        names::Fill::None => {}
        names::Fill::Level { color: c, level } => {
            n.prop("fill", color(doc, c));
            if level != 100 {
                n.prop("level", level.to_string());
            }
        }
        names::Fill::Pattern { color: c, pattern } => {
            n.prop("fill", color(doc, c));
            n.prop("pattern", pattern.into());
        }
    }
    if s.depth != 50 {
        n.prop("depth", s.depth.to_string());
    }
}

fn arrows(n: &mut N, fwd: Option<&Arrow>, back: Option<&Arrow>) {
    for (end, a) in [("start", back), ("end", fwd)] {
        let Some(a) = a else { continue };
        let mut c = N::new("arrow").arg(end.into());
        let (kind, filled) = names::arrow_kind(a.kind, a.style);
        if kind != "stick" {
            c.prop("kind", kind);
        }
        if let Some(true) = filled {
            c.prop("filled", "#true".into());
        }
        let d = Arrow::default();
        if (a.width - d.width).abs() > 1e-9 {
            c.prop("width", num(a.width, 2));
        }
        if (a.height - d.height).abs() > 1e-9 {
            c.prop("length", num(a.height, 2));
        }
        if (a.thickness - d.thickness).abs() > 1e-9 {
            c.prop("line", num(a.thickness, 2));
        }
        n.child(c);
    }
}

fn polyline(doc: &Document, p: &Polyline) -> N {
    let corners = p.kind.is_rect() && p.points.len() == 4;
    let mut n = match p.kind {
        PolyKind::Picture if corners => {
            let mut n = N::new("picture");
            points(&mut n, &[p.points[0], p.points[2]]);
            if let Some(pic) = &p.picture {
                n.prop_str("file", &pic.file);
                if pic.flipped {
                    n.prop("flipped", "#true".into());
                }
            }
            n
        }
        PolyKind::Box | PolyKind::ArcBox if corners => {
            let mut n = N::new("box");
            match p.box_frame().filter(|f| f.angle != 0.0) {
                // V16: a tilted box, as its corners before the turn about
                // its center.
                Some(f) => {
                    let (c, w, h) = (f.center, f.half_w, f.half_h);
                    points(
                        &mut n,
                        &[
                            rustfig_geom::Point::new(c.x - w, c.y - h),
                            rustfig_geom::Point::new(c.x + w, c.y + h),
                        ],
                    );
                    n.prop("angle", num(f.angle.to_degrees(), 4));
                }
                None => points(&mut n, &[p.points[0], p.points[2]]),
            }
            if p.kind == PolyKind::ArcBox {
                // Fig 3.2 keeps the radius in 1/80 inch; Fig 4 in Fig units.
                n.prop("radius", (p.radius.max(0).saturating_mul(15)).to_string());
            }
            n
        }
        _ => {
            let mut n = N::new("polyline");
            points(&mut n, &p.points);
            if p.kind.is_closed() {
                n.prop("closed", "#true".into());
            }
            n
        }
    };
    style_props(doc, &mut n, &p.style);
    arrows(&mut n, p.forward_arrow.as_ref(), p.backward_arrow.as_ref());
    n
}

/// A Bézier curve (V16): a `p` child per point, `x y` for a corner, else
/// `x y in-x in-y out-x out-y`.
fn bezier(doc: &Document, b: &rustfig_model::Bezier) -> N {
    let mut n = N::new("bezier");
    if b.closed {
        n.prop("closed", "#true".into());
    }
    style_props(doc, &mut n, &b.style);
    for node in &b.nodes {
        let mut c = N::new("p");
        if node.is_corner() {
            points(&mut c, &[node.at]);
        } else {
            points(&mut c, &[node.at, node.handle_in, node.handle_out]);
        }
        n.child(c);
    }
    if !b.closed {
        arrows(&mut n, b.forward_arrow.as_ref(), b.backward_arrow.as_ref());
    }
    n
}

/// A path (V16): a `sub` child per subpath, closed unless it says
/// `closed=#false`; the even-odd rule unless `fill-rule=nonzero`.
fn path(doc: &Document, p: &rustfig_model::Path) -> N {
    let mut n = N::new("path");
    if !p.even_odd {
        n.prop("fill-rule", "nonzero".into());
    }
    style_props(doc, &mut n, &p.style);
    for sp in &p.subpaths {
        let mut c = N::new("sub");
        points(&mut c, &sp.points);
        if !sp.closed {
            c.prop("closed", "#false".into());
        }
        n.child(c);
    }
    n
}

fn spline(doc: &Document, s: &Spline) -> N {
    let mut n = N::new("xfig-spline");
    points(&mut n, &s.points);
    n.prop("kind", names::spline_kind_name(s.kind).into());
    if s.closed {
        n.prop("closed", "#true".into());
    }
    let defaults = Spline::new(s.kind, s.closed, s.style, s.points.clone()).shapes;
    if s.shapes != defaults {
        let v: Vec<String> = s.shapes.iter().map(|f| num(*f, 3)).collect();
        n.prop_str("shape", &v.join(" "));
    }
    style_props(doc, &mut n, &s.style);
    arrows(&mut n, s.forward_arrow.as_ref(), s.backward_arrow.as_ref());
    n
}

fn arc(doc: &Document, a: &Arc) -> N {
    let mut n = N::new("arc");
    points(&mut n, &a.points);
    if a.pie {
        n.prop("pie", "#true".into());
    }
    style_props(doc, &mut n, &a.style);
    arrows(&mut n, a.forward_arrow.as_ref(), a.backward_arrow.as_ref());
    n
}

fn ellipse(doc: &Document, e: &Ellipse) -> N {
    let circle = e.kind.is_circle() && (e.radii.x - e.radii.y).abs() < 0.5;
    let mut n = if circle {
        N::new("circle")
            .arg(coord(e.center.x))
            .arg(coord(e.center.y))
            .arg(coord(e.radii.x))
    } else {
        let mut n = N::new("ellipse")
            .arg(coord(e.center.x))
            .arg(coord(e.center.y))
            .arg(coord(e.radii.x))
            .arg(coord(e.radii.y));
        let deg = num(e.angle.to_degrees(), 2);
        if deg != "0" {
            n.prop("angle", deg);
        }
        n
    };
    style_props(doc, &mut n, &e.style);
    n
}

fn text(doc: &Document, t: &Text) -> N {
    let mut n = N::new("text")
        .arg(coord(t.origin.x))
        .arg(coord(t.origin.y))
        .arg_str(&t.text);
    if let Some(a) = names::align_name(t.justify) {
        n.prop("align", a.into());
    }
    let deg = num(t.angle.to_degrees(), 2);
    if deg != "0" {
        n.prop("angle", deg);
    }
    if t.is_special() {
        // A LaTeX text: its family, bold and italic.
        let (family, bold, italic) = names::latex_look(t);
        if family != "document" {
            n.prop("family", family.into());
        }
        if bold {
            n.prop("bold", "#true".into());
        }
        if italic {
            n.prop("italic", "#true".into());
        }
        if (t.size - names::LATEX_DEFAULT_SIZE).abs() > 1e-9 {
            n.prop("size", format!("(pt){}", num(t.size, 2)));
        }
    } else {
        match t.text_font() {
            TextFont::Installed(s) => {
                n.prop_str("font", &s);
                // The standard font drawn where the system font is missing.
                if t.font > 0 {
                    n.prop_str("fallback", &TextFont::PostScript(t.font).name());
                }
            }
            f => n.prop_str("font", &f.name()),
        }
        if (t.size - names::FONT_DEFAULT_SIZE).abs() > 1e-9 {
            n.prop("size", format!("(pt){}", num(t.size, 2)));
        }
    }
    if t.is_rigid() {
        n.prop("rigid", "#true".into());
    }
    if t.is_hidden() {
        n.prop("hidden", "#true".into());
    }
    if let Some(w) = t.wrap.filter(|w| w.is_finite() && *w > 0.0) {
        n.prop("wrap", num(w, 2));
    }
    if !t.color.is_xfig_black() {
        n.prop("pen", color(doc, t.color));
    }
    if t.depth != 50 {
        n.prop("depth", t.depth.to_string());
    }
    n
}
