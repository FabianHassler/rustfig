//! The keys the user rebinds (Settings › Keys; V20, decided 2026-12-25):
//! every command's key may be changed or removed; what is not changed keeps
//! the command's own key (`cmd::Command::shortcut`, `menus::UI_COMMANDS`).
//!
//! The changes live per UI thread (the app and each test harness have their
//! own): the menus, the shortcut sheet, tooltips and the key handling read
//! [`shortcut`]. Keys are specs as the commands write them ("Ctrl+Shift+Z",
//! Ctrl = the platform's command key, "Alt" = Alt/Option, a plain letter for
//! a mode), kept in one normal form so equal keys compare equal.

use crate::menus::{self, UI_COMMANDS};
use rustfig_engine::cmd;
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};

/// Most changed keys kept (a settings file can't grow the table).
pub const MAX_CHANGES: usize = 2000;

thread_local! {
    /// Command id → its key ("" = no key), where the user changed it.
    static CHANGES: RefCell<BTreeMap<String, &'static str>> = const { RefCell::new(BTreeMap::new()) };
    /// The specs handed out (each normal form once, so the table stays small).
    static SPECS: RefCell<BTreeSet<&'static str>> = const { RefCell::new(BTreeSet::new()) };
}

/// A spec as a `&'static str`: specs are few (keys × modifiers), so each
/// normal form is stored once for the run.
fn intern(spec: &str) -> &'static str {
    SPECS.with(|s| {
        let mut s = s.borrow_mut();
        if let Some(k) = s.get(spec) {
            return *k;
        }
        let k: &'static str = Box::leak(spec.to_string().into_boxed_str());
        s.insert(k);
        k
    })
}

/// The command's own key, or `None` for an unknown command.
pub fn default_shortcut(id: &str) -> Option<&'static str> {
    cmd::find(id)
        .map(|c| c.shortcut)
        .or_else(|| menus::find_ui(id).map(|c| c.shortcut))
}

/// The key command `id` has now ("" for none).
pub fn shortcut(id: &str) -> &'static str {
    CHANGES
        .with(|c| c.borrow().get(id).copied())
        .or_else(|| default_shortcut(id))
        .unwrap_or("")
}

/// Whether the user changed the key of `id`.
pub fn is_changed(id: &str) -> bool {
    CHANGES.with(|c| c.borrow().contains_key(id))
}

/// Every command with its key now, those without a key included: the
/// engine's commands, then the UI's.
pub fn all() -> Vec<(&'static str, &'static str)> {
    cmd::all()
        .iter()
        .map(|c| c.id)
        .chain(UI_COMMANDS.iter().map(|c| c.id))
        .map(|id| (id, shortcut(id)))
        .collect()
}

/// `spec` in its normal form (modifiers in the order Ctrl, Alt, Shift, then
/// the key as the commands name it), or why it is not a key.
pub fn normalize(spec: &str) -> Result<String, String> {
    let spec = spec.trim();
    if spec.is_empty() {
        return Ok(String::new());
    }
    // Modifier names in any case, a letter in either.
    let parts: Vec<String> = spec
        .split('+')
        .map(|p| match p.to_ascii_lowercase().as_str() {
            "ctrl" | "cmd" | "command" => "Ctrl".to_string(),
            "alt" | "option" => "Alt".to_string(),
            "shift" => "Shift".to_string(),
            _ if p.chars().count() == 1 => p.to_ascii_uppercase(),
            _ => p.to_string(),
        })
        .collect();
    let spec = parts.join("+");
    let spec = spec.as_str();
    let k = menus::parse_shortcut(spec).ok_or_else(|| format!("{spec:?} is not a key"))?;
    Ok(spec_of(k.modifiers, k.logical_key))
}

/// The spec of a key press (Ctrl = the platform's command key).
pub fn spec_of(m: egui::Modifiers, key: egui::Key) -> String {
    let mut parts: Vec<&str> = Vec::new();
    if m.command {
        parts.push("Ctrl");
    }
    if m.alt {
        parts.push("Alt");
    }
    if m.shift {
        parts.push("Shift");
    }
    let name = match key {
        egui::Key::Plus => "",
        egui::Key::Equals => "=",
        egui::Key::Minus => "-",
        egui::Key::Quote => "'",
        egui::Key::Comma => ",",
        egui::Key::ArrowUp => "Up",
        egui::Key::ArrowDown => "Down",
        k => k.name(),
    };
    parts.push(name);
    let s = parts.join("+");
    // "Ctrl+" + the plus key reads "Ctrl++"; the plus key alone "+".
    if name.is_empty() {
        format!("{s}+")
    } else {
        s
    }
}

