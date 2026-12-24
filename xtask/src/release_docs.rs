//! Release-check steps 6, 7 and 9 (plan P10, R4): the documentation matches the release.
//!
//! - Step 6, help and manual size: the help tests (`rustfig-ui-egui`'s `help` module, the
//!   website's manual pages in `xtask`'s `site` tests), and no manual topic removed or shrunk by
//!   more than a quarter since the previous tag.
//! - Step 7, spelling: the words added since the previous tag to the manual, `docs/mcp.md`, the
//!   README, the bundled skill and the program's messages (string literals with a blank) are
//!   checked with aspell's American dictionary (`en_US`: British spellings are errors, as
//!   RustFig writes American English). Code (inline and blocks), links, words with capitals inside
//!   or digits are left out; words of the project are listed in [`ALLOW`].
//! - Step 9, documentation: every relative link in the manual, the README and `docs/mcp.md`
//!   resolves (a file, and a heading for `#anchor`s in Markdown files), the manual's index lists
//!   every topic, every command id the documents name exists, every command is in the manual (by
//!   its id or menu label) or in [`BY_MODE`] (commands a mode or panel runs, documented with it),
//!   every MCP tool is in `docs/mcp.md` and the AI assistants topic, and every example runs: the
//!   command lines (`rustfig-cli …`, `rustfig fig2dev …`, `fig2dev …`) of the documents with the
//!   release build in a scratch folder holding the files they name, and the JSON messages (a
//!   control-channel or MCP call) through the engine.
//!
//! The previous tag is the command's argument (`cargo xtask release-check v0.9.0-beta.12`),
//! else the newest tag.

use std::collections::BTreeSet;
use std::fmt::Write as _;
use std::path::Path;
use std::process::Command;

use pulldown_cmark::{CodeBlockKind, Event, Parser, Tag, TagEnd};

/// Documents whose examples, links and command names are checked (repo-relative; the manual's
/// topics are added).
const DOCS: &[&str] = &["README.md", "docs/mcp.md", "skills/rustfig/SKILL.md"];

/// Words of the project that aspell does not know (lowercase).
pub const ALLOW: &str = include_str!("../fixtures/spelling-allow.txt");

/// Commands not named in the manual by id or label because a mode, a panel or the canvas runs
/// them: lines `ID TOPIC[,TOPIC]` (the topics that document that mode or panel).
pub const BY_MODE: &str = include_str!("../fixtures/doc-commands.txt");

fn by_mode() -> Vec<(&'static str, &'static str)> {
    BY_MODE
        .lines()
        .filter(|l| !l.trim().is_empty() && !l.starts_with('#'))
        .filter_map(|l| l.split_once(' '))
        .map(|(a, b)| (a.trim(), b.trim()))
        .collect()
}

/// The UI's own command ids (`crates/ui-egui/src/menus.rs`), which the control channel's
/// `ui.run` takes.
fn ui_commands(root: &Path) -> BTreeSet<String> {
    let src = read(root, "crates/ui-egui/src/menus.rs");
    src.split("id: \"")
        .skip(1)
        .filter_map(|r| r.split('"').next())
        .map(str::to_string)
        .collect()
}

/// Files an example may name, written into the scratch folder before the examples run.
const EXAMPLE_FILES: &[&str] = &["in.fig", "drawing.fig", "FILE.fig", "figure.fig", "a.fig"];

fn esc(s: &str) -> String {
    super::esc(s)
}

/// The previous tag: the first argument that is no option (and not `--steps`' list), else the
/// newest tag.
pub fn previous_tag(root: &Path) -> Result<String, String> {
    let args: Vec<String> = std::env::args().skip(2).collect();
    let mut skip = false;
    for a in &args {
        if skip {
            skip = false;
            continue;
        }
        if a == "--steps" {
            skip = true;
            continue;
        }
        if !a.starts_with('-') {
            return Ok(a.clone());
        }
    }
    let o = Command::new("git")
        .args(["describe", "--tags", "--abbrev=0"])
        .current_dir(root)
        .output()
        .map_err(|e| format!("git describe: {e}"))?;
    let tag = String::from_utf8_lossy(&o.stdout).trim().to_string();
    if tag.is_empty() {
        return Err("no previous tag (git describe --tags found none)".into());
    }
    Ok(tag)
}

