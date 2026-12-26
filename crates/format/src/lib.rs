//! RustFig file formats (layer L2): the Fig format (read 3.0–3.2, write
//! 3.2) and the native `.rustfig` JSON format.

pub mod bridge;
pub mod compress;
pub mod embed;
pub mod fig4;
pub mod fig_colors;
mod fig_read;
mod fig_write;
mod native;

pub use compress::{unpack, unpack_file, Compression, MAX_DECOMPRESSED_BYTES};
pub use fig_read::{read_fig, read_fig_encoded, read_fig_messages, TextEncoding, MAX_NESTING, MAX_TEXT_BYTES};
pub use fig_write::write_fig;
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

/// Document file formats.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FileFormat {
    Fig,
    Native,
}

impl FileFormat {
    /// Guess from a file name's extension.
    pub fn from_path(path: &str) -> Option<FileFormat> {
        let lower = path.to_ascii_lowercase();
        if lower.ends_with(".fig") || lower.ends_with(".xfig") {
            Some(FileFormat::Fig)
        } else if lower.ends_with(".rustfig") {
            Some(FileFormat::Native)
        } else {
            None
        }
    }

    /// Guess from file content.
    pub fn sniff(src: &[u8]) -> Option<FileFormat> {
        let head = src.get(..src.len().min(64)).unwrap_or(src);
        let trimmed: Vec<u8> = head.iter().copied().skip_while(u8::is_ascii_whitespace).collect();
        // Fig 1.3 has no "#FIG" line: it starts with "ppi coord_sys w h".
        if trimmed.starts_with(b"#FIG") || head.first().is_some_and(u8::is_ascii_digit) {
            Some(FileFormat::Fig)
        } else if trimmed.starts_with(b"{") {
            Some(FileFormat::Native)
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
    // or the JSON made the file "unrecognized".
    let src: &[u8] = unpacked.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(&unpacked);
    match FileFormat::sniff(src) {
        Some(FileFormat::Fig) => read_fig_messages(src, TextEncoding::Auto),
        Some(FileFormat::Native) => read_native(src).map(|d| (d, Vec::new())),
        None => match embed::extract_figure(src)? {
            // A PDF, SVG or PNG export with the figure inside (plan E16).
            Some(fig) => read_fig_messages(fig.as_bytes(), TextEncoding::Auto),
            None if embed::is_embedding_container(src) => Err(FormatError::new("no embedded figure in this file")),
            None => Err(FormatError::new(
                "unrecognized file format (expected a Fig or RustFig document)",
            )),
        },
    }
}

/// Serialize a document in the given format.
pub fn write(doc: &Document, format: FileFormat) -> Result<String, FormatError> {
    match format {
        FileFormat::Fig => Ok(write_fig(doc)),
        FileFormat::Native => write_native(doc),
    }
}
