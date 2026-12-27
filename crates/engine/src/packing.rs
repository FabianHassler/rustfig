//! Packing a figure's pictures into a `.figz` and unpacking them next to a
//! plain `.fig` (plan V5, `docs/fig4.md` section 11).

use rustfig_format::figz::{font_names, picture_names, valid_entry_name};
use rustfig_model::{Document, ObjectKind, PackedFont, PackedPicture};
use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;

/// `name` with a number before the extension (`a.png`, `a-2.png`).
fn numbered(name: &str, n: usize) -> String {
    if n <= 1 {
        return name.to_string();
    }
    let (dir, file) = name.rsplit_once('/').map_or(("", name), |(d, f)| (d, f));
    let file = match file.rsplit_once('.') {
        Some((stem, ext)) if !stem.is_empty() => format!("{stem}-{n}.{ext}"),
        _ => format!("{file}-{n}"),
    };
    if dir.is_empty() {
        file
    } else {
        format!("{dir}/{file}")
    }
}

/// Give pictures new names (`map`: old name to new).
pub fn rename_pictures(doc: &mut Document, map: &HashMap<String, String>) {
    fn walk(objs: &mut [rustfig_model::Object], map: &HashMap<String, String>) {
        for o in objs {
            match &mut o.kind {
                ObjectKind::Polyline(l) => {
                    if let Some(pic) = l.picture.as_mut() {
                        if let Some(new) = map.get(&pic.file) {
                            pic.file.clone_from(new);
                        }
                    }
                }
                ObjectKind::Compound(c) => walk(&mut c.objects, map),
                _ => {}
            }
        }
    }
    if map.is_empty() {
        return;
    }
    for arc in &mut doc.objects {
        let mut probe = (**arc).clone();
        walk(std::slice::from_mut(&mut probe), map);
        if probe != **arc {
            *arc = Arc::new(probe);
        }
    }
}

/// The archive name for a linked picture: its own name when that is a
/// plain relative name, else `pictures/` and its file name.
fn archive_name(name: &str) -> String {
    if valid_entry_name(name) {
        return name.to_string();
    }
    let file = name.rsplit(['/', '\\']).next().unwrap_or("");
    let candidate = format!("pictures/{file}");
    if valid_entry_name(&candidate) {
        candidate
    } else {
        "pictures/picture".to_string()
    }
}

/// Bring every linked picture of `doc` into its packed pictures, read from
/// disk (relative to `dir`) or from the in-memory store. Returns the
/// renames made (old name to archive name) and a message for each picture
/// that could not be read (it stays linked by its name).
pub fn pack_pictures(doc: &mut Document, dir: Option<&Path>) -> (HashMap<String, String>, Vec<String>) {
    let mut map = HashMap::new();
    let mut notes = Vec::new();
    let names: Vec<String> = picture_names(doc).into_iter().map(str::to_string).collect();
    for name in names {
        if doc.packed_picture(&name).is_some() {
            continue;
        }
        let Some(bytes) = read_linked(&name, dir) else {
            notes.push(format!("{name}: picture not found, left out of the packed figure"));
            continue;
        };
        let base = archive_name(&name);
        let mut n = 1;
        let target = loop {
            let t = numbered(&base, n);
            match doc.packed_picture(&t) {
                None => break t,
                Some(b) if **b == bytes => break t,
                Some(_) => n += 1,
            }
        };
        if doc.packed_picture(&target).is_none() {
            doc.packed_pictures.push(PackedPicture {
                name: target.clone(),
                bytes: Arc::new(bytes),
            });
        }
        if target != name {
            map.insert(name, target);
        }
    }
    rename_pictures(doc, &map);
    (map, notes)
}

