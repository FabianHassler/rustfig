//! Release-check steps 2, 3 and 4 (plan P10): no regression against the previous release.
//!
//! The previous tag's `rustfig-cli` is built once from `git archive` of the tag into
//! `target/release-check/prev/<tag>` (source and target folder; kept for the next run).
//!
//! - Step 2, corpus sample: every figure of `plan/corpus-sample.txt` exported to PDF and PNG
//!   by both builds (`rustfig-cli convert`, File > Export's defaults, built-in fonts). Outputs
//!   that differ are drawn (PNG as is, PDF through `pdftoppm`, 50 dpi) and scored: the RMSE of the colors over the box holding
//!   the ink of either picture (0–1; another page size scores 1). A figure above [`TOLERANCE`]
//!   passes only when `tests/release-regress-accept.txt` names it with the reason: lines
//!   `LANG FIGURE reason`, LANG and FIGURE may be `*`, FIGURE may end in `*` (a prefix). Entries
//!   that match nothing are reported as stale; the file is emptied for each release.
//! - Step 3, the export crates: the tests of fig2dev's crates (in the workspace since V25) pass.
//! - Step 4, speed: `rustfig-cli perf` within its budgets, and `rustfig-cli bench` on the figures
//!   of the speed comparison (`examples/`) within 10 % (plus 2 ms) of the previous tag, the best
//!   of three runs each.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;

/// Scores above this need an entry in the accept list.
pub const TOLERANCE: f64 = 0.01;
const ACCEPT: &str = "tests/release-regress-accept.txt";
const LANGS: &[&str] = &["pdf", "png"];
/// Raster resolution for the comparison.
const DPI: &str = "50";

fn esc(s: &str) -> String {
    super::esc(s)
}

/// The previous tag's `rustfig-cli`, built once.
pub fn previous_build(root: &Path, tag: &str, mut cargo: Command) -> Result<PathBuf, String> {
    let base = root.join("target/release-check/prev").join(tag);
    let target = base.join("target");
    let bin = target.join("release/rustfig-cli");
    if bin.is_file() {
        return Ok(bin);
    }
    println!("release-check: building rustfig-cli of {tag} (once)");
    let src = previous_source(root, tag)?;
    let st = cargo
        .args(["build", "--release", "--locked", "-p", "rustfig-cli"])
        .env("CARGO_TARGET_DIR", &target)
        .current_dir(&src)
        .status()
        .map_err(|e| e.to_string())?;
    if !st.success() || !bin.is_file() {
        return Err(format!("building rustfig-cli of {tag} failed"));
    }
    Ok(bin)
}

/// The previous tag's sources (`git archive`), unpacked once into `prev/<tag>/src`.
fn previous_source(root: &Path, tag: &str) -> Result<PathBuf, String> {
    let base = root.join("target/release-check/prev").join(tag);
    let src = base.join("src");
    let done = base.join("src.done");
    if done.is_file() && src.join("Cargo.toml").is_file() {
        return Ok(src);
    }
    let _ = std::fs::remove_dir_all(&src);
    std::fs::create_dir_all(&src).map_err(|e| format!("{}: {e}", src.display()))?;
    let archive = Command::new("git")
        .args(["archive", "--format=tar", tag])
        .current_dir(root)
        .stdout(Stdio::piped())
        .spawn()
        .map_err(|e| format!("git archive: {e}"))?;
    let out = archive.stdout.ok_or("git archive: no output")?;
    let st = Command::new("tar")
        .args(["-x", "-C"])
        .arg(&src)
        .stdin(out)
        .status()
        .map_err(|e| format!("tar: {e}"))?;
    if !st.success() {
        return Err(format!("git archive {tag} | tar -x failed"));
    }
    std::fs::write(&done, tag).map_err(|e| format!("{}: {e}", done.display()))?;
    Ok(src)
}

