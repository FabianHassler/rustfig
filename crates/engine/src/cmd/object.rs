//! Object commands: grouping, attributes, points, conversion, inspection.

use super::{always, ids_value, num, opt_bool, opt_num, opt_str, point_value, CmdResult, Command};
use crate::{Engine, EngineError};
use rustfig_geom::{polygon_area, polyline_length, Affine, Point, Rect};
use rustfig_model::Document;
use rustfig_model::{
    flatten_object, Arrow, Compound, LineKind, Object, ObjectId, ObjectKind, PolyKind, Polyline, Spline, SplineKind,
    MAX_DEPTH,
};
use rustfig_render::{TypesetRequest, Typesetter};
use serde_json::{json, Value};
use std::sync::Arc;

pub(super) fn commands() -> Vec<Command> {
    vec![
        Command {
            id: "object.group",
            label: "Group (Compound)",
            menu: "",
            shortcut: "",
            params: "{\"ids\"?: [id]}",
            mutates: true,
            enabled: always,
            run: group,
        },
        Command {
            id: "object.ungroup",
            label: "Break Compound",
            menu: "",
            shortcut: "",
            params: "{\"ids\"?: [id], \"reappend\"?: bool (the parts go to the end of the list and draw on top, as xfig's Break)}",
            mutates: true,
            enabled: always,
            run: ungroup,
        },
        Command {
            id: "object.update",
            label: "Update from Current Attributes",
            menu: "",
            shortcut: "",
            params: "{\"ids\"?: [id], \"reappend\"?: bool (the object goes to the end of the list, as xfig's Update mode)}  — apply the indicator's attributes",
            mutates: true,
            enabled: always,
            run: update,
        },
        Command {
            id: "object.set_attributes",
            label: "Set attributes",
            menu: "",
            shortcut: "",
            params: "{\"ids\"?: [id], \"line\"?, \"thickness\"?, \"pen_color\"? (or \"color\"), \"fill_color\"?, \"area_fill\"?, \"depth\"?, \"style_val\"?, \"cap\"?: butt|round|projecting, \"join\"?: miter|round|bevel, \"forward_arrow\"?: bool, \"backward_arrow\"?: bool, \"arrow_kind\"?: 0-14 or a name as shape.* (dot, circle, bar, ...), \"arrow_style\"?: hollow|filled (or 0|1), \"arrow_width\"?, \"arrow_height\"?, \"radius\"?, \"font\"?: name or number as shape.text, \"local_font\"?: string|null (installed font; applied after font and postscript), \"font_size\"? (or \"size\"), \"justify\"?, \"angle\"?: degrees, \"text\"?, \"postscript\"?: bool, \"hidden\"?: bool, \"rigid\"?: bool, \"special\"?: bool (as shape.text: without postscript and font it leaves the standard font), \"pie\"?: bool, \"flipped\"?: bool (pictures), \"arrow_thickness\"?, \"comment\"?: string, \"name\"?: string (1-100 characters, kept in the file as a comment line; \"\" removes it; names need not be unique: `names` in any command that takes `ids` selects every top-level object carrying it), \"texts\"?: [string] (compound: the texts directly in it, in order), \"forward_arrow_spec\"?, \"backward_arrow_spec\"?: {kind, style, thickness, width, height}, \"geometry\"?: as object.set_geometry without id}",
            mutates: true,
            enabled: |_| true,
            run: set_attributes,
        },
        Command {
            id: "text.set_local_font",
            label: "Set installed font",
            menu: "",
            shortcut: "",
            params: "{\"name\": string|null, \"ids\"?: [id]}  — an installed font (`Family Style`, see text.local_fonts) for the texts (default: the selection) and for new texts; its nearest Fig font becomes the font number, the family goes into the text's comment. null goes back to the Fig font",
            mutates: true,
            enabled: always,
            run: set_local_font,
        },
        Command {
            id: "text.local_fonts",
            label: "List installed fonts",
            menu: "",
            shortcut: "",
            params: "{\"query\"?: string}  — the installed font faces: name, family, label, generic (serif|sans|mono), bold, italic",
            mutates: false,
            enabled: always,
            run: local_fonts,
        },
        Command {
            id: "text.fonts",
            label: "List built-in fonts",
            menu: "",
            shortcut: "",
            params: "{\"set\"?: postscript|latex}  — the built-in font sets by name, as `font` takes them: {\"postscript\": [the standard 35], \"latex\": [LaTeX Default, LaTeX Roman, ...]} (or the one set asked for); installed fonts: text.local_fonts",
            mutates: false,
            enabled: always,
            run: builtin_fonts,
        },
        Command {
            id: "object.set_geometry",
            label: "Set geometry",
            menu: "",
            shortcut: "",
            params: "{\"id\", \"points\"?: [[x, y]...] (box/arc-box/picture: two opposite corners; polyline/polygon/spline: all points, same count; arc: three points; ellipse/circle: [center]; text: [origin]), \"radii\"?: [rx, ry], \"angle\"?: degrees (ellipse), \"shapes\"?: [factor per spline point], \"resize\"?: bool (polyline/polygon/spline: the number of points may change; a spline then takes one shape factor per point or none), compound: points [top-left, bottom-right] repositions and rescales it}  — xfig's edit panel rows, Fig units; to move objects without changing them use transform.move",
            mutates: true,
            enabled: |_| true,
            run: set_geometry,
        },
        Command {
            id: "object.get",
            label: "Get objects",
            menu: "",
            shortcut: "",
            params: "{\"ids\"?: [id]}  — full object JSON",
            mutates: false,
            enabled: |_| true,
            run: get,
        },
        Command {
            id: "object.list",
            label: "List objects",
            menu: "",
            shortcut: "",
            params: "{\"typeset\"?: bool (default true)}  — id, type, depth and bounds of every top-level object; a named object also lists its \"name\"; with TeX installed (and typeset not false) a LaTeX (special) text measures as TeX sets it, not by its source (result typeset: true; TeX errors as warnings)",
            mutates: false,
            enabled: |_| true,
            run: list,
        },
        Command {
            id: "object.measure",
            label: "Measure",
            menu: "",
            shortcut: "",
            params: "{\"ids\"?: [id]}  — length, area and size",
            mutates: false,
            enabled: always,
            run: measure,
        },
        Command {
            id: "object.convert",
            label: "Convert Line ↔ Spline",
            menu: "",
            shortcut: "",
            params: "{\"ids\"?: [id], \"reappend\"?: bool (the converted object goes to the end of the list, as xfig's Convert mode)}",
            mutates: true,
            enabled: always,
            run: convert,
        },
        Command {
            id: "object.toggle_closed",
            label: "Open/Close",
            menu: "",
            shortcut: "",
            params: "{\"ids\"?: [id], \"index\"?: vertex (opening a polygon or closed spline: the object opens there, as xfig's Convert right button; a polygon clicked on its first vertex opens at the second)}",
            mutates: true,
            enabled: always,
            run: toggle_closed,
        },
        Command {
            id: "object.cycle_spline_kind",
            label: "Next Spline Kind",
            menu: "",
            shortcut: "",
            params: "{\"ids\"?: [id]}  — a spline becomes the next kind: smooth (approximated) → through points (interpolated) → X-spline → smooth; the shape factors take the new kind's values, an open spline's ends stay 0 (Convert's right button)",
            mutates: true,
            enabled: always,
            run: cycle_spline_kind,
        },
        Command {
            id: "object.toggle_forward_arrow",
            label: "Toggle Forward Arrow",
            menu: "",
            shortcut: "",
            params: "{\"ids\"?: [id]}",
            mutates: true,
            enabled: always,
            run: |e, p| toggle_arrow(e, p, true),
        },
        Command {
            id: "object.toggle_backward_arrow",
            label: "Toggle Backward Arrow",
            menu: "",
            shortcut: "",
            params: "{\"ids\"?: [id]}",
            mutates: true,
            enabled: always,
            run: |e, p| toggle_arrow(e, p, false),
        },
        Command {
            id: "point.add",
            label: "Add point",
            menu: "",
            shortcut: "",
            params: "{\"id\", \"index\": insert before this vertex, \"x\", \"y\", \"reappend\"?: bool (the object goes to the end of the list, as xfig's Add point mode)}",
            mutates: true,
            enabled: |_| true,
            run: point_add,
        },
        Command {
            id: "point.delete",
            label: "Delete point",
            menu: "",
            shortcut: "",
            params: "{\"id\", \"index\", \"reappend\"?: bool (the object goes to the end of the list, as xfig's Delete point mode)}",
            mutates: true,
            enabled: |_| true,
            run: point_delete,
        },
        Command {
            id: "point.move",
            label: "Move point",
            menu: "",
            shortcut: "",
            params: "{\"id\", \"index\", \"x\", \"y\"}",
            mutates: true,
            enabled: |_| true,
            run: point_move,
        },
    ]
}

