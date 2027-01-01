//! Fill region (V16 step 7b, modes.md A8) and paths (fig4.md `path`): the
//! area around a point enclosed by the visible lines and curves becomes a
//! filled object without a pen, just behind the objects that bound it. An
//! area with islands becomes a path (its holes kept by the even-odd rule);
//! one without, a polygon. The right button fills between two curves.

use super::shape::{added, style_from};
use super::{opt_bool, opt_num, opt_str, param, CmdResult, Command};
use crate::{Engine, EngineError};
use rustfig_geom::{region_at, Outline, Point, RegionError};
use rustfig_model::{flatten_object, LineWidth, Object, ObjectKind, Path, PolyKind, Polyline, Subpath};
use serde_json::Value;

/// The fill of a hatched region when the indicator's fill is not a
/// pattern: xfig's 45° lines (Fig fill 44).
pub const HATCH_FILL: i32 = 44;
/// The most subpaths of a path.
pub const MAX_SUBPATHS: usize = 10_000;

pub(super) fn commands() -> Vec<Command> {
    vec![
        Command {
            id: "shape.fill_region",
            label: "Fill region",
            menu: "",
            shortcut: "",
            params: "{\"x\", \"y\": a point inside the area (Fig units), \"hatch\"?: bool (the indicator's fill pattern, or 45° lines when its fill is none or a shade, in the pen color), \"gap\"?: Fig units (ends of lines this close to another line count as touching it; default 0)}  — fill the area around the point that the visible lines and curves enclose: a filled object without a pen (the indicator's fill; full fill color when it is none), one depth behind the objects that bound it; islands inside the area stay holes (a path, even-odd; without islands a polygon). Fill region mode's left (hatch: middle) button. Returns {\"id\"}",
            mutates: true,
            enabled: super::has_objects,
            run: fill_region,
        },
        Command {
            id: "shape.fill_between",
            label: "Fill between curves",
            menu: "",
            shortcut: "",
            params: "{\"first\", \"second\": top-level object ids, \"x1\", \"y1\", \"x2\", \"y2\": a point on each (it chooses the curve inside a group, and the edge of a closed object: a plot's frame or a box), \"hatch\"?: bool}  — fill the area between two curves over the x range they share (a curve and an axis line or frame edge: the area under the curve), as shape.fill_region fills: no pen, one depth behind both. Fill region mode's right button. Returns {\"id\"}",
            mutates: true,
            enabled: super::has_objects,
            run: fill_between,
        },
        Command {
            id: "shape.path",
            label: "Add path",
            menu: "",
            shortcut: "",
            params: "{\"subpaths\": [[[x, y], …], …] (each a closed piece of at least 3 points), \"fill_rule\"?: even-odd|nonzero (default even-odd)} + style  — an area with holes: the pieces filled together by the rule. Returns {\"id\"}",
            mutates: true,
            enabled: super::always,
            run: path,
        },
    ]
}

