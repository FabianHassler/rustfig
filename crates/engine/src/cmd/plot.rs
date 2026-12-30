//! Plot a curve (plan E12): `plot.add` draws a function, a parametric curve
//! or data from a file as one compound of polylines with axes; the plot's
//! parameters stay in the compound's comment, so `plot.update` and the
//! dialog (`plot.edit`) redraw it. The geometry is in [`crate::plot`].

use super::{always, num_or, opt_str, CmdResult, Command};
use crate::plot::{self, PlotLook, PlotMode, PlotSpec};
use crate::{Engine, EngineError, UiRequest};
use rustfig_geom::{Point, Rect};
use rustfig_model::{Object, ObjectId, ObjectKind};
use serde_json::{json, Value};
use std::sync::Arc;

/// Default frame of a new plot, Fig units (4 by 2.5 inches).
pub const DEFAULT_W: f64 = 4800.0;
pub const DEFAULT_H: f64 = 3000.0;

pub(super) fn commands() -> Vec<Command> {
    vec![
        Command {
            id: "plot.panel",
            label: "Plot curve...",
            menu: "Tools",
            shortcut: "Ctrl+Shift+P",
            params: "{}  — open the Plot dialog for a new plot at the origin (the Plot mode button places it where you drag)",
            mutates: false,
            enabled: always,
            run: |e, _| {
                e.request(UiRequest::PlotDialog { rect: None, edit: None });
                Ok(json!({"requested": true}))
            },
        },
        Command {
            id: "plot.edit",
            label: "Edit plot...",
            menu: "Tools",
            shortcut: "",
            params: "{\"id\"?: plot compound (default: the selected one)}  — open the Plot dialog on an existing plot (Edit mode's left button on a plot does the same)",
            mutates: false,
            enabled: always,
            run: edit,
        },
        Command {
            id: "plot.get",
            label: "Get plot parameters",
            menu: "",
            shortcut: "",
            params: "{\"id\"?}  — the parameters kept in a plot's comment: {\"id\", \"spec\": {…}, \"frame\": [x0, y0, x1, y1]}",
            mutates: false,
            enabled: always,
            run: get,
        },
        Command {
            id: "plot.add",
            label: "Add plot",
            menu: "",
            shortcut: "",
            params: "{\"x\"?: 0, \"y\"?: 0, \"width\"?: 4800, \"height\"?: 3000 (the frame, Fig units), plus the plot's parameters}  — draw a plot as one compound; returns {id, curves, points, markers, bars (bars, stems and error bar lines), warnings} (a curve outside the ranges: curves 0 and a warning; a curve leaving the y range is cut at the window). Parameters: mode \"function\" (y = f(x): \"expr\"; empty: only frame, ticks and labels, with xmin..ymax given) | \"parametric\" (\"xt\", \"yt\" in t; \"tmin\", \"tmax\") | \"data\" (\"file\" and 1-based columns \"xcol\" (0: row number), \"ycol\"; \"data\": the text itself instead of the file), \"xmin\" \"xmax\" \"ymin\" \"ymax\" (null: fit), \"samples\" (400, refined where the curve bends; no line across poles), \"frame\" (true: the box), \"xticks\" and \"yticks\" ({\"ticks\": true (marks), \"numbers\": true, \"manual\", \"first\", \"step\", \"count\", \"minor\", \"length\", \"dir\": in|out|both, \"format\", \"decimals\", \"scale\": power of ten the numbers are divided by (x10^n at the axis end; not on log axes), \"comma\": decimal comma, \"labels\": [[value, \"text\"]...] (own labels and categories: the ticks stand at these values, the texts as typed), \"rotate\": degrees counterclockwise}; ticks sit on the frame's edges even when the box is off), \"axes\": \"frame\" (ticks and numbers on the box's edges) | \"origin\" (axes crossing at (0, 0) or the nearest edge of the range, arrows and axis labels at the tips, ticks and numbers on one side; no box) | \"none\" (curves only; the old false turns frame, ticks and numbers off), \"axis_arrows\" (true: arrowheads of origin axes), \"grid\" (with \"grid_minor\": lines at the minor ticks too, \"grid_style\": dotted|dashed|solid for the major lines), \"log_x\", \"log_y\", \"xlabel\", \"ylabel\", \"latex\" (the axis labels are LaTeX text with the TeX flag), \"latex_numbers\" (the tick numbers too, in math mode: $-1.5$, $10^{3}$; both for all-LaTeX text). Expressions: + - * / ^, parentheses, pi, e, sin cos tan asin acos atan sinh cosh tanh exp ln log log10 log2 sqrt abs floor ceil sign heaviside gamma lgamma erf erfc j0 j1 y0 y1 i0 i1 k0 k1, atan2 min max pow(a,b) jn(n,x) yn(n,x) in(n,x) kn(n,x); several curves: \"curves\": [{the curve's source as above: \"expr\" | \"xt\", \"yt\", \"tmin\", \"tmax\" | \"file\", \"xcol\", \"ycol\" | \"data\" (text) | \"points\": [[x, y]...]; \"mode\"? (default from the source; also \"polar\" (\"expr\" = r in t or theta, tmin/tmax), \"implicit\" (\"expr\" = f(x,y) or an equation \"x^2+y^2=1\", marching squares over the ranges, default -10..10, \"samples\" cells per axis up to 300), \"derivative\"/\"integral\" (\"of\": number from 1 of an earlier curve), \"field\" (\"xt\", \"yt\" = P and Q in x, y; \"starts\": [[x, y]...] up to 60, \"field_steps\" each way (400), \"field_step\" length (1/100 of the window diagonal); RK4, linear axes)), \"samples\", \"pen_color\", \"thickness\", \"line\" (a line style or \"none\": markers only), \"style_val\", \"marker\": none|circle|square|triangle|diamond|cross|plus (at the data points or the samples), \"marker_size\" (Fig units, 75), \"marker_fill\" (true), \"fill\": {\"curve\": n (fill between this curve and curve n, from 1) | \"y\": baseline value (default 0, {} fills to the x axis), \"color\" (default the curve's), \"density\" (0-40, 20 full color)} (a polygon without outline behind the curves), \"style\": line|bar|stem (bars and stems rise from \"baseline\" (0); \"bar_width\": fraction of the x spacing (0.8); several bar curves stand side by side), \"yerr\": [error per point, or one for all] (data curves; kept in the figure) or \"yerr_col\" (column of \"file\" or \"data\"), \"err_cap\" (cap width in Fig units, 60)}] (at most 50; the ranges fit them all; inline data and points are kept in the figure, up to 20000 points, so plot.update redraws without them); a relative \"file\" is read from the figure's folder (as pictures; from the working directory when it is not there or the figure is not saved); \"depth\" (all parts), \"pen_color\", \"thickness\", \"line\", \"style_val\" (the curves' style where a curve sets none; colors as in shape.*: names of the figure's colors, built-in names, #rrggbb, #rgb, X11 names), \"font_size\" (points, 6-72: the axis labels, the numbers 80% of it); the font comes from the indicator, and so do the font size, depth and style when not given; \"first\", \"step\" or \"count\" in the ticks make them manual unless \"manual\" is given",
            mutates: true,
            enabled: always,
            run: add,
        },
        Command {
            id: "plot.from_axes",
            label: "Axes to plot",
            menu: "",
            shortcut: "",
            params: "{\"id\": axes made by Axes mode (corner or crossing, not turned; not 3D)}  — turn the axes into an empty plot with the same frame: origin axes with the same arrowheads, labels, line, depth and label size; their ticks become the plot's (one unit per tick spacing; axes without ticks: one unit per inch or cm, no ticks). The object keeps its id; one undo step. Edit the plot afterwards to add curves. Returns {\"id\"}",
            mutates: true,
            enabled: always,
            run: from_axes,
        },
        Command {
            id: "plot.update",
            label: "Redraw plot",
            menu: "",
            shortcut: "",
            params: "{\"id\"?: plot compound (default: the selected one), \"x\"?, \"y\"?, \"width\"?, \"height\"? or \"rect\"?: [x0, y0, x1, y1] (move or resize the frame; the tick labels keep their size), \"replace_curves\"?: bool, any of the plot parameters of plot.add to change}  — redraw the plot in its present frame (where the user moved or scaled it) with the changed parameters; what is not given stays: objects such as \"xticks\" merge key by key, \"curves\" merge by position (a curve keeps the style it does not set, and its source unless it gives a new one; the list is as long as the given one; \"replace_curves\": true takes the given list as it is); returns {id, curves, points, markers, bars, warnings}",
            mutates: true,
            enabled: always,
            run: update,
        },
    ]
}

