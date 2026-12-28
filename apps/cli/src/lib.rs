//! rustfig-cli: convert, inspect and benchmark figures; run the MCP server.
//! A library, so that the `rustfig` program runs it too when it is started
//! under the name `rustfig-cli` (one program on disk instead of two).

use rustfig_engine::Engine;
use rustfig_geom::Point;
use rustfig_model::{Document, Object, ObjectKind, PolyKind, Polyline, Style};
use rustfig_render::{raster, SceneOptions};
use serde_json::{json, Value};
use std::process::ExitCode;
use std::time::Instant;

const USAGE: &str = "usage:
  rustfig-cli convert IN OUT [--format LANG] [--tex PROGRAM] [--SETTING VALUE]...
        OUT: .fig or .figz saves (Fig 4; --format fig32 writes Fig 3.2 for xfig);
        otherwise an export language, from --format or the file's extension.
        The output depends only on the file and the flags, never on your
        settings: the export settings' defaults (as File > Export with Reset to
        defaults), the figure's own LaTeX preamble, TeX from the PATH (--tex
        names a program). Each export setting is a flag: --margin 5mm,
        --page A4, --background none, --resolution 600, --grayscale, --no-antialias
  rustfig-cli convert --help [LANG] list the settings (of one language)
  rustfig-cli formats [LANG]        list the export languages, or one language's options
  rustfig-cli info FILE
  rustfig-cli thumbnail IN OUT.png [--size N]   fit the figure into N x N pixels (default 256; the file manager thumbnailer)
  rustfig-cli perf [--paths N]      check performance budgets on a synthetic document
  rustfig-cli bench FILE            time render, save and open for one file
  rustfig-cli mcp                   run the MCP server on stdio";

/// The command line: `rustfig-cli` (this crate's program) and `rustfig` started under that name.
pub fn run() -> ExitCode {
    ExitCode::from(status())
}

/// [`run`] as an exit status (0 for success), for `rustfig`, which ends with `process::exit`.
pub fn status() -> u8 {
    let args: Vec<String> = rustfig_engine::cmdline::process_args();
    let result = match args.first().map(String::as_str) {
        Some("convert") => convert(&args[1..]),
        Some("thumbnail") => rustfig_engine::thumbnail::run(&args[1..]),
        Some("info") => info(&args[1..]),
        Some("formats") => formats(args.get(1).map(String::as_str)),
        Some("perf") => perf(&args[1..]),
        Some("bench") => bench(&args[1..]),
        Some("mcp") => rustfig_mcp::Server::new().serve_stdio().map_err(|e| e.to_string()),
        Some("--version") => {
            println!("rustfig-cli {}", env!("CARGO_PKG_VERSION"));
            Ok(())
        }
        _ => Err(USAGE.to_string()),
    };
    match result {
        Ok(()) => 0,
        Err(e) => {
            eprintln!("{e}");
            1
        }
    }
}

fn opt(args: &[String], name: &str) -> Option<String> {
    args.iter()
        .position(|a| a == name)
        .and_then(|i| args.get(i + 1))
        .cloned()
}

fn open(path: &str) -> Result<Engine, String> {
    let mut e = Engine::new();
    e.execute("file.open", &json!({ "path": path }))
        .map_err(|e| e.message)?;
    Ok(e)
}

type JsonMap = serde_json::Map<String, Value>;

/// Convert's own flags: (flag, takes a value).
const CONVERT_FLAGS: &[(&str, bool)] = &[
    ("--format", true),
    ("--option", true),
    ("--tex", true),
    // Before F21 it ignored the saved settings, which convert now never reads.
    ("--defaults", false),
];

fn number(flag: &str, v: &str) -> Result<f64, String> {
    v.trim()
        .parse::<f64>()
        .ok()
        .filter(|n| n.is_finite())
        .ok_or_else(|| format!("{flag} needs a number, not {v:?}"))
}

