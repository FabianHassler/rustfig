//! Colors: parsing hex and X11 names, the figure's own colors by name
//! (define, rename, set, delete, list; V3, decided 2026-12-26), recently
//! used colors.
// Ported from xfig src/w_color.c (xfig license, see LICENSE-xfig): the HSV
// conversion.

use super::{always, num, opt_num, opt_str, string, CmdResult, Command};
use crate::{Engine, EngineError};
use rustfig_model::{Color, ColorId, Rgb};
use serde_json::{json, Value};

pub(super) fn commands() -> Vec<Command> {
    vec![
        Command {
            id: "color.parse",
            label: "Parse color",
            menu: "",
            shortcut: "",
            params: "{\"text\": \"#rrggbb\" | \"#rgb\" | X11 color name}  — {\"rgb\": \"#rrggbb\", \"r\", \"g\", \"b\", \"h\" (0-360), \"s\", \"v\" (0-100), \"name\"?: the X11 name of exactly that color}",
            mutates: false,
            enabled: always,
            run: parse,
        },
        Command {
            id: "color.from_hsv",
            label: "Color from HSV",
            menu: "",
            shortcut: "",
            params: "{\"h\": 0-360, \"s\": 0-100, \"v\": 0-100}  — the same reply as color.parse",
            mutates: false,
            enabled: always,
            run: from_hsv,
        },
        Command {
            id: "color.names",
            label: "X11 color names",
            menu: "",
            shortcut: "",
            params: "{\"prefix\"?: string, \"limit\"?: 1-1000 (default 50)}  — {\"names\": [...]} the X11 names starting with the prefix (any case)",
            mutates: false,
            enabled: always,
            run: names,
        },
        Command {
            id: "color.define",
            label: "Define figure color",
            menu: "",
            shortcut: "",
            params: "{\"name\": string, \"rgb\": \"#rrggbb\" | X11 name}  — adds a color to the figure under that name (a letter, then letters, digits, - _ .); objects then use it by name; returns {\"color\": name}",
            mutates: true,
            enabled: always,
            run: define,
        },
        Command {
            id: "color.rename",
            label: "Rename figure color",
            menu: "",
            shortcut: "",
            params: "{\"color\": name, \"name\": new name}  — the objects using it keep it",
            mutates: true,
            enabled: always,
            run: rename,
        },
        Command {
            id: "color.set",
            label: "Change figure color",
            menu: "",
            shortcut: "",
            params: "{\"color\": name, \"rgb\": \"#rrggbb\" | X11 name}  — gives a figure color a new value; every object using it changes with it",
            mutates: true,
            enabled: always,
            run: set,
        },
        Command {
            id: "color.delete",
            label: "Delete figure color",
            menu: "",
            shortcut: "",
            params: "{\"color\": name}  — removes a figure color; objects using it keep its value, unnamed",
            mutates: true,
            enabled: always,
            run: delete,
        },
        Command {
            id: "color.list",
            label: "Figure colors",
            menu: "",
            shortcut: "",
            params: "{}  — {\"colors\": [{\"name\", \"rgb\", \"used\": bool}, …]} the figure's own colors, in order",
            mutates: false,
            enabled: always,
            run: list,
        },
        Command {
            id: "color.recent",
            label: "Recent colors",
            menu: "",
            shortcut: "",
            params: "{}  — {\"colors\": [\"#rrggbb\", …]} the colors used lately, newest first (kept in the preferences)",
            mutates: false,
            enabled: always,
            run: recent,
        },
        Command {
            id: "color.use",
            label: "Note color as used",
            menu: "",
            shortcut: "",
            params: "{\"color\": name | \"#rrggbb\" | X11 name}  — puts the color first in the recent colors",
            mutates: false,
            enabled: always,
            run: use_color,
        },
    ]
}

fn rgb_param(p: &Value, key: &str) -> Result<Rgb, EngineError> {
    let s = string(p, key)?;
    if s.chars().count() > 64 {
        return Err(EngineError::bad_params("color text too long"));
    }
    rustfig_model::x_color(s.trim())
        .ok_or_else(|| EngineError::bad_params(format!("{s:?} is neither #rrggbb nor an X11 color name")))
}

/// RGB to hue (0-360), saturation and value (0-100).
pub fn to_hsv(c: Rgb) -> (f64, f64, f64) {
    let (r, g, b) = (f64::from(c.r) / 255.0, f64::from(c.g) / 255.0, f64::from(c.b) / 255.0);
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let d = max - min;
    let h = if d == 0.0 {
        0.0
    } else if max == r {
        60.0 * ((g - b) / d).rem_euclid(6.0)
    } else if max == g {
        60.0 * ((b - r) / d + 2.0)
    } else {
        60.0 * ((r - g) / d + 4.0)
    };
    let s = if max == 0.0 { 0.0 } else { d / max };
    (h, s * 100.0, max * 100.0)
}

