//! `cargo xtask features [capture]` (plan R10): one-feature figures checked against xfig.
//!
//! Every feature group is one figure, `tests/features/<group>.fig`, with each case in a cell of
//! its own and a registration mark (a small black square) outside the top-left and the
//! bottom-right corner of the grid; `<group>.cells` lists each case's cell (`name x0 y0 x1 y1`,
//! Fig units). `cargo xtask features` writes both from the tables here.
//!
//! `cargo xtask features capture` opens each group in the real xfig 3.2.9a (Homebrew's Cellar,
//! not `/opt/homebrew/bin/xfig`, which may be RustFig's; `XFIG_BIN` overrides it) with its default
//! options at zoom [`ZOOM`] on a hidden Xvfb display, takes the canvas from a screenshot, finds the
//! two marks and cuts every cell into `tests/features/xfig/<group>/<case>.png` (gray). These are
//! the references: the test `crates/engine/tests/feature_figures.rs` draws each group as RustFig's
//! canvas does and compares the cells. C fig2dev 3.2.9a (Cellar; `FIG2DEV_C` overrides it) gives a
//! second opinion: its EPS of each group, drawn by ghostscript at the same scale and cut the same
//! way, in `tests/features/c/<group>/<case>.png`. `XFIG_FEATURES_FILTER=substring` captures some
//! groups only.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// xfig's zoom for the captures: 80 px per inch times this.
pub const ZOOM: u32 = 3;
const DISPLAY: &str = "localhost:93";
/// Side of a registration mark and its gap to the grid (Fig units).
const MARK: i32 = 150;
const ORIGIN: i32 = 600;

const HEADER: &str =
    "#FIG 3.2  Produced by cargo xtask features\nPortrait\nFlush left\nInches\nLetter\n100.00\nSingle\n-2\n1200 2\n";

/// One case: its name and its Fig objects, drawn in a cell with the given top-left corner.
struct Case {
    name: String,
    objects: String,
}

struct Group {
    name: &'static str,
    /// Cell size (Fig units) and cells per row.
    cell: (i32, i32),
    cols: usize,
    /// The part of each cell compared, from this x on (Fig units from the cell's left): the
    /// arrow groups look at the head end only, not at how xfig starts a thick arc.
    from_x: i32,
    cases: Vec<Case>,
}

/// xfig's arrow types and the styles each has (type 0, the stick, only hollow in xfig's menu; the
/// filled one is kept as a case: xfig draws it without a head).
fn arrow_kinds() -> Vec<(i32, i32)> {
    (0..15).flat_map(|t| [(t, 0), (t, 1)]).collect()
}

/// Thin and thick lines: the thick one is wider than the heads (120 wide), where fig2dev and xfig
/// cut the line to the head.
const LINES: [(&str, i32); 2] = [("thin", 1), ("thick", 12)];

fn arrow(t: i32, s: i32) -> String {
    format!("\t{t} {s} 1.00 120.00 240.00\n")
}

fn polyline_arrow(x: i32, y: i32, (w, h): (i32, i32), th: i32, t: i32, s: i32) -> String {
    let ym = y + h / 2;
    format!(
        "2 1 0 {th} 0 7 50 -1 -1 0.000 0 0 -1 1 0 2\n{}\t {} {ym} {} {ym}\n",
        arrow(t, s),
        x + 150,
        x + w - 300
    )
}

/// An open arc over the cell, from left to right through the top (clockwise on screen), the
/// arrowhead at the right end.
fn arc_arrow(x: i32, y: i32, (w, h): (i32, i32), th: i32, t: i32, s: i32) -> String {
    let (cx, top) = (x + w / 2 - 75, y + h / 2 - 100);
    let half = w / 2 - 300;
    let base = top + 200;
    // The circle through (cx ± half, base) and (cx, top).
    let r = (f64::from(half).powi(2) + 200f64.powi(2)) / 400.0;
    let cy = f64::from(top) + r;
    format!(
        "5 1 0 {th} 0 7 50 -1 -1 0.000 0 0 1 0 {cx}.000 {cy:.3} {} {base} {cx} {top} {} {base}\n{}",
        cx - half,
        cx + half,
        arrow(t, s)
    )
}

/// An open approximated spline through a wave, the arrowhead at the right end.
fn spline_arrow(x: i32, y: i32, (w, h): (i32, i32), th: i32, t: i32, s: i32) -> String {
    let ym = y + h / 2;
    let step = (w - 450) / 4;
    let pts: Vec<String> = (0..5)
        .map(|i| {
            let dy = if i % 2 == 1 { -120 } else { 120 };
            let dy = if i == 0 || i == 4 { 0 } else { dy };
            format!("{} {}", x + 150 + i * step, ym + dy)
        })
        .collect();
    format!(
        "3 0 0 {th} 0 7 50 -1 -1 0.000 0 1 0 5\n{}\t {}\n\t 0.000 1.000 1.000 1.000 0.000\n",
        arrow(t, s),
        pts.join(" ")
    )
}

