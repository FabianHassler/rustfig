//! Writer for the Fig 3.2 format.
//
// Object order ported from xfig src/f_save.c (xfig license, see
// LICENSE-xfig).

use crate::fig_colors::{transparent_number, FigColorTable};
use rustfig_geom::Point;
use rustfig_model::{Arrow, Document, Object, ObjectKind, Orientation, PolyKind, Style, Units};
use std::collections::BTreeMap;
use std::fmt::Write as _;

/// The whole-figure comment line that carries [`Document::export_on_save`]
/// through the Fig format (plan E15). xfig and fig2dev keep such comment
/// lines but never interpret them; the line is written after the real
/// comments and read back into the model, not shown as a user comment.
const EXPORT_ON_SAVE_MARKER: &str = "RustFigExportOnSave";

/// The whole-figure comment line that carries [`Document::bounding_box`]
/// (plan F11): `# RustFigBoundingBox x1 y1 x2 y2` in Fig units, the first
/// comment of the file. A standard box (the page) writes nothing.
const BOUNDING_BOX_MARKER: &str = "RustFigBoundingBox";

// The whole-figure comment lines that carry `Document::latex_preamble`,
// one per preamble line, after the export-on-save line.
use rustfig_export::gendev::LATEX_PREAMBLE_MARKER;

fn i(v: f64) -> i64 {
    if v.is_finite() {
        v.round().clamp(-2.0e9, 2.0e9) as i64
    } else {
        0
    }
}

/// `v` for printing with `prec` decimals: 0 when not finite, and 0 (not
/// "-0.000") when it prints as zero (a flipped arc's center was written
/// "-0" where xfig writes 0).
fn f(v: f64, prec: usize) -> f64 {
    if !v.is_finite() || format!("{v:.prec$}").parse::<f64>().is_ok_and(|r| r == 0.0) {
        0.0
    } else {
        v
    }
}

fn comments(out: &mut String, c: &[String]) {
    for line in c {
        for l in line.split('\n') {
            let _ = writeln!(out, "# {l}");
        }
    }
}

fn style_common(out: &mut String, s: &Style, w: &Numbers) {
    let _ = write!(
        out,
        " {} {} {} {} {} {} {} {:.3}",
        s.line.to_fig(),
        s.thickness.rounded(),
        w.colors.number(s.pen_color),
        w.colors.number(s.fill_color),
        w.depths.get(s.depth),
        s.pen_style,
        s.area_fill.clamp(-1, MAX_FILL),
        f(s.style_val, 3).max(0.0)
    );
}

/// The highest area fill the reader takes (`NUMSHADES + NUMTINTS + NUMPATTERNS - 1`).
const MAX_FILL: i32 = 21 + 20 + 22 - 1;
/// The highest font number the reader takes (`MAX_PSFONT`).
const MAX_FONT: i32 = 34;

/// The numbers Fig 3.2 needs for depths and colors.
struct Numbers {
    depths: DepthMap,
    colors: FigColorTable,
}

/// The deepest depth Fig 3.2 holds.
const FIG32_MAX_DEPTH: i32 = 999;

/// Depths as Fig 3.2 holds them (0–999). RustFig's depths have no upper
/// limit (V3); when a figure uses deeper ones, its distinct depths are
/// spread over 0–999 in the same order (equal depths stay equal), so the
/// drawing order survives. A figure within 0–999 is written unchanged.
struct DepthMap(Option<BTreeMap<i32, i32>>);

impl DepthMap {
    fn new(doc: &Document) -> Self {
        let used = doc.depths();
        if used.last().is_none_or(|&d| d <= FIG32_MAX_DEPTH) {
            return DepthMap(None);
        }
        let used: Vec<i32> = used.into_iter().map(|d| d.max(0)).collect();
        let n = used.len();
        // Up to 1000 depths: Renumber depths with start 0 and the widest step
        // that fits (V7), so the file matches what the command makes.
        if let Some(gaps) = n.checked_sub(1).filter(|&g| g > 0 && g < 1000) {
            let step = i32::try_from(999 / gaps).unwrap_or(1).max(1);
            return DepthMap(Some(rustfig_model::depth_renumbering(&used, 0, step)));
        }
        let mut map = BTreeMap::new();
        for (k, &d) in used.iter().enumerate() {
            // k < n, so k * 1000 / n < 1000: 0–999, never decreasing in k,
            // and strictly increasing while n ≤ 1000.
            let to = (k as u64 * 1000)
                .checked_div(n as u64)
                .and_then(|v| i32::try_from(v).ok())
                .unwrap_or(FIG32_MAX_DEPTH);
            map.insert(d, to.min(FIG32_MAX_DEPTH));
        }
        DepthMap(Some(map))
    }