fn look(e: &Engine) -> PlotLook {
    let i = &e.indicator;
    PlotLook {
        curve: i.style(),
        figure_colors: e.doc().colors.clone(),
        text_color: i.pen_color,
        font: i.font,
        font_size: i.font_size,
        postscript: i.postscript,
        grid_gap: i.dot_gap.clamp(1.0, 100.0),
    }
}

/// The plot compound `id` names (default the selected one).
fn which(e: &Engine, p: &Value) -> Result<ObjectId, EngineError> {
    let id = match super::param(p, "id") {
        None | Some(Value::Null) => match e.selection() {
            [one] => *one,
            _ => return Err(EngineError::bad_params("select one plot or give its \"id\"")),
        },
        Some(v) => ObjectId(
            v.as_u64()
                .ok_or_else(|| EngineError::bad_params("\"id\" must be an object id"))?,
        ),
    };
    match e.doc().get(id) {
        Some(o) if is_plot(o) => Ok(id),
        Some(_) => Err(EngineError::bad_params(format!("object {} is not a plot", id.0))),
        None => Err(EngineError::bad_params(format!("no object {}", id.0))),
    }
}

/// The folder a relative data file is read from: the figure's, as for
/// pictures (`None` for a figure not saved yet: the working directory).
fn data_dir(e: &Engine) -> Option<std::path::PathBuf> {
    e.path()
        .and_then(|p| std::path::Path::new(p).parent())
        .map(std::path::Path::to_path_buf)
}

