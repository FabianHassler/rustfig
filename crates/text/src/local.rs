//! Installed fonts per text (plan F7): the faces of the system's font
//! database, and drawing and measuring a string in one of them by name.
//!
//! Fig 3.2 knows fonts only as numbers; a text that uses an installed font
//! keeps the nearest Fig font as its number and the font's name beside it
//! (see `rustfig_model::Text::local_font`). The faces, their names and their
//! layout are figbase's (`rustfig_base::text::local`), the ones the exports use,
//! so the canvas draws an installed font as the exports do. With the
//! built-in fonts switched on (tests, wasm) the list is empty, unless a test
//! injects a family list with [`override_local_faces`].

use crate::{find_local_font, LocalFace, Metrics, Shaped};
use std::sync::Mutex;

static INJECTED: Mutex<Option<Vec<LocalFace>>> = Mutex::new(None);

fn injected() -> std::sync::MutexGuard<'static, Option<Vec<LocalFace>>> {
    INJECTED.lock().unwrap_or_else(|p| p.into_inner())
}

/// Replace the family list with a fixed one (`None`: the installed fonts
/// again). For tests and hosts without a font database; such faces have no
/// glyphs, so texts set in them fall back to their Fig font.
pub fn override_local_faces(faces: Option<Vec<LocalFace>>) {
    *injected() = faces;
}

/// Every installed face, by family (empty with the built-in fonts).
pub fn local_faces() -> Vec<LocalFace> {
    if let Some(v) = injected().as_ref() {
        return v.clone();
    }
    rustfig_base::text::local_faces().as_ref().clone()
}

/// The face a stored name stands for (case-insensitive), if it is in the
/// list.
pub fn find_local_face(name: &str) -> Option<LocalFace> {
    let name = name.trim().to_lowercase();
    local_faces().into_iter().find(|f| f.name.to_lowercase() == name)
}

/// The file bytes and face index of an installed face (case-insensitive),
/// for hosts that need the font itself (the UI's fallback fonts). `None`
/// with the built-in fonts or an unknown family.
pub fn local_font_bytes(family: &str) -> Option<(Vec<u8>, u32)> {
    find_local_font(family).map(|f| (f.data.clone(), f.index))
}

/// Whether text in `name` can be drawn: the face is installed.
pub fn local_font_available(name: &str) -> bool {
    find_local_font(name).is_some()
}

/// Glyph outlines of `text` in the installed face `name`; `None` when it
/// is not installed (the caller falls back to the Fig font).
pub fn shape_local(name: &str, size_pt: f64, text: &str) -> Option<Shaped> {
    find_local_font(name).map(|f| f.shape(size_pt, text))
}

/// The extent of `text` in the installed face `name`.
pub fn measure_local(name: &str, size_pt: f64, text: &str) -> Option<Metrics> {
    find_local_font(name).map(|f| f.measure(size_pt, text))
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::{add_font_dirs, Generic};

    /// The tests that touch the global font state (the list, built-in fonts
    /// only) run one at a time, also with other modules' tests.
    pub(crate) static SERIAL: Mutex<()> = Mutex::new(());

    #[test]
    fn builtin_mode_has_no_installed_faces() {
        let _s = SERIAL.lock().unwrap_or_else(|p| p.into_inner());
        crate::set_builtin_fonts(true);
        override_local_faces(None);
        assert!(local_faces().is_empty());
        assert!(shape_local("Anything", 12.0, "x").is_none());
        assert!(!local_font_available("Anything"));
    }

    #[test]
    fn injected_list_is_listed() {
        let _s = SERIAL.lock().unwrap_or_else(|p| p.into_inner());
        let f = LocalFace {
            family: "Fake".into(),
            label: "Regular".into(),
            name: "Fake".into(),
            generic: Generic::Serif,
            bold: false,
            italic: false,
        };
        override_local_faces(Some(vec![f.clone()]));
        assert_eq!(find_local_face("fake"), Some(f));
        override_local_faces(None);
    }

    /// A font found in a folder is listed, drawn and measured by its name
    /// (the font file is written by the test, from the built-in fonts).
    #[test]
    fn a_font_folder_gives_a_family_by_name() {
        let _s = SERIAL.lock().unwrap_or_else(|p| p.into_inner());
        let dir = std::env::temp_dir().join(format!("rustfig-local-fonts-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("hack-test.ttf"), epaint_default_fonts::HACK_REGULAR).unwrap();
        crate::set_builtin_fonts(false);
        override_local_faces(None);
        add_font_dirs(std::slice::from_ref(&dir));
        let face = local_faces()
            .into_iter()
            .find(|f| f.family == "Hack")
            .expect("Hack is listed");
        assert_eq!(face.generic, Generic::Mono);
        assert_eq!(face.name, "Hack");
        assert!(local_font_available("hack"));
        let m = measure_local("Hack", 12.0, "abcde").unwrap();
        let s = shape_local("hack", 12.0, "abcde").unwrap();
        assert!((m.width - s.metrics.width).abs() < 1e-9 && m.width > 0.0);
        assert!(s.lines[0].len() > 5);
        // Hack is monospaced; twice the size is twice the width.
        let s2 = shape_local("hack", 24.0, "ab\nabcde").unwrap();
        assert!((s2.metrics.width / s.metrics.width - 2.0).abs() < 1e-6);
        assert!((s2.line_widths[1] / s2.line_widths[0] - 2.5).abs() < 1e-6);
        assert_eq!(s2.metrics.lines, 2);
        assert!(shape_local("Not Installed", 12.0, "x").is_none());
        // Back to the built-in fonts only.
        crate::set_builtin_fonts(true);
        assert!(!local_font_available("Hack"));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