pub(super) fn group(e: &mut Engine, p: &Value) -> CmdResult {
    let ids = e.target_ids(p)?;
    if ids.len() < 2 {
        return Err(EngineError::bad_params("select at least two objects to group"));
    }
    // One pass with a set: `ids.contains` on a Vec made this quadratic.
    let set: rustfig_model::IdHashSet = ids.iter().copied().collect();
    let doc = e.doc_mut();
    let first = doc.objects.iter().position(|o| set.contains(&o.id)).unwrap_or(0);
    let mut members = Vec::new();
    let mut rest = Vec::new();
    for o in std::mem::take(&mut doc.objects) {
        if set.contains(&o.id) {
            members.push(Arc::unwrap_or_clone(o));
        } else {
            rest.push(o);
        }
    }
    let mut c = Object::new(ObjectKind::Compound(Compound { objects: members }));
    c.id = doc.alloc_id();
    let id = c.id;
    rest.insert(first.min(rest.len()), Arc::new(c));
    doc.objects = rest;
    e.set_selection(vec![id]);
    Ok(json!({"id": id.0}))
}

fn ungroup(e: &mut Engine, p: &Value) -> CmdResult {
    let ids = e.target_set(p)?;
    let doc = e.doc_mut();
    let mut out = Vec::new();
    let mut freed = Vec::new();
    let mut broke = 0;
    for o in std::mem::take(&mut doc.objects) {
        match &o.kind {
            ObjectKind::Compound(_) if ids.contains(&o.id) => {
                broke += 1;
                // A broken plot (E12) is an ordinary drawing: its parts lose
                // their markers (the plot comment goes with the compound).
                let was_plot = super::plot::is_plot(&o);
                if let ObjectKind::Compound(c) = Arc::unwrap_or_clone(o).kind {
                    for mut child in c.objects {
                        if was_plot {
                            crate::plot::strip_part_marker(&mut child);
                        }
                        freed.push(child.id);
                        out.push(Arc::new(child));
                    }
                }
            }
            _ => out.push(o),
        }
    }
    doc.objects = out;
    if broke == 0 {
        return Err(EngineError::bad_params("no compound selected"));
    }
    if opt_bool(p, "reappend")?.unwrap_or(false) {
        // `break_comp` adds the parts to the lists again (W22-22).
        super::transform::move_to_end(e, &freed);
    }
    e.set_selection(freed.clone());
    Ok(json!({"ids": ids_value(&freed)}))
}

fn walk_mut(o: &mut Object, f: &mut dyn FnMut(&mut Object)) {
    if let ObjectKind::Compound(c) = &mut o.kind {
        for x in &mut c.objects {
            walk_mut(x, f);
        }
    } else {
        f(o);
    }
}

pub(super) fn for_targets(e: &mut Engine, p: &Value, f: &mut dyn FnMut(&mut Object)) -> Result<usize, EngineError> {
    let ids = e.target_set(p)?;
    if ids.is_empty() {
        return Err(EngineError::bad_params("no objects selected"));
    }
    for o in e.doc_mut().objects.iter_mut() {
        if ids.contains(&o.id) {
            walk_mut(Arc::make_mut(o), f);
        }
    }
    Ok(ids.len())
}

pub(super) fn update(e: &mut Engine, p: &Value) -> CmdResult {
    // The indicator's update flags (xfig's Update Control) choose which
    // attributes are copied.
    let ind = e.indicator.clone();
    let n = for_targets(e, p, &mut |o| ind.update_object(o))?;
    // xfig's `change_*`: the updated object is added again at the end of its list.
    super::transform::reappend(e, p);
    Ok(json!({"count": n}))
}

fn local_choice(p: &Value) -> Result<Option<Option<(String, i32)>>, EngineError> {
    match super::param(p, "local_font") {
        None => Ok(None),
        Some(Value::Null) => Ok(Some(None)),
        Some(Value::String(s)) => crate::local_font_choice(s).map(|c| Some(Some(c))),
        Some(_) => Err(EngineError::bad_params(
            "parameter \"local_font\" must be a string or null",
        )),
    }
}

fn apply_local(t: &mut rustfig_model::Text, choice: &Option<(String, i32)>) {
    match choice {
        None => t.local_font = None,
        Some((name, font)) => {
            t.local_font = Some(name.clone());
            t.font = *font;
            t.flags |= rustfig_model::text_flags::POSTSCRIPT;
        }
    }
    crate::fix_text_metrics(t);
}

fn set_local_font(e: &mut Engine, p: &Value) -> CmdResult {
    let choice =
        local_choice(&json!({"local_font": super::param(p, "name").cloned().unwrap_or(Value::Null)}))?.unwrap_or(None);
    let ids = e.target_set(p)?;
    if let Some((name, font)) = &choice {
        e.indicator.local_font = Some(name.clone());
        e.indicator.font = *font;
        e.indicator.postscript = true;
    } else {
        e.indicator.local_font = None;
    }
    let mut n = 0usize;
    if !ids.is_empty() {
        for o in e.doc_mut().objects.iter_mut() {
            if ids.contains(&o.id) {
                walk_mut(Arc::make_mut(o), &mut |o| {
                    if let ObjectKind::Text(t) = &mut o.kind {
                        apply_local(t, &choice);
                        n += 1;
                    }
                });
            }
        }
    }
    Ok(json!({"count": n}))
}