/// The program of step 13 that draws figures as the previous tag's canvas drew them, built once
/// against that tag's sources (its own workspace beside them, the tag's `Cargo.lock`):
/// `prev-canvas W H` reads lines `FIGURE<TAB>OUT.png` and writes each figure's
/// `thumbnail::canvas_rgba` (zoom 1, pixels per point 1) as an RGB PNG, or `OUT.err` with the
/// error.
pub fn previous_canvas(root: &Path, tag: &str, mut cargo: Command) -> Result<PathBuf, String> {
    let base = root.join("target/release-check/prev").join(tag);
    let dir = base.join("canvas");
    let target = base.join("target");
    let bin = target.join("release/prev-canvas");
    // The program's source is part of the key: a change here rebuilds it.
    let stamp = dir.join("built");
    let key = format!(
        "{:016x}",
        super::fnv(super::fnv(super::FNV, CANVAS_TOML.as_bytes()), CANVAS_MAIN.as_bytes())
    );
    if bin.is_file() && std::fs::read_to_string(&stamp).is_ok_and(|s| s == key) {
        return Ok(bin);
    }
    let src = previous_source(root, tag)?;
    println!("release-check: building the canvas drawing of {tag} (once)");
    std::fs::create_dir_all(dir.join("src")).map_err(|e| format!("{}: {e}", dir.display()))?;
    let w = |p: PathBuf, s: &[u8]| std::fs::write(&p, s).map_err(|e| format!("{}: {e}", p.display()));
    w(dir.join("Cargo.toml"), CANVAS_TOML.as_bytes())?;
    w(dir.join("src/main.rs"), CANVAS_MAIN.as_bytes())?;
    if !dir.join("Cargo.lock").is_file() {
        let lock = std::fs::read(src.join("Cargo.lock")).map_err(|e| format!("{tag}'s Cargo.lock: {e}"))?;
        w(dir.join("Cargo.lock"), &lock)?;
    }
    let st = cargo
        .args(["build", "--release"])
        .env("CARGO_TARGET_DIR", &target)
        .current_dir(&dir)
        .status()
        .map_err(|e| e.to_string())?;
    if !st.success() || !bin.is_file() {
        return Err(format!("building the canvas drawing of {tag} failed"));
    }
    w(stamp, key.as_bytes())?;
    Ok(bin)
}

const CANVAS_TOML: &str = r#"[package]
name = "prev-canvas"
version = "0.0.0"
edition = "2021"
publish = false

[workspace]

[dependencies]
rustfig-engine = { path = "../src/crates/engine" }
image = { version = "0.25", default-features = false, features = ["png"] }
"#;

const CANVAS_MAIN: &str = r#"//! Written by `cargo xtask release-check` (step 13): the canvas drawing of this tag.
use std::io::BufRead;
use std::sync::atomic::{AtomicUsize, Ordering};

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let num = |i: usize| a.get(i).and_then(|v| v.parse::<u32>().ok());
    let (Some(w), Some(h)) = (num(1), num(2)) else {
        eprintln!("usage: prev-canvas W H < lines FIGURE<TAB>OUT.png");
        std::process::exit(2);
    };
    let jobs: Vec<(String, String)> = std::io::stdin()
        .lock()
        .lines()
        .map_while(Result::ok)
        .filter_map(|l| l.split_once('\t').map(|(a, b)| (a.to_string(), b.to_string())))
        .collect();
    let next = AtomicUsize::new(0);
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get());
    std::thread::scope(|s| {
        for _ in 0..threads {
            s.spawn(|| {
                while let Some((fig, out)) = jobs.get(next.fetch_add(1, Ordering::Relaxed)) {
                    let r = rustfig_engine::thumbnail::canvas_rgba(std::path::Path::new(fig), w, h, 1.0).and_then(|rgba| {
                        let rgb: Vec<u8> = rgba.chunks_exact(4).flat_map(|p| [p[0], p[1], p[2]]).collect();
                        let img = image::RgbImage::from_raw(w, h, rgb).ok_or("image size")?;
                        let tmp = format!("{out}.part");
                        img.save_with_format(&tmp, image::ImageFormat::Png).map_err(|e| e.to_string())?;
                        std::fs::rename(&tmp, out).map_err(|e| e.to_string())
                    });
                    if let Err(e) = r {
                        let _ = std::fs::write(format!("{out}.err"), e);
                    }
                }
            });
        }
    });
}
"#;

