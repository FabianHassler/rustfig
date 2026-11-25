//! Release-check step 12, the drawn languages (plan R2b): the outputs C fig2dev makes through
//! ghostscript (PDF, PostScript, the bitmaps, AutoCAD slides). Both outputs are turned into
//! images, PDF and PostScript by poppler at [`DPI`] (PostScript turned into PDF by ghostscript
//! first), bitmaps as they are (netpbm decodes the
//! formats the `image` crate lacks), slides by [`sld`], and scored as the corpus test does (the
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
    /// An EPS, cropped to its bounding box, through ghostscript.
    Eps,
    /// A PostScript page (the first) through ghostscript.
    Ps,
    /// A format the `image` crate reads (PNG, PPM, GIF, JPEG, TIFF).
    Image,
    /// A netpbm program reading the file on stdin and writing PNM.
    Netpbm(&'static str),
    /// An AutoCAD slide as `ppmtoacad` writes it.
    Sld,
}

/// The drawn languages: name, file extension, decoder.
pub const DRAWN: &[(&str, &str, Decode)] = &[
    ("pdf", "pdf", Decode::Pdf),
    ("eps", "eps", Decode::Eps),
    ("ps", "ps", Decode::Ps),
    ("pstex", "pstex", Decode::Eps),
    ("pdftex", "pdftex", Decode::Pdf),
    ("png", "png", Decode::Image),
    ("ppm", "ppm", Decode::Image),
    ("gif", "gif", Decode::Image),
    ("jpeg", "jpg", Decode::Image),
    // Palette TIFFs (C's) are beyond the `image` crate.
    ("tiff", "tif", Decode::Netpbm("tifftopnm")),
    ("pcx", "pcx", Decode::Netpbm("pcxtoppm")),
    ("xbm", "xbm", Decode::Netpbm("xbmtopbm")),
    ("xpm", "xpm", Decode::Netpbm("xpmtoppm")),
    ("sld", "sld", Decode::Sld),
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
    let poppler = |eps: bool| -> Result<Vec<u8>, String> {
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
            if eps {
                c.arg("-dEPSCrop");
            }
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
        Decode::Pdf | Decode::Ps => poppler(false),
        Decode::Eps => poppler(true),
        // A GIF's transparent color (`-t`, or the transparent color of the Fig header) is GIF's
        // own: the reference EPS cannot show it, so the GIF is compared opaque.
        Decode::Image if bytes.starts_with(b"GIF8") => Ok(opaque_gif(bytes)),
        Decode::Image => Ok(bytes.to_vec()),
        Decode::Netpbm(program) => {
            std::fs::write(&input, bytes).map_err(|e| e.to_string())?;
            run(Command::new(program), Some(&input), Some(&output))?;
            std::fs::read(&output).map_err(|e| format!("{program} wrote nothing: {e}"))
        }
        Decode::Sld => sld(bytes),
    }
}

/// `gif` with the transparency flag of every graphic control extension cleared, so that its
/// transparent pixels show their palette color. A malformed file is returned as it was read so far.
fn opaque_gif(gif: &[u8]) -> Vec<u8> {
    let mut out = gif.to_vec();
    // Skips the data sub-blocks starting at `i`; the index after the terminator.
    let sub_blocks = |mut i: usize| -> Option<usize> {
        loop {
            let n = usize::from(*gif.get(i)?);
            i += 1 + n;
            if n == 0 {
                return Some(i);
            }
        }
    };
    let table = |flags: u8| if flags & 0x80 != 0 { 3 << ((flags & 7) + 1) } else { 0 };
    let Some(&flags) = gif.get(10) else {
        return out;
    };
    let mut i = 13 + table(flags);
    while let Some(&b) = gif.get(i) {
        match b {
            0x21 => {
                if gif.get(i + 1) == Some(&0xF9) && gif.get(i + 2) == Some(&4) {
                    if let Some(f) = out.get_mut(i + 3) {
                        *f &= !1;
                    }
                }
                let Some(next) = sub_blocks(i + 2) else { break };
                i = next;
            }
            0x2C => {
                let Some(&f) = gif.get(i + 9) else { break };
                // Descriptor, local table, LZW code size, then the image data.
                let Some(next) = sub_blocks(i + 10 + table(f) + 1) else {
                    break;
                };
                i = next;
            }
            _ => break,
        }
    }
    out
}

/// fig2dev's bitmaps are drawn at 80 pixels per inch (`-m 1`).
const BITMAP_DPI: u32 = 80;

