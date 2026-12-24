//! `cargo xtask release-check [--steps 1,12]` (plan P10): the checks run before every tag, one
//! section per step in `target/release-check/index.html`. A step not written yet is listed as such
//! and fails the check, so a release cannot pass by leaving steps out.
//!
//! Every step is written: step 1 (`cargo xtask ci` with `RUSTFIG_REQUIRE_WASM=1`), steps 2, 3
//! and 4 (no regression against the previous tag: corpus sample, fig2dev's suite and byte counts,
//! perf and bench; `release_regress.rs`), step 5 (the release app over the control channel,
//! `release_app.rs`), steps 6, 7 and 9 (help and manual size, spelling, documentation: R4, in
//! `release_docs.rs`; the previous tag is the argument, else the newest tag), step 8 (MCP,
//! `release_mcp.rs`), step 10 (the site and the web app in headless Chrome, `release_site.rs`),
//! step 11 (xfig reads what RustFig writes, R3, in `release_reads.rs`), step 12 (the Rust
//! fig2dev against C fig2dev 3.2.9a) and step 13 (RustFig's canvas against xfig's, R1, in
//! `release_xfig.rs`; its cutoff and accept list still to be set). Step 12 runs both programs on the corpus sample
//! (`plan/corpus-sample.txt`) and fig2dev's own test figures for every language both write byte
//! for byte (not PDF and the bitmaps, which C makes through ghostscript, nor PostScript, which
//! the port writes from its scene: C-bug list entries 69 and 70),
//! and compares the outputs with timestamps, creator lines and the output folder masked. A
//! difference passes only when the local list `c-bugs-diffs.txt` in the fig2dev clone (next to
//! `c-bugs.md`, P12) names it: lines `LANG FIGURE #N [#M…] [order-only] note`, where LANG and
//! FIGURE may be `*` and FIGURE may end in `*` (a prefix). Entries that match nothing are reported
//! as stale. An entry for a whole language or a figure prefix must be backed by rules or
//! `order-only`, so that it accepts a difference only when it disappears once the known effect is
//! neutralized: lines `rule LANG #N KIND args` (applied to both outputs after masking, for the
//! entries of that language that name #N) rewrite or compare as follows.
//! - `drop PREFIX`: lines starting with PREFIX are removed; the sets of distinct removed lines
//!   must be equal on both sides (state lines whose count depends on the order of objects).
//! - `blocks CHARS [AFTER…]`: line breaks are ignored and every char of CHARS ends a block, as
//!   does each AFTER string (kept in its block); empty blocks are dropped (a different way of
//!   cutting one text into lines).
//! - `ids DEF REFERENCE`: blocks (after `blocks`) of the form DEF, a number and a description
//!   define that number; blocks starting with REFERENCE and a number refer to it. Compared are
//!   the references with the description in place of the number, and the set of descriptions
//!   (the same thing defined under other numbers or twice).
//! - `ltrim PREFIX AFTER`: in lines starting with PREFIX, the blanks right after the first AFTER
//!   are removed.
//! - `near K START END`: every run of lines from one containing START to the next ending with END
//!   must be there on both sides, as many, with every number (decimals too) within K of its
//!   counterpart.
//!
//! - `subst FROM => TO`: C's literal text FROM is read as TO (C's output only).
//! - `tokens T…`: the number right after each token starting with T is masked on both sides.
//! - `mask TEXT`: lines containing TEXT compare by TEXT only.
//! - `ignore PREFIX`: lines starting with PREFIX (after their blanks; `^PREFIX`: at column 0) are
//!   left out on both sides.
//! - `strip WORD`: the blank-separated WORD (and a number right after it, its value) is taken out
//!   of every line on both sides, and blanks are collapsed.
//!
//! `when=KIND,…` after the numbers limits an entry to figures with such objects (`arcbox`,
//! `turned-ellipse`, `pattern`, …; see `WHEN_KINDS`): an effect bound to an object kind is then
//! accepted only where that kind is. `opts=-X` limits an entry to option-matrix runs whose first
//! option is `-X` (a C bug that only that option shows).
//!
//! `order-only` accepts outputs that have the same lines in another order (the order of equal
//! depths, entry 63; for figures too large to renumber their depths) after the rules.
//!
//! The error behavior (`release_errors.rs`) is compared as well: exit codes, messages and outputs for a
//! missing file, bad options and figures, a missing picture, stdin and stdout.
//!
//! Environment: `FIG2DEV_C` (default the Homebrew C fig2dev 3.2.9a), `FIG2DEV_DIR` (default
//! `../fig2dev`), `RELEASE_CHECK_FILTER=substring` limits step 12 to figures whose path has it,
//! `RELEASE_CHECK_LANGS=mp,tk` to these languages.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};

#[path = "release_app.rs"]
mod app;
#[path = "release_docs.rs"]
mod docs;
#[path = "release_drawn.rs"]
mod drawn;
#[path = "release_errors.rs"]
mod errors;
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
    (2, "corpus sample (EPS, PDF, PNG) against the previous tag"),
    (3, "fig2dev's own suite and byte-identical counts"),
    (4, "perf budgets and bench against the previous tag"),
    (5, "release build driven over the control channel"),
    (6, "help tests and manual size"),
    (7, "spelling of new words"),
    (8, "MCP"),
    (9, "documentation"),
    (10, "website"),
    (11, "xfig reads RustFig's files"),
    (12, "Rust fig2dev = C fig2dev, differences in the C-bug list"),
    (13, "RustFig shows what xfig shows, differences explained"),
];

const C_FIG2DEV: &str = "/opt/homebrew/Cellar/fig2dev/3.2.9a/bin/fig2dev";

/// Languages both programs write and that are compared byte for byte. Not compared: C's PDF and
/// bitmaps come from ghostscript, RustFig writes PDF itself and rasterizes with tiny-skia (entry
/// 69); PostScript (ps, eps, pstex) is written by the scene writer, the same drawing in other
/// PostScript code (entry 70). Step 2 compares those by rendering.
const LANGUAGES: &[(&str, &str)] = &[
    ("box", "box"),
    ("cgm", "cgm"),
    ("dxf", "dxf"),
    ("eepic", "eepic"),
    ("eepicemu", "eepicemu"),
    ("emf", "emf"),
    ("epic", "epic"),
    ("gbx", "gbx"),
    ("ge", "ge"),
    ("ibmgl", "hpl"),
    ("latex", "latex"),
    ("map", "map"),
    ("mf", "mf"),
    ("mp", "mp"),
    ("pic", "pic"),
    ("pict2e", "pict2e"),
    ("pictex", "pictex"),
    ("pstex_t", "pstex_t"),
    ("pdftex_t", "pdftex_t"),
    ("pstricks", "pstricks"),
    ("ptk", "ptk"),
    ("shape", "shape"),
    // sld is not byte for byte: C draws through ghostscript. It is compared drawn (R2b); the
    // encoder alone is byte-identical to netpbm's ppmtoacad on the same pixels.
    ("svg", "svg"),
    ("textyl", "textyl"),
    ("tikz", "tikz"),
    ("tk", "tk"),
    ("tpic", "tpic"),
];

/// How far (pixels) two drawn images may be apart and still be aligned.
const ALIGN: u32 = 4;

/// Most differences of the drawn languages whose images are written.
const MAX_SHOTS: usize = 300;

/// Longest a single conversion may take.
const TIMEOUT: Duration = Duration::from_secs(60);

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
            3 => {
                let tag = docs::previous_tag(root)?;
                let prev = regress::previous_build(root, &tag, cargo_like(&cargo))?;
                let cur = rustfig_cli(root, cargo_like(&cargo))?;
                regress::step3(root, &out, cargo_like(&cargo), &prev, &cur, &tag)?
            }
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
            12 => step_fig2dev(root, &out, cargo_like(&cargo))?,
            13 => xfig::step(root, &out, cargo_like(&cargo))?,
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

// ---- step 12 ----

/// One accepted difference from `c-bugs-diffs.txt`.
struct Accept {
    lang: String,
    figure: String,
    bugs: String,
    /// The C-bug numbers (`#N`) of the entry.
    nums: Vec<String>,
    order_only: bool,
    /// `when=KIND,…`: the entry holds only for figures with such objects ([`fig_has`]).
    when: Vec<String>,
    /// `opts=-X`: the entry holds only for option-matrix runs whose first option is `-X`.
    opts: Option<String>,
    /// The rules of this entry's numbers (all languages; the compared one is chosen on use).
    rules: Vec<Rule>,
    line: usize,
    used: AtomicUsize,
}

/// The object kinds `when=` takes, and whether a Fig object line is one.
const WHEN_KINDS: &[&str] = &[
    "arcbox",
    "box",
    "polygon",
    "polyline",
    "picture",
    "ellipse",
    "turned-ellipse",
    "arc",
    "spline",
    "text",
    "compound",
    "pattern",
    "tint",
    "leading-blank",
    "turned-text",
    "undefined-color",
    "renumbered-color",
    "hollow-fork",
    "latin1-text",
    "arrow",
    "tcl-text",
    "quote-text",
    "thickness-0",
];

/// The string of a text line (object 4): what follows the 13th field and one blank, without the
/// closing `\001`.
fn text_string(line: &str) -> Option<&str> {
    if !line.starts_with('4') {
        return None;
    }
    let mut rest = line;
    for _ in 0..13 {
        rest = rest.trim_start();
        rest = rest.find(' ').map_or("", |i| &rest[i..]);
    }
    let t = rest.strip_prefix(' ')?;
    Some(t.strip_suffix("\\001").unwrap_or(t))
}