// ---------------------------------------------------------------- step 2

/// The figures of the corpus sample that exist (repo-relative).
pub fn sample(root: &Path) -> Vec<String> {
    std::fs::read_to_string(root.join("plan/corpus-sample.txt"))
        .unwrap_or_default()
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#') && root.join(l).is_file())
        .map(str::to_string)
        .collect()
}

fn convert(bin: &Path, fig: &Path, out: &Path) -> Result<Vec<u8>, String> {
    let mut cmd = Command::new(bin);
    cmd.arg("convert").arg(fig).arg(out);
    // Bitmaps at one resolution on both builds: the default went from 150
    // to 300 dpi in 1.0 (V26). `--dpi` is the flag of 0.9, kept by 1.0.
    if out.extension().is_some_and(|e| e == "png") {
        cmd.args(["--dpi", "80"]);
    }
    let o = cmd
        .env("FIG2DEV_BUILTIN_FONTS", "1")
        .env("SOURCE_DATE_EPOCH", "0")
        .stdin(Stdio::null())
        .output()
        .map_err(|e| e.to_string())?;
    if !o.status.success() {
        return Err(String::from_utf8_lossy(&o.stderr)
            .lines()
            .next()
            .unwrap_or("failed")
            .to_string());
    }
    std::fs::read(out).map_err(|e| e.to_string())
}

/// An RGB picture: width, height, pixels.
type Rgb = (u32, u32, Vec<u8>);

/// The output drawn as pixels.
fn raster(lang: &str, file: &Path) -> Result<Rgb, String> {
    let png = match lang {
        "png" => file.to_path_buf(),
        "pdf" => {
            let pdf = file.to_path_buf();
            let stem = file.with_extension(format!("{lang}.r"));
            let st = Command::new("pdftoppm")
                .args(["-r", DPI, "-singlefile", "-png"])
                .arg(&pdf)
                .arg(&stem)
                .stderr(Stdio::null())
                .status()
                .map_err(|e| format!("pdftoppm: {e}"))?;
            if !st.success() {
                return Err("pdftoppm could not read the PDF".into());
            }
            stem.with_extension("r.png")
        }
        _ => return Err(format!("no raster for {lang}")),
    };
    let img = image::open(&png).map_err(|e| format!("{}: {e}", png.display()))?;
    // Bitmaps are compared at the size the comparison draws the others.
    let img = if lang == "png" {
        let (w, h) = (img.width(), img.height());
        let f = 50.0 / 80.0;
        img.resize_exact(
            ((w as f64 * f).round() as u32).max(1),
            ((h as f64 * f).round() as u32).max(1),
            image::imageops::FilterType::Triangle,
        )
    } else {
        img
    };
    let rgb = img.to_rgb8();
    Ok((rgb.width(), rgb.height(), rgb.into_raw()))
}

/// RMSE of the colors over the box holding the ink of either picture; another size scores 1.
pub fn score(a: &Rgb, b: &Rgb) -> f64 {
    if (a.0, a.1) != (b.0, b.1) {
        return 1.0;
    }
    let (w, h) = (a.0 as usize, a.1 as usize);
    let ink = |p: &[u8], i: usize| p.get(i * 3..i * 3 + 3).is_some_and(|c| c.iter().any(|&v| v < 250));
    let (mut x0, mut y0, mut x1, mut y1) = (w, h, 0, 0);
    for y in 0..h {
        for x in 0..w {
            let i = y * w + x;
            if ink(&a.2, i) || ink(&b.2, i) {
                x0 = x0.min(x);
                y0 = y0.min(y);
                x1 = x1.max(x + 1);
                y1 = y1.max(y + 1);
            }
        }
    }
    if x1 <= x0 || y1 <= y0 {
        return 0.0;
    }
    let mut sum = 0.0;
    let mut n = 0.0;
    for y in y0..y1 {
        for x in x0..x1 {
            let i = (y * w + x) * 3;
            for k in 0..3 {
                let d = (f64::from(a.2.get(i + k).copied().unwrap_or(255))
                    - f64::from(b.2.get(i + k).copied().unwrap_or(255)))
                    / 255.0;
                sum += d * d;
                n += 1.0;
            }
        }
    }
    if n > 0.0 {
        (sum / n).sqrt()
    } else {
        0.0
    }
}

