//! The bitmap languages (`-L jpeg|tiff`; PNG is in [`super::raster`]) from
//! RustFig's own raster renderer, without ghostscript or netpbm.
//!
//! fig2dev's `genbitmaps.c` wrote EPS, rendered it with ghostscript at
//! 80 dpi times the magnification and piped the pixmap through netpbm. Here
//! the scene is rasterized by [`super::raster`] (the size, border and
//! smoothing follow genbitmaps; see [`super::output`]) and encoded below
//! with the `image` crate, composed over white as ghostscript's images are.
//
// Ported from fig2dev dev/genbitmaps.c (xfig license, see LICENSE-xfig).

use super::raster::Pixmap;
use super::ExportFormat;
use std::io::Cursor;

/// fig2dev's JPEG quality without `-q`.
pub const DEFAULT_JPEG_QUALITY: u8 = 75;

/// Settings of the encoders.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Encoding {
    /// JPEG quality, 1 to 100.
    pub quality: u8,
    /// The output resolution in pixels per inch (no format records it now).
    pub dpi: f64,
}

impl Default for Encoding {
    fn default() -> Self {
        Encoding {
            quality: DEFAULT_JPEG_QUALITY,
            dpi: 80.0,
        }
    }
}

/// Encode a rendered pixmap as JPEG or TIFF.
pub fn encode(format: ExportFormat, pm: &Pixmap, enc: &Encoding) -> Result<Vec<u8>, String> {
    let (w, h) = (pm.width(), pm.height());
    let rgb = rgb_over_white(pm)?;
    match format {
        ExportFormat::Jpeg => {
            let mut out = Vec::new();
            image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, enc.quality.clamp(1, 100))
                .encode(&rgb, w, h, image::ExtendedColorType::Rgb8)
                .map_err(|e| format!("JPEG: {e}"))?;
            Ok(out)
        }
        ExportFormat::Tiff => {
            let mut out = Cursor::new(Vec::new());
            image::ImageEncoder::write_image(
                image::codecs::tiff::TiffEncoder::new(&mut out),
                &rgb,
                w,
                h,
                image::ExtendedColorType::Rgb8,
            )
            .map_err(|e| format!("TIFF: {e}"))?;
            Ok(out.into_inner())
        }
        other => Err(format!("{} is not a bitmap language", other.extension())),
    }
}

/// The pixmap's RGB bytes, composed over white.
pub fn rgb_over_white(pm: &Pixmap) -> Result<Vec<u8>, String> {
    let mut out = super::raster::try_with_capacity(pm.data().len() / 4 * 3)?;
    for &[r, g, b, a] in pm.data().as_chunks::<4>().0 {
        // Premultiplied color over white: c + (1 − a) · 255.
        let rest = 255 - a;
        out.extend_from_slice(&[r.saturating_add(rest), g.saturating_add(rest), b.saturating_add(rest)]);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tiny_skia::{Color, Paint, Rect as SkRect, Transform};

    /// 11×5: red on the left (x < 4), transparent elsewhere, one blue pixel at (8, 2).
    fn sample() -> Pixmap {
        let mut pm = Pixmap::new(11, 5).unwrap();
        let mut paint = Paint::default();
        paint.set_color(Color::from_rgba8(255, 0, 0, 255));
        pm.fill_rect(
            SkRect::from_xywh(0.0, 0.0, 4.0, 5.0).unwrap(),
            &paint,
            Transform::identity(),
            None,
        );
        paint.set_color(Color::from_rgba8(0, 0, 255, 255));
        pm.fill_rect(
            SkRect::from_xywh(8.0, 2.0, 1.0, 1.0).unwrap(),
            &paint,
            Transform::identity(),
            None,
        );
        pm
    }

    fn expected(x: u32, y: u32) -> [u8; 3] {
        if x < 4 {
            [255, 0, 0]
        } else if (x, y) == (8, 2) {
            [0, 0, 255]
        } else {
            [255, 255, 255]
        }
    }

    fn enc(format: ExportFormat) -> Vec<u8> {
        encode(format, &sample(), &Encoding::default()).unwrap()
    }

    fn check_exact(img: &image::RgbImage) {
        assert_eq!(img.dimensions(), (11, 5));
        for (x, y, p) in img.enumerate_pixels() {
            assert_eq!(p.0, expected(x, y), "({x}, {y})");
        }
    }

    #[test]
    fn transparent_pixels_become_white() {
        let rgb = rgb_over_white(&sample()).unwrap();
        assert_eq!(rgb.len(), 11 * 5 * 3);
        assert_eq!(rgb.get(..3), Some(&[255, 0, 0][..]));
        assert_eq!(rgb.get(3 * 10..3 * 11), Some(&[255, 255, 255][..]));
    }

    #[test]
    fn tiff_round_trips_exactly() {
        let img = image::load_from_memory_with_format(&enc(ExportFormat::Tiff), image::ImageFormat::Tiff).unwrap();
        check_exact(&img.to_rgb8());
    }

    #[test]
    fn jpeg_quality_changes_the_size() {
        let mut pm = Pixmap::new(64, 64).unwrap();
        for (i, p) in pm.data_mut().as_chunks_mut::<4>().0.iter_mut().enumerate() {
            let v = (i * 37 % 251) as u8;
            p.copy_from_slice(&[v, v / 2, 255 - v, 255]);
        }
        let jpeg = |q| {
            encode(
                ExportFormat::Jpeg,
                &pm,
                &Encoding {
                    quality: q,
                    ..Encoding::default()
                },
            )
            .unwrap()
        };
        let (lo, hi) = (jpeg(10), jpeg(95));
        assert!(lo.len() < hi.len(), "{} {}", lo.len(), hi.len());
        let img = image::load_from_memory_with_format(&jpeg(75), image::ImageFormat::Jpeg).unwrap();
        assert_eq!((img.width(), img.height()), (64, 64));
        // The sample's red stays red.
        let img = image::load_from_memory_with_format(&enc(ExportFormat::Jpeg), image::ImageFormat::Jpeg)
            .unwrap()
            .to_rgb8();
        let p = img.get_pixel(1, 1).0;
        assert!(p[0] > 200 && p[1] < 60 && p[2] < 60, "{p:?}");
    }

    #[test]
    fn vector_formats_are_refused() {
        assert!(encode(ExportFormat::Svg, &sample(), &Encoding::default()).is_err());
    }
}