/// Whether `v` reads as a flag's value (on/off).
fn flag_word(v: &str) -> Option<bool> {
    match v.to_ascii_lowercase().as_str() {
        "on" | "true" | "yes" => Some(true),
        "off" | "false" | "no" => Some(false),
        _ => None,
    }
}

/// Convert's flags as named export settings (V26, one `--key` per setting
/// of `rustfig_engine::export::settings`, `-` or `_` alike; `--no-key` for
/// a flag), checked by the engine as for `file.export`'s `settings`. The
/// flags of RustFig 0.9 are read as their settings for one release.
fn settings_flags(args: &[String], bitmap: bool) -> Result<JsonMap, String> {
    let mut s = JsonMap::new();
    let mut i = 0;
    while i < args.len() {
        let flag = args.get(i).map(String::as_str).unwrap_or_default();
        i += 1;
        if let Some(&(_, takes)) = CONVERT_FLAGS.iter().find(|(f, _)| *f == flag) {
            i += usize::from(takes);
            continue;
        }
        let name = flag
            .strip_prefix("--")
            .ok_or_else(|| format!("unknown argument {flag:?}\n{USAGE}"))?;
        let (neg, name) = match name.strip_prefix("no-") {
            Some(n) => (true, n),
            None => (false, name),
        };
        let key = name.replace('-', "_");
        let value = |i: &mut usize| -> Result<String, String> {
            let v = args.get(*i).ok_or_else(|| format!("{flag} needs a value"))?;
            *i += 1;
            Ok(v.clone())
        };
        // RustFig 0.9's flags.
        let (key, v): (&str, Value) = match key.as_str() {
            "border" => {
                let n = number(flag, &value(&mut i)?)?;
                let m = if bitmap {
                    format!("{}in", n / 80.0)
                } else {
                    format!("{n}pt")
                };
                ("margin", json!(m))
            }
            "dpi" => ("resolution", json!(number(flag, &value(&mut i)?)?)),
            "smoothing" => {
                let v = value(&mut i)?;
                let on = match v.to_ascii_lowercase().as_str() {
                    "none" | "1" => false,
                    "some" | "2" | "more" | "4" => true,
                    _ => return Err(format!("--smoothing needs none, some or more, not {v:?}")),
                };
                ("antialias", json!(on))
            }
            "page_mode" => ("page", json!(if neg { "figure" } else { "paper" })),
            "embed" => ("embed_figure", json!(!neg)),
            "latex" => ("latex_text", json!(if neg { "as_written" } else { "typeset" })),
            "asy_splines" => ("splines", json!(value(&mut i)?)),
            "magnification" => ("scale", json!(format!("{}%", number(flag, &value(&mut i)?)?))),
            _ => {
                let set = rustfig_engine::export::settings::setting(&key)
                    .ok_or_else(|| format!("unknown flag {flag:?} (rustfig-cli convert --help lists them)"))?;
                let v = if set.kind == rustfig_engine::export::settings::Kind::Flag {
                    // `--grayscale`, `--grayscale off`, `--no-grayscale`.
                    let given = args.get(i).and_then(|a| flag_word(a));
                    if given.is_some() {
                        i += 1;
                    }
                    json!(given.unwrap_or(true) != neg)
                } else if neg {
                    return Err(format!("{flag}: only on/off settings take --no-"));
                } else {
                    json!(value(&mut i)?)
                };
                (set.key, v)
            }
        };
        s.insert(key.to_string(), v);
    }
    Ok(s)
}