fn is_kind(kind: &str, line: &str) -> bool {
    let f: Vec<&str> = line.split_whitespace().collect();
    let (o, sub) = (f.first().copied(), f.get(1).copied());
    match kind {
        "arcbox" => o == Some("2") && sub == Some("4"),
        "box" => o == Some("2") && sub == Some("2"),
        "polygon" => o == Some("2") && sub == Some("3"),
        "polyline" => o == Some("2") && sub == Some("1"),
        "picture" => o == Some("2") && sub == Some("5"),
        "ellipse" => o == Some("1"),
        // An ellipse (not a circle) at an angle other than a multiple of a half turn.
        "turned-ellipse" => {
            let num = |i: usize| f.get(i).and_then(|v| v.parse::<f64>().ok());
            o == Some("1")
                && num(14) != num(15)
                && num(11).is_some_and(|a| (a / std::f64::consts::PI - (a / std::f64::consts::PI).round()).abs() > 1e-3)
        }
        "arc" => o == Some("5"),
        "spline" => o == Some("3"),
        "text" => o == Some("4"),
        "compound" => o == Some("6"),
        // An arrow line of a hollow wye, bar or two-prong fork (types 13 and 14, style 0; entry 73).
        "hollow-fork" => {
            line.starts_with('\t') && matches!(f.first(), Some(&"13" | &"14")) && f.get(1) == Some(&"0") && f.len() == 5
        }
        // A text with a Latin-1 character: a byte of 0x80 and up, or an octal escape \200-\377
        // (entry 74).
        "latin1-text" => {
            o == Some("4")
                && (line.bytes().any(|b| b >= 0x80)
                    || line.as_bytes().windows(4).any(|w| {
                        w[0] == b'\\' && matches!(w[1], b'2' | b'3') && w[2].is_ascii_digit() && w[3].is_ascii_digit()
                    }))
        }
        // A polyline, spline or arc with an arrowhead (its forward and backward arrow fields).
        "arrow" => {
            let flag = |i: usize| f.get(i).is_some_and(|v| *v == "1");
            match (o, sub) {
                (Some("2"), _) => flag(13) || flag(14),
                (Some("3"), _) => flag(11) || flag(12),
                (Some("5"), _) => flag(12) || flag(13),
                _ => false,
            }
        }
        // A text at an angle (field 8).
        "turned-text" => o == Some("4") && f.get(7).and_then(|v| v.parse::<f64>().ok()).is_some_and(|a| a != 0.0),
        // An area fill of 21 to 40: a tint (lighter color) or white.
        "tint" => {
            matches!(o, Some("1" | "2" | "3" | "5"))
                && f.get(8)
                    .and_then(|v| v.parse::<i32>().ok())
                    .is_some_and(|a| (21..=40).contains(&a))
        }
        // A text whose string starts with a blank (C drops leading blanks, entry 62).
        "leading-blank" => {
            o == Some("4") && {
                // The string follows the 13th field and one blank.
                let mut rest = line;
                for _ in 0..13 {
                    rest = rest.trim_start();
                    rest = rest.find(' ').map_or("", |i| &rest[i..]);
                }
                rest.strip_prefix(' ')
                    .is_some_and(|t| t.starts_with(' ') || t.starts_with('\t'))
            }
        }
        // A text with `$`, `[` or a backslash, which C leaves unescaped in Tcl and Perl strings
        // (entry 83).
        "tcl-text" => text_string(line).is_some_and(|t| t.contains(['$', '[', '\\'])),
        // A text with a double quote, which ends C's pic and MetaPost strings (entries 82, 84).
        "quote-text" => text_string(line).is_some_and(|t| t.contains('"')),
        // A line, spline, ellipse or arc of thickness 0 (field 4), which C's Tk and Perl/Tk draw
        // as a hairline (entry 101).
        "thickness-0" => matches!(o, Some("1" | "2" | "3" | "5")) && f.get(3) == Some(&"0"),
        // An area fill of 41 to 62 (field 8 of lines, splines, ellipses and arcs).
        "pattern" => {
            matches!(o, Some("1" | "2" | "3" | "5"))
                && f.get(8).and_then(|v| v.parse::<i32>().ok()).is_some_and(|a| a >= 41)
        }
        _ => false,
    }
}

/// Whether the figure at `path` has an object of one of `kinds` (a `when=` condition).
fn fig_has(path: &Path, kinds: &[String]) -> bool {
    let Ok(bytes) = std::fs::read(path) else { return false };
    let text = String::from_utf8_lossy(&bytes);
    if kinds.iter().any(|k| k == "undefined-color") && uses_undefined_color(&text) {
        return true;
    }
    if kinds.iter().any(|k| k == "renumbered-color") && has_renumbered_colors(&text) {
        return true;
    }
    text.lines().any(|l| kinds.iter().any(|k| is_kind(k, l)))
}

/// Whether the figure's user colors (`0 N #rrggbb` lines) are not numbered 32, 33, … in file
/// order: C renumbers them so on reading, and its cgm driver then looks colors up by the
/// renumbered index (entry 80).
fn has_renumbered_colors(text: &str) -> bool {
    text.lines()
        .filter_map(|l| {
            let mut f = l.split_whitespace();
            (f.next() == Some("0")).then(|| f.next()?.parse::<i32>().ok()).flatten()
        })
        .zip(32..)
        .any(|(n, want)| n != want)
}

/// Whether an object's pen or fill is a user color (32 and up) the figure does not define
/// (`0 N #rrggbb` lines).
fn uses_undefined_color(text: &str) -> bool {
    let defined: std::collections::HashSet<i32> = text
        .lines()
        .filter_map(|l| {
            let mut f = l.split_whitespace();
            (f.next() == Some("0")).then(|| f.next()?.parse().ok()).flatten()
        })
        .collect();
    text.lines().any(|l| {
        let f: Vec<&str> = l.split_whitespace().collect();
        // pen and fill: fields 4 and 5 of arcs, ellipses, lines and splines; 2 of texts
        let fields: &[usize] = match f.first().copied() {
            Some("1" | "2" | "3" | "5") => &[4, 5],
            Some("4") => &[2],
            _ => &[],
        };
        fields
            .iter()
            .filter_map(|&i| f.get(i).and_then(|v| v.parse::<i32>().ok()))
            .any(|c| c >= 32 && !defined.contains(&c))
    })
}

/// How an entry neutralizes its known effect before the outputs are compared again.
#[derive(Clone, Debug)]
enum RuleKind {
    Drop(String),
    Blocks {
        ends: String,
        after: Vec<String>,
    },
    Near {
        k: f64,
        start: String,
        end: String,
    },
    Ids {
        def: String,
        reference: String,
    },
    Ltrim {
        prefix: String,
        after: String,
    },
    /// C's text FROM read as TO (in C's output only).
    Subst {
        from: String,
        to: String,
    },
    /// The number right after each of these tokens is masked, on both sides.
    Tokens(Vec<String>),
    /// Lines containing this compare by it only.
    Mask(String),
    /// Lines starting with this are left out on both sides.
    Ignore(String),
    /// This blank-separated word is taken out of every line, on both sides.
    Strip(String),
}

#[derive(Clone, Debug)]
struct Rule {
    lang: String,
    num: String,
    kind: RuleKind,
}

/// The masked lines of C and of RustFig.
type Pairs = Vec<(Vec<String>, Vec<String>)>;

/// The numbers (runs of digits, with a sign) of a line.
fn numbers(line: &str) -> Vec<f64> {
    let mut v = Vec::new();
    let b = line.as_bytes();
    let mut i = 0;
    while i < b.len() {
        if b[i].is_ascii_digit() {
            let s = if i > 0 && b[i - 1] == b'-' { i - 1 } else { i };
            while i < b.len() && b[i].is_ascii_digit() {
                i += 1;
            }
            // A decimal fraction belongs to the number.
            if b.get(i) == Some(&b'.') && b.get(i + 1).is_some_and(u8::is_ascii_digit) {
                i += 1;
                while i < b.len() && b[i].is_ascii_digit() {
                    i += 1;
                }
            }
            v.push(line.get(s..i).and_then(|t| t.parse().ok()).unwrap_or(f64::MAX));
        } else {
            i += 1;
        }
    }
    v
}

/// The sections of `v`: each from a line containing `start` to the next line (that one too)
/// ending with `end`, in order.
fn sections(v: &[String], start: &str, end: &str) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    let mut i = 0;
    while let Some(from) = v.iter().skip(i).position(|l| l.contains(start)).map(|p| p + i) {
        let Some(to) = v.iter().skip(from).position(|l| l.ends_with(end)).map(|p| p + from) else {
            break;
        };
        out.push((from, to));
        i = to + 1;
    }
    out
}

/// `v` with the number right after each token starting with one of `tokens` replaced by `#`
/// (`c1083162624` becomes `c#` for the token `c`).
fn mask_tokens(v: &[String], tokens: &[String]) -> Vec<String> {
    v.iter()
        .map(|l| {
            l.split(' ')
                .map(|w| {
                    for t in tokens {
                        if let Some(rest) = w.strip_prefix(t.as_str()) {
                            let digits = rest.strip_prefix('-').unwrap_or(rest);
                            if !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit()) {
                                return format!("{t}#");
                            }
                        }
                    }
                    w.to_string()
                })
                .collect::<Vec<_>>()
                .join(" ")
        })
        .collect()
}

/// `a` and `b` with each `near` section replaced by one marker line, `None` when the sections
/// differ in number or length, in the text around the numbers, or in a number by more than `k`.
fn strip_near(a: &[String], b: &[String], k: f64, start: &str, end: &str) -> Option<(Vec<String>, Vec<String>)> {
    let (sa, sb) = (sections(a, start, end), sections(b, start, end));
    if sa.len() != sb.len() {
        return None;
    }
    let shape = |l: &str| {
        l.chars()
            .filter(|c| !c.is_ascii_digit() && *c != '.')
            .collect::<String>()
    };
    for (&(a0, a1), &(b0, b1)) in sa.iter().zip(&sb) {
        if a1 - a0 != b1 - b0 {
            return None;
        }
        for (x, y) in a.get(a0..=a1)?.iter().zip(b.get(b0..=b1)?) {
            let (nx, ny) = (numbers(x), numbers(y));
            if shape(x) != shape(y) || nx.len() != ny.len() || nx.iter().zip(&ny).any(|(p, q)| (p - q).abs() > k) {
                return None;
            }
        }
    }
    let cut = |v: &[String], secs: &[(usize, usize)]| -> Vec<String> {
        let mut o = Vec::new();
        let mut at = 0;
        for &(s, e) in secs {
            o.extend(v.get(at..s).unwrap_or_default().iter().cloned());
            o.push("(near section)".into());
            at = e + 1;
        }
        o.extend(v.get(at..).unwrap_or_default().iter().cloned());
        o
    };
    Some((cut(a, &sa), cut(b, &sb)))
}

/// `v` with the blanks right after the first `after` removed in the lines starting with `prefix`.
fn ltrim(v: &[String], prefix: &str, after: &str) -> Vec<String> {
    v.iter()
        .map(|l| match l.strip_prefix(prefix).and_then(|_| l.find(after)) {
            Some(i) => {
                let (head, tail) = l.split_at(i + after.len());
                format!("{head}{}", tail.trim_start_matches(' '))
            }
            None => l.clone(),
        })
        .collect()
}

/// `v` (blocks) with the numbered definitions (`def` and a number, then a description) removed
/// and every `reference` and number replaced by the description of that number; the distinct
/// descriptions are added at the end. Different numbers for the same thing then compare equal.
fn ids(v: &[String], def: &str, reference: &str) -> Vec<String> {
    let split = |l: &str, p: &str| -> Option<(String, String)> {
        let rest = l.strip_prefix(p)?;
        let n = rest.chars().take_while(char::is_ascii_digit).count();
        (n > 0).then(|| {
            (
                rest.get(..n).unwrap_or_default().to_string(),
                rest.get(n..).unwrap_or_default().to_string(),
            )
        })
    };
    let mut map = BTreeMap::new();
    for l in v {
        if let Some((n, d)) = split(l, def) {
            map.insert(n, d);
        }
    }
    let mut out = Vec::new();
    for l in v {
        if split(l, def).is_some() {
            continue;
        }
        out.push(match split(l, reference) {
            Some((n, rest)) => format!("{reference}[{}]{rest}", map.get(&n).map_or("?", String::as_str)),
            None => l.clone(),
        });
    }
    let mut descriptions: Vec<String> = map.into_values().collect();
    descriptions.sort_unstable();
    descriptions.dedup();
    out.extend(descriptions.into_iter().map(|d| format!("(defined) {d}")));
    out
}