fn builtin_fonts(_e: &mut Engine, p: &Value) -> CmdResult {
    use rustfig_model::TextFont;
    match opt_str(p, "set")? {
        None => Ok(json!({
            "postscript": TextFont::set_names("postscript"),
            "latex": TextFont::set_names("latex"),
        })),
        Some(set @ ("postscript" | "latex")) => Ok(json!({ set: TextFont::set_names(set) })),
        Some(other) => Err(EngineError::bad_params(format!(
            "unknown font set {other:?} (postscript, latex)"
        ))),
    }
}

fn local_fonts(_e: &mut Engine, p: &Value) -> CmdResult {
    let query = opt_str(p, "query")?.unwrap_or("").to_lowercase();
    let words: Vec<&str> = query.split_whitespace().collect();
    let faces: Vec<Value> = rustfig_text::local_faces()
        .into_iter()
        .filter(|f| {
            let n = f.name.to_lowercase();
            words.iter().all(|w| n.contains(w))
        })
        .map(|f| {
            let generic = match f.generic {
                rustfig_text::Generic::Serif => "serif",
                rustfig_text::Generic::Sans => "sans",
                rustfig_text::Generic::Mono => "mono",
            };
            json!({"name": f.name, "family": f.family, "label": f.label, "generic": generic,
                   "bold": f.bold, "italic": f.italic})
        })
        .collect();
    Ok(json!({"fonts": faces}))
}

/// A text holds one line, as in xfig (its edit panel refuses Return in the
/// text field); `shape.text` makes one text per line.
fn one_line() -> EngineError {
    EngineError::bad_params("a text is one line: use shape.text, which makes one text per line of its string")
}

fn set_attributes(e: &mut Engine, p: &Value) -> CmdResult {
    let r = set_attributes_inner(e, p)?;
    // A text edited with the keys is taken out and added again (`change_text`).
    super::transform::reappend(e, p);
    Ok(r)
}

pub(super) fn set_attributes_inner(e: &mut Engine, p: &Value) -> CmdResult {
    // The edit panel's position rows travel with its attributes, so one
    // Apply is one undo step.
    if let Some(g) = super::param(p, "geometry") {
        let ids = e.target_ids(p)?;
        let [id] = ids.as_slice() else {
            return Err(EngineError::bad_params("geometry needs exactly one object"));
        };
        let mut gp = g.clone();
        match gp.as_object_mut() {
            Some(m) => {
                m.insert("id".into(), json!(id.0));
            }
            None => return Err(EngineError::bad_params("geometry must be an object")),
        }
        set_geometry(e, &gp)?;
    }
    // Parse everything first so errors leave nothing half-applied.
    let line = match opt_str(p, "line")? {
        Some(n) => {
            Some(LineKind::from_name(n).ok_or_else(|| EngineError::bad_params(format!("unknown line style {n:?}")))?)
        }
        None => None,
    };
    let cap = super::shape::cap_param(p)?;
    let join = super::shape::join_param(p)?;
    let justify = match opt_str(p, "justify")? {
        Some(j) => Some(super::shape::parse_justify(j)?),
        None => None,
    };
    let int = |k: &str, lo: i32, hi: i32| -> Result<Option<i32>, EngineError> {
        Ok(opt_num(p, k)?.map(|v| (v.round() as i32).clamp(lo, hi)))
    };
    let thickness = opt_num(p, "thickness")?.map(rustfig_model::LineWidth::from_units);
    // (`color`: the name `shape.text` also takes.)
    let pen = super::shape::color_param(e, p, "pen_color")?.or(super::shape::color_param(e, p, "color")?);
    let fill = super::shape::color_param(e, p, "fill_color")?;
    let area = int("area_fill", -1, 62)?;
    let depth = int("depth", 0, MAX_DEPTH)?;
    let radius = int("radius", 0, 100_000)?;
    let font = super::shape::font_param(p, "font")?;
    let local = local_choice(p)?;
    let style_val = opt_num(p, "style_val")?.map(|v| v.clamp(0.0, 1000.0));
    let font_size = opt_num(p, "font_size")?
        .or(opt_num(p, "size")?)
        .map(|v| v.clamp(1.0, 2000.0));
    let angle = opt_num(p, "angle")?.map(f64::to_radians);
    let text = opt_str(p, "text")?.map(str::to_string);
    if text.as_ref().is_some_and(|t| t.len() > rustfig_format::MAX_TEXT_BYTES) {
        return Err(EngineError::bad_params("text is too long"));
    }
    if text.as_ref().is_some_and(|t| t.contains(['\n', '\r'])) {
        return Err(one_line());
    }
    let postscript = opt_bool(p, "postscript")?;
    let hidden = opt_bool(p, "hidden")?;
    let rigid = opt_bool(p, "rigid")?;
    let special = opt_bool(p, "special")?;
    let pie = opt_bool(p, "pie")?;
    let flipped = opt_bool(p, "flipped")?;
    let fwd = opt_bool(p, "forward_arrow")?;
    let back = opt_bool(p, "backward_arrow")?;
    let arrow_changes = super::shape::ArrowChanges::from_params(p)?;
    let comment = opt_str(p, "comment")?.map(str::to_string);
    let name = match opt_str(p, "name")?.map(str::trim) {
        Some(n) if n.chars().count() > 100 || n.contains(['\n', '\r']) => {
            return Err(EngineError::bad_params(
                "name must be 1-100 characters on one line (\"\" removes it)",
            ))
        }
        other => other.map(str::to_string),
    };
    let forward_spec = super::shape::arrow_spec(p, "forward_arrow_spec")?;
    let backward_spec = super::shape::arrow_spec(p, "backward_arrow_spec")?;
    let template = e.indicator.arrow_value();
    let n = for_targets(e, p, &mut |o| {
        if let ObjectKind::Text(t) = &mut o.kind {
            if let Some(v) = pen {
                t.color = v;
            }
            if let Some(v) = depth {
                t.depth = v;
            }
            if let Some(c) = &font {
                super::shape::apply_font(t, c);
            }
            if let Some(c) = &local {
                apply_local(t, c);
            }
            if let Some(v) = font_size {
                t.size = v;
            }
            if let Some(v) = justify {
                t.justify = v;
            }
            if let Some(v) = angle {
                t.angle = v;
            }
            if let Some(v) = &text {
                t.text = v.clone();
            }
            let set = |flags: &mut i32, bit: i32, on: Option<bool>| match on {
                Some(true) => *flags |= bit,
                Some(false) => *flags &= !bit,
                None => {}
            };
            set(&mut t.flags, rustfig_model::text_flags::POSTSCRIPT, postscript);
            set(&mut t.flags, rustfig_model::text_flags::HIDDEN, hidden);
            set(&mut t.flags, rustfig_model::text_flags::RIGID, rigid);
            if let Some(on) = special {
                // As shape.text: LaTeX text leaves the PostScript font.
                if super::shape::latex_text(t, on, p).is_err() {
                    set(&mut t.flags, rustfig_model::text_flags::SPECIAL, special);
                }
            }
            return;
        }
        if let Some(s) = o.style_mut() {
            if let Some(v) = line {
                s.line = v;
                if v != LineKind::Solid && s.style_val <= 0.0 {
                    s.style_val = 4.0;
                }
            }
            if let Some(v) = thickness {
                s.thickness = v;
            }
            if let Some(v) = pen {
                s.pen_color = v;
            }
            if let Some(v) = fill {
                s.fill_color = v;
            }
            if let Some(v) = area {
                s.area_fill = v;
            }
            if let Some(v) = depth {
                s.depth = v;
            }
            if let Some(v) = style_val {
                s.style_val = v;
            }
            if let Some(v) = cap {
                s.cap = v;
            }
            if let Some(v) = join {
                s.join = v;
            }
        }
        if let (Some(r), ObjectKind::Polyline(pl)) = (radius, &mut o.kind) {
            pl.radius = r;
        }
        if let (Some(v), ObjectKind::Arc(a)) = (pie, &mut o.kind) {
            a.pie = v;
        }
        if let (Some(v), ObjectKind::Polyline(pl)) = (flipped, &mut o.kind) {
            if let Some(pic) = &mut pl.picture {
                pic.flipped = v;
            }
        }
        if let Some((f, b)) = o.arrows_mut() {
            let adjust = |a: &mut Option<Arrow>, on: Option<bool>| {
                match on {
                    Some(true) if a.is_none() => *a = Some(template),
                    Some(false) => *a = None,
                    _ => {}
                }
                if let Some(a) = a {
                    arrow_changes.apply(a);
                }
            };
            adjust(f, fwd);
            adjust(b, back);
            // Per-arrow type and size (xfig's two arrow rows).
            for (slot, spec) in [(f, forward_spec.as_ref()), (b, backward_spec.as_ref())] {
                if let (Some(a), Some(sp)) = (slot.as_mut(), spec) {
                    a.kind = sp.kind;
                    a.style = sp.style;
                    a.thickness = sp.thickness;
                    a.width = sp.width;
                    a.height = sp.height;
                }
            }
        }
        // A pie-wedge arc has no arrowheads (xfig's get_arc_type,
        // e_edit.c:571, as object.toggle_pie).
        if let ObjectKind::Arc(a) = &mut o.kind {
            if a.pie {
                a.forward_arrow = None;
                a.backward_arrow = None;
            }
        }
    })?;
    // A compound's panel lists the texts directly in it (`e_edit.c`).
    if let Some(v) = super::param(p, "texts") {
        let bad_texts = || EngineError::bad_params("texts must be an array of strings");
        let list: Vec<String> = v
            .as_array()
            .ok_or_else(bad_texts)?
            .iter()
            .map(|x| x.as_str().map(str::to_string))
            .collect::<Option<_>>()
            .ok_or_else(bad_texts)?;
        if list.iter().any(|t| t.len() > rustfig_format::MAX_TEXT_BYTES) {
            return Err(EngineError::bad_params("text is too long"));
        }
        if list.iter().any(|t| t.contains(['\n', '\r'])) {
            return Err(one_line());
        }
        let ids = e.target_set(p)?;
        for o in e.doc_mut().objects.iter_mut() {
            if !ids.contains(&o.id) {
                continue;
            }
            if let ObjectKind::Compound(c) = &mut Arc::make_mut(o).kind {
                let texts = c.objects.iter_mut().filter_map(|m| match &mut m.kind {
                    ObjectKind::Text(t) => Some(t),
                    _ => None,
                });
                for (t, new) in texts.zip(list.iter()) {
                    t.text = new.clone();
                }
            }
        }
    }
    // A comment belongs to the edited object itself (a compound's own
    // comment, not its members').
    if let Some(c) = &comment {
        let ids = e.target_set(p)?;
        let lines: Vec<String> = if c.is_empty() {
            Vec::new()
        } else {
            // A name line in the new comment is dropped: the name is kept as it is (set by `name`).
            c.lines()
                .filter(|l| !l.starts_with(crate::NAME_COMMENT))
                .map(str::to_string)
                .collect()
        };
        for o in e.doc_mut().objects.iter_mut() {
            if ids.contains(&o.id) {
                Arc::make_mut(o).comments = lines.clone();
            }
        }
    }
    if let Some(n) = &name {
        let ids = e.target_set(p)?;
        for o in e.doc_mut().objects.iter_mut() {
            if ids.contains(&o.id) {
                Arc::make_mut(o).set_name(Some(n.clone()));
            }
        }
    }
    Ok(json!({"count": n}))
}

