//! Release-check step 13: RustFig 1.0 draws the corpus as RustFig 0.9 drew it (V11). Every figure
//! of the corpus (xfig's own figures under `old/xfig-3.2.9a` and the bundled `libraries`, each
//! content once) is drawn by the canvas of the previous tag and of this tree, and the two are
//! compared. (Before 1.0 the step compared with xfig 3.2.9a's canvas; the 0.9 branch keeps that.)
//!
//! Both sides are the canvas drawing made headless (`rustfig_engine::thumbnail::canvas_rgba`: the
//! same scene and rasterizer as the canvas). The previous tag's comes from a small program built
//! once against that tag's sources (`release_regress::previous_canvas`), drawn again on every run
//! into `target/release-check/prev-canvas` (the drawing depends on the fonts the process finds). They are scored as the
//! xfig comparison scored them ([`score`]: the RMSE of the colors, 0–1, averaged over cells,
//! over the box that holds the ink of either image). A figure above [`CUTOFF`] passes only when
//! `tests/canvas-accept.txt` names it with causes that `docs/xfig-compare.md` explains (section
//! "Canvas changes since 0.9", ids `N1`, `N2`, …): lines `FIGURE CAUSE[,CAUSE…] [note]`, FIGURE
//! repo-relative, ending in `*` for a prefix. Then [`APP_FIGURES`] figures are opened in the
//! release app to show that the headless drawing is the app's.
//!
//! Environment: `RELEASE_CHECK_FILTER` (substring of the figure paths), `RELEASE_CHECK_CUTOFF`
//! (overrides [`CUTOFF`] for a trial run), `RELEASE_CHECK_NO_APP` (no app check; a trial run).

use std::collections::BTreeSet;
use std::fmt::Write as _;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Instant;

use super::xfig::{diff_image, ink_box, rmse_in, score, CANVAS_H, CANVAS_W};
use crate::xfig_compare::sleep_ms;

/// Scores above this need an entry in the accept list: both sides are RustFig's own drawing, so
/// anything beyond antialiasing noise is a change.
pub const CUTOFF: f64 = 0.005;
/// Longest wait for the app's canvas to settle.
const WAIT: std::time::Duration = std::time::Duration::from_secs(30);
/// Most figures whose images go into the report.
const MAX_SHOTS: usize = 400;
const ACCEPT: &str = "tests/canvas-accept.txt";
const CAUSES_DOC: &str = "docs/xfig-compare.md";
const CAUSES_SECTION: &str = "Canvas changes since 0.9";

/// The figures of step 13, repo-relative, each content once.
fn figures(root: &Path) -> Result<Vec<String>, String> {
    let mut v = Vec::new();
    for dir in ["old/xfig-3.2.9a", "libraries"] {
        super::figures_in(root, &root.join(dir), &mut v)?;
    }
    if let Ok(f) = std::env::var("RELEASE_CHECK_FILTER") {
        v.retain(|p| p.contains(&f));
    }
    let mut seen = std::collections::HashSet::new();
    v.retain(|p| std::fs::read(root.join(p)).is_ok_and(|b| seen.insert(super::fnv(super::FNV, &b))));
    v.sort();
    if v.is_empty() {
        return Err("step 13 found no figures (check RELEASE_CHECK_FILTER)".into());
    }
    Ok(v)
}

// ---------------------------------------------------------------- accept list

struct Accept {
    line: usize,
    figure: String,
    causes: Vec<String>,
    used: AtomicUsize,
}

impl Accept {
    fn matches(&self, fig: &str) -> bool {
        match self.figure.strip_suffix('*') {
            Some(prefix) => fig.starts_with(prefix),
            None => fig == self.figure,
        }
    }
}

fn read_accepts(path: &Path) -> Result<Vec<Accept>, String> {
    let text = std::fs::read_to_string(path).unwrap_or_default();
    let mut v = Vec::new();
    for (n, l) in text.lines().enumerate() {
        let l = l.trim();
        if l.is_empty() || l.starts_with('#') {
            continue;
        }
        let mut it = l.split_whitespace();
        let (Some(figure), Some(causes)) = (it.next(), it.next()) else {
            return Err(format!("{}:{}: FIGURE CAUSES expected", path.display(), n + 1));
        };
        v.push(Accept {
            line: n + 1,
            figure: figure.to_string(),
            causes: causes.split(',').map(str::to_string).collect(),
            used: AtomicUsize::new(0),
        });
    }
    Ok(v)
}

