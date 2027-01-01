//! JSON-lines control channel on 127.0.0.1 (native only).
//!
//! Each line is a request `{"id": .., "method": .., "params": {..}}`; each
//! reply is one line `{"id": .., "result": ..}` or `{"id": .., "error":
//! {"code": .., "message": ..}}`. Requests are untrusted input.
//!
//! Methods: `engine.execute` {command, params}, `engine.commands`,
//! `ui.run` {command, params} (UI and engine commands), `ui.screenshot`
//! {path}, `ui.state`, `app.ping`.
//!
//! Input as a user gives it (queued, one step per frame, through the same
//! path as real events): `ui.pointer` {action: move|press|release|click|
//! double_click|scroll, x, y (window points), button?, modifiers?, dx?, dy?},
//! `ui.key` {key?, text?, modifiers?}, `ui.click_label` {label, button?,
//! modifiers?, index?}, `ui.modifiers` {modifiers} (held until changed; an
//! empty list releases them). Each replies once the input has been processed.
//! `ui.file_answers` {answers: [path, ...]} answers the next file dialogs
//! (open, save, export) with these paths instead of asking the system.
//! `ui.state` lists `open` (pop-ups, menus, dialogs) and `widgets` (label,
//! role, rect in points) so clients can target widgets by label.

use crate::App;
use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Read as _, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// Longest request line accepted, in bytes.
pub const MAX_LINE: usize = 64 << 20;
/// Most clients served at once.
pub const MAX_CONNECTIONS: usize = 8;
/// A connection that sends nothing for this long is closed.
pub const IDLE_TIMEOUT: Duration = Duration::from_secs(300);

/// What the server accepts from its clients.
#[derive(Clone, Copy)]
pub struct Limits {
    pub max_line: usize,
    pub max_connections: usize,
    pub idle_timeout: Duration,
}

impl Default for Limits {
    fn default() -> Limits {
        Limits {
            max_line: MAX_LINE,
            max_connections: MAX_CONNECTIONS,
            idle_timeout: IDLE_TIMEOUT,
        }
    }
}

pub struct Request {
    pub id: Value,
    pub method: String,
    pub params: Value,
    pub reply: Sender<String>,
}

pub struct Server {
    rx: Mutex<Receiver<Request>>,
}

impl Server {
    pub fn start(port: u16, ctx: egui::Context) -> Result<Server, String> {
        let listener = TcpListener::bind(("127.0.0.1", port)).map_err(|e| e.to_string())?;
        Self::start_on(listener, ctx, Limits::default())
    }

    pub fn start_on(listener: TcpListener, ctx: egui::Context, limits: Limits) -> Result<Server, String> {
        let (tx, rx) = channel::<Request>();
        let tx = Arc::new(Mutex::new(tx));
        let open = Arc::new(AtomicUsize::new(0));
        std::thread::Builder::new()
            .name("rustfig-control".into())
            .spawn(move || {
                for stream in listener.incoming().flatten() {
                    if open.fetch_add(1, Ordering::SeqCst) >= limits.max_connections {
                        open.fetch_sub(1, Ordering::SeqCst);
                        continue; // too many clients: this one is closed
                    }
                    let slot = Slot(open.clone());
                    let tx = tx.clone();
                    let ctx = ctx.clone();
                    let _ = std::thread::Builder::new()
                        .name("rustfig-control-conn".into())
                        .spawn(move || {
                            let _slot = slot;
                            serve(stream, tx, ctx, limits)
                        }); // a failed spawn drops just this connection
                }
            })
            .map_err(|e| e.to_string())?;
        Ok(Server { rx: Mutex::new(rx) })
    }

    /// Pending requests (non-blocking).
    /// At most `max` queued requests, oldest first; the rest wait for the
    /// next frame (all in one frame froze the window behind a flood).
    pub fn drain(&self, max: usize) -> Vec<Request> {
        match self.rx.lock() {
            Ok(rx) => rx.try_iter().take(max).collect(),
            Err(_) => Vec::new(),
        }
    }
}

/// One connection's place among the open ones; freed on drop.
struct Slot(Arc<AtomicUsize>);

impl Drop for Slot {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::SeqCst);
    }
}

fn error_line(id: &Value, code: &str, message: &str) -> String {
    json!({"id": id, "error": {"code": code, "message": message}}).to_string()
}

/// Whether the line is the start of an HTTP request (a web page posting to
/// this port): such a client is not one of ours.
fn looks_like_http(line: &str) -> bool {
    const METHODS: [&str; 9] = [
        "GET", "POST", "PUT", "DELETE", "PATCH", "OPTIONS", "HEAD", "CONNECT", "TRACE",
    ];
    let word = line.trim_start().split([' ', '\t']).next().unwrap_or("");
    METHODS.contains(&word) || line.contains(" HTTP/")
}