type Draw = fn(i32, i32, (i32, i32), i32, i32, i32) -> String;

fn arrow_group(name: &'static str, draw: Draw) -> Group {
    let (cell, cols) = ((1800, 450), LINES.len());
    let mut cases = Vec::new();
    for (t, s) in arrow_kinds() {
        for (line, th) in LINES {
            let (x, y) = corner(cases.len(), cols, cell);
            cases.push(Case {
                name: format!("t{t:02}s{s}-{line}"),
                objects: draw(x, y, cell, th, t, s),
            });
        }
    }
    Group {
        name,
        cell,
        cols,
        from_x: cell.0 / 2,
        cases,
    }
}

impl Group {
    fn rows(&self) -> usize {
        self.cases.len().div_ceil(self.cols.max(1))
    }

    /// The grid's bottom-right corner.
    fn end(&self) -> (i32, i32) {
        (
            ORIGIN + self.cell.0 * self.cols as i32,
            ORIGIN + self.cell.1 * self.rows() as i32,
        )
    }

    fn fig(&self) -> String {
        let mut s = String::from(HEADER);
        let (ex, ey) = self.end();
        s.push_str(&mark(ORIGIN - MARK * 2, ORIGIN - MARK * 2));
        s.push_str(&mark(ex + MARK, ey + MARK));
        for c in &self.cases {
            s.push_str(&format!("# {}\n", c.name));
            s.push_str(&c.objects);
        }
        s
    }

    fn cells(&self) -> String {
        let mut s = format!(
            "# {}: case x0 y0 x1 y1 (Fig units); marks {} {} and {} {}, {MARK} square\n",
            self.name,
            ORIGIN - MARK * 2,
            ORIGIN - MARK * 2,
            self.end().0 + MARK,
            self.end().1 + MARK
        );
        for (i, c) in self.cases.iter().enumerate() {
            let (x, y) = corner(i, self.cols, self.cell);
            s.push_str(&format!(
                "{} {} {y} {} {}\n",
                c.name,
                x + self.from_x,
                x + self.cell.0,
                y + self.cell.1
            ));
        }
        s
    }
}

fn corner(i: usize, cols: usize, (w, h): (i32, i32)) -> (i32, i32) {
    let cols = cols.max(1);
    (ORIGIN + (i % cols) as i32 * w, ORIGIN + (i / cols) as i32 * h)
}

/// A filled black square with no outline, top-left at (x, y).
fn mark(x: i32, y: i32) -> String {
    let (a, b) = (x + MARK, y + MARK);
    format!("2 2 0 0 0 0 50 -1 20 0.000 0 0 -1 0 0 5\n\t {x} {y} {a} {y} {a} {b} {x} {b} {x} {y}\n")
}

fn groups() -> Vec<Group> {
    vec![
        arrow_group("arrows-polyline", polyline_arrow),
        arrow_group("arrows-arc", arc_arrow),
        arrow_group("arrows-spline", spline_arrow),
    ]
}

pub fn run(root: &Path, args: &[String]) -> Result<(), String> {
    let dir = root.join("tests/features");
    std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let filter = std::env::var("XFIG_FEATURES_FILTER").unwrap_or_default();
    let groups: Vec<Group> = groups().into_iter().filter(|g| g.name.contains(&filter)).collect();
    for g in &groups {
        write(&dir.join(format!("{}.fig", g.name)), &g.fig())?;
        write(&dir.join(format!("{}.cells", g.name)), &g.cells())?;
    }
    println!("features: {} groups written to {}", groups.len(), dir.display());
    if args.first().map(String::as_str) == Some("capture") {
        capture(&dir, &groups)?;
        capture_c(&dir, &groups)?;
    }
    Ok(())
}

fn write(path: &Path, text: &str) -> Result<(), String> {
    std::fs::write(path, text).map_err(|e| format!("{}: {e}", path.display()))
}

// ---- capture ----

struct Xvfb(std::process::Child);