/// An entry of the accept list.
#[derive(Debug)]
pub struct Accept {
    lang: String,
    figure: String,
    reason: String,
    used: std::sync::atomic::AtomicBool,
}

pub fn read_accepts(text: &str) -> Result<Vec<Accept>, String> {
    let mut v = Vec::new();
    for (i, l) in text.lines().enumerate() {
        let l = l.trim();
        if l.is_empty() || l.starts_with('#') {
            continue;
        }
        let mut parts = l.splitn(3, char::is_whitespace);
        let (Some(lang), Some(figure), Some(reason)) = (parts.next(), parts.next(), parts.next()) else {
            return Err(format!("{ACCEPT}:{}: needs LANG FIGURE reason", i + 1));
        };
        v.push(Accept {
            lang: lang.into(),
            figure: figure.into(),
            reason: reason.trim().into(),
            used: false.into(),
        });
    }
    Ok(v)
}

fn accepted<'a>(acc: &'a [Accept], lang: &str, fig: &str) -> Option<&'a Accept> {
    let a = acc.iter().find(|a| {
        (a.lang == "*" || a.lang == lang)
            && (a.figure == "*" || a.figure == fig || a.figure.strip_suffix('*').is_some_and(|p| fig.starts_with(p)))
    })?;
    a.used.store(true, Ordering::Relaxed);
    Some(a)
}

struct Row {
    lang: &'static str,
    fig: String,
    score: f64,
    problem: Option<String>,
    /// Both builds fail (no regression, but listed).
    both_fail: Option<String>,
}