fn read_linked(name: &str, dir: Option<&Path>) -> Option<Vec<u8>> {
    let path = crate::import::resolve(name, dir);
    #[cfg(not(target_arch = "wasm32"))]
    if let Ok(meta) = std::fs::metadata(&path) {
        if meta.is_file() && meta.len() <= rustfig_format::figz::MAX_PICTURE_BYTES {
            return std::fs::read(&path).ok();
        }
        return None;
    }
    crate::import::stored_picture(&path.to_string_lossy()).map(|b| b.to_vec())
}

/// Write the packed pictures `doc` uses into `dir`, each under its name
/// (a free one, or a file with the very same bytes). Returns the renames
/// made; the first failure stops it.
#[cfg(not(target_arch = "wasm32"))]
pub fn unpack_pictures(doc: &Document, dir: &Path) -> Result<HashMap<String, String>, String> {
    let mut map = HashMap::new();
    for name in picture_names(doc) {
        let Some(bytes) = doc.packed_picture(name) else {
            continue;
        };
        if !valid_entry_name(name) {
            continue;
        }
        let mut n = 1;
        let target = loop {
            let t = numbered(name, n);
            let path = dir.join(&t);
            match std::fs::read(&path) {
                Ok(old) if old == **bytes => break t,
                Ok(_) => n += 1,
                Err(_) if path.exists() => n += 1,
                Err(_) => {
                    if let Some(parent) = path.parent() {
                        std::fs::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
                    }
                    crate::cmd::file::write_atomic(&path.to_string_lossy(), bytes).map_err(|e| e.to_string())?;
                    break t;
                }
            }
            if n > 10_000 {
                return Err(format!("{name}: no free file name"));
            }
        };
        if target != name {
            map.insert(name.to_string(), target);
        }
    }
    Ok(map)
}

/// The system fonts a figure's texts use that it does not pack yet
/// (`docs/fig4.md` section 11).
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct FontsToPack {
    /// Fonts whose license allows embedding.
    pub pack: Vec<String>,
    /// Fonts that may not be embedded (OS/2 `fsType` restricted or
    /// bitmap-only): referenced only.
    pub restricted: Vec<String>,
    /// Fonts not installed here: referenced only.
    pub missing: Vec<String>,
}

/// Sort the system fonts `doc` uses and does not pack yet.
pub fn fonts_to_pack(doc: &Document) -> FontsToPack {
    let mut out = FontsToPack::default();
    for name in font_names(doc) {
        if doc
            .packed_fonts
            .iter()
            .any(|f| f.name.trim().eq_ignore_ascii_case(name))
        {
            continue;
        }
        match rustfig_base::text::find_local_font(name) {
            None => out.missing.push(name.to_string()),
            Some(f) if f.embedding.allowed() && f.data.len() <= rustfig_base::text::MAX_PACKED_FONT_BYTES => {
                out.pack.push(name.to_string());
            }
            Some(_) => out.restricted.push(name.to_string()),
        }
    }
    out
}

/// Pack the fonts named (from [`FontsToPack::pack`]) into `doc`, the font
/// file as installed.
pub fn pack_fonts(doc: &mut Document, names: &[String]) {
    for name in names {
        if doc.packed_fonts.len() >= rustfig_format::figz::MAX_FONTS {
            break;
        }
        if doc.packed_fonts.iter().any(|f| f.name.eq_ignore_ascii_case(name)) {
            continue;
        }
        if let Some(f) = rustfig_base::text::find_local_font(name) {
            if f.embedding.allowed() {
                doc.packed_fonts.push(PackedFont {
                    name: name.clone(),
                    bytes: Arc::new(f.data.clone()),
                });
            }
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn names() {
        assert_eq!(numbered("pictures/a.png", 2), "pictures/a-2.png");
        assert_eq!(numbered("a", 3), "a-3");
        assert_eq!(archive_name("img/a.png"), "img/a.png");
        assert_eq!(archive_name("../a.png"), "pictures/a.png");
        assert_eq!(archive_name("/abs/b.jpg"), "pictures/b.jpg");
        assert_eq!(archive_name("C:\\x\\c.gif"), "pictures/c.gif");
    }
}