fn git_show(root: &Path, tag: &str, path: &str) -> Option<String> {
    let o = Command::new("git")
        .args(["show", &format!("{tag}:{path}")])
        .current_dir(root)
        .output()
        .ok()?;
    o.status
        .success()
        .then(|| String::from_utf8_lossy(&o.stdout).into_owned())
}

fn git_files(root: &Path, tag: &str, dir: &str) -> Vec<String> {
    Command::new("git")
        .args(["ls-tree", "-r", "--name-only", tag, dir])
        .current_dir(root)
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).lines().map(str::to_string).collect())
        .unwrap_or_default()
}

fn manual_topics(root: &Path) -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir(root.join("docs/manual"))
        .map(|rd| {
            rd.flatten()
                .filter_map(|e| e.file_name().into_string().ok())
                .filter(|n| n.ends_with(".md"))
                .map(|n| format!("docs/manual/{n}"))
                .collect()
        })
        .unwrap_or_default();
    v.sort();
    v
}

fn read(root: &Path, rel: &str) -> String {
    std::fs::read_to_string(root.join(rel)).unwrap_or_default()
}

fn list(h: &mut String, bad: &[String]) {
    h.push_str("<ul>");
    for b in bad {
        let _ = write!(h, "<li class=bad>{}</li>", esc(b));
    }
    h.push_str("</ul>");
}

// ---------------------------------------------------------------- step 6

/// Topics removed or shrunk by more than a quarter since `tag`: (topic, old bytes, new bytes).
pub fn shrunk(root: &Path, tag: &str) -> Vec<(String, usize, usize)> {
    let mut v = Vec::new();
    for rel in git_files(root, tag, "docs/manual")
        .iter()
        .filter(|f| f.ends_with(".md"))
    {
        let old = git_show(root, tag, rel).map_or(0, |s| s.len());
        let new = std::fs::read_to_string(root.join(rel)).map_or(0, |s| s.len());
        if new * 4 < old * 3 {
            v.push((rel.clone(), old, new));
        }
    }
    v
}

pub fn step6(root: &Path, mut cargo: Command, cargo2: Command, tag: &str) -> (bool, String) {
    let mut h = String::new();
    let mut ok = true;
    let mut run = |mut c: Command, args: &[&str], what: &str, h: &mut String| {
        let st = c
            .args(args)
            .current_dir(root)
            .env("FIG2DEV_BUILTIN_FONTS", "1")
            .status();
        let passed = st.is_ok_and(|s| s.success());
        ok &= passed;
        let _ = write!(
            h,
            "<p class={}>{what}: {}</p>",
            if passed { "ok" } else { "bad" },
            if passed { "passed" } else { "FAILED" }
        );
    };
    run(
        std::mem::replace(&mut cargo, Command::new("true")),
        &["test", "-q", "-p", "rustfig-ui-egui", "--lib", "help::"],
        "help tests (rustfig-ui-egui help::)",
        &mut h,
    );
    run(
        cargo2,
        &["test", "-q", "-p", "xtask", "site::"],
        "website manual tests (xtask site::)",
        &mut h,
    );
    let s = shrunk(root, tag);
    if s.is_empty() {
        let _ = write!(
            h,
            "<p>No manual topic removed or shrunk by more than a quarter since {}.</p>",
            esc(tag)
        );
    } else {
        ok = false;
        let bad: Vec<String> = s
            .iter()
            .map(|(t, o, n)| {
                if *n == 0 {
                    format!("{t}: removed since {tag}")
                } else {
                    format!("{t}: {o} bytes at {tag}, {n} now")
                }
            })
            .collect();
        list(&mut h, &bad);
    }
    (ok, h)
}

// ---------------------------------------------------------------- step 7

/// The prose of a Markdown document: no code, no link targets.
pub fn prose(md: &str) -> String {
    let mut out = String::new();
    let mut in_code = false;
    for ev in Parser::new(md) {
        match ev {
            Event::Start(Tag::CodeBlock(_)) => in_code = true,
            Event::End(TagEnd::CodeBlock) => in_code = false,
            Event::Text(t) if !in_code => {
                out.push_str(&t);
                out.push(' ');
            }
            Event::SoftBreak | Event::HardBreak => out.push(' '),
            _ => {}
        }
    }
    out
}

