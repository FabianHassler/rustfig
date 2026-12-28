//! Release-check step 11 (plan R3): xfig reads what RustFig writes.
//!
//! The fixture `xtask/fixtures/rustfig-additions.fig` holds every addition RustFig stores in a
//! `.fig` ([`MARKERS`]: plots with their descriptions, inline data, error bars and several
//! curves, the bounding box, the LaTeX preamble, export on save, object names, an installed
//! font) and the xfig features RustFig writes with them (a user color, LaTeX texts, a dimension
//! line). The test `the_fixture_has_every_marker` fails when the writer gains a marker the
//! fixture lacks.
//!
//! The release build saves the fixture as Fig 3.2 (`rustfig-cli convert --format fig32`, V6; built-in font metrics so that the
//! file is the same on every machine), plain and as `.fig.gz` (RustFig's own gzip). Then, for
//! each of the two:
//! 1. xfig 3.2.9a opens it headless (`release_xfig.rs`) without an error window, and its canvas
//!    scores within [`CUTOFF`] against RustFig's canvas of the same file. Expected and
//!    not visible on either canvas: xfig ignores the bounding box, the preamble and export on
//!    save, and both show LaTeX texts as their source.
//! 2. xfig saves it (Alt+S, as its File menu), and the release build reads xfig's file and saves
//!    it again: the result must equal the release build's save of its own file byte for byte.
//!    That is: nothing is lost, every comment and marker survives xfig's writer. xfig measures
//!    texts again (their height and length), which RustFig recomputes on reading anyway.
//! 3. C fig2dev reads it: the fixture is one of step 12's figures (`xtask/fixtures`), compared
//!    with the Rust fig2dev in every language and the option matrix; here the release build's
//!    save must equal the fixture, so that step 12 checks what RustFig writes.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

use super::xfig::{normalize_xfig, score, Server, CANVAS_H, CANVAS_W, CUTOFF, XFIG};

/// The fixture, repo-relative.
pub const FIXTURE: &str = "xtask/fixtures/rustfig-additions.fig";

/// Every marker RustFig writes into a `.fig` beyond xfig's format, with what carries it. The
/// test below checks the sources for markers not listed here and the fixture for each one.
pub const MARKERS: &[(&str, &str)] = &[
    ("# RustFigBoundingBox ", "the figure's bounding box (F11)"),
    ("# RustFigExportOnSave ", "export on save (E15)"),
    ("# RustFigLaTeXPreamble ", "the LaTeX preamble (F13)"),
    ("# rustfig-plot: ", "a plot's description (E12, F16)"),
    ("# rustfig-plot-points: ", "a plot curve's inline points"),
    ("# rustfig-plot-yerr: ", "a plot curve's error bars"),
    ("# rustfig-plot-part: ", "the parts of a plot"),
    ("# rustfig-name: ", "an object's name (F18)"),
    ("# rustfig-font: ", "a text's installed font"),
    ("# Dimension line:", "a dimension line (xfig's own comment)"),
    ("# RustFigColor ", "a figure color's name (V3)"),
    ("# RustFigValueColor ", "a color slot that holds a plain value (V3)"),
    ("# RustFigBuiltinColor ", "a color slot for a built-in gray (V3)"),
];

/// Lines of the fixture for the xfig features RustFig writes along: a user color, a LaTeX text
/// (flags 2), several curves (a dashed one).
const FEATURES: &[(&str, &str)] = &[("\n0 32 #", "a user color"), (" 0.0000 2 ", "a LaTeX text")];

/// How long xfig may take to write its file after Alt+S.
const SAVE_WAIT: Duration = Duration::from_secs(15);

fn esc(s: &str) -> String {
    super::esc(s)
}

/// The release build saves `src` as Fig 3.2 for xfig, `out` (Save as Fig
/// 3.2, V6: `--format fig32`; built-in font metrics).
fn rustfig_save(r_bin: &Path, src: &Path, out: &Path) -> Result<Vec<u8>, String> {
    let o = Command::new(r_bin)
        .args(["convert"])
        .arg(src)
        .arg(out)
        .args(["--format", "fig32"])
        .env("FIG2DEV_BUILTIN_FONTS", "1")
        .output()
        .map_err(|e| format!("rustfig-cli: {e}"))?;
    if !o.status.success() {
        return Err(format!(
            "rustfig-cli convert {}: {}",
            src.display(),
            String::from_utf8_lossy(&o.stderr).trim()
        ));
    }
    std::fs::read(out).map_err(|e| format!("{}: {e}", out.display()))
}

