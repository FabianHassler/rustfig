//! RustFig MCP server (layer L5): the Model Context Protocol over stdio.
//!
//! Exposes the engine's commands as MCP tools so assistants can draw,
//! inspect, convert and render figures. Every message is untrusted input.

use rustfig_engine::{cmd, Engine};
use serde_json::{json, Value};
use std::io::{BufRead, Write};

/// MCP protocol version implemented.
pub const PROTOCOL_VERSION: &str = "2025-06-18";
/// Longest message accepted, in bytes.
pub const MAX_MESSAGE: usize = 64 << 20;

/// An MCP session over one engine.
pub struct Server {
    pub engine: Engine,
}

impl Default for Server {
    fn default() -> Self {
        Server { engine: Engine::new() }
    }
}

/// The most commands one `rustfig_execute` call runs.
const MAX_BATCH: usize = 1000;

fn tools() -> Value {
    json!([
        {
            "name": "rustfig_execute",
            "description": "Run a RustFig command on the current drawing, or several in one call (\"commands\": they run in order and stop at the first error; each is its own undo step). Use rustfig_commands to list commands and their parameters. Coordinates are Fig units (1200 per inch, y grows downwards).",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "command": {"type": "string", "description": "Command id, e.g. shape.rectangle"},
                    "params": {"type": "object", "description": "Command parameters"},
                    "commands": {
                        "type": "array",
                        "description": "Instead of command and params: a list of {command, params} (at most 1000). Returns {results: [...]}; on an error also {error: {index, message}}, the commands before it stay done.",
                        "items": {
                            "type": "object",
                            "properties": {"command": {"type": "string"}, "params": {"type": "object"}},
                            "required": ["command"]
                        }
                    }
                }
            }
        },
        {
            "name": "rustfig_commands",
            "description": "List RustFig commands with their parameters. Pass a filter (a substring of the id or label, e.g. \"plot\" or \"text.\"): the full list is large (about 50 KB).",
            "inputSchema": {"type": "object", "properties": {"filter": {"type": "string"}}}
        },
        {
            "name": "rustfig_render",
            "description": "Render the current drawing as a PNG image to look at it. LaTeX (special) texts are typeset by TeX when a TeX is installed (pdflatex or lualatex), so their size and placement can be judged; without TeX, or with latex false, they show as their source. TeX errors (an undefined macro, say) come back as warnings next to the image; the text then shows as its source.",
            "inputSchema": {"type": "object", "properties": {
                "dpi": {"type": "number", "description": "Resolution, default 100"},
                "latex": {"type": "boolean", "description": "Typeset LaTeX texts with TeX (default true)"},
                "crop": {"type": "boolean", "description": "Show the drawing's content bounds (plus a margin) instead of the whole page, as View > Bounding box > Fit to drawing; the figure's own box is not changed (default false)"}
            }}
        },
        {
            "name": "rustfig_document",
            "description": "Return the current drawing as Fig 3.2 text (or RustFig JSON with format=rustfig).",
            "inputSchema": {"type": "object", "properties": {"format": {"type": "string", "enum": ["fig", "rustfig"]}}}
        }
    ])
}

fn text_result(v: &Value) -> Value {
    json!({"content": [{"type": "text", "text": v.to_string()}]})
}

fn error_result(msg: &str) -> Value {
    json!({"content": [{"type": "text", "text": msg}], "isError": true})
}

impl Server {
    pub fn new() -> Server {
        Server::default()
    }