/// The listed curves with the text of their data files read (the file is
/// read again at every redraw; its points are not kept in the figure).
fn read_curve_files(e: &Engine, spec: &mut PlotSpec) -> Result<(), EngineError> {
    let dir = data_dir(e);
    for c in spec.curves.iter_mut() {
        if c.mode() == PlotMode::Data && c.points.is_empty() && c.data.is_empty() && !c.file.trim().is_empty() {
            c.data = read_file(&c.file, dir.as_deref())?;
        }
    }
    Ok(())
}

/// The text of the data file (data mode only): the `data` parameter, or the
/// file, up to [`plot::MAX_DATA_BYTES`].
fn data_text(e: &Engine, spec: &PlotSpec, p: &Value) -> Result<Option<String>, EngineError> {
    if spec.mode != PlotMode::Data || !spec.curves.is_empty() {
        return Ok(None);
    }
    if let Some(t) = opt_str(p, "data")? {
        if t.len() as u64 > plot::MAX_DATA_BYTES {
            return Err(EngineError::bad_params("the data is too large"));
        }
        return Ok(Some(t.to_string()));
    }
    if spec.file.trim().is_empty() {
        return Err(EngineError::bad_params("give a data \"file\" (or the \"data\" text)"));
    }
    read_file(&spec.file, data_dir(e).as_deref()).map(Some)
}

/// Data file `file`: a relative path is taken from the figure's folder
/// `dir`, as pictures are; when it is not there, from the working
/// directory (scripts written before plot files followed the figure).
#[cfg(not(target_arch = "wasm32"))]
fn read_file(file: &str, dir: Option<&std::path::Path>) -> Result<String, EngineError> {
    use std::io::Read;
    let given = std::path::Path::new(file.trim());
    let beside = crate::import::resolve(file.trim(), dir);
    let path = if beside.exists() || !given.exists() {
        beside.as_path()
    } else {
        given
    };
    // Only a regular file: opening a FIFO waits for a writer forever, a
    // device (/dev/zero) never ends.
    let meta = std::fs::metadata(path).map_err(|e| EngineError::io(format!("{}: {e}", path.display())))?;
    if !meta.is_file() {
        return Err(EngineError::io(format!("{}: not a regular file", path.display())));
    }
    let f = std::fs::File::open(path).map_err(|e| EngineError::io(format!("{}: {e}", path.display())))?;
    let mut buf = Vec::new();
    // One byte more than the cap tells a file that is too large.
    f.take(plot::MAX_DATA_BYTES + 1)
        .read_to_end(&mut buf)
        .map_err(|e| EngineError::io(format!("{}: {e}", path.display())))?;
    if buf.len() as u64 > plot::MAX_DATA_BYTES {
        return Err(EngineError::bad_params(format!(
            "{} is larger than {} MB",
            path.display(),
            plot::MAX_DATA_BYTES / (1024 * 1024)
        )));
    }
    Ok(String::from_utf8_lossy(&buf).into_owned())
}