/// Words worth checking: letters only (with an apostrophe inside, as `doesn't`), at least
/// three, all lowercase (names and sentence starts are left out).
pub fn words(text: &str) -> BTreeSet<String> {
    let mut set = BTreeSet::new();
    let text = text.replace('’', "'");
    for raw in text.split(|c: char| !(c.is_alphanumeric() || c == '\'' || c == '_')) {
        let w = raw.trim_matches('\'');
        let w = w.strip_suffix("'s").unwrap_or(w);
        if w.chars().filter(char::is_ascii_alphabetic).count() < 3 {
            continue;
        }
        if !w.chars().all(|c| c.is_ascii_lowercase() || c == '\'') {
            continue;
        }
        set.insert(w.to_string());
    }
    set
}

/// String literals with a blank in Rust source lines (messages, labels): escapes and format
/// placeholders become blanks.
fn literals(lines: &str) -> String {
    let mut out = String::new();
    for l in lines.lines() {
        if l.trim_start().starts_with("//") {
            continue;
        }
        let mut parts = l.split('"');
        parts.next();
        while let Some(lit) = parts.next() {
            if lit.contains(' ') {
                let mut clean = String::new();
                let mut chars = lit.chars();
                while let Some(c) = chars.next() {
                    match c {
                        '\\' => {
                            chars.next();
                            clean.push(' ');
                        }
                        '{' | '}' => clean.push(' '),
                        c => clean.push(c),
                    }
                }
                out.push_str(&clean);
                out.push('\n');
            }
            parts.next();
        }
    }
    out
}

/// The lines added since `tag` to `paths` (`git diff -U0`).
fn added(root: &Path, tag: &str, paths: &[&str]) -> String {
    let o = Command::new("git")
        .args(["diff", "-U0", tag, "--"])
        .args(paths)
        .current_dir(root)
        .output();
    let Ok(o) = o else { return String::new() };
    String::from_utf8_lossy(&o.stdout)
        .lines()
        .filter(|l| l.starts_with('+') && !l.starts_with("+++"))
        .map(|l| &l[1..])
        .collect::<Vec<_>>()
        .join("\n")
}

/// Words aspell's `en_US` dictionary does not know.
fn aspell(words: &BTreeSet<String>) -> Result<BTreeSet<String>, String> {
    use std::io::Write as _;
    let mut child = Command::new("aspell")
        .args(["--lang=en_US", "--encoding=utf-8", "list"])
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .spawn()
        .map_err(|e| format!("aspell: {e} (install it: brew install aspell)"))?;
    if let Some(mut stdin) = child.stdin.take() {
        let text: Vec<&str> = words.iter().map(String::as_str).collect();
        stdin.write_all(text.join("\n").as_bytes()).map_err(|e| e.to_string())?;
    }
    let o = child.wait_with_output().map_err(|e| e.to_string())?;
    Ok(String::from_utf8_lossy(&o.stdout).lines().map(str::to_string).collect())
}

pub fn allowed() -> BTreeSet<String> {
    ALLOW
        .lines()
        .map(|l| l.split('#').next().unwrap_or("").trim().to_lowercase())
        .filter(|l| !l.is_empty())
        .collect()
}

/// The words added since `tag` that are not spelled right, each with the file it came from.
pub fn misspelled(root: &Path, tag: &str) -> Result<Vec<(String, String)>, String> {
    let mut docs: Vec<String> = manual_topics(root);
    docs.extend(DOCS.iter().map(|s| (*s).to_string()));
    let mut by_word: Vec<(String, String)> = Vec::new();
    let check = |text: String, from: &str, by_word: &mut Vec<(String, String)>| -> Result<(), String> {
        let ws = words(&text);
        let allow = allowed();
        for w in aspell(&ws)? {
            if !allow.contains(&w) && !by_word.iter().any(|(x, _)| *x == w) {
                by_word.push((w, from.to_string()));
            }
        }
        Ok(())
    };
    for d in &docs {
        check(prose(&added(root, tag, &[d])), d, &mut by_word)?;
    }
    let src = added(
        root,
        tag,
        &[
            "crates/ui-egui/src",
            "crates/engine/src",
            "apps/cli/src",
            "crates/mcp/src",
        ],
    );
    check(literals(&src), "the program's messages", &mut by_word)?;
    by_word.sort();
    Ok(by_word)
}