/// `v` without the lines starting with `prefix`, and the set of those lines.
fn drop_prefix(v: &[String], prefix: &str) -> (Vec<String>, std::collections::BTreeSet<String>) {
    let (gone, kept): (Vec<&String>, Vec<&String>) = v.iter().partition(|l| l.starts_with(prefix));
    (kept.into_iter().cloned().collect(), gone.into_iter().cloned().collect())
}

/// `v` as blocks: no line breaks, every char of `ends` ends a block, and so does each string of
/// `after` (which stays in its block); no empty block.
fn blocks(v: &[String], ends: &str, after: &[String]) -> Vec<String> {
    let mut text = v.concat();
    for a in after {
        text = text.replace(a.as_str(), &format!("{a}\n"));
    }
    text.split(|c| ends.contains(c) || c == '\n')
        .filter(|b| !b.is_empty())
        .map(str::to_string)
        .collect()
}

/// Whether the outputs `a` and `b` are the same once the `rules` (of one language) are applied;
/// with `order_only`, also when they have the same lines in another order.
fn explains(rules: &[&Rule], order_only: bool, a: &[String], b: &[String]) -> bool {
    let (mut a, mut b) = (a.to_vec(), b.to_vec());
    // Rules that rewrite lines first, rules that compare (`near`, `drop`) after: an entry with
    // several numbers neutralizes all its effects before any comparison.
    let mut rules = rules.to_vec();
    rules.sort_by_key(|r| matches!(r.kind, RuleKind::Near { .. } | RuleKind::Drop(_)));
    for r in rules {
        match &r.kind {
            RuleKind::Near { k, start, end } => match strip_near(&a, &b, *k, start, end) {
                Some((x, y)) => (a, b) = (x, y),
                None => return false,
            },
            RuleKind::Drop(prefix) => {
                let ((x, sx), (y, sy)) = (drop_prefix(&a, prefix), drop_prefix(&b, prefix));
                if sx != sy {
                    return false;
                }
                (a, b) = (x, y);
            }
            RuleKind::Ltrim { prefix, after } => (a, b) = (ltrim(&a, prefix, after), ltrim(&b, prefix, after)),
            RuleKind::Ids { def, reference } => (a, b) = (ids(&a, def, reference), ids(&b, def, reference)),
            RuleKind::Blocks { ends, after } => (a, b) = (blocks(&a, ends, after), blocks(&b, ends, after)),
            RuleKind::Subst { from, to } => a = a.iter().map(|l| l.replace(from.as_str(), to)).collect(),
            RuleKind::Tokens(t) => (a, b) = (mask_tokens(&a, t), mask_tokens(&b, t)),
            RuleKind::Mask(prefix) => {
                let m = |v: &[String]| -> Vec<String> {
                    v.iter()
                        .map(|l| {
                            if l.contains(prefix.as_str()) {
                                prefix.clone()
                            } else {
                                l.clone()
                            }
                        })
                        .collect()
                };
                (a, b) = (m(&a), m(&b));
            }
            RuleKind::Ignore(prefix) => {
                // `^PREFIX`: only lines that start with it, blanks included.
                let hit = |l: &str| match prefix.strip_prefix('^') {
                    Some(p) => l.starts_with(p),
                    None => l.trim_start().starts_with(prefix.as_str()),
                };
                let keep = |v: &[String]| -> Vec<String> { v.iter().filter(|l| !hit(l)).cloned().collect() };
                (a, b) = (keep(&a), keep(&b));
            }
            RuleKind::Strip(word) => {
                let strip = |v: &[String]| -> Vec<String> {
                    v.iter()
                        .map(|l| {
                            let mut out: Vec<&str> = Vec::new();
                            let mut after = false;
                            for w in l.split_whitespace() {
                                if w == word {
                                    after = true;
                                    continue;
                                }
                                // A number right after the word is its value (`shaded 0.200`).
                                if std::mem::take(&mut after) && w.parse::<f64>().is_ok() {
                                    continue;
                                }
                                out.push(w);
                            }
                            out.join(" ")
                        })
                        .collect()
                };
                (a, b) = (strip(&a), strip(&b));
            }
        }
    }
    if a == b {
        return true;
    }
    order_only && {
        a.sort_unstable();
        b.sort_unstable();
        a == b
    }
}

impl Accept {
    /// Whether the difference (as `pairs`, the outputs as they are and with depths renumbered) is
    /// the entry's known effect. An entry without rules and `order-only` accepts any difference,
    /// and so does an entry for one figure naming a number without a rule in `lang` (that number's
    /// effect was checked by hand on the figure; otherwise a broader `when=` entry would take the
    /// figure and leave this one stale).
    fn explains(&self, lang: &str, pairs: &Pairs) -> bool {
        let rules: Vec<&Rule> = self.rules.iter().filter(|r| r.lang == lang).collect();
        if rules.is_empty() && !self.order_only {
            return true;
        }
        let one_figure = self.lang != "*" && self.figure != "*" && !self.figure.ends_with('*');
        if one_figure && self.nums.iter().any(|n| !rules.iter().any(|r| &r.num == n)) {
            return true;
        }
        pairs.iter().any(|(a, b)| explains(&rules, self.order_only, a, b))
    }

    /// Whether the entry is for `lang` and `figure` (repo-relative; `root` for `when=`) run with
    /// `opts` (the option-matrix options, blank-separated; empty for a plain run).
    fn holds(&self, root: &Path, lang: &str, figure: &str, opts: &str) -> bool {
        self.matches(lang, figure)
            && self
                .opts
                .as_ref()
                .is_none_or(|o| opts.split_whitespace().next() == Some(o.as_str()))
            && (self.when.is_empty() || fig_has(&root.join(figure), &self.when))
    }

    fn matches(&self, lang: &str, figure: &str) -> bool {
        let lang_ok = self.lang == "*" || self.lang == lang;
        let fig_ok = match self.figure.strip_suffix('*') {
            Some(prefix) => figure.starts_with(prefix),
            None => self.figure == figure,
        };
        lang_ok && fig_ok
    }
}

fn read_accepts(path: &Path) -> Result<Vec<Accept>, String> {
    let Ok(text) = std::fs::read_to_string(path) else {
        return Ok(Vec::new());
    };
    let mut v = Vec::new();
    let mut rules: Vec<Rule> = Vec::new();
    for (i, line) in text.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() || line.starts_with("//") || line.starts_with(';') {
            continue;
        }
        let at = |what: &str| format!("{}:{}: {what}", path.display(), i + 1);
        let mut parts = line.splitn(3, char::is_whitespace);
        let (Some(lang), Some(figure), Some(rest)) = (parts.next(), parts.next(), parts.next()) else {
            return Err(at("want LANG FIGURE #N note"));
        };
        if lang == "rule" {
            // rule LANG #N KIND args
            let mut p = rest.splitn(3, char::is_whitespace);
            let (Some(num), Some(kind)) = (p.next(), p.next()) else {
                return Err(at("want rule LANG #N KIND args"));
            };
            let args = p.next().unwrap_or("");
            let kind = match kind {
                "drop" if !args.is_empty() => RuleKind::Drop(args.to_string()),
                "blocks" if !args.is_empty() => {
                    let mut q = args.split_whitespace().map(str::to_string);
                    RuleKind::Blocks {
                        ends: q.next().unwrap_or_default(),
                        after: q.collect(),
                    }
                }
                "ids" => {
                    let mut q = args.split_whitespace();
                    let (Some(def), Some(reference)) = (q.next(), q.next()) else {
                        return Err(at("want ids DEF REFERENCE"));
                    };
                    RuleKind::Ids {
                        def: def.into(),
                        reference: reference.into(),
                    }
                }
                "subst" => {
                    let Some((from, to)) = args.split_once(" => ") else {
                        return Err(at("want subst FROM => TO"));
                    };
                    RuleKind::Subst {
                        from: from.into(),
                        to: to.into(),
                    }
                }
                "tokens" if !args.is_empty() => RuleKind::Tokens(args.split_whitespace().map(str::to_string).collect()),
                "mask" if !args.is_empty() => RuleKind::Mask(args.to_string()),
                "ignore" if !args.is_empty() => RuleKind::Ignore(args.to_string()),
                "strip" if !args.is_empty() => RuleKind::Strip(args.to_string()),
                "ltrim" => {
                    let mut q = args.split_whitespace();
                    let (Some(prefix), Some(after)) = (q.next(), q.next()) else {
                        return Err(at("want ltrim PREFIX AFTER"));
                    };
                    RuleKind::Ltrim {
                        prefix: prefix.into(),
                        after: after.into(),
                    }
                }
                "near" => {
                    let mut q = args.split_whitespace();
                    let (Some(k), Some(start), Some(end)) = (q.next(), q.next(), q.next()) else {
                        return Err(at("want near K START END"));
                    };
                    let k = k.parse().map_err(|_| at("near: K is not a number"))?;
                    RuleKind::Near {
                        k,
                        start: start.into(),
                        end: end.into(),
                    }
                }
                _ => return Err(at("unknown rule (drop, blocks, ids, ltrim, near)")),
            };
            rules.push(Rule {
                lang: figure.to_string(),
                num: num.to_string(),
                kind,
            });
            continue;
        }
        let mut nums = Vec::new();
        let mut order_only = false;
        let mut when = Vec::new();
        let mut opts = None;
        for w in rest.split_whitespace() {
            if w.starts_with('#') {
                nums.push(w.to_string());
            } else if w == "order-only" && !order_only {
                order_only = true;
            } else if let Some(o) = w.strip_prefix("opts=").filter(|o| o.starts_with('-') && opts.is_none()) {
                opts = Some(o.to_string());
            } else if let Some(k) = w.strip_prefix("when=") {
                for kind in k.split(',') {
                    if !WHEN_KINDS.contains(&kind) {
                        return Err(at(&format!(
                            "when: no object kind {kind:?} ({})",
                            WHEN_KINDS.join(", ")
                        )));
                    }
                    when.push(kind.to_string());
                }
            } else {
                break;
            }
        }
        if nums.is_empty() {
            return Err(at("the C-bug number (#N) is missing"));
        }
        v.push(Accept {
            lang: lang.to_string(),
            figure: figure.to_string(),
            bugs: rest.trim().to_string(),
            nums,
            order_only,
            when,
            opts,
            rules: Vec::new(),
            line: i + 1,
            used: AtomicUsize::new(0),
        });
    }
    for a in &mut v {
        a.rules = rules
            .iter()
            .filter(|r| a.nums.contains(&r.num) && (a.lang == "*" || a.lang == r.lang))
            .cloned()
            .collect();
        if (a.lang == "*" || a.figure.ends_with('*'))
            && a.rules.is_empty()
            && !a.order_only
            && a.when.is_empty()
            && a.opts.is_none()
        {
            return Err(format!(
                "{}:{}: an entry for a whole language or a prefix needs a rule for its #N, order-only, when= or opts=",
                path.display(),
                a.line
            ));
        }
    }
    Ok(v)
}

