#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! RV3: every document RustFig writes, its own reader reads back whole. Values
//! outside what the reader takes (from native JSON, MCP or a paste) are written
//! inside its ranges; objects the reader would reject are repaired or left out.

use rustfig_format::{read_fig, write_fig};
use rustfig_model::{Document, ObjectKind, PolyKind};

const FIG: &str = "#FIG 3.2
Landscape
Center
Inches
Letter
100.00
Single
-2
1200 2
1 3 0 1 0 7 50 -1 -1 0.000 1 0.0000 1200 1200 300 300 1200 1200 1500 1200
2 1 0 1 0 7 50 -1 -1 0.000 0 0 -1 0 0 2
\t 600 600 1200 600
2 4 0 1 0 7 50 -1 -1 0.000 0 0 7 0 0 5
\t 2400 600 3000 600 3000 1200 2400 1200 2400 600
2 5 0 1 0 -1 50 -1 -1 0.000 0 0 -1 0 0 5
\t0 pic.png
\t 3600 600 4200 600 4200 1200 3600 1200 3600 600
3 0 0 1 0 7 50 -1 -1 0.000 0 0 0 2
\t 600 2400 1200 2400
\t 0.000 0.000
4 0 0 50 -1 0 12 0.0000 4 135 405 1200 3600 abc\\001
";

fn base() -> Document {
    read_fig(FIG.as_bytes()).unwrap()
}

fn count(doc: &Document) -> usize {
    doc.objects.len()
}

/// Writes `doc` and reads it back: the reader must take the whole file.
fn round_trip(doc: &Document) -> Document {
    let text = write_fig(doc);
    read_fig(text.as_bytes()).unwrap_or_else(|e| panic!("{e:?}\n{text}"))
}

#[test]
fn out_of_range_values_are_written_inside_the_readers_ranges() {
    let mut doc = base();
    let n = count(&doc);
    doc.settings.transparent_color =
        rustfig_model::Transparent::Color(rustfig_model::Color::Named(rustfig_model::ColorId(999_999)));
    for o in &mut doc.objects {
        let o = std::sync::Arc::make_mut(o);
        match &mut o.kind {
            ObjectKind::Ellipse(e) => {
                e.direction = 5;
                e.style.thickness = rustfig_model::LineWidth::from_units(-3.0);
                e.style.depth = 5000;
                e.style.area_fill = 99;
                e.style.style_val = -2.0;
            }
            ObjectKind::Polyline(p) if p.kind == PolyKind::ArcBox => p.radius = -4,
            ObjectKind::Polyline(p) => p.style.depth = -7,
            ObjectKind::Spline(s) => s.style.style_val = f64::NAN,
            ObjectKind::Text(t) => {
                t.size = -12.0;
                t.font = 99;
                t.flags = 77;
                t.depth = 4000;
            }
            _ => {}
        }
    }
    let back = round_trip(&doc);
    assert_eq!(count(&back), n);
}

#[test]
fn degenerate_objects_are_repaired_or_left_out() {
    let mut doc = base();
    for o in &mut doc.objects {
        let o = std::sync::Arc::make_mut(o);
        match &mut o.kind {
            // A picture turned by 30 degrees (corners no longer a rectangle) and
            // a zero-size arc-box: the reader rejects both box kinds.
            ObjectKind::Polyline(p) if p.kind == PolyKind::Picture => {
                p.points = vec![
                    rustfig_geom::Point::new(3600.0, 600.0),
                    rustfig_geom::Point::new(4120.0, 900.0),
                    rustfig_geom::Point::new(3820.0, 1420.0),
                    rustfig_geom::Point::new(3300.0, 1120.0),
                ];
            }
            ObjectKind::Polyline(p) if p.kind == PolyKind::ArcBox => {
                p.points = vec![rustfig_geom::Point::new(2400.0, 600.0); 4];
            }
            // No points at all, and a spline of one point.
            ObjectKind::Polyline(p) => p.points.clear(),
            ObjectKind::Spline(s) => s.points.truncate(1),
            _ => {}
        }
    }
    let back = round_trip(&doc);
    let kinds: Vec<String> = back
        .objects
        .iter()
        .map(|o| match &o.kind {
            ObjectKind::Polyline(p) => format!("{:?}", p.kind),
            k => format!("{:?}", std::mem::discriminant(k)),
        })
        .collect();
    // The picture and the arc-box stay (as rectangles); the empty polyline and
    // the one-point spline are gone.
    assert!(kinds.iter().any(|k| k == "Picture"), "{kinds:?}");
    assert!(kinds.iter().any(|k| k == "ArcBox"), "{kinds:?}");
    assert_eq!(count(&back), 4, "{kinds:?}");
}