/// `rustfig-cli convert --help [LANG]`: the settings by group, all of
/// them or those of one language.
pub fn settings_help(lang: Option<&str>) -> Result<String, String> {
    use rustfig_engine::export::settings::{Kind, SETTINGS};
    let lang = match lang {
        Some(l) => Some(
            rustfig_engine::export::languages::language(l)
                .map(|l| l.id)
                .ok_or_else(|| format!("unknown language {l:?}"))?,
        ),
        None => None,
    };
    let mut out = String::new();
    let mut group = None;
    for s in SETTINGS.iter().filter(|s| lang.is_none_or(|l| s.applies_to(l))) {
        if group != Some(s.group) {
            group = Some(s.group);
            out.push_str(&format!("{}:\n", s.group.name()));
        }
        let arg = match s.kind {
            Kind::Flag => "[on|off]".to_string(),
            Kind::Choice(c) => c.join("|"),
            Kind::Number(lo, hi) => format!("{lo}..{hi}"),
            Kind::Length => "LENGTH".into(),
            Kind::LengthPair => "X,Y".into(),
            Kind::Color => "COLOR".into(),
            Kind::Text => "TEXT".into(),
            Kind::Scale => "SCALE".into(),
            Kind::Depths => "+LIST|-LIST".into(),
        };
        let flag = format!("--{} {arg}", s.key.replace('_', "-"));
        out.push_str(&format!("  {flag:36} {}", s.help));
        if lang.is_none() {
            out.push_str(&format!(" [{}]", s.formats.join(" ")));
        }
        out.push('\n');
    }
    Ok(out)
}

/// `rustfig-cli convert ARGS…` (public for the tests).
pub fn convert(args: &[String]) -> Result<(), String> {
    if matches!(args.first().map(String::as_str), Some("--help" | "-h")) {
        print!("{}", settings_help(args.get(1).map(String::as_str))?);
        return Ok(());
    }
    let (Some(input), Some(output)) = (args.first(), args.get(1)) else {
        return Err(USAGE.into());
    };
    let flags = args.get(2..).unwrap_or_default();
    let lower = output.to_ascii_lowercase();
    let format = opt(flags, "--format");
    let lang = format
        .as_deref()
        .and_then(rustfig_engine::export::languages::language)
        .or_else(|| {
            let ext = lower.rsplit_once('.').map(|(_, e)| e)?;
            rustfig_engine::export::languages::LANGUAGES
                .iter()
                .find(|l| l.extension == ext || l.aliases.contains(&ext))
        });
    let bitmap = lang.is_some_and(|l| matches!(l.id, "png" | "jpeg" | "tiff"));
    let named = settings_flags(flags, bitmap)?;
    let mut e = open(input)?;
    if let Some(tex) = opt(flags, "--tex") {
        e.execute("view.set_latex_program", &json!({ "program": tex }))
            .map_err(|e| e.message)?;
        if e.latex.program().is_none() {
            return Err(format!("--tex: {tex}: no such TeX program"));
        }
    }
    // A figure (Fig 4, or packed .figz) is saved; `--format fig32` writes
    // Fig 3.2 for xfig through the export.
    let fig32 = format.as_deref().is_some_and(|f| f.eq_ignore_ascii_case("fig32"));
    if !fig32 && (lower.ends_with(".fig") || lower.ends_with(".xfig") || lower.ends_with(".figz")) {
        e.execute("file.save", &json!({ "path": output }))
            .map_err(|e| e.message)?;
        return Ok(());
    }
    // What the Export panel sends: the language's named settings, the
    // defaults with the flags laid over them.
    let mut p = json!({ "path": output, "settings": Value::Object(named) });
    if let Some(f) = format {
        p["format"] = json!(f);
    }
    let mut options = serde_json::Map::new();
    for (i, a) in flags.iter().enumerate() {
        if a != "--option" {
            continue;
        }
        let kv = flags.get(i + 1).ok_or("--option needs KEY=VALUE")?;
        let (k, v) = kv.split_once('=').unwrap_or((kv.as_str(), "true"));
        // Numbers stay text: the engine reads them, and depth lists like
        // -5 or titles like 2024 must stay as written.
        let value = match v {
            "true" => json!(true),
            "false" => json!(false),
            _ => json!(v),
        };
        options.insert(k.to_string(), value);
    }
    if !options.is_empty() {
        p["options"] = Value::Object(options);
    }
    let r = e.execute("file.export", &p).map_err(|e| e.message)?;
    for w in r["warnings"].as_array().into_iter().flatten().filter_map(Value::as_str) {
        eprintln!("rustfig-cli: {w}");
    }
    Ok(())
}