fn fill_region(e: &mut Engine, p: &Value) -> CmdResult {
    let at = Point::new(super::num(p, "x")?, super::num(p, "y")?);
    let hatch = opt_bool(p, "hatch")?.unwrap_or(false);
    let gap = match opt_num(p, "gap")? {
        Some(g) if (0.0..=12_000.0).contains(&g) => g,
        Some(_) => return Err(EngineError::bad_params("gap is 0 to 12000 Fig units")),
        None => 0.0,
    };
    // Every visible leaf's outline, tagged by its index in `depths`.
    let mut outlines = Vec::new();
    let mut depths = Vec::new();
    fn leaves<'a>(o: &'a Object, out: &mut Vec<&'a Object>) {
        match &o.kind {
            ObjectKind::Compound(c) => c.objects.iter().for_each(|m| leaves(m, out)),
            ObjectKind::Text(_) => {}
            _ => out.push(o),
        }
    }
    let mut all = Vec::new();
    for o in &e.doc().objects {
        leaves(o, &mut all);
    }
    for o in all {
        if !e.is_visible(o) {
            continue;
        }
        let tag = depths.len();
        depths.push(o.depth());
        for f in flatten_object(o) {
            outlines.push(Outline {
                pts: f.pts,
                closed: f.closed,
                tag,
            });
        }
    }
    let region = region_at(&outlines, at, gap).map_err(|err| {
        EngineError::bad_params(match err {
            RegionError::Open => "No enclosed area here: click inside lines or curves that close around it.",
            RegionError::TooMany => "Too many lines to find the area.",
        })
    })?;
    let mut style = region_style(e, hatch);
    let behind = region.tags.iter().filter_map(|t| depths.get(*t)).max().copied();
    style.depth = behind.map_or(style.depth, |d| (d + 1).min(rustfig_model::MAX_DEPTH));
    let kind = if region.holes.is_empty() {
        ObjectKind::Polyline(Polyline::new(PolyKind::Polygon, style, region.outer))
    } else {
        let subpaths = std::iter::once(region.outer)
            .chain(region.holes)
            .map(|points| Subpath { points, closed: true })
            .collect();
        ObjectKind::Path(Path {
            style,
            subpaths,
            even_odd: true,
        })
    };
    added(e, Object::new(kind))
}

/// The leaf of `o` (a member of a group at any level, texts left out)
/// nearest to `at`.
fn leaf_at(o: &Object, at: Point) -> Option<&Object> {
    match &o.kind {
        ObjectKind::Compound(c) => c
            .objects
            .iter()
            .filter_map(|m| leaf_at(m, at))
            .min_by(|a, b| a.distance(at).total_cmp(&b.distance(at))),
        ObjectKind::Text(_) => None,
        _ => Some(o),
    }
}

/// The curve of `o` clicked at `at`: an open outline as it is; of a closed
/// one the edge nearest the click (a frame's bottom, an axis box's side).
fn curve_at(o: &Object, at: Point) -> Option<Vec<Point>> {
    let leaf = leaf_at(o, at)?;
    let mut best: Option<(f64, Vec<Point>)> = None;
    for f in flatten_object(leaf) {
        if f.closed {
            let n = f.pts.len();
            for i in 0..n {
                let (Some(a), Some(b)) = (f.pts.get(i), f.pts.get((i + 1) % n)) else {
                    continue;
                };
                let d = rustfig_geom::dist_to_segment(at, *a, *b);
                if best.as_ref().is_none_or(|x| d < x.0) {
                    best = Some((d, vec![*a, *b]));
                }
            }
        } else if f.pts.len() >= 2 {
            let d = rustfig_geom::dist_to_polyline(at, &f.pts, false);
            if best.as_ref().is_none_or(|x| d < x.0) {
                best = Some((d, f.pts));
            }
        }
    }
    best.map(|b| b.1)
}

/// The part of `pts` with x from `x0` to `x1`, cut where it crosses those
/// bounds, running toward growing x.
fn clip_x(pts: &[Point], x0: f64, x1: f64) -> Vec<Point> {
    let mut v: Vec<Point> = pts.to_vec();
    if let (Some(a), Some(b)) = (v.first(), v.last()) {
        if a.x > b.x {
            v.reverse();
        }
    }
    let inside = |p: &Point| p.x >= x0 && p.x <= x1;
    let mut out = Vec::new();
    for (i, p) in v.iter().enumerate() {
        if i > 0 {
            if let Some(q) = v.get(i - 1) {
                // Where the segment q-p crosses a bound, in its order.
                let mut cuts: Vec<f64> = [x0, x1]
                    .iter()
                    .filter(|&&x| (q.x - x) * (p.x - x) < 0.0)
                    .map(|&x| (x - q.x) / (p.x - q.x))
                    .collect();
                cuts.sort_by(f64::total_cmp);
                out.extend(cuts.into_iter().map(|t| q.lerp(*p, t)));
            }
        }
        if inside(p) {
            out.push(*p);
        }
    }
    out
}