    /// `rustfig_execute` with a list of commands: in order, up to the first
    /// error.
    fn execute_list(&mut self, list: &Value) -> Value {
        let Some(list) = list.as_array() else {
            return error_result("\"commands\" must be a list of {command, params}");
        };
        if list.len() > MAX_BATCH {
            return error_result(&format!("at most {MAX_BATCH} commands in one call"));
        }
        let mut results = Vec::with_capacity(list.len());
        for (index, item) in list.iter().enumerate() {
            let Some(command) = item.get("command").and_then(Value::as_str) else {
                let v = json!({"results": results, "error": {"index": index, "message": "missing \"command\""}});
                return json!({"content": [{"type": "text", "text": v.to_string()}], "isError": true});
            };
            let params = item.get("params").cloned().unwrap_or_else(|| json!({}));
            match self.engine.execute_remote(command, &params) {
                Ok(v) => results.push(v),
                Err(e) => {
                    let message = format!("{command}: {} ({})", e.message, e.code);
                    let v = json!({"results": results, "error": {"index": index, "message": message}});
                    return json!({"content": [{"type": "text", "text": v.to_string()}], "isError": true});
                }
            }
        }
        text_result(&json!({ "results": results }))
    }

    fn call_tool(&mut self, name: &str, args: &Value) -> Value {
        match name {
            "rustfig_execute" => {
                if let Some(list) = args.get("commands") {
                    return self.execute_list(list);
                }
                let Some(command) = args.get("command").and_then(Value::as_str) else {
                    return error_result("missing \"command\" (or \"commands\")");
                };
                let params = args.get("params").cloned().unwrap_or_else(|| json!({}));
                match self.engine.execute_remote(command, &params) {
                    Ok(v) => text_result(&v),
                    Err(e) => error_result(&format!("{} ({})", e.message, e.code)),
                }
            }
            "rustfig_commands" => {
                let filter = args.get("filter").and_then(Value::as_str).unwrap_or("").to_lowercase();
                let list: Vec<Value> = cmd::all()
                    .iter()
                    .filter(|c| filter.is_empty() || c.id.contains(&filter) || c.label.to_lowercase().contains(&filter))
                    .map(|c| json!({"id": c.id, "label": c.label, "params": c.params}))
                    .collect();
                text_result(&json!({"commands": list, "style_params": cmd::STYLE_PARAMS}))
            }
            "rustfig_render" => {
                let dpi = args
                    .get("dpi")
                    .and_then(Value::as_f64)
                    .unwrap_or(100.0)
                    .clamp(10.0, 600.0);
                // Without TeX the LaTeX texts show as their source, and the
                // page fits that source (fig2dev's bounds leave them out).
                let latex = args.get("latex").and_then(Value::as_bool).unwrap_or(true);
                let tex = latex && self.engine.latex.export_typesetter().is_some();
                let crop = args.get("crop").and_then(Value::as_bool).unwrap_or(false);
                match self.engine.execute(
                    "file.export_data",
                    &json!({"format": "png", "dpi": dpi, "margin": 60, "background": "#ffffff", "options": {"smoothing": 4},
                        "typeset_latex": tex, "latex_source": !tex, "crop": crop}),
                ) {
                    Ok(v) => match v.get("base64").and_then(Value::as_str) {
                        Some(b) => {
                            let mut content = vec![json!({"type": "image", "data": b, "mimeType": "image/png"})];
                            let warnings: Vec<&str> = v
                                .get("warnings")
                                .and_then(Value::as_array)
                                .into_iter()
                                .flatten()
                                .filter_map(Value::as_str)
                                .collect();
                            if latex && !tex {
                                content.push(json!({"type": "text", "text": "No TeX program found: the LaTeX texts show as their source."}));
                            }
                            if !warnings.is_empty() {
                                content.push(json!({"type": "text", "text": format!("Warnings:\n{}", warnings.join("\n"))}));
                            }
                            json!({ "content": content })
                        }
                        None => error_result("render produced no image"),
                    },
                    Err(e) => error_result(&e.message),
                }
            }
            "rustfig_document" => {
                let format = args.get("format").and_then(Value::as_str).unwrap_or("fig");
                match self.engine.execute("file.save_data", &json!({ "format": format })) {
                    Ok(v) => {
                        json!({"content": [{"type": "text", "text": v.get("data").and_then(Value::as_str).unwrap_or("")}]})
                    }
                    Err(e) => error_result(&e.message),
                }
            }
            other => error_result(&format!("unknown tool {other:?}")),
        }
    }