/// The first line where `a` and `b` differ, for the report.
fn first_difference(a: &[u8], b: &[u8]) -> String {
    let (a, b) = (String::from_utf8_lossy(a), String::from_utf8_lossy(b));
    for (i, (x, y)) in a.lines().zip(b.lines()).enumerate() {
        if x != y {
            return format!("line {}: {x:?} against {y:?}", i + 1);
        }
    }
    format!("{} lines against {}", a.lines().count(), b.lines().count())
}

/// xfig opens `file`, its canvas is captured, then it saves (Alt+S) and the file is read back.
/// Returns the canvas, whether an error window was open, and xfig's saved bytes.
fn xfig_open_and_save(server: &Server, xfig: &Path, file: &Path) -> Result<(Vec<u8>, bool, Vec<u8>), String> {
    let before = std::fs::metadata(file).and_then(|m| m.modified()).ok();
    let (canvas, error_window) = server.capture_then(xfig, file, |s| {
        let error_window = s.has_window("Error messages");
        // The accelerators act with the pointer over xfig's window.
        if !(s.xdotool(&["mousemove", "700", "500"]) && s.xdotool(&["key", "alt+s"])) {
            return Err("xdotool could not send Alt+S".to_string());
        }
        let t = Instant::now();
        loop {
            let now = std::fs::metadata(file).and_then(|m| m.modified()).ok();
            if now.is_some() && now != before {
                // xfig writes the file in pieces: wait until its size settles.
                let mut size = std::fs::metadata(file).map(|m| m.len()).unwrap_or(0);
                loop {
                    std::thread::sleep(Duration::from_millis(300));
                    let s2 = std::fs::metadata(file).map(|m| m.len()).unwrap_or(0);
                    if s2 == size {
                        break;
                    }
                    size = s2;
                }
                return Ok(error_window);
            }
            if t.elapsed() > SAVE_WAIT {
                return Err("xfig did not save the file after Alt+S".to_string());
            }
            std::thread::sleep(Duration::from_millis(200));
        }
    })?;
    let saved = std::fs::read(file).map_err(|e| format!("{}: {e}", file.display()))?;
    Ok((canvas, error_window, saved))
}

/// RustFig's canvas of `file` as RGB.
fn rustfig_canvas(file: &Path) -> Result<Vec<u8>, String> {
    rustfig_engine::thumbnail::canvas_rgba(file, CANVAS_W, CANVAS_H, 1.0).map(|rgba| {
        rgba.as_chunks::<4>()
            .0
            .iter()
            .flat_map(|&[r, g, b, _]| [r, g, b])
            .collect()
    })
}

