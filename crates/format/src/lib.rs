//! RustFig file formats (layer L2): the Fig format (read 3.0–3.2, write
//! 3.2), and the lossless JSON copy the recovery folder keeps (never a
//! user's file: `.rustfig` was removed in 0.9.0).

pub mod bridge;
pub mod compress;
pub mod embed;
pub mod fig4;
pub mod fig_colors;
mod fig_read;
mod fig_write;
pub mod figz;
mod native;
pub mod text_layout;

pub use compress::{unpack, unpack_file, Compression, MAX_DECOMPRESSED_BYTES};
pub use fig_read::{read_fig, read_fig_encoded, read_fig_messages, TextEncoding, MAX_NESTING, MAX_TEXT_BYTES};
pub use fig_write::{fig32_changes, write_fig};
pub use native::{read_native, write_native, NATIVE_VERSION};

use rustfig_geom::Point;
use rustfig_model::{Document, PolyKind};
use std::fmt;

/// The points of a line as the file stores them, whole units. A box,
/// arc-box or picture narrower than a unit in the model keeps one unit
/// across instead of rounding to nothing: xfig's reader deletes zero-size
/// boxes, so the figure would lose it on reading (a duplicate moved by
/// a fraction did).
pub(crate) fn file_points(kind: PolyKind, pts: &[Point]) -> Vec<Point> {
    let r = |v: f64| if v.is_finite() { v.round() } else { 0.0 };
    let mut out: Vec<Point> = pts.iter().map(|p| Point::new(r(p.x), r(p.y))).collect();
    if !kind.is_rect() {
        return out;
    }
    let span = |f: fn(&Point) -> f64, v: &[Point]| {
        v.iter()
            .map(f)
            .fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), x| (a.min(x), b.max(x)))
    };
    for axis in 0..2 {
        let get: fn(&Point) -> f64 = if axis == 0 { |p| p.x } else { |p| p.y };
        let (lo, hi) = span(get, pts);
        let (rlo, rhi) = span(get, &out);
        if hi > lo && hi.is_finite() && lo.is_finite() && rlo == rhi {
            let mid = (lo + hi) / 2.0;
            for (p, q) in pts.iter().zip(out.iter_mut()) {
                if get(p) > mid {
                    if axis == 0 {
                        q.x += 1.0;
                    } else {
                        q.y += 1.0;
                    }
                }
            }
        }
    }
    out
}

/// Largest file accepted by [`read_any`] (bytes).
pub const MAX_FILE_BYTES: usize = 512 << 20;

/// A parse or serialization error.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FormatError {
    /// 1-based line number, 0 if unknown.
    pub line: usize,
    pub message: String,
}

impl FormatError {
    pub fn new(message: impl Into<String>) -> Self {
        FormatError {
            line: 0,
            message: message.into(),
        }
    }

    pub fn at(line: usize, message: impl Into<String>) -> Self {
        FormatError {
            line,
            message: message.into(),
        }
    }
}

impl fmt::Display for FormatError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.line > 0 {
            write!(f, "line {}: {}", self.line, self.message)
        } else {
            f.write_str(&self.message)
        }
    }
}

impl std::error::Error for FormatError {}

/// Whether a Fig file's header names Fig 4 or later (`#FIG 4.0`).
pub fn is_fig4(src: &[u8]) -> bool {
    src.strip_prefix(b"#FIG ")
        .and_then(|r| r.iter().position(|c| !c.is_ascii_digit()).map(|n| r.get(..n)))
        .flatten()
        .and_then(|d| std::str::from_utf8(d).ok()?.parse::<u32>().ok())
        .is_some_and(|major| major >= 4)
}

/// Document file formats.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FileFormat {
    /// A plain figure: Fig 4 text (V6). Fig 3.2 is written by
    /// [`write_fig`], File > Export's "Fig 3.2 (xfig)".
    Fig,
    /// The packed figure, `.figz` (a zip: the figure and its pictures).
    Figz,
}

impl FileFormat {
    /// Guess from a file name's extension.
    pub fn from_path(path: &str) -> Option<FileFormat> {
        let lower = path.to_ascii_lowercase();
        if lower.ends_with(".figz") {
            Some(FileFormat::Figz)
        } else if lower.ends_with(".fig") || lower.ends_with(".xfig") {
            Some(FileFormat::Fig)
        } else {
            None
        }
    }

    /// Guess from file content.
    pub fn sniff(src: &[u8]) -> Option<FileFormat> {
        if figz::is_zip(src) {
            return Some(FileFormat::Figz);
        }
        let head = src.get(..src.len().min(64)).unwrap_or(src);
        let trimmed: Vec<u8> = head.iter().copied().skip_while(u8::is_ascii_whitespace).collect();
        // Fig 1.3 has no "#FIG" line: it starts with "ppi coord_sys w h".
        if trimmed.starts_with(b"#FIG") || head.first().is_some_and(u8::is_ascii_digit) {
            Some(FileFormat::Fig)
        } else {
            None
        }
    }
}

/// Read a document in any supported format (detected from the content).
pub fn read_any(src: &[u8]) -> Result<Document, FormatError> {
    read_any_messages(src).map(|(doc, _)| doc)
}

/// Like [`read_any`], with fig2dev's messages for a Fig file (what its
/// reader repaired or skipped).
pub fn read_any_messages(src: &[u8]) -> Result<(Document, Vec<String>), FormatError> {
    if src.len() > MAX_FILE_BYTES {
        return Err(FormatError::new("file is too large"));
    }
    // A compressed Fig file (.fig.gz, .Z, .bz2, .xz) reads as the Fig inside.
    let unpacked = unpack(src, false)?;
    // A UTF-8 byte-order mark (Windows editors write one) before "#FIG"
    // made the file "unrecognized".
    let src: &[u8] = unpacked.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(&unpacked);
    match FileFormat::sniff(src) {
        Some(FileFormat::Figz) => figz::read_figz(src),
        // Fig 4 (KDL); Fig 3.2 and older through fig2dev's reader.
        Some(FileFormat::Fig) if is_fig4(src) => fig4::read_fig4(src),
        Some(FileFormat::Fig) => read_fig_messages(src, TextEncoding::Auto),
        None => match embed::extract_figure(src)? {
            // A PDF, SVG or PNG export with the figure inside (plan E16).
            Some(fig) if is_fig4(fig.as_bytes()) => fig4::read_fig4(fig.as_bytes()),
            Some(fig) => read_fig_messages(fig.as_bytes(), TextEncoding::Auto),
            None if embed::is_embedding_container(src) => Err(FormatError::new("no embedded figure in this file")),
            None => Err(FormatError::new("unrecognized file format (expected a Fig file)")),
        },
    }
}

/// Serialize a document in the given format.
pub fn write(doc: &Document, format: FileFormat) -> Result<String, FormatError> {
    match format {
        FileFormat::Fig => Ok(fig4::write_fig4(doc)),
        FileFormat::Figz => Err(FormatError::new("a packed figure is bytes: use write_bytes")),
    }
}

/// Serialize a document as the file's bytes (text formats as UTF-8).
pub fn write_bytes(doc: &Document, format: FileFormat) -> Result<Vec<u8>, FormatError> {
    match format {
        FileFormat::Figz => figz::write_figz(doc),
        FileFormat::Fig => Ok(fig4::write_fig4(doc).into_bytes()),
    }
}