fn get(e: &mut Engine, p: &Value) -> CmdResult {
    let ids = e.target_set(p)?;
    let objs: Vec<&Object> = e
        .doc()
        .objects
        .iter()
        .filter(|o| ids.contains(&o.id))
        .map(|o| &**o)
        .collect();
    serde_json::to_value(objs)
        .map(|v| json!({"objects": v}))
        .map_err(|err| EngineError::internal(err.to_string()))
}

fn rect_json(r: &Rect) -> Value {
    if r.is_empty() {
        return Value::Null;
    }
    json!({"x": r.min.x, "y": r.min.y, "width": r.width(), "height": r.height()})
}

fn list(e: &mut Engine, p: &Value) -> CmdResult {
    // LaTeX texts measure as TeX sets them when TeX is there: their stored
    // size is that of the source.
    let ts = match opt_bool(p, "typeset")?.unwrap_or(true) {
        true => e.latex.export_typesetter(),
        false => None,
    };
    let doc = e.doc();
    if let Some(ts) = &ts {
        let mut texts = Vec::new();
        for o in &doc.objects {
            special_texts(o, &mut texts);
        }
        let requests: Vec<_> = texts.iter().map(|t| typeset_request(doc, t)).collect();
        ts.prepare(&requests);
    }
    let typesetter = ts.as_deref().map(|t| t as &dyn Typesetter);
    let v: Vec<Value> = doc
        .objects
        .iter()
        .map(|o| {
            let mut v = json!({
                "id": o.id.0,
                "type": o.type_name(),
                "depth": o.depth(),
                "bounds": rect_json(&shown_bbox(doc, o, typesetter)),
                "selected": e.selection().contains(&o.id),
            });
            if let (Some(name), Some(m)) = (crate::object_name(o), v.as_object_mut()) {
                m.insert("name".into(), json!(name));
            }
            v
        })
        .collect();
    let warnings = ts.as_ref().map(|t| t.errors()).unwrap_or_default();
    Ok(json!({"objects": v, "typeset": ts.is_some(), "warnings": warnings}))
}