pub fn step2(root: &Path, out: &Path, prev: &Path, cur: &Path, tag: &str) -> Result<(bool, String), String> {
    let figs = sample(root);
    let acc = read_accepts(&std::fs::read_to_string(root.join(ACCEPT)).unwrap_or_default())?;
    let work = out.join("corpus-regress");
    let _ = std::fs::remove_dir_all(&work);
    std::fs::create_dir_all(&work).map_err(|e| e.to_string())?;
    let jobs: Vec<(&'static str, &String)> = figs.iter().flat_map(|f| LANGS.iter().map(move |l| (*l, f))).collect();
    let next = AtomicUsize::new(0);
    let rows = Mutex::new(Vec::new());
    let threads = std::thread::available_parallelism().map_or(4, std::num::NonZero::get);
    std::thread::scope(|s| {
        for _ in 0..threads {
            s.spawn(|| loop {
                let i = next.fetch_add(1, Ordering::Relaxed);
                let Some(&(lang, fig)) = jobs.get(i) else { break };
                let d = work.join(format!("{i}"));
                let _ = std::fs::create_dir_all(&d);
                let (pa, ca) = (d.join(format!("prev.{lang}")), d.join(format!("cur.{lang}")));
                let path = root.join(fig);
                let mut row = Row {
                    lang,
                    fig: fig.clone(),
                    score: 0.0,
                    problem: None,
                    both_fail: None,
                };
                match (convert(prev, &path, &pa), convert(cur, &path, &ca)) {
                    (Err(_), Err(e)) => row.both_fail = Some(e),
                    (_, Err(e)) => row.problem = Some(format!("the new build fails: {e}")),
                    (Err(_), Ok(_)) => {} // the old one failed: no regression
                    (Ok(a), Ok(b)) if a == b => {}
                    (Ok(_), Ok(_)) => match (raster(lang, &pa), raster(lang, &ca)) {
                        (Ok(x), Ok(y)) => row.score = score(&x, &y),
                        (_, Err(e)) => row.problem = Some(format!("the new output cannot be drawn: {e}")),
                        (Err(_), Ok(_)) => {}
                    },
                }
                if row.problem.is_none() && row.score <= TOLERANCE {
                    let _ = std::fs::remove_dir_all(&d);
                }
                if let Ok(mut r) = rows.lock() {
                    r.push(row);
                }
            });
        }
    });
    let mut rows = rows.into_inner().unwrap_or_default();
    rows.sort_by(|a, b| b.score.total_cmp(&a.score).then(a.fig.cmp(&b.fig)));
    let mut ok = true;
    let mut bad = String::new();
    let mut listed = String::new();
    let mut changed = 0;
    let mut both = String::new();
    for r in &rows {
        if let Some(e) = &r.both_fail {
            let _ = write!(both, "<li>{} {}: {}</li>", r.lang, esc(&r.fig), esc(e));
        }
        if r.problem.is_none() && r.score <= TOLERANCE {
            continue;
        }
        changed += 1;
        let what = r.problem.clone().unwrap_or_else(|| format!("score {:.4}", r.score));
        if let (None, Some(a)) = (&r.problem, accepted(&acc, r.lang, &r.fig)) {
            let _ = write!(
                listed,
                "<li>{} {}: {} ({})</li>",
                r.lang,
                esc(&r.fig),
                esc(&what),
                esc(&a.reason)
            );
        } else {
            ok = false;
            let _ = write!(bad, "<li class=bad>{} {}: {}</li>", r.lang, esc(&r.fig), esc(&what));
        }
    }
    let stale: Vec<String> = acc
        .iter()
        .filter(|a| !a.used.load(Ordering::Relaxed))
        .map(|a| format!("{} {}", a.lang, a.figure))
        .collect();
    let mut h = format!(
        "<p>{} figures × {} languages against {}: {} changed beyond {TOLERANCE} (or failing), {} stale accept entries. Changed outputs are kept in <code>target/release-check/corpus-regress</code>.</p>",
        figs.len(),
        LANGS.len(),
        esc(tag),
        changed,
        stale.len()
    );
    if !bad.is_empty() {
        let _ = write!(h, "<p class=bad>Not in <code>{ACCEPT}</code>:</p><ul>{bad}</ul>");
    }
    if !listed.is_empty() {
        let _ = write!(h, "<p>Accepted:</p><ul>{listed}</ul>");
    }
    if !both.is_empty() {
        let _ = write!(h, "<p>Failing in both builds (no regression):</p><ul>{both}</ul>");
    }
    if !stale.is_empty() {
        let _ = write!(h, "<p>Stale entries: {}</p>", esc(&stale.join(", ")));
    }
    if figs.is_empty() {
        ok = false;
        h.push_str("<p class=bad>No figures: plan/corpus-sample.txt or old/ missing.</p>");
    }
    Ok((ok, h))
}

// ---------------------------------------------------------------- step 3

pub fn step3(root: &Path, mut cargo: Command) -> (bool, String) {
    // fig2dev's crates are in the workspace since V25: their own tests.
    let st = cargo
        .args(["test", "-q", "-p", "rustfig-export", "-p", "rustfig-base"])
        .current_dir(root)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
    let passed = st.is_ok_and(|s| s.success());
    let h = format!(
        "<p class={}>The export crates' tests (<code>cargo test -p rustfig-export -p rustfig-base</code>): {}</p>",
        if passed { "ok" } else { "bad" },
        if passed { "pass" } else { "failed" }
    );
    (passed, h)
}

// ---------------------------------------------------------------- step 4

/// `rustfig-cli bench FILE`'s numbers by name (the open line and the table's rows).
pub fn bench_numbers(text: &str) -> BTreeMap<String, f64> {
    let mut m = BTreeMap::new();
    for l in text.lines() {
        if let Some(rest) = l.strip_prefix("open:") {
            if let Some(v) = rest.split_whitespace().next().and_then(|v| v.parse().ok()) {
                m.insert("open".to_string(), v);
            }
            continue;
        }
        let words: Vec<&str> = l.split_whitespace().collect();
        // NAME... MS BUDGET STATUS
        if words.len() >= 4 {
            let n = words.len();
            if let (Ok(ms), Ok(_)) = (words[n - 3].parse::<f64>(), words[n - 2].parse::<f64>()) {
                m.insert(words[..n - 3].join(" "), ms);
            }
        }
    }
    m
}

fn bench_best(bin: &Path, fig: &Path) -> BTreeMap<String, f64> {
    let mut best: BTreeMap<String, f64> = BTreeMap::new();
    for _ in 0..3 {
        let Ok(o) = Command::new(bin)
            .arg("bench")
            .arg(fig)
            .env("FIG2DEV_BUILTIN_FONTS", "1")
            .output()
        else {
            continue;
        };
        for (k, v) in bench_numbers(&String::from_utf8_lossy(&o.stdout)) {
            let e = best.entry(k).or_insert(v);
            *e = e.min(v);
        }
    }
    best
}

/// The figures of the speed comparison that exist.
fn speed_figures(root: &Path) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = ["carnot", "feynman", "fourier"]
        .iter()
        .map(|f| root.join(format!("examples/gallery/{f}.fig")))
        .collect();
    for p in [
        "pines/pines.fig.gz",
        "snowy/snowy.fig.gz",
        "wenig/wenig.fig.gz",
        "gosper-curve/gosper-curve.fig.gz",
        "penrose-tiling/penrose-tiling.fig.gz",
        "apollonian-gasket/apollonian-gasket.fig.gz",
        "blankmap/blankmap.fig.gz",
        "ne-coast/ne-coastline-10m.fig.gz",
        "ne-countries/ne-countries-10m.fig.gz",
        "greece/greece.fig.gz",
        "clifford-attractor/clifford-attractor.fig.gz",
        "cube8/cube8.fig.gz",
    ] {
        v.push(root.join("examples").join(p));
    }
    v.retain(|p| p.is_file());
    v
}

