//! Figure tabs (V15 step 5, `docs/redesign.md` §5): several figures in one
//! window, each with its own undo, view, file name and recovery copy. The
//! current figure lives in the engine; the others wait here as
//! [`rustfig_engine::figures::Figure`]s. The mode, the attributes for new
//! objects, the cut buffer and the settings are the window's.
//!
//! File › New opens a tab; Open opens the file in a tab of its own, or in
//! the current one while it is still blank, or goes to the tab that already
//! shows the file. Closing the last tab leaves a blank figure.

use crate::App;
use rustfig_engine::figures::Figure;

pub struct Tab {
    /// Stays with the figure while tabs move.
    pub uid: u64,
    /// The figure while it waits; `None` for the current one (in the engine).
    fig: Option<Figure>,
    /// The figure's recovery copy while it waits (the current one's is
    /// `App::autosave`).
    #[cfg(not(target_arch = "wasm32"))]
    autosave: Option<crate::autosave::AutoSave>,
}

pub struct Tabs {
    list: Vec<Tab>,
    active: usize,
    next_uid: u64,
    /// Quit: the figures already answered (saved or discarded).
    pub quit_discarded: Vec<u64>,
    /// The tab Open made for its file, with the tab to go back to when the
    /// file doesn't open.
    fresh: Option<(u64, u64)>,
}

impl Default for Tabs {
    fn default() -> Self {
        Tabs {
            list: vec![Tab {
                uid: 0,
                fig: None,
                #[cfg(not(target_arch = "wasm32"))]
                autosave: None,
            }],
            active: 0,
            next_uid: 1,
            quit_discarded: Vec::new(),
            fresh: None,
        }
    }
}

/// What the tab strip shows of a figure.
pub struct TabInfo {
    pub uid: u64,
    /// The file name, or "(untitled)".
    pub name: String,
    pub path: Option<String>,
    pub modified: bool,
    pub active: bool,
}

fn file_name(path: Option<&str>) -> String {
    path.and_then(|p| std::path::Path::new(p).file_name())
        .and_then(|n| n.to_str())
        .unwrap_or("(untitled)")
        .to_string()
}

pub fn count(app: &App) -> usize {
    app.tabs.list.len()
}

pub fn active(app: &App) -> usize {
    app.tabs.active
}

pub fn active_uid(app: &App) -> u64 {
    app.tabs.list.get(app.tabs.active).map_or(0, |t| t.uid)
}

/// The tabs in their order.
pub fn infos(app: &App) -> Vec<TabInfo> {
    app.tabs
        .list
        .iter()
        .enumerate()
        .map(|(i, t)| {
            let (path, modified) = match &t.fig {
                Some(f) => (f.path().map(str::to_string), f.is_modified()),
                None => (app.engine.path().map(str::to_string), app.engine.is_modified()),
            };
            TabInfo {
                uid: t.uid,
                name: file_name(path.as_deref()),
                path,
                modified,
                active: i == app.tabs.active,
            }
        })
        .collect()
}

/// Make tab `i` the current figure.
pub fn select(app: &mut App, i: usize) -> Result<(), String> {
    let n = app.tabs.list.len();
    if i >= n {
        return Err(format!("there is no figure {} (the window has {n})", i + 1));
    }
    let from = app.tabs.active;
    if i == from {
        return Ok(());
    }
    let Some(mut fig) = app.tabs.list.get_mut(i).and_then(|t| t.fig.take()) else {
        return Err("that figure is missing".into());
    };
    // The copy of unsaved work is written before the figure goes to the back.
    #[cfg(not(target_arch = "wasm32"))]
    if let Some(a) = &mut app.autosave {
        a.save_now(&app.engine);
    }
    app.engine.swap_figure(&mut fig);
    #[cfg(not(target_arch = "wasm32"))]
    let waiting = app.tabs.list.get_mut(i).and_then(|t| t.autosave.take());
    if let Some(t) = app.tabs.list.get_mut(from) {
        t.fig = Some(fig);
        #[cfg(not(target_arch = "wasm32"))]
        {
            t.autosave = std::mem::replace(&mut app.autosave, waiting);
        }
    }
    app.tabs.active = i;
    app.file_edit = None;
    // The new figure's file is looked at afresh.
    app.reload.set(app.reload.on);
    Ok(())
}

/// Most figures reopened at start.
pub const MAX_REOPEN: usize = 32;

/// At start without a figure to open (Settings' `reopen_figures`, on by
/// default): the saved figures open at the last quit come back as tabs,
/// the one that was current current again. Files that are gone are left out.
#[cfg(not(target_arch = "wasm32"))]
pub fn reopen_last(app: &mut App) {
    if app.engine.prefs.bool("reopen_figures") == Some(false) || !app.engine.is_blank() || app.engine.path().is_some() {
        return;
    }
    let files = app.engine.prefs.rustfig.open_figures.clone();
    let current = app.engine.prefs.rustfig.open_current;
    let mut opened = Vec::new();
    for f in files.iter().take(MAX_REOPEN) {
        if std::path::Path::new(f).is_file() {
            app.run("app.open", serde_json::json!({ "path": f }));
            if find_path(app, f).is_some() {
                opened.push(f.clone());
            }
        }
    }
    let want = current.and_then(|i| files.get(i)).and_then(|f| find_path(app, f));
    if let Some(i) = want {
        let _ = select(app, i);
    }
}