/// Hue (0-360), saturation and value (0-100) to RGB.
pub fn from_hsv_values(h: f64, s: f64, v: f64) -> Rgb {
    let h = if h.is_finite() { h.rem_euclid(360.0) / 60.0 } else { 0.0 };
    let s = (s / 100.0).clamp(0.0, 1.0);
    let v = (v / 100.0).clamp(0.0, 1.0);
    let c = v * s;
    let x = c * (1.0 - (h % 2.0 - 1.0).abs());
    let (r, g, b) = match h as u32 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    let m = v - c;
    let byte = |f: f64| ((f + m) * 255.0).round().clamp(0.0, 255.0) as u8;
    Rgb::new(byte(r), byte(g), byte(b))
}

fn describe(c: Rgb) -> Value {
    let (h, s, v) = to_hsv(c);
    let name = rustfig_model::x_color_names().find(|n| rustfig_model::x_color(n) == Some(c));
    let mut m =
        json!({"rgb": c.to_hex(), "r": c.r, "g": c.g, "b": c.b, "h": h.round(), "s": s.round(), "v": v.round()});
    if let (Some(name), Some(o)) = (name, m.as_object_mut()) {
        o.insert("name".into(), json!(name));
    }
    m
}

fn parse(_: &mut Engine, p: &Value) -> CmdResult {
    Ok(describe(rgb_param(p, "text")?))
}

fn from_hsv(_: &mut Engine, p: &Value) -> CmdResult {
    Ok(describe(from_hsv_values(num(p, "h")?, num(p, "s")?, num(p, "v")?)))
}

fn names(_: &mut Engine, p: &Value) -> CmdResult {
    let prefix = opt_str(p, "prefix")?.unwrap_or("").to_ascii_lowercase();
    let limit = opt_num(p, "limit")?.unwrap_or(50.0).clamp(1.0, 1000.0) as usize;
    let list: Vec<&str> = rustfig_model::x_color_names()
        .filter(|n| n.to_ascii_lowercase().starts_with(&prefix))
        .take(limit)
        .collect();
    Ok(json!({ "names": list }))
}

/// The figure color a parameter names.
fn figure_color(e: &Engine, p: &Value, key: &str) -> Result<ColorId, EngineError> {
    let name = string(p, key)?;
    e.doc()
        .colors
        .iter()
        .find(|f| f.name == name)
        .map(|f| f.id)
        .ok_or_else(|| EngineError::bad_params(format!("the figure has no color named {name:?}")))
}

fn color_error(err: rustfig_model::ColorError) -> EngineError {
    EngineError::bad_params(err.to_string())
}

fn note_recent(e: &mut Engine, rgb: Rgb) {
    e.prefs.add_recent_color(&rgb.to_hex());
    e.prefs_dirty = true;
}

fn define(e: &mut Engine, p: &Value) -> CmdResult {
    let name = string(p, "name")?;
    let rgb = rgb_param(p, "rgb")?;
    e.doc_mut().define_color(name.trim(), rgb).map_err(color_error)?;
    note_recent(e, rgb);
    Ok(json!({"color": name.trim()}))
}

fn rename(e: &mut Engine, p: &Value) -> CmdResult {
    let id = figure_color(e, p, "color")?;
    let name = string(p, "name")?;
    e.doc_mut().rename_color(id, name.trim()).map_err(color_error)?;
    Ok(json!({"color": name.trim()}))
}

fn set(e: &mut Engine, p: &Value) -> CmdResult {
    let id = figure_color(e, p, "color")?;
    let rgb = rgb_param(p, "rgb")?;
    e.doc_mut().set_color(id, rgb).map_err(color_error)?;
    note_recent(e, rgb);
    Ok(json!({"color": string(p, "color")?, "rgb": rgb.to_hex()}))
}

fn delete(e: &mut Engine, p: &Value) -> CmdResult {
    let id = figure_color(e, p, "color")?;
    e.doc_mut().delete_color(id).map_err(color_error)?;
    Ok(json!({"deleted": string(p, "color")?}))
}

fn list(e: &mut Engine, _: &Value) -> CmdResult {
    let used = e.doc().used_colors();
    let colors: Vec<Value> = e
        .doc()
        .colors
        .iter()
        .map(|f| json!({"name": f.name, "rgb": f.rgb.to_hex(), "used": used.contains(&Color::Named(f.id))}))
        .collect();
    Ok(json!({ "colors": colors }))
}

fn recent(e: &mut Engine, _: &Value) -> CmdResult {
    Ok(json!({"colors": e.prefs.rustfig.recent_colors}))
}

fn use_color(e: &mut Engine, p: &Value) -> CmdResult {
    let key = if super::param(p, "rgb").is_some() {
        "rgb"
    } else {
        "color"
    };
    let text = string(p, key)?;
    let c = e
        .doc()
        .parse_color(&text)
        .ok_or_else(|| EngineError::bad_params(format!("{text:?} is not a color")))?;
    let rgb = e.doc().rgb(c);
    note_recent(e, rgb);
    Ok(json!({"rgb": rgb.to_hex()}))
}