fn formats(lang: Option<&str>) -> Result<(), String> {
    if let Some(lang) = lang {
        let id = rustfig_engine::export::languages::language(lang)
            .map(|l| l.id)
            .ok_or_else(|| format!("unknown language {lang:?}"))?;
        println!("{id} settings (rustfig-cli convert IN OUT --KEY VALUE):");
        print!("{}", settings_help(Some(id))?);
        return Ok(());
    }
    let mut e = Engine::new();
    let v = e.execute("file.export_formats", &json!({})).map_err(|e| e.message)?;
    let all = v["formats"].as_array().cloned().unwrap_or_default();
    for f in &all {
        let status = match (f["status"].as_str(), f["task"].as_str()) {
            (Some("available"), _) => "available".to_string(),
            (Some(s), Some(t)) => format!("{s} ({t})"),
            (s, _) => s.unwrap_or_default().to_string(),
        };
        println!(
            "{:10} .{:9} {:34} {}",
            f["id"].as_str().unwrap_or_default(),
            f["extension"].as_str().unwrap_or_default(),
            f["description"].as_str().unwrap_or_default(),
            status
        );
    }
    Ok(())
}

fn info(args: &[String]) -> Result<(), String> {
    let path = args.first().ok_or(USAGE)?;
    let mut e = open(path)?;
    let v = e.execute("doc.info", &json!({})).map_err(|e| e.message)?;
    println!("{}", serde_json::to_string_pretty(&v).unwrap_or_default());
    Ok(())
}

/// A synthetic document of `n` paths (boxes, polylines, splines, circles, texts).
fn synthetic(n: usize) -> Document {
    let mut doc = Document::new();
    let cols = (n as f64).sqrt().ceil().max(1.0) as usize;
    for i in 0..n {
        let x = (i % cols) as f64 * 300.0;
        let y = (i / cols) as f64 * 300.0;
        let mut s = Style::default();
        s.depth = (i % 100) as i32;
        s.pen_color = rustfig_model::Color::xfig((i % 32) as u32);
        if i % 3 == 0 {
            s.area_fill = 20;
            s.fill_color = rustfig_model::Color::xfig(((i + 5) % 32) as u32);
        }
        let kind = match i % 5 {
            0 => ObjectKind::Polyline(Polyline::rect(s, Point::new(x, y), Point::new(x + 200.0, y + 150.0))),
            1 => ObjectKind::Polyline(Polyline::new(
                PolyKind::Polyline,
                s,
                vec![
                    Point::new(x, y),
                    Point::new(x + 100.0, y + 200.0),
                    Point::new(x + 200.0, y),
                ],
            )),
            2 => ObjectKind::Spline(rustfig_model::Spline::new(
                rustfig_model::SplineKind::X,
                false,
                s,
                vec![
                    Point::new(x, y),
                    Point::new(x + 80.0, y + 200.0),
                    Point::new(x + 160.0, y),
                    Point::new(x + 240.0, y + 200.0),
                ],
            )),
            3 => ObjectKind::Ellipse(rustfig_model::Ellipse {
                kind: rustfig_model::EllipseKind::CircleRadius,
                style: s,
                direction: 1,
                angle: 0.0,
                center: Point::new(x + 100.0, y + 100.0),
                radii: Point::new(90.0, 90.0),
                start: Point::new(x, y),
                end: Point::new(x, y),
            }),
            _ => ObjectKind::Polyline(Polyline::new(
                PolyKind::Polygon,
                s,
                vec![
                    Point::new(x, y),
                    Point::new(x + 200.0, y + 50.0),
                    Point::new(x + 100.0, y + 200.0),
                ],
            )),
        };
        doc.objects.push(std::sync::Arc::new(Object::new(kind)));
    }
    doc.assign_ids();
    doc
}

fn time<T>(f: impl FnOnce() -> T) -> (T, f64) {
    let t = Instant::now();
    let r = f();
    (r, t.elapsed().as_secs_f64() * 1000.0)
}

fn load_average() -> Option<f64> {
    let s = std::fs::read_to_string("/proc/loadavg").ok()?;
    s.split_whitespace().next()?.parse().ok()
}