/// The cause ids the doc's section [`CAUSES_SECTION`] defines: table rows `| N1 | …`.
fn read_causes(path: &Path) -> BTreeSet<String> {
    let text = std::fs::read_to_string(path).unwrap_or_default();
    let mut on = false;
    let mut v = BTreeSet::new();
    for l in text.lines() {
        if l.starts_with("## ") {
            on = l.contains(CAUSES_SECTION);
            continue;
        }
        if on {
            if let Some(id) = l.strip_prefix("| ").and_then(|r| r.split(" |").next()) {
                let id = id.trim();
                if id.starts_with('N')
                    && id
                        .get(1..)
                        .is_some_and(|d| !d.is_empty() && d.chars().all(|c| c.is_ascii_digit()))
                {
                    v.insert(id.to_string());
                }
            }
        }
    }
    v
}

// ---------------------------------------------------------------- the release app

/// Figures also opened in the release app, to show that the headless drawing is the app's.
const APP_FIGURES: usize = 50;
/// Highest score allowed between the app's canvas and the headless drawing.
pub const APP_CUTOFF: f64 = 0.01;
/// The canvas's axis lines (xfig's "Draw axis lines"): made white in the app's screenshot.
const APP_AXES: [u8; 3] = [255, 192, 203];

fn near(p: [u8; 3], q: [u8; 3], tol: u8) -> bool {
    p.iter().zip(q).all(|(a, b)| a.abs_diff(b) <= tol)
}

/// The app's canvas (screenshot cut to `rect`, pixels) once two screenshots agree.
fn app_canvas(rf: &mut crate::xfig_compare::Rf, png: &Path) -> Result<(u32, u32, f64, Vec<u8>), String> {
    let t = Instant::now();
    let mut last: Option<Vec<u8>> = None;
    loop {
        sleep_ms(500);
        rf.layout()?;
        rf.shot(png)?;
        let img = image::open(png)
            .map_err(|e| format!("{}: {e}", png.display()))?
            .to_rgb8();
        let ppp = f64::from(img.width()) / f64::from(crate::xfig_compare::WIN_W);
        let (x, y) = ((rf.canvas.0 * ppp).round() as u32, (rf.canvas.1 * ppp).round() as u32);
        // The canvas as the app lays it out: a screen shorter than the window asked for
        // shrinks it below xfig's.
        let cw = (rf.canvas_end.0 - rf.canvas.0).clamp(0.0, f64::from(CANVAS_W));
        let ch = (rf.canvas_end.1 - rf.canvas.1).clamp(0.0, f64::from(CANVAS_H));
        let w = ((cw * ppp) as u32).min(img.width().saturating_sub(x));
        let h = ((ch * ppp) as u32).min(img.height().saturating_sub(y));
        if w == 0 || h == 0 {
            return Err("no canvas in the screenshot".into());
        }
        let crop = image::imageops::crop_imm(&img, x, y, w, h).to_image().into_raw();
        if last.as_ref() == Some(&crop) {
            return Ok((w, h, ppp, crop));
        }
        if t.elapsed() > WAIT {
            return Err("the canvas did not settle".into());
        }
        last = Some(crop);
    }
}

/// Points along the canvas's edges left out of both images: the app's frame covers the
/// outermost pixels, and the app lightens strokes in the last few rows above its bottom edge.
const APP_BAND: f64 = 8.0;
/// The smallest box [`app_score`] looks at, in points (one inch at 80 points per inch): a
/// drawing of a few points is not judged by its antialiased edge alone.
const APP_MIN_BOX: f64 = 80.0;

