//! The Export panel's commands (W10-4, W10-11): its values per language,
//! fit to page, and the figure's page settings.

use super::{always, has_objects, opt_bool, opt_str, string, CmdResult, Command};
use crate::export::languages::language;
use crate::export_panel::{figure_size, fit_page, named_for, store_named};
use crate::{Engine, EngineError};
use rustfig_model::Orientation;
use serde_json::{json, Map, Value};

pub(super) fn commands() -> Vec<Command> {
    vec![
        Command {
            id: "export.settings",
            label: "Export panel settings",
            menu: "",
            shortcut: "",
            params: "{\"format\": language id, \"settings\"?: {name: value} (the language's export settings, see file.export_formats), \"reset\"?: bool}  — without settings returns the ones kept for the language; settings are laid over them and kept in the settings file across sessions (not in the drawing); reset: true goes back to the defaults. Returns {format, settings} (every setting the language takes). file.export takes \"panel\": true (these settings) or \"panel\": {…} (these, laid over them)",
            mutates: false,
            enabled: always,
            run: settings,
        },
        Command {
            id: "export.fit_page",
            label: "Fit to page",
            menu: "",
            shortcut: "",
            params: "{}  — set the figure's magnification so that it fits the paper (a half inch of margin all round, as xfig's \"Fit to Page\"); returns {magnification, width, height, unit} (the figure's size then)",
            mutates: true,
            enabled: has_objects,
            run: fit,
        },
        Command {
            id: "export.figure_size",
            label: "Figure size",
            menu: "",
            shortcut: "",
            params: "{\"magnification\"?: percent (default: the figure's)}  — the figure's size in the current unit at that magnification: {width, height, unit}",
            mutates: false,
            enabled: always,
            run: size,
        },
        Command {
            id: "doc.set_page",
            label: "Set page options",
            menu: "",
            shortcut: "",
            params: "{\"orientation\"?: landscape|portrait, \"justify\"?: center|flush_left, \"pages\"?: single|multiple}  — the figure's orientation, justification and single/multiple pages (stored in the .fig file; the paper size is doc.set_paper)",
            mutates: true,
            enabled: always,
            run: page,
        },
    ]
}

fn lang_id(p: &Value) -> Result<&'static str, EngineError> {
    let f = string(p, "format")?;
    language(&f)
        .map(|l| l.id)
        .ok_or_else(|| EngineError::bad_params(format!("unknown export language {f:?} (see file.export_formats)")))
}

fn settings(e: &mut Engine, p: &Value) -> CmdResult {
    let id = lang_id(p)?;
    if opt_bool(p, "reset")?.unwrap_or(false) {
        store_named(e, id, &Map::new())?;
    }
    match super::param(p, "settings") {
        None | Some(Value::Null) => {}
        Some(Value::Object(m)) => {
            let mut named = named_for(e, id);
            named.extend(m.clone());
            store_named(e, id, &named)?;
        }
        Some(_) => {
            return Err(EngineError::bad_params(
                "settings must be an object of named export settings",
            ))
        }
    }
    Ok(json!({ "format": id, "settings": named_for(e, id) }))
}

fn fit(e: &mut Engine, _: &Value) -> CmdResult {
    let bounds = e.doc_bounds();
    let s = &e.doc().settings;
    let m = fit_page(&bounds, s.paper, s.orientation == Orientation::Landscape, s.units)
        .ok_or_else(|| EngineError::bad_params("the figure is empty"))?;
    let units = s.units;
    e.doc_mut().settings.magnification = m;
    let (width, height, unit) = figure_size(&bounds, units, m);
    Ok(json!({"magnification": m, "width": width, "height": height, "unit": unit}))
}

fn size(e: &mut Engine, p: &Value) -> CmdResult {
    let m = super::opt_num(p, "magnification")?.unwrap_or(e.doc().settings.magnification);
    if !(m.is_finite() && m > 0.0) {
        return Err(EngineError::bad_params("magnification must be a positive percentage"));
    }
    let (width, height, unit) = figure_size(&e.doc_bounds(), e.doc().settings.units, m);
    Ok(json!({"width": width, "height": height, "unit": unit}))
}

fn page(e: &mut Engine, p: &Value) -> CmdResult {
    let o = opt_str(p, "orientation")?;
    let j = opt_str(p, "justify")?;
    let n = opt_str(p, "pages")?;
    let orientation = match o {
        None => None,
        Some(s) if s.eq_ignore_ascii_case("landscape") => Some(Orientation::Landscape),
        Some(s) if s.eq_ignore_ascii_case("portrait") => Some(Orientation::Portrait),
        Some(s) => return Err(EngineError::bad_params(format!("unknown orientation {s:?}"))),
    };
    let center = match j {
        None => None,
        Some(s) if s.eq_ignore_ascii_case("center") => Some(true),
        Some(s) if s.eq_ignore_ascii_case("flush_left") => Some(false),
        Some(s) => return Err(EngineError::bad_params(format!("unknown justification {s:?}"))),
    };
    let multiple = match n {
        None => None,
        Some(s) if s.eq_ignore_ascii_case("single") => Some(false),
        Some(s) if s.eq_ignore_ascii_case("multiple") => Some(true),
        Some(s) => return Err(EngineError::bad_params(format!("unknown pages {s:?}"))),
    };
    let s = &mut e.doc_mut().settings;
    if let Some(o) = orientation {
        s.orientation = o;
    }
    if let Some(c) = center {
        s.center = c;
    }
    if let Some(m) = multiple {
        s.multiple_pages = m;
    }
    Ok(json!({}))
}