/// Whether `decode` reads a bitmap (or a slide made from one).
pub fn is_bitmap(decode: Decode) -> bool {
    matches!(decode, Decode::Image | Decode::Netpbm(_) | Decode::Sld)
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

/// An AutoCAD slide as written by `ppmtoacad` (header, color changes, one horizontal vector per
/// run, end marker) drawn as a PGM in AutoCAD's palette (fig2dev's `ACAD_COLORS`), in gray:
/// unwritten pixels are color 0, black, which `ppmtoacad` leaves to the screen.
pub fn sld(b: &[u8]) -> Result<Vec<u8>, String> {
    const HEADER: usize = 31;
    if !b.starts_with(b"AutoCAD Slide\r\n\x1a\0") || b.len() < HEADER {
        return Err("not an AutoCAD slide".into());
    }
    let word = |i: usize| -> Option<u16> { Some(u16::from_le_bytes([*b.get(i)?, *b.get(i + 1)?])) };
    let w = usize::from(word(19).ok_or("short header")?) + 1;
    let h = usize::from(word(21).ok_or("short header")?) + 1;
    if w.saturating_mul(h) > 100_000_000 {
        return Err("slide too large".into());
    }
    let mut px = vec![0u8; w * h];
    let mut gray = 0u8;
    let mut i = HEADER;
    loop {
        let v = word(i).ok_or("no end marker")?;
        i += 2;
        match v {
            0xFC00 => break,
            v if v & 0xFF00 == 0xFF00 => {
                let [r, g, b] = fig2dev::scene::sld::ACAD_COLORS
                    .get(usize::from(v & 0xFF))
                    .copied()
                    .unwrap_or_default()
                    .map(u32::from);
                gray = ((r * 299 + g * 587 + b * 114) / 1000) as u8;
            }
            v if v & 0x8000 == 0 => {
                let (y, x2, y2) = (
                    word(i).ok_or("short vector")?,
                    word(i + 2).ok_or("short vector")?,
                    word(i + 4).ok_or("short vector")?,
                );
                i += 6;
                if y != y2 || x2 < v {
                    return Err(format!("not a horizontal run at byte {i}"));
                }
                let row = (h - 1)
                    .checked_sub(usize::from(y))
                    .ok_or_else(|| format!("row {y} outside the slide"))?;
                let line = px.get_mut(row * w..(row + 1) * w).ok_or("row outside the slide")?;
                line.get_mut(usize::from(v)..=usize::from(x2))
                    .ok_or_else(|| format!("run {v}..{x2} outside the slide"))?
                    .fill(gray);
            }
            v => return Err(format!("slide record {v:#06x} not written by ppmtoacad")),
        }
    }
    let mut out = format!("P5\n{w} {h}\n255\n").into_bytes();
    out.extend_from_slice(&px);
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gifs_are_compared_opaque() {
        // Black and white pixels, black transparent (as uno_hand.fig's header asks).
        let rgba = [0, 0, 0, 0, 255, 255, 255, 255, 255, 255, 255, 255, 0, 0, 0, 0];
        let mut gif = Vec::new();
        image::codecs::gif::GifEncoder::new(&mut gif)
            .encode(&rgba, 2, 2, image::ExtendedColorType::Rgba8)
            .unwrap();
        let decode = |b: &[u8]| {
            image::load_from_memory_with_format(b, image::ImageFormat::Gif)
                .unwrap()
                .to_rgba8()
        };
        assert_eq!(decode(&gif).get_pixel(0, 0).0[3], 0);
        let opaque = decode(&opaque_gif(&gif));
        assert_eq!(opaque.get_pixel(0, 0).0, [0, 0, 0, 255]);
        assert_eq!(opaque.get_pixel(1, 0).0, [255, 255, 255, 255]);
        // Truncated files come back unchanged and do not panic.
        for n in 0..gif.len() {
            assert_eq!(opaque_gif(&gif[..n]).len(), n);
        }
    }

    #[test]
    fn slides_draw_their_runs() {
        let mut s = b"AutoCAD Slide\r\n\x1a\0".to_vec();
        s.extend_from_slice(&[86, 2]);
        for v in [3u16, 1] {
            s.extend_from_slice(&v.to_le_bytes());
        }
        s.extend_from_slice(&[0; 8]);
        for v in [0xFF07u16, 1, 1, 3, 1, 0xFF01, 0, 0, 0, 0, 0xFC00] {
            s.extend_from_slice(&v.to_le_bytes());
        }
        let p = sld(&s).unwrap();
        assert!(p.starts_with(b"P5\n4 2\n255\n"));
        let px = &p[p.len() - 8..];
        // Row y = 1 is the top row; y = 0 the bottom one.
        // Color 7 is white, color 1 red (gray 76).
        assert_eq!(px, [0, 255, 255, 255, 76, 0, 0, 0]);
        assert!(sld(&s[..s.len() - 2]).is_err());
        assert!(sld(b"AutoCAD Slide\r\n\x1a\0").is_err());
    }
}
