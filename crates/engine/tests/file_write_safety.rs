#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! File-write safety: what a downloaded figure, a preview, an export or a
//! save may and may not touch.

use rustfig_engine::model::ObjectKind;
use rustfig_engine::Engine;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

fn temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("rustfig-fws-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn engine_with_box() -> Engine {
    let mut e = Engine::new();
    e.execute("shape.rectangle", &json!({"x": 0, "y": 0, "width": 600, "height": 300}))
        .unwrap();
    e
}

/// A figure file at `fig` whose export-on-save comment names `target`
/// (written by hand, as a downloaded file could).
fn figure_exporting_to(dir: &Path, fig: &Path, target: &str, format: &str) {
    let mut e = engine_with_box();
    let placeholder = dir.join("PLACEHOLDER.svg");
    e.execute(
        "file.export_on_save",
        &json!({"path": placeholder.to_str().unwrap(), "format": "svg"}),
    )
    .unwrap();
    e.execute("file.save", &json!({"path": fig.to_str().unwrap()})).unwrap();
    let _ = std::fs::remove_file(&placeholder);
    let text = std::fs::read_to_string(fig).unwrap();
    let json_target = serde_json::to_string(target).unwrap();
    let json_target = json_target.trim_matches('"');
    let json_placeholder = serde_json::to_string(placeholder.to_str().unwrap()).unwrap();
    let json_placeholder = json_placeholder.trim_matches('"');
    assert!(text.contains(json_placeholder), "{text}");
    let text = text
        .replace(json_placeholder, json_target)
        .replace("\"format\":\"svg\"", &format!("\"format\":\"{format}\""));
    std::fs::write(fig, text).unwrap();
}

fn save_after_open(fig: &Path) -> (Engine, Value) {
    let mut e = Engine::new();
    let r = e.execute("file.open", &json!({"path": fig.to_str().unwrap()})).unwrap();
    e.execute("shape.circle", &json!({"cx": 1200, "cy": 300, "r": 300}))
        .unwrap();
    let _ = e.execute("file.save", &json!({}));
    (e, r)
}

#[test]
fn a_setting_read_from_a_file_cannot_escape_the_figures_folder() {
    let dir = temp_dir("escape");
    let figs = dir.join("figs");
    let outside = dir.join("outside");
    std::fs::create_dir_all(&figs).unwrap();
    std::fs::create_dir_all(&outside).unwrap();
    let fig = figs.join("a.fig");
    let victim = outside.join("victim.svg");
    std::fs::write(&victim, "precious").unwrap();

    // .. escape, absolute path elsewhere.
    for target in [
        "../outside/victim.svg".to_string(),
        victim.to_str().unwrap().to_string(),
    ] {
        figure_exporting_to(&figs, &fig, &target, "svg");
        let (e, r) = save_after_open(&fig);
        assert!(e.doc().export_on_save.is_none(), "{target} was kept");
        assert!(
            r["warnings"].to_string().contains("export"),
            "no warning for {target}: {r}"
        );
        assert_eq!(std::fs::read_to_string(&victim).unwrap(), "precious", "{target}");
    }

    // A symlinked folder that leads out.
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(&outside, figs.join("link")).unwrap();
        figure_exporting_to(&figs, &fig, "link/victim.svg", "svg");
        let (e, _) = save_after_open(&fig);
        assert!(e.doc().export_on_save.is_none(), "symlink escape was kept");
        assert_eq!(std::fs::read_to_string(&victim).unwrap(), "precious");
    }

    // An extension that does not fit the language.
    figure_exporting_to(&figs, &fig, "notes.txt", "svg");
    let (e, _) = save_after_open(&fig);
    assert!(e.doc().export_on_save.is_none(), "wrong extension was kept");
    assert!(!figs.join("notes.txt").exists());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_setting_inside_the_figures_folder_keeps_working() {
    let dir = temp_dir("inside");
    let fig = dir.join("a.fig");
    std::fs::create_dir_all(dir.join("sub")).unwrap();
    // Relative, in a sub folder, and absolute in the folder.
    for target in [
        "out.svg".to_string(),
        "sub/out.svg".to_string(),
        dir.join("abs.svg").to_str().unwrap().to_string(),
    ] {
        figure_exporting_to(&dir, &fig, &target, "svg");
        let (e, r) = save_after_open(&fig);
        assert!(e.doc().export_on_save.is_some(), "{target} was dropped: {r}");
        let written = if Path::new(&target).is_absolute() {
            PathBuf::from(&target)
        } else {
            dir.join(&target)
        };
        assert!(written.is_file(), "{target} was not exported");
    }
    // A relative setting follows the figure when its folder moves.
    figure_exporting_to(&dir, &fig, "moved.svg", "svg");
    let moved = temp_dir("inside-moved");
    std::fs::copy(&fig, moved.join("a.fig")).unwrap();
    let _ = save_after_open(&moved.join("a.fig"));
    assert!(moved.join("moved.svg").is_file(), "export followed the moved folder");
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(&moved);
}