#[cfg(target_arch = "wasm32")]
fn read_file(_: &str, _: Option<&std::path::Path>) -> Result<String, EngineError> {
    Err(EngineError::bad_params(
        "reading a data file is not available on the web: give the text as \"data\"",
    ))
}

fn bad(m: String) -> EngineError {
    EngineError::bad_params(m)
}

/// Notes the plot's parameters as read (serde reads them, not [`super::param`]).
fn read_spec_keys(p: &Value) {
    if let Ok(Value::Object(m)) = serde_json::to_value(PlotSpec::default()) {
        for k in m.keys().map(String::as_str).chain(["axes", "data"]) {
            let _ = super::param(p, k);
        }
    }
}

/// A color given as the shape commands take it, as the text the plot keeps:
/// its name, or `#rrggbb`.
fn color_number(e: &mut Engine, v: &mut Value) -> Result<(), EngineError> {
    if !v.is_null() {
        if let Some(c) = super::shape::color_param(e, &json!({ "c": v.clone() }), "c")? {
            *v = json!(e.doc().color_name(c));
        }
    }
    Ok(())
}

/// The given parameters as the plot spec reads them: colors become their
/// names (or `#rrggbb`), and ticks given a `first`, `step` or `count` without `manual`
/// are manual.
fn given(e: &mut Engine, p: &Value) -> Result<Value, EngineError> {
    let mut p = p.clone();
    let Some(m) = p.as_object_mut() else { return Ok(p) };
    if let Some(v) = m.get_mut("pen_color") {
        color_number(e, v)?;
    }
    if let Some(Value::Array(curves)) = m.get_mut("curves") {
        for c in curves.iter_mut().filter_map(Value::as_object_mut) {
            if let Some(v) = c.get_mut("pen_color") {
                color_number(e, v)?;
            }
            if let Some(v) = c
                .get_mut("fill")
                .and_then(Value::as_object_mut)
                .and_then(|f| f.get_mut("color"))
            {
                color_number(e, v)?;
            }
        }
    }
    for axis in ["xticks", "yticks"] {
        if let Some(t) = m.get_mut(axis).and_then(Value::as_object_mut) {
            let set = ["first", "step", "count"]
                .iter()
                .any(|k| t.get(*k).is_some_and(|v| !v.is_null()));
            if set && !t.contains_key("manual") {
                t.insert("manual".into(), Value::Bool(true));
            }
        }
    }
    Ok(p)
}

fn add(e: &mut Engine, p: &Value) -> CmdResult {
    read_spec_keys(p);
    let p = &given(e, p)?;
    let mut spec = PlotSpec::from_value(p).map_err(bad)?;
    spec.rect = None;
    let (x, y) = (num_or(p, "x", 0.0)?, num_or(p, "y", 0.0)?);
    let (w, h) = (num_or(p, "width", DEFAULT_W)?, num_or(p, "height", DEFAULT_H)?);
    let rect = Rect::new(Point::new(x, y), Point::new(x + w, y + h));
    read_curve_files(e, &mut spec)?;
    let data = data_text(e, &spec, p)?;
    let mut built = plot::build(&spec, rect, data.as_deref(), &look(e)).map_err(bad)?;
    built.warnings.extend(unknown_curve_keys(p));
    let id = e.add_object(built.object);
    e.set_selection(vec![id]);
    Ok(
        json!({"id": id.0, "curves": built.curves, "points": built.points, "markers": built.markers, "bars": built.bars, "warnings": built.warnings}),
    )
}