/// The visible special (LaTeX) texts in `o`.
fn special_texts<'a>(o: &'a Object, out: &mut Vec<&'a rustfig_model::Text>) {
    match &o.kind {
        ObjectKind::Text(t) if t.is_special() && !t.is_hidden() => out.push(t),
        ObjectKind::Compound(c) => c.objects.iter().for_each(|o| special_texts(o, out)),
        _ => {}
    }
}

fn typeset_request<'a>(doc: &Document, t: &'a rustfig_model::Text) -> TypesetRequest<'a> {
    TypesetRequest {
        text: &t.text,
        font: t.font,
        postscript: t.is_postscript(),
        size: t.size,
        color: rustfig_render::Rgba::opaque(doc.rgb(t.color)),
    }
}

/// `o`'s box with each special text as TeX typesets it (`ts`), or as
/// stored when there is no TeX or it failed.
fn shown_bbox(doc: &Document, o: &Object, ts: Option<&dyn Typesetter>) -> Rect {
    match &o.kind {
        ObjectKind::Text(t) if t.is_special() && !t.is_hidden() => ts
            .and_then(|ts| ts.typeset(&typeset_request(doc, t)))
            .map(|r| Rect::from_points(rustfig_render::typeset_corners(t.origin, t.angle, t.justify, &r, 0.0)))
            .unwrap_or_else(|| o.geometry_bbox()),
        ObjectKind::Compound(c) => c
            .objects
            .iter()
            .fold(Rect::EMPTY, |r, o| r.union(&shown_bbox(doc, o, ts))),
        _ => o.geometry_bbox(),
    }
}

fn measure(e: &mut Engine, p: &Value) -> CmdResult {
    let ids = e.target_ids(p)?;
    let mut length = 0.0;
    let mut area = 0.0;
    let mut bb = Rect::EMPTY;
    for id in &ids {
        let Some(o) = e.doc().get(*id) else { continue };
        bb = bb.union(&o.geometry_bbox());
        let mut leaves = Vec::new();
        collect_leaves(o, &mut leaves);
        for l in leaves {
            for fp in flatten_object(l) {
                length += polyline_length(&fp.pts, fp.closed);
                if fp.closed {
                    area += polygon_area(&fp.pts);
                }
            }
        }
    }
    let d = e.doc();
    let unit = d.unit_name();
    let u = |v: f64| d.to_units(v);
    let msg = format!(
        "length {:.3} {unit}, area {:.3} {unit}², size {:.3} × {:.3} {unit}",
        u(length),
        u(u(area)),
        u(bb.width()),
        u(bb.height())
    );
    e.set_status(msg.clone());
    Ok(json!({"length": length, "area": area, "bounds": rect_json(&bb), "units": unit, "summary": msg}))
}

fn collect_leaves<'a>(o: &'a Object, out: &mut Vec<&'a Object>) {
    match &o.kind {
        ObjectKind::Compound(c) => c.objects.iter().for_each(|x| collect_leaves(x, out)),
        _ => out.push(o),
    }
}

fn convert(e: &mut Engine, p: &Value) -> CmdResult {
    // xfig's `init_convert_line_spline`: lines and splines turn into each
    // other, a spline coming back as the kind it was; a box becomes a
    // rounded box (radius of the indicator's Box Curve) and the other way
    // round (`box_2_box`).
    let radius = e.indicator.box_radius.max(1);
    let mut remembered = e.convert_kind;
    let n = for_targets(e, p, &mut |o| {
        let new = match &o.kind {
            ObjectKind::Polyline(pl) if pl.kind == PolyKind::Box || pl.kind == PolyKind::ArcBox => {
                let mut pl = pl.clone();
                if pl.kind == PolyKind::Box {
                    pl.kind = PolyKind::ArcBox;
                    // xfig keeps a radius the box already has only when
                    // it is neither default nor 0; RustFig's plain boxes
                    // carry the Box Curve they were drawn with, so the
                    // indicator's value always applies.
                    pl.radius = radius;
                } else {
                    pl.kind = PolyKind::Box;
                }
                ObjectKind::Polyline(pl)
            }
            ObjectKind::Polyline(pl) if pl.kind != PolyKind::Picture && pl.points.len() >= 2 => {
                let closed = pl.kind.is_closed();
                if closed && pl.points.len() < 3 {
                    return;
                }
                // `line_spline`: a polygon's first point is dropped and its closing
                // point kept, so the spline starts at the second vertex.
                let mut pts = pl.points.clone();
                if closed && !pts.is_empty() {
                    pts.rotate_left(1);
                }
                let mut s = Spline::new(remembered, closed, pl.style, pts);
                s.forward_arrow = pl.forward_arrow;
                s.backward_arrow = pl.backward_arrow;
                ObjectKind::Spline(s)
            }
            ObjectKind::Spline(s) => {
                remembered = s.kind;
                let kind = if s.closed {
                    PolyKind::Polygon
                } else {
                    PolyKind::Polyline
                };
                // `spline_line`: a closed spline's last point comes first in the polygon.
                let mut pts = s.points.clone();
                if s.closed && !pts.is_empty() {
                    pts.rotate_right(1);
                }
                let mut pl = Polyline::new(kind, s.style, pts);
                pl.forward_arrow = s.forward_arrow;
                pl.backward_arrow = s.backward_arrow;
                ObjectKind::Polyline(pl)
            }
            _ => return,
        };
        o.kind = new;
    })?;
    e.convert_kind = remembered;
    // The converted object is added at the end of the list, as xfig does.
    super::transform::reappend(e, p);
    Ok(json!({"count": n}))
}

fn cycle_spline_kind(e: &mut Engine, p: &Value) -> CmdResult {
    let n = for_targets(e, p, &mut |o| {
        if let ObjectKind::Spline(s) = &mut o.kind {
            s.kind = match s.kind {
                SplineKind::Approximated => SplineKind::Interpolated,
                SplineKind::Interpolated => SplineKind::X,
                SplineKind::X => SplineKind::Approximated,
            };
            let d = s.kind.default_shape();
            let last = s.shapes.len().saturating_sub(1);
            for (i, f) in s.shapes.iter_mut().enumerate() {
                *f = if !s.closed && (i == 0 || i == last) { 0.0 } else { d };
            }
        }
    })?;
    Ok(json!({ "changed": n }))
}