/// The RMSE (0–1) of the app's canvas against the headless drawing (RGB, `w` x `h`, `ppp`
/// pixels per point) over the box holding the ink of either, padded by 3 points and grown to
/// [`APP_MIN_BOX`]; a band of [`APP_BAND`] along the edges is first made white in both.
fn app_score(app: &mut [u8], headless: &mut [u8], w: usize, h: usize, ppp: f64) -> f64 {
    let band = (APP_BAND * ppp).ceil() as usize;
    for (i, (a, b)) in app
        .as_chunks_mut::<3>()
        .0
        .iter_mut()
        .zip(headless.as_chunks_mut::<3>().0.iter_mut())
        .enumerate()
    {
        let (x, y) = (i % w.max(1), i / w.max(1));
        if x < band || y < band || x + band >= w || y + band >= h {
            *a = [255, 255, 255];
            *b = [255, 255, 255];
        }
    }
    // The ink of either: a blank headless drawing against the app's figure fails.
    let Some((x0, y0, x1, y1)) = ink_box(&[headless, app], w, h) else {
        return 0.0;
    };
    let pad = (3.0 * ppp) as usize;
    let min = ((APP_MIN_BOX * ppp) as usize).max(1);
    let grow = |lo: usize, hi: usize, max: usize| {
        let (lo, hi) = (lo.saturating_sub(pad), (hi + pad).min(max));
        let need = min.saturating_sub(hi - lo);
        let lo = lo.saturating_sub(need / 2);
        let hi = (lo + (hi - lo).max(min)).min(max);
        (hi.saturating_sub(min).min(lo), hi)
    };
    let (x0, x1) = grow(x0, x1, w);
    let (y0, y1) = grow(y0, y1, h);
    rmse_in(app, headless, w, (x0, y0, x1, y1))
}

/// Opens [`APP_FIGURES`] figures, spread over the corpus, in the release app and compares its
/// canvas with `canvas_rgba` at the screen's pixels per point, over the drawing's box (the app
/// draws the page, its gray surround and the axis lines, which become white first). Rows:
/// figure, score, problem.
fn app_check(
    root: &Path,
    out: &Path,
    figs: &[String],
    mut cargo: Command,
) -> Result<Vec<(String, f64, String)>, String> {
    cargo.args(["build", "--release", "-p", "rustfig"]).current_dir(root);
    if !cargo.status().map_err(|e| e.to_string())?.success() {
        return Err("building rustfig failed".into());
    }
    let target = std::env::var_os("CARGO_TARGET_DIR").map_or_else(|| root.join("target"), PathBuf::from);
    let bin = target.join("release/rustfig");
    let port: u16 = std::env::var("RELEASE_CHECK_PORT")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(8041);
    let work = out.join("step13-app");
    let _ = std::fs::remove_dir_all(&work);
    let n = figs.len().min(APP_FIGURES);
    let picks = (0..n).filter_map(|i| figs.get(i * figs.len() / n.max(1)));
    let mut rows = Vec::new();
    for (i, rel) in picks.enumerate() {
        let dir = work.join(format!("{i:02}"));
        let settings = dir.join("settings");
        std::fs::create_dir_all(&settings).map_err(|e| e.to_string())?;
        // TeX off: the headless drawing shows LaTeX texts as their source. No page border:
        // the headless drawing has none (nor has xfig).
        std::fs::write(
            settings.join("settings.toml"),
            "[xfig]\nshowpageborder = false\n\n[rustfig]\nlatex_preview = false\n",
        )
        .map_err(|e| e.to_string())?;
        let path = root.join(rel);
        let r = (|| -> Result<f64, String> {
            let mut rf = crate::xfig_compare::Rf::start_with(&bin, port, &dir, &path, false)?;
            let (w, h, ppp, mut app) = app_canvas(&mut rf, &dir.join("shot.png"))?;
            drop(rf);
            let mut headless: Vec<u8> = rustfig_engine::thumbnail::canvas_rgba(&path, w, h, ppp)?
                .as_chunks::<4>()
                .0
                .iter()
                .flat_map(|&[r, g, b, _]| [r, g, b])
                .collect();
            let (wu, hu) = (w as usize, h as usize);
            // The surround's color: the app's bottom-right pixel where the drawing has none.
            let corner = app
                .as_chunks::<3>()
                .0
                .last()
                .copied()
                .filter(|_| headless.as_chunks::<3>().0.last() == Some(&[255, 255, 255]));
            for p in app.as_chunks_mut::<3>().0 {
                if near(*p, APP_AXES, 3) || corner.is_some_and(|c| near(*p, c, 3)) {
                    *p = [255, 255, 255];
                }
            }
            let s = app_score(&mut app, &mut headless, wu, hu, ppp);
            // Kept for the report: what the app showed (surround made white) and the headless drawing.
            for (name, img) in [("app.png", &app), ("headless.png", &headless)] {
                if let Some(im) = image::RgbImage::from_raw(w, h, img.clone()) {
                    let _ = im.save(dir.join(name));
                }
            }
            Ok(s)
        })();
        match r {
            Ok(s) => rows.push((rel.clone(), s, String::new())),
            Err(e) => rows.push((rel.clone(), 1.0, e)),
        }
    }
    Ok(rows)
}