pub fn step7(root: &Path, tag: &str) -> (bool, String) {
    match misspelled(root, tag) {
        Err(e) => (false, format!("<p class=bad>{}</p>", esc(&e))),
        Ok(v) if v.is_empty() => (
            true,
            format!(
                "<p>Every word added since {} is in aspell's en_US dictionary or in <code>xtask/fixtures/spelling-allow.txt</code>.</p>",
                esc(tag)
            ),
        ),
        Ok(v) => {
            let mut h = format!(
                "<p class=bad>{} words added since {} are not in aspell's en_US dictionary: fix them, or add words of the project to <code>xtask/fixtures/spelling-allow.txt</code>.</p>",
                v.len(),
                esc(tag)
            );
            list(&mut h, &v.iter().map(|(w, f)| format!("{w} ({f})")).collect::<Vec<_>>());
            (false, h)
        }
    }
}

// ---------------------------------------------------------------- step 9

/// The inline code spans and the lines of code blocks of a Markdown document.
pub fn code(md: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut block: Option<String> = None;
    for ev in Parser::new(md) {
        match ev {
            Event::Code(c) => out.push(c.to_string()),
            Event::Start(Tag::CodeBlock(CodeBlockKind::Fenced(_) | CodeBlockKind::Indented)) => {
                block = Some(String::new())
            }
            Event::Text(t) => {
                if let Some(b) = block.as_mut() {
                    b.push_str(&t);
                }
            }
            Event::End(TagEnd::CodeBlock) => {
                if let Some(b) = block.take() {
                    out.extend(b.lines().map(str::to_string));
                }
            }
            _ => {}
        }
    }
    out
}

/// The link targets of a Markdown document.
pub fn link_targets(md: &str) -> Vec<String> {
    Parser::new(md)
        .filter_map(|ev| match ev {
            Event::Start(Tag::Link { dest_url, .. } | Tag::Image { dest_url, .. }) => Some(dest_url.to_string()),
            _ => None,
        })
        .collect()
}

/// GitHub's anchor for a heading.
pub fn slug(heading: &str) -> String {
    heading
        .trim()
        .to_lowercase()
        .chars()
        .filter_map(|c| {
            if c.is_alphanumeric() || c == '-' || c == '_' {
                Some(c)
            } else if c == ' ' {
                Some('-')
            } else {
                None
            }
        })
        .collect()
}

fn anchors(md: &str) -> BTreeSet<String> {
    let mut set = BTreeSet::new();
    let mut heading: Option<String> = None;
    for ev in Parser::new(md) {
        match ev {
            Event::Start(Tag::Heading { .. }) => heading = Some(String::new()),
            Event::Text(t) | Event::Code(t) => {
                if let Some(h) = heading.as_mut() {
                    h.push_str(&t);
                }
            }
            Event::End(TagEnd::Heading(_)) => {
                if let Some(h) = heading.take() {
                    set.insert(slug(&h));
                }
            }
            _ => {}
        }
    }
    set
}

/// Relative links of `rel` that lead nowhere.
pub fn broken_links(root: &Path, rel: &str) -> Vec<String> {
    let md = read(root, rel);
    let base = root.join(rel);
    let dir = base.parent().unwrap_or(root);
    let mut bad = Vec::new();
    for l in link_targets(&md) {
        if l.contains("://") || l.starts_with("mailto:") {
            continue;
        }
        let (file, anchor) = l.split_once('#').map_or((l.as_str(), None), |(f, a)| (f, Some(a)));
        let target = if file.is_empty() { base.clone() } else { dir.join(file) };
        if !target.exists() {
            bad.push(format!("{rel}: link {l:?}: no such file"));
            continue;
        }
        if let Some(a) = anchor {
            if target.extension().is_some_and(|x| x == "md") {
                let text = std::fs::read_to_string(&target).unwrap_or_default();
                if !anchors(&text).contains(a) {
                    bad.push(format!("{rel}: link {l:?}: no heading with that anchor"));
                }
            }
        }
    }
    bad
}