/// The figures of step 12, repo-relative: the test fixtures, fig2dev's test figures, xfig's
/// figures (its libraries) and the bundled libraries, each content once; with
/// `RELEASE_CHECK_SAMPLE` set, the local corpus sample and fig2dev's test figures.
fn figures(root: &Path) -> Result<Vec<String>, String> {
    let mut v: Vec<String> = Vec::new();
    if std::env::var_os("RELEASE_CHECK_SAMPLE").is_some() {
        let sample = root.join("plan/corpus-sample.txt");
        let text = std::fs::read_to_string(&sample).map_err(|e| format!("{}: {e}", sample.display()))?;
        v.extend(
            text.lines()
                .map(str::trim)
                .filter(|l| !l.is_empty() && !l.starts_with('#'))
                .map(str::to_string),
        );
        if let Some(missing) = v.iter().find(|p| !root.join(p).is_file()) {
            return Err(format!("{}: {missing} is not a file", sample.display()));
        }
        let mut more = Vec::new();
        figures_in(root, &root.join("old/fig2dev-3.2.9a/fig2dev/tests/data"), &mut more)?;
        figures_in(root, &root.join("xtask/fixtures"), &mut more)?;
        v.extend(more);
    } else {
        for dir in [
            "crates/engine/tests/fixtures",
            // Figures for what the corpus lacks (shape comments, which `-L shape` needs).
            "xtask/fixtures",
            "old/fig2dev-3.2.9a/fig2dev/tests/data",
            "old/xfig-3.2.9a",
            "libraries",
        ] {
            figures_in(root, &root.join(dir), &mut v)?;
        }
    }
    if let Ok(f) = std::env::var("RELEASE_CHECK_FILTER") {
        v.retain(|p| p.contains(&f));
        if v.is_empty() {
            return Err(format!("RELEASE_CHECK_FILTER={f:?} matches no figure"));
        }
    }
    if v.is_empty() {
        return Err("step 12 found no figures".into());
    }
    // A figure twice (the bundled libraries are mostly xfig's) is compared once.
    let mut seen = std::collections::HashSet::new();
    v.retain(|p| std::fs::read(root.join(p)).map_or(true, |b| seen.insert(fnv(FNV, &b))));
    v.sort();
    v.dedup();
    Ok(v)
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

#[derive(Debug, PartialEq)]
enum Outcome {
    Same,
    /// Both failed (or C crashed and RustFig refused): nothing to compare.
    BothFailed,
    /// C crashed or failed where RustFig wrote a file.
    COnly(String),
    /// RustFig failed where C wrote a file.
    RustFailed(String),
    /// The same lines in another order: objects of one depth in xfig's order, where C sorts
    /// them with the platform's `qsort` (C-bug list entry 63).
    Reordered,
    /// The first differing line (masked) of C and of RustFig, and all their lines (as they are
    /// and, where the figure has equal depths, with the depths renumbered).
    Differ(usize, String, String, Pairs),
    /// A drawn language beyond the tolerance: the score and the images (C, RustFig, the
    /// difference) until they are written out.
    Drawn(usize, Vec<Vec<u8>>),
    /// Both programs wrote an output, but one of them could not be drawn.
    RasterFailed(String),
}

struct Run {
    ok: bool,
    output: Vec<u8>,
    message: String,
}

fn convert(program: &Path, pre: &[&str], lang: &str, opts: &[&str], fig: &Path, out: &Path) -> Run {
    let _ = std::fs::remove_file(out);
    let cwd = fig.parent().unwrap_or(Path::new("."));
    let child = Command::new(program)
        .args(pre)
        .args(["-L", lang])
        .args(opts)
        .arg(fig.file_name().unwrap_or_default())
        .arg(out)
        .current_dir(cwd)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn();
    let mut child = match child {
        Ok(c) => c,
        Err(e) => {
            return Run {
                ok: false,
                output: Vec::new(),
                message: e.to_string(),
            }
        }
    };
    // Drained while the program runs: a program that writes more than the pipe holds
    // (the LaTeX drivers' warnings run to 64 KB) would block and time out.
    let reader = child.stderr.take().map(|mut e| {
        std::thread::spawn(move || {
            use std::io::Read;
            let mut buf = Vec::new();
            let _ = e.read_to_end(&mut buf);
            buf
        })
    });
    let start = Instant::now();
    let status = loop {
        match child.try_wait() {
            Ok(Some(s)) => break Some(s),
            Ok(None) if start.elapsed() > TIMEOUT => {
                let _ = child.kill();
                let _ = child.wait();
                break None;
            }
            Ok(None) => std::thread::sleep(Duration::from_millis(5)),
            Err(_) => break None,
        }
    };
    // A grandchild holding the pipe open keeps the reader waiting: then the message is left out.
    let buf = reader
        .filter(|r| {
            let until = Instant::now() + Duration::from_secs(5);
            while !r.is_finished() && Instant::now() < until {
                std::thread::sleep(Duration::from_millis(5));
            }
            r.is_finished()
        })
        .and_then(|r| r.join().ok())
        .unwrap_or_default();
    let stderr = String::from_utf8_lossy(&buf)
        .lines()
        .next()
        .unwrap_or_default()
        .to_string();
    let output = std::fs::read(out).unwrap_or_default();
    match status {
        Some(s) if s.success() => Run {
            ok: true,
            output,
            message: stderr,
        },
        Some(s) => Run {
            ok: false,
            output,
            message: format!("{s}: {stderr}"),
        },
        None => Run {
            ok: false,
            output,
            message: "timed out".into(),
        },
    }
}

/// Lines that carry the time, the user, the program's version or the output's folder.
fn masked(bytes: &[u8], dir: &str) -> Vec<String> {
    String::from_utf8_lossy(bytes)
        .lines()
        .filter(|l| {
            !(l.contains("CreationDate")
                || l.contains("Creation date")
                || l.contains("%%For:")
                || l.contains("%%Creator")
                || l.contains("Creator:")
                || l.contains("fig2dev Version")
                || l.contains("fig2dev version")
                || l.contains("Produced by fig2dev"))
        })
        .map(|l| l.replace(dir, "OUT"))
        .collect()
}

/// The number (from 1) of the first line where `a` and `b` differ, and both lines.
fn first_difference(a: &[String], b: &[String]) -> (usize, String, String) {
    let i = a
        .iter()
        .zip(b)
        .position(|(x, y)| x != y)
        .unwrap_or(a.len().min(b.len()));
    let line = |v: &[String]| {
        let s = v.get(i).cloned().unwrap_or_else(|| "(end)".into());
        s.chars().take(160).collect::<String>()
    };
    (i + 1, line(a), line(b))
}

fn compare(c: &Run, r: &Run, c_dir: &str, r_dir: &str) -> Outcome {
    match (c.ok, r.ok) {
        (false, false) => Outcome::BothFailed,
        (false, true) => Outcome::COnly(c.message.clone()),
        (true, false) => Outcome::RustFailed(r.message.clone()),
        (true, true) => {
            let (a, b) = (masked(&c.output, c_dir), masked(&r.output, r_dir));
            if a == b {
                return Outcome::Same;
            }
            // A difference only in order counts as one (step 12 then tries the figure without
            // depth ties: only those may reorder).
            let (n, x, y) = first_difference(&a, &b);
            Outcome::Differ(n, x, y, vec![(a, b)])
        }
    }
}

/// Most objects of one variant: depths run from 0 to 999.
const DEPTHS: usize = 1000;

/// `text` (a Fig 3.x file) as figures with no two objects at one depth: depths renumbered by
/// (depth, place in the file), so C's `qsort` and xfig's order agree. A figure of more than
/// `DEPTHS` objects becomes several, each with the next `DEPTHS` objects in that order (the
/// others removed), so every object is compared. `None`: not Fig 3 or no ties.
fn untied(text: &str) -> Option<Vec<String>> {
    if !text.starts_with("#FIG 3") {
        return None;
    }
    let lines: Vec<&str> = text.split_inclusive('\n').collect();
    // The header ends with the resolution line (the 8th line not a comment in Fig 3.2; Fig
    // 3.0/3.1: the 4th). Objects: a line starting with 1 to 5 and a blank.
    let header = if text.starts_with("#FIG 3.2") { 8 } else { 4 };
    let mut seen = 0;
    let mut start = lines.len();
    for (i, l) in lines.iter().enumerate() {
        if l.starts_with('#') {
            continue;
        }
        seen += 1;
        if seen == header {
            start = i + 1;
            break;
        }
    }
    // (line, field index of the depth, depth); the lines after an object line that start with
    // a blank or tab belong to it.
    let mut objs: Vec<(usize, usize, i64)> = Vec::new();
    let mut owner: Vec<Option<usize>> = vec![None; lines.len()];
    for (i, l) in lines.iter().enumerate().skip(start) {
        let field = match l.as_bytes() {
            [b'1'..=b'3' | b'5', b' ', ..] => 6,
            [b'4', b' ', ..] => 3,
            [b' ' | b'\t', ..] => {
                let prev = i.checked_sub(1).and_then(|j| owner.get(j).copied()).flatten();
                if let (Some(o), Some(slot)) = (prev, owner.get_mut(i)) {
                    *slot = Some(o);
                }
                continue;
            }
            _ => continue,
        };
        let depth = l.split_whitespace().nth(field)?.parse::<i64>().ok()?;
        if let Some(slot) = owner.get_mut(i) {
            *slot = Some(objs.len());
        }
        objs.push((i, field, depth));
    }
    let mut depths: Vec<i64> = objs.iter().map(|o| o.2).collect();
    depths.sort_unstable();
    if depths.windows(2).all(|w| w[0] != w[1]) && objs.len() <= DEPTHS {
        return None;
    }
    let mut order: Vec<usize> = (0..objs.len()).collect();
    order.sort_by_key(|&k| (objs[k].2, k));
    let mut rank = vec![0usize; objs.len()];
    for (r, &k) in order.iter().enumerate() {
        *rank.get_mut(k)? = r;
    }
    let mut variants = Vec::new();
    for chunk in 0..objs.len().div_ceil(DEPTHS) {
        let mut out = String::new();
        for (i, l) in lines.iter().enumerate() {
            let Some(&Some(o)) = owner.get(i) else {
                out.push_str(l);
                continue;
            };
            let r = *rank.get(o)?;
            if r / DEPTHS != chunk {
                continue;
            }
            let (line, field, _) = *objs.get(o)?;
            if line != i {
                out.push_str(l);
                continue;
            }
            let r = (r % DEPTHS).to_string();
            let end = if l.ends_with('\n') { "\n" } else { "" };
            if field == 3 {
                // Text strings keep their blanks: only the fields before the string are rewritten.
                let mut parts = l.trim_end_matches('\n').splitn(14, ' ');
                let mut head: Vec<String> = (0..13).filter_map(|_| parts.next().map(str::to_string)).collect();
                let rest = parts.next()?;
                *head.get_mut(3)? = r;
                let _ = write!(out, "{} {rest}{end}", head.join(" "));
            } else {
                let mut f: Vec<String> = l.split_whitespace().map(str::to_string).collect();
                *f.get_mut(field)? = r;
                let _ = write!(out, "{}{end}", f.join(" "));
            }
        }
        variants.push(out);
    }
    Some(variants)
}

/// The fixtures every option of the option matrix runs on.
const MATRIX_FIGURES: &[&str] = &[
    "crates/engine/tests/fixtures/lines.fig",
    "crates/engine/tests/fixtures/arcs.fig",
    "crates/engine/tests/fixtures/text.fig",
    "xtask/fixtures/shape.fig",
];

/// The general options (C's help, "General Options (all drivers)"), run on every language, with
/// the man page's examples (`-D +10,40,55:70,80`, `-G .25:1cm`, `-G 1in`, `-G :1/2in`).
const GENERAL_OPTIONS: &[&[&str]] = &[
    &["-D", "+10,40,55:70,80"],
    &["-D", "-50"],
    &["-K", "-D", "+50"],
    &["-E", "ISO-8859-1"],
    &["-G", ".25:1cm"],
    &["-G", "1in"],
    &["-G", ":1/2in"],
    &["-m", "2"],
    &["-s", "20"],
    &["-Z", "3"],
    &["-Z", "3w"],
    &["-Z", ":2"],
];

/// The man page's examples of language options, beside the sample values of [`sample_arg`].
const MAN_EXAMPLES: &[(&str, &[&str])] = &[
    ("pict2e", &["-C", "0"]),
    ("pict2e", &["-i", "$HOME/Figures/"]),
    ("pict2e", &["-R", "3"]),
    ("gbx", &["-f", "5.3"]),
    ("pstricks", &["-n", "3"]),
];

/// The files the matrix's file arguments name, in `dir`: font, pattern and pen tables for dxf and
/// ibmgl (C's `fscanf` formats, one line per entry), a header and an input for mp, and `dir`
/// itself for the picture folders.
fn matrix_files(dir: &Path) -> Result<(), String> {
    std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let lines = |line: &str, n: usize| line.repeat(n);
    for (name, text) in [
        ("fonts.txt", lines("1 2 10.0 1.2 0.9\n", 40)),
        ("patterns.txt", lines("2 0.1 3 0.2 30\n", 40)),
        ("pens.txt", lines("3 0.5\n", 40)),
        (
            "header.mp",
            "% a header\nverbatimtex %&latex\n\\documentclass{article}\n\\begin{document}\netex\n".to_string(),
        ),
        ("input.mp", "% an input\n".to_string()),
    ] {
        std::fs::write(dir.join(name), text).map_err(|e| format!("{name}: {e}"))?;
    }
    Ok(())
}

/// A sample value for an option's argument, by the name C's help gives it; files from
/// [`matrix_files`] in `files`; `None` for an argument of unknown kind.
fn sample_arg(lang: &str, letter: char, name: &str, files: &Path) -> Option<String> {
    let file = |f: &str| Some(files.join(f).to_string_lossy().into_owned());
    match name {
        "fontfile" => return file("fonts.txt"),
        "pattfile" => return file("patterns.txt"),
        "penfile" => return file("pens.txt"),
        "file" if letter == 'd' => return file("header.mp"),
        "file" => return file("input.mp"),
        "dir" => return Some(files.to_string_lossy().into_owned()),
        _ => {}
    }
    let tex = matches!(
        lang,
        "latex" | "epic" | "eepic" | "eepicemu" | "pictex" | "pict2e" | "tikz" | "pstricks" | "pstex_t" | "pdftex_t"
    );
    Some(
        match name {
            "width" | "lwidth" | "num" | "number" | "weight" | "overlap" | "dimen" | "dmag" | "pen_mag" => "2",
            "mag" => "2",
            "size" | "maxdim" => "3",
            "scale" if matches!(lang, "epic" | "eepic" | "eepicemu") && letter == 'S' => "10",
            "scale" => "2",
            "stretch" => "20",
            "dummyarg" => "1",
            "color" => "red",
            "font" | "fontname" if tex => "bf",
            "font" | "fontname" => "Helvetica-Bold",
            "papersize" => "A4",
            "offset" => "10,10",
            "marginsize" | "position" | "top" => "10",
            "rotate" => "90",
            "xmax" | "xmin" | "ymin" => "5",
            "smooth" => "4",
            "quality" => "50",
            "name" => "fig",
            "lang" => "latex",
            "speed" => "2",
            "symbol" => "Symbol",
            "precede" | "select" | "mode" | "ext" | "print" | "version" | "old" | "only" | "honor" | "center"
            | "include" | "remove" | "put" => "1",
            "xll,yll,xur,yur" => "0,0,100,100",
            "pagemode," | "multipage," => "1",
            "[mm|in]" => "mm",
            "[pos|neg]" => "neg",
            "<x" => "2x3+100+200",
            "<n" => "4.2",
            "0|1|2" => "1",
            "\"Wx" => "4 3 1 1",
            "code" => "40",
            _ => return None,
        }
        .to_string(),
    )
}

/// The option matrix: for each language, one option set per option letter C's help lists
/// (`fig2dev -L lang -h`, the language's section), with a sample argument, then the general
/// options and the man page's examples ([`GENERAL_OPTIONS`], [`MAN_EXAMPLES`]); and the options
/// left out (an argument that needs a file, or one of unknown kind), as `lang -X name`.
fn option_matrix(c_bin: &Path, langs: &[&str], files: &Path) -> (Vec<(String, Vec<String>)>, Vec<String>) {
    let (mut matrix, mut skipped) = (Vec::new(), Vec::new());
    for lang in langs {
        let Ok(out) = Command::new(c_bin).args(["-L", lang, "-h"]).output() else {
            continue;
        };
        let help = String::from_utf8_lossy(&out.stdout).into_owned() + &String::from_utf8_lossy(&out.stderr);
        // The language's own options follow the line of dashes after the general ones.
        let Some((_, own)) = help.split_once("\n-----") else {
            continue;
        };
        for line in own.lines() {
            let Some(rest) = line.strip_prefix("  -") else { continue };
            let mut chars = rest.chars();
            let Some(letter) = chars.next().filter(char::is_ascii_alphabetic) else {
                continue;
            };
            let after: String = chars.collect();
            // "-X name   text": one blank, then the argument's name; "-X     text": none.
            let arg = after
                .strip_prefix(' ')
                .filter(|a| !a.starts_with(' '))
                .and_then(|a| a.split_whitespace().next());
            // `cgm -a` pipes C's output through the external `ralcgm -b`; without it C writes
            // ASCII CGM, as the port always does (it runs no external program).
            if *lang == "cgm" && letter == 'a' {
                skipped.push("cgm -a (C needs ralcgm, not installed; the port writes ASCII CGM as C then does)".into());
                continue;
            }
            let mut opts = vec![format!("-{letter}")];
            if let Some(name) = arg {
                match sample_arg(lang, letter, name, files) {
                    Some(v) => opts.push(v),
                    None => {
                        skipped.push(format!("{lang} -{letter} {name}"));
                        continue;
                    }
                }
            }
            if !matrix
                .iter()
                .any(|(l, o): &(String, Vec<String>)| l == lang && *o == opts)
            {
                matrix.push(((*lang).to_string(), opts));
            }
        }
        let extra = GENERAL_OPTIONS
            .iter()
            .chain(MAN_EXAMPLES.iter().filter(|(l, _)| l == lang).map(|(_, o)| o));
        for o in extra {
            let opts: Vec<String> = o.iter().map(|s| (*s).to_string()).collect();
            if !matrix.iter().any(|(l, m)| l == lang && *m == opts) {
                matrix.push(((*lang).to_string(), opts));
            }
        }
    }
    (matrix, skipped)
}

/// The options of `opts` that C's EPS takes as well (the general ones and the page options the
/// bitmaps share with PostScript), with their arguments.
fn shared_with_eps<'a>(opts: &[&'a str]) -> Vec<&'a str> {
    match opts
        .first()
        .and_then(|o| o.strip_prefix('-'))
        .and_then(|o| o.chars().next())
    {
        Some('D' | 'K' | 'E' | 'm' | 's' | 'Z' | 'G' | 'b' | 'g' | 'F' | 'N') => opts.to_vec(),
        _ => Vec::new(),
    }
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