fn serve(stream: TcpStream, tx: Arc<Mutex<Sender<Request>>>, ctx: egui::Context, limits: Limits) {
    let _ = stream.set_read_timeout(Some(limits.idle_timeout));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(60)));
    let Ok(read) = stream.try_clone() else { return };
    let mut writer = stream;
    let mut reader = BufReader::new(read);
    loop {
        // One byte more than allowed: a line that fills it is too long.
        let mut raw = Vec::new();
        match (&mut reader)
            .take(limits.max_line as u64 + 1)
            .read_until(b'\n', &mut raw)
        {
            Ok(0) | Err(_) => return,
            Ok(_) => {}
        }
        if raw.len() > limits.max_line {
            let msg = format!("request line longer than {} bytes", limits.max_line);
            let _ = writer.write_all(format!("{}\n", error_line(&Value::Null, "too_large", &msg)).as_bytes());
            return;
        }
        let line = String::from_utf8_lossy(&raw);
        if line.trim().is_empty() {
            continue;
        }
        // Anything that is not a JSON object closes the connection.
        let parsed = if looks_like_http(&line) {
            Err("this is a JSON-lines port, not an HTTP server".to_string())
        } else {
            match serde_json::from_str::<Value>(&line) {
                Ok(v @ Value::Object(_)) => Ok(v),
                Ok(_) => Err("a request is a JSON object".to_string()),
                Err(e) => Err(e.to_string()),
            }
        };
        let v = match parsed {
            Ok(v) => v,
            Err(m) => {
                let _ = writer.write_all(format!("{}\n", error_line(&Value::Null, "parse", &m)).as_bytes());
                return;
            }
        };
        let reply = {
            {
                let id = v.get("id").cloned().unwrap_or(Value::Null);
                let method = v.get("method").and_then(Value::as_str).unwrap_or("").to_string();
                let params = v.get("params").cloned().unwrap_or_else(|| json!({}));
                let (rtx, rrx) = channel();
                let sent = tx
                    .lock()
                    .map(|t| {
                        t.send(Request {
                            id: id.clone(),
                            method,
                            params,
                            reply: rtx,
                        })
                        .is_ok()
                    })
                    .unwrap_or(false);
                if !sent {
                    return;
                }
                ctx.request_repaint();
                match rrx.recv_timeout(Duration::from_secs(60)) {
                    Ok(r) => r,
                    Err(_) => error_line(&id, "timeout", "the app did not answer"),
                }
            }
        };
        if writer.write_all(reply.as_bytes()).is_err() || writer.write_all(b"\n").is_err() {
            return;
        }
    }
}

/// Handle one request on the UI thread.
pub fn handle(app: &mut App, method: &str, p: &Value) -> Result<Value, (&'static str, String)> {
    let command = || p.get("command").and_then(Value::as_str).unwrap_or("").to_string();
    let params = || p.get("params").cloned().unwrap_or_else(|| json!({}));
    match method {
        "app.ping" => Ok(json!("pong")),
        "engine.execute" => app
            .engine
            .execute_remote(&command(), &params())
            .map_err(|e| (e.code, e.message)),
        "ui.run" => {
            // Remote clients may not set what names a program to run.
            rustfig_engine::Engine::check_remote(&command(), &params()).map_err(|e| (e.code, e.message))?;
            app.try_run(&command(), &params()).map_err(|m| ("failed", m))
        }
        "ui.file_answers" => {
            let answers: Vec<String> = p
                .get("answers")
                .and_then(Value::as_array)
                .ok_or(("invalid_params", "answers must be a list of paths".to_string()))?
                .iter()
                .take(100)
                .filter_map(Value::as_str)
                .map(str::to_string)
                .collect();
            let n = answers.len();
            let inner = std::mem::replace(&mut app.file_dialogs, Box::new(crate::dialogs::NativeDialogs::new()));
            app.file_dialogs = Box::new(crate::dialogs::AnsweredDialogs::new(inner, answers));
            Ok(json!({ "queued": n }))
        }
        "engine.commands" => {
            let mut v: Vec<Value> = rustfig_engine::cmd::all()
                .iter()
                .map(|c| json!({"id": c.id, "label": c.label, "menu": c.menu, "shortcut": crate::keymap::shortcut(c.id), "params": c.params, "mutates": c.mutates}))
                .collect();
            v.extend(crate::menus::UI_COMMANDS.iter().map(|c| {
                json!({"id": c.id, "label": c.label, "menu": "", "shortcut": crate::keymap::shortcut(c.id), "params": c.params, "ui": true})
            }));
            Ok(Value::Array(v))
        }
        "ui.state" => Ok(json!({
            "open": app.ui_open.clone(),
            "input_pending": !app.injector.is_idle(),
            "widgets": app.widgets.lock().map(|w| w.iter().map(|w| json!({"label": w.label, "role": w.role, "rect": w.rect, "disabled": w.disabled})).collect::<Vec<_>>()).unwrap_or_default(),
            "tool": app.engine.tool().id(),
            "selection": app.engine.selection().iter().map(|i| i.0).collect::<Vec<_>>(),
            "zoom": app.engine.view.zoom,
            "origin": [app.engine.view.origin.x, app.engine.view.origin.y],
            "canvas": [app.engine.view.size.0, app.engine.view.size.1],
            "modified": app.engine.is_modified(),
            "path": app.engine.path(),
            "figures": crate::tabs::infos(app).iter().map(|t| json!({"name": t.name, "path": t.path, "modified": t.modified, "current": t.active})).collect::<Vec<_>>(),
            "message": app.message.as_ref().map(|m| m.text.clone()),
            "render_ms": app.canvas.render_ms,
            "canvas_pending": app.canvas.is_pending(),
            "revision": app.engine.revision(),
            "frame_ms": app.frame_times.back().copied().unwrap_or(0.0),
            "frame_ms_max_recent": app.frame_times.iter().copied().fold(0.0, f64::max),
        })),
        _ => Err(("unknown_method", format!("unknown method {method:?}"))),
    }
}