/// Give command `id` the key `spec` ("" removes its key); its own key
/// removes the change.
pub fn set(id: &str, spec: &str) -> Result<(), String> {
    let Some(def) = default_shortcut(id) else {
        return Err(format!("unknown command {id}"));
    };
    let spec = normalize(spec)?;
    let def = normalize(def).unwrap_or_default();
    CHANGES.with(|c| {
        let mut c = c.borrow_mut();
        if spec == def {
            c.remove(id);
        } else if c.len() >= MAX_CHANGES && !c.contains_key(id) {
            return Err("too many changed keys".to_string());
        } else {
            let id = cmd::find(id)
                .map(|c| c.id)
                .or_else(|| menus::find_ui(id).map(|c| c.id))
                .unwrap_or("");
            c.insert(id.to_string(), intern(&spec));
        }
        Ok(())
    })
}

/// Every command back to its own key.
pub fn reset_all() {
    CHANGES.with(|c| c.borrow_mut().clear());
}

/// The changes as the settings file keeps them (id → key, "" = none).
pub fn changes() -> BTreeMap<String, String> {
    CHANGES.with(|c| c.borrow().iter().map(|(k, v)| (k.clone(), v.to_string())).collect())
}

/// Replace the changes with those of the settings file; returns a message
/// per entry left out (an unknown command, not a key).
pub fn load(map: &BTreeMap<String, String>) -> Vec<String> {
    reset_all();
    let mut bad = Vec::new();
    for (id, spec) in map.iter().take(MAX_CHANGES) {
        if let Err(e) = set(id, spec) {
            bad.push(format!("Keys: {id}: {e}"));
        }
    }
    bad
}

/// The key as a comparable value (modifiers and key), `None` for none.
fn parsed(spec: &str) -> Option<(bool, bool, bool, egui::Key)> {
    if spec.trim().is_empty() {
        return None;
    }
    let k = menus::parse_shortcut(spec)?;
    Some((k.modifiers.command, k.modifiers.alt, k.modifiers.shift, k.logical_key))
}

/// The other commands with the same key as `id` now.
pub fn conflicts_of(id: &str) -> Vec<&'static str> {
    let Some(mine) = parsed(shortcut(id)) else {
        return Vec::new();
    };
    all()
        .into_iter()
        .filter(|(other, s)| *other != id && parsed(s) == Some(mine))
        .map(|(other, _)| other)
        .collect()
}

/// Every key two or more commands have now, with those commands.
pub fn conflicts() -> Vec<(&'static str, Vec<&'static str>)> {
    let mut by_key: BTreeMap<String, (&'static str, Vec<&'static str>)> = BTreeMap::new();
    for (id, s) in all() {
        if let Some(k) = parsed(s) {
            by_key.entry(format!("{k:?}")).or_insert((s, Vec::new())).1.push(id);
        }
    }
    by_key.into_values().filter(|(_, ids)| ids.len() > 1).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_key_changes_is_removed_and_comes_back() {
        reset_all();
        assert_eq!(shortcut("edit.undo"), "Ctrl+Z");
        set("edit.undo", "shift+ctrl+u").unwrap();
        assert_eq!(shortcut("edit.undo"), "Ctrl+Shift+U");
        assert!(is_changed("edit.undo"));
        set("edit.undo", "").unwrap();
        assert_eq!(shortcut("edit.undo"), "");
        set("edit.undo", "Ctrl+Z").unwrap();
        assert!(!is_changed("edit.undo"), "its own key is no change");
        assert!(set("no.such", "A").is_err());
        assert!(set("edit.undo", "Ctrl+Nope").is_err());
        reset_all();
    }

    #[test]
    fn the_same_key_twice_is_a_conflict() {
        reset_all();
        assert!(conflicts().is_empty(), "{:?}", conflicts());
        let redo = shortcut("edit.redo");
        set("edit.undo", redo).unwrap();
        assert_eq!(conflicts_of("edit.undo"), ["edit.redo"]);
        assert_eq!(conflicts().len(), 1);
        reset_all();
    }

    #[test]
    fn specs_read_back() {
        for (m, k) in [
            (egui::Modifiers::COMMAND, egui::Key::Plus),
            (egui::Modifiers::NONE, egui::Key::Plus),
            (egui::Modifiers::SHIFT, egui::Key::C),
            (egui::Modifiers::COMMAND | egui::Modifiers::ALT, egui::Key::Comma),
            (egui::Modifiers::NONE, egui::Key::F5),
            (egui::Modifiers::NONE, egui::Key::ArrowUp),
        ] {
            let s = spec_of(m, k);
            let back = menus::parse_shortcut(&s).unwrap_or_else(|| panic!("{s}"));
            assert_eq!((back.modifiers.command, back.logical_key), (m.command, k), "{s}");
        }
        let mut map = BTreeMap::new();
        map.insert("edit.undo".to_string(), "Ctrl+U".to_string());
        map.insert("no.such".to_string(), "A".to_string());
        assert_eq!(load(&map).len(), 1);
        assert_eq!(changes().len(), 1);
        reset_all();
    }
}
