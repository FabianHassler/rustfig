//! The writers behind one entry point: a scene, the page it covers and the
//! settings of the language, written as PDF, SVG or one of the bitmap
//! languages (PNG, JPEG, TIFF).
//
// Ported from fig2dev dev/genbitmaps.c (bitmap size and smoothing) and
// dev/genps.c (pages) (xfig license, see LICENSE-xfig).

use super::{bitmaps, pattern, pdf, raster, svg, Rgba, Scene};
use rustfig_base::geom::Rect;
use std::collections::BTreeMap;

/// Export formats rendered from a scene.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExportFormat {
    Svg,
    Pdf,
    Png,
    Jpeg,
    Tiff,
}

impl ExportFormat {
    pub fn from_name(s: &str) -> Option<ExportFormat> {
        match s.to_ascii_lowercase().trim_start_matches('.') {
            "svg" => Some(ExportFormat::Svg),
            "pdf" => Some(ExportFormat::Pdf),
            "png" => Some(ExportFormat::Png),
            "jpeg" | "jpg" => Some(ExportFormat::Jpeg),
            "tiff" | "tif" => Some(ExportFormat::Tiff),
            _ => None,
        }
    }

    pub fn from_path(path: &str) -> Option<ExportFormat> {
        let ext = path.rsplit_once('.').map(|(_, e)| e)?;
        ExportFormat::from_name(ext)
    }

    pub fn extension(self) -> &'static str {
        match self {
            ExportFormat::Svg => "svg",
            ExportFormat::Pdf => "pdf",
            ExportFormat::Png => "png",
            ExportFormat::Jpeg => "jpg",
            ExportFormat::Tiff => "tif",
        }
    }

    /// Whether it is a bitmap.
    pub fn is_bitmap(self) -> bool {
        !matches!(self, ExportFormat::Svg | ExportFormat::Pdf)
    }

    /// Whether the output is text (the rest is binary).
    pub fn is_text(self) -> bool {
        self == ExportFormat::Svg
    }
}

/// An EPS picture's content, for embedding (fig2dev's `read_eps`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EmbeddedEps {
    /// The name fig2dev writes in its comments.
    pub title: String,
    /// The bounding box, in points.
    pub llx: i32,
    pub lly: i32,
    pub urx: i32,
    pub ury: i32,
    /// The PostScript (without a DOS EPS header).
    pub ps: Vec<u8>,
    /// A JPEG file: `ps` is empty, the EPS writer passes the compressed
    /// data on as genps does (`JPEGtoPS`).
    pub jpeg: Option<EmbeddedJpeg>,
}

/// A JPEG picture for the PostScript writers to pass through.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EmbeddedJpeg {
    pub info: crate::util::readjpg::JpegInfo,
    /// The file's bytes.
    pub data: Vec<u8>,
}

/// The program name and version fig2dev writes into its headers
/// (`%%Creator`, the PDF's `/Creator`, SVG's `Creator` comment).
pub const CREATOR: &str = "fig2dev Version 3.2.9a";

/// What the headers of EPS, PostScript, PDF and SVG say besides the
/// drawing (genps_start, gensvg_start; genpdf takes it from genps's DSC
/// comments through ghostscript).
#[derive(Debug, Clone, Default)]
pub struct Meta<'a> {
    /// `%%Title` and the PDF's `/Title`: `-n`, else the input file's name,
    /// else "stdin".
    pub title: String,
    /// The creation date (UTC); `None` leaves the date lines out.
    pub date: Option<crate::util::creationdate::DateTime>,
    /// `%%Magnification` of PostScript (metric figures corrected).
    pub magnification: f64,
    /// The figure's magnification as SVG's `Magnification` comment has it.
    pub mag: f64,
    /// The whole-figure comments (PostScript and SVG copy them).
    pub comments: &'a [String],
    /// EPS clips the drawing to its `%%BoundingBox` (a fixed export box,
    /// `Ctx::user_bounds`, with objects reaching past it). Not in fig2dev.
    pub clip: bool,
}