fn tiny_pdf_with_image() -> Vec<u8> {
    let content = "1 0 0 rg 10 10 50 30 re f q 40 0 0 40 150 50 cm /Im Do Q";
    let mut objs: Vec<Vec<u8>> = vec![
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 100] /Contents 4 0 R /Resources << /XObject << /Im 5 0 R >> >> >>".to_vec(),
        format!("<< /Length {} >>\nstream\n{}\nendstream", content.len(), content).into_bytes(),
    ];
    let mut o = b"<< /Type /XObject /Subtype /Image /Width 2 /Height 2 /ColorSpace /DeviceRGB /BitsPerComponent 8 /Length 12 >>\nstream\n".to_vec();
    o.extend_from_slice(&[255, 0, 0, 0, 255, 0, 0, 0, 255, 255, 255, 0]);
    o.extend_from_slice(b"\nendstream");
    objs.push(o);
    let mut out = b"%PDF-1.4\n".to_vec();
    let mut offs = Vec::new();
    for (i, o) in objs.iter().enumerate() {
        offs.push(out.len());
        out.extend_from_slice(format!("{} 0 obj\n", i + 1).as_bytes());
        out.extend_from_slice(o);
        out.extend_from_slice(b"\nendobj\n");
    }
    let x = out.len();
    out.extend_from_slice(format!("xref\n0 {}\n0000000000 65535 f \n", objs.len() + 1).as_bytes());
    for o in offs {
        out.extend_from_slice(format!("{o:010} 00000 n \n").as_bytes());
    }
    out.extend_from_slice(
        format!(
            "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{x}\n%%EOF\n",
            objs.len() + 1
        )
        .as_bytes(),
    );
    out
}

fn files_in(dir: &Path) -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    v.sort();
    v
}

fn picture_files(e: &Engine) -> Vec<String> {
    let mut out = Vec::new();
    fn walk(o: &rustfig_engine::model::Object, out: &mut Vec<String>) {
        match &o.kind {
            ObjectKind::Polyline(p) => out.extend(p.picture.as_ref().map(|p| p.file.clone())),
            ObjectKind::Compound(c) => c.objects.iter().for_each(|o| walk(o, out)),
            _ => {}
        }
    }
    e.doc().objects.iter().for_each(|o| walk(o, &mut out));
    out
}