// ---------------------------------------------------------------- the step

struct Row {
    fig: String,
    score: f64,
    problem: Option<String>,
    accepted: Option<String>,
    images: Option<(Vec<u8>, Vec<u8>)>,
}

/// The previous tag's canvas drawing of every figure not yet in `cache` (one PNG per figure
/// content, or the error beside it).
fn draw_missing(root: &Path, figs: &[String], prev: &Path, cache: &Path) -> Result<(), String> {
    let mut list = String::new();
    let mut n = 0;
    for f in figs {
        let Ok(bytes) = std::fs::read(root.join(f)) else {
            continue;
        };
        let png = cache.join(cache_name(&bytes));
        if png.is_file() || png.with_extension("png.err").is_file() {
            continue;
        }
        let _ = writeln!(list, "{}\t{}", root.join(f).display(), png.display());
        n += 1;
    }
    if n == 0 {
        return Ok(());
    }
    println!("release-check: step 13: the previous tag draws {n} figures");
    let mut child = Command::new(prev)
        .args([CANVAS_W.to_string(), CANVAS_H.to_string()])
        .stdin(Stdio::piped())
        .spawn()
        .map_err(|e| format!("{}: {e}", prev.display()))?;
    child
        .stdin
        .take()
        .ok_or("no stdin")?
        .write_all(list.as_bytes())
        .map_err(|e| e.to_string())?;
    let st = child.wait().map_err(|e| e.to_string())?;
    if st.success() {
        Ok(())
    } else {
        Err(format!("{} failed: {st}", prev.display()))
    }
}

fn cache_name(fig: &[u8]) -> String {
    format!("{:016x}.png", super::fnv(super::FNV, fig))
}