pub fn step4(root: &Path, prev: &Path, cur: &Path, tag: &str) -> (bool, String) {
    let mut ok = true;
    let mut h = String::new();
    let perf = Command::new(cur).arg("perf").output();
    let perf_text = perf
        .as_ref()
        .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
        .unwrap_or_default();
    let over: Vec<&str> = perf_text
        .lines()
        .filter(|l| l.contains("OVER") || l.ends_with(" over") || l.contains("FAIL"))
        .collect();
    let perf_ok = perf.is_ok_and(|o| o.status.success()) && over.is_empty();
    ok &= perf_ok;
    let _ = write!(
        h,
        "<p class={}>rustfig-cli perf: {}</p><pre>{}</pre>",
        if perf_ok { "ok" } else { "bad" },
        if perf_ok {
            "every measurement within its budget"
        } else {
            "over budget"
        },
        esc(&perf_text)
    );
    let figs = speed_figures(root);
    h.push_str("<table><tr><th>figure</th><th>measurement</th><th>");
    let _ = write!(h, "{}</th><th>now</th></tr>", esc(tag));
    let mut slower = 0;
    let mut ratios: Vec<(f64, String)> = Vec::new();
    for f in &figs {
        let (a, b) = (bench_best(prev, f), bench_best(cur, f));
        let name = f
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        for (k, now) in &b {
            let Some(old) = a.get(k) else { continue };
            if *old >= RATIO_MIN_MS {
                ratios.push((now / old, format!("{name}: {k}")));
            }
            if *now > old * 1.10 + 2.0 {
                slower += 1;
                let _ = write!(
                    h,
                    "<tr class=bad><td>{}</td><td>{}</td><td>{old:.1} ms</td><td>{now:.1} ms</td></tr>",
                    esc(&name),
                    esc(k)
                );
            }
        }
    }
    h.push_str("</table>");
    if slower > 0 {
        ok = false;
    }
    let _ = write!(
        h,
        "<p>{} figures benched, best of three; {slower} measurements more than 10 % (and 2 ms) slower than {}.</p>",
        figs.len(),
        esc(tag)
    );
    if let Some(s) = ratio_summary(&ratios) {
        let _ = write!(
            h,
            "<p>Time now ÷ {tag}, over {} measurements of at least {RATIO_MIN_MS} ms in {tag}: median {:.2}; fastest {:.2} ({}), slowest {:.2} ({}).</p>",
            s.count,
            s.median,
            s.fastest.0,
            esc(&s.fastest.1),
            s.slowest.0,
            esc(&s.slowest.1),
            tag = esc(tag)
        );
        println!(
            "release-check: step 4: now/{tag} median {:.2} over {} measurements (fastest {:.2} {}, slowest {:.2} {})",
            s.median, s.count, s.fastest.0, s.fastest.1, s.slowest.0, s.slowest.1
        );
    }
    if figs.is_empty() {
        ok = false;
    }
    (ok, h)
}