/// Region covered by an export: the drawing's bounds plus the margin.
pub fn export_bounds(scene: &Scene, margin: f64) -> Rect {
    let m = if margin.is_finite() {
        margin.clamp(0.0, 1.0e7)
    } else {
        0.0
    };
    scene.bbox().expand(m)
}

/// The page a scene is written on and the language's settings.
#[derive(Debug, Clone)]
pub struct Page<'a> {
    /// The region written, in Fig units.
    pub bounds: Rect,
    /// Magnification, including the metric correction.
    pub scale: f64,
    /// Background color; `None` is transparent (bitmaps) or none.
    pub background: Option<Rgba>,
    /// The header data of EPS, PostScript, PDF and SVG output.
    pub meta: Meta<'a>,
    /// EPS pictures (drawn by ghostscript as PDF), by the picture's file name.
    pub embedded_eps: &'a BTreeMap<String, EmbeddedEps>,
    /// Bitmap resolution at 100 % (pixels per inch).
    pub dpi: f64,
    /// Bitmap smoothing: `None` antialiased, else genbitmaps' `-S`
    /// (0 and 1 hard edges, 2 and 4 supersampled).
    pub smoothing: Option<u32>,
    /// JPEG quality (`-q`).
    pub quality: Option<u8>,
    /// PDF page mode: the paper and the figure's places on it (`-L pdf`
    /// with `-P` or `-z`).
    pub layout: Option<super::PageLayout>,
    /// The PDF version 1.n (`-Y`).
    pub pdf_minor: u8,
    /// PNG: composite over white and write no alpha channel (fig2dev's
    /// PNG comes from ghostscript's opaque image).
    pub opaque: bool,
    /// SVG `-z`: the paper's width and height in points.
    pub svg_paper: Option<(i32, i32)>,
}

/// Write `scene` on `page` in `format`.
pub fn write(scene: &Scene, format: ExportFormat, page: &Page<'_>) -> Result<Vec<u8>, String> {
    write_with_notes(scene, format, page).map(|(bytes, _)| bytes)
}

/// [`write`], and the messages fig2dev prints on stderr while writing.
pub fn write_with_notes(
    scene: &Scene,
    format: ExportFormat,
    page: &Page<'_>,
) -> Result<(Vec<u8>, Vec<String>), String> {
    let (bounds, scale, bg) = (&page.bounds, page.scale, page.background);
    let notes = Vec::new();
    let bytes = match format {
        ExportFormat::Svg => svg::to_svg_page(scene, bounds, scale, bg, page.svg_paper, &page.meta).into_bytes(),
        ExportFormat::Pdf => pdf::to_pdf_pages(
            scene,
            bounds,
            scale,
            bg,
            &page.meta,
            page.layout.as_ref(),
            page.pdf_minor,
            page.embedded_eps,
        ),
        ExportFormat::Png | ExportFormat::Jpeg | ExportFormat::Tiff => {
            let dpi = if page.dpi.is_finite() {
                page.dpi.clamp(1.0, 4800.0)
            } else {
                150.0
            };
            let px_per_fig = dpi / 1200.0 * scale;
            // genbitmaps sizes the image as `(int)(size + 0.9)`.
            let (w, h) = raster::checked_size(
                (bounds.width() * px_per_fig + 0.9).floor(),
                (bounds.height() * px_per_fig + 0.9).floor(),
            )?;
            let smoothing = match page.smoothing {
                None => raster::Smoothing::Antialias,
                Some(0 | 1) => raster::Smoothing::None,
                Some(k) => raster::Smoothing::Supersample(k),
            };
            let pm = raster::render_sized(
                scene,
                bounds,
                px_per_fig,
                (w, h),
                bg,
                pattern::PatternFrame::export(bounds, scale),
                smoothing,
            )?;
            if format == ExportFormat::Png && page.opaque {
                raster::encode_png_over_white(&pm)?
            } else if format == ExportFormat::Png {
                raster::encode_png(&pm)?
            } else {
                bitmaps::encode(
                    format,
                    &pm,
                    &bitmaps::Encoding {
                        quality: page.quality.unwrap_or(bitmaps::DEFAULT_JPEG_QUALITY),
                        dpi,
                    },
                )?
            }
        }
    };
    Ok((bytes, notes))
}