    fn get(&self, d: i32) -> i32 {
        let d = d.max(0);
        match &self.0 {
            None => d.min(FIG32_MAX_DEPTH),
            Some(m) => m.get(&d).copied().unwrap_or(FIG32_MAX_DEPTH),
        }
    }
}

/// Text flags as the reader takes them (-1, the default, or 0–15).
fn text_flags(flags: i32) -> i32 {
    if (-1..16).contains(&flags) {
        flags
    } else {
        flags & 15
    }
}

/// The points of a box the reader would reject (an arc-box or picture that is
/// not a rectangle of some size): its bounding rectangle, at least one unit wide
/// and high, its corners clockwise from the top left.
fn as_rectangle(pts: &[Point]) -> Vec<Point> {
    let (mut x0, mut y0, mut x1, mut y1) = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
    for p in pts {
        x0 = x0.min(i(p.x) as f64);
        y0 = y0.min(i(p.y) as f64);
        x1 = x1.max(i(p.x) as f64);
        y1 = y1.max(i(p.y) as f64);
    }
    if x0 > x1 || y0 > y1 {
        return Vec::new();
    }
    let x1 = x1.max(x0 + 1.0);
    let y1 = y1.max(y0 + 1.0);
    vec![
        Point::new(x0, y0),
        Point::new(x1, y0),
        Point::new(x1, y1),
        Point::new(x0, y1),
    ]
}

/// Whether corner points `pts` (without the closing point) form a rectangle of
/// some size with its sides along the axes, as the reader needs for arc-boxes
/// and pictures.
fn is_rectangle(pts: &[Point]) -> bool {
    let p: Vec<(i64, i64)> = pts.iter().map(|p| (i(p.x), i(p.y))).collect();
    let [a, b, c, d] = p.as_slice() else {
        return false;
    };
    let along = [(a, b), (b, c), (c, d), (d, a)]
        .iter()
        .all(|(u, v)| (u.0 == v.0) != (u.1 == v.1));
    along && a.0 != c.0 && a.1 != c.1
}

fn arrow(out: &mut String, a: &Option<Arrow>) {
    if let Some(a) = a {
        let _ = writeln!(
            out,
            "\t{} {} {:.2} {:.2} {:.2}",
            a.kind,
            a.style,
            f(a.thickness, 2),
            f(a.width, 2),
            f(a.height, 2)
        );
    }
}

fn points(out: &mut String, pts: &[Point]) {
    for chunk in pts.chunks(6) {
        out.push('\t');
        for (k, p) in chunk.iter().enumerate() {
            if k > 0 {
                out.push(' ');
            }
            let _ = write!(out, "{} {}", i(p.x), i(p.y));
        }
        out.push('\n');
    }
}

fn escape_text(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '\u{1}' => {}
            c => out.push(c),
        }
    }
    out
}

/// An angle in radians as the reader takes it (between -7 and 7).
fn angle(a: f64) -> f64 {
    if (-7.0..=7.0).contains(&a) {
        a
    } else {
        a.rem_euclid(std::f64::consts::TAU)
    }
}

