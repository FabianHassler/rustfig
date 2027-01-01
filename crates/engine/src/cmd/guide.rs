//! Kept guides (Guide mode, V16 step 7b; modes.md A10): help lines and
//! circles saved with the figure (Fig 4 `guides`), drawn on the canvas,
//! never exported.

use super::{always, opt_num, string, CmdResult, Command};
use crate::{Engine, EngineError};
use rustfig_model::{Guide, MAX_GUIDES};
use serde_json::{json, Value};

/// Guide coordinates stay within this (Fig units, about 14 km).
const MAX_COORD: f64 = 1.0e9;

fn has_guides(e: &Engine) -> bool {
    !e.doc().guides.is_empty()
}

pub(super) fn commands() -> Vec<Command> {
    vec![
        Command {
            id: "guide.add",
            label: "Add guide",
            menu: "",
            shortcut: "",
            params: "{\"kind\": \"line\" (\"x1\", \"y1\", \"x2\", \"y2\": endless through the two points) | \"circle\" (\"cx\", \"cy\", \"r\") | \"horizontal\" (\"y\") | \"vertical\" (\"x\"), Fig units, rounded to whole units}  — keep a guide with the figure: drawn on the canvas, saved in the file, never exported; Guide mode's buttons. Returns {\"index\"}",
            mutates: true,
            enabled: always,
            run: add,
        },
        Command {
            id: "guide.remove",
            label: "Remove guide",
            menu: "",
            shortcut: "",
            params: "{\"index\": the guide's place in `guide.list`} or {\"x\", \"y\": the guide nearest this point within \"tolerance\"? (Fig units; default the pick tolerance)}  — remove one guide (Delete mode's click on a guide). Returns {\"removed\": index}",
            mutates: true,
            enabled: has_guides,
            run: remove,
        },
        Command {
            id: "guide.clear",
            label: "Clear guides",
            menu: "View",
            shortcut: "",
            params: "{}  — remove every guide of the figure (View › Guides › Clear); one undo step",
            mutates: true,
            enabled: has_guides,
            run: |e, _| {
                let n = e.doc().guides.len();
                if n > 0 {
                    e.doc_mut().guides.clear();
                }
                Ok(json!({"removed": n}))
            },
        },
        Command {
            id: "guide.list",
            label: "List guides",
            menu: "",
            shortcut: "",
            params: "{}  — the figure's guides: [{\"kind\", and its numbers}, ...] in Fig units",
            mutates: false,
            enabled: always,
            run: |e, _| Ok(json!({"guides": e.doc().guides, "shown": e.show_guides})),
        },
        Command {
            id: "view.toggle_guides",
            label: "Show guides",
            menu: "View",
            shortcut: "",
            params: "{\"on\"?: bool}  — draw the figure's guides on the canvas or hide them (View › Guides › Show); they stay in the figure either way",
            mutates: false,
            enabled: always,
            run: |e, p| {
                e.show_guides = super::opt_bool(p, "on")?.unwrap_or(!e.show_guides);
                e.bump_revision();
                Ok(json!({"shown": e.show_guides}))
            },
        },
    ]
}

fn coord(p: &Value, key: &str) -> Result<f64, EngineError> {
    let v = super::num(p, key)?;
    if !(v.is_finite() && v.abs() <= MAX_COORD) {
        return Err(EngineError::bad_params(format!(
            "{key} must be a number within ±{MAX_COORD}"
        )));
    }
    // Whole Fig units, as objects and Fig 4 files keep them.
    Ok(v.round())
}

/// The guide `p` describes.
pub(crate) fn guide_of(p: &Value) -> Result<Guide, EngineError> {
    let kind = string(p, "kind")?;
    let g = match kind.as_str() {
        "line" => Guide::Line {
            x1: coord(p, "x1")?,
            y1: coord(p, "y1")?,
            x2: coord(p, "x2")?,
            y2: coord(p, "y2")?,
        },
        "circle" => Guide::Circle {
            cx: coord(p, "cx")?,
            cy: coord(p, "cy")?,
            r: coord(p, "r")?,
        },
        "horizontal" => Guide::Horizontal { y: coord(p, "y")? },
        "vertical" => Guide::Vertical { x: coord(p, "x")? },
        k => {
            return Err(EngineError::bad_params(format!(
                "kind {k:?}: use line, circle, horizontal or vertical"
            )))
        }
    };
    if !g.is_valid() {
        return Err(EngineError::bad_params(match g {
            Guide::Line { .. } => "a guide line needs two different points",
            _ => "a guide circle needs a radius above 0",
        }));
    }
    Ok(g)
}

fn add(e: &mut Engine, p: &Value) -> CmdResult {
    let g = guide_of(p)?;
    if e.doc().guides.len() >= MAX_GUIDES {
        return Err(EngineError::bad_params(format!(
            "a figure keeps at most {MAX_GUIDES} guides"
        )));
    }
    e.doc_mut().guides.push(g);
    // A new guide is meant to be seen.
    e.show_guides = true;
    Ok(json!({"index": e.doc().guides.len() - 1}))
}

fn remove(e: &mut Engine, p: &Value) -> CmdResult {
    let index = match super::param(p, "index") {
        Some(v) => {
            let i = v
                .as_u64()
                .ok_or_else(|| EngineError::bad_params("index must be a whole number"))?;
            usize::try_from(i).ok().filter(|&i| i < e.doc().guides.len())
        }
        None => {
            let (x, y) = (super::num(p, "x")?, super::num(p, "y")?);
            let tol = match opt_num(p, "tolerance")? {
                Some(t) => t.clamp(0.0, 1.0e6),
                None => e.pick_tolerance(),
            };
            e.guide_at(rustfig_geom::Point::new(x, y), tol)
        }
    };
    let i = index.ok_or_else(|| EngineError::bad_params("no such guide"))?;
    e.doc_mut().guides.remove(i);
    Ok(json!({"removed": i}))
}

impl Engine {
    /// The shown guide nearest `p` within `tol`, the last added first.
    pub fn guide_at(&self, p: rustfig_geom::Point, tol: f64) -> Option<usize> {
        if !self.show_guides || !(p.x.is_finite() && p.y.is_finite()) {
            return None;
        }
        let mut best: Option<(f64, usize)> = None;
        for (i, g) in self.doc().guides.iter().enumerate().rev() {
            let d = g.distance(p);
            if d <= tol && best.is_none_or(|(bd, _)| d < bd) {
                best = Some((d, i));
            }
        }
        best.map(|(_, i)| i)
    }
}