fn toggle_closed(e: &mut Engine, p: &Value) -> CmdResult {
    // `toggle_polyline_polygon` / `toggle_open_closed_spline`: opening at a
    // vertex starts the open object there and ends it on the vertex before.
    let at = opt_num(p, "index")?
        .filter(|v| v.is_finite() && *v >= 0.0)
        .map(|v| v as usize);
    let n = for_targets(e, p, &mut |o| match &mut o.kind {
        ObjectKind::Polyline(pl) => match pl.kind {
            PolyKind::Polygon if at.is_some() => {
                // The first vertex is stored twice in xfig (closing point),
                // so a click on it cuts the edge to the second one.
                let start = at.map_or(0, |i| if i == 0 { 1 } else { i });
                let n = pl.points.len();
                if n > 0 {
                    pl.points.rotate_left(start % n);
                }
                pl.kind = PolyKind::Polyline;
            }
            PolyKind::Polyline if pl.points.len() >= 3 => {
                pl.kind = PolyKind::Polygon;
                pl.forward_arrow = None;
                pl.backward_arrow = None;
            }
            PolyKind::Polygon => pl.kind = PolyKind::Polyline,
            PolyKind::Box | PolyKind::ArcBox => {
                pl.kind = PolyKind::Polyline;
            }
            _ => {}
        },
        ObjectKind::Spline(s) => {
            if s.closed || s.points.len() >= 3 {
                s.closed = !s.closed;
                if s.closed {
                    s.forward_arrow = None;
                    s.backward_arrow = None;
                    // `toggle_open_closed_spline`: both ends take S_SPLINE_APPROX
                    // (1.0) for an approximated spline, S_SPLINE_INTERP (-0.5)
                    // for the others, X-splines too (W22 round 3).
                    let d = if s.kind == SplineKind::Approximated { 1.0 } else { -0.5 };
                    if let Some(f) = s.shapes.first_mut() {
                        *f = d;
                    }
                    if let Some(l) = s.shapes.last_mut() {
                        *l = d;
                    }
                } else {
                    if let Some(i) = at {
                        if !s.points.is_empty() {
                            let k = i % s.points.len();
                            s.points.rotate_left(k);
                            if s.shapes.len() == s.points.len() {
                                s.shapes.rotate_left(k);
                            }
                        }
                    }
                    if let Some(f) = s.shapes.first_mut() {
                        *f = 0.0;
                    }
                    if let Some(l) = s.shapes.last_mut() {
                        *l = 0.0;
                    }
                }
            }
        }
        ObjectKind::Arc(a) => {
            a.pie = !a.pie;
            if a.pie {
                a.forward_arrow = None;
                a.backward_arrow = None;
            }
        }
        _ => {}
    })?;
    Ok(json!({"count": n}))
}

fn toggle_arrow(e: &mut Engine, p: &Value, forward: bool) -> CmdResult {
    let template = e.indicator.arrow_value();
    let n = for_targets(e, p, &mut |o| {
        if let Some((f, b)) = o.arrows_mut() {
            let a = if forward { f } else { b };
            *a = if a.is_some() { None } else { Some(template) };
        }
    })?;
    Ok(json!({"count": n}))
}

fn target(e: &Engine, p: &Value) -> Result<(ObjectId, usize), EngineError> {
    let id = ObjectId(num(p, "id")?.round().max(0.0) as u64);
    let idx = num(p, "index")?;
    if idx < 0.0 {
        return Err(EngineError::bad_params("index must not be negative"));
    }
    if e.doc().get(id).is_none() {
        return Err(EngineError::not_found(format!("no top-level object with id {}", id.0)));
    }
    Ok((id, idx as usize))
}

fn xy(p: &Value) -> Result<Point, EngineError> {
    point_value(&json!([num(p, "x")?, num(p, "y")?]))
}

fn point_add(e: &mut Engine, p: &Value) -> CmdResult {
    let (id, idx) = target(e, p)?;
    let pt = xy(p)?;
    let o = e
        .doc_mut()
        .get_mut(id)
        .ok_or_else(|| EngineError::not_found("object vanished"))?;
    insert_point(o, idx, pt)?;
    reappend_one(e, id, p);
    Ok(json!({}))
}

/// Insert a point before vertex `idx` of a line, polygon or spline.
pub(super) fn insert_point(o: &mut Object, idx: usize, pt: Point) -> Result<(), EngineError> {
    match &mut o.kind {
        ObjectKind::Polyline(pl) if matches!(pl.kind, PolyKind::Polyline | PolyKind::Polygon) => {
            let i = idx.min(pl.points.len());
            pl.points.insert(i, pt);
        }
        ObjectKind::Spline(s) => {
            let i = idx.min(s.points.len());
            s.points.insert(i, pt);
            let shape = s.kind.default_shape();
            let si = i.min(s.shapes.len());
            s.shapes.insert(si, shape);
            if !s.closed {
                if let Some(f) = s.shapes.first_mut() {
                    *f = 0.0;
                }
                if let Some(l) = s.shapes.last_mut() {
                    *l = 0.0;
                }
            }
        }
        _ => {
            return Err(EngineError::bad_params(
                "points can only be added to polylines, polygons and splines",
            ))
        }
    }
    Ok(())
}

fn point_delete(e: &mut Engine, p: &Value) -> CmdResult {
    let (id, idx) = target(e, p)?;
    let o = e
        .doc_mut()
        .get_mut(id)
        .ok_or_else(|| EngineError::not_found("object vanished"))?;
    remove_point(o, idx)?;
    reappend_one(e, id, p);
    Ok(json!({}))
}

/// xfig takes an object whose point was added or deleted out of its list and adds it
/// again at the end (`list_delete_*`, `list_add_*`): `reappend: true` does the same.
fn reappend_one(e: &mut Engine, id: ObjectId, p: &Value) {
    if opt_bool(p, "reappend").ok().flatten().unwrap_or(false) {
        super::transform::move_to_end(e, &[id]);
    }
}

/// Remove vertex `idx` of a line, polygon or spline, keeping the minimum
/// number of points.
pub(super) fn remove_point(o: &mut Object, idx: usize) -> Result<(), EngineError> {
    let too_few = || EngineError::bad_params("the object would have too few points");
    match &mut o.kind {
        ObjectKind::Polyline(pl) if matches!(pl.kind, PolyKind::Polyline | PolyKind::Polygon) => {
            let min = if pl.kind == PolyKind::Polygon { 4 } else { 2 };
            if pl.points.len() < min || idx >= pl.points.len() {
                return Err(too_few());
            }
            pl.points.remove(idx);
        }
        ObjectKind::Spline(s) => {
            let min = if s.closed { 4 } else { 3 };
            if s.points.len() < min || idx >= s.points.len() {
                return Err(too_few());
            }
            s.points.remove(idx);
            if idx < s.shapes.len() {
                s.shapes.remove(idx);
            }
            if !s.closed {
                if let Some(f) = s.shapes.first_mut() {
                    *f = 0.0;
                }
                if let Some(l) = s.shapes.last_mut() {
                    *l = 0.0;
                }
            }
        }
        _ => {
            return Err(EngineError::bad_params(
                "points can only be deleted from polylines, polygons and splines",
            ))
        }
    }
    Ok(())
}

fn point_move(e: &mut Engine, p: &Value) -> CmdResult {
    let (id, idx) = target(e, p)?;
    let pt = xy(p)?;
    // Smart links: a box corner moved resizes the box, and the line ends
    // attached to its edges stay on them.
    let mode = e.indicator.linkmode;
    let links = crate::links::collect(e, &[id]);
    let old_rect = match e.doc().get(id).map(|o| &o.kind) {
        Some(ObjectKind::Polyline(pl)) if pl.kind.is_rect() && !pl.is_tilted_box() => {
            Some(Rect::from_points(pl.points.iter().copied()))
        }
        _ => None,
    };
    let r = point_move_object(e, id, idx, pt);
    if r.is_ok() {
        if let (Some(old), Some(ObjectKind::Polyline(pl))) = (old_rect, e.doc().get(id).map(|o| &o.kind)) {
            let new = Rect::from_points(pl.points.iter().copied());
            crate::links::adjust(e, mode, &links, &crate::links::rect_map(old, new));
        }
    }
    r
}