/// Command ids named in the documents (code spans of the form `family.name` whose family is a
/// command family), and whether each exists.
pub fn named_commands(texts: &[(String, String)], ids: &BTreeSet<&str>) -> Vec<String> {
    let families: BTreeSet<&str> = ids.iter().filter_map(|i| i.split('.').next()).collect();
    let mut bad = Vec::new();
    for (rel, md) in texts {
        for c in code(md) {
            for tok in c.split(|ch: char| !(ch.is_ascii_alphanumeric() || ch == '_' || ch == '.')) {
                let Some((fam, rest)) = tok.split_once('.') else {
                    continue;
                };
                let file = [
                    "fig", "gz", "pdf", "eps", "svg", "png", "md", "json", "tex", "toml", "txt",
                ]
                .contains(&rest);
                if !families.contains(fam) || rest.is_empty() || rest.contains('.') || file {
                    continue;
                }
                if !rest.chars().all(|ch| ch.is_ascii_lowercase() || ch == '_') {
                    continue;
                }
                if !ids.contains(tok) {
                    let m = format!("{rel}: names the command {tok}, which does not exist");
                    if !bad.contains(&m) {
                        bad.push(m);
                    }
                }
            }
        }
    }
    bad
}

/// Commands that are neither in the manual (id or menu label) nor in [`BY_MODE`], and lines of
/// [`BY_MODE`] that name no command or no topic.
pub fn undocumented_commands(root: &Path, manual: &str) -> Vec<String> {
    let manual = manual.to_lowercase();
    let norm = |l: &str| l.trim_end_matches('…').trim_end_matches("...").trim().to_lowercase();
    let listed = by_mode();
    let mut bad: Vec<String> = rustfig_engine::cmd::all()
        .iter()
        .filter(|c| !manual.contains(c.id) && (c.label.is_empty() || !manual.contains(&norm(c.label))))
        .filter(|c| !listed.iter().any(|(id, _)| *id == c.id))
        .map(|c| {
            format!(
                "command {} ({}) is not in the manual (or in xtask/fixtures/doc-commands.txt)",
                c.id, c.label
            )
        })
        .collect();
    for (id, topics) in listed {
        if !rustfig_engine::cmd::all().iter().any(|c| c.id == id) {
            bad.push(format!("doc-commands.txt: no command {id}"));
        }
        for t in topics.split(',') {
            if !root.join("docs/manual").join(t.trim()).is_file() {
                bad.push(format!("doc-commands.txt: {id}: no topic {t}"));
            }
        }
    }
    bad
}

/// A document's command lines that an example check runs: (document, line).
pub fn command_lines(texts: &[(String, String)]) -> Vec<(String, String)> {
    let mut v = Vec::new();
    for (rel, md) in texts {
        for c in code(md) {
            let line = c.split(" #").next().unwrap_or("").trim().to_string();
            let starts = ["rustfig-cli ", "rustfig fig2dev ", "fig2dev "];
            if !starts.iter().any(|s| line.starts_with(s)) {
                continue;
            }
            // Placeholders and syntax summaries are no examples.
            if line.contains('[') || line.contains("...") || line.contains('…') || line.contains('|') {
                continue;
            }
            if line
                .split_whitespace()
                .any(|w| w.chars().all(|ch| ch.is_ascii_uppercase()) && w.len() > 1)
            {
                continue;
            }
            let n = line.split_whitespace().count();
            if n <= 2 || (n == 3 && line.starts_with("rustfig fig2dev")) {
                continue; // a name, not an example
            }
            let w: Vec<&str> = line.split_whitespace().collect();
            let needs_args = |sub: &str| ["convert", "info", "thumbnail", "bench", "fig2dev", "mcp"].contains(&sub);
            if (w.len() <= 2 && w.get(1).is_some_and(|s| needs_args(s))) || (w.len() == 2 && w[0] == "rustfig") {
                continue; // a name, not an example
            }
            if !v.iter().any(|(_, l)| *l == line) {
                v.push((rel.clone(), line));
            }
        }
    }
    v
}