#[test]
fn previews_write_nothing_into_the_users_folder() {
    let dir = temp_dir("preview");
    let pdf = dir.join("p.pdf");
    std::fs::write(&pdf, tiny_pdf_with_image()).unwrap();
    let mut e = Engine::new();
    e.execute("file.preview", &json!({"path": pdf.to_str().unwrap()}))
        .unwrap();
    assert_eq!(files_in(&dir), ["p.pdf"], "the preview left files behind");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn importing_a_pdf_never_overwrites_a_file_next_to_it() {
    // Which picture name the import uses.
    let probe = temp_dir("import-probe");
    std::fs::write(probe.join("p.pdf"), tiny_pdf_with_image()).unwrap();
    let mut e = Engine::new();
    e.execute("file.open", &json!({"path": probe.join("p.pdf").to_str().unwrap()}))
        .unwrap();
    let name = picture_files(&e).pop().expect("the PDF has an image");
    let _ = std::fs::remove_dir_all(&probe);

    for how in ["open", "merge"] {
        let dir = temp_dir(&format!("import-{how}"));
        let pdf = dir.join("p.pdf");
        std::fs::write(&pdf, tiny_pdf_with_image()).unwrap();
        std::fs::write(dir.join(&name), "precious").unwrap();
        let mut e = Engine::new();
        e.execute(&format!("file.{how}"), &json!({"path": pdf.to_str().unwrap()}))
            .unwrap();
        assert_eq!(std::fs::read_to_string(dir.join(&name)).unwrap(), "precious", "{how}");
        // The figure's picture is a file next to the PDF, so a save keeps working.
        let pics = picture_files(&e);
        assert!(!pics.is_empty(), "{how}");
        for p in pics {
            assert!(dir.join(&p).is_file(), "{how}: {p} is not next to the PDF");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[test]
fn an_export_never_overwrites_the_figure_or_its_pictures() {
    let dir = temp_dir("targets");
    let fig = dir.join("d.fig");
    let mut e = engine_with_box();
    e.execute("file.save", &json!({"path": fig.to_str().unwrap()})).unwrap();
    let before = std::fs::read(&fig).unwrap();
    // The figure itself, by a spelling that is not the saved string.
    std::fs::create_dir_all(dir.join("sub")).unwrap();
    for path in [
        fig.to_str().unwrap().to_string(),
        dir.join("sub/../d.fig").to_str().unwrap().to_string(),
    ] {
        let r = e.execute("file.export", &json!({"path": path, "format": "svg"}));
        assert!(r.is_err(), "export onto the figure ({path}) was allowed");
        assert_eq!(std::fs::read(&fig).unwrap(), before, "{path}");
    }

    // A side file: the figure is saved under d2.pdf_t, pdftex writes d2.pdf and d2.pdf_t.
    let odd = dir.join("d2.pdf_t");
    e.execute("file.save", &json!({"path": odd.to_str().unwrap()})).unwrap();
    let before = std::fs::read(&odd).unwrap();
    let r = e.execute(
        "file.export",
        &json!({"path": dir.join("d2.pdf").to_str().unwrap(), "format": "pdftex"}),
    );
    assert!(r.is_err(), "a side file onto the figure was allowed");
    assert_eq!(std::fs::read(&odd).unwrap(), before);

    // A picture of the figure, by a spelling that is not its recorded name.
    let pdf = dir.join("p.pdf");
    std::fs::write(&pdf, tiny_pdf_with_image()).unwrap();
    let mut e = Engine::new();
    e.execute("file.open", &json!({"path": pdf.to_str().unwrap()})).unwrap();
    let pic = picture_files(&e).pop().unwrap();
    let before = std::fs::read(dir.join(&pic)).unwrap();
    let spelled = dir.join("sub").join("..").join(&pic);
    let r = e.execute(
        "file.export",
        &json!({"path": spelled.to_str().unwrap(), "format": "png"}),
    );
    assert!(r.is_err(), "export onto a picture of the figure was allowed");
    assert_eq!(std::fs::read(dir.join(&pic)).unwrap(), before);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn save_part_leaves_the_document_alone() {
    let dir = temp_dir("part");
    let main = dir.join("main.fig");
    let part = dir.join("part.fig");
    let mut e = engine_with_box();
    e.execute("shape.circle", &json!({"cx": 100, "cy": 100, "r": 50}))
        .unwrap();
    e.execute("edit.select_all", &json!({})).unwrap();
    e.execute("object.group", &json!({})).unwrap();
    e.execute("file.save", &json!({"path": main.to_str().unwrap()}))
        .unwrap();
    let comp = e.doc().objects.last().unwrap().id;
    e.execute("compound.open", &json!({"id": comp.0})).unwrap();
    e.execute("shape.circle", &json!({"cx": 900, "cy": 900, "r": 50}))
        .unwrap();
    assert!(e.is_modified());
    e.execute("file.save", &json!({"path": part.to_str().unwrap(), "part": true}))
        .unwrap();
    assert!(part.is_file());
    assert_eq!(e.path(), Some(main.to_str().unwrap()), "Save Part renamed the document");
    assert!(e.is_modified(), "Save Part marked the whole figure saved");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn saving_is_atomic_and_keeps_links_and_permissions() {
    let dir = temp_dir("atomic");
    let fig = dir.join("a.fig");
    let mut e = engine_with_box();
    // A name the old fixed temporary file would have used.
    std::fs::create_dir(dir.join("a.fig.rustfig-tmp")).unwrap();
    e.execute("file.save", &json!({"path": fig.to_str().unwrap()})).unwrap();
    assert!(fig.is_file());
    std::fs::remove_dir(dir.join("a.fig.rustfig-tmp")).unwrap();
    assert!(
        files_in(&dir).iter().all(|f| !f.contains("rustfig-tmp")),
        "temporary file left: {:?}",
        files_in(&dir)
    );

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        // Permissions stay.
        std::fs::set_permissions(&fig, std::fs::Permissions::from_mode(0o640)).unwrap();
        e.execute("shape.circle", &json!({"cx": 1200, "cy": 300, "r": 300}))
            .unwrap();
        e.execute("file.save", &json!({})).unwrap();
        let mode = std::fs::metadata(&fig).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o640, "permissions dropped");

        // A symlink stays a symlink; the target gets the data.
        let real = dir.join("real.fig");
        let link = dir.join("link.fig");
        std::fs::write(&real, "old").unwrap();
        std::os::unix::fs::symlink(&real, &link).unwrap();
        e.execute("file.save", &json!({"path": link.to_str().unwrap()}))
            .unwrap();
        assert!(
            std::fs::symlink_metadata(&link).unwrap().file_type().is_symlink(),
            "link replaced"
        );
        assert!(
            std::fs::read_to_string(&real).unwrap().starts_with("#FIG"),
            "target not written"
        );
    }
    let _ = std::fs::remove_dir_all(&dir);
}