fn point_move_object(e: &mut Engine, id: ObjectId, idx: usize, pt: Point) -> CmdResult {
    let o = e
        .doc_mut()
        .get_mut(id)
        .ok_or_else(|| EngineError::not_found("object vanished"))?;
    let bad = || EngineError::bad_params("no such point");
    match &mut o.kind {
        ObjectKind::Polyline(pl) if pl.kind.is_rect() => {
            if idx >= 4 || pl.points.len() != 4 {
                return Err(bad());
            }
            if pl.is_tilted_box() {
                // V16: a tilted box keeps its angle.
                let pts = rustfig_model::box_with_corner(&pl.points, idx, pt).ok_or_else(bad)?;
                match rustfig_model::BoxFrame::of(&pts) {
                    Some(f) if f.half_w >= 0.5 && f.half_h >= 0.5 => pl.points = pts,
                    _ => return Err(EngineError::bad_params("box corners must not coincide")),
                }
                return Ok(json!({}));
            }
            let opposite = pl.points.get((idx + 2) % 4).copied().ok_or_else(bad)?;
            // Keep the vertex order so the moved corner stays at `idx`.
            let r = Rect::new(opposite, pt);
            // The Fig writer rounds coordinates to integers, so a box
            // smaller than half a unit would be written (and read back)
            // as a zero-size box and dropped.
            if r.width().round() <= 0.0 || r.height().round() <= 0.0 {
                return Err(EngineError::bad_params("box corners must not coincide"));
            }
            pl.points = r.corners().to_vec();
        }
        ObjectKind::Polyline(pl) => *pl.points.get_mut(idx).ok_or_else(bad)? = pt,
        ObjectKind::Spline(s) => *s.points.get_mut(idx).ok_or_else(bad)? = pt,
        ObjectKind::Arc(a) => {
            *a.points.get_mut(idx).ok_or_else(bad)? = pt;
            let before = a.clone();
            a.refit();
            if rustfig_geom::arc_from_three_points(a.points[0], a.points[1], a.points[2]).is_none() {
                *a = before;
                return Err(EngineError::bad_params("arc points must not be collinear"));
            }
        }
        ObjectKind::Ellipse(el) => {
            // Point 0 is the center, point 1 the corner of the bounding box.
            match idx {
                0 => {
                    let d = pt - el.center;
                    el.center = pt;
                    el.start = el.start + d;
                    el.end = el.end + d;
                }
                1 => {
                    let d = pt - el.center;
                    let radii = if el.kind.is_circle() {
                        Point::new(d.len(), d.len())
                    } else {
                        Point::new(d.x.abs(), d.y.abs())
                    };
                    // xfig leaves a radius 0 (the point on the center, or in
                    // line with it): an ellipse that draws nothing.
                    if radii.x < 1.0 || radii.y < 1.0 {
                        return Err(EngineError::bad_params(
                            "the ellipse would have no size: move the point away from the center",
                        ));
                    }
                    el.radii = radii;
                    el.end = pt;
                }
                _ => return Err(bad()),
            }
        }
        _ => return Err(bad()),
    }
    Ok(json!({}))
}

fn pt_list(p: &Value, key: &str) -> Result<Option<Vec<Point>>, EngineError> {
    let Some(v) = super::param(p, key) else { return Ok(None) };
    let arr = v
        .as_array()
        .ok_or_else(|| EngineError::bad_params(format!("{key} must be an array of [x, y]")))?;
    let mut out = Vec::new();
    for item in arr {
        let xy = item.as_array().filter(|a| a.len() == 2);
        let (Some(x), Some(y)) = (
            xy.and_then(|a| a.first()).and_then(Value::as_f64),
            xy.and_then(|a| a.get(1)).and_then(Value::as_f64),
        ) else {
            return Err(EngineError::bad_params(format!("{key} must be an array of [x, y]")));
        };
        if !x.is_finite() || !y.is_finite() || x.abs() > 1.0e7 || y.abs() > 1.0e7 {
            return Err(EngineError::bad_params("coordinate out of range"));
        }
        out.push(Point::new(x, y));
    }
    Ok(Some(out))
}