fn fill_between(e: &mut Engine, p: &Value) -> CmdResult {
    let bad = |m: &str| EngineError::bad_params(m);
    let a = super::chop::object(e, super::chop::id_param(p, "first")?)?;
    let b = super::chop::object(e, super::chop::id_param(p, "second")?)?;
    let pa = Point::new(super::num(p, "x1")?, super::num(p, "y1")?);
    let pb = Point::new(super::num(p, "x2")?, super::num(p, "y2")?);
    let hatch = opt_bool(p, "hatch")?.unwrap_or(false);
    let (Some(ca), Some(cb)) = (curve_at(&a, pa), curve_at(&b, pb)) else {
        return Err(bad("click two lines or curves"));
    };
    let span = |c: &[Point]| {
        c.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), q| {
            (lo.min(q.x), hi.max(q.x))
        })
    };
    let ((a0, a1), (b0, b1)) = (span(&ca), span(&cb));
    let (x0, x1) = (a0.max(b0), a1.min(b1));
    if (x1 - x0).is_nan() || x1 - x0 <= 0.5 {
        return Err(bad("The two curves share no x range."));
    }
    let mut pts = clip_x(&ca, x0, x1);
    let mut back = clip_x(&cb, x0, x1);
    back.reverse();
    pts.extend(back);
    pts.dedup_by(|q, r| q.dist(*r) < 1e-6);
    if pts.len() < 3 || rustfig_geom::polygon_area(&pts) < 1.0 {
        return Err(bad("The two curves enclose no area there."));
    }
    let mut style = region_style(e, hatch);
    let depth = [a.depth(), b.depth()].into_iter().max().unwrap_or(style.depth);
    style.depth = (depth + 1).min(rustfig_model::MAX_DEPTH);
    added(
        e,
        Object::new(ObjectKind::Polyline(Polyline::new(PolyKind::Polygon, style, pts))),
    )
}

/// A region's look: no pen; the indicator's fill (full fill color when it
/// is none) or, hatched, its pattern (45° lines when it is not one).
fn region_style(e: &Engine, hatch: bool) -> rustfig_model::Style {
    let mut style = e.indicator.style();
    style.thickness = LineWidth::ZERO;
    if hatch {
        if style.area_fill < 41 {
            style.area_fill = HATCH_FILL;
        }
    } else if style.area_fill < 0 {
        style.area_fill = 20;
    }
    style
}

fn path(e: &mut Engine, p: &Value) -> CmdResult {
    let bad = |m: &str| EngineError::bad_params(m);
    let Some(Value::Array(list)) = param(p, "subpaths") else {
        return Err(bad("subpaths is a list of point lists"));
    };
    if list.len() > MAX_SUBPATHS {
        return Err(bad(&format!("at most {MAX_SUBPATHS} subpaths")));
    }
    let mut subpaths = Vec::new();
    let mut total = 0usize;
    for s in list {
        let Value::Array(a) = s else {
            return Err(bad("each subpath is a list of [x, y] points"));
        };
        total += a.len();
        if total > super::MAX_PARAM_POINTS {
            return Err(bad("too many points"));
        }
        let pts: Vec<Point> = a.iter().map(super::point_value).collect::<Result<_, _>>()?;
        if pts.len() < 3 {
            return Err(bad("each subpath needs at least 3 points"));
        }
        subpaths.push(Subpath {
            points: pts,
            closed: true,
        });
    }
    if subpaths.is_empty() {
        return Err(bad("a path needs a subpath"));
    }
    let even_odd = match opt_str(p, "fill_rule")? {
        None | Some("even-odd") | Some("evenodd") => true,
        Some("nonzero") => false,
        Some(o) => return Err(bad(&format!("fill_rule {o:?}: even-odd or nonzero"))),
    };
    let style = style_from(e, p)?;
    added(
        e,
        Object::new(ObjectKind::Path(Path {
            style,
            subpaths,
            even_odd,
        })),
    )
}