    /// Handle one JSON-RPC message; returns the reply (None for notifications).
    pub fn handle(&mut self, msg: &Value) -> Option<Value> {
        let id = msg.get("id").cloned();
        let method = msg.get("method").and_then(Value::as_str);
        let params = msg.get("params").cloned().unwrap_or_else(|| json!({}));
        let Some(method) = method else {
            return id.map(|id| rpc_error(id, -32600, "invalid request"));
        };
        let result = match method {
            "initialize" => json!({
                "protocolVersion": PROTOCOL_VERSION,
                "capabilities": {"tools": {}},
                "serverInfo": {"name": "rustfig", "version": env!("CARGO_PKG_VERSION")},
                "instructions": "RustFig draws vector figures (xfig-compatible). Use rustfig_commands to discover commands, rustfig_execute to draw and edit, rustfig_render to look at the result."
            }),
            "ping" => json!({}),
            "tools/list" => json!({"tools": tools()}),
            "tools/call" => {
                let name = params.get("name").and_then(Value::as_str).unwrap_or("");
                let args = params.get("arguments").cloned().unwrap_or_else(|| json!({}));
                let r = rustfig_engine::guard::catch(|| self.call_tool(name, &args));
                r.unwrap_or_else(|m| error_result(&format!("internal error: {m}")))
            }
            m if m.starts_with("notifications/") => return None,
            _ => return id.map(|id| rpc_error(id, -32601, "method not found")),
        };
        id.map(|id| json!({"jsonrpc": "2.0", "id": id, "result": result}))
    }

    /// Handle one line of input.
    pub fn handle_line(&mut self, line: &str) -> Option<String> {
        if line.trim().is_empty() {
            return None;
        }
        if line.len() > MAX_MESSAGE {
            return Some(rpc_error(Value::Null, -32600, "message too large").to_string());
        }
        match serde_json::from_str::<Value>(line) {
            Ok(Value::Array(batch)) => {
                let replies: Vec<Value> = batch.iter().filter_map(|m| self.handle(m)).collect();
                if replies.is_empty() {
                    None
                } else {
                    Some(Value::Array(replies).to_string())
                }
            }
            Ok(v) => self.handle(&v).map(|r| r.to_string()),
            Err(e) => Some(rpc_error(Value::Null, -32700, &format!("parse error: {e}")).to_string()),
        }
    }

    /// Serve over stdin/stdout until end of input.
    pub fn serve_stdio(&mut self) -> std::io::Result<()> {
        self.serve(std::io::stdin().lock(), std::io::stdout())
    }

    /// Serve one message per line from `input` to `out` until end of input.
    pub fn serve<R: BufRead, W: Write>(&mut self, mut input: R, mut out: W) -> std::io::Result<()> {
        let mut buf = Vec::new();
        loop {
            let reply = match read_line_capped(&mut input, &mut buf, MAX_MESSAGE)? {
                Line::Eof => return Ok(()),
                Line::TooLong => Some(rpc_error(Value::Null, -32600, "message too large").to_string()),
                // Bad UTF-8 turns into U+FFFD: the JSON parser then answers with a parse error.
                Line::Ok => self.handle_line(String::from_utf8_lossy(&buf).trim_end_matches(['\r', '\n'])),
            };
            if let Some(reply) = reply {
                out.write_all(reply.as_bytes())?;
                out.write_all(b"\n")?;
                out.flush()?;
            }
        }
    }
}

enum Line {
    Eof,
    Ok,
    TooLong,
}

