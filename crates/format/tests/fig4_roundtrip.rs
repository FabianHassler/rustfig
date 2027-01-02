//! V4: every figure of the corpus through Fig 4 and back. Fig 3.2 → model →
//! Fig 4 text → model → the same Fig 4 text. Also reports how large and how
//! fast Fig 4 is against Fig 3.2 (`--nocapture`).
//!
//! CI runs the test fixtures; the whole corpus (fixtures, fig2dev's test
//! figures, the libraries) with
//! `cargo test --release -p rustfig-format --test fig4_roundtrip -- --ignored --nocapture`.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use rustfig_format::fig4::{read_fig4, write_fig4};
use rustfig_format::{read_fig, write_fig};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn figures(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    let mut v: Vec<PathBuf> = rd.filter_map(|e| Some(e.ok()?.path())).collect();
    v.sort();
    for p in v {
        if p.is_dir() {
            figures(&p, out);
        } else if p.extension().is_some_and(|e| e == "fig") {
            out.push(p);
        }
    }
}

#[derive(Default)]
struct Totals {
    files: usize,
    bytes32: usize,
    bytes4: usize,
    read32: Duration,
    read4: Duration,
    tree4: Duration,
}

fn check(dirs: &[&str]) -> Totals {
    let mut files = Vec::new();
    for d in dirs {
        figures(&root().join(d), &mut files);
    }
    let mut t = Totals::default();
    let mut bad = Vec::new();
    for f in &files {
        let bytes = std::fs::read(f).unwrap();
        let Ok(doc) = read_fig(&bytes) else { continue };
        // Fig 3.2 as RustFig writes it, so both sides are the same figure.
        let fig32 = write_fig(&doc);
        let text = write_fig4(&doc);
        let s = Instant::now();
        let again = read_fig(fig32.as_bytes());
        t.read32 += s.elapsed();
        if again.is_err() {
            continue;
        }
        let s = Instant::now();
        let body = text.split_once('\n').map_or("", |b| b.1);
        let _ = std::hint::black_box(rustfig_format::fig4::kdl::parse(body));
        t.tree4 += s.elapsed();
        let s = Instant::now();
        let back = read_fig4(text.as_bytes());
        t.read4 += s.elapsed();
        let (back, warnings) = match back {
            Ok(b) => b,
            Err(e) => {
                bad.push(format!("{}: {e}", f.display()));
                continue;
            }
        };
        if !warnings.is_empty() {
            bad.push(format!("{}: warnings {warnings:?}", f.display()));
        }
        let text2 = write_fig4(&back);
        if text2 != text {
            let line = text.lines().zip(text2.lines()).position(|(a, b)| a != b);
            let show = |s: &str| line.and_then(|l| s.lines().nth(l)).unwrap_or("(length)").to_string();
            bad.push(format!(
                "{}: differs at line {line:?}\n  first:  {}\n  second: {}",
                f.display(),
                show(&text),
                show(&text2)
            ));
        }
        if back.objects.len() != doc.objects.len() {
            bad.push(format!(
                "{}: {} objects, {} back",
                f.display(),
                doc.objects.len(),
                back.objects.len()
            ));
        }
        t.files += 1;
        t.bytes32 += fig32.len();
        t.bytes4 += text.len();
    }
    assert!(
        bad.is_empty(),
        "{} of {} figures:\n{}",
        bad.len(),
        t.files,
        bad.join("\n")
    );
    t
}

fn report(t: &Totals) {
    eprintln!(
        "{} figures: Fig 3.2 {:.1} MB, Fig 4 {:.1} MB ({:.0} %); reading Fig 3.2 {:?}, Fig 4 {:?} (tree alone {:?})",
        t.files,
        t.bytes32 as f64 / 1e6,
        t.bytes4 as f64 / 1e6,
        100.0 * t.bytes4 as f64 / t.bytes32.max(1) as f64,
        t.read32,
        t.read4,
        t.tree4
    );
}

#[test]
fn fixtures_round_trip() {
    let t = check(&["crates/engine/tests/fixtures", "crates/format/tests/fixtures"]);
    assert!(t.files > 0);
    report(&t);
}

#[test]
fn system_fonts_keep_their_fallback() {
    let src = "#FIG 4.0\ntext 0 0 \"a\" font=\"Fira Sans Bold\" fallback=\"Helvetica-Bold\"\n\
               text 0 0 \"b\" font=\"Fira Sans Bold\"\ntext 0 0 \"c\" font=\"Fira Code\" fallback=monospace\n";
    let (doc, _) = read_fig4(src.as_bytes()).unwrap_or_else(|e| panic!("{e}"));
    let fonts = |doc: &rustfig_model::Document| -> Vec<(i32, Option<String>)> {
        doc.objects
            .iter()
            .filter_map(|o| match &o.kind {
                rustfig_model::ObjectKind::Text(t) => Some((t.font, t.local_font.clone())),
                _ => None,
            })
            .collect()
    };
    let want = vec![
        (18, Some("Fira Sans Bold".to_string())),
        (0, Some("Fira Sans Bold".to_string())),
        (12, Some("Fira Code".to_string())),
    ];
    assert_eq!(fonts(&doc), want);
    let text = write_fig4(&doc);
    assert!(text.contains("fallback=\"Helvetica-Bold\""), "{text}");
    assert!(
        text.contains("fallback=Courier") || text.contains("fallback=\"Courier\""),
        "{text}"
    );
    let (again, _) = read_fig4(text.as_bytes()).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(fonts(&again), want);
    // An unknown fallback is a serif in the font's style.
    let (odd, _) = read_fig4(b"#FIG 4.0\ntext 0 0 \"a\" font=\"X Italic\" fallback=\"Nope\"\n").unwrap();
    assert_eq!(fonts(&odd), vec![(1, Some("X Italic".to_string()))]);
}