/// Pop-ups, menus, windows and dialogs open as of the current frame.
pub fn open_state(app: &App, ctx: &egui::Context) -> Value {
    let d = &app.dialogs;
    let flags = [
        ("edit", d.edit.is_some()),
        ("figure_comments", d.figure_comments.is_some()),
        ("spline_point", d.spline_point.is_some()),
        ("export", d.export.open),
        ("settings", d.settings_open),
        ("commands", d.commands_open),
        ("about", d.about_open),
        ("manual", d.help.open),
        ("messages", d.messages_open),
        ("global_settings", d.global_open),
        ("versions", d.versions_open),
        ("colors", d.color.open),
        ("resources", d.resources_open),
        ("rename_confirm", d.rename_confirm.is_some()),
        ("save_scope", d.save_scope.is_some()),
        ("pack_fonts", d.pack_fonts.is_some()),
        ("web_save_as", d.web_save_as.is_some()),
        ("units", app.unit_panel_open),
        ("styles", app.styles.open),
        ("character_map", app.charmap.open),
        ("file_panel", app.file_panel.open),
        ("keys", app.keys_sheet.open),
        ("unsaved_changes", app.pending.is_some()),
    ];
    let windows: Vec<String> = app
        .widgets
        .lock()
        .map(|w| {
            w.iter()
                .filter(|w| w.role == "Window")
                .map(|w| w.label.clone())
                .collect()
        })
        .unwrap_or_default();
    json!({
        "popup": egui::Popup::is_any_open(ctx),
        "menu": app.open_menu,
        "mode_popup": app.mode_popup.is_some(),
        "dialogs": flags.iter().filter(|f| f.1).map(|f| f.0).collect::<Vec<_>>(),
        "windows": windows,
    })
}