/// Read one line (without limit on what the peer sends, but at most `max`
/// bytes kept): a longer line is skipped to its end and reported as `TooLong`.
fn read_line_capped<R: BufRead>(input: &mut R, buf: &mut Vec<u8>, max: usize) -> std::io::Result<Line> {
    buf.clear();
    let mut too_long = false;
    let mut any = false;
    loop {
        let chunk = match input.fill_buf() {
            Ok(c) => c,
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(e) => return Err(e),
        };
        if chunk.is_empty() {
            return Ok(if !any {
                Line::Eof
            } else if too_long {
                Line::TooLong
            } else {
                Line::Ok
            });
        }
        any = true;
        let (take, done) = match chunk.iter().position(|&b| b == b'\n') {
            Some(i) => (i + 1, true),
            None => (chunk.len(), false),
        };
        if !too_long {
            if buf.len() + take > max.saturating_add(1) {
                too_long = true;
                buf.clear();
            } else {
                buf.extend_from_slice(&chunk[..take]);
            }
        }
        input.consume(take);
        if done {
            return Ok(if too_long { Line::TooLong } else { Line::Ok });
        }
    }
}

fn rpc_error(id: Value, code: i64, msg: &str) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "error": {"code": code, "message": msg}})
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn initialize_list_call() {
        let mut s = Server::new();
        let r = s
            .handle(&json!({"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {}}))
            .unwrap();
        assert_eq!(r["result"]["serverInfo"]["name"], "rustfig");
        let r = s
            .handle(&json!({"jsonrpc": "2.0", "id": 2, "method": "tools/list"}))
            .unwrap();
        assert_eq!(r["result"]["tools"].as_array().unwrap().len(), 4);
        let r = s
            .handle(&json!({"jsonrpc": "2.0", "id": 3, "method": "tools/call", "params": {"name": "rustfig_execute", "arguments": {"command": "shape.circle", "params": {"cx": 600, "cy": 600, "r": 300}}}}))
            .unwrap();
        assert!(r["result"].get("isError").is_none(), "{r}");
        let r = s
            .handle(&json!({"jsonrpc": "2.0", "id": 4, "method": "tools/call", "params": {"name": "rustfig_render", "arguments": {}}}))
            .unwrap();
        assert_eq!(r["result"]["content"][0]["type"], "image");
        let r = s
            .handle(&json!({"jsonrpc": "2.0", "id": 5, "method": "tools/call", "params": {"name": "rustfig_render", "arguments": {"crop": true}}}))
            .unwrap();
        assert_eq!(r["result"]["content"][0]["type"], "image", "{r}");
        assert!(s
            .handle(&json!({"jsonrpc": "2.0", "method": "notifications/initialized"}))
            .is_none());
    }

    #[test]
    fn a_list_of_commands_in_one_call() {
        let mut s = Server::new();
        let call = |s: &mut Server, cmds: Value| {
            let r = s
                .handle(&json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {"name": "rustfig_execute", "arguments": {"commands": cmds}}}))
                .unwrap();
            let text = r["result"]["content"][0]["text"].as_str().unwrap();
            let text: Value = serde_json::from_str(text).unwrap_or_else(|_| Value::String(text.into()));
            (r["result"].get("isError").is_some(), text)
        };
        let (err, v) = call(
            &mut s,
            json!([{"command": "shape.circle", "params": {"cx": 600, "cy": 600, "r": 300}},
                   {"command": "shape.rectangle", "params": {"x": 0, "y": 0, "width": 600, "height": 600}}]),
        );
        assert!(!err, "{v}");
        assert_eq!(v["results"].as_array().unwrap().len(), 2);
        assert_eq!(s.engine.doc().objects.len(), 2);
        // Stops at the first error; what ran before stays.
        let (err, v) = call(
            &mut s,
            json!([{"command": "shape.circle", "params": {"cx": 0, "cy": 0, "r": 100}},
                   {"command": "no.such"},
                   {"command": "shape.circle", "params": {"cx": 0, "cy": 0, "r": 100}}]),
        );
        assert!(err);
        assert_eq!(v["error"]["index"], 1);
        assert_eq!(v["results"].as_array().unwrap().len(), 1);
        assert_eq!(s.engine.doc().objects.len(), 3);
        // Remote limits hold in a list too.
        let (err, v) = call(
            &mut s,
            json!([{"command": "prefs.set", "params": {"resource": "browser", "value": "x"}}]),
        );
        assert!(
            err && v["error"]["message"].as_str().unwrap().contains("forbidden"),
            "{v}"
        );
        let (err, _) = call(&mut s, json!("shape.circle"));
        assert!(err);
    }

    #[test]
    fn bad_input() {
        let mut s = Server::new();
        assert!(s.handle_line("{nope").unwrap().contains("-32700"));
        assert!(s.handle_line("").is_none());
        assert!(s.handle_line("[]").is_none());
        assert!(s
            .handle_line("{\"id\":1,\"method\":\"nope\"}")
            .unwrap()
            .contains("-32601"));
    }

    fn call(s: &mut Server, command: &str, params: Value) -> Value {
        s.handle(&json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call",
            "params": {"name": "rustfig_execute", "arguments": {"command": command, "params": params}}}))
            .unwrap()
    }

    #[test]
    fn program_settings_are_refused() {
        let mut s = Server::new();
        for (c, p) in [
            (
                "prefs.set",
                json!({"resource": "spellcheckcommand", "value": "touch /tmp/x %f"}),
            ),
            ("prefs.set", json!({"resource": "image_editor", "value": "evil"})),
            ("prefs.set", json!({"resource": "Image_Editor", "value": "evil"})),
            ("prefs.set", json!({"resource": "browser", "value": "evil"})),
            ("prefs.set", json!({"resource": "pdf_viewer", "value": "evil"})),
            ("view.set_latex_program", json!({"program": "/tmp/evil"})),
        ] {
            let r = call(&mut s, c, p.clone());
            assert_eq!(r["result"]["isError"], true, "{c} {p}: {r}");
            assert!(
                r["result"]["content"][0]["text"]
                    .as_str()
                    .unwrap()
                    .contains("forbidden"),
                "{r}"
            );
        }
        assert!(s.engine.prefs.str("spellcheckcommand").is_none());
        assert!(s.engine.prefs.rustfig.latex_program.is_none());
        // Other settings and removing a program setting still work.
        let r = call(&mut s, "prefs.set", json!({"resource": "grid_unit", "value": "1/8"}));
        assert!(r["result"].get("isError").is_none(), "{r}");
        let r = call(&mut s, "prefs.set", json!({"resource": "image_editor", "value": null}));
        assert!(r["result"].get("isError").is_none(), "{r}");
        let r = call(&mut s, "view.set_latex_program", json!({"program": ""}));
        assert!(r["result"].get("isError").is_none(), "{r}");
    }

    #[test]
    fn bad_bytes_and_long_lines_do_not_end_the_server() {
        let mut input: Vec<u8> = Vec::new();
        input.extend_from_slice(b"{\"id\":1,\"method\":\"ping\"}\n");
        input.extend_from_slice(b"\xff\xfe not utf8\n");
        input.extend_from_slice(b"{\"id\":2,\"method\":\"ping\"}\n");
        input.extend(std::iter::repeat_n(b'a', MAX_MESSAGE + 10));
        input.extend_from_slice(b"\n{\"id\":3,\"method\":\"ping\"}\n");
        let mut out = Vec::new();
        Server::new().serve(&input[..], &mut out).unwrap();
        let text = String::from_utf8(out).unwrap();
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(lines.len(), 5, "{text}");
        assert!(lines[0].contains("\"id\":1"));
        assert!(lines[1].contains("-32700"), "{}", lines[1]);
        assert!(lines[2].contains("\"id\":2"));
        assert!(lines[3].contains("too large"), "{}", lines[3]);
        assert!(lines[4].contains("\"id\":3"));
    }
}
