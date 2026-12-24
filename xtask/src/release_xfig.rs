//! Release-check step 13 (plan R1): RustFig shows what xfig shows, on every figure of the
//! corpus (xfig's own figures under `old/xfig-3.2.9a` and the bundled `libraries`, each content
//! once).
//!
//! xfig 3.2.9a opens each figure headless (Xvfb over TCP, one server per worker, the window at
//! 1400x1000 as W22, zoom 1, default options, a scratch `HOME`), and its canvas is cut out of the
//! screen once it stops changing. The captures are cached under
//! `target/release-check/xfig-canvas`, keyed by xfig's binary and the figure's bytes, so only
//! the first run pays. RustFig's side is the canvas drawing made headless
//! (`rustfig_engine::thumbnail::canvas_rgba`: the same scene and rasterizer as the canvas).
//!
//! Both images are normalized (xfig's canvas gray and its light blue page lines become white,
//! as RustFig's page), then scored as W22 scores its canvas crops: the RMSE of the colors
//! (0–1), here over the box that holds the ink of either image, so that a small figure is not
//! drowned in white. A figure above [`CUTOFF`] passes only when `tests/xfig-corpus-accept.txt`
//! names it with causes that `docs/xfig-compare.md` explains (section "Corpus differences",
//! ids `C1`, `C2`, …): lines `FIGURE CAUSE[,CAUSE…] [note]`, FIGURE repo-relative, ending in `*`
//! for a prefix.
//!
//! Environment: `XFIG_BIN` (default the Homebrew Cellar xfig 3.2.9a), `RELEASE_CHECK_FILTER`
//! (substring of the figure paths), `RELEASE_CHECK_XFIG_JOBS` (parallel xfig servers, default
//! 6), `RELEASE_CHECK_DISPLAY` (first display number, default 140), `RELEASE_CHECK_CUTOFF`
//! (overrides [`CUTOFF`] for a trial run).

use std::collections::BTreeSet;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use crate::xfig_compare::{have, sleep_ms};

/// The canvas compared, in pixels: what xfig's canvas shows in a 1400x1000 window.
pub const CANVAS_W: u32 = 1200;
pub const CANVAS_H: u32 = 860;
/// Where the Fig origin lies on xfig's screen (the canvas's top-left pixel).
const XF_X: u32 = 75;
const XF_Y: u32 = 74;
/// xfig's canvas background and page lines (`Lightblue`), made white before scoring.
const XF_BACK: [u8; 3] = [247, 247, 247];
const XF_PAGE: [u8; 3] = [173, 216, 230];
/// The pink that xfig's window puts on the canvas's first row (not the figure's), made white.
const XF_EDGE: [u8; 3] = [255, 192, 203];
/// Scores above this need an entry in the accept list.
pub const CUTOFF: f64 = 0.08;
/// Longest wait for xfig's window and for its drawing to settle.
const WAIT: Duration = Duration::from_secs(30);
/// How long xfig's screen must stay the same before it counts as drawn: xfig shows its splash
/// unchanged while it reads a large figure (`transit.fig`), and draws pictures late.
const SETTLE: Duration = Duration::from_secs(2);
/// Most figures whose images go into the report.
const MAX_SHOTS: usize = 400;

pub(super) const XFIG: &str = "/opt/homebrew/Cellar/xfig/3.2.9a/bin/xfig";
const ACCEPT: &str = "tests/xfig-corpus-accept.txt";
const CAUSES_DOC: &str = "docs/xfig-compare.md";

pub(super) fn path_env() -> String {
    format!(
        "/opt/X11/bin:/opt/homebrew/bin:{}",
        std::env::var("PATH").unwrap_or_default()
    )
}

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

// ---------------------------------------------------------------- xwd

