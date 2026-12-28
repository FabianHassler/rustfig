//! Release-check step 8 (plan P10): MCP. The release build's `rustfig-cli mcp` over stdio, with
//! scratch settings and recovery folders and a scratch working folder.
//!
//! - The protocol: `initialize`, `tools/list` (the four tools), `rustfig_commands` with and
//!   without a filter (every engine command listed).
//! - Every command through `rustfig_execute`, each in a fresh server with the R3 fixture (as Fig 4) open and
//!   everything selected, its parameters built from its own parameter documentation (one value
//!   of the documented type per documented key) plus a key no command takes. The server must
//!   answer and go on answering; a command that succeeds must name the made-up key as ignored
//!   (a misspelled parameter never does nothing without a word). Errors about the made-up values
//!   are fine. Left out: the commands that print or use the clipboard ([`SIDE_EFFECTS`]).
//! - `rustfig_document` round trip (before the commands): the R3 fixture (Fig 3.2) comes back as
//!   Fig 4 text, which opened again gives the same text.
//! - `rustfig_render`: a drawing of only a LaTeX text, cropped, with and without TeX, is an image
//!   of the text's size, not a sliver; an undefined macro comes back as a warning naming it (with
//!   TeX installed); a plot with `latex_numbers` writes its negative numbers as `$-…$`.
//! - The AI examples (`examples/ai/*/prompt.json`, drawn with the skill) replayed by this build
//!   and the previous tag's, then exported to PDF: the page within 1 pt, no more fonts, no more
//!   warnings.
//! - Malformed and hostile messages (not JSON, wrong types, huge numbers, a 2 MB line, deep
//!   nesting, bytes that are not UTF-8): the server keeps answering.

use std::fmt::Write as _;
use std::io::{BufRead, BufReader, Write};
use std::path::Path;
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{self, Receiver};
use std::time::Duration;

use serde_json::{json, Value};

/// Commands not run: they print, or put something on the system clipboard, or write into a
/// library folder outside the scratch folders.
pub const SIDE_EFFECTS: &[&str] = &[
    "print.run",
    "print.quick",
    "print.batch_print",
    "edit.copy_picture",
    "edit.copy_picture_pick",
    "library.save",
];

/// A parameter no command takes.
const UNKNOWN: &str = "zz_not_a_parameter";

/// How long one reply may take.
const WAIT: Duration = Duration::from_secs(90);

fn esc(s: &str) -> String {
    super::esc(s)
}

/// A running `rustfig-cli mcp`.
pub struct Client {
    child: Child,
    stdin: ChildStdin,
    lines: Receiver<String>,
    id: u64,
}

impl Client {
    pub fn start(bin: &Path, dir: &Path) -> Result<Client, String> {
        let settings = dir.join("settings");
        let rec = dir.join("recovery");
        let _ = std::fs::create_dir_all(&settings);
        let _ = std::fs::create_dir_all(&rec);
        let mut child = Command::new(bin)
            .arg("mcp")
            .current_dir(dir)
            .env("RUSTFIG_SETTINGS_DIR", &settings)
            .env("RUSTFIG_RECOVERY_DIR", &rec)
            .env("FIG2DEV_BUILTIN_FONTS", "1")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| format!("rustfig-cli mcp: {e}"))?;
        let stdin = child.stdin.take().ok_or("no stdin")?;
        let stdout = child.stdout.take().ok_or("no stdout")?;
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            for line in BufReader::new(stdout).lines() {
                let Ok(line) = line else { break };
                if tx.send(line).is_err() {
                    break;
                }
            }
        });
        Ok(Client {
            child,
            stdin,
            lines: rx,
            id: 0,
        })
    }

    /// Sends raw bytes as one line.
    pub fn send_raw(&mut self, bytes: &[u8]) -> Result<(), String> {
        self.stdin.write_all(bytes).map_err(|e| e.to_string())?;
        self.stdin.write_all(b"\n").map_err(|e| e.to_string())?;
        self.stdin.flush().map_err(|e| e.to_string())
    }

    /// The next reply line, if one comes in time.
    pub fn read(&mut self) -> Result<Value, String> {
        let line = self
            .lines
            .recv_timeout(WAIT)
            .map_err(|_| "no reply (the server stopped or hangs)".to_string())?;
        serde_json::from_str(&line).map_err(|e| format!("reply is not JSON: {e}"))
    }

    pub fn call(&mut self, method: &str, params: Value) -> Result<Value, String> {
        self.id += 1;
        let msg = json!({"jsonrpc": "2.0", "id": self.id, "method": method, "params": params});
        self.send_raw(msg.to_string().as_bytes())?;
        loop {
            let v = self.read()?;
            if v.get("id") == Some(&json!(self.id)) {
                return Ok(v);
            }
        }
    }

    /// A tool's result: (text parsed as JSON where it is JSON, is it an error, the raw result).
    pub fn tool(&mut self, name: &str, args: Value) -> Result<(Value, bool, Value), String> {
        let r = self.call("tools/call", json!({"name": name, "arguments": args}))?;
        let result = r
            .get("result")
            .cloned()
            .ok_or_else(|| format!("{name}: no result: {r}"))?;
        let is_err = result.get("isError").and_then(Value::as_bool).unwrap_or(false);
        let text = result
            .pointer("/content/0/text")
            .and_then(Value::as_str)
            .map(|t| serde_json::from_str(t).unwrap_or_else(|_| Value::String(t.to_string())))
            .unwrap_or(Value::Null);
        Ok((text, is_err, result))
    }

    pub fn exec(&mut self, command: &str, params: Value) -> Result<(Value, bool), String> {
        self.tool("rustfig_execute", json!({"command": command, "params": params}))
            .map(|(t, e, _)| (t, e))
    }
}