pub fn step(root: &Path, out: &Path, r_bin: &Path) -> Result<(bool, String), String> {
    let xfig = PathBuf::from(std::env::var("XFIG_BIN").unwrap_or_else(|_| XFIG.into()));
    if !xfig.is_file() {
        return Ok((
            false,
            format!("<p class=bad>xfig not found at {}.</p>", esc(&xfig.to_string_lossy())),
        ));
    }
    for t in ["Xvfb", "xdotool", "xwd"] {
        if !crate::xfig_compare::have(t, &["/opt/homebrew/bin", "/opt/X11/bin"]) {
            return Ok((
                false,
                format!("<p class=bad>{t} is missing (xfig's headless setup).</p>"),
            ));
        }
    }
    let work = out.join("xfig-reads");
    let _ = std::fs::remove_dir_all(&work);
    std::fs::create_dir_all(&work).map_err(|e| format!("{}: {e}", work.display()))?;
    let fixture = root.join(FIXTURE);
    let fixture_bytes = std::fs::read(&fixture).map_err(|e| format!("{}: {e}", fixture.display()))?;

    let mut ok = true;
    let mut h = String::new();
    let mut problem = |h: &mut String, what: String| {
        ok = false;
        let _ = write!(h, "<li class=bad>{}</li>", esc(&what));
    };
    h.push_str("<ul>");

    // The release build's save, and the markers in it.
    let saved_path = work.join("saved.fig");
    let saved = rustfig_save(r_bin, &fixture, &saved_path)?;
    if saved != fixture_bytes {
        problem(
            &mut h,
            format!(
                "the release build saves the fixture differently ({}): save it again with \
                 `FIG2DEV_BUILTIN_FONTS=1 rustfig-cli convert {FIXTURE} {FIXTURE} --format fig32`, so that step 12 checks what RustFig writes",
                first_difference(&fixture_bytes, &saved)
            ),
        );
    }
    let text = String::from_utf8_lossy(&saved);
    for (m, what) in MARKERS.iter().chain(FEATURES) {
        if !text.contains(m) {
            problem(&mut h, format!("the saved file lacks {what} ({:?})", m.trim()));
        }
    }
    let gz_path = work.join("saved.fig.gz");
    let gz =
        rustfig_format::compress::compress(&saved, rustfig_format::Compression::Gzip).map_err(|e| e.to_string())?;
    std::fs::write(&gz_path, gz).map_err(|e| format!("{}: {e}", gz_path.display()))?;

    // xfig opens each, then saves it.
    let first: u32 = std::env::var("RELEASE_CHECK_DISPLAY")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(140);
    let server = Server::start(first, work.join("home"))?;
    let reference = rustfig_save(r_bin, &saved_path, &work.join("resaved-rustfig.fig"))?;
    h.push_str("</ul><table><tr><th>file</th><th>xfig's error window</th><th>canvas score</th><th>saved by xfig, read by RustFig</th></tr>");
    for (name, src) in [("saved.fig", &saved_path), ("saved.fig.gz", &gz_path)] {
        // xfig overwrites what it opens: it gets a copy.
        let copy = work.join(format!("xfig-{name}"));
        std::fs::copy(src, &copy).map_err(|e| format!("{}: {e}", copy.display()))?;
        let rf = rustfig_canvas(src);
        let (canvas_cell, error_cell, lost_cell) = match (xfig_open_and_save(&server, &xfig, &copy), rf) {
            (Err(e), _) => {
                problem(&mut h, format!("{name}: xfig: {e}"));
                ("-".to_string(), "-".to_string(), "-".to_string())
            }
            (_, Err(e)) => {
                problem(&mut h, format!("{name}: RustFig's canvas: {e}"));
                ("-".to_string(), "-".to_string(), "-".to_string())
            }
            (Ok((mut canvas, error_window, xfig_saved)), Ok(rf)) => {
                if error_window {
                    problem(&mut h, format!("{name}: xfig showed its error window"));
                }
                normalize_xfig(&mut canvas);
                let sc = score(&canvas, &rf);
                if sc > CUTOFF {
                    problem(
                        &mut h,
                        format!("{name}: xfig's canvas scores {sc:.4} against RustFig's (cutoff {CUTOFF})"),
                    );
                    for (img, side) in [(&canvas, "xfig"), (&rf, "rustfig")] {
                        if let Some(i) = image::RgbImage::from_raw(CANVAS_W, CANVAS_H, img.clone()) {
                            let _ = i.save(work.join(format!("{name}-{side}.png")));
                        }
                    }
                }
                // RustFig reads xfig's file (compressed or not) and saves it again.
                let plain = work.join(format!("xfig-saved-{name}.fig"));
                let lost = rustfig_format::unpack(&xfig_saved, true)
                    .map_err(|e| e.to_string())
                    .and_then(|bytes| std::fs::write(&plain, &*bytes).map_err(|e| e.to_string()))
                    .and_then(|()| rustfig_save(r_bin, &plain, &work.join(format!("resaved-xfig-{name}.fig"))));
                let lost_cell = match lost {
                    Ok(b) if b == reference => "nothing lost".to_string(),
                    Ok(b) => {
                        let d = first_difference(&reference, &b);
                        problem(&mut h, format!("{name}: lost in xfig's save: {d}"));
                        d
                    }
                    Err(e) => {
                        problem(&mut h, format!("{name}: RustFig reading xfig's save: {e}"));
                        e
                    }
                };
                (
                    format!("{sc:.4}"),
                    if error_window { "yes" } else { "none" }.to_string(),
                    lost_cell,
                )
            }
        };
        let _ = write!(
            h,
            "<tr><td>{name}</td><td>{error_cell}</td><td>{canvas_cell}</td><td>{}</td></tr>",
            esc(&lost_cell)
        );
    }
    drop(server);
    h.push_str("</table>");
    let _ = write!(
        h,
        "<p>Fixture <code>{FIXTURE}</code> ({} markers); C fig2dev reads it in step 12. Not visible on either \
         canvas, as expected: the bounding box, the preamble and export on save (xfig keeps them as comments); \
         LaTeX texts show as their source on both.</p>",
        MARKERS.len()
    );
    println!("release-check: step 11: {}", if ok { "passed" } else { "failed" });
    Ok((ok, h))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn root() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("..")
    }

    /// Strings the sources could write as a marker into a `.fig`: `"RustFig…"` and
    /// `"rustfig-…:"` literals in the crates that write the file.
    fn markers_in_sources() -> Vec<String> {
        let mut found = Vec::new();
        let mut stack: Vec<PathBuf> = ["crates/format/src", "crates/model/src", "crates/engine/src"]
            .iter()
            .map(|d| root().join(d))
            .collect();
        while let Some(dir) = stack.pop() {
            let Ok(rd) = std::fs::read_dir(&dir) else { continue };
            for e in rd.flatten() {
                let p = e.path();
                if p.is_dir() {
                    stack.push(p);
                } else if p.extension().is_some_and(|x| x == "rs") {
                    let text = std::fs::read_to_string(&p).unwrap_or_default();
                    for (i, _) in text.match_indices('"') {
                        let rest = &text[i + 1..];
                        let lit: String = rest.chars().take_while(|c| *c != '"').collect();
                        let marker = (lit.starts_with("RustFig")
                            && lit.len() > 7
                            && lit.chars().all(|c| c.is_ascii_alphanumeric()))
                            || (lit.starts_with("rustfig-")
                                && lit.ends_with(':')
                                && lit.chars().all(|c| c.is_ascii_lowercase() || c == '-' || c == ':'));
                        if marker && !found.contains(&lit) {
                            found.push(lit);
                        }
                    }
                }
            }
        }
        found
    }

    /// Literals of that shape that are no marker in a `.fig`, and why.
    const NOT_IN_FIG: &[(&str, &str)] = &[("RustFigLaTeX", "a key of RustFig's PDF, read by the PDF importer")];

    /// The writer gains a marker: it must be in [`MARKERS`] and in the fixture.
    #[test]
    fn the_fixture_has_every_marker() {
        let fixture = std::fs::read_to_string(root().join(FIXTURE)).unwrap();
        for m in markers_in_sources() {
            if NOT_IN_FIG.iter().any(|(n, _)| *n == m) {
                continue;
            }
            assert!(
                MARKERS.iter().any(|(k, _)| k.contains(m.as_str())),
                "the sources write the marker {m:?}: add it to MARKERS and to {FIXTURE}"
            );
        }
        // The preamble's marker is fig2dev's constant.
        assert!(MARKERS
            .iter()
            .any(|(k, _)| k.contains(rustfig_export::gendev::LATEX_PREAMBLE_MARKER)));
        for (m, what) in MARKERS.iter().chain(FEATURES) {
            assert!(fixture.contains(m), "{FIXTURE} lacks {what} ({m:?})");
        }
    }

    /// The scan finds the markers it is meant to find.
    #[test]
    fn the_scan_finds_the_known_markers() {
        let found = markers_in_sources();
        for m in [
            "RustFigBoundingBox",
            "RustFigExportOnSave",
            "rustfig-name:",
            "rustfig-plot:",
        ] {
            assert!(found.iter().any(|f| f == m), "{m} not found in {found:?}");
        }
    }
}