impl Drop for Xvfb {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn capture(dir: &Path, groups: &[Group]) -> Result<(), String> {
    let xfig = std::env::var_os("XFIG_BIN").map_or_else(
        || PathBuf::from("/opt/homebrew/Cellar/xfig/3.2.9a/bin/xfig"),
        PathBuf::from,
    );
    if !xfig.is_file() {
        return Err(format!("xfig not found at {}", xfig.display()));
    }
    let px = |fig: i32| (f64::from(fig) * f64::from(ZOOM) * 80.0 / 1200.0).ceil() as u32;
    let (w, h) = groups
        .iter()
        .map(|g| g.end())
        .fold((0, 0), |a, e| (a.0.max(e.0), a.1.max(e.1)));
    // The canvas plus xfig's panels around it.
    let (sw, sh) = (px(w + 2 * ORIGIN) + 300, px(h + 2 * ORIGIN) + 300);
    let x11 = "/opt/X11/bin";
    let path = format!("{x11}:{}", std::env::var("PATH").unwrap_or_default());
    let number = DISPLAY.rsplit(':').next().unwrap_or("93");
    // TCP: Xvfb cannot make /tmp/.X11-unix without root on macOS.
    let _xvfb = Xvfb(
        Command::new("Xvfb")
            .args([
                &format!(":{number}"),
                "-listen",
                "tcp",
                "-nolisten",
                "unix",
                "-screen",
                "0",
            ])
            .arg(format!("{sw}x{sh}x24"))
            .env("PATH", &path)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| format!("Xvfb: {e}"))?,
    );
    let home = std::env::temp_dir().join("rustfig-features-home");
    let _ = std::fs::create_dir_all(&home);
    for _ in 0..50 {
        if shot(&path).is_ok() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(200));
    }
    for g in groups {
        let fig = dir.join(format!("{}.fig", g.name));
        let mut child = Command::new(&xfig)
            .args(["-geometry", &format!("{sw}x{sh}+0+0"), "-zoom", &ZOOM.to_string()])
            .arg(&fig)
            .env("DISPLAY", DISPLAY)
            .env("HOME", &home)
            .env("PATH", &path)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| format!("xfig: {e}"))?;
        // Wait until two screenshots in a row show both marks in the same place.
        let mut last: Option<(Marks, image::GrayImage)> = None;
        let mut found = None;
        for _ in 0..60 {
            std::thread::sleep(std::time::Duration::from_millis(400));
            let Ok(img) = shot(&path) else { continue };
            let Some(m) = find_marks(&img) else { continue };
            if last.as_ref().is_some_and(|(l, _)| *l == m) {
                found = Some((m, img));
                break;
            }
            last = Some((m, img));
        }
        let _ = child.kill();
        let _ = child.wait();
        let (marks, img) = found.ok_or_else(|| format!("{}: xfig did not show both marks", g.name))?;
        cut(&dir.join("xfig").join(g.name), g, marks, &img)?;
        println!("features: {}: {} cells from xfig", g.name, g.cases.len());
    }
    Ok(())
}

/// Every case's cell of `img` (where `marks` are) as `<out>/<case>.png`.
fn cut(out: &Path, g: &Group, marks: Marks, img: &image::GrayImage) -> Result<(), String> {
    let _ = std::fs::remove_dir_all(out);
    std::fs::create_dir_all(out).map_err(|e| format!("{}: {e}", out.display()))?;
    let map = marks.mapping(g);
    for (i, c) in g.cases.iter().enumerate() {
        let (x, y) = corner(i, g.cols, g.cell);
        let (x0, y0) = map(x + g.from_x, y);
        let (x1, y1) = map(x + g.cell.0, y + g.cell.1);
        let cell = image::imageops::crop_imm(img, x0, y0, x1.saturating_sub(x0), y1.saturating_sub(y0)).to_image();
        let p = out.join(format!("{}.png", c.name));
        cell.save(&p).map_err(|e| format!("{}: {e}", p.display()))?;
    }
    Ok(())
}

/// The second opinion: C fig2dev 3.2.9a's EPS of each group, drawn by ghostscript at the
/// captures' scale and cut the same way into `tests/features/c/<group>/<case>.png`.
fn capture_c(dir: &Path, groups: &[Group]) -> Result<(), String> {
    let c = std::env::var_os("FIG2DEV_C").map_or_else(
        || PathBuf::from("/opt/homebrew/Cellar/fig2dev/3.2.9a/bin/fig2dev"),
        PathBuf::from,
    );
    if !c.is_file() {
        return Err(format!("C fig2dev not found at {}", c.display()));
    }
    let tmp = std::env::temp_dir().join("rustfig-features-c");
    let _ = std::fs::create_dir_all(&tmp);
    for g in groups {
        let eps = tmp.join(format!("{}.eps", g.name));
        let pgm = tmp.join(format!("{}.pgm", g.name));
        let ok = Command::new(&c)
            .args(["-L", "eps"])
            .arg(dir.join(format!("{}.fig", g.name)))
            .arg(&eps)
            .status()
            .is_ok_and(|s| s.success());
        if !ok {
            return Err(format!("{}: C fig2dev failed", g.name));
        }
        let dpi = ZOOM * 80;
        let ok = Command::new("gs")
            .args(["-q", "-dSAFER", "-dBATCH", "-dNOPAUSE", "-sDEVICE=pgmraw", "-dEPSCrop"])
            .args(["-dTextAlphaBits=4", "-dGraphicsAlphaBits=4"])
            .arg(format!("-r{dpi}"))
            .arg(format!("-sOutputFile={}", pgm.display()))
            .arg(&eps)
            .status()
            .is_ok_and(|s| s.success());
        if !ok {
            return Err(format!("{}: ghostscript failed", g.name));
        }
        let img = image::open(&pgm)
            .map_err(|e| format!("{}: {e}", pgm.display()))?
            .to_luma8();
        let marks = find_marks_in(&img, false).ok_or_else(|| format!("{}: no marks in C's drawing", g.name))?;
        cut(&dir.join("c").join(g.name), g, marks, &img)?;
        println!("features: {}: {} cells from C fig2dev", g.name, g.cases.len());
    }
    Ok(())
}

