//! Release-check step 12, the drawn languages (plan R2b): the outputs C fig2dev makes through
//! ghostscript (PDF and the bitmaps kept in 1.0). Both outputs are turned into images, PDF by
//! poppler at [`DPI`], bitmaps as they are (netpbm decodes the TIFFs the `image` crate lacks), and scored as the corpus test does (the
//! shared `compare` module: trimmed to the ink, scaled to one size). They are the same drawing
//! when at most [`SOLID`] pixels differ strongly together with all their neighbors ([`solid`]).

use std::path::Path;
use std::process::{Command, Stdio};

#[path = "../../crates/engine/tests/support/compare.rs"]
pub mod compare;

/// Rasterizing resolution of PDF and PostScript, as the corpus test.
const DPI: u32 = 150;
pub use compare::SOLID;

/// How an output becomes an image.
#[derive(Clone, Copy, Debug)]
pub enum Decode {
    /// A PDF page (the first) through ghostscript.
    Pdf,
    /// A format the `image` crate reads (PNG, JPEG, TIFF).
    Image,
    /// A netpbm program reading the file on stdin and writing PNM.
    Netpbm(&'static str),
}

/// The drawn languages: name, file extension, decoder.
pub const DRAWN: &[(&str, &str, Decode)] = &[
    ("pdf", "pdf", Decode::Pdf),
    ("pdftex", "pdftex", Decode::Pdf),
    ("png", "png", Decode::Image),
    ("jpeg", "jpg", Decode::Image),
    // Palette TIFFs (C's) are beyond the `image` crate.
    ("tiff", "tif", Decode::Netpbm("tifftopnm")),
];

pub fn decoder(lang: &str) -> Option<(&'static str, Decode)> {
    DRAWN.iter().find(|d| d.0 == lang).map(|d| (d.1, d.2))
}

/// The output `bytes` as an encoded image (PNM or the bitmap itself); `tmp` is a private
/// scratch folder.
pub fn raster(bytes: &[u8], decode: Decode, tmp: &Path) -> Result<Vec<u8>, String> {
    let input = tmp.join("raster.in");
    let output = tmp.join("raster.pnm");
    let _ = std::fs::remove_file(&output);
    // PostScript and PDF are drawn by poppler, as PDF: ghostscript turns PostScript into PDF
    // (patterns stay patterns) but its own bitmaps widen pattern lines and hard-edge them, which
    // RustFig does not imitate. A PDF passes through ghostscript too: RustFig names the standard
    // fonts without embedding them, C's PDF (made by ghostscript) embeds ghostscript's; rewritten,
    // both are drawn with the same fonts instead of whatever poppler finds on the machine.
    let poppler = || -> Result<Vec<u8>, String> {
        std::fs::write(&input, bytes).map_err(|e| e.to_string())?;
        let as_pdf = tmp.join("raster.pdf");
        {
            let mut c = Command::new(std::env::var_os("RUSTFIG_GS").unwrap_or_else(|| "gs".into()));
            c.args([
                "-q",
                "-dSAFER",
                "-dBATCH",
                "-dNOPAUSE",
                "-sDEVICE=pdfwrite",
                "-dPDFSETTINGS=/prepress",
                "-dAutoRotatePages=/None",
            ]);
            c.arg(format!("-sOutputFile={}", as_pdf.display()));
            c.arg(&input);
            run(c, None, None)?;
        }
        let root = tmp.join("raster");
        let mut c = Command::new("pdftoppm");
        c.args(["-r", &DPI.to_string(), "-gray", "-singlefile", "-f", "1", "-l", "1"])
            .arg(&as_pdf)
            .arg(&root);
        run(c, None, None)?;
        std::fs::read(root.with_extension("pgm")).map_err(|e| format!("pdftoppm wrote no image: {e}"))
    };
    match decode {
        Decode::Pdf => poppler(),
        Decode::Image => Ok(bytes.to_vec()),
        Decode::Netpbm(program) => {
            std::fs::write(&input, bytes).map_err(|e| e.to_string())?;
            run(Command::new(program), Some(&input), Some(&output))?;
            std::fs::read(&output).map_err(|e| format!("{program} wrote nothing: {e}"))
        }
    }
}

/// fig2dev's bitmaps are drawn at 80 pixels per inch (`-m 1`).
const BITMAP_DPI: u32 = 80;

/// Whether `decode` reads a bitmap.
pub fn is_bitmap(decode: Decode) -> bool {
    matches!(decode, Decode::Image | Decode::Netpbm(_))
}

/// The reference image of an EPS file for a drawn language: drawn by poppler as PDF, at the
/// bitmaps' own resolution without smoothing for a bitmap language (it is compared with hard
/// pixels), else at [`DPI`] smoothed.
pub fn reference(eps: &[u8], bitmap: bool, tmp: &Path) -> Result<Vec<u8>, String> {
    let input = tmp.join("ref.eps");
    std::fs::write(&input, eps).map_err(|e| e.to_string())?;
    let pdf = tmp.join("ref.pdf");
    let mut c = Command::new(std::env::var_os("RUSTFIG_GS").unwrap_or_else(|| "gs".into()));
    c.args([
        "-q",
        "-dSAFER",
        "-dBATCH",
        "-dNOPAUSE",
        "-sDEVICE=pdfwrite",
        "-dPDFSETTINGS=/prepress",
        "-dAutoRotatePages=/None",
        "-dEPSCrop",
    ])
    .arg(format!("-sOutputFile={}", pdf.display()))
    .arg(&input);
    run(c, None, None)?;
    let root = tmp.join("ref");
    let mut c = Command::new("pdftoppm");
    c.args(["-gray", "-singlefile", "-f", "1", "-l", "1"]);
    if bitmap {
        c.args(["-r", &BITMAP_DPI.to_string(), "-aa", "no", "-aaVector", "no"]);
    } else {
        c.args(["-r", &DPI.to_string()]);
    }
    c.arg(&pdf).arg(&root);
    run(c, None, None)?;
    std::fs::read(root.with_extension("pgm")).map_err(|e| format!("pdftoppm wrote no image: {e}"))
}

/// Runs `c` (stdin from `stdin`, stdout to `stdout`), killing it after the step's timeout.
fn run(mut c: Command, stdin: Option<&Path>, stdout: Option<&Path>) -> Result<(), String> {
    let name = c.get_program().to_string_lossy().into_owned();
    c.stdin(match stdin {
        Some(p) => std::fs::File::open(p).map_err(|e| e.to_string())?.into(),
        None => Stdio::null(),
    });
    c.stdout(match stdout {
        Some(p) => std::fs::File::create(p).map_err(|e| e.to_string())?.into(),
        None => Stdio::null(),
    });
    c.stderr(Stdio::null());
    let mut child = c.spawn().map_err(|e| format!("{name}: {e}"))?;
    let start = std::time::Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(s)) if s.success() => return Ok(()),
            Ok(Some(s)) => return Err(format!("{name}: {s}")),
            Ok(None) if start.elapsed() > super::TIMEOUT => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(format!("{name}: timed out"));
            }
            Ok(None) => std::thread::sleep(std::time::Duration::from_millis(5)),
            Err(e) => return Err(format!("{name}: {e}")),
        }
    }
}
