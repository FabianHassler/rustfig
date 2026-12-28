//! `cargo xtask release-check [--steps 1,13]` (plan P10): the checks run before every tag, one
//! section per step in `target/release-check/index.html`. A step not written yet is listed as such
//! and fails the check, so a release cannot pass by leaving steps out.
//!
//! Every step is written: step 1 (`cargo xtask ci` with `RUSTFIG_REQUIRE_WASM=1`), steps 2, 3
//! and 4 (no regression against the previous tag: corpus sample, the export crates' own tests,
//! perf and bench; `release_regress.rs`), step 5 (the release app over the control channel,
//! `release_app.rs`), steps 6, 7 and 9 (help and manual size, spelling, documentation: R4, in
//! `release_docs.rs`; the previous tag is the argument, else the newest tag), step 8 (MCP,
//! `release_mcp.rs`), step 10 (the site and the web app in headless Chrome, `release_site.rs`),
//! step 11 (xfig reads what RustFig writes, R3, in `release_reads.rs`) and step 13 (the canvas
//! against the previous tag's on the corpus, V11, in `release_canvas.rs`).
//! Step 12 is retired: it compared the Rust fig2dev command line with C fig2dev 3.2.9a, and
//! RustFig 1.0 retired that command line (the 0.9 branch keeps the comparison).

use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::process::Command;

#[path = "release_app.rs"]
mod app;
#[path = "release_canvas.rs"]
mod canvas;
#[path = "release_docs.rs"]
mod docs;
#[path = "release_mcp.rs"]
mod mcp;
#[path = "release_reads.rs"]
mod reads;
#[path = "release_regress.rs"]
mod regress;
#[path = "release_site.rs"]
mod site;
#[path = "release_xfig.rs"]
mod xfig;

/// The steps of P10, by number; `None`: not written yet.
const STEPS: &[(u32, &str)] = &[
    (1, "cargo xtask ci with RUSTFIG_REQUIRE_WASM=1"),
    (2, "corpus sample (PDF, PNG) against the previous tag"),
    (3, "the export crates' own tests"),
    (4, "perf budgets and bench against the previous tag"),
    (5, "release build driven over the control channel"),
    (6, "help tests and manual size"),
    (7, "spelling of new words"),
    (8, "MCP"),
    (9, "documentation"),
    (10, "website"),
    (11, "xfig reads RustFig's files"),
    (
        12,
        "retired in 1.0 (fig2dev's command line and the C comparison; the 0.9 line keeps it)",
    ),
    (
        13,
        "the canvas draws the corpus as the previous tag did, changes explained",
    ),
];

struct Section {
    step: u32,
    title: &'static str,
    passed: bool,
    html: String,
}

pub fn run(root: &Path, cargo: Command) -> Result<(), String> {
    let steps = selected_steps()?;
    let out = root.join("target/release-check");
    std::fs::create_dir_all(&out).map_err(|e| format!("{}: {e}", out.display()))?;
    let mut sections = Vec::new();
    for &(n, title) in STEPS {
        if !steps.contains(&n) {
            continue;
        }
        println!("release-check: step {n}: {title}");
        let (passed, html) = match n {
            1 => step_ci(root),
            2 => {
                let tag = docs::previous_tag(root)?;
                let prev = regress::previous_build(root, &tag, cargo_like(&cargo))?;
                regress::step2(root, &out, &prev, &rustfig_cli(root, cargo_like(&cargo))?, &tag)?
            }
            3 => regress::step3(root, cargo_like(&cargo)),
            4 => {
                let tag = docs::previous_tag(root)?;
                let prev = regress::previous_build(root, &tag, cargo_like(&cargo))?;
                regress::step4(root, &prev, &rustfig_cli(root, cargo_like(&cargo))?, &tag)
            }
            5 => app::step(root, &out, &rustfig_app(root, cargo_like(&cargo))?)?,
            6 => docs::step6(root, cargo_like(&cargo), cargo_like(&cargo), &docs::previous_tag(root)?),
            7 => docs::step7(root, &docs::previous_tag(root)?),
            8 => {
                let tag = docs::previous_tag(root)?;
                let prev = regress::previous_build(root, &tag, cargo_like(&cargo))?;
                mcp::step(root, &out, &rustfig_cli(root, cargo_like(&cargo))?, &prev, &tag)?
            }
            9 => docs::step9(root, &out, &rustfig_cli(root, cargo_like(&cargo))?)?,
            10 => site::step(root, &out, || cargo_like(&cargo))?,
            11 => reads::step(root, &out, &rustfig_cli(root, cargo_like(&cargo))?)?,
            12 => (
                true,
                "<p>Retired in RustFig 1.0 with fig2dev's command line; the 0.9 branch keeps the comparison with C fig2dev.</p>".to_string(),
            ),
            13 => {
                let tag = docs::previous_tag(root)?;
                let prev = regress::previous_canvas(root, &tag, cargo_like(&cargo))?;
                canvas::step(root, &out, &prev, &tag, cargo_like(&cargo))?
            }
            _ => (false, "<p>Not written yet (plan P10).</p>".to_string()),
        };
        println!("release-check: step {n}: {}", if passed { "passed" } else { "FAILED" });
        sections.push(Section {
            step: n,
            title,
            passed,
            html,
        });
    }
    let index = out.join("index.html");
    std::fs::write(&index, report(&sections)).map_err(|e| format!("{}: {e}", index.display()))?;
    println!("release-check: report in {}", index.display());
    let failed: Vec<String> = sections
        .iter()
        .filter(|s| !s.passed)
        .map(|s| s.step.to_string())
        .collect();
    if failed.is_empty() {
        Ok(())
    } else {
        Err(format!("release-check: failed steps {}", failed.join(", ")))
    }
}

