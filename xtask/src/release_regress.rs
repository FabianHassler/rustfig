//! Release-check steps 2, 3 and 4 (plan P10): no regression against the previous release.
//!
//! The previous tag's `rustfig-cli` is built once from `git archive` of the tag into
//! `target/release-check/prev/<tag>` (source and target folder; kept for the next run).
//!
//! - Step 2, corpus sample: every figure of `plan/corpus-sample.txt` exported to EPS, PDF and PNG
//!   by both builds (`rustfig-cli convert`, File > Export's defaults, built-in fonts). Outputs
//!   that differ are drawn (PNG as is, PDF through `pdftoppm`, EPS through ghostscript's
//!   `pdfwrite` and `pdftoppm`, 50 dpi) and scored: the RMSE of the colors over the box holding
//!   the ink of either picture (0–1; another page size scores 1). A figure above [`TOLERANCE`]
//!   passes only when `tests/release-regress-accept.txt` names it with the reason: lines
//!   `LANG FIGURE reason`, LANG and FIGURE may be `*`, FIGURE may end in `*` (a prefix). Entries
//!   that match nothing are reported as stale; the file is emptied for each release.
//! - Step 3, fig2dev: fig2dev's own test suite (`apps/fig2dev/tests/fig2dev_suite.rs` in the
//!   fig2dev clone, whose code must be the revision RustFig pins) passes with no failure, and on
//!   the corpus sample as many SVG and `-L box` outputs are byte for byte C fig2dev's as with the
//!   previous tag, or more.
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
const LANGS: &[&str] = &["eps", "pdf", "png"];
/// Raster resolution for the comparison.
const DPI: &str = "50";

fn esc(s: &str) -> String {
    super::esc(s)
}

