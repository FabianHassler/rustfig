#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! RV14 (review 2026-12-23, "fuzz gaps"): the parsers and decoders that
//! read untrusted text or bytes and had no random-input test: native
//! `.rustfig` JSON, the compressed-figure decoders on their own, the
//! settings file, library list files, recovery folders, file-panel masks
//! and plot data tables; RV40: the browser's library index and the figure
//! embedded in an export. None may panic, hang or allocate without bound.

use proptest::prelude::*;
use rustfig_engine::{file_panel, library, plot, prefs::Prefs, recovery};

/// Characters a hostile file would use: TOML/JSON punctuation, numbers,
/// glob symbols, controls and a few multi-byte ones.
const ALPHABET: &str = "[ -~\t\n\r\u{0}\u{7f}\u{e9}\u{2014}\u{1F600}]";

proptest! {
    #![proptest_config(ProptestConfig::with_cases(256))]

    #[test]
    fn native_json_never_panics(s in proptest::string::string_regex(&format!("\\{{?{ALPHABET}{{0,400}}")).unwrap()) {
        let _ = rustfig_engine::format::read_native(s.as_bytes());
    }

    #[test]
    fn native_json_shaped_input(
        version in -3i64..5,
        objects in proptest::collection::vec("[ -~]{0,40}", 0..6),
        n in -1e300f64..1e300,
    ) {
        let objs: Vec<String> = objects
            .iter()
            .map(|o| format!("{{\"id\":{n},\"kind\":{{\"Polyline\":{{\"points\":[[{n},{n}]],\"x\":\"{}\"}}}}}}", o.replace(['"', '\\'], "")))
            .collect();
        let s = format!("{{\"version\":{version},\"objects\":[{}],\"settings\":{{\"magnification\":{n}}}}}", objs.join(","));
        let _ = rustfig_engine::format::read_native(s.as_bytes());
    }

    /// RV40: the browser's library index (`libraries/index.json`).
    #[test]
    fn library_index_never_panics(s in proptest::string::string_regex(&format!("\\{{?{ALPHABET}{{0,400}}")).unwrap()) {
        let _ = rustfig_engine::library::web::parse_index(&s);
    }

    #[test]
    fn library_index_shaped_input(name in "[ -~]{0,30}", dir in "[ -~]{0,30}", figs in proptest::collection::vec("[ -~]{0,20}", 0..5)) {
        let figs: Vec<String> = figs.iter().map(|f| serde_json::to_string(f).unwrap()).collect();
        let text = format!(
            r#"{{"libraries": [{{"name": {}, "dir": {}, "figures": [{}], "gz": [{}]}}]}}"#,
            serde_json::to_string(&name).unwrap(),
            serde_json::to_string(&dir).unwrap(),
            figs.join(","),
            figs.join(",")
        );
        if let Ok(libs) = rustfig_engine::library::web::parse_index(&text) {
            for (l, _) in libs {
                // a dir leaving libraries/ is refused
                prop_assert!(
                    !l.path.components().any(|c| matches!(c, std::path::Component::ParentDir)),
                    "{:?}",
                    l.path
                );
            }
        }
    }

    /// RV40: the figure inside a PDF, PNG or SVG export (`file.open` of an
    /// export), on input that starts as such a file and goes on at random.
    #[test]
    fn embedded_figures_never_panic(which in 0usize..4, tail in proptest::collection::vec(any::<u8>(), 0..800)) {
        let heads: [&[u8]; 4] = [
            b"%PDF-1.5\n",
            b"\x89PNG\r\n\x1a\n",
            b"<svg xmlns=\"http://www.w3.org/2000/svg\"><metadata>",
            b"%PDF-1.4\n1 0 obj << /Type /EmbeddedFile /Length 99999999 >> stream\n",
        ];
        let mut src = heads[which].to_vec();
        src.extend_from_slice(&tail);
        let _ = rustfig_engine::format::embed::extract_figure(&src);
        let _ = rustfig_engine::format::read_any(&src);
    }

    #[test]
    fn decoders_never_panic(which in 0usize..4, tail in proptest::collection::vec(any::<u8>(), 0..600)) {
        use rustfig_engine::format::compress::{decompress, Compression};
        let kinds = [Compression::Gzip, Compression::Compress, Compression::Bzip2, Compression::Xz];
        let _ = decompress(&tail, kinds[which], 1 << 20);
    }

    #[test]
    fn settings_file_never_panics(s in proptest::string::string_regex(&format!("{ALPHABET}{{0,500}}")).unwrap()) {
        if let Ok((p, _)) = Prefs::parse(&s) {
            // What was read is written back and read again.
            let text = p.to_toml().unwrap();
            prop_assert!(Prefs::parse(&text).is_ok(), "{text}");
        }
    }

    #[test]
    fn settings_shaped_input(key in "[a-z_]{1,20}", value in "[ -~]{0,40}", section in "(rustfig|xfig|rustfig\\.export\\.png|later)") {
        let s = format!("[{section}]\n{key} = {value}\n");
        let _ = Prefs::parse(&s);
    }

    #[test]
    fn library_list_never_panics(s in proptest::string::string_regex(&format!("{ALPHABET}{{0,500}}")).unwrap()) {
        let _ = library::parse_list(&s, std::path::Path::new("/nonexistent"));
    }

    #[test]
    fn plot_tables_never_panic(s in "[-+0-9.eE, \t\n#%;na]{0,500}", x in 0usize..5, y in 0usize..5, e in 0usize..5) {
        let _ = plot::parse_table(&s, x, y);
        let _ = plot::parse_table_err(&s, x, y, e);
    }

    /// Masks with many stars against long names: linear time, no backtracking blow-up.
    #[test]
    fn glob_match_is_fast(stars in 1usize..40, name_len in 0usize..2000, mask in "[*?a-c\\[\\]!-]{0,30}") {
        let pattern = format!("{}b", "*a".repeat(stars));
        let name = "a".repeat(name_len);
        let t = std::time::Instant::now();
        prop_assert!(!file_panel::glob_match(&pattern, &name));
        let _ = file_panel::glob_match(&mask, &name);
        prop_assert!(t.elapsed().as_millis() < 500, "{:?}", t.elapsed());
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(32))]

    /// A recovery folder another program (or a crash) filled with junk.
    #[test]
    fn recovery_folder_with_junk(files in proptest::collection::vec(("[a-z0-9.-]{1,12}", "(rustfig|path|lock|tmp|v1)", proptest::collection::vec(any::<u8>(), 0..200)), 0..12)) {
        let dir = std::env::temp_dir().join(format!("rustfig-fuzz-recovery-{}-{}", std::process::id(), rand_suffix()));
        std::fs::create_dir_all(&dir).unwrap();
        for (stem, ext, bytes) in &files {
            let _ = std::fs::write(dir.join(format!("{stem}.{ext}")), bytes);
        }
        let found = recovery::orphans(&dir, None);
        prop_assert!(found.len() <= files.len());
        for o in &found {
            let _ = recovery::versions(&dir, &o.file.to_string_lossy());
        }
        let _ = std::fs::remove_dir_all(&dir);
    }
}

/// A different folder per case (cases run one after another, but a failed
/// case's folder is left behind).
fn rand_suffix() -> u64 {
    use std::sync::atomic::{AtomicU64, Ordering};
    static N: AtomicU64 = AtomicU64::new(0);
    N.fetch_add(1, Ordering::Relaxed)
}