fn object(out: &mut String, o: &Object, w: &Numbers) {
    // As xfig's write_ellipse: "get rid of any evil ellipses which have
    // either radius = 0" (fig2dev's reader rejects the whole file for one).
    if let ObjectKind::Ellipse(e) = &o.kind {
        if i(e.radii.x) == 0 || i(e.radii.y) == 0 {
            return;
        }
    }
    // The reader rejects the whole file for a line without points or a spline
    // whose points all coincide (one point included): such an object (from
    // native JSON or a script) is left out.
    match &o.kind {
        ObjectKind::Polyline(p) if p.points.is_empty() => return,
        ObjectKind::Spline(s) => {
            let first = s.points.first().map(|p| (i(p.x), i(p.y)));
            if s.points.iter().all(|p| Some((i(p.x), i(p.y))) == first) {
                return;
            }
        }
        _ => {}
    }
    if let ObjectKind::Text(t) = &o.kind {
        if crate::text_layout::wrap_width(t).is_some() {
            // A wrapped text (V16, RustFig's own): its lines in a group, or
            // its parbox.
            let mut q = o.clone();
            let mut lines = crate::text_layout::line_texts(t);
            q.kind = if lines.len() == 1 {
                match lines.pop() {
                    Some(l) => ObjectKind::Text(l),
                    None => return,
                }
            } else {
                ObjectKind::Compound(rustfig_model::Compound {
                    objects: lines.into_iter().map(|l| Object::new(ObjectKind::Text(l))).collect(),
                })
            };
            return object(out, &q, w);
        }
    }
    if let ObjectKind::Polyline(p) = &o.kind {
        if p.is_tilted_box() {
            // A tilted box (V16): Fig 3.2 boxes cannot turn.
            let mut q = o.clone();
            q.kind = ObjectKind::Polyline(crate::bridge::from_model::tilted_as_polygon(p));
            return object(out, &q, w);
        }
    }
    if let ObjectKind::Bezier(b) = &o.kind {
        // A Bézier curve (V16, RustFig's own): Fig 3.2 gets a fine polyline.
        let mut q = o.clone();
        q.kind = ObjectKind::Polyline(b.to_polyline());
        return object(out, &q, w);
    }
    if let ObjectKind::Path(p) = &o.kind {
        // A path (V16, RustFig's own): Fig 3.2 gets its one-polygon outline.
        let mut q = o.clone();
        q.kind = ObjectKind::Polyline(p.to_polygon());
        return object(out, &q, w);
    }
    comments(out, &rustfig_model::comments_for_file(o));
    match &o.kind {
        ObjectKind::Path(_) | ObjectKind::Bezier(_) => {}
        ObjectKind::Ellipse(e) => {
            let _ = write!(out, "1 {}", e.kind.to_fig());
            style_common(out, &e.style, w);
            let _ = writeln!(
                out,
                " {} {:.4} {} {} {} {} {} {} {} {}",
                i32::from(e.direction != 0),
                f(angle(e.angle), 4),
                i(e.center.x),
                i(e.center.y),
                i(e.radii.x),
                i(e.radii.y),
                i(e.start.x),
                i(e.start.y),
                i(e.end.x),
                i(e.end.y)
            );
        }
        ObjectKind::Polyline(p) => {
            let mut pts = crate::file_points(p.kind, &p.points);
            // The reader takes an arc-box or picture only as a rectangle of some size.
            if matches!(p.kind, PolyKind::ArcBox | PolyKind::Picture) && !is_rectangle(&pts) {
                pts = as_rectangle(&pts);
            }
            if p.kind.is_closed() {
                if let Some(first) = pts.first().copied() {
                    pts.push(first);
                }
            }
            let (fa, ba) = if p.kind == PolyKind::Polyline {
                (&p.forward_arrow, &p.backward_arrow)
            } else {
                (&None, &None)
            };
            let _ = write!(out, "2 {}", p.kind.to_fig());
            style_common(out, &p.style, w);
            let _ = writeln!(
                out,
                " {} {} {} {} {} {}",
                p.style.join.to_fig(),
                p.style.cap.to_fig(),
                // The reader rejects an arc-box of negative radius (others keep xfig's -1).
                if p.kind == PolyKind::ArcBox {
                    p.radius.max(0)
                } else {
                    p.radius
                },
                i32::from(fa.is_some()),
                i32::from(ba.is_some()),
                pts.len()
            );
            arrow(out, fa);
            arrow(out, ba);
            if p.kind == PolyKind::Picture {
                let (flipped, file) = p
                    .picture
                    .as_ref()
                    .map(|pic| (pic.flipped, pic.file.replace('\n', " ")))
                    .unwrap_or((false, String::new()));
                let _ = writeln!(out, "\t{} {}", i32::from(flipped), file);
            }
            points(out, &pts);
        }
        ObjectKind::Spline(s) => {
            let (fa, ba) = if s.closed {
                (&None, &None)
            } else {
                (&s.forward_arrow, &s.backward_arrow)
            };
            let spts = &s.points;
            let _ = write!(out, "3 {}", s.fig_subtype());
            style_common(out, &s.style, w);
            let _ = writeln!(
                out,
                " {} {} {} {}",
                s.style.cap.to_fig(),
                i32::from(fa.is_some()),
                i32::from(ba.is_some()),
                spts.len()
            );
            arrow(out, fa);
            arrow(out, ba);
            points(out, spts);
            let shapes: Vec<f64> = (0..spts.len())
                .map(|k| f(s.shapes.get(k).copied().unwrap_or(0.0), 3).clamp(-1.0, 1.0))
                .collect();
            for chunk in shapes.chunks(8) {
                out.push('\t');
                let line: Vec<String> = chunk.iter().map(|v| format!("{v:.3}")).collect();
                out.push_str(&line.join(" "));
                out.push('\n');
            }
        }
        ObjectKind::Text(t) => {
            let _ = writeln!(
                out,
                "4 {} {} {} {} {} {} {:.4} {} {} {} {} {} {}\\001",
                t.justify.to_fig(),
                w.colors.number(t.color),
                w.depths.get(t.depth),
                t.pen_style,
                t.font.clamp(-1, MAX_FONT),
                // xfig keeps two decimals (`%.2f`); the shortest form of
                // that, so 9.6 is not written 9.600000000000001.
                f((t.size * 100.0).round() / 100.0, 6).max(0.0),
                f(angle(t.angle), 4),
                text_flags(t.flags),
                i(t.height).max(0),
                i(t.length).max(0),
                i(t.origin.x),
                i(t.origin.y),
                escape_text(&t.text)
            );
        }
        ObjectKind::Arc(a) => {
            // Arrows are kept on pie wedges too, as fig2dev reads them.
            let (fa, ba) = (&a.forward_arrow, &a.backward_arrow);
            let _ = write!(out, "5 {}", if a.pie { 2 } else { 1 });
            style_common(out, &a.style, w);
            let _ = writeln!(
                out,
                " {} {} {} {} {:.3} {:.3} {} {} {} {} {} {}",
                a.style.cap.to_fig(),
                i32::from(a.ccw),
                i32::from(fa.is_some()),
                i32::from(ba.is_some()),
                f(a.center.x, 3),
                f(a.center.y, 3),
                i(a.points[0].x),
                i(a.points[0].y),
                i(a.points[1].x),
                i(a.points[1].y),
                i(a.points[2].x),
                i(a.points[2].y)
            );
            arrow(out, fa);
            arrow(out, ba);
        }
        ObjectKind::Compound(c) => {
            let b = o.geometry_bbox();
            let (a, z) = if b.is_empty() {
                (Point::ZERO, Point::ZERO)
            } else {
                (b.min, b.max)
            };
            let _ = writeln!(out, "6 {} {} {} {}", i(a.x), i(a.y), i(z.x), i(z.y));
            for child in rustfig_model::xfig_order(&c.objects) {
                object(out, child, w);
            }
            out.push_str("-6\n");
        }
    }
}