/// The whole screen, in gray.
fn shot(path: &str) -> Result<image::GrayImage, String> {
    let out = Command::new("sh")
        .arg("-c")
        .arg(format!("xwd -root -display {DISPLAY} | xwdtopnm 2>/dev/null"))
        .env("PATH", path)
        .stderr(Stdio::null())
        .output()
        .map_err(|e| e.to_string())?;
    if !out.status.success() || out.stdout.is_empty() {
        return Err("no screenshot".into());
    }
    image::load_from_memory(&out.stdout)
        .map(|i| i.to_luma8())
        .map_err(|e| e.to_string())
}

/// The two registration marks: their bounding boxes in pixels.
#[derive(Debug, PartialEq, Clone, Copy)]
struct Marks {
    first: (u32, u32, u32, u32),
    last: (u32, u32, u32, u32),
}

impl Marks {
    /// Fig units to pixels, from the marks' known places.
    fn mapping(self, g: &Group) -> impl Fn(i32, i32) -> (u32, u32) {
        let (ex, ey) = g.end();
        let (fx0, fy0) = (f64::from(ORIGIN - MARK * 2), f64::from(ORIGIN - MARK * 2));
        let (fx1, fy1) = (f64::from(ex + MARK * 2), f64::from(ey + MARK * 2));
        let (px0, py0) = (f64::from(self.first.0), f64::from(self.first.1));
        let (px1, py1) = (f64::from(self.last.2 + 1), f64::from(self.last.3 + 1));
        let sx = (px1 - px0) / (fx1 - fx0);
        let sy = (py1 - py0) / (fy1 - fy0);
        move |x, y| {
            let x = px0 + (f64::from(x) - fx0) * sx;
            let y = py0 + (f64::from(y) - fy0) * sy;
            (x.round().max(0.0) as u32, y.round().max(0.0) as u32)
        }
    }
}

/// Solid black squares at least `min` pixels on a side: the first and the last one in reading
/// order (xfig's panels have no such squares; its buttons are gray and outlined).
fn find_marks(img: &image::GrayImage) -> Option<Marks> {
    find_marks_in(img, true)
}

fn find_marks_in(img: &image::GrayImage, skip_panel: bool) -> Option<Marks> {
    let min = (f64::from(MARK) * f64::from(ZOOM) * 80.0 / 1200.0 * 0.8) as u32;
    let (w, h) = img.dimensions();
    let black = |x: u32, y: u32| x < w && y < h && img.get_pixel(x, y).0[0] < 60;
    let mut found = Vec::new();
    let mut y = 0;
    while y < h {
        let mut x = 0;
        while x < w {
            if black(x, y) && !black(x.wrapping_sub(1), y) && !black(x, y.wrapping_sub(1)) {
                let mut x1 = x;
                while black(x1 + 1, y) {
                    x1 += 1;
                }
                let mut y1 = y;
                while black(x, y1 + 1) {
                    y1 += 1;
                }
                let solid = x1 - x + 1 >= min
                    && y1 - y + 1 >= min
                    && (x1 - x).abs_diff(y1 - y) <= 2
                    && (y..=y1).all(|yy| (x..=x1).all(|xx| black(xx, yy)));
                // Left of the canvas, xfig's mode panel has a black color button (C's drawings
                // start with the first mark at the corner: `skip_panel` is false there).
                if solid && (!skip_panel || (x > 80 && y > 80)) {
                    found.push((x, y, x1, y1));
                }
                x = x1 + 1;
                continue;
            }
            x += 1;
        }
        y += 1;
    }
    Some(Marks {
        first: *found.first()?,
        last: *found.last().filter(|l| Some(*l) != found.first())?,
    })
}