/// `prev`: the previous tag's canvas drawing ([`super::regress::previous_canvas`]).
pub fn step(root: &Path, out: &Path, prev: &Path, tag: &str, cargo: Command) -> Result<(bool, String), String> {
    let cutoff = std::env::var("RELEASE_CHECK_CUTOFF")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(CUTOFF);
    // Drawn again on every run, never kept: the drawing depends on the fonts the process
    // finds (a sandboxed run sees no system fonts), so a kept drawing could compare another
    // environment's.
    let cache = out.join("prev-canvas");
    let _ = std::fs::remove_dir_all(&cache);
    std::fs::create_dir_all(&cache).map_err(|e| format!("{}: {e}", cache.display()))?;
    let figs = figures(root)?;
    draw_missing(root, &figs, prev, &cache)?;
    let accepts = read_accepts(&root.join(ACCEPT))?;
    let causes = read_causes(&root.join(CAUSES_DOC));
    let unknown: Vec<String> = accepts
        .iter()
        .flat_map(|a| {
            a.causes
                .iter()
                .filter(|c| !causes.contains(*c))
                .map(move |c| format!("line {}: {c}", a.line))
        })
        .collect();

    println!("release-check: step 13: comparing {} figures", figs.len());
    let compare = |rel: &String| -> Row {
        let mut row = Row {
            fig: rel.clone(),
            score: 1.0,
            problem: None,
            accepted: None,
            images: None,
        };
        let path = root.join(rel);
        let bytes = match std::fs::read(&path) {
            Ok(b) => b,
            Err(e) => {
                row.problem = Some(format!("read: {e}"));
                return row;
            }
        };
        let png = cache.join(cache_name(&bytes));
        let prev_img = image::open(&png)
            .map_err(|e| std::fs::read_to_string(png.with_extension("png.err")).unwrap_or_else(|_| e.to_string()))
            .map(|i| i.to_rgb8())
            .and_then(|i| {
                (i.dimensions() == (CANVAS_W, CANVAS_H))
                    .then(|| i.into_raw())
                    .ok_or_else(|| "another size".to_string())
            });
        let rf_img = rustfig_engine::thumbnail::canvas_rgba(&path, CANVAS_W, CANVAS_H, 1.0).map(|rgba| {
            rgba.as_chunks::<4>()
                .0
                .iter()
                .flat_map(|&[r, g, b, _]| [r, g, b])
                .collect::<Vec<u8>>()
        });
        match (prev_img, rf_img) {
            // Neither draws it (a figure both refuse): the same.
            (Err(_), Err(_)) => row.score = 0.0,
            (Err(e), Ok(_)) => row.problem = Some(format!("{tag}: {e}")),
            (Ok(_), Err(e)) => row.problem = Some(format!("RustFig: {e}")),
            (Ok(a), Ok(b)) => {
                row.score = score(&a, &b);
                if row.score > cutoff {
                    row.images = Some((a, b));
                }
            }
        }
        row
    };
    let jobs = std::thread::available_parallelism().map_or(4, std::num::NonZero::get);
    let next = AtomicUsize::new(0);
    let mut rows: Vec<Row> = std::thread::scope(|s| {
        let workers: Vec<_> = (0..jobs)
            .map(|_| {
                s.spawn(|| {
                    let mut mine = Vec::new();
                    while let Some(rel) = figs.get(next.fetch_add(1, Ordering::Relaxed)) {
                        mine.push(compare(rel));
                    }
                    mine
                })
            })
            .collect();
        workers.into_iter().flat_map(|w| w.join().unwrap_or_default()).collect()
    });
    if rows.len() != figs.len() {
        return Err(format!("step 13: compared {} of {} figures", rows.len(), figs.len()));
    }
    for row in &mut rows {
        // A failure (one side draws, the other refuses) is never an explained difference.
        if row.score > cutoff && row.problem.is_none() {
            if let Some(a) = accepts.iter().find(|a| a.matches(&row.fig)) {
                a.used.fetch_add(1, Ordering::Relaxed);
                row.accepted = Some(a.causes.join(","));
            }
        }
    }
    rows.sort_by(|a, b| b.score.total_cmp(&a.score));

    let shots = out.join("step13");
    let _ = std::fs::remove_dir_all(&shots);
    std::fs::create_dir_all(&shots).map_err(|e| format!("{}: {e}", shots.display()))?;
    let over: Vec<&Row> = rows.iter().filter(|r| r.score > cutoff).collect();
    let failing: Vec<&&Row> = over.iter().filter(|r| r.accepted.is_none()).collect();
    let stale: Vec<&Accept> = accepts.iter().filter(|a| a.used.load(Ordering::Relaxed) == 0).collect();
    let app = if std::env::var_os("RELEASE_CHECK_NO_APP").is_some() {
        Vec::new()
    } else {
        app_check(root, out, &figs, cargo)?
    };
    let app_bad: Vec<&(String, f64, String)> = app.iter().filter(|r| r.1 > APP_CUTOFF).collect();
    // A trial run (some figures, another cutoff, no app check) never passes the step.
    let partial: Vec<&str> = ["RELEASE_CHECK_FILTER", "RELEASE_CHECK_CUTOFF", "RELEASE_CHECK_NO_APP"]
        .into_iter()
        .filter(|v| std::env::var_os(v).is_some())
        .collect();
    let passed = failing.is_empty()
        && unknown.is_empty()
        && app_bad.is_empty()
        && (stale.is_empty() || !partial.is_empty())
        && partial.is_empty();

    let mut h = String::new();
    if !partial.is_empty() {
        let _ = write!(
            h,
            "<p class=bad>A trial run ({}): the step does not pass.</p>",
            partial.join(", ")
        );
    }
    let _ = write!(
        h,
        "<p>{} figures, cutoff {cutoff}: {} above it, {} of them accepted, {} not; {} stale entries in <code>{ACCEPT}</code>.</p>",
        rows.len(),
        over.len(),
        over.len() - failing.len(),
        failing.len(),
        stale.len()
    );
    let _ = write!(
        h,
        "<p>The release app against the headless drawing: {} figures, {} above {APP_CUTOFF}.</p>",
        app.len(),
        app_bad.len()
    );
    if !app_bad.is_empty() {
        h.push_str("<ul>");
        for r in &app_bad {
            let _ = write!(
                h,
                "<li class=bad>{:.4} {} {}</li>",
                r.1,
                super::esc(&r.0),
                super::esc(&r.2)
            );
        }
        h.push_str("</ul>");
    }
    if !unknown.is_empty() {
        let _ = write!(
            h,
            "<p class=bad>Causes not explained in {CAUSES_DOC}: {}</p>",
            super::esc(&unknown.join("; "))
        );
    }
    let _ = write!(
        h,
        "<table><tr><th>score</th><th>figure</th><th>causes</th><th>{}</th><th>RustFig</th><th>difference</th></tr>",
        super::esc(tag)
    );
    for (n, r) in over.iter().enumerate() {
        let mut imgs = String::from("<td colspan=3>");
        if let (Some((a, b)), true) = (&r.images, n < MAX_SHOTS) {
            let stem = format!("{n:04}");
            let write = |suffix: &str, data: Vec<u8>| {
                image::RgbImage::from_raw(CANVAS_W, CANVAS_H, data)
                    .map(|i| i.save(shots.join(format!("{stem}-{suffix}.png"))))
            };
            let _ = write("prev", a.clone());
            let _ = write("rustfig", b.clone());
            let _ = write("diff", diff_image(a, b));
            imgs = ["prev", "rustfig", "diff"]
                .iter()
                .map(|s| {
                    format!("<td><a href=step13/{stem}-{s}.png><img src=step13/{stem}-{s}.png width=360></a></td>")
                })
                .collect();
        } else if let Some(p) = &r.problem {
            let _ = write!(imgs, "{}</td>", super::esc(p));
        } else {
            imgs.push_str("</td>");
        }
        let _ = write!(
            h,
            "<tr class={}><td>{:.4}</td><td>{}</td><td>{}</td>{imgs}</tr>",
            if r.accepted.is_some() { "ok" } else { "bad" },
            r.score,
            super::esc(&r.fig),
            super::esc(r.accepted.as_deref().unwrap_or("—"))
        );
    }
    h.push_str("</table>");
    if !stale.is_empty() {
        h.push_str("<p class=bad>Stale entries (no figure above the cutoff matches them):</p><ul>");
        for a in &stale {
            let _ = write!(h, "<li>line {}: {}</li>", a.line, super::esc(&a.figure));
        }
        h.push_str("</ul>");
    }
    // The score distribution, for choosing the cutoff.
    let mut tsv = String::from("score\tfigure\tcauses\tproblem\n");
    for r in &rows {
        let _ = writeln!(
            tsv,
            "{:.5}\t{}\t{}\t{}",
            r.score,
            r.fig,
            r.accepted.as_deref().unwrap_or(""),
            r.problem.as_deref().unwrap_or("")
        );
    }
    let _ = std::fs::write(out.join("step13.tsv"), tsv);
    let mut app_tsv = String::from("score\tfigure\tproblem\n");
    for r in &app {
        let _ = writeln!(app_tsv, "{:.5}\t{}\t{}", r.1, r.0, r.2);
    }
    let _ = std::fs::write(out.join("step13-app.tsv"), app_tsv);
    println!(
        "release-check: step 13: {} figures, {} above {cutoff}, {} not accepted, {} stale entries; app: {} of {} above {APP_CUTOFF}",
        rows.len(),
        over.len(),
        failing.len(),
        stale.len(),
        app_bad.len(),
        app.len()
    );
    Ok((passed, h))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn causes_come_from_the_section() {
        let dir = std::env::temp_dir().join(format!("rf-step13-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join("doc.md");
        std::fs::write(
            &p,
            "## Other\n| N9 | x |\n## Canvas changes since 0.9\n| Id | What |\n| N1 | fonts |\n| N12 | aa |\n",
        )
        .unwrap();
        let c = read_causes(&p);
        assert_eq!(c.into_iter().collect::<Vec<_>>(), vec!["N1", "N12"]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn app_score_leaves_out_the_edges_and_judges_small_drawings_over_an_inch() {
        let (w, h, ppp) = (400usize, 300usize, 2.0);
        let white = vec![255u8; w * h * 3];
        let set = |img: &mut Vec<u8>, x: usize, y: usize| {
            if let Some(p) = img.get_mut((y * w + x) * 3..(y * w + x) * 3 + 3) {
                p.copy_from_slice(&[0, 0, 0]);
            }
        };
        // A stroke 12 pixels (6 points) above the bottom edge, only in the app: left out.
        let (mut a, mut b) = (white.clone(), white.clone());
        for x in 100..200 {
            set(&mut a, x, h - 12);
        }
        assert!(app_score(&mut a, &mut b, w, h, ppp) == 0.0);
        // One pixel off in a tiny drawing: diluted over an inch, not over the drawing's box.
        let (mut a, mut b) = (white.clone(), white.clone());
        for y in 40..44 {
            for x in 40..44 {
                set(&mut a, x, y);
                set(&mut b, x, y);
            }
        }
        set(&mut a, 44, 40);
        let s = app_score(&mut a, &mut b, w, h, ppp);
        assert!(s > 0.0 && s < 0.01, "{s}");
    }
}