/// Runs one command line with the release build in `dir`; an error message if it fails.
pub fn run_line(r_bin: &Path, line: &str, dir: &Path) -> Option<String> {
    let mut words: Vec<String> = line
        .split_whitespace()
        .map(|w| w.trim_matches('\'').to_string())
        .collect();
    match words.first().map(String::as_str) {
        Some("rustfig-cli") => {
            words.remove(0);
        }
        Some("rustfig") => {
            words.remove(0);
        }
        Some("fig2dev") => {
            words[0] = "fig2dev".into();
        }
        _ => return Some("not a command line".into()),
    }
    // A server waits for its input: these are checked by step 8.
    if words.first().is_some_and(|w| w == "mcp") {
        return None;
    }
    let o = Command::new(r_bin)
        .args(&words)
        .current_dir(dir)
        .env("FIG2DEV_BUILTIN_FONTS", "1")
        .stdin(std::process::Stdio::null())
        .output();
    match o {
        Err(e) => Some(e.to_string()),
        Ok(o) if o.status.success() => None,
        Ok(o) => Some(format!(
            "exit {}: {}",
            o.status.code().unwrap_or(-1),
            String::from_utf8_lossy(&o.stderr).lines().next().unwrap_or("")
        )),
    }
}

/// The JSON messages of the documents (a control-channel line or an MCP call) and the engine
/// command each runs: (document, command, params).
pub fn json_examples(texts: &[(String, String)]) -> Vec<(String, String, serde_json::Value)> {
    let mut v = Vec::new();
    for (rel, md) in texts {
        for c in code(md) {
            let Ok(j) = serde_json::from_str::<serde_json::Value>(c.trim()) else {
                continue;
            };
            let p = j.get("params").unwrap_or(&j);
            let args = p.get("arguments").unwrap_or(p);
            let Some(cmd) = args.get("command").and_then(|c| c.as_str()) else {
                continue;
            };
            let params = args.get("params").cloned().unwrap_or(serde_json::json!({}));
            v.push((rel.clone(), cmd.to_string(), params));
        }
    }
    v
}

fn setup_examples(root: &Path, dir: &Path) -> Result<(), String> {
    let _ = std::fs::remove_dir_all(dir);
    std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let fig = std::fs::read(root.join(super::reads::FIXTURE)).map_err(|e| e.to_string())?;
    for f in EXAMPLE_FILES {
        std::fs::write(dir.join(f), &fig).map_err(|e| e.to_string())?;
    }
    Ok(())
}