#[test]
#[ignore]
fn corpus_round_trip() {
    let t = check(&[
        "crates/engine/tests/fixtures",
        "old/fig2dev-3.2.9a/fig2dev/tests/data",
        "libraries",
    ]);
    report(&t);
}

mod fuzz {
    use super::*;
    use proptest::prelude::*;

    fn sample() -> String {
        let bytes = std::fs::read(root().join("crates/format/tests/sample.fig")).unwrap();
        // With a label and a path (V16), which Fig 3.2 has not.
        format!(
            "{}box 0 0 1200 1200 id=1\ntext 100 100 \"L\" to=1\npath fill=red fill-rule=nonzero {{\n    sub 0 0 600 0 600 600\n    sub 100 100 200 100 200 200 closed=#false\n}}\n",
            write_fig4(&read_fig(&bytes).unwrap())
        )
    }

    /// Reading anything gives a figure or an error, never a panic; what it
    /// reads writes and reads again.
    fn survives(src: &[u8]) {
        if let Ok((doc, _)) = read_fig4(src) {
            let text = write_fig4(&doc);
            let (again, _) = read_fig4(text.as_bytes()).unwrap_or_else(|e| panic!("{e}\n{text}"));
            assert_eq!(write_fig4(&again), text);
        }
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(512))]

        #[test]
        fn random_bytes(data in proptest::collection::vec(any::<u8>(), 0..2048)) {
            let mut src = b"#FIG 4.0\n".to_vec();
            src.extend(data);
            survives(&src);
        }

        #[test]
        fn mutated_sample(pos in 0usize..4000, byte in any::<u8>(), cut in 0usize..4000) {
            let mut src = sample().into_bytes();
            let n = src.len();
            if let Some(b) = src.get_mut(pos % n) { *b = byte; }
            src.truncate(n - cut % (n / 4).max(1));
            survives(&src);
        }

        #[test]
        fn mutated_packed_figure(pos in 0usize..100_000, byte in any::<u8>(), cut in 0usize..100_000) {
            use rustfig_format::figz::{read_figz, write_figz};
            let with_font = format!("{}text 0 0 \"k\" font=\"Key Symbols\"\n", sample());
            let (mut doc, _) = read_fig4(with_font.as_bytes()).unwrap();
            doc.packed_pictures.push(rustfig_model::PackedPicture {
                name: "pictures/a.xpm".into(),
                bytes: std::sync::Arc::new(b"/* XPM */ static char *a[] = {\"1 1 1 1\", \"a c #ff0000\", \"a\"};".to_vec()),
            });
            doc.packed_fonts.push(rustfig_model::PackedFont {
                name: "Key Symbols".into(),
                bytes: std::sync::Arc::new(include_bytes!("../../../assets/fonts/rustfig-key-symbols.ttf").to_vec()),
            });
            let mut src = write_figz(&doc).unwrap();
            let n = src.len();
            if let Some(b) = src.get_mut(pos % n) { *b = byte; }
            src.truncate(n - cut % (n / 4).max(1));
            if let Ok((doc, _)) = read_figz(&src) {
                let again = write_figz(&doc).unwrap();
                let (back, _) = read_figz(&again).unwrap();
                assert_eq!(write_figz(&back).unwrap(), again);
            }
        }

        #[test]
        fn token_soup(tokens in proptest::collection::vec(prop_oneof![
            Just("polyline"), Just("box"), Just("circle"), Just("ellipse"), Just("arc"), Just("text"),
            Just("group"), Just("xfig-spline"), Just("picture"), Just("polygon"), Just("figure"), Just("colors"),
            Just("color"), Just("arrow"), Just("comment"), Just("{"), Just("}"), Just("\n"), Just(" 0"), Just(" -5"),
            Just(" 1e308"), Just(" 99999999999999999999"), Just(" (mm)3"), Just(" (pt)12"), Just(" \"x\""),
            Just(" pen=red"), Just(" fill=white"), Just(" level=250"), Just(" pattern=bricks"), Just(" depth=-1"),
            Just(" depth=999999"), Just(" width=#nan"), Just(" angle=#inf"), Just(" kind=x"), Just(" sides=3"),
            Just(" shape=\"1 0 -1\""), Just(" closed=#true"), Just(" radius=10"), Just(" end"), Just(" start"),
            Just(" font=\"Times-Bold\""), Just(" family=sans"), Just(" size=huge"), Just(" name=\"n\""),
            Just(" units=inches"), Just(" \"#ff0000\""), Just(" foo=1"), Just(" /-"), Just(";"),
            Just("path"), Just("sub"), Just(" fill-rule=nonzero"), Just(" fill-rule=x"), Just(" closed=#false"),
            Just(" to=1"), Just(" to=0.5"), Just(" id=1"), Just("bezier { p 0 0; p 1 1 0 0 2 2; }"), Just(" p 1 2 3"), Just(" wrap=1200"), Just(" wrap=-3"), Just(" wrap=#nan"),
        ], 0..80)) {
            let src = format!("#FIG 4.0\n{}", tokens.concat());
            survives(src.as_bytes());
        }
    }
}