/// `--steps 1,12` (default: all).
fn selected_steps() -> Result<Vec<u32>, String> {
    let args: Vec<String> = std::env::args().skip(2).collect();
    let Some(i) = args.iter().position(|a| a == "--steps") else {
        return Ok(STEPS.iter().map(|s| s.0).collect());
    };
    let list = args.get(i + 1).ok_or("--steps needs a list such as 1,12")?;
    list.split(',')
        .map(|s| {
            s.trim()
                .parse::<u32>()
                .ok()
                .filter(|n| STEPS.iter().any(|s| s.0 == *n))
                .ok_or_else(|| format!("--steps: no step {s:?}"))
        })
        .collect()
}

/// A fresh `cargo` command with the same program and environment as `cargo`.
fn cargo_like(cargo: &Command) -> Command {
    let mut c = Command::new(cargo.get_program());
    for (k, v) in cargo.get_envs() {
        match v {
            Some(v) => c.env(k, v),
            None => c.env_remove(k),
        };
    }
    c
}

fn step_ci(root: &Path) -> (bool, String) {
    let exe = std::env::current_exe().unwrap_or_else(|_| PathBuf::from("cargo"));
    let status = Command::new(exe)
        .arg("ci")
        .env("RUSTFIG_REQUIRE_WASM", "1")
        .current_dir(root)
        .status();
    match status {
        Ok(s) if s.success() => (true, "<p>All gates passed.</p>".into()),
        Ok(s) => (false, format!("<p>cargo xtask ci failed ({s}).</p>")),
        Err(e) => (
            false,
            format!("<p>cargo xtask ci did not start: {}</p>", esc(&e.to_string())),
        ),
    }
}

/// Every `.fig` below `dir`, repo-relative, in file-name order. A folder that cannot be read
/// is an error: missing figures would shrink the check without a word.
fn figures_in(root: &Path, dir: &Path, out: &mut Vec<String>) -> Result<(), String> {
    let entries = std::fs::read_dir(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let mut entries: Vec<PathBuf> = entries
        .map(|e| e.map(|e| e.path()))
        .collect::<Result<_, _>>()
        .map_err(|e| format!("{}: {e}", dir.display()))?;
    entries.sort();
    for p in entries {
        if p.is_dir() {
            figures_in(root, &p, out)?;
        } else if p.extension().is_some_and(|e| e == "fig")
            && !p
                .file_name()
                .is_some_and(|n| n.to_string_lossy().starts_with(".release-check"))
        {
            if let Ok(rel) = p.strip_prefix(root) {
                out.push(rel.to_string_lossy().into_owned());
            }
        }
    }
    Ok(())
}

/// FNV-1a, for cache keys that stay the same from run to run.
fn fnv(mut h: u64, bytes: &[u8]) -> u64 {
    for &b in bytes {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    h
}

const FNV: u64 = 0xcbf2_9ce4_8422_2325;

fn rustfig_cli(root: &Path, mut cargo: Command) -> Result<PathBuf, String> {
    println!("release-check: building rustfig-cli (release)");
    let s = cargo
        .args(["build", "--release", "-p", "rustfig-cli"])
        .current_dir(root)
        .status()
        .map_err(|e| e.to_string())?;
    if !s.success() {
        return Err("cargo build --release -p rustfig-cli failed".into());
    }
    let target = std::env::var_os("CARGO_TARGET_DIR").map_or_else(|| root.join("target"), PathBuf::from);
    Ok(target.join("release/rustfig-cli"))
}

/// The release build of the app (`target/release/rustfig`).
fn rustfig_app(root: &Path, mut cargo: Command) -> Result<PathBuf, String> {
    println!("release-check: building rustfig (release)");
    let s = cargo
        .args(["build", "--release", "-p", "rustfig"])
        .current_dir(root)
        .status()
        .map_err(|e| e.to_string())?;
    if !s.success() {
        return Err("cargo build --release -p rustfig failed".into());
    }
    let target = std::env::var_os("CARGO_TARGET_DIR").map_or_else(|| root.join("target"), PathBuf::from);
    Ok(target.join(if cfg!(windows) {
        "release/rustfig.exe"
    } else {
        "release/rustfig"
    }))
}

fn esc(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

fn report(sections: &[Section]) -> String {
    let mut h = String::from(
        "<!doctype html><meta charset=utf-8><title>Release check</title><style>\
         body{font:14px system-ui;margin:16px;max-width:1200px}table{border-collapse:collapse}\
         td,th{border:1px solid #ccc;padding:2px 6px;text-align:left;vertical-align:top}\
         code{font-size:12px;word-break:break-all}.bad{color:#b00;font-weight:bold}.ok{color:#070}</style>\
         <h1>Release check</h1><ul>",
    );
    for s in sections {
        let _ = write!(
            h,
            "<li><a href=#s{}>Step {}: {}</a> <span class={}>{}</span></li>",
            s.step,
            s.step,
            esc(s.title),
            if s.passed { "ok" } else { "bad" },
            if s.passed { "passed" } else { "failed" }
        );
    }
    h.push_str("</ul>");
    for s in sections {
        let _ = write!(h, "<h2 id=s{}>Step {}: {}</h2>{}", s.step, s.step, esc(s.title), s.html);
    }
    h.push_str(
        "<h2>Checks by hand</h2><ul><li>Windows: install and print hand-off</li>\
         <li>Linux: Wayland and HiDPI</li><li>The web demo in browsers other than the headless one</li></ul>",
    );
    h
}