/// C fig2dev's outputs (and their images), keyed by the C program, the language, the options,
/// the figure's path and its bytes: only the first run pays for C and its ghostscript.
struct Cache {
    dir: PathBuf,
    salt: u64,
}

impl Cache {
    fn new(dir: PathBuf, c_bin: &Path) -> Cache {
        let _ = std::fs::create_dir_all(&dir);
        let meta = std::fs::metadata(c_bin).ok();
        let stamp = meta
            .as_ref()
            .and_then(|m| m.modified().ok())
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .map_or(0, |d| d.as_secs());
        let mut salt = fnv(FNV, b"c-cache 1");
        salt = fnv(salt, c_bin.to_string_lossy().as_bytes());
        salt = fnv(salt, &meta.map_or(0, |m| m.len()).to_le_bytes());
        Cache {
            dir,
            salt: fnv(salt, &stamp.to_le_bytes()),
        }
    }

    fn key(&self, lang: &str, opts: &[&str], fig: &Path) -> Option<String> {
        let bytes = std::fs::read(fig).ok()?;
        let mut h = fnv(self.salt, lang.as_bytes());
        for o in opts {
            h = fnv(fnv(h, o.as_bytes()), &[0]);
        }
        h = fnv(fnv(h, fig.to_string_lossy().as_bytes()), &[0]);
        Some(format!("{:016x}", fnv(h, &bytes)))
    }

    /// C fig2dev's run (cached), the folder it wrote into (masked in its output) and the key.
    /// A drawn language (`drawn`) keeps only whether C succeeded, not the output: a page of
    /// PostScript or a bitmap is large, and the image compared comes from C's EPS.
    fn c_run(
        &self,
        c_bin: &Path,
        lang: &str,
        opts: &[&str],
        fig: &Path,
        out: &Path,
        drawn: bool,
    ) -> (Run, String, Option<String>) {
        let key = self.key(lang, opts, fig);
        if let Some(k) = &key {
            let meta = std::fs::read_to_string(self.dir.join(format!("{k}.txt")));
            let output = if drawn {
                // Only whether C succeeded counts: the image comes from C's EPS.
                Ok(Vec::new())
            } else {
                std::fs::read(self.dir.join(format!("{k}.out")))
            };
            if let (Ok(meta), Ok(output)) = (meta, output) {
                let mut l = meta.splitn(3, '\n');
                let (ok, dir, message) = (l.next(), l.next(), l.next());
                if let (Some(ok), Some(dir)) = (ok, dir) {
                    let run = Run {
                        ok: ok == "ok",
                        output,
                        message: message.unwrap_or_default().to_string(),
                    };
                    return (run, dir.to_string(), key);
                }
            }
        }
        let run = convert(c_bin, &[], lang, opts, fig, out);
        let dir = out.parent().unwrap_or(Path::new("")).to_string_lossy().into_owned();
        if let Some(k) = key.as_ref().filter(|_| run.message != "timed out") {
            let ok = if run.ok { "ok" } else { "failed" };
            // The meta file last: it marks the entry complete.
            if drawn || std::fs::write(self.dir.join(format!("{k}.out")), &run.output).is_ok() {
                let _ = std::fs::write(
                    self.dir.join(format!("{k}.txt")),
                    format!("{ok}\n{dir}\n{}", run.message),
                );
            }
        }
        (run, dir, key)
    }