/// xfig's edit panel rows for positions (`get_new_*_values` in `e_edit.c`).
fn set_geometry(e: &mut Engine, p: &Value) -> CmdResult {
    let id = ObjectId(
        super::param(p, "id")
            .and_then(Value::as_u64)
            .ok_or_else(|| EngineError::bad_params("id is required"))?,
    );
    let points = pt_list(p, "points")?;
    let radii = match super::param(p, "radii") {
        Some(v) => {
            let a = v.as_array().filter(|a| a.len() == 2);
            match (
                a.and_then(|a| a.first()).and_then(Value::as_f64),
                a.and_then(|a| a.get(1)).and_then(Value::as_f64),
            ) {
                (Some(x), Some(y)) if x.is_finite() && y.is_finite() => {
                    Some(Point::new(x.abs().min(1.0e7), y.abs().min(1.0e7)))
                }
                _ => return Err(EngineError::bad_params("radii must be [rx, ry]")),
            }
        }
        None => None,
    };
    let angle = opt_num(p, "angle")?;
    let shapes: Option<Vec<f64>> = match super::param(p, "shapes") {
        None => None,
        Some(v) => Some(
            v.as_array()
                .ok_or_else(|| EngineError::bad_params("shapes must be an array of numbers"))?
                .iter()
                .map(|x| x.as_f64().filter(|f| f.is_finite()).map(|f| f.clamp(-1.0, 1.0)))
                .collect::<Option<Vec<f64>>>()
                .ok_or_else(|| EngineError::bad_params("shapes must be an array of numbers"))?,
        ),
    };
    let resize = opt_bool(p, "resize")?.unwrap_or(false);
    let bad = |m: &str| EngineError::bad_params(m.to_string());
    // A compound's corners are those of its geometry, without line widths
    // (xfig's `nwcorner` and `secorner`, which the panel shows).
    let old_bounds = match e.doc().get(id) {
        Some(o) if matches!(o.kind, ObjectKind::Compound(_)) => Some(o.geometry_bbox()),
        _ => None,
    };
    let o = e
        .doc_mut()
        .get_mut(id)
        .ok_or_else(|| EngineError::not_found("no such object"))?;
    let mut new = o.clone();
    match &mut new.kind {
        // A tilted box (V16): its four corners, still a rectangle.
        ObjectKind::Polyline(pl) if pl.is_tilted_box() => {
            if let Some(pts) = &points {
                match rustfig_model::BoxFrame::of(pts) {
                    Some(f) if pts.len() == 4 && f.half_w >= 0.5 && f.half_h >= 0.5 => pl.points = pts.clone(),
                    _ => return Err(bad("a tilted box needs its four corners, as a rectangle")),
                }
            }
        }
        ObjectKind::Polyline(pl) if pl.kind.is_rect() => {
            if let Some(pts) = &points {
                let (Some(a), Some(b)) = (pts.first(), pts.get(1)) else {
                    return Err(bad("two corners are required"));
                };
                // xfig deletes a zero-size box when it reads the file.
                if a.x == b.x || a.y == b.y {
                    return Err(bad("a box needs a width and a height"));
                }
                pl.points = vec![*a, Point::new(b.x, a.y), *b, Point::new(a.x, b.y)];
            }
        }
        ObjectKind::Polyline(pl) => {
            if let Some(pts) = points {
                if pts.len() != pl.points.len() {
                    if !resize || !matches!(pl.kind, PolyKind::Polyline | PolyKind::Polygon) {
                        return Err(bad("the number of points cannot change"));
                    }
                    if pts.is_empty() {
                        return Err(bad("a line needs at least one point"));
                    }
                }
                // xfig deletes a polygon with fewer than 3 distinct points.
                if pl.kind == PolyKind::Polygon && distinct_run(&pts) < 3 {
                    return Err(bad("a polygon needs at least 3 distinct points"));
                }
                pl.points = pts;
            }
        }
        ObjectKind::Spline(s) => {
            if let Some(pts) = points {
                if pts.len() != s.points.len() {
                    if !resize {
                        return Err(bad("the number of points cannot change"));
                    }
                    if pts.len() < if s.closed { 3 } else { 2 } {
                        return Err(bad("the spline would have too few points"));
                    }
                    // New points get the kind's own shape factor; `shapes`
                    // below overrides them.
                    let shape = s.kind.default_shape();
                    s.shapes.resize(pts.len(), shape);
                }
                if pts.iter().all(|q| Some(q) == pts.first()) {
                    return Err(bad("a spline needs at least two different points"));
                }
                s.points = pts;
            }
            if let Some(sh) = shapes {
                if sh.len() != s.points.len() {
                    return Err(bad("one shape factor per point is required"));
                }
                // xfig: a factor that is not the kind's own makes it an X-spline.
                let own = match s.kind {
                    SplineKind::Approximated => Some(1.0),
                    SplineKind::Interpolated => Some(-0.5),
                    SplineKind::X => None,
                };
                if let Some(own) = own {
                    let n = sh.len();
                    let differs = sh.iter().enumerate().any(|(i, v)| {
                        let end = !s.closed && (i == 0 || i + 1 == n);
                        // Files from before W22-1 hold -1 for an interpolated spline.
                        let is_own = (*v - own).abs() <= 1e-9
                            || (s.kind == SplineKind::Interpolated && (*v + 1.0).abs() <= 1e-9);
                        !end && !is_own
                    });
                    if differs {
                        s.kind = SplineKind::X;
                    }
                }
                s.shapes = sh;
                if !s.closed {
                    if let Some(f) = s.shapes.first_mut() {
                        *f = 0.0;
                    }
                    if let Some(l) = s.shapes.last_mut() {
                        *l = 0.0;
                    }
                }
            }
        }
        ObjectKind::Arc(a) => {
            if let Some(pts) = points {
                let [p0, p1, p2] = pts.as_slice() else {
                    return Err(bad("three points are required"));
                };
                let (p0, p1, p2) = (*p0, *p1, *p2);
                if rustfig_geom::arc_from_three_points(p0, p1, p2).is_none() {
                    return Err(bad("arc points must not be collinear"));
                }
                a.points = [p0, p1, p2];
                a.refit();
            }
        }
        ObjectKind::Ellipse(el) => {
            if let Some(c) = points.as_ref().and_then(|v| v.first()) {
                el.center = *c;
            }
            if let Some(r) = radii {
                if r.x < 1.0 || (!el.kind.is_circle() && r.y < 1.0) {
                    return Err(bad("radii must be above zero"));
                }
                el.radii = if el.kind.is_circle() { Point::new(r.x, r.x) } else { r };
            }
            if let Some(a) = angle {
                el.angle = a.to_radians().rem_euclid(std::f64::consts::TAU);
            }
            use rustfig_model::EllipseKind as K;
            el.start = match el.kind {
                K::EllipseRadii | K::CircleRadius => el.center,
                K::EllipseDiameter | K::CircleDiameter => Point::new(el.center.x - el.radii.x, el.center.y),
            };
            el.end = Point::new(el.center.x + el.radii.x, el.center.y);
        }
        ObjectKind::Text(t) => {
            if let Some(c) = points.as_ref().and_then(|v| v.first()) {
                t.origin = *c;
            }
        }
        ObjectKind::Path(_) => {
            if points.is_some() {
                return Err(bad("a path's points cannot be set here"));
            }
        }
        // A curve's points move with their handles.
        ObjectKind::Bezier(b) => {
            if let Some(pts) = &points {
                if pts.len() != b.nodes.len() {
                    return Err(bad("the number of points cannot change"));
                }
                for (n, p) in b.nodes.iter_mut().zip(pts) {
                    let d = *p - n.at;
                    n.at = *p;
                    n.handle_in = n.handle_in + d;
                    n.handle_out = n.handle_out + d;
                }
            }
        }
        ObjectKind::Compound(_) => {
            // xfig's `get_new_compound_values`: translate to the new
            // top-left corner, then scale about it to the bottom-right one.
            let corners = || bad("a compound needs its top-left and bottom-right corners");
            let Some(pts) = &points else { return Err(corners()) };
            let (Some(nw), Some(se)) = (pts.first(), pts.get(1)) else {
                return Err(corners());
            };
            let Some(b) = old_bounds.filter(|b| !b.is_empty()) else {
                return Err(bad("the compound has no extent"));
            };
            let ratio = |new: f64, old: f64| if old.abs() < 1e-9 { 1.0 } else { new / old };
            let sx = ratio(se.x - nw.x, b.max.x - b.min.x);
            let sy = ratio(se.y - nw.y, b.max.y - b.min.y);
            if sx.abs() < 1e-6 || sy.abs() < 1e-6 || sx.abs() > 1e6 || sy.abs() > 1e6 {
                return Err(bad("the compound's size must not be zero"));
            }
            new.translate(nw.x - b.min.x, nw.y - b.min.y);
            if (sx - 1.0).abs() > 1e-12 || (sy - 1.0).abs() > 1e-12 {
                new.transform(&Affine::about(Affine::scale(sx, sy), *nw), true);
            }
        }
    }
    *o = new;
    Ok(json!({}))
}

/// Number of points after dropping consecutive repeats.
fn distinct_run(pts: &[Point]) -> usize {
    let mut n = 0;
    let mut last = None;
    for p in pts {
        if last != Some(*p) {
            n += 1;
        }
        last = Some(*p);
    }
    n
}