/// Input steps and the reply value for `ui.pointer`, `ui.key`, `ui.click_label`.
pub fn input_steps(app: &App, method: &str, p: &Value) -> Result<(Vec<crate::inject::Step>, Value), String> {
    use crate::inject;
    match method {
        "ui.pointer" => Ok((inject::pointer_steps(p)?, json!({"queued": true}))),
        "ui.key" => Ok((inject::key_steps(p)?, json!({"queued": true}))),
        "ui.modifiers" => Ok((inject::modifier_steps(p)?, json!({"queued": true}))),
        _ => {
            let label = p.get("label").and_then(Value::as_str).ok_or("label is required")?;
            let index = p.get("index").and_then(Value::as_u64).unwrap_or(0).min(10_000) as usize;
            let w = {
                let list = app.widgets.lock().map_err(|_| "widget list unavailable")?;
                inject::find_label(&list, label, index)
            }
            .ok_or_else(|| format!("no widget labeled {label:?} on screen"))?;
            let c = w.center();
            let mut q = serde_json::Map::new();
            q.insert(
                "action".into(),
                json!(p.get("action").and_then(Value::as_str).unwrap_or("click")),
            );
            q.insert("x".into(), json!(c.x));
            q.insert("y".into(), json!(c.y));
            for k in ["button", "modifiers"] {
                if let Some(v) = p.get(k) {
                    q.insert(k.into(), v.clone());
                }
            }
            let steps = inject::pointer_steps(&Value::Object(q))?;
            Ok((steps, json!({"label": w.label, "role": w.role, "x": c.x, "y": c.y})))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Read;

    /// A server on a free port whose requests are answered "pong" by a helper
    /// thread (standing in for the UI thread).
    fn server(limits: Limits) -> (std::net::SocketAddr, Arc<AtomicUsize>) {
        let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let addr = listener.local_addr().unwrap();
        let srv = Server::start_on(listener, egui::Context::default(), limits).unwrap();
        let answered = Arc::new(AtomicUsize::new(0));
        let n = answered.clone();
        std::thread::spawn(move || loop {
            for r in srv.drain(usize::MAX) {
                n.fetch_add(1, Ordering::SeqCst);
                let _ = r.reply.send(json!({"id": r.id, "result": "pong"}).to_string());
            }
            std::thread::sleep(Duration::from_millis(5));
        });
        (addr, answered)
    }

    fn connect(addr: std::net::SocketAddr) -> TcpStream {
        let s = TcpStream::connect(addr).unwrap();
        s.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
        s
    }

    fn read_all(mut s: TcpStream) -> String {
        let mut out = String::new();
        let _ = s.read_to_string(&mut out);
        out
    }

    #[test]
    fn a_web_page_posting_is_closed_without_running_anything() {
        let (addr, answered) = server(Limits::default());
        let mut s = connect(addr);
        s.write_all(b"POST / HTTP/1.1\r\nHost: 127.0.0.1\r\nContent-Type: text/plain\r\n\r\n{\"id\":1,\"method\":\"app.ping\"}\n")
            .unwrap();
        let out = read_all(s);
        assert!(!out.contains("pong"), "{out}");
        assert!(out.contains("parse"), "{out}");
        assert_eq!(answered.load(Ordering::SeqCst), 0);
    }

    #[test]
    fn garbage_closes_but_json_lines_work() {
        let (addr, _) = server(Limits::default());
        let mut s = connect(addr);
        s.write_all(b"{\"id\":1,\"method\":\"app.ping\"}\n\n{\"id\":2,\"method\":\"app.ping\"}\nnot json\n{\"id\":3,\"method\":\"app.ping\"}\n")
            .unwrap();
        let out = read_all(s);
        assert!(out.contains("\"id\":1") && out.contains("\"id\":2"), "{out}");
        assert!(out.contains("parse"), "{out}");
        assert!(!out.contains("\"id\":3"), "{out}");
    }

    #[test]
    fn a_long_line_is_refused_and_not_read_as_requests() {
        let (addr, answered) = server(Limits {
            max_line: 1000,
            ..Limits::default()
        });
        let mut s = connect(addr);
        let mut data = vec![b'a'; 1500];
        data.extend_from_slice(b"{\"id\":9,\"method\":\"app.ping\"}\n");
        s.write_all(&data).unwrap();
        let out = read_all(s);
        assert!(out.contains("too_large"), "{out}");
        assert!(!out.contains("pong"), "{out}");
        assert_eq!(answered.load(Ordering::SeqCst), 0);
    }

    #[test]
    fn too_many_connections_are_closed() {
        let (addr, _) = server(Limits {
            max_connections: 2,
            ..Limits::default()
        });
        let ping = b"{\"id\":1,\"method\":\"app.ping\"}\n";
        let mut a = connect(addr);
        let mut b = connect(addr);
        for s in [&mut a, &mut b] {
            s.write_all(ping).unwrap();
            let mut buf = [0u8; 64];
            assert!(s.read(&mut buf).unwrap() > 0);
        }
        let mut c = connect(addr);
        let _ = c.write_all(ping);
        assert!(read_all(c).is_empty());
        // A freed slot is reused.
        drop(a);
        std::thread::sleep(Duration::from_millis(300));
        let mut d = connect(addr);
        d.write_all(ping).unwrap();
        let mut buf = [0u8; 64];
        assert!(d.read(&mut buf).unwrap() > 0);
    }

    #[test]
    fn an_idle_connection_times_out() {
        let (addr, _) = server(Limits {
            idle_timeout: Duration::from_millis(200),
            ..Limits::default()
        });
        let s = connect(addr);
        let t = std::time::Instant::now();
        assert!(read_all(s).is_empty());
        assert!(t.elapsed() < Duration::from_secs(4));
    }
}