struct Report {
    rows: Vec<(String, f64, f64)>,
}

impl Report {
    fn add(&mut self, name: &str, ms: f64, budget: f64) {
        self.rows.push((name.to_string(), ms, budget));
    }
    fn print(&self) -> bool {
        let mut ok = true;
        println!("{:<28} {:>10} {:>10}  status", "measurement", "ms", "budget");
        for (n, ms, b) in &self.rows {
            let pass = ms <= b;
            ok &= pass;
            println!("{n:<28} {ms:>10.1} {b:>10.0}  {}", if pass { "ok" } else { "OVER" });
        }
        if let Some(l) = load_average() {
            if l > 2.0 {
                println!("warning: load average {l:.1}; timings are noisy");
            }
        }
        ok
    }
}

fn measure_doc(doc: &Document, report: &mut Report, scale_budget: f64) -> Result<(), String> {
    let (scene, ms) = time(|| {
        rustfig_render::build_scene(
            doc,
            &SceneOptions {
                screen: true,
                ..Default::default()
            },
        )
    });
    report.add("scene build", ms, 400.0 * scale_budget);
    let (bb, ms) = time(|| rustfig_format::bridge::document_bounds(doc));
    report.add("bounds (fig2dev)", ms, 200.0 * scale_budget);
    let (w, h) = (1280u32, 860u32);
    let mut view = rustfig_engine::View {
        size: (f64::from(w), f64::from(h)),
        ..Default::default()
    };
    view.fit(&bb);
    let render = |view: &rustfig_engine::View| -> Result<f64, String> {
        let opts = raster::RasterOptions {
            transform: view.transform(),
            min_line_px: 1.0,
            adjust_px: 0.0,
            pattern: rustfig_render::pattern::PatternFrame::screen(),
        };
        let (pm, ms) = time(|| rustfig_render::rasterize_banded(&scene, w, h, &opts));
        pm.ok_or("cannot allocate pixmap")?;
        Ok(ms)
    };
    report.add("render (fit)", render(&view)?, 1500.0 * scale_budget);
    view.pan_pixels(200.0, 100.0);
    report.add("render (pan)", render(&view)?, 1500.0 * scale_budget);
    let c = rustfig_geom::Point::new(640.0, 430.0);
    view.zoom_about(view.zoom * 4.0, c);
    report.add("render (zoom x4)", render(&view)?, 800.0 * scale_budget);

    let mut e = Engine::new();
    e.replace_document(doc.clone(), None);
    let pts: Vec<Point> = (0..1000)
        .map(|i| {
            Point::new(
                bb.min.x + (i as f64 * 37.0) % bb.width().max(1.0),
                bb.min.y + (i as f64 * 53.0) % bb.height().max(1.0),
            )
        })
        .collect();
    let (_, ms) = time(|| pts.iter().filter_map(|p| e.hit_test(*p, 30.0)).count());
    report.add("hit test (per click)", ms / 1000.0, 20.0 * scale_budget);
    // A1, A9: one-object edits and their undo, on the document plus 5,000
    // texts (re-measuring every text made each edit cost milliseconds).
    for i in 0..5000 {
        let (x, y) = (
            bb.min.x + (i % 100) as f64 * 400.0,
            bb.max.y + 600.0 + (i / 100) as f64 * 300.0,
        );
        e.execute("shape.text", &json!({"x": x, "y": y, "text": format!("label {i}")}))
            .map_err(|e| e.message)?;
    }
    let ids: Vec<u64> = e.doc().objects.iter().step_by(97).take(50).map(|o| o.id.0).collect();
    let (_, ms) = time(|| {
        for id in &ids {
            let _ = e.execute("transform.move", &json!({"ids": [id], "dx": 15, "dy": 0}));
        }
    });
    report.add("edit (one object)", ms / ids.len().max(1) as f64, 10.0 * scale_budget);
    let (_, ms) = time(|| {
        for _ in &ids {
            e.undo();
        }
    });
    report.add("undo (one step)", ms / ids.len().max(1) as f64, 5.0 * scale_budget);
    // What Save and Open do since 1.0 (V6): the native Fig 4 text (the
    // previous tag's bench times its own Save, Fig 3.2).
    let (text, ms) = time(|| rustfig_format::fig4::write_fig4(doc));
    report.add("save .fig", ms, 800.0 * scale_budget);
    let (parsed, ms) = time(|| rustfig_format::fig4::read_fig4(text.as_bytes()));
    parsed.map_err(|e| e.to_string())?;
    report.add("open .fig", ms, 1200.0 * scale_budget);
    // As `file.export` exports: Fig text through fig2dev's reader and driver.
    let (svg, ms) = time(|| rustfig_engine::export::export(doc, "svg", &[], None));
    svg?;
    report.add("export SVG", ms, 1500.0 * scale_budget);
    Ok(())
}