fn update(e: &mut Engine, p: &Value) -> CmdResult {
    read_spec_keys(p);
    let p = &given(e, p)?;
    let id = which(e, p)?;
    let (old, frame) = {
        let o = e
            .doc()
            .get(id)
            .ok_or_else(|| EngineError::bad_params("the plot is gone"))?;
        let spec = PlotSpec::of_object(o).ok_or_else(|| EngineError::bad_params("not a plot"))?;
        let frame = plot::frame_of(o, &spec).ok_or_else(|| EngineError::bad_params("the plot has lost its frame"))?;
        (spec, frame)
    };
    let frame = moved_frame(frame, p)?;
    // The changed parameters over the kept ones.
    let mut merged = serde_json::to_value(&old).map_err(|e| EngineError::internal(e.to_string()))?;
    let replace = super::opt_bool(p, "replace_curves")?.unwrap_or(false);
    if let (Some(m), Some(given)) = (merged.as_object_mut(), p.as_object()) {
        for (k, v) in given {
            match k.as_str() {
                "id" | "data" | "rect" | "x" | "y" | "width" | "height" | "replace_curves" => {}
                "curves" if !replace => {
                    let kept = m.remove("curves").unwrap_or(Value::Null);
                    m.insert(k.clone(), merge_curves(kept, v));
                }
                _ => match m.get_mut(k) {
                    Some(slot) => merge_value(slot, v),
                    None => {
                        m.insert(k.clone(), v.clone());
                    }
                },
            }
        }
    }
    let mut spec = PlotSpec::from_value(&merged).map_err(bad)?;
    read_curve_files(e, &mut spec)?;
    let data = data_text(e, &spec, p)?;
    let mut built = plot::build(&spec, frame, data.as_deref(), &look(e)).map_err(bad)?;
    built.warnings.extend(unknown_curve_keys(p));
    let mut obj = built.object;
    let doc = e.doc_mut();
    let idx = doc
        .index_of(id)
        .ok_or_else(|| EngineError::bad_params("the plot is gone"))?;
    // Only the generated parts are replaced: what the user added to the
    // plot (in an open compound) and left unmarked stays, and so do other
    // comments of the compound.
    if let Some(Object {
        kind: ObjectKind::Compound(old),
        comments,
        ..
    }) = doc.objects.get(idx).map(|o| &**o)
    {
        if let ObjectKind::Compound(new) = &mut obj.kind {
            new.objects
                .extend(old.objects.iter().filter(|m| !plot::is_part(m)).cloned());
        }
        obj.comments.extend(
            comments
                .iter()
                .filter(|c| {
                    let c = c.trim_start();
                    !c.starts_with(plot::PLOT_COMMENT)
                        && !c.starts_with(plot::POINTS_COMMENT)
                        && !c.starts_with(plot::YERR_COMMENT)
                })
                .cloned(),
        );
    }
    doc.reassign_ids(&mut obj);
    obj.id = id;
    if let Some(slot) = doc.objects.get_mut(idx) {
        *slot = Arc::new(obj);
    }
    Ok(
        json!({"id": id.0, "curves": built.curves, "points": built.points, "markers": built.markers, "bars": built.bars, "warnings": built.warnings}),
    )
}

/// The plot's frame moved or resized by `x`, `y` (the top left corner),
/// `width`, `height` or `rect` ([x0, y0, x1, y1]); the rest stays.
fn moved_frame(frame: Rect, p: &Value) -> Result<Rect, EngineError> {
    let (mut x, mut y) = (frame.min.x, frame.min.y);
    let (mut w, mut h) = (frame.max.x - frame.min.x, frame.max.y - frame.min.y);
    if let Some(r) = super::param(p, "rect").filter(|v| !v.is_null()) {
        let v: Vec<f64> = r
            .as_array()
            .map(|a| a.iter().filter_map(Value::as_f64).collect())
            .unwrap_or_default();
        match v.as_slice() {
            [x0, y0, x1, y1] => {
                (x, y) = (x0.min(*x1), y0.min(*y1));
                (w, h) = ((x1 - x0).abs(), (y1 - y0).abs());
            }
            _ => return Err(EngineError::bad_params("\"rect\" must be [x0, y0, x1, y1]")),
        }
    }
    x = num_or(p, "x", x)?;
    y = num_or(p, "y", y)?;
    w = num_or(p, "width", w)?;
    h = num_or(p, "height", h)?;
    if ![x, y, w, h].iter().all(|v| v.is_finite() && v.abs() <= 1e7) {
        return Err(EngineError::bad_params("the plot's frame must be finite numbers"));
    }
    Ok(Rect::new(Point::new(x, y), Point::new(x + w, y + h)))
}