/// The saved figures open now and which of them is current, for the next
/// start (see [`reopen_last`]).
pub fn open_files(app: &App) -> (Vec<String>, Option<usize>) {
    let infos = infos(app);
    let saved: Vec<&TabInfo> = infos.iter().filter(|t| t.path.is_some()).collect();
    let current = saved.iter().position(|t| t.active);
    (saved.iter().filter_map(|t| t.path.clone()).collect(), current)
}

/// A new blank figure in a tab after the current one, made current.
pub fn new_tab(app: &mut App) {
    let fig = app.engine.blank_figure();
    let uid = app.tabs.next_uid;
    app.tabs.next_uid += 1;
    let at = app.tabs.active + 1;
    app.tabs.list.insert(
        at.min(app.tabs.list.len()),
        Tab {
            uid,
            fig: Some(fig),
            #[cfg(not(target_arch = "wasm32"))]
            autosave: new_autosave(app),
        },
    );
    let _ = select(app, at);
}

#[cfg(not(target_arch = "wasm32"))]
fn new_autosave(app: &App) -> Option<crate::autosave::AutoSave> {
    // Only where recovery is on (it is off in tests without a folder).
    app.autosave.as_ref()?;
    let dir = app.engine.recovery_dir.clone()?;
    Some(crate::autosave::AutoSave::new(dir))
}

/// Close the current figure without asking; the next tab (or the one
/// before) becomes current. The last tab gets a blank figure instead.
pub fn close_active(app: &mut App) {
    let from = app.tabs.active;
    let n = app.tabs.list.len();
    if n <= 1 {
        let mut blank = app.engine.blank_figure();
        app.engine.swap_figure(&mut blank);
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(a) = &mut app.autosave {
            // The closed figure's copy goes; the blank one gets a new one.
            a.finish();
            if let Some(dir) = app.engine.recovery_dir.clone() {
                *a = crate::autosave::AutoSave::new(dir);
            }
        }
        app.file_edit = None;
        return;
    }
    let to = if from + 1 < n { from + 1 } else { from - 1 };
    if select(app, to).is_err() {
        return;
    }
    let closed = app.tabs.list.remove(from);
    #[cfg(not(target_arch = "wasm32"))]
    if let Some(mut a) = closed.autosave {
        a.finish();
    }
    #[cfg(target_arch = "wasm32")]
    let _ = closed;
    if from < app.tabs.active {
        app.tabs.active -= 1;
    }
}

/// Close the current figure, asking first when it has unsaved changes.
pub fn close(app: &mut App) {
    app.guard_unsaved(crate::Pending::Close);
}

/// The tab showing the file `path`, if one does.
pub fn find_path(app: &App, path: &str) -> Option<usize> {
    let same = |p: &str| {
        if p == path {
            return true;
        }
        #[cfg(not(target_arch = "wasm32"))]
        if let (Ok(a), Ok(b)) = (std::fs::canonicalize(p), std::fs::canonicalize(path)) {
            return a == b;
        }
        false
    };
    infos(app).iter().position(|t| t.path.as_deref().is_some_and(same))
}

/// Before Open reads `path` (or a browser file): go to the tab that already
/// shows it (false: nothing to read), else keep a blank current figure or
/// open a new tab for it (true).
pub fn prepare_open(app: &mut App, path: Option<&str>) -> bool {
    if let Some(i) = path.and_then(|p| find_path(app, p)) {
        let _ = select(app, i);
        let name = file_name(path);
        app.info(format!("\"{name}\" is open already"));
        return false;
    }
    app.tabs.fresh = None;
    if !app.engine.is_blank() {
        let back = active_uid(app);
        new_tab(app);
        app.tabs.fresh = Some((active_uid(app), back));
    }
    true
}

/// After Open: a tab made for a file that did not open goes again.
pub fn open_finished(app: &mut App) {
    let Some((fresh, back)) = app.tabs.fresh.take() else {
        return;
    };
    if active_uid(app) == fresh && app.engine.is_blank() {
        close_active(app);
        if let Some(i) = app.tabs.list.iter().position(|t| t.uid == back) {
            let _ = select(app, i);
        }
    }
}

/// The first tab with unsaved changes that Quit must still ask about,
/// the current one first.
pub fn next_unsaved(app: &App) -> Option<usize> {
    let infos = infos(app);
    let asks = |t: &TabInfo| t.modified && !app.tabs.quit_discarded.contains(&t.uid);
    if infos.get(app.tabs.active).is_some_and(asks) {
        return Some(app.tabs.active);
    }
    infos.iter().position(asks)
}

pub fn any_modified(app: &App) -> bool {
    infos(app).iter().any(|t| t.modified)
}

/// The waiting figures' recovery copies, for an internal error or a clean exit.
#[cfg(not(target_arch = "wasm32"))]
pub fn waiting_autosaves(app: &mut App) -> impl Iterator<Item = (&mut crate::autosave::AutoSave, bool)> {
    app.tabs.list.iter_mut().filter_map(|t| {
        let modified = t.fig.as_ref()?.is_modified();
        Some((t.autosave.as_mut()?, modified))
    })
}

/// Move tab `from` to place `to` (dragging a tab along the strip).
pub fn move_tab(app: &mut App, from: usize, to: usize) {
    let n = app.tabs.list.len();
    if from >= n || to >= n || from == to {
        return;
    }
    let active_uid = active_uid(app);
    let t = app.tabs.list.remove(from);
    app.tabs.list.insert(to, t);
    if let Some(i) = app.tabs.list.iter().position(|t| t.uid == active_uid) {
        app.tabs.active = i;
    }
}
