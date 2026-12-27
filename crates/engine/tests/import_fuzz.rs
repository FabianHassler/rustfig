#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! Opening or merging arbitrary data must never panic.

use proptest::prelude::*;
use rustfig_engine::Engine;
use serde_json::json;

/// A PDF, an SVG and a PNG export with the figure embedded.
fn embedded_bases() -> &'static Vec<Vec<u8>> {
    static BASES: std::sync::OnceLock<Vec<Vec<u8>>> = std::sync::OnceLock::new();
    BASES.get_or_init(|| {
        let mut e = Engine::new();
        e.execute("shape.rectangle", &json!({"x": 0, "y": 0, "width": 600, "height": 300}))
            .unwrap();
        ["pdf", "svg", "png"]
            .iter()
            .map(|f| {
                let dir = std::env::temp_dir().join(format!("rustfig-e16-fuzz-{}", std::process::id()));
                std::fs::create_dir_all(&dir).unwrap();
                let path = dir.join(format!("f.{f}"));
                e.execute("file.export", &json!({"path": path.to_str().unwrap(), "embed": true}))
                    .unwrap();
                std::fs::read(path).unwrap()
            })
            .collect()
    })
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(256))]
    #[test]
    fn open_and_merge_random(data in "(#FIG 3\\.2\n)?[ -~\n]{0,600}") {
        let mut e = Engine::new();
        let _ = e.execute("file.open_data", &json!({"data": data}));
        let _ = e.execute("file.merge_data", &json!({"data": data}));
        let _ = e.execute("file.export_data", &json!({"format": "svg"}));
    }

    /// Fig 1.3 to 2.1 go through fig2dev's reader (G1).
    #[test]
    fn open_old_formats_random(
        head in "(#FIG 2\\.1\n80 2\n|#FIG 2\\.0\n80 2\n|#FIG 1\\.4\n1200 2\n|80 2 9 9\n)",
        body in "([0-9 \\-]{0,40}\n|9999 9999\n|4 0 -1 0 0 0 12 0\\.0 4 9 30 10 150 [ -~]{0,10}\\x01\n){0,30}",
    ) {
        let data = format!("{head}{body}");
        let mut e = Engine::new();
        let before = e.doc().clone();
        match e.execute("file.open_data", &json!({"data": data})) {
            Ok(_) => {
                let _ = e.execute("file.save_data", &json!({"format": "fig"}));
                let _ = e.execute("file.export_data", &json!({"format": "pdf"}));
                let _ = e.execute("file.export_data", &json!({"format": "pict2e"}));
            }
            Err(_) => prop_assert_eq!(e.doc(), &before),
        }
        let _ = e.execute("file.merge_data", &json!({"data": data}));
    }

    /// PDF and EPS pictures (B15): hostile bytes after the signatures never
    /// panic, on the canvas or in an export.
    #[test]
    fn hostile_pdf_and_eps_pictures(
        head in "(%PDF-1\\.[0-7]\n|%!PS-Adobe-3\\.0 EPSF-3\\.0\n%%BoundingBox: [0-9 ]{0,12}\n)",
        body in proptest::collection::vec(any::<u8>(), 0..400),
    ) {
        let dir = std::env::temp_dir().join(format!("rustfig-b15-fuzz-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let mut bytes = head.into_bytes();
        bytes.extend_from_slice(&body);
        let file = dir.join(if bytes.starts_with(b"%PDF") { "h.pdf" } else { "h.eps" });
        std::fs::write(&file, &bytes).unwrap();
        let _ = rustfig_engine::import::load_picture(&file);
        let fig = format!(
            "#FIG 3.2\nLandscape\nCenter\nInches\nLetter\n100.00\nSingle\n-2\n1200 2\n\
             2 5 0 1 0 -1 50 -1 -1 0.000 0 0 -1 0 0 5\n\t0 {}\n\t 0 0 2400 0 2400 1200 0 1200 0 0\n",
            file.display()
        );
        let mut e = Engine::new();
        if e.execute("file.open_data", &json!({"data": fig})).is_ok() {
            for f in ["pdf", "eps", "png", "svg"] {
                let _ = e.execute("file.export_data", &json!({"format": f}));
            }
        }
    }

    /// G5: hostile PDF content streams and damaged PDFs are errors or small
    /// figures, never panics, and the figure they make saves.
    #[test]
    fn pdf_import_hostile(
        ops in "([-0-9.e ]{0,12} (m|l|c|re|h|f|S|B|q|Q|cm|w|d|g|rg|RG|n|W|Do|BT|ET|Tj|Tf)\n){0,40}",
        cut in 0usize..400,
        flip in 0usize..400,
        byte in any::<u8>(),
    ) {
        let content = format!("1 0 0 1 0 0 cm {ops}");
        let mut pdf = format!(
            "%PDF-1.4\n1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n\
             2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n\
             3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Contents 4 0 R >>\nendobj\n\
             4 0 obj\n<< /Length {} >>\nstream\n{content}\nendstream\nendobj\ntrailer\n<< /Root 1 0 R >>\n%%EOF\n",
            content.len()
        )
        .into_bytes();
        let at = flip % pdf.len();
        if flip % 3 == 0 {
            pdf[at] = byte;
        }
        pdf.truncate(pdf.len().saturating_sub(cut % 40));
        let mut e = Engine::new();
        let before = e.doc().clone();
        match rustfig_engine::import::pdf::import(&pdf, 1, "fuzz") {
            Ok(_) => {
                let _ = e.execute("file.open_data", &json!({"base64": rustfig_engine::base64(&pdf), "vectors": true}));
                let _ = e.execute("file.save_data", &json!({"format": "fig"}));
                let _ = e.execute("file.merge_data", &json!({"base64": rustfig_engine::base64(&pdf), "vectors": true}));
            }
            Err(_) => {
                let r = e.execute("file.open_data", &json!({"base64": rustfig_engine::base64(&pdf), "vectors": true}));
                if r.is_err() {
                    prop_assert_eq!(e.doc(), &before);
                }
            }
        }
    }

    /// G7: hostile SVG documents (random attribute values and element
    /// soup, cut or flipped bytes) are errors or small figures, never
    /// panics, and the figure they make saves.
    #[test]
    fn svg_import_hostile(
        vals in prop::collection::vec("[-0-9.eE%a-z(), #]{0,24}", 0..8),
        tags in prop::collection::vec(0usize..12, 0..20),
        cut in 0usize..200,
        flip in 0usize..600,
        byte in any::<u8>(),
        gz in any::<bool>(),
    ) {
        const TAGS: [&str; 12] = [
            "rect", "circle", "ellipse", "path", "line", "polyline", "polygon", "text", "g", "use", "image", "tspan",
        ];
        const ATTRS: [&str; 12] = [
            "x", "y", "width", "height", "r", "d", "points", "transform", "stroke-width", "stroke-dasharray",
            "viewBox", "font-size",
        ];
        let mut body = String::new();
        for (i, t) in tags.iter().enumerate() {
            let tag = TAGS[*t % TAGS.len()];
            let mut attrs = String::new();
            for (j, v) in vals.iter().enumerate().take(4) {
                attrs.push_str(&format!(" {}=\"{}\"", ATTRS[(i + j * 5 + t) % ATTRS.len()], v));
            }
            body.push_str(&format!("<{tag}{attrs} fill=\"#123\" stroke=\"red\">t{i}</{tag}>"));
        }
        let svg = format!("<svg xmlns=\"http://www.w3.org/2000/svg\" xmlns:xlink=\"http://www.w3.org/1999/xlink\" width=\"100\" height=\"100\">{body}</svg>");
        let mut data = svg.into_bytes();
        let at = flip % data.len();
        if flip % 3 == 0 {
            data[at] = byte;
        }
        data.truncate(data.len().saturating_sub(cut % 40));
        if gz {
            use std::io::Write;
            let mut enc = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
            enc.write_all(&data).unwrap();
            data = enc.finish().unwrap();
        }
        let mut e = Engine::new();
        let before = e.doc().clone();
        match rustfig_engine::import::svg::import(&data, "fuzz", None) {
            Ok(_) => {
                let _ = e.execute("file.open_data", &json!({"base64": rustfig_engine::base64(&data), "vectors": true}));
                let _ = e.execute("file.save_data", &json!({"format": "fig"}));
                let _ = e.execute("file.merge_data", &json!({"base64": rustfig_engine::base64(&data), "vectors": true}));
            }
            Err(_) => {
                let r = e.execute("file.open_data", &json!({"base64": rustfig_engine::base64(&data), "vectors": true}));
                if r.is_err() {
                    prop_assert_eq!(e.doc(), &before);
                }
            }
        }
    }

    /// RV4: data-URI images (nested SVG, svgz, damaged rasters) and LaTeX
    /// groups with random ids and attributes are errors or small figures.
    #[test]
    fn svg_data_uris_and_latex_groups(
        mime in prop::sample::select(vec!["image/svg+xml", "image/png", "text/plain", "image/jpeg", "image/webp", "image/gif", ""]),
        payload in prop::collection::vec(any::<u8>(), 0..200),
        nested in any::<bool>(),
        gz in any::<bool>(),
        id in "[a-z0-9-]{0,6}",
        text in "[ -~]{0,20}",
        junk in "[<>g =\"']{0,40}",
    ) {
        let mut bytes = payload;
        if nested {
            bytes = b"<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"5\" height=\"5\"><rect width=\"5\" height=\"5\"/></svg>".to_vec();
        }
        if gz {
            use std::io::Write;
            let mut enc = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
            enc.write_all(&bytes).unwrap();
            bytes = enc.finish().unwrap();
        }
        let svg = format!(
            "<svg xmlns=\"http://www.w3.org/2000/svg\" xmlns:xlink=\"http://www.w3.org/1999/xlink\" width=\"100\" height=\"100\">\
             <g id=\"{id}\" class=\"rustfig-latex\" data-rustfig-text=\"{}\" data-rustfig-color=\"#102030\"><rect width=\"9\" height=\"9\"/></g>\
             <image width=\"10\" height=\"10\" xlink:href=\"data:{mime};base64,{}\"/><g {junk}></svg>",
            text.replace('"', ""),
            rustfig_engine::base64(&bytes)
        );
        if let Ok(r) = rustfig_engine::import::svg::import(svg.as_bytes(), "fuzz", None) {
            prop_assert!(r.doc.objects.len() < 1000);
        }
    }

    /// G7b: compound paths (holes, either fill rule, strokes) and clip paths
    /// with random, degenerate or huge coordinates never panic and make
    /// objects that save.
    #[test]
    fn svg_compound_paths_and_clips(
        rings in prop::collection::vec(prop::collection::vec((-50i32..200, -50i32..200), 0..7), 0..12),
        clip in prop::collection::vec((-1000i32..1000, -1000i32..1000), 0..6),
        huge in any::<bool>(),
        evenodd in any::<bool>(),
        stroke in any::<bool>(),
        opacity in 0usize..3,
    ) {
        let scale = if huge { 1.0e5 } else { 1.0 };
        let mut d = String::new();
        for r in &rings {
            for (i, (x, y)) in r.iter().enumerate() {
                d.push_str(&format!("{}{},{} ", if i == 0 { "M" } else { "L" }, f64::from(*x) * scale, f64::from(*y) * scale));
            }
            d.push_str("Z ");
        }
        let clip_d: String = clip
            .iter()
            .enumerate()
            .map(|(i, (x, y))| format!("{}{x},{y} ", if i == 0 { "M" } else { "L" }))
            .collect();
        let svg = format!(
            "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"100\" height=\"100\">\
             <defs><clipPath id=\"c\"><path d=\"{clip_d}Z\"/></clipPath></defs>\
             <g clip-path=\"url(#c)\" opacity=\"{}\"><path d=\"{d}\" fill=\"#123\" fill-rule=\"{}\" stroke=\"{}\"/>\
             <circle cx=\"20\" cy=\"20\" r=\"30\"/></g></svg>",
            ["0", "0.5", "1"][opacity],
            if evenodd { "evenodd" } else { "nonzero" },
            if stroke { "red" } else { "none" },
        );
        let mut e = Engine::new();
        if rustfig_engine::import::svg::import(svg.as_bytes(), "fuzz", None).is_ok() {
            let _ = e.execute("file.open_data", &json!({"base64": rustfig_engine::base64(svg.as_bytes()), "vectors": true}));
            let _ = e.execute("file.save_data", &json!({"format": "fig"}));
        }
    }

    /// E16: damaged or hostile embedded figures (PDF, SVG, PNG) never panic.
    #[test]
    fn embedded_figure_damaged(
        which in 0usize..3,
        cut in 0usize..100_000,
        pos in 0usize..100_000,
        byte in any::<u8>(),
        junk in "[ -~]{0,200}",
    ) {
        let bases = embedded_bases();
        let base = &bases[which];
        let mut data = base.clone();
        let at = pos % data.len();
        data[at] = byte;
        let _ = rustfig_format::read_any(&data);
        data.truncate(cut % (data.len() + 1));
        let _ = rustfig_format::read_any(&data);
        data.extend_from_slice(junk.as_bytes());
        let _ = rustfig_format::read_any(&data);
        let marked = format!("%PDF-1.4 /Subtype /application#2Fx-xfig /Length {cut} stream\n{junk}");
        let _ = rustfig_format::read_any(marked.as_bytes());
        let svg = format!("<svg><rustfig:fig encoding=\"base64\">{junk}</rustfig:fig>");
        let _ = rustfig_format::read_any(svg.as_bytes());
    }

    #[test]
    fn raw_object_json(s in "[ -~]{0,300}") {
        let mut e = Engine::new();
        if let Ok(v) = serde_json::from_str::<serde_json::Value>(&s) {
            let _ = e.execute("object.add", &json!({"object": v}));
        }
        let _ = rustfig_engine::import::decode_picture(s.as_bytes());
    }
}

#[test]
fn exports_of_every_format() {
    let mut e = Engine::new();
    e.execute(
        "shape.rectangle",
        &json!({"x": 0, "y": 0, "width": 1200, "height": 600, "area_fill": 50}),
    )
    .unwrap();
    e.execute("shape.text", &json!({"x": 100, "y": 300, "text": "Grüße (x)"}))
        .unwrap();
    for f in ["svg", "pdf", "png", "tikz"] {
        let r = e.execute("file.export_data", &json!({"format": f})).unwrap();
        assert!(r.get("data").or(r.get("base64")).is_some(), "{f}");
    }
}