/// `given` merged into `slot`: objects key by key (so `{"xticks":
/// {"step": 1}}` keeps the other tick settings), anything else replaced.
fn merge_value(slot: &mut Value, given: &Value) {
    match (slot, given) {
        (Value::Object(s), Value::Object(g)) => {
            for (k, v) in g {
                match s.get_mut(k) {
                    Some(old) => merge_value(old, v),
                    None => {
                        s.insert(k.clone(), v.clone());
                    }
                }
            }
        }
        (slot, given) => *slot = given.clone(),
    }
}

/// The keys that name where a curve's points come from: a curve given
/// with one of them takes none of the kept curve's.
const CURVE_SOURCE: &[&str] = &[
    "mode", "expr", "xt", "yt", "tmin", "tmax", "file", "xcol", "ycol", "data", "points", "yerr", "yerr_col", "of",
    "starts",
];

/// The given curves over the kept ones, by position: a curve keeps the
/// style it does not change (and its source, unless a new one is given);
/// the list is as long as the given one.
fn merge_curves(kept: Value, given: &Value) -> Value {
    let Value::Array(given) = given else {
        return given.clone();
    };
    let kept = match kept {
        Value::Array(k) => k,
        _ => Vec::new(),
    };
    let out = given
        .iter()
        .enumerate()
        .map(|(i, g)| match (kept.get(i), g) {
            (Some(Value::Object(old)), Value::Object(new)) => {
                let mut base = old.clone();
                if new.keys().any(|k| CURVE_SOURCE.contains(&k.as_str())) {
                    base.retain(|k, _| !CURVE_SOURCE.contains(&k.as_str()));
                }
                let mut base = Value::Object(base);
                merge_value(&mut base, g);
                base
            }
            _ => g.clone(),
        })
        .collect();
    Value::Array(out)
}

/// Warnings for keys of the given curves that no curve has.
fn unknown_curve_keys(p: &Value) -> Vec<String> {
    let Some(Value::Array(curves)) = p.get("curves") else {
        return Vec::new();
    };
    let Ok(Value::Object(known)) = serde_json::to_value(plot::CurveSpec::default()) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for (i, c) in curves.iter().enumerate() {
        if let Value::Object(c) = c {
            for k in c.keys().filter(|k| !known.contains_key(*k) && k.as_str() != "data") {
                if out.len() < 20 {
                    out.push(format!("curve {}: unknown parameter {k:?} ignored", i + 1));
                }
            }
        }
    }
    out
}

fn get(e: &mut Engine, p: &Value) -> CmdResult {
    let id = which(e, p)?;
    let o = e
        .doc()
        .get(id)
        .ok_or_else(|| EngineError::bad_params("the plot is gone"))?;
    let spec = PlotSpec::of_object(o).ok_or_else(|| EngineError::bad_params("not a plot"))?;
    let frame = plot::frame_of(o, &spec).map(|r| [r.min.x, r.min.y, r.max.x, r.max.y]);
    Ok(json!({"id": id.0, "spec": spec, "frame": frame}))
}

fn edit(e: &mut Engine, p: &Value) -> CmdResult {
    let id = which(e, p)?;
    e.request(UiRequest::PlotDialog {
        rect: None,
        edit: Some(id),
    });
    Ok(json!({"requested": true, "id": id.0}))
}

/// Whether the object is a plot made by `plot.add`.
pub fn is_plot(o: &rustfig_model::Object) -> bool {
    matches!(o.kind, ObjectKind::Compound(_)) && PlotSpec::of_object(o).is_some()
}

