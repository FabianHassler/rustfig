//! F14, F21: `rustfig-cli convert` writes what File > Export writes with
//! the panel's defaults, whatever the settings file holds (the output
//! depends only on the file and the flags): every language with Export
//! panel rows that change the output; flags set the rows as the panel does.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use rustfig_engine::{export_panel, prefs::Prefs, Engine};
use serde_json::json;
use std::path::Path;

/// Saved panel values that differ from the defaults, per language (convert
/// must not see them), and a TeX program that does not exist. The retired
/// languages' sections (eps, ps, gif, ...) stay: old settings files have them.
const SETTINGS: &str = r#"
[rustfig]
latex_program = "/nonexistent/tex"
[rustfig.export.pdf]
border = 12.0
background = 2
grid_minor = "1/4"
grid_major = "1"
[rustfig.export.eps]
border = 5.0
preview = 1
[rustfig.export.ps]
border = 3.0
x_offset = 1.0
y_offset = 2.0
y_unit = 1
[rustfig.export.svg]
embed = true
[rustfig.export.png]
dpi = 96.0
border = 7.0
smoothing = 2
background = 3
[rustfig.export.jpeg]
dpi = 60.0
quality = 40
[rustfig.export.gif]
dpi = 50.0
transparent = -3
[rustfig.export.tiff]
dpi = 40.0
[rustfig.export.ppm]
dpi = 30.0
grid_minor = "1/2"
[rustfig.export.pcx]
dpi = 30.0
[rustfig.export.xbm]
dpi = 30.0
[rustfig.export.xpm]
dpi = 30.0
[rustfig.export.ibmgl]
hpgl_pcl = true
hpgl_font = true
[rustfig.export.asy]
asy_splines = "hobby"
"#;

/// The export as the panel makes it, with the panel values of `settings`.
fn panel_export(input: &Path, out: &Path, lang: &str, settings: &str) {
    let mut e = Engine::new();
    e.execute("file.open", &json!({ "path": input })).unwrap();
    e.prefs = Prefs::parse(settings).unwrap().0;
    let s = export_panel::named_for(&e, lang);
    let p = export_panel::named_request(lang, &s, &out.to_string_lossy());
    e.execute("file.export", &p).unwrap();
}

/// Lines that carry the time of the export.
fn masked(bytes: &[u8]) -> Vec<u8> {
    let text = String::from_utf8_lossy(bytes);
    if !text.contains("CreationDate") && !text.contains("ModDate") {
        return bytes.to_vec();
    }
    let mut out = Vec::new();
    for line in bytes.split(|b| *b == b'\n') {
        let l = String::from_utf8_lossy(line);
        // `CreateDate` is the XMP packet's line (PDF), which holds the time too.
        if !(l.contains("CreationDate") || l.contains("ModDate") || l.contains("CreateDate") || l.contains("/ID [")) {
            out.extend_from_slice(line);
        }
        out.push(b'\n');
    }
    out
}