    /// The image of C's output under `key`, made by `make` when not cached.
    fn raster(&self, key: Option<&str>, make: impl FnOnce() -> Result<Vec<u8>, String>) -> Result<Vec<u8>, String> {
        let path = key.map(|k| self.dir.join(format!("{k}.poppler.png")));
        if let Some(b) = path.as_ref().and_then(|p| std::fs::read(p).ok()) {
            return Ok(b);
        }
        // Kept as a gray PNG: a page at 150 dpi is megabytes as PNM, kilobytes as PNG.
        let raw = make()?;
        let b = drawn::compare::gray(&raw).and_then(|g| drawn::compare::png(&g))?;
        if let Some(p) = path {
            let _ = std::fs::write(p, &b);
        }
        Ok(b)
    }
}

/// The two programs, the cache and a worker's own output folders.
struct Worker<'a> {
    c_bin: &'a Path,
    r_bin: &'a Path,
    cache: &'a Cache,
    c_dir: PathBuf,
    r_dir: PathBuf,
}

impl Worker<'_> {
    /// One figure in one language; a difference is tried again without ties of depth (entry 63).
    fn outcome(&self, lang: &str, fig: &Path, opts: &[&str]) -> Outcome {
        let mut o = self.once(lang, fig, opts);
        if !matches!(o, Outcome::Differ(..) | Outcome::Drawn(..)) {
            return o;
        }
        // The same figure without ties of depth, next to the original (its pictures are named
        // relative to it).
        let text = std::fs::read(fig)
            .ok()
            .map(|b| String::from_utf8_lossy(&b).into_owned());
        let Some(variants) = text.as_deref().and_then(untied) else {
            return o;
        };
        // Every variant must be the same; the ones that differ are the evidence (all of them
        // must be explained by an accept entry).
        let mut left = Pairs::new();
        let mut worst: Option<(usize, Vec<Vec<u8>>)> = None;
        let mut broken = false;
        for u in variants {
            // Named by language, options and content: the same every run (C's outputs stay
            // cached), and no two jobs (a plain one and an option-matrix one) share it.
            let tag = fnv(fnv(FNV, lang.as_bytes()), opts.join(" ").as_bytes());
            let name = format!(".release-check-{:016x}.fig", fnv(tag, u.as_bytes()));
            let tmp = fig.with_file_name(name);
            if std::fs::write(&tmp, u).is_err() {
                broken = true;
                break;
            }
            match self.once(lang, &tmp, opts) {
                Outcome::Same => {}
                Outcome::Differ(.., p) => left.extend(p),
                Outcome::Drawn(s, img) => {
                    if worst.as_ref().is_none_or(|w| s > w.0) {
                        worst = Some((s, img));
                    }
                }
                _ => broken = true,
            }
            let _ = std::fs::remove_file(&tmp);
        }
        if !broken {
            if let Some((s, img)) = worst {
                o = Outcome::Drawn(s, img);
            } else if left.is_empty() {
                o = Outcome::Reordered;
            } else if let Some((a, b)) = left.first() {
                let (n, x, y) = first_difference(a, b);
                o = Outcome::Differ(n, x, y, left);
            }
        }
        o
    }

    fn once(&self, lang: &str, fig: &Path, opts: &[&str]) -> Outcome {
        let decode = drawn::decoder(lang);
        let ext = LANGUAGES
            .iter()
            .find(|l| l.0 == lang)
            .map(|l| l.1)
            .or(decode.map(|d| d.0))
            .unwrap_or("out");
        // A bitmap language keeps only whether C succeeded (its reference is C's EPS); PDF and
        // PostScript keep C's output, their own reference.
        let bitmap = decode.is_some_and(|d| drawn::is_bitmap(d.1));
        let (c, c_dir, key) = self.cache.c_run(
            self.c_bin,
            lang,
            opts,
            fig,
            &self.c_dir.join(format!("out.{ext}")),
            bitmap,
        );
        let r = convert(
            self.r_bin,
            &["fig2dev"],
            lang,
            opts,
            fig,
            &self.r_dir.join(format!("out.{ext}")),
        );
        let Some((_, decode)) = decode else {
            return compare(&c, &r, &c_dir, &self.r_dir.to_string_lossy());
        };
        match (c.ok, r.ok) {
            (false, false) => return Outcome::BothFailed,
            (false, true) => return Outcome::COnly(c.message),
            (true, false) => return Outcome::RustFailed(r.message),
            (true, true) => {}
        }
        // The reference, drawn by poppler as the PostScript or PDF defines it (C's own bitmaps come
        // out of ghostscript, whose artifacts RustFig does not imitate): C's output of the same
        // language for PDF and PostScript (pstex and pdftex leave their texts to LaTeX), C's EPS at
        // the bitmaps' resolution for a bitmap.
        let ci = if bitmap {
            let eps_out = self.c_dir.join("ref.eps");
            // Only the options EPS shares with the bitmaps (magnification, depths, border,
            // background, …) reach the reference; a bitmap's own (-S, -q, -t) do not.
            let eps_opts = shared_with_eps(opts);
            let (eps, _, eps_key) = self.cache.c_run(self.c_bin, "eps", &eps_opts, fig, &eps_out, false);
            self.cache
                .raster(eps_key.map(|k| format!("{k}.bitmap")).as_deref(), || {
                    if eps.ok {
                        drawn::reference(&eps.output, true, &self.c_dir)
                    } else {
                        Err(format!("C's EPS: {}", eps.message))
                    }
                })
        } else {
            // `.gs`: drawn after ghostscript's PDF rewrite (PDF too, since 2026-11-15).
            self.cache.raster(key.map(|k| format!("{k}.gs")).as_deref(), || {
                drawn::raster(&c.output, decode, &self.c_dir)
            })
        };
        let ri = drawn::raster(&r.output, decode, &self.r_dir);
        let (ci, ri) = match (ci, ri) {
            (Ok(a), Ok(b)) => (a, b),
            (Err(a), Err(b)) => return Outcome::RasterFailed(format!("C: {a}; RustFig: {b}")),
            (Err(e), _) => return Outcome::RasterFailed(format!("C: {e}")),
            (_, Err(e)) => return Outcome::RasterFailed(format!("RustFig: {e}")),
        };
        // Both images have the same resolution: trimmed to their ink and aligned within a few
        // pixels, not rescaled (rescaling turns a border a pixel wider into a shift of everything).
        let unscaled = drawn::compare::gray(&ci).and_then(|a| Ok((a, drawn::compare::gray(&ri)?)));
        let Ok((a, b)) = unscaled else {
            return Outcome::RasterFailed("an image could not be read".into());
        };
        let (a, b) = (drawn::compare::trim(&a), drawn::compare::trim(&b));
        let at = drawn::compare::best_shift(&a, &b, ALIGN);
        let solid = drawn::compare::solid_at(&a, &b, at, ALIGN, drawn::compare::REACH);
        if solid <= drawn::SOLID {
            return Outcome::Same;
        }
        match drawn::compare::compare(&ci, &ri) {
            Ok(cmp) => {
                if solid <= drawn::SOLID {
                    return Outcome::Same;
                }
                let images = [
                    drawn::compare::png(&cmp.reference),
                    drawn::compare::png(&cmp.candidate),
                    drawn::compare::png(&cmp.diff),
                ];
                Outcome::Drawn(solid, images.into_iter().filter_map(Result::ok).collect())
            }
            Err(e) => Outcome::RasterFailed(e),
        }
    }
}

/// The file name (without side and extension) of a drawn difference's images.
fn shot_name(lang: &str, rel: &str) -> String {
    let fig: String = rel
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '.' || c == '-' {
                c
            } else {
                '_'
            }
        })
        .collect();
    format!("{lang}-{fig}")
}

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

