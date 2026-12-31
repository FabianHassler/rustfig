//! RustFig's application icon (plan W9 d): an original drawing made for
//! RustFig, generated in code and rendered by RustFig's own rasterizer, so
//! there is no image file. It shows a rounded square in rust (the brand
//! color) with a gentle top-to-bottom light, a soft drop shadow, and on it
//! one bold white spline with square anchor points: the vector drawing
//! tool's curve with its control points, as xfig draws them. From 48 px up
//! the tile is inset (macOS style) with its shadow; smaller sizes fill the
//! whole canvas and drop the fine details so that 16 px stays readable.
//! The light and the shadow are applied to the rendered pixels (the
//! rasterizer fills with flat colors). MIT OR Apache-2.0, like the code.

use rustfig_geom::{Affine, Point};
use rustfig_model::{
    CapStyle, Color, Document, JoinStyle, LineKind, Object, ObjectKind, PolyKind, Polyline, Rgb, Spline, SplineKind,
    Style,
};
use rustfig_render::raster::{rasterize, Pixmap, RasterOptions};
use rustfig_render::SceneOptions;
use std::sync::Arc;

/// The drawing's side in Fig units (one icon "pixel" at 64 px = 15 units).
const SIDE: f64 = 64.0 * 15.0;

const RUST: Color = Color::Value(Rgb::new(0xd9, 0x6a, 0x2b));
const WHITE: Color = Color::Value(Rgb::new(0xff, 0xfc, 0xf8));
const INK: Color = Color::Value(Rgb::new(0x3a, 0x22, 0x18));

/// A style at `depth` (xfig draws higher depths first; within one depth it
/// draws ellipses before polylines, so the layers need their own depths).
fn st(depth: i32, pen: Color, thickness: f64, fill: Option<Color>) -> Style {
    Style {
        depth,
        line: LineKind::Solid,
        thickness: rustfig_model::LineWidth::from_units(thickness),
        pen_color: pen,
        fill_color: fill.unwrap_or(Color::WHITE),
        area_fill: if fill.is_some() { 20 } else { -1 },
        cap: CapStyle::Round,
        join: JoinStyle::Round,
        ..Style::default()
    }
}

/// Where the tile lies on the 64-unit grid: `(first, last, corner radius)`.
fn tile(compact: bool) -> (f64, f64, f64) {
    if compact {
        (1.0, 63.0, 14.0)
    } else {
        (6.0, 58.0, 12.0)
    }
}

fn drawing(compact: bool) -> Document {
    let (t0, t1, radius) = tile(compact);
    // The content is designed for the inset tile; the full-canvas tile gets it a bit smaller.
    let k = if compact { 0.9 } else { 1.0 };
    let q = |x: f64, y: f64| Point::new((32.0 + (x - 32.0) * k) * 15.0, (32.0 + (y - 32.0) * k) * 15.0);
    let mut objs = Vec::new();
    // The rounded square.
    let mut bg = Polyline::new(
        PolyKind::ArcBox,
        st(60, RUST, 0.0, Some(RUST)),
        vec![
            Point::new(t0 * 15.0, t0 * 15.0),
            Point::new(t1 * 15.0, t0 * 15.0),
            Point::new(t1 * 15.0, t1 * 15.0),
            Point::new(t0 * 15.0, t1 * 15.0),
        ],
    );
    bg.radius = radius.round() as i32; // 1/80 inch, as Fig radii are
    objs.push(ObjectKind::Polyline(bg));
    let anchors = [q(14.0, 40.0), q(50.0, 24.0)];
    // The bold spline.
    objs.push(ObjectKind::Spline(Spline::new(
        SplineKind::Interpolated,
        false,
        st(30, WHITE, if compact { 8.5 } else { 6.5 } * k, None),
        vec![anchors[0], q(26.0, 24.0), q(38.0, 40.0), anchors[1]],
    )));
    // The square anchors, drawn over the ends.
    let half = if compact { 6.6 } else { 4.6 } * k * 15.0;
    for c in anchors {
        objs.push(ObjectKind::Polyline(Polyline::new(
            PolyKind::Box,
            st(20, INK, if compact { 1.6 } else { 2.2 } * k, Some(WHITE)),
            vec![
                Point::new(c.x - half, c.y - half),
                Point::new(c.x + half, c.y - half),
                Point::new(c.x + half, c.y + half),
                Point::new(c.x - half, c.y + half),
            ],
        )));
    }
    let mut doc = Document::new();
    doc.objects = objs.into_iter().map(|k| Arc::new(Object::new(k))).collect();
    doc
}