#[test]
fn convert_writes_what_the_export_panel_writes_with_its_defaults() {
    std::env::set_var("FIG2DEV_BUILTIN_FONTS", "1");
    let dir = std::env::temp_dir().join(format!("rustfig-convert-is-export-{}", std::process::id()));
    std::fs::create_dir_all(dir.join("settings")).unwrap();
    std::fs::write(dir.join("settings/settings.toml"), SETTINGS).unwrap();
    // The app would read the settings file from here; convert must not.
    std::env::set_var("RUSTFIG_SETTINGS_DIR", dir.join("settings"));
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../crates/engine/tests/fixtures");
    for fixture in ["text.fig", "fills.fig", "splines.fig"] {
        let input = fixtures.join(fixture);
        for (lang, ext) in [
            ("pdf", "pdf"),
            ("svg", "svg"),
            ("png", "png"),
            ("jpeg", "jpg"),
            ("tiff", "tif"),
            ("asy", "asy"),
        ] {
            let a = dir.join(format!("panel-{lang}.{ext}"));
            let b = dir.join(format!("convert-{lang}.{ext}"));
            // Bitmaps at a low resolution on both sides: 300 dpi (the
            // default) makes the debug build slow.
            let bitmap = matches!(lang, "png" | "jpeg" | "tiff");
            let saved = if bitmap {
                format!("[rustfig.export_settings.{lang}]\nresolution = 40.0\n")
            } else {
                String::new()
            };
            panel_export(&input, &a, lang, &saved);
            let mut args = vec![
                input.to_string_lossy().into_owned(),
                b.to_string_lossy().into_owned(),
                "--format".into(),
                lang.into(),
            ];
            if bitmap {
                args.extend(["--resolution".into(), "40".into()]);
            }
            rustfig_cli::convert(&args).unwrap();
            let (a, b) = (std::fs::read(&a).unwrap(), std::fs::read(&b).unwrap());
            assert!(
                masked(&a) == masked(&b),
                "{fixture} {lang}: convert differs from the Export panel"
            );
        }
    }
    // Flags set the settings: as the panel with those values saved.
    let input = fixtures.join("fills.fig");
    let arg = |p: &Path| p.to_string_lossy().into_owned();
    let panel = dir.join("panel-flags.png");
    let flagged = dir.join("flagged.png");
    let old_flags = dir.join("old-flags.png");
    panel_export(
        &input,
        &panel,
        "png",
        "[rustfig.export_settings.png]\nresolution = 40.0\nmargin = \"0.1in\"\nantialias = false\n",
    );
    rustfig_cli::convert(&[
        arg(&input),
        arg(&flagged),
        "--resolution".into(),
        "40".into(),
        "--margin".into(),
        "0.1in".into(),
        "--no-antialias".into(),
    ])
    .unwrap();
    assert_eq!(std::fs::read(&flagged).unwrap(), std::fs::read(&panel).unwrap());
    // RustFig 0.9's flags still work for one release.
    rustfig_cli::convert(&[
        arg(&input),
        arg(&old_flags),
        "--dpi".into(),
        "40".into(),
        "--border".into(),
        "8".into(),
        "--smoothing".into(),
        "none".into(),
    ])
    .unwrap();
    assert_eq!(std::fs::read(&old_flags).unwrap(), std::fs::read(&panel).unwrap());
    assert_eq!(
        std::fs::read_to_string(dir.join("settings/settings.toml")).unwrap(),
        SETTINGS
    );
    // --tex names the program; one that is not there is an error.
    let saved = dir.join("saved.png");
    assert!(rustfig_cli::convert(&[arg(&input), arg(&saved), "--tex".into(), "/nonexistent/tex".into()]).is_err());
    // Unknown flags and bad values are errors, not silently ignored.
    assert!(rustfig_cli::convert(&[arg(&input), arg(&saved), "--dpl".into(), "3".into()]).is_err());
    assert!(rustfig_cli::convert(&[arg(&input), arg(&saved), "--smoothing".into(), "fancy".into()]).is_err());
    // A setting the language does not take is an error.
    assert!(rustfig_cli::convert(&[arg(&input), arg(&saved), "--quality".into(), "50".into()]).is_err());
    std::fs::remove_dir_all(&dir).ok();
}

/// V6: convert saves Fig 4 (.fig) and packed figures (.figz); `--format
/// fig32` writes Fig 3.2 for xfig; both read back.
#[test]
fn convert_writes_fig_4_figz_and_fig_3_2() {
    let dir = std::env::temp_dir().join(format!("rustfig-cli-v6-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let input = dir.join("in.fig");
    std::fs::write(
        &input,
        "#FIG 3.2\nLandscape\nCenter\nInches\nLetter\n100.00\nSingle\n-2\n1200 2\n\
         2 2 0 1 0 7 50 -1 -1 0.000 0 0 -1 0 0 5\n\t 0 0 600 0 600 600 0 600 0 0\n",
    )
    .unwrap();
    let arg = |p: &Path| p.to_string_lossy().into_owned();
    let (fig4, figz, fig32) = (dir.join("a.fig"), dir.join("a.figz"), dir.join("old.fig"));
    rustfig_cli::convert(&[arg(&input), arg(&fig4)]).unwrap();
    rustfig_cli::convert(&[arg(&input), arg(&figz)]).unwrap();
    rustfig_cli::convert(&[arg(&fig4), arg(&fig32), "--format".into(), "fig32".into()]).unwrap();
    assert!(std::fs::read_to_string(&fig4).unwrap().starts_with("#FIG 4.0"));
    assert!(std::fs::read(&figz).unwrap().starts_with(b"PK"));
    assert!(std::fs::read_to_string(&fig32).unwrap().starts_with("#FIG 3.2"));
    for p in [&fig4, &figz, &fig32] {
        let doc = rustfig_engine::format::read_any(&std::fs::read(p).unwrap()).unwrap();
        assert_eq!(doc.objects.len(), 1, "{}", p.display());
    }
    std::fs::remove_dir_all(&dir).ok();
}