/// What Save as Fig 3.2 changes or leaves out of `doc` (V6): one line per
/// kind of loss, empty when the Fig 3.2 file holds the whole figure.
pub fn fig32_changes(doc: &Document) -> Vec<String> {
    fn walk<'a>(objs: impl Iterator<Item = &'a Object>, f: &mut dyn FnMut(&'a Object)) {
        for o in objs {
            f(o);
            if let ObjectKind::Compound(c) = &o.kind {
                walk(c.objects.iter(), f);
            }
        }
    }
    let (mut widths, mut styles, mut unknown) = (0usize, 0usize, 0usize);
    walk(doc.objects.iter().map(|o| &**o), &mut |o| {
        if o.style().is_some_and(|s| s.thickness.tenths() % 10 != 0) {
            widths += 1;
        }
        if let Some(x) = &o.extras {
            styles += usize::from(x.style.is_some());
            unknown += usize::from(!x.unknown.is_empty());
        }
    });
    let plural = |n: usize, one: &str, many: &str| {
        if n == 1 {
            format!("1 {one}")
        } else {
            format!("{n} {many}")
        }
    };
    let mut out = Vec::new();
    if widths > 0 {
        out.push(format!(
            "{}: line width rounded to whole 1/80 inch",
            plural(widths, "object", "objects")
        ));
    }
    if doc.depths().last().is_some_and(|&d| d > FIG32_MAX_DEPTH) {
        out.push("depths past 999 renumbered into 0–999, in the same order".to_string());
    }
    let merged = crate::fig_colors::FigColorTable::new(doc).merged;
    if merged > 0 {
        out.push(format!(
            "{} past Fig 3.2's 512 took the nearest one",
            plural(merged, "color", "colors")
        ));
    }
    if styles > 0 {
        out.push(format!(
            "{}: named style left out (the look is kept)",
            plural(styles, "object", "objects")
        ));
    }
    let unknown = unknown + doc.unknown_nodes.len();
    if unknown > 0 {
        out.push(format!(
            "{} from a newer RustFig left out",
            plural(unknown, "piece of content", "pieces of content")
        ));
    }
    if !doc.packed_pictures.is_empty() || !doc.packed_fonts.is_empty() {
        out.push("packed pictures and fonts are not in a Fig 3.2 file: pictures must lie next to it".to_string());
    }
    out
}