/// An `xwd` dump (ZPixmap, 24 or 32 bits per pixel, TrueColor) as RGB rows.
pub fn parse_xwd(b: &[u8]) -> Option<(u32, u32, Vec<u8>)> {
    let field = |i: usize| -> Option<u32> {
        let s = b.get(i * 4..i * 4 + 4)?;
        Some(u32::from_be_bytes(s.try_into().ok()?))
    };
    let header = field(0)? as usize;
    let (format, w, h) = (field(2)?, field(4)?, field(5)?);
    let (lsb, bpp, line) = (field(7)? == 0, field(11)?, field(12)? as usize);
    let masks = [field(14)?, field(15)?, field(16)?];
    let ncolors = field(19)? as usize;
    if format != 2 || !(bpp == 32 || bpp == 24) || w == 0 || h == 0 || w > 16_384 || h > 16_384 {
        return None;
    }
    let start = header.checked_add(ncolors.checked_mul(12)?)?;
    let step = (bpp / 8) as usize;
    let mut out = Vec::with_capacity(w as usize * h as usize * 3);
    for y in 0..h as usize {
        let row = b.get(start + y * line..start + y * line + w as usize * step)?;
        for px in row.chunks_exact(step) {
            let mut v: u32 = 0;
            for (k, &byte) in px.iter().enumerate() {
                let shift = if lsb { 8 * k } else { 8 * (step - 1 - k) };
                v |= u32::from(byte) << shift;
            }
            for m in masks {
                let c = if m == 0 { 0 } else { (v & m) >> m.trailing_zeros() };
                let max = if m == 0 { 1 } else { m >> m.trailing_zeros() };
                out.push((c * 255 / max.max(1)) as u8);
            }
        }
    }
    Some((w, h, out))
}

/// xfig's canvas cut from a screen of `sw` pixels per row.
fn cut_canvas(sw: u32, sh: u32, rgb: &[u8]) -> Option<Vec<u8>> {
    if sw < XF_X + CANVAS_W || sh < XF_Y + CANVAS_H {
        return None;
    }
    let mut out = Vec::with_capacity((CANVAS_W * CANVAS_H * 3) as usize);
    for y in XF_Y..XF_Y + CANVAS_H {
        let a = ((y * sw + XF_X) * 3) as usize;
        out.extend_from_slice(rgb.get(a..a + (CANVAS_W * 3) as usize)?);
    }
    Some(out)
}

// ---------------------------------------------------------------- xfig captures

pub(super) struct Server {
    display: String,
    xvfb: Child,
    home: PathBuf,
}

impl Server {
    pub(super) fn start(n: u32, home: PathBuf) -> Result<Server, String> {
        std::fs::create_dir_all(&home).map_err(|e| format!("{}: {e}", home.display()))?;
        let xvfb = Command::new("Xvfb")
            .args([
                &format!(":{n}"),
                "-screen",
                "0",
                "1600x1200x24",
                "-nolisten",
                "unix",
                "-nolisten",
                "local",
                "-listen",
                "tcp",
            ])
            .env("PATH", path_env())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| format!("Xvfb: {e}"))?;
        let mut s = Server {
            display: format!("127.0.0.1:{n}"),
            xvfb,
            home,
        };
        let t = Instant::now();
        while t.elapsed() < Duration::from_secs(10) {
            // Our Xvfb gone means the display is someone else's: never capture on it.
            if s.xvfb.try_wait().ok().flatten().is_some() {
                break;
            }
            if s.screen().is_some() {
                return Ok(s);
            }
            sleep_ms(200);
        }
        Err(format!("Xvfb :{n} did not start (display taken?)"))
    }

    fn screen(&self) -> Option<(u32, u32, Vec<u8>)> {
        let o = Command::new("xwd")
            .args(["-root", "-silent", "-display", &self.display])
            .env("PATH", path_env())
            .stderr(Stdio::null())
            .output()
            .ok()?;
        if !o.status.success() {
            return None;
        }
        parse_xwd(&o.stdout)
    }

    fn xfig_visible(&self) -> bool {
        Command::new("xdotool")
            .args(["search", "--onlyvisible", "--name", "xfig"])
            .env("DISPLAY", &self.display)
            .env("PATH", path_env())
            .stderr(Stdio::null())
            .output()
            .is_ok_and(|o| !o.stdout.is_empty())
    }

    /// xfig's canvas with `fig` open, once the screen has not changed for [`SETTLE`].
    fn capture(&self, xfig: &Path, fig: &Path) -> Result<Vec<u8>, String> {
        self.capture_then(xfig, fig, |_| Ok(())).map(|(canvas, ())| canvas)
    }

    /// Whether a visible window's name matches `name` (xdotool's regular expression).
    pub(super) fn has_window(&self, name: &str) -> bool {
        Command::new("xdotool")
            .args(["search", "--onlyvisible", "--name", name])
            .env("DISPLAY", &self.display)
            .env("PATH", path_env())
            .stderr(Stdio::null())
            .output()
            .is_ok_and(|o| !o.stdout.is_empty())
    }

    /// Runs xdotool with `args` on this display; whether it succeeded.
    pub(super) fn xdotool(&self, args: &[&str]) -> bool {
        Command::new("xdotool")
            .args(args)
            .env("DISPLAY", &self.display)
            .env("PATH", path_env())
            .stderr(Stdio::null())
            .status()
            .is_ok_and(|s| s.success())
    }

    /// As [`Server::capture`], then `then` runs while xfig is still open (to read its windows
    /// or send it keys) before xfig is stopped.
    pub(super) fn capture_then<T>(
        &self,
        xfig: &Path,
        fig: &Path,
        then: impl FnOnce(&Self) -> Result<T, String>,
    ) -> Result<(Vec<u8>, T), String> {
        let dir = fig.parent().ok_or("no folder")?;
        let name = fig.file_name().ok_or("no file name")?;
        let mut child = Command::new(xfig)
            .args(["-geometry", "1400x1000+0+0"])
            .arg(name)
            .current_dir(dir)
            .env("DISPLAY", &self.display)
            .env("HOME", &self.home)
            .env("PATH", path_env())
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| format!("start xfig: {e}"))?;
        let result = (|| {
            let t = Instant::now();
            while !self.xfig_visible() {
                if t.elapsed() > WAIT {
                    return Err("xfig window did not appear".to_string());
                }
                if child.try_wait().ok().flatten().is_some() {
                    return Err("xfig exited".to_string());
                }
                sleep_ms(100);
            }
            let mut last: Option<Vec<u8>> = None;
            let shown = Instant::now();
            let mut since = Instant::now();
            loop {
                sleep_ms(400);
                let (w, h, rgb) = self.screen().ok_or("xwd failed")?;
                let canvas = cut_canvas(w, h, &rgb).ok_or("screen too small")?;
                if last.as_ref() == Some(&canvas) {
                    if since.elapsed() >= SETTLE {
                        return then(self).map(|t| (canvas, t));
                    }
                } else {
                    since = Instant::now();
                }
                if shown.elapsed() > WAIT {
                    return Err("xfig's drawing did not settle".to_string());
                }
                last = Some(canvas);
            }
        })();
        let _ = child.kill();
        let _ = child.wait();
        result
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.xvfb.kill();
        let _ = self.xvfb.wait();
    }
}