impl Drop for Client {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// The top-level keys of a parameter documentation (`{"ids"?: [id], "dx"?: number}`) with a value
/// of the documented type.
pub fn doc_params(doc: &str, ids: &[i64]) -> serde_json::Map<String, Value> {
    let mut m = serde_json::Map::new();
    let body = doc.split("  —").next().unwrap_or("").trim();
    let Some(body) = body.strip_prefix('{').and_then(|b| b.rfind('}').map(|i| &b[..i])) else {
        return m;
    };
    // Split at the commas of depth 0.
    let mut parts = Vec::new();
    let (mut depth, mut start, mut in_str) = (0i32, 0usize, false);
    for (i, c) in body.char_indices() {
        match c {
            '"' => in_str = !in_str,
            '{' | '[' | '(' if !in_str => depth += 1,
            '}' | ']' | ')' if !in_str => depth -= 1,
            ',' if depth == 0 && !in_str => {
                parts.push(&body[start..i]);
                start = i + 1;
            }
            _ => {}
        }
    }
    parts.push(&body[start..]);
    for p in parts {
        let p = p.trim();
        let Some(rest) = p.strip_prefix('"') else { continue };
        let Some(end) = rest.find('"') else { continue };
        let key = &rest[..end];
        if key.is_empty() || !key.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
            continue;
        }
        let ty = rest[end + 1..].trim_start_matches('?').trim_start_matches(':').trim();
        let v = if ty.starts_with("[id") || key == "ids" {
            json!(ids)
        } else if ty.starts_with("bool") {
            json!(true)
        } else if ty.starts_with('"') {
            // The first of the literal choices.
            json!(ty.trim_start_matches('"').split('"').next().unwrap_or(""))
        } else if ty.starts_with('[') {
            json!([])
        } else if ty.starts_with('{') || ty.starts_with("object") {
            json!({})
        } else if ty.starts_with("string") || ty.starts_with("text") || ty.contains("name") || ty.contains("path") {
            json!("x")
        } else {
            json!(1)
        };
        m.insert(key.to_string(), v);
    }
    m
}

fn warnings_of(v: &Value) -> Vec<String> {
    let mut out = Vec::new();
    let mut walk = vec![v];
    while let Some(v) = walk.pop() {
        match v {
            Value::Object(o) => {
                if let Some(Value::Array(w)) = o.get("warnings") {
                    out.extend(w.iter().filter_map(Value::as_str).map(str::to_string));
                }
                walk.extend(o.values());
            }
            Value::Array(a) => walk.extend(a),
            _ => {}
        }
    }
    out
}