/// Blurs the alpha plane `a` (`size` square) with three box passes of `r`.
fn blur(a: &mut Vec<f32>, size: usize, r: usize) {
    if r == 0 || size == 0 {
        return;
    }
    let mut tmp = vec![0.0f32; a.len()];
    let norm = 1.0 / (2 * r + 1) as f32;
    for _ in 0..3 {
        for vertical in [false, true] {
            for line in 0..size {
                let at = |i: usize| if vertical { i * size + line } else { line * size + i };
                let get = |buf: &[f32], i: isize| -> f32 {
                    if i < 0 || i >= size as isize {
                        0.0
                    } else {
                        buf.get(at(i as usize)).copied().unwrap_or(0.0)
                    }
                };
                let mut sum: f32 = (-(r as isize)..=r as isize).map(|d| get(a, d)).sum();
                for i in 0..size {
                    if let Some(o) = tmp.get_mut(at(i)) {
                        *o = sum * norm;
                    }
                    sum += get(a, i as isize + r as isize + 1) - get(a, i as isize - r as isize);
                }
            }
            std::mem::swap(a, &mut tmp);
        }
    }
}

/// The light on the tile (a gentle gradient, brighter at the top) and, for
/// a tile that is inset, its soft drop shadow, on straight RGBA.
fn finish(px: &mut [u8], size: usize, compact: bool) {
    let (t0, t1, _) = tile(compact);
    let unit = size as f32 / 64.0;
    let (top, span) = (t0 as f32 * unit, ((t1 - t0) as f32 * unit).max(1.0));
    for (i, p) in px.as_chunks_mut::<4>().0.iter_mut().enumerate() {
        if p[3] == 0 {
            continue;
        }
        let u = (((i / size) as f32 + 0.5 - top) / span).clamp(0.0, 1.0);
        let k = 0.5 - u;
        let (to, amount) = if k > 0.0 { (255.0, k * 0.5) } else { (0.0, -k * 0.28) };
        for c in p.iter_mut().take(3) {
            let v = f32::from(*c);
            *c = (v + (to - v) * amount).round().clamp(0.0, 255.0) as u8;
        }
    }
    if compact {
        return;
    }
    let mut a: Vec<f32> = px.as_chunks::<4>().0.iter().map(|p| f32::from(p[3]) / 255.0).collect();
    let dy = (unit * 1.2).round() as usize;
    a.rotate_right(dy * size);
    blur(&mut a, size, (unit * 1.6).round() as usize);
    for (p, s) in px.as_chunks_mut::<4>().0.iter_mut().zip(a) {
        let s = s * 0.38;
        let pa = f32::from(p[3]) / 255.0;
        let out = pa + s * (1.0 - pa);
        if out <= 0.0 {
            continue;
        }
        for c in p.iter_mut().take(3) {
            *c = (f32::from(*c) * pa / out).round().clamp(0.0, 255.0) as u8;
        }
        p[3] = (out * 255.0).round().clamp(0.0, 255.0) as u8;
    }
}

/// The icon as straight (not premultiplied) RGBA, `size` pixels square.
pub fn rgba(size: u32) -> Option<Vec<u8>> {
    let size = size.clamp(16, 1024);
    let compact = size < 48;
    let scene = rustfig_render::build_scene(&drawing(compact), &SceneOptions::default());
    let mut pm = Pixmap::new(size, size)?;
    let k = f64::from(size) / SIDE;
    rasterize(
        &scene,
        &mut pm,
        &RasterOptions {
            transform: Affine::scale(k, k),
            min_line_px: 1.0,
            adjust_px: 0.0,
            pattern: rustfig_render::pattern::PatternFrame::screen(),
        },
    );
    // tiny-skia keeps premultiplied alpha; window icons want it straight.
    let mut out = pm.data().to_vec();
    for px in out.as_chunks_mut::<4>().0.iter_mut() {
        let a = u32::from(px.get(3).copied().unwrap_or(0));
        if a > 0 && a < 255 {
            for c in px.iter_mut().take(3) {
                *c = ((u32::from(*c) * 255 + a / 2) / a).min(255) as u8;
            }
        }
    }
    finish(&mut out, size as usize, compact);
    Some(out)
}

/// The window icon.
pub fn icon_data() -> Option<egui::IconData> {
    let size = 256;
    Some(egui::IconData {
        rgba: rgba(size)?,
        width: size,
        height: size,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn icon_renders_with_its_colors() {
        let px = rgba(256).unwrap();
        assert_eq!(px.len(), 256 * 256 * 4);
        let at = |x: usize, y: usize| &px[(y * 256 + x) * 4..(y * 256 + x) * 4 + 4];
        assert_eq!(at(0, 0)[3], 0, "transparent outside the shadow");
        assert!(at(128, 120)[3] == 255, "the tile is opaque");
        assert!(at(128, 250)[3] < 100, "the shadow fades out");
        let small = rgba(16).unwrap();
        assert_eq!(small.len(), 16 * 16 * 4);
        assert_eq!(small[(8 * 16 + 1) * 4 + 3], 255, "small sizes fill the canvas");
        assert!(icon_data().is_some());
    }

    /// Writes the icon for review: `RUSTFIG_APP_ICON=icon.png cargo test
    /// -p rustfig-ui-egui --lib app_icon_png -- --ignored`.
    #[test]
    #[ignore]
    fn app_icon_png() {
        let path = std::env::var("RUSTFIG_APP_ICON").unwrap_or_else(|_| "app_icon.png".into());
        let mut pm = Pixmap::new(256, 256).unwrap();
        pm.data_mut().copy_from_slice(&rgba(256).unwrap());
        pm.save_png(path).unwrap();
    }
}