/// The leaves of an object (compounds opened).
fn leaves<'a>(o: &'a Object, out: &mut Vec<&'a Object>, cap: usize) {
    if out.len() >= cap {
        return;
    }
    match &o.kind {
        ObjectKind::Compound(c) => c.objects.iter().for_each(|x| leaves(x, out, cap)),
        _ => out.push(o),
    }
}

/// P6: group everything into one compound, then drag it in Move mode as the
/// canvas does (press on a member, pointer moves with `overlay()` asked for
/// each, release): ms per move step and per grouping.
fn measure_group_drag(doc: &Document, report: &mut Report, scale_budget: f64) -> Result<(), String> {
    let mut e = Engine::new();
    e.replace_document(doc.clone(), None);
    if doc.objects.len() < 2 {
        return Ok(());
    }
    // Commands on a large selection must stay linear (`Vec::contains` or
    // `Document::get` per selected id made these take seconds).
    let (r, ms) = time(|| e.execute("edit.select_all", &json!({})));
    r.map_err(|e| e.message)?;
    report.add("select all", ms, 200.0 * scale_budget);
    let (r, ms) = time(|| e.execute("transform.move", &json!({"dx": 60, "dy": 0, "reappend": true})));
    r.map_err(|e| e.message)?;
    report.add("move all (selected)", ms, 500.0 * scale_budget);
    let (r, ms) = time(|| e.execute("object.group", &json!({})));
    r.map_err(|e| e.message)?;
    report.add("group all", ms, 1000.0 * scale_budget);
    let Some(group) = e.doc().objects.first().cloned() else {
        return Ok(());
    };
    let mut ls = Vec::new();
    leaves(&group, &mut ls, 300);
    let tol = 40.0;
    let press = ls
        .iter()
        .map(|o| {
            let b = o.geometry_bbox();
            Point::new(b.min.x, (b.min.y + b.max.y) / 2.0)
        })
        .find(|p| e.hit_test(*p, tol).is_some());
    let Some(p0) = press else {
        println!("drag: no pickable point found, skipped");
        return Ok(());
    };
    let before = e.doc().objects.first().map(|o| o.geometry_bbox());
    e.execute("tool.move", &json!({})).map_err(|e| e.message)?;
    use rustfig_engine::tools::{Button, ToolEvent};
    let ev = |e: &mut Engine, ev| e.tool_event(ev).map_err(|e| e.message);
    ev(
        &mut e,
        ToolEvent::Press {
            pos: p0,
            button: Button::Left,
            shift: false,
        },
    )?;
    let steps = 40usize;
    let (r, ms) = time(|| {
        for i in 1..=steps {
            let pos = Point::new(p0.x + 40.0 * i as f64, p0.y + 20.0 * i as f64);
            ev(&mut e, ToolEvent::Move { pos })?;
            let _ = e.overlay();
        }
        Ok::<(), String>(())
    });
    r?;
    report.add("drag (per move step)", ms / steps as f64, 20.0 * scale_budget);
    let end = Point::new(p0.x + 40.0 * steps as f64, p0.y + 20.0 * steps as f64);
    let (r, ms) = time(|| {
        ev(
            &mut e,
            ToolEvent::Release {
                pos: end,
                button: Button::Left,
            },
        )
    });
    r?;
    report.add("drag release (commit)", ms, 100.0 * scale_budget);
    let after = e.doc().objects.first().map(|o| o.geometry_bbox());
    match (before, after) {
        (Some(a), Some(b)) if (b.min.x - a.min.x - 40.0 * steps as f64).abs() < 300.0 => {}
        (a, b) => return Err(format!("the drag did not move the group: {a:?} -> {b:?}")),
    }
    Ok(())
}