/// Serialize a document as Fig 3.2.
pub fn write_fig(doc: &Document) -> String {
    let mut out = String::new();
    out.push_str("#FIG 3.2  Produced by RustFig\n#encoding: UTF-8\n");
    let s = &doc.settings;
    out.push_str(match s.orientation {
        Orientation::Landscape => "Landscape\n",
        Orientation::Portrait => "Portrait\n",
    });
    out.push_str(if s.center { "Center\n" } else { "Flush Left\n" });
    out.push_str(match s.units {
        Units::Inches => "Inches\n",
        Units::Metric => "Metric\n",
    });
    let _ = writeln!(out, "{}", s.paper.name());
    let _ = writeln!(out, "{:.2}", f(s.magnification, 2));
    out.push_str(if s.multiple_pages { "Multiple\n" } else { "Single\n" });
    let w = Numbers {
        depths: DepthMap::new(doc),
        colors: FigColorTable::new(doc),
    };
    let _ = writeln!(out, "{}", transparent_number(s.transparent_color, &w.colors));
    if let Some(line) = bounding_box_comment(doc) {
        let _ = writeln!(out, "# {line}");
    }
    comments(&mut out, &doc.comments);
    write_export_on_save(&mut out, doc);
    write_latex_preamble(&mut out, doc);
    for line in w.colors.name_comments() {
        let _ = writeln!(out, "# {line}");
    }
    out.push_str("1200 2\n");
    for c in &w.colors.user {
        let _ = writeln!(out, "0 {} {}", c.number, c.rgb.to_hex());
    }
    // xfig's order: by type, as its object lists are saved (`f_save.c`).
    for o in rustfig_model::xfig_order(&doc.objects) {
        object(&mut out, o, &w);
    }
    out
}

/// The comment line (without `# `) of a figure's own bounding box.
pub(crate) fn bounding_box_comment(doc: &Document) -> Option<String> {
    let b = doc.bounding_box?;
    Some(format!("{BOUNDING_BOX_MARKER} {} {} {} {}", b.x1, b.y1, b.x2, b.y2))
}

