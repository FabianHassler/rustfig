//! xfig 3.2.9a headless, for release-check step 11 (`release_reads.rs`): Xvfb over TCP, one
//! server per worker, the window at 1400x1000 as W22, zoom 1, default options, a scratch `HOME`;
//! xfig's canvas is cut out of the screen once it stops changing. Also the score that compares
//! two canvas-sized images, shared with step 13 (`release_canvas.rs`).
//!
//! The canvas images are normalized (xfig's canvas gray and its light blue page lines become
//! white, as RustFig's page), then scored as W22 scores its canvas crops: the RMSE of the colors
//! (0–1), over the box that holds the ink of either image, so that a small figure is not drowned
//! in white.

use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use crate::xfig_compare::sleep_ms;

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
/// Scores of xfig's canvas against RustFig's above this fail step 11.
pub const CUTOFF: f64 = 0.08;
/// Longest wait for xfig's window and for its drawing to settle.
const WAIT: Duration = Duration::from_secs(30);
/// How long xfig's screen must stay the same before it counts as drawn: xfig shows its splash
/// unchanged while it reads a large figure (`transit.fig`), and draws pictures late.
const SETTLE: Duration = Duration::from_secs(2);

pub(super) const XFIG: &str = "/opt/homebrew/Cellar/xfig/3.2.9a/bin/xfig";

pub(super) fn path_env() -> String {
    format!(
        "/opt/X11/bin:/opt/homebrew/bin:{}",
        std::env::var("PATH").unwrap_or_default()
    )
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

    /// xfig's canvas with `fig` open, once the screen has not changed for [`SETTLE`]; then `then`
    /// runs while xfig is still open (to read its windows or send it keys) before xfig is stopped.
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
pub(super) fn ink_box(imgs: &[&[u8]], w: usize, h: usize) -> Option<(usize, usize, usize, usize)> {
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
pub(super) fn rmse_in(a: &[u8], b: &[u8], w: usize, bx: (usize, usize, usize, usize)) -> f64 {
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

/// Red where only `a` (xfig, the previous tag) has ink, blue where only `b` (RustFig) has it,
/// gray where both, white else.
pub(super) fn diff_image(a: &[u8], b: &[u8]) -> Vec<u8> {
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
}