/// Measurements shorter than this in the previous tag are left out of the
/// ratios: timer noise is most of them.
const RATIO_MIN_MS: f64 = 1.0;

struct RatioSummary {
    count: usize,
    median: f64,
    fastest: (f64, String),
    slowest: (f64, String),
}

/// The median, smallest and largest of the time ratios (now ÷ before).
fn ratio_summary(ratios: &[(f64, String)]) -> Option<RatioSummary> {
    let mut v: Vec<&(f64, String)> = ratios.iter().filter(|(r, _)| r.is_finite()).collect();
    v.sort_by(|a, b| a.0.total_cmp(&b.0));
    let (first, last) = (v.first()?, v.last()?);
    let n = v.len();
    let mid = |i: usize| v.get(i).map_or(f64::NAN, |r| r.0);
    let median = if n % 2 == 1 {
        mid(n / 2)
    } else {
        (mid(n / 2 - 1) + mid(n / 2)) / 2.0
    };
    Some(RatioSummary {
        count: n,
        median,
        fastest: (*first).clone(),
        slowest: (*last).clone(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bench_lines_are_read() {
        let m = bench_numbers("open: 14.6 ms, 2423 objects\nmeasurement                          ms     budget  status\nscene build                         3.5        400  ok\nhit test (per click)                2.9         20  ok\n");
        assert_eq!(m.get("open"), Some(&14.6));
        assert_eq!(m.get("scene build"), Some(&3.5));
        assert_eq!(m.get("hit test (per click)"), Some(&2.9));
        assert!(!m.contains_key("measurement"));
    }

    #[test]
    fn ratios_summed_up() {
        let r = |v: f64, n: &str| (v, n.to_string());
        assert!(ratio_summary(&[]).is_none());
        let s = ratio_summary(&[r(1.2, "b"), r(0.5, "a"), r(f64::NAN, "x"), r(0.9, "c")]).unwrap();
        assert_eq!((s.count, s.median), (3, 0.9));
        assert_eq!(s.fastest, r(0.5, "a"));
        assert_eq!(s.slowest, r(1.2, "b"));
        let s = ratio_summary(&[r(1.0, "a"), r(2.0, "b")]).unwrap();
        assert!((s.median - 1.5).abs() < 1e-12);
    }

    #[test]
    fn scores() {
        let white = (4, 4, vec![255; 48]);
        let mut dot = white.clone();
        dot.2[0] = 0;
        assert!(score(&white, &white) == 0.0);
        assert!(score(&dot, &dot) == 0.0);
        assert!(
            score(&white, &dot) > 0.5,
            "one pixel of ink against none: the box is that pixel"
        );
        assert!((score(&white, &(5, 4, vec![255; 60])) - 1.0).abs() < 1e-9);
    }

    #[test]
    fn accept_entries_match() {
        let acc = read_accepts("# c\npdf old/x/* arrowheads as C\n* a.fig text\n").unwrap();
        assert!(accepted(&acc, "pdf", "old/x/y.fig").is_some());
        assert!(accepted(&acc, "eps", "old/x/y.fig").is_none());
        assert!(accepted(&acc, "png", "a.fig").is_some());
        assert!(read_accepts("pdf only").is_err());
    }
}