/// Take [`Document::bounding_box`] out of a Fig file's whole-figure
/// comments. A line that names the marker but does not hold a box (four
/// integers, width and height not zero) stays a user comment.
pub(crate) fn restore_bounding_box(doc: &mut Document) {
    if doc.bounding_box.is_some() {
        return;
    }
    let prefix = format!("{BOUNDING_BOX_MARKER} ");
    let parse = |rest: &str| -> Option<rustfig_model::BoundingBox> {
        let v: Vec<i32> = rest.split_whitespace().map(|t| t.parse().ok()).collect::<Option<_>>()?;
        let [x1, y1, x2, y2] = v.as_slice() else {
            return None;
        };
        rustfig_model::BoundingBox::new((*x1, *y1), (*x2, *y2))
    };
    let found = doc
        .comments
        .iter()
        .enumerate()
        .find_map(|(i, c)| Some((i, parse(c.strip_prefix(&prefix)?)?)));
    if let Some((i, b)) = found {
        doc.comments.remove(i);
        doc.bounding_box = Some(b);
    }
}

/// The one-line representation of [`Document::export_on_save`]. The JSON is
/// compact and escaped, so it stays on one line; `serde_json` failing to
/// serialize the already-JSON values it holds is impossible, and a missing
/// setting writes nothing.
fn write_export_on_save(out: &mut String, doc: &Document) {
    let Some(setting) = &doc.export_on_save else {
        return;
    };
    if let Ok(json) = serde_json::to_string(setting) {
        let _ = writeln!(out, "# {EXPORT_ON_SAVE_MARKER} {json}");
    }
}

/// Take [`Document::export_on_save`] out of a Fig file's whole-figure
/// comments (which [`rustfig_model`] otherwise keeps as user comments).
/// A comment that names the marker but does not parse is left untouched:
/// it is the user's text, not our setting.
pub(crate) fn restore_export_on_save(doc: &mut Document) {
    if doc.export_on_save.is_some() {
        return;
    }
    let mut kept = Vec::with_capacity(doc.comments.len());
    let prefix = format!("{EXPORT_ON_SAVE_MARKER} ");
    for line in std::mem::take(&mut doc.comments) {
        match line.strip_prefix(&prefix) {
            Some(json) if doc.export_on_save.is_none() => {
                match serde_json::from_str::<rustfig_model::ExportOnSave>(json) {
                    Ok(setting) if !setting.path.is_empty() && !setting.path.contains('\0') => {
                        doc.export_on_save = Some(setting);
                    }
                    _ => kept.push(line),
                }
            }
            _ => kept.push(line),
        }
    }
    doc.comments = kept;
}

fn write_latex_preamble(out: &mut String, doc: &Document) {
    for line in latex_preamble_comments(doc) {
        let _ = writeln!(out, "# {line}");
    }
}

/// The whole-figure comment lines (without `# `) that carry
/// [`Document::latex_preamble`]: written to the file, and handed to
/// fig2dev's drivers with the figure's comments, so an export reads them as
/// fig2dev reads the saved file. Written whenever the preamble is not empty,
/// LaTeX texts or not (decided 2026-12-23: a figure whose LaTeX texts were
/// all deleted lost its own preamble on save).
pub(crate) fn latex_preamble_comments(doc: &Document) -> Vec<String> {
    doc.latex_preamble
        .lines()
        .map(|line| match line.trim_end() {
            "" => LATEX_PREAMBLE_MARKER.to_string(),
            line => format!("{LATEX_PREAMBLE_MARKER} {line}"),
        })
        .collect()
}

/// Take [`Document::latex_preamble`] out of a Fig file's whole-figure
/// comments; the marker lines are not kept as user comments.
pub(crate) fn restore_latex_preamble(doc: &mut Document) {
    if !doc.latex_preamble.is_empty() {
        return;
    }
    let mut preamble: Vec<String> = Vec::new();
    let mut kept = Vec::with_capacity(doc.comments.len());
    for entry in std::mem::take(&mut doc.comments) {
        let mut rest = Vec::new();
        for line in entry.split('\n') {
            match line.strip_prefix(LATEX_PREAMBLE_MARKER) {
                Some("") => preamble.push(String::new()),
                Some(l) => match l.strip_prefix(' ') {
                    Some(l) => preamble.push(l.to_string()),
                    None => rest.push(line),
                },
                None => rest.push(line),
            }
        }
        if !rest.is_empty() {
            kept.push(rest.join("\n"));
        }
    }
    doc.latex_preamble = preamble.join("\n").trim_end().to_string();
    doc.comments = kept;
}