fn step_fig2dev(root: &Path, out: &Path, cargo: Command) -> Result<(bool, String), String> {
    let c_bin = std::env::var_os("FIG2DEV_C").map_or_else(|| PathBuf::from(C_FIG2DEV), PathBuf::from);
    if !c_bin.is_file() {
        return Ok((
            false,
            format!("<p>C fig2dev not found at {}.</p>", esc(&c_bin.to_string_lossy())),
        ));
    }
    let r_bin = rustfig_cli(root, cargo)?;
    let fig2dev_dir = std::env::var_os("FIG2DEV_DIR").map_or_else(|| root.join("../fig2dev"), PathBuf::from);
    let accepts_path = fig2dev_dir.join("c-bugs-diffs.txt");
    let accepts = read_accepts(&accepts_path)?;
    let figs = figures(root)?;
    let work = out.join("fig2dev");
    let _ = std::fs::remove_dir_all(&work);
    let shots = out.join("fig2dev-drawn");
    let _ = std::fs::remove_dir_all(&shots);
    let _ = std::fs::create_dir_all(&shots);
    let cache = Cache::new(out.join("c-cache"), &c_bin);
    // C's own bitmaps are not the reference (its EPS is), so C's xbm, which some netpbm builds
    // turn white in `pgmtopbm` (seen on macOS, 2026-11-14), does not matter.
    // `RELEASE_CHECK_LANGS=mp,tk`: only these languages (to recheck accept entries quickly).
    let only = std::env::var("RELEASE_CHECK_LANGS").ok();
    let langs: Vec<&str> = LANGUAGES
        .iter()
        .map(|l| l.0)
        .chain(drawn::DRAWN.iter().map(|d| d.0))
        .filter(|l| only.as_ref().is_none_or(|o| o.split(',').any(|x| x == *l)))
        .collect();
    if langs.is_empty() {
        return Err(format!("RELEASE_CHECK_LANGS={only:?} names no language"));
    }
    let mut jobs: Vec<(usize, &str, Vec<String>)> = figs
        .iter()
        .enumerate()
        .flat_map(|(i, _)| langs.iter().map(move |l| (i, *l, Vec::new())))
        .collect();
    // The option matrix: every option of every language C's help lists, once, with a sample
    // value, on a few fixtures.
    let files = out.join("fig2dev-args");
    matrix_files(&files)?;
    let (matrix, skipped_options) = option_matrix(&c_bin, &langs, &files);
    let mut figs = figs;
    for f in MATRIX_FIGURES {
        let i = figs.iter().position(|g| g == f).unwrap_or_else(|| {
            figs.push((*f).to_string());
            figs.len() - 1
        });
        for (lang, opts) in &matrix {
            if let Some(l) = langs.iter().find(|l| **l == lang.as_str()) {
                jobs.push((i, l, opts.clone()));
            }
        }
    }
    let figs = figs;
    let next = AtomicUsize::new(0);
    let shots_written = AtomicUsize::new(0);
    let results: Mutex<Vec<(String, &str, String, Outcome)>> = Mutex::new(Vec::new());
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get());
    let done = AtomicUsize::new(0);
    std::thread::scope(|s| {
        for t in 0..threads {
            let (jobs, figs, next, results, done, work) = (&jobs, &figs, &next, &results, &done, &work);
            let (c_bin, r_bin, cache, shots) = (&c_bin, &r_bin, &cache, &shots);
            let (accepts, shots_written) = (&accepts, &shots_written);
            s.spawn(move || {
                let w = Worker {
                    c_bin,
                    r_bin,
                    cache,
                    c_dir: work.join(format!("c{t}")),
                    r_dir: work.join(format!("r{t}")),
                };
                let _ = std::fs::create_dir_all(&w.c_dir);
                let _ = std::fs::create_dir_all(&w.r_dir);
                loop {
                    let k = next.fetch_add(1, Ordering::Relaxed);
                    let Some((i, lang, opts)) = jobs.get(k) else { break };
                    let (i, lang) = (*i, *lang);
                    let opts: Vec<&str> = opts.iter().map(String::as_str).collect();
                    let Some(rel) = figs.get(i) else { break };
                    let mut o = w.outcome(lang, &root.join(rel), &opts);
                    if let Outcome::Drawn(_, images) = &mut o {
                        // Images only of differences not listed, and not too many of them.
                        let listed = accepts
                            .iter()
                            .any(|a| a.holds(root, lang, rel, &opts.join(" ")) && a.explains(lang, &Pairs::new()));
                        if !listed && shots_written.fetch_add(1, Ordering::Relaxed) < MAX_SHOTS {
                            for (img, side) in images.iter().zip(["c", "r", "d"]) {
                                let _ = std::fs::write(shots.join(format!("{}-{side}.png", shot_name(lang, rel))), img);
                            }
                        }
                        images.clear();
                    }
                    if let Ok(mut v) = results.lock() {
                        v.push((rel.clone(), lang, opts.join(" "), o));
                    }
                    let n = done.fetch_add(1, Ordering::Relaxed) + 1;
                    if n % 1000 == 0 {
                        println!("release-check: step 12: {n} of {}", jobs.len());
                    }
                }
            });
        }
    });
    let mut results = results.into_inner().map_err(|_| "a worker panicked".to_string())?;
    results.sort_by(|a, b| (a.1, &a.0, &a.2).cmp(&(b.1, &b.0, &b.2)));
    let _ = std::fs::remove_dir_all(&work);

    // Count per language; unlisted differences fail.
    let mut per_lang: BTreeMap<&str, [usize; 5]> = BTreeMap::new();
    let mut failing = Vec::new();
    let mut listed = Vec::new();
    let mut tsv = String::from("status\tlisted\tlang\tfigure\tline\tC\tRustFig\n");
    for (fig, lang, opts, o) in &results {
        // An option-matrix job shows its options after the figure.
        let shown = if opts.is_empty() {
            fig.clone()
        } else {
            format!("{fig} [{opts}]")
        };
        let e = per_lang.entry(lang).or_default();
        let empty = Pairs::new();
        let accepted = || {
            let pairs = if let Outcome::Differ(.., p) = o { p } else { &empty };
            accepts
                .iter()
                .find(|a| a.holds(root, lang, fig, opts) && a.explains(lang, pairs))
                .inspect(|a| {
                    a.used.fetch_add(1, Ordering::Relaxed);
                })
        };
        let (status, line, c, r) = match o {
            Outcome::Same => {
                e[0] += 1;
                continue;
            }
            Outcome::BothFailed => {
                e[1] += 1;
                continue;
            }
            Outcome::Reordered => {
                e[4] += 1;
                continue;
            }
            Outcome::COnly(m) => ("c-failed", 0, m.clone(), String::new()),
            Outcome::RustFailed(m) => ("rust-failed", 0, String::new(), m.clone()),
            Outcome::Differ(n, a, b, _) => ("differ", *n, a.clone(), b.clone()),
            Outcome::Drawn(sc, _) => (
                "drawn",
                0,
                format!("{sc} pixels differ in solid patches"),
                shot_name(lang, fig),
            ),
            Outcome::RasterFailed(m) => ("raster-failed", 0, m.clone(), String::new()),
        };
        // RustFig failing to convert is never a known C difference: no entry excuses it.
        let excusable = !matches!(o, Outcome::RustFailed(_));
        let by = match accepted().filter(|_| excusable) {
            Some(a) => {
                e[2] += 1;
                listed.push((shown.clone(), *lang, status, a.bugs.clone()));
                a.bugs.clone()
            }
            None => {
                e[3] += 1;
                failing.push((shown.clone(), *lang, status, line, c.clone(), r.clone()));
                "-".to_string()
            }
        };
        let _ = writeln!(
            tsv,
            "{status}\t{by}\t{lang}\t{shown}\t{line}\t{}\t{}",
            c.replace('\t', " "),
            r.replace('\t', " ")
        );
    }
    // A language with nothing compared (every run failed on both sides, or none ran) and an
    // empty option matrix pass nothing: they fail instead of passing unchecked.
    let mut unchecked: Vec<String> = langs
        .iter()
        .filter(|l| per_lang.get(*l).is_none_or(|n| n[0] + n[2] + n[3] + n[4] == 0))
        .map(|l| format!("{l}: nothing compared"))
        .collect();
    if matrix.is_empty() {
        unchecked.push("the option matrix is empty (C's help listed no options)".into());
    }
    let (errors_same, errors_html) = errors::check(&c_bin, &r_bin, &out.join("fig2dev-errors"));
    let tsv_path = out.join("fig2dev.tsv");
    std::fs::write(&tsv_path, tsv).map_err(|e| format!("{}: {e}", tsv_path.display()))?;
    let stale: Vec<&Accept> = accepts.iter().filter(|a| a.used.load(Ordering::Relaxed) == 0).collect();

    let mut h = String::new();
    let _ = write!(
        h,
        "<p>Option matrix: {} option sets on {} fixtures. Left out (an argument that needs a file, or of unknown kind): {}.</p>",
        matrix.len(),
        MATRIX_FIGURES.len(),
        esc(&skipped_options.join(", "))
    );
    let _ = write!(
        h,
        "<p>{} figures × {} languages; C fig2dev {}; accepted differences from {} ({} entries{}).</p>\
         <table><tr><th>language</th><th>same</th><th>order of equal depths (63)</th><th>both failed</th><th>listed</th><th>unlisted</th></tr>",
        figs.len(),
        LANGUAGES.len() + drawn::DRAWN.len(),
        esc(&c_bin.to_string_lossy()),
        esc(&accepts_path.to_string_lossy()),
        accepts.len(),
        if accepts_path.is_file() { "" } else { ", file missing" }
    );
    for (lang, n) in &per_lang {
        let _ = write!(
            h,
            "<tr><td>{lang}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td class={}>{}</td></tr>",
            n[0],
            n[4],
            n[1],
            n[2],
            if n[3] > 0 { "bad" } else { "ok" },
            n[3]
        );
    }
    h.push_str("</table>");
    if !unchecked.is_empty() {
        let _ = write!(h, "<h3 class=bad>Not checked</h3><ul>");
        for u in &unchecked {
            let _ = write!(h, "<li>{}</li>", esc(u));
        }
        h.push_str("</ul>");
    }
    if !failing.is_empty() {
        let _ = write!(
            h,
            "<h3>Unlisted differences ({})</h3><p>Every row in <code>fig2dev.tsv</code>.</p><table>\
             <tr><th>language</th><th>figure</th><th>kind</th><th>line</th><th>C</th><th>RustFig</th></tr>",
            failing.len()
        );
        for (fig, lang, status, line, c, r) in failing.iter().take(500) {
            let r = if *status == "drawn" {
                let img =
                    |side: &str, label: &str| format!("<a href=\"fig2dev-drawn/{}-{side}.png\">{label}</a>", esc(r));
                format!("{} {} {}", img("c", "C"), img("r", "RustFig"), img("d", "difference"))
            } else {
                format!("<code>{}</code>", esc(r))
            };
            let _ = write!(
                h,
                "<tr><td>{lang}</td><td>{}</td><td>{status}</td><td>{line}</td><td><code>{}</code></td><td>{r}</td></tr>",
                esc(fig),
                esc(c),
            );
        }
        h.push_str("</table>");
    }
    if !stale.is_empty() {
        h.push_str("<h3>Entries that matched nothing</h3><ul>");
        for a in &stale {
            let _ = write!(
                h,
                "<li>line {}: {} {} {}</li>",
                a.line,
                esc(&a.lang),
                esc(&a.figure),
                esc(&a.bugs)
            );
        }
        h.push_str("</ul>");
    }
    println!(
        "release-check: step 12: {} comparisons, {} listed differences, {} unlisted, {} stale entries, {} not checked",
        results.len(),
        listed.len(),
        failing.len(),
        stale.len(),
        unchecked.len()
    );
    h.push_str(&errors_html);
    Ok((failing.is_empty() && unchecked.is_empty() && errors_same, h))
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

#[cfg(test)]
mod tests {
    use super::*;