fn cache_name(xfig_key: u64, fig: &[u8]) -> String {
    format!("{xfig_key:016x}-{:016x}.png", super::fnv(super::FNV, fig))
}

/// Captures every figure not yet in `cache`; failures by figure.
fn capture_missing(root: &Path, figs: &[String], xfig: &Path, cache: &Path, xfig_key: u64) -> Vec<(String, String)> {
    let todo: Vec<&String> = figs
        .iter()
        .filter(|f| std::fs::read(root.join(f)).is_ok_and(|b| !cache.join(cache_name(xfig_key, &b)).is_file()))
        .collect();
    if todo.is_empty() {
        return Vec::new();
    }
    let jobs: u32 = std::env::var("RELEASE_CHECK_XFIG_JOBS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(6)
        .clamp(1, 32);
    let first: u32 = std::env::var("RELEASE_CHECK_DISPLAY")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(140);
    println!(
        "release-check: step 13: xfig captures {} figures ({jobs} servers)",
        todo.len()
    );
    let next = AtomicUsize::new(0);
    let done = AtomicUsize::new(0);
    let failed = Mutex::new(Vec::new());
    std::thread::scope(|s| {
        for j in 0..jobs {
            let (todo, next, done, failed) = (&todo, &next, &done, &failed);
            s.spawn(move || {
                let server = match Server::start(first + j, cache.join(format!("home-{j}"))) {
                    Ok(s) => s,
                    Err(e) => {
                        eprintln!("release-check: step 13: {e}");
                        return;
                    }
                };
                loop {
                    let i = next.fetch_add(1, Ordering::Relaxed);
                    let Some(rel) = todo.get(i) else { break };
                    let path = root.join(rel);
                    let r = std::fs::read(&path).map_err(|e| e.to_string()).and_then(|bytes| {
                        // xfig 3.2.9a crashes now and then on a figure it opens fine the
                        // next time (one in a few thousand): one retry tells that from a
                        // figure xfig can't open.
                        let canvas = server.capture(xfig, &path).or_else(|_| server.capture(xfig, &path))?;
                        let img = image::RgbImage::from_raw(CANVAS_W, CANVAS_H, canvas).ok_or("image size")?;
                        // Written whole or not at all: a half-written capture would stay cached.
                        let name = cache.join(cache_name(xfig_key, &bytes));
                        let tmp = cache.join(format!("tmp-{j}.png"));
                        img.save_with_format(&tmp, image::ImageFormat::Png)
                            .map_err(|e| e.to_string())?;
                        std::fs::rename(&tmp, &name).map_err(|e| e.to_string())
                    });
                    if let Err(e) = r {
                        if let Ok(mut f) = failed.lock() {
                            f.push(((*rel).clone(), e));
                        }
                    }
                    let n = done.fetch_add(1, Ordering::Relaxed) + 1;
                    if n % 100 == 0 {
                        println!("release-check: step 13: {n} of {}", todo.len());
                    }
                }
            });
        }
    });
    failed.into_inner().unwrap_or_default()
}

// ---------------------------------------------------------------- score

/// xfig's background as white, and its page lines: light blue rows and columns that run across
/// at least half the canvas (a figure's own light blue stays), and the pink of xfig's window on
/// the first row.
pub(super) fn normalize_xfig(rgb: &mut [u8]) {
    let (w, h) = (CANVAS_W as usize, CANVAS_H as usize);
    let px = rgb.as_chunks_mut::<3>().0;
    let mut cols = vec![0usize; w];
    let mut rows = vec![0usize; h];
    for (i, p) in px.iter().enumerate() {
        if *p == XF_PAGE {
            if let Some(c) = cols.get_mut(i % w) {
                *c += 1;
            }
            if let Some(r) = rows.get_mut(i / w) {
                *r += 1;
            }
        }
    }
    for (i, p) in px.iter_mut().enumerate() {
        let line = cols.get(i % w).is_some_and(|&c| c > h / 2) || rows.get(i / w).is_some_and(|&r| r > w / 2);
        if *p == XF_BACK || (*p == XF_PAGE && line) || (i < w && *p == XF_EDGE) {
            *p = [255, 255, 255];
        }
    }
}

/// The box `(x0, y0, x1, y1)` holding the ink (pixels that are not white) of any of `imgs`,
/// RGB images `w` x `h`.
fn ink_box(imgs: &[&[u8]], w: usize, h: usize) -> Option<(usize, usize, usize, usize)> {
    let (mut x0, mut y0, mut x1, mut y1) = (w, h, 0, 0);
    for img in imgs {
        for (i, p) in img.as_chunks::<3>().0.iter().enumerate().take(w * h) {
            if *p != [255, 255, 255] {
                let (x, y) = (i % w, i / w);
                x0 = x0.min(x);
                y0 = y0.min(y);
                x1 = x1.max(x + 1);
                y1 = y1.max(y + 1);
            }
        }
    }
    (x1 > x0 && y1 > y0).then_some((x0, y0, x1, y1))
}

/// The RMSE (0–1) of the colors of two RGB images `w` pixels wide inside `bx`.
fn rmse_in(a: &[u8], b: &[u8], w: usize, bx: (usize, usize, usize, usize)) -> f64 {
    let (x0, y0, x1, y1) = bx;
    let mut sum = 0.0;
    for y in y0..y1 {
        for x in x0..x1 {
            let i = (y * w + x) * 3;
            for k in 0..3 {
                let d = f64::from(a.get(i + k).copied().unwrap_or(0)) - f64::from(b.get(i + k).copied().unwrap_or(0));
                sum += d * d;
            }
        }
    }
    let n = ((x1 - x0) * (y1 - y0) * 3).max(1) as f64;
    (sum / n).sqrt() / 255.0
}

/// Pixels per side of the cells [`score`] averages: xfig's one-pixel hairlines and stippled
/// shades against RustFig's antialiased lines and flat shades average out, shapes do not.
const CELL: usize = 4;
/// The smallest box [`score`] looks at, in cells (one inch at 80 px/in): a symbol of a few
/// pixels is not judged by its antialiased edge alone.
const MIN_BOX: usize = 20;

/// `img` (RGB, `w` x `h`) averaged over cells of [`CELL`] x [`CELL`] pixels.
fn cells(img: &[u8], w: usize, h: usize) -> Vec<u8> {
    let (cw, ch) = (w / CELL, h / CELL);
    let mut out = Vec::with_capacity(cw * ch * 3);
    for cy in 0..ch {
        for cx in 0..cw {
            let mut sum = [0u32; 3];
            for y in cy * CELL..(cy + 1) * CELL {
                for x in cx * CELL..(cx + 1) * CELL {
                    let i = (y * w + x) * 3;
                    for (k, s) in sum.iter_mut().enumerate() {
                        *s += u32::from(img.get(i + k).copied().unwrap_or(255));
                    }
                }
            }
            let n = (CELL * CELL) as u32;
            out.extend(sum.iter().map(|s| u8::try_from(s / n).unwrap_or(255)));
        }
    }
    out
}

/// The RMSE (0–1) of two canvas-sized RGB images, averaged over cells, inside the box holding
/// the ink of either (grown to [`MIN_BOX`] cells where it is smaller); 0 when neither has ink.
pub fn score(a: &[u8], b: &[u8]) -> f64 {
    let (w, h) = (CANVAS_W as usize / CELL, CANVAS_H as usize / CELL);
    let a = cells(a, CANVAS_W as usize, CANVAS_H as usize);
    let b = cells(b, CANVAS_W as usize, CANVAS_H as usize);
    let Some((x0, y0, x1, y1)) = ink_box(&[&a, &b], w, h) else {
        return 0.0;
    };
    let grow = |lo: usize, hi: usize, max: usize| {
        let need = MIN_BOX.saturating_sub(hi - lo);
        let lo = lo.saturating_sub(need / 2);
        let hi = (lo + (hi - lo).max(MIN_BOX)).min(max);
        (hi.saturating_sub(MIN_BOX).min(lo), hi)
    };
    let (x0, x1) = grow(x0, x1, w);
    let (y0, y1) = grow(y0, y1, h);
    rmse_in(&a, &b, w, (x0, y0, x1, y1))
}

/// Red where only xfig has ink, blue where only RustFig has it, gray where both, white else.
fn diff_image(a: &[u8], b: &[u8]) -> Vec<u8> {
    a.as_chunks::<3>()
        .0
        .iter()
        .zip(b.as_chunks::<3>().0)
        .flat_map(|(p, q)| {
            let (ia, ib) = (*p != [255, 255, 255], *q != [255, 255, 255]);
            match (ia, ib) {
                (true, true) => [170, 170, 170],
                (true, false) => [220, 0, 0],
                (false, true) => [0, 80, 230],
                (false, false) => [255, 255, 255],
            }
        })
        .collect()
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

/// The cause ids the doc's section "Corpus differences" defines: table rows `| C1 | …`.
fn read_causes(path: &Path) -> BTreeSet<String> {
    let text = std::fs::read_to_string(path).unwrap_or_default();
    let mut on = false;
    let mut v = BTreeSet::new();
    for l in text.lines() {
        if l.starts_with("## ") {
            on = l.contains("Corpus differences");
            continue;
        }
        if on {
            if let Some(id) = l.strip_prefix("| ").and_then(|r| r.split(" |").next()) {
                let id = id.trim();
                if id.starts_with('C')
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

pub fn step(root: &Path, out: &Path, cargo: Command) -> Result<(bool, String), String> {
    let xfig = PathBuf::from(std::env::var("XFIG_BIN").unwrap_or_else(|_| XFIG.into()));
    let extra = ["/opt/X11/bin", "/opt/homebrew/bin"];
    let mut missing: Vec<String> = ["Xvfb", "xwd", "xdotool"]
        .iter()
        .filter(|t| !have(t, &extra))
        .map(|t| (*t).to_string())
        .collect();
    if !xfig.is_file() {
        missing.push(xfig.display().to_string());
    }
    if !missing.is_empty() {
        return Ok((false, format!("<p>Missing: {}.</p>", super::esc(&missing.join(", ")))));
    }
    let cutoff = std::env::var("RELEASE_CHECK_CUTOFF")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(CUTOFF);
    // The key covers xfig and how its canvas is captured, so a change of either recaptures.
    let setup = format!("{XF_X} {XF_Y} {CANVAS_W} {CANVAS_H} {SETTLE:?} 1400x1000");
    let xfig_key = super::fnv(
        super::fnv(super::FNV, &std::fs::read(&xfig).map_err(|e| e.to_string())?),
        setup.as_bytes(),
    );
    let cache = out.join("xfig-canvas");
    std::fs::create_dir_all(&cache).map_err(|e| format!("{}: {e}", cache.display()))?;
    let figs = figures(root)?;
    let capture_failed = capture_missing(root, &figs, &xfig, &cache, xfig_key);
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
        let xf = cache.join(cache_name(xfig_key, &bytes));
        let xf_img = image::open(&xf)
            .ok()
            .map(|i| i.to_rgb8())
            .filter(|i| i.dimensions() == (CANVAS_W, CANVAS_H))
            .map(image::RgbImage::into_raw);
        let rf_img = rustfig_engine::thumbnail::canvas_rgba(&path, CANVAS_W, CANVAS_H, 1.0).map(|rgba| {
            rgba.as_chunks::<4>()
                .0
                .iter()
                .flat_map(|&[r, g, b, _]| [r, g, b])
                .collect::<Vec<u8>>()
        });
        match (xf_img, rf_img) {
            (None, _) => {
                let why = capture_failed
                    .iter()
                    .find(|(f, _)| f == rel)
                    .map_or("no capture of the canvas's size", |(_, e)| e.as_str());
                row.problem = Some(format!("xfig: {why}"));
            }
            (Some(_), Err(e)) => row.problem = Some(format!("RustFig: {e}")),
            (Some(mut a), Ok(b)) => {
                normalize_xfig(&mut a);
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
        // A failure (no capture, RustFig's error) is never an explained difference.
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
    h.push_str(
        "<table><tr><th>score</th><th>figure</th><th>causes</th><th>xfig</th><th>RustFig</th><th>difference</th></tr>",
    );
    for (n, r) in over.iter().enumerate() {
        let mut imgs = String::from("<td colspan=3>");
        if let (Some((a, b)), true) = (&r.images, n < MAX_SHOTS) {
            let stem = format!("{n:04}");
            let write = |suffix: &str, data: Vec<u8>| {
                image::RgbImage::from_raw(CANVAS_W, CANVAS_H, data)
                    .map(|i| i.save(shots.join(format!("{stem}-{suffix}.png"))))
            };
            let _ = write("xfig", a.clone());
            let _ = write("rustfig", b.clone());
            let _ = write("diff", diff_image(a, b));
            imgs = ["xfig", "rustfig", "diff"]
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
    fn reads_an_lsb_xwd() {
        // header of 25 fields + a 4-byte name, no colors, a 2x1 pixmap at 32 bpp
        let mut b = Vec::new();
        let header = 25 * 4 + 4;
        let fields: [u32; 25] = [
            header, 7, 2, 24, 2, 1, 0, 0, 32, 0, 32, 32, 8, 4, 0xff0000, 0x00ff00, 0x0000ff, 8, 256, 0, 2, 1, 0, 0, 0,
        ];
        for f in fields {
            b.extend_from_slice(&f.to_be_bytes());
        }
        b.extend_from_slice(b"xwd\0");
        b.extend_from_slice(&[0x30, 0x20, 0x10, 0, 0xff, 0xff, 0xff, 0]);
        let (w, h, rgb) = parse_xwd(&b).unwrap();
        assert_eq!((w, h), (2, 1));
        assert_eq!(rgb, vec![0x10, 0x20, 0x30, 255, 255, 255]);
    }

    #[test]
    fn score_looks_at_the_ink_only() {
        let n = (CANVAS_W * CANVAS_H * 3) as usize;
        let white = vec![255u8; n];
        assert_eq!(score(&white, &white), 0.0);
        // A black cell against white: one cell of the smallest box differs.
        let mut a = white.clone();
        for y in 0..CELL {
            for x in 0..CELL {
                let i = (y * CANVAS_W as usize + x) * 3;
                a[i..i + 3].fill(0);
            }
        }
        let s = score(&a, &white);
        assert!((s - 1.0 / MIN_BOX as f64).abs() < 1e-9, "{s}");
        // A hairline against the same line spread over two pixels at half ink scores 0.
        let (mut l1, mut l2) = (white.clone(), white.clone());
        for y in 100..200 {
            let i = (y * CANVAS_W as usize + 401) * 3;
            l1[i..i + 3].fill(0);
            l2[i..i + 6].fill(128);
        }
        assert!(score(&l1, &l2) < 0.01, "{}", score(&l1, &l2));
    }

    #[test]
    fn causes_come_from_the_section() {
        let dir = std::env::temp_dir().join(format!("rf-step13-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join("doc.md");
        std::fs::write(
            &p,
            "## Other\n| C9 | x |\n## Corpus differences\n| Id | What |\n| C1 | fonts |\n| C12 | aa |\n",
        )
        .unwrap();
        let c = read_causes(&p);
        assert_eq!(c.into_iter().collect::<Vec<_>>(), vec!["C1", "C12"]);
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