pub fn step9(root: &Path, out: &Path, r_bin: &Path) -> Result<(bool, String), String> {
    let topics = manual_topics(root);
    let mut texts: Vec<(String, String)> = topics.iter().map(|t| (t.clone(), read(root, t))).collect();
    texts.extend(DOCS.iter().map(|d| ((*d).to_string(), read(root, d))));
    let mut bad: Vec<String> = Vec::new();

    for (rel, _) in &texts {
        bad.extend(broken_links(root, rel));
    }
    let index = read(root, "docs/manual/index.md");
    let linked: BTreeSet<String> = link_targets(&index)
        .into_iter()
        .map(|l| l.split('#').next().unwrap_or("").to_string())
        .collect();
    for t in &topics {
        let name = t.trim_start_matches("docs/manual/");
        if name != "index.md" && !linked.contains(name) {
            bad.push(format!("the manual's index does not list {name}"));
        }
    }
    let ids: BTreeSet<&str> = rustfig_engine::cmd::all().iter().map(|c| c.id).collect();
    bad.extend(named_commands(&texts, &ids));
    let manual: String = texts
        .iter()
        .filter(|(r, _)| r.starts_with("docs/manual/"))
        .map(|(_, t)| t.as_str())
        .collect::<Vec<_>>()
        .join("\n");
    bad.extend(undocumented_commands(root, &manual));
    for tool in [
        "rustfig_execute",
        "rustfig_render",
        "rustfig_commands",
        "rustfig_document",
    ] {
        if !read(root, "docs/mcp.md").contains(tool) {
            bad.push(format!("docs/mcp.md does not name the MCP tool {tool}"));
        }
        if !manual.contains(tool) {
            bad.push(format!("the manual does not name the MCP tool {tool}"));
        }
    }

    let dir = out.join("doc-examples");
    setup_examples(root, &dir)?;
    let lines = command_lines(&texts);
    let mut ran = 0;
    for (rel, line) in &lines {
        ran += 1;
        if let Some(e) = run_line(r_bin, line, &dir) {
            bad.push(format!("{rel}: `{line}` fails: {e}"));
        }
    }
    let json = json_examples(&texts);
    let ui = ui_commands(root);
    for (rel, cmd, params) in &json {
        if ui.contains(cmd) {
            continue; // the UI's own command: it exists, the UI tests run it
        }
        let mut e = rustfig_engine::Engine::new();
        let _ = e.execute(
            "shape.rectangle",
            &serde_json::json!({"x": 0, "y": 0, "w": 1200, "h": 900}),
        );
        if !ids.contains(cmd.as_str()) {
            bad.push(format!("{rel}: a JSON example runs {cmd}, which does not exist"));
        } else if let Err(err) = e.execute(cmd, params) {
            bad.push(format!("{rel}: the JSON example {cmd} {params} fails: {err}"));
        }
    }

    let mut h = format!(
        "<p>{} documents; {} command lines run with the release build, {} JSON examples run; {} commands, {} of them documented with the mode or panel that runs them (<code>xtask/fixtures/doc-commands.txt</code>).</p>",
        texts.len(),
        ran,
        json.len(),
        ids.len(),
        by_mode().len()
    );
    let ok = bad.is_empty();
    if ok {
        h.push_str("<p>Links, index, command names, MCP tools and examples: all fine.</p>");
    } else {
        list(&mut h, &bad);
    }
    Ok((ok, h))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn root() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("..")
    }

    #[test]
    fn words_skip_code_capitals_and_contractions() {
        let w = words(&prose(
            "The `xlabel` key doesn’t colour **gray** lines of NumPy, x2 and the\n```\nfoo bar\n```\n",
        ));
        assert!(
            w.contains("colour") && w.contains("gray") && w.contains("doesn't"),
            "{w:?}"
        );
        assert!(!w.contains("xlabel") && !w.contains("numpy") && !w.contains("foo"));
    }

    #[test]
    fn literals_take_messages() {
        let l = literals(
            "    let m = format!(\"cannot read {}: no colour\\necho\", p); // a comment\n    // \"not this one\"\n",
        );
        assert!(
            l.contains("colour") && !l.contains("not this one") && !l.contains("necho"),
            "{l}"
        );
    }

    #[test]
    fn slugs_as_github() {
        assert_eq!(slug("From source (Cargo)"), "from-source-cargo");
        assert_eq!(slug("What’s new"), "whats-new");
    }

    #[test]
    fn examples_are_found() {
        let md = "Run `rustfig-cli convert in.fig out.pdf` or `rustfig-cli convert IN OUT`.\n```sh\nfig2dev -L svg drawing.fig drawing.svg   # SVG\n```\nSend `{\"id\":1,\"method\":\"engine.execute\",\"params\":{\"command\":\"view.zoom_in\"}}`.\n";
        let t = vec![("x.md".to_string(), md.to_string())];
        let l = command_lines(&t);
        assert_eq!(l.len(), 2, "{l:?}");
        assert_eq!(l[1].1, "fig2dev -L svg drawing.fig drawing.svg");
        let j = json_examples(&t);
        assert_eq!(j[0].1, "view.zoom_in");
    }

    #[test]
    fn the_allow_list_is_sorted_and_lowercase() {
        let lines: Vec<&str> = ALLOW
            .lines()
            .filter(|l| !l.trim().is_empty() && !l.starts_with('#'))
            .collect();
        let mut sorted = lines.clone();
        sorted.sort_unstable();
        sorted.dedup();
        assert_eq!(
            lines, sorted,
            "spelling-allow.txt: keep it sorted, one word a line, no repeats"
        );
        assert!(lines.iter().all(|l| l.chars().all(|c| c.is_ascii_lowercase())));
    }

    #[test]
    fn the_command_list_is_sorted() {
        let ids: Vec<&str> = by_mode().iter().map(|(id, _)| *id).collect();
        let mut sorted = ids.clone();
        sorted.sort_unstable();
        sorted.dedup();
        assert_eq!(ids, sorted, "doc-commands.txt: keep it sorted, no repeats");
        let bad: Vec<String> = undocumented_commands(&root(), "")
            .into_iter()
            .filter(|b| b.starts_with("doc-commands.txt"))
            .collect();
        assert!(bad.is_empty(), "{bad:?}");
    }
}