/// The empty plot that axes become (`plot.from_axes`): its parameters and
/// frame, or why they cannot.
pub(crate) fn axes_plot(e: &Engine, o: &Object) -> Result<(Value, Rect), String> {
    use rustfig_model::annotation::{Annotation, AxesKind};
    let Some(Annotation::Axes {
        kind,
        axes,
        labels,
        label_size,
        arrow,
        ticks,
    }) = o.extras.as_ref().and_then(|x| x.annotation.as_ref())
    else {
        return Err("not axes made by Axes mode".into());
    };
    if *kind == AxesKind::ThreeD {
        return Err("3D axes cannot become a plot".into());
    }
    let (Some(&(xa, xb)), Some(&(ya, yb))) = (axes.first(), axes.get(1)) else {
        return Err("a plot needs both an x and a y axis".into());
    };
    if (xa.y - xb.y).abs() > 1.0 || (ya.x - yb.x).abs() > 1.0 {
        return Err("turned axes cannot become a plot".into());
    }
    let unit = match ticks {
        Some(t) => t.spacing,
        None => match e.doc().settings.units {
            rustfig_model::Units::Inches => rustfig_geom::FIG_PER_INCH,
            rustfig_model::Units::Metric => rustfig_geom::FIG_PER_CM,
        },
    };
    if !(unit.is_finite() && unit > 0.0) {
        return Err("the axes have no scale".into());
    }
    let (x0, x1) = (xa.x.min(xb.x), xa.x.max(xb.x));
    let (y0, y1) = (ya.y.min(yb.y), ya.y.max(yb.y));
    // Where the axes cross, in Fig units: the origin of the plot.
    let (ox, oy) = (ya.x, xa.y);
    if !(x1 - x0 >= 1.0 && y1 - y0 >= 1.0) {
        return Err("an axis has no length".into());
    }
    let r = |v: f64| (v * 1e6).round() / 1e6;
    let (xmin, xmax) = (r((x0 - ox) / unit), r((x1 - ox) / unit));
    // The page's y grows downwards.
    let (ymin, ymax) = (r((oy - y1) / unit), r((oy - y0) / unit));
    let tick = |on: bool, numbers: bool| json!({"ticks": on, "numbers": numbers, "manual": on, "step": if on { json!(1.0) } else { Value::Null }, "dir": "both"});
    let (on, numbers) = ticks.map_or((false, false), |t| (true, t.numbers));
    let style = Annotation::parts_of(o).map(|(s, _)| s).unwrap_or_default();
    let spec = json!({
        "mode": "function",
        "expr": "",
        "xmin": xmin, "xmax": xmax, "ymin": ymin, "ymax": ymax,
        "frame": false,
        "axes": "origin",
        "axis_arrows": arrow.is_some(),
        "xlabel": labels.first().cloned().unwrap_or_default(),
        "ylabel": labels.get(1).cloned().unwrap_or_default(),
        "latex": true,
        "latex_numbers": true,
        "xticks": tick(on, numbers),
        "yticks": tick(on, numbers),
        "depth": style.depth,
        "pen_color": e.doc().color_name(style.pen_color),
        "thickness": style.thickness.units(),
        "font_size": label_size.clamp(6.0, 72.0),
    });
    Ok((spec, Rect::new(Point::new(x0, y0), Point::new(x1, y1))))
}

fn from_axes(e: &mut Engine, p: &Value) -> CmdResult {
    let id = ObjectId(
        super::param(p, "id")
            .and_then(Value::as_u64)
            .ok_or_else(|| EngineError::bad_params("\"id\" must be an object id"))?,
    );
    let o = e
        .doc()
        .get(id)
        .cloned()
        .ok_or_else(|| EngineError::bad_params(format!("no object {}", id.0)))?;
    let (v, frame) = axes_plot(e, &o).map_err(EngineError::bad_params)?;
    let spec = PlotSpec::from_value(&v).map_err(bad)?;
    let built = plot::build(&spec, frame, None, &look(e)).map_err(bad)?;
    let mut obj = built.object;
    let doc = e.doc_mut();
    let idx = doc
        .index_of(id)
        .ok_or_else(|| EngineError::bad_params("the axes are gone"))?;
    doc.reassign_ids(&mut obj);
    obj.id = id;
    if let Some(slot) = doc.objects.get_mut(idx) {
        *slot = Arc::new(obj);
    }
    e.set_selection(vec![id]);
    Ok(json!({ "id": id.0 }))
}