/// The keys an ignored-parameter warning names.
fn ignored_keys(warnings: &[String]) -> Vec<String> {
    warnings
        .iter()
        .filter(|w| w.contains("ignored") || w.contains("not a parameter") || w.contains("unknown parameter"))
        .flat_map(|w| {
            w.split(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
                .filter(|t| !t.is_empty())
                .map(str::to_string)
                .collect::<Vec<_>>()
        })
        .collect()
}

fn open_fixture(c: &mut Client, fig: &Path) -> Result<(), String> {
    let (r, err) = c.exec("file.open", json!({"path": fig}))?;
    if err {
        return Err(format!("file.open: {r}"));
    }
    let _ = c.exec("edit.select_all", json!({}))?;
    Ok(())
}

fn object_ids(c: &mut Client) -> Vec<i64> {
    c.exec("object.list", json!({}))
        .ok()
        .and_then(|(v, _)| {
            v.get("objects").and_then(Value::as_array).map(|a| {
                a.iter()
                    .filter_map(|o| o.get("id").and_then(Value::as_i64))
                    .take(3)
                    .collect()
            })
        })
        .unwrap_or_default()
}

/// (page width and height in points, fonts, warnings) of a replayed AI example's PDF.
fn replay(bin: &Path, prompt: &Path, dir: &Path) -> Result<((f64, f64), usize, usize), String> {
    let _ = std::fs::remove_dir_all(dir);
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let p: Value = serde_json::from_str(&std::fs::read_to_string(prompt).map_err(|e| e.to_string())?)
        .map_err(|e| e.to_string())?;
    let mut c = Client::start(bin, dir)?;
    c.call("initialize", json!({}))?;
    let mut warnings = 0;
    for call in p.get("calls").and_then(Value::as_array).cloned().unwrap_or_default() {
        let cmd = call.get("command").and_then(Value::as_str).unwrap_or("");
        let params = call.get("params").cloned().unwrap_or(json!({}));
        let (r, _) = c.exec(cmd, params)?;
        warnings += warnings_of(&r).len();
    }
    let pdf = dir.join("replay.pdf");
    let (r, err) = c.exec("file.export", json!({"path": pdf, "format": "pdf"}))?;
    if err {
        return Err(format!("file.export: {r}"));
    }
    warnings += warnings_of(&r).len();
    let bytes = std::fs::read(&pdf).map_err(|e| e.to_string())?;
    let text = String::from_utf8_lossy(&bytes);
    let media = text
        .split("/MediaBox")
        .nth(1)
        .and_then(|r| r.split(']').next())
        .map(|r| {
            r.trim_start_matches([' ', '['])
                .split_whitespace()
                .filter_map(|n| n.parse::<f64>().ok())
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    let size = match media.as_slice() {
        [x0, y0, x1, y1] => (x1 - x0, y1 - y0),
        _ => (0.0, 0.0),
    };
    let fonts = text.matches("/BaseFont").count();
    Ok((size, fonts, warnings))
}

fn png_size(v: &Value) -> Option<(u32, u32)> {
    let data = v
        .pointer("/content")?
        .as_array()?
        .iter()
        .find(|c| c.get("type") == Some(&json!("image")))?
        .get("data")?
        .as_str()?;
    let bytes = rustfig_engine::base64_decode(data);
    let img = image::load_from_memory(&bytes).ok()?;
    Some((img.width(), img.height()))
}

fn have_tex() -> bool {
    ["pdflatex", "lualatex"]
        .iter()
        .any(|t| crate::xfig_compare::have(t, &["/Library/TeX/texbin", "/opt/homebrew/bin"]))
}

pub fn step(root: &Path, out: &Path, cur: &Path, prev: &Path, tag: &str) -> Result<(bool, String), String> {
    let work = out.join("mcp");
    let _ = std::fs::remove_dir_all(&work);
    std::fs::create_dir_all(&work).map_err(|e| e.to_string())?;
    let fixture = root.join(super::reads::FIXTURE);
    let mut bad: Vec<String> = Vec::new();
    let mut notes: Vec<String> = Vec::new();

    // The protocol.
    let mut c = Client::start(cur, &work)?;
    let init = c.call(
        "initialize",
        json!({"protocolVersion": "2024-11-05", "capabilities": {}}),
    )?;
    if init.pointer("/result/serverInfo/name") != Some(&json!("rustfig")) {
        bad.push(format!("initialize: {init}"));
    }
    let tools = c.call("tools/list", json!({}))?;
    let names: Vec<&str> = tools
        .pointer("/result/tools")
        .and_then(Value::as_array)
        .map(|a| a.iter().filter_map(|t| t.get("name").and_then(Value::as_str)).collect())
        .unwrap_or_default();
    for t in [
        "rustfig_execute",
        "rustfig_commands",
        "rustfig_render",
        "rustfig_document",
    ] {
        if !names.contains(&t) {
            bad.push(format!("tools/list lacks {t}"));
        }
    }
    let engine_ids: Vec<&str> = rustfig_engine::cmd::all().iter().map(|c| c.id).collect();
    let (all, _, _) = c.tool("rustfig_commands", json!({}))?;
    let listed = all
        .get("commands")
        .and_then(Value::as_array)
        .or_else(|| all.as_array())
        .map_or(0, Vec::len);
    if listed < engine_ids.len() {
        bad.push(format!(
            "rustfig_commands lists {listed} commands, the engine has {}",
            engine_ids.len()
        ));
    }
    let (plot, _, _) = c.tool("rustfig_commands", json!({"filter": "plot"}))?;
    let plot_list = plot
        .get("commands")
        .and_then(Value::as_array)
        .or_else(|| plot.as_array())
        .cloned()
        .unwrap_or_default();
    if plot_list.is_empty()
        || plot_list.iter().any(|e| {
            let s = e.to_string().to_lowercase();
            !s.contains("plot")
        })
    {
        bad.push(format!(
            "rustfig_commands with filter \"plot\": {} entries, not all about plots",
            plot_list.len()
        ));
    }
    notes.push(format!(
        "protocol: {} tools, {listed} commands listed, {} with \"plot\"",
        names.len(),
        plot_list.len()
    ));

    // rustfig_document round trip: the Fig 3.2 fixture comes back as Fig 4, which opens
    // again as the same figure; the commands below run on that Fig 4 file.
    let dir = work.join("document");
    let _ = std::fs::create_dir_all(&dir);
    let fig = dir.join("fixture.fig");
    std::fs::copy(&fixture, &fig).map_err(|e| e.to_string())?;
    let mut c = Client::start(cur, &dir)?;
    c.call("initialize", json!({}))?;
    open_fixture(&mut c, &fig)?;
    {
        let (format, ext) = ("fig", "fig");
        let (_, _, raw) = c.tool("rustfig_document", json!({"format": format}))?;
        let text = raw
            .pointer("/content/0/text")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();
        let file = dir.join(format!("again.{ext}"));
        std::fs::write(&file, &text).map_err(|e| e.to_string())?;
        let mut c2 = Client::start(cur, &dir)?;
        c2.call("initialize", json!({}))?;
        let (r, err) = c2.exec("file.open", json!({"path": file}))?;
        let (_, _, raw2) = c2.tool("rustfig_document", json!({"format": format}))?;
        let again = raw2.pointer("/content/0/text").and_then(Value::as_str).unwrap_or("");
        if !text.starts_with("#FIG 4.") {
            bad.push(format!(
                "rustfig_document {format}: not Fig 4 ({:?})",
                text.lines().next().unwrap_or("")
            ));
        }
        if err || again != text || text.is_empty() {
            bad.push(format!(
                "rustfig_document {format}: not the same after opening it again ({r})"
            ));
        }
    }
    let fixture4 = dir.join("again.fig");
    notes.push("rustfig_document: the Fig 3.2 fixture as Fig 4, opened again unchanged".into());

    // Every command.
    let mut ran = 0;
    let mut errors = 0;
    for cmd in rustfig_engine::cmd::all() {
        if SIDE_EFFECTS.contains(&cmd.id) {
            continue;
        }
        let dir = work.join("cmd");
        let _ = std::fs::remove_dir_all(&dir);
        let _ = std::fs::create_dir_all(&dir);
        let fig = dir.join("fixture.fig");
        std::fs::copy(&fixture4, &fig).map_err(|e| e.to_string())?;
        let mut c = Client::start(cur, &dir)?;
        if let Err(e) = c.call("initialize", json!({})).and_then(|_| open_fixture(&mut c, &fig)) {
            bad.push(format!("{}: setup: {e}", cmd.id));
            continue;
        }
        let ids = object_ids(&mut c);
        let mut map = doc_params(cmd.params, &ids);
        map.insert(UNKNOWN.to_string(), json!(1));
        let params = Value::Object(map);
        ran += 1;
        match c.exec(cmd.id, params.clone()) {
            Err(e) => bad.push(format!("{} {params}: {e}", cmd.id)),
            Ok((r, err)) => {
                errors += usize::from(err);
                if !err && !ignored_keys(&warnings_of(&r)).iter().any(|k| k == UNKNOWN) {
                    bad.push(format!(
                        "{}: the made-up parameter {UNKNOWN} was not reported as ignored",
                        cmd.id
                    ));
                }
                // The server still answers.
                if c.call("tools/list", json!({})).is_err() {
                    bad.push(format!("{} {params}: the server stopped answering", cmd.id));
                }
            }
        }
    }
    notes.push(format!(
        "{ran} commands run with parameters from their documentation ({errors} refused the made-up values, as they may); {} left out: {}",
        SIDE_EFFECTS.len(),
        SIDE_EFFECTS.join(", ")
    ));

    // rustfig_render.
    let tex = have_tex();
    let mut c = Client::start(cur, &work)?;
    c.call("initialize", json!({}))?;
    c.exec("file.new", json!({}))?;
    c.exec(
        "shape.text",
        json!({"x": 1200, "y": 1200, "text": "$\\alpha^2+\\beta^2=\\gamma^2$", "special": true, "size": 12}),
    )?;
    for latex in [false, true] {
        if latex && !tex {
            continue;
        }
        let (_, err, raw) = c.tool("rustfig_render", json!({"latex": latex, "crop": true}))?;
        match png_size(&raw) {
            Some((w, h)) if !err && w >= 60 && h >= 15 => {}
            s => bad.push(format!(
                "rustfig_render of a LaTeX text (latex {latex}, crop): image {s:?}, a sliver or none"
            )),
        }
    }
    if tex {
        c.exec(
            "shape.text",
            json!({"x": 1200, "y": 2400, "text": "$\\nosuchmacro{x}$", "special": true}),
        )?;
        let (_, _, raw) = c.tool("rustfig_render", json!({"latex": true}))?;
        if !raw.to_string().contains("nosuchmacro") {
            bad.push("rustfig_render: an undefined macro gives no warning naming it".into());
        }
    } else {
        notes.push("no TeX installed: the LaTeX checks of rustfig_render were left out".into());
    }
    c.exec("file.new", json!({}))?;
    c.exec(
        "plot.add",
        json!({"x": 1200, "y": 1200, "width": 3600, "height": 2400, "mode": "function", "expr": "x", "xmin": -1.5, "xmax": 1.5, "latex": true, "latex_numbers": true}),
    )?;
    let (_, _, raw) = c.tool("rustfig_document", json!({}))?;
    if !raw.to_string().contains("$-1") {
        bad.push("plot with latex_numbers: no negative number written as $-…$".into());
    }
    notes.push(format!(
        "rustfig_render and latex_numbers checked{}",
        if tex { " with TeX" } else { "" }
    ));

    // The AI examples against the previous tag.
    let mut examples = Vec::new();
    if let Ok(rd) = std::fs::read_dir(root.join("examples/ai")) {
        for e in rd.flatten() {
            let p = e.path().join("prompt.json");
            if p.is_file() {
                examples.push(p);
            }
        }
    }
    examples.sort();
    let mut table = String::from("<table><tr><th>example</th><th>page (pt)</th><th>fonts</th><th>warnings</th></tr>");
    for p in &examples {
        let name = p
            .parent()
            .and_then(Path::file_name)
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        let a = replay(prev, p, &work.join(format!("ai-prev-{name}")));
        let b = replay(cur, p, &work.join(format!("ai-cur-{name}")));
        match (a, b) {
            (_, Err(e)) => bad.push(format!("AI example {name}: {e}")),
            (Err(e), Ok(_)) => notes.push(format!("AI example {name}: {tag} could not replay it ({e})")),
            (Ok((pa, fa, wa)), Ok((pb, fb, wb))) => {
                let page_ok = (pa.0 - pb.0).abs() <= 1.0 && (pa.1 - pb.1).abs() <= 1.0;
                if !page_ok || fb > fa || wb > wa {
                    bad.push(format!(
                        "AI example {name}: page {:.1}x{:.1} (was {:.1}x{:.1}), fonts {fb} (was {fa}), warnings {wb} (was {wa})",
                        pb.0, pb.1, pa.0, pa.1
                    ));
                }
                let _ = write!(
                    table,
                    "<tr><td>{}</td><td>{:.1} × {:.1} ({:.1} × {:.1})</td><td>{fb} ({fa})</td><td>{wb} ({wa})</td></tr>",
                    esc(&name),
                    pb.0,
                    pb.1,
                    pa.0,
                    pa.1
                );
            }
        }
    }
    let _ = write!(table, "</table><p>In brackets: {}.</p>", esc(tag));
    if examples.is_empty() {
        bad.push("no AI examples (examples/ai/*/prompt.json)".into());
    }

    // Malformed and hostile messages.
    let mut c = Client::start(cur, &work)?;
    c.call("initialize", json!({}))?;
    let deep = format!("{}{}", "[".repeat(100_000), "]".repeat(100_000));
    let long = format!(
        "{{\"jsonrpc\":\"2.0\",\"id\":9,\"method\":\"tools/list\",\"pad\":\"{}\"}}",
        "x".repeat(2_000_000)
    );
    let hostile: Vec<Vec<u8>> = vec![
        b"not json".to_vec(),
        b"{".to_vec(),
        b"[]".to_vec(),
        b"{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"tools/call\",\"params\":\"x\"}".to_vec(),
        b"{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"tools/call\",\"params\":{\"name\":\"rustfig_execute\",\"arguments\":{\"command\":\"shape.rectangle\",\"params\":{\"x\":1e308,\"y\":-1e308,\"width\":1e308,\"height\":1e308}}}}".to_vec(),
        b"{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"tools/call\",\"params\":{\"name\":\"rustfig_render\",\"arguments\":{\"dpi\":1e12}}}".to_vec(),
        b"{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"tools/call\",\"params\":{\"name\":\"rustfig_execute\",\"arguments\":{\"commands\":7}}}".to_vec(),
        vec![0xff, 0xfe, 0x00, 0x80, b'{'],
        deep.into_bytes(),
        long.into_bytes(),
    ];
    for (i, m) in hostile.iter().enumerate() {
        if c.send_raw(m).is_err() {
            bad.push(format!("hostile message {i}: the server closed its input"));
            break;
        }
        if c.call("tools/list", json!({})).is_err() {
            bad.push(format!("hostile message {i}: the server stopped answering"));
            break;
        }
    }
    notes.push(format!(
        "{} malformed and hostile messages: the server kept answering",
        hostile.len()
    ));

    let ok = bad.is_empty();
    let mut h = String::from("<ul>");
    for n in &notes {
        let _ = write!(h, "<li>{}</li>", esc(n));
    }
    for b in &bad {
        let _ = write!(h, "<li class=bad>{}</li>", esc(b));
    }
    h.push_str("</ul>");
    h.push_str(&table);
    Ok((ok, h))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn documented_keys_get_values() {
        let m = doc_params("{\"ids\"?: [id], \"dx\"?: number, \"add\"?: bool, \"format\"?: \"fig\"|\"rustfig\", \"options\"?: {key: value} fig2dev's options, \"name\"?: string (a, b)}  — returns {\"data\": string}", &[4, 5]);
        assert_eq!(m.get("ids"), Some(&json!([4, 5])));
        assert_eq!(m.get("dx"), Some(&json!(1)));
        assert_eq!(m.get("add"), Some(&json!(true)));
        assert_eq!(m.get("format"), Some(&json!("fig")));
        assert_eq!(m.get("options"), Some(&json!({})));
        assert_eq!(m.get("name"), Some(&json!("x")));
        assert!(!m.contains_key("data"), "keys of the reply are no parameters");
        assert!(doc_params("{}", &[]).is_empty());
    }

    #[test]
    fn ignored_warnings_name_keys() {
        let w = vec![
            "parameter \"dx\" ignored: shape.circle does not take it".to_string(),
            "font not found".to_string(),
        ];
        let k = ignored_keys(&w);
        assert!(k.contains(&"dx".to_string()));
        assert!(!k.contains(&"font".to_string()));
    }
}