    /// A program that writes more to stderr than the pipe holds finishes: its stderr is read
    /// while it runs (it blocked, and timed out after a minute).
    #[cfg(unix)]
    #[test]
    fn much_stderr_does_not_block_the_program() {
        let dir = std::env::temp_dir().join(format!("xtask-stderr-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let script = dir.join("noisy");
        std::fs::write(
            &script,
            "#!/bin/sh\ni=0\nwhile [ $i -lt 4000 ]; do echo 'Not a LaTeX slope, a warning of some length' >&2; i=$((i+1)); done\necho out > \"$4\"\n",
        )
        .unwrap();
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
        let fig = dir.join("a.fig");
        std::fs::write(&fig, "#FIG 3.2\n").unwrap();
        let start = Instant::now();
        let r = convert(&script, &[], "latex", &[], &fig, &dir.join("a.tex"));
        assert!(r.ok, "{}", r.message);
        assert!(start.elapsed() < Duration::from_secs(10), "{:?}", start.elapsed());
        assert_eq!(r.output, b"out\n");
        assert!(r.message.starts_with("Not a LaTeX slope"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn masks_dates_creators_and_the_folder() {
        let a = b"%!PS\n%%CreationDate: Mon\n%%For: me@host\nfoo /tmp/c0/out.eps\n";
        assert_eq!(masked(a, "/tmp/c0"), ["%!PS", "foo OUT/out.eps"]);
    }

    #[test]
    fn untied_renumbers_equal_depths_in_file_order() {
        let fig = "#FIG 3.2\nLandscape\nCenter\nInches\nLetter\n100.00\nSingle\n-2\n1200 2\n\
2 1 0 1 0 7 50 -1 -1 0.000 0 0 -1 0 0 2\n\t 0 0 10 10\n\
4 0 0 50 -1 0 12 0.0000 4 135 300 1200 1200 a  b\\001\n\
1 3 0 1 0 7 40 -1 -1 0.000 1 0.0000 0 0 10 10 0 0 10 0\n";
        let u = untied(fig).unwrap().remove(0);
        assert!(u.contains("\n2 1 0 1 0 7 1 -1"), "{u}");
        assert!(
            u.contains("\n4 0 0 2 -1 0 12 0.0000 4 135 300 1200 1200 a  b\\001\n"),
            "{u}"
        );
        assert!(u.contains("\n1 3 0 1 0 7 0 -1"), "{u}");
        assert!(u.contains("\t 0 0 10 10\n"), "{u}");
        assert!(untied(&fig.replace(" 40 ", " 30 ").replace("4 0 0 50", "4 0 0 45")).is_none());
    }

    #[test]
    fn untied_splits_a_large_figure_into_variants() {
        let mut fig = String::from("#FIG 3.2\nLandscape\nCenter\nInches\nLetter\n100.00\nSingle\n-2\n1200 2\n");
        for i in 0..2300 {
            let _ = writeln!(fig, "2 1 0 1 0 7 50 -1 -1 0.000 0 0 -1 0 0 2\n\t {i} 0 10 10");
        }
        let v = untied(&fig).unwrap();
        assert_eq!(v.len(), 3);
        // Every object is in exactly one variant, with its coordinates line.
        let n: Vec<usize> = v.iter().map(|u| u.matches("\n2 1 0").count()).collect();
        assert_eq!(n, [1000, 1000, 300]);
        assert!(v[1].contains("\n\t 1000 0 10 10\n"));
        assert!(!v[1].contains("\n\t 999 0 10 10\n"));
    }

    fn lines(s: &str) -> Vec<String> {
        s.lines().map(str::to_string).collect()
    }

    #[test]
    fn rules_neutralize_the_known_effect_only() {
        let rule = |kind| Rule {
            lang: "x".into(),
            num: "#1".into(),
            kind,
        };
        let blocks_r = rule(RuleKind::Blocks {
            ends: "*%".into(),
            after: vec!["D02".into()],
        });
        let (c, r) = (
            lines("%SF1%\nX1Y2D02*\nX3Y4D01*"),
            lines("%SF1*%\nX1Y2D02*\n\nX3Y4D01*"),
        );
        assert!(explains(&[&blocks_r], false, &c, &r));
        // A changed coordinate is not the known effect.
        assert!(!explains(&[&blocks_r], false, &c, &lines("%SF1*%\nX1Y2D02*\nX3Y5D01*")));

        let near = rule(RuleKind::Near {
            k: 2.0,
            start: "table".into(),
            end: ";".into(),
        });
        let c = lines("a\ntable 1\n\t0 142 255;\nb 7");
        assert!(explains(&[&near], false, &c, &lines("a\ntable 1\n\t0 144 254;\nb 7")));
        assert!(!explains(&[&near], false, &c, &lines("a\ntable 1\n\t0 146 255;\nb 7")));
        assert!(!explains(&[&near], false, &c, &lines("a\ntable 1\n\t0 142 255;\nb 8")));

        // Decimals are numbers: C's 0.9961 against 1.0000 is within 0.005.
        let nearf = rule(RuleKind::Near {
            k: 0.005,
            start: "\\newrgbcolor".into(),
            end: "}%".into(),
        });
        let c = lines("\\newrgbcolor{u}{0.7500 0.7500 0.9961}%");
        assert!(explains(
            &[&nearf],
            false,
            &c,
            &lines("\\newrgbcolor{u}{0.7529 0.7529 1.0000}%")
        ));
        assert!(!explains(
            &[&nearf],
            false,
            &c,
            &lines("\\newrgbcolor{u}{0.7529 0.7629 1.0000}%")
        ));

        let drop = rule(RuleKind::Drop("\\thick".into()));
        let c = lines("\\thick 1\nA\n\\thick 1\nB");
        assert!(explains(&[&drop], false, &c, &lines("A\n\\thick 1\nB")));
        assert!(!explains(&[&drop], false, &c, &lines("A\n\\thick 2\nB")));

        // Same lines in another order: only with order-only; a lost line never.
        let (c, r) = (lines("A\nB\nC"), lines("C\nA\nB"));
        assert!(!explains(&[], false, &c, &r));
        assert!(explains(&[], true, &c, &r));
        assert!(!explains(&[], true, &c, &lines("C\nA")));
    }

    #[test]
    fn subst_tokens_mask_and_ignore_accept_only_their_effect() {
        let rule = |kind| Rule {
            lang: "x".into(),
            num: "#1".into(),
            kind,
        };
        let subst = rule(RuleKind::Subst {
            from: "unfilledpolyline".into(),
            to: "unfilled polyline".into(),
        });
        let (c, r) = (lines("a\nunfilledpolyline(true)"), lines("a\nunfilled polyline(true)"));
        assert!(explains(&[&subst], false, &c, &r));
        assert!(!explains(&[&subst], false, &c, &lines("a\nunfilled polyline(false)")));

        let tokens = rule(RuleKind::Tokens(vec!["c".into(), "C".into()]));
        let c = lines("p s15 y03 c1083162624 C-1074191877 (127,381) (191,445);");
        assert!(explains(
            &[&tokens],
            false,
            &c,
            &lines("p s15 y03 c01 C02 (127,381) (191,445);")
        ));
        // A coordinate is not the color's number.
        assert!(!explains(
            &[&tokens],
            false,
            &c,
            &lines("p s15 y03 c01 C02 (127,382) (191,445);")
        ));

        let inner = rule(RuleKind::Mask("ellipse(".into()));
        assert!(explains(
            &[&inner],
            false,
            &lines("  drawn ellipse((1,2),1,0.5,0);"),
            &lines("  drawn ellipse((1,2),1,0.5,17.2);")
        ));
        let mask = rule(RuleKind::Mask(".tx".into()));
        assert!(is_kind(
            "leading-blank",
            "4 0 0 50 -1 0 12 0.0000 4 135 450 600 600  two blanks\\001"
        ));
        assert!(!is_kind(
            "leading-blank",
            "4 0 0 50 -1 0 12 0.0000 4 135 450 600 600 none\\001"
        ));
        assert!(is_kind("tint", "2 2 0 1 0 4 50 -1 30 0.000 0 0 -1 0 0 5"));
        let c = lines(".tx 16 f f 0 0\nline from 1,2 to 3,4");
        assert!(explains(
            &[&mask],
            false,
            &c,
            &lines(".tx 16 3 3 6 6\nline from 1,2 to 3,4")
        ));
        assert!(!explains(
            &[&mask],
            false,
            &c,
            &lines(".tx 16 3 3 6 6\nline from 1,2 to 3,5")
        ));

        let ignore = rule(RuleKind::Ignore("\\pgfsetroundcap".into()));
        let c = lines("\\draw (0,0);");
        assert!(explains(
            &[&ignore],
            false,
            &c,
            &lines("\\pgfsetroundcap\n\\draw (0,0);")
        ));
        assert!(!explains(
            &[&ignore],
            false,
            &c,
            &lines("\\pgfsetroundcap\n\\draw (0,1);")
        ));

        let strip = rule(RuleKind::Strip("shaded".into()));
        let c = lines("box height 0.125  with .nw at 3,9");
        assert!(explains(
            &[&strip],
            false,
            &c,
            &lines("box height 0.125 shaded with .nw at 3,9")
        ));
        assert!(!explains(
            &[&strip],
            false,
            &c,
            &lines("box height 0.25 shaded with .nw at 3,9")
        ));

        // `^`: only at column 0, so the indented header of a table stays.
        let anchored = rule(RuleKind::Ignore("^colrtable".into()));
        let c = lines("  colrtable 1\n\t0 0 0\ncolrtable 38 0 -710636352 0;");
        assert!(explains(&[&anchored], false, &c, &lines("  colrtable 1\n\t0 0 0")));
        assert!(!explains(&[&anchored], false, &c, &lines("  colrtable 2\n\t0 0 0")));
    }

    /// The text and thickness conditions read the right fields.
    #[test]
    fn text_and_thickness_kinds() {
        let text = |t: &str| format!("4 0 0 50 -1 0 12 0.0000 4 135 405 1200 1200 {t}\\001");
        assert!(is_kind("tcl-text", &text("$p+k$")));
        assert!(is_kind("tcl-text", &text("a[1]")));
        assert!(!is_kind("tcl-text", &text("plain")));
        assert!(is_kind("quote-text", &text("13'4\"")));
        assert!(!is_kind("quote-text", &text("13'4")));
        assert!(is_kind("thickness-0", "2 3 0 0 0 7 50 -1 20 0.000 0 0 -1 0 0 5"));
        assert!(!is_kind("thickness-0", "2 3 0 1 0 7 50 -1 20 0.000 0 0 -1 0 0 5"));
        assert!(!is_kind(
            "thickness-0",
            "4 0 0 50 -1 0 12 0.0000 4 135 405 1200 1200 x\\001"
        ));
    }

    #[test]
    fn accept_patterns() {
        let a = |lang: &str, figure: &str| Accept {
            lang: lang.into(),
            figure: figure.into(),
            bugs: "#1".into(),
            nums: vec!["#1".into()],
            order_only: false,
            when: Vec::new(),
            opts: None,
            rules: Vec::new(),
            line: 1,
            used: AtomicUsize::new(0),
        };
        assert!(a("svg", "old/x.fig").matches("svg", "old/x.fig"));
        assert!(!a("svg", "old/x.fig").matches("tikz", "old/x.fig"));
        assert!(a("*", "old/*").matches("tikz", "old/y.fig"));
        assert!(!a("*", "old/*").matches("tikz", "crates/y.fig"));

        // User colors not numbered 32, 33, … in file order (entry 80).
        assert!(has_renumbered_colors("0 49 #444444\n0 80 #73758c\n"));
        assert!(has_renumbered_colors("0 33 #444444\n"));
        assert!(!has_renumbered_colors("0 32 #444444\n0 33 #73758c\n2 1 0 1 33 7\n"));

        // opts=-X: only option-matrix runs whose first option is -X.
        let root = Path::new(".");
        let with_g = Accept {
            opts: Some("-g".into()),
            ..a("tk", "old/*")
        };
        assert!(with_g.holds(root, "tk", "old/x.fig", "-g red"));
        assert!(!with_g.holds(root, "tk", "old/x.fig", ""));
        assert!(!with_g.holds(root, "tk", "old/x.fig", "-G 1in"));
        assert!(a("tk", "old/*").holds(root, "tk", "old/x.fig", "-g red"));
    }

    #[test]
    fn one_figure_entry_with_an_unruled_number_explains_its_figure() {
        let rule = Rule {
            lang: "ge".into(),
            num: "#71".into(),
            kind: RuleKind::Tokens(vec!["C".into()]),
        };
        let entry = |lang: &str, figure: &str, nums: &[&str]| Accept {
            lang: lang.into(),
            figure: figure.into(),
            bugs: String::new(),
            nums: nums.iter().map(|n| n.to_string()).collect(),
            order_only: false,
            when: Vec::new(),
            opts: None,
            rules: vec![rule.clone()],
            line: 1,
            used: AtomicUsize::new(0),
        };
        // The #71 color differs and a text keeps its leading blank (#62, no ge rule).
        let pairs: Pairs = vec![(lines("p C1083162624\nt x"), lines("p C01\nt  x"))];
        assert!(entry("ge", "old/greenpig.fig", &["#62", "#71"]).explains("ge", &pairs));
        // With only ruled numbers, the rules must explain all of it.
        assert!(!entry("ge", "old/greenpig.fig", &["#71"]).explains("ge", &pairs));
        // A wildcard entry gains nothing from an unruled number.
        assert!(!entry("ge", "old/*", &["#62", "#71"]).explains("ge", &pairs));
    }
}