fn perf(args: &[String]) -> Result<(), String> {
    // Timings must not depend on the installed fonts (F1).
    rustfig_engine::text::set_builtin_fonts(true);
    let n = opt(args, "--paths")
        .and_then(|v| v.parse().ok())
        .unwrap_or(50_000usize)
        .clamp(1, 2_000_000);
    println!("synthetic document: {n} paths");
    let doc = synthetic(n);
    let mut report = Report { rows: Vec::new() };
    let scale = (n as f64 / 50_000.0).max(0.02);
    measure_doc(&doc, &mut report, scale)?;
    measure_group_drag(&doc, &mut report, scale)?;
    if report.print() {
        Ok(())
    } else {
        Err("some budgets were exceeded".into())
    }
}

fn bench(args: &[String]) -> Result<(), String> {
    rustfig_engine::text::set_builtin_fonts(true); // see perf()
    let path = args.first().ok_or(USAGE)?;
    let (e, ms) = time(|| open(path));
    let e = e?;
    println!("open: {ms:.1} ms, {} objects", e.doc().leaf_count());
    let mut report = Report { rows: Vec::new() };
    measure_doc(e.doc(), &mut report, 1.0)?;
    measure_group_drag(e.doc(), &mut report, 1.0)?;
    report.print();
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn convert_help_lists_the_settings_of_a_language() {
        let pdf = settings_help(Some("pdf")).unwrap();
        assert!(
            pdf.contains("--margin") && pdf.contains("--page") && pdf.contains("Page and size:"),
            "{pdf}"
        );
        assert!(!pdf.contains("--quality") && !pdf.contains("--resolution"), "{pdf}");
        let png = settings_help(Some("png")).unwrap();
        assert!(png.contains("--resolution") && png.contains("--antialias"), "{png}");
        let all = settings_help(None).unwrap();
        for s in rustfig_engine::export::settings::SETTINGS {
            assert!(all.contains(&format!("--{} ", s.key.replace('_', "-"))), "{}", s.key);
        }
        assert!(settings_help(Some("nope")).is_err());
    }

    #[test]
    fn flags_become_named_settings() {
        let a = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        let s = settings_flags(
            &a(&["--margin", "5mm", "--grayscale", "--no-antialias", "--format", "png"]),
            true,
        )
        .unwrap();
        assert_eq!(s["margin"], "5mm");
        assert_eq!(s["grayscale"], true);
        assert_eq!(s["antialias"], false);
        assert!(!s.contains_key("format"));
        let s = settings_flags(&a(&["--embed-figure", "off", "--latex-text", "as_written"]), false).unwrap();
        assert_eq!(s["embed_figure"], false);
        assert_eq!(s["latex_text"], "as_written");
        // RustFig 0.9's flags.
        let s = settings_flags(
            &a(&["--dpi", "96", "--border", "8", "--smoothing", "none", "--page-mode"]),
            true,
        )
        .unwrap();
        assert_eq!(s["resolution"], 96.0);
        assert_eq!(s["margin"], "0.1in");
        assert_eq!(s["antialias"], false);
        assert_eq!(s["page"], "paper");
        assert!(settings_flags(&a(&["--wobble", "1"]), false).is_err());
        assert!(settings_flags(&a(&["--margin"]), false).is_err());
        assert!(settings_flags(&a(&["--no-margin"]), false).is_err());
        assert!(settings_flags(&a(&["loose"]), false).is_err());
    }
}