/// The previous tag's `rustfig-cli`, built once.
pub fn previous_build(root: &Path, tag: &str, mut cargo: Command) -> Result<PathBuf, String> {
    let base = root.join("target/release-check/prev").join(tag);
    let src = base.join("src");
    let target = base.join("target");
    let bin = target.join("release/rustfig-cli");
    if bin.is_file() {
        return Ok(bin);
    }
    println!("release-check: building rustfig-cli of {tag} (once)");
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
    let o = Command::new(bin)
        .arg("convert")
        .arg(fig)
        .arg(out)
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
        "pdf" | "eps" => {
            let pdf = if lang == "eps" {
                let pdf = file.with_extension("eps.pdf");
                let st = Command::new("gs")
                    .args([
                        "-q",
                        "-dSAFER",
                        "-dBATCH",
                        "-dNOPAUSE",
                        "-dEPSCrop",
                        "-sDEVICE=pdfwrite",
                    ])
                    .arg(format!("-sOutputFile={}", pdf.display()))
                    .arg(file)
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .status()
                    .map_err(|e| format!("gs: {e}"))?;
                if !st.success() {
                    return Err("gs could not read the EPS".into());
                }
                pdf
            } else {
                file.to_path_buf()
            };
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

/// The fig2dev clone's code is the revision Cargo.lock pins.
fn pinned_rev(root: &Path) -> Option<String> {
    let lock = std::fs::read_to_string(root.join("Cargo.lock")).ok()?;
    let i = lock.find("git+https://github.com/FabianHassler/fig2dev")?;
    let rest = &lock[i..];
    let hash = rest.split('#').nth(1)?.split('"').next()?;
    Some(hash.to_string())
}

fn same_byte_counts(c_bin: &Path, bin: &Path, figs: &[String], root: &Path, dir: &Path) -> (usize, usize) {
    let mut same = (0, 0);
    for (k, f) in figs.iter().enumerate() {
        for (j, lang) in ["svg", "box"].iter().enumerate() {
            let a = dir.join(format!("c{k}.{lang}"));
            let b = dir.join(format!("r{k}.{lang}"));
            let run = |prog: &Path, pre: &[&str], out: &Path| {
                Command::new(prog)
                    .args(pre)
                    .args(["-L", lang])
                    .arg(root.join(f))
                    .arg(out)
                    .env("FIG2DEV_BUILTIN_FONTS", "1")
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .status()
                    .is_ok_and(|s| s.success())
            };
            if run(c_bin, &[], &a) && run(bin, &["fig2dev"], &b) {
                let (x, y) = (
                    std::fs::read(&a).unwrap_or_default(),
                    std::fs::read(&b).unwrap_or_default(),
                );
                let strip = |v: &[u8]| -> Vec<String> {
                    String::from_utf8_lossy(v)
                        .lines()
                        .filter(|l| {
                            !(l.contains("Creator")
                                || l.contains("CreationDate")
                                || l.contains("fig2dev Version")
                                || l.contains("Produced by"))
                        })
                        .map(|l| {
                            l.replace(&a.to_string_lossy().to_string(), "OUT")
                                .replace(&b.to_string_lossy().to_string(), "OUT")
                        })
                        .collect()
                };
                if strip(&x) == strip(&y) {
                    if j == 0 {
                        same.0 += 1;
                    } else {
                        same.1 += 1;
                    }
                }
            }
        }
    }
    same
}

pub fn step3(
    root: &Path,
    out: &Path,
    mut cargo: Command,
    prev: &Path,
    cur: &Path,
    tag: &str,
) -> Result<(bool, String), String> {
    let mut ok = true;
    let mut h = String::new();
    let dir = std::env::var_os("FIG2DEV_DIR").map_or_else(|| root.join("../fig2dev"), PathBuf::from);
    let pin = pinned_rev(root).unwrap_or_default();
    let same_code = Command::new("git")
        .args(["diff", "--quiet", &pin, "--", "crates", "apps", "Cargo.toml"])
        .current_dir(&dir)
        .status()
        .is_ok_and(|s| s.success());
    if !same_code {
        ok = false;
        let _ = write!(
            h,
            "<p class=bad>The fig2dev clone {} is not the pinned revision {} (its code differs, or the revision is missing): the suite would test other code.</p>",
            esc(&dir.to_string_lossy()),
            esc(&pin)
        );
    } else {
        let report = dir.join("target/fig2dev-suite.txt");
        let _ = std::fs::remove_file(&report);
        let st = cargo
            .args([
                "test",
                "-q",
                "-p",
                "fig2dev-rs",
                "--test",
                "fig2dev_suite",
                "--",
                "--ignored",
            ])
            .env("FIG2DEV_SOURCES", root.join("old"))
            .current_dir(&dir)
            .stdout(Stdio::null())
            .status();
        let text = std::fs::read_to_string(&report).unwrap_or_default();
        let summary = text
            .lines()
            .find(|l| l.contains(" pass, "))
            .unwrap_or("no report")
            .to_string();
        let fails = summary
            .split(',')
            .find(|p| p.contains("fail"))
            .and_then(|p| p.split_whitespace().next())
            .and_then(|n| n.parse::<u32>().ok());
        let passed = st.is_ok_and(|s| s.success()) && fails == Some(0);
        ok &= passed;
        let _ = write!(
            h,
            "<p class={}>fig2dev's own suite ({}): {}</p>",
            if passed { "ok" } else { "bad" },
            esc(&pin.chars().take(9).collect::<String>()),
            esc(&summary)
        );
    }
    let c_bin = PathBuf::from(std::env::var("FIG2DEV_C").unwrap_or_else(|_| super::C_FIG2DEV.into()));
    let figs = sample(root);
    let work = out.join("byte-counts");
    let _ = std::fs::remove_dir_all(&work);
    std::fs::create_dir_all(&work).map_err(|e| e.to_string())?;
    let p = same_byte_counts(&c_bin, prev, &figs, root, &work);
    let c = same_byte_counts(&c_bin, cur, &figs, root, &work);
    let lower = c.0 < p.0 || c.1 < p.1;
    ok &= !lower && !figs.is_empty();
    let _ = write!(
        h,
        "<p class={}>Byte for byte C fig2dev's on {} sample figures: SVG {} ({} at {}), <code>-L box</code> {} ({}).</p>",
        if lower { "bad" } else { "ok" },
        figs.len(),
        c.0,
        p.0,
        esc(tag),
        c.1,
        p.1
    );
    Ok((ok, h))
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
    for f in &figs {
        let (a, b) = (bench_best(prev, f), bench_best(cur, f));
        let name = f
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        for (k, now) in &b {
            let Some(old) = a.get(k) else { continue };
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
    if figs.is_empty() {
        ok = false;
    }
    (ok, h)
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
