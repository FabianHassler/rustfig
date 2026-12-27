//! The packed figure, `.figz` (`docs/fig4.md` section 11): a zip with the
//! figure as `figure.fig` (Fig 4 text, deflated) and its pictures, each
//! under the name its picture object gives. Reading checks every limit
//! before it unpacks: a small zip must not unpack into gigabytes.

use crate::FormatError;
use rustfig_model::{Document, PackedFont, PackedPicture};
use std::io::{Cursor, Read, Write};
use std::sync::Arc;

/// The figure's entry.
pub const FIGURE_ENTRY: &str = "figure.fig";
/// Most entries in a packed figure.
pub const MAX_ENTRIES: usize = 10_000;
/// Most bytes one picture unpacks to.
pub const MAX_PICTURE_BYTES: u64 = 256 << 20;
/// Most bytes all entries unpack to together.
pub const MAX_TOTAL_BYTES: u64 = 1 << 30;
/// The folder of packed fonts.
pub const FONT_DIR: &str = "fonts/";
/// Most packed fonts.
pub const MAX_FONTS: usize = 64;

/// The archive name of the packed font `name` (`Family Style`): `fonts/`,
/// the name and the extension its file's first bytes call for; `None` for a
/// name that can't stand in the archive.
pub fn font_entry_name(name: &str, bytes: &[u8]) -> Option<String> {
    let ext = if bytes.starts_with(b"OTTO") {
        "otf"
    } else if bytes.starts_with(b"ttcf") {
        "ttc"
    } else {
        "ttf"
    };
    let entry = format!("{FONT_DIR}{}.{ext}", name.trim());
    (!name.trim().is_empty() && !name.contains('/') && valid_entry_name(&entry)).then_some(entry)
}

/// The font name of a `fonts/` entry: its file name without the extension.
fn font_name_of(entry: &str) -> Option<&str> {
    let file = entry.strip_prefix(FONT_DIR)?;
    let (stem, ext) = file.rsplit_once('.')?;
    let ext = ext.to_ascii_lowercase();
    (!stem.is_empty() && !stem.contains('/') && matches!(ext.as_str(), "ttf" | "otf" | "ttc" | "otc")).then_some(stem)
}

/// Whether `src` starts as a zip file.
pub fn is_zip(src: &[u8]) -> bool {
    src.starts_with(b"PK\x03\x04") || src.starts_with(b"PK\x05\x06")
}

/// Whether a name may stand in the archive: relative, `/`-separated, no
/// `..`, no empty or `.` parts, no backslash or drive letter.
pub fn valid_entry_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 1024
        && !name.starts_with('/')
        && !name.contains(['\\', ':', '\0'])
        && name.split('/').all(|p| !p.is_empty() && p != "." && p != "..")
}

/// Read a packed figure: the figure (Fig 4 or Fig 3.2 inside), its packed
/// pictures in `Document::packed_pictures`, and the reader's warnings.
pub fn read_figz(src: &[u8]) -> Result<(Document, Vec<String>), FormatError> {
    let bad = |m: &str| FormatError::new(format!("packed figure: {m}"));
    let mut zip = zip::ZipArchive::new(Cursor::new(src)).map_err(|e| bad(&e.to_string()))?;
    if zip.len() > MAX_ENTRIES {
        return Err(bad("too many entries"));
    }
    let mut total = 0u64;
    let mut figure = None;
    let mut pictures = Vec::new();
    let mut fonts: Vec<PackedFont> = Vec::new();
    let mut warnings = Vec::new();
    for i in 0..zip.len() {
        let mut entry = zip.by_index(i).map_err(|e| bad(&e.to_string()))?;
        if entry.is_dir() {
            continue;
        }
        if entry.encrypted() {
            return Err(bad("encrypted entries are not read"));
        }
        let name = entry.name().to_string();
        if !valid_entry_name(&name) {
            warnings.push(format!(
                "packed figure: entry {name:?} left out (not a plain relative name)"
            ));
            continue;
        }
        let font = font_name_of(&name).map(str::to_string);
        if name.starts_with(FONT_DIR) && (font.is_none() || fonts.len() >= MAX_FONTS) {
            warnings.push(format!("packed figure: font {name:?} left out"));
            continue;
        }
        let cap = if name == FIGURE_ENTRY {
            crate::MAX_FILE_BYTES as u64
        } else if font.is_some() {
            rustfig_base::text::MAX_PACKED_FONT_BYTES as u64
        } else {
            MAX_PICTURE_BYTES
        };
        // The sizes in the zip may lie: read at most one byte past the cap.
        let mut data = Vec::new();
        (&mut entry)
            .take(cap + 1)
            .read_to_end(&mut data)
            .map_err(|e| bad(&format!("{name}: {e}")))?;
        if data.len() as u64 > cap {
            return Err(bad(&format!("{name} is too large")));
        }
        total += data.len() as u64;
        if total > MAX_TOTAL_BYTES {
            return Err(bad("the entries are too large together"));
        }
        if name == FIGURE_ENTRY {
            figure = Some(data);
        } else if let Some(font) = font {
            if rustfig_base::text::packed_font(&font, data.clone()).is_none() {
                warnings.push(format!("packed figure: font {name:?} left out (not a font file)"));
            } else {
                fonts.push(PackedFont {
                    name: font,
                    bytes: Arc::new(data),
                });
            }
        } else {
            pictures.push(PackedPicture {
                name,
                bytes: Arc::new(data),
            });
        }
    }
    let figure = figure.ok_or_else(|| bad("no figure.fig inside"))?;
    if is_zip(&figure) {
        return Err(bad("figure.fig is itself a zip"));
    }
    let (mut doc, mut w) = crate::read_any_messages(&figure)?;
    warnings.append(&mut w);
    doc.packed_pictures = pictures;
    doc.packed_fonts = fonts;
    Ok((doc, warnings))
}

/// Pack `doc` (Fig 4 text) with the packed pictures its picture objects
/// name; pictures no object names are left out.
pub fn write_figz(doc: &Document) -> Result<Vec<u8>, FormatError> {
    use zip::write::SimpleFileOptions;
    use zip::CompressionMethod;
    let err = |e: zip::result::ZipError| FormatError::new(format!("packing the figure: {e}"));
    let io = |e: std::io::Error| FormatError::new(format!("packing the figure: {e}"));
    // A fixed date: the same figure packs to the same bytes.
    let deflated = SimpleFileOptions::default()
        .compression_method(CompressionMethod::Deflated)
        .last_modified_time(zip::DateTime::default());
    let stored = deflated.compression_method(CompressionMethod::Stored);
    let mut z = zip::ZipWriter::new(Cursor::new(Vec::new()));
    z.start_file(FIGURE_ENTRY, deflated).map_err(err)?;
    z.write_all(crate::fig4::write_fig4(doc).as_bytes()).map_err(io)?;
    let used = picture_names(doc);
    for p in &doc.packed_pictures {
        if p.name == FIGURE_ENTRY || !used.contains(&p.name.as_str()) || !valid_entry_name(&p.name) {
            continue;
        }
        // Compressed formats are stored as they are.
        let b = p.bytes.as_slice();
        let packed_already = b.starts_with(b"\x89PNG") || b.starts_with(&[0xFF, 0xD8]) || b.starts_with(b"GIF8");
        z.start_file(p.name.as_str(), if packed_already { stored } else { deflated })
            .map_err(err)?;
        z.write_all(b).map_err(io)?;
    }
    // The packed fonts its texts use, deflated.
    let used = font_names(doc);
    for f in &doc.packed_fonts {
        if !used.iter().any(|u| u.eq_ignore_ascii_case(f.name.trim())) {
            continue;
        }
        let Some(entry) = font_entry_name(&f.name, &f.bytes) else {
            continue;
        };
        z.start_file(entry, deflated).map_err(err)?;
        z.write_all(&f.bytes).map_err(io)?;
    }
    Ok(z.finish().map_err(err)?.into_inner())
}

/// The system fonts the figure's texts use (groups included), each once,
/// in the order they first appear.
pub fn font_names(doc: &Document) -> Vec<&str> {
    fn walk<'a>(objs: impl Iterator<Item = &'a rustfig_model::Object>, out: &mut Vec<&'a str>) {
        for o in objs {
            match &o.kind {
                rustfig_model::ObjectKind::Text(t) => {
                    if let Some(f) = t.local_font.as_deref().map(str::trim) {
                        if !f.is_empty() && !out.iter().any(|x| x.eq_ignore_ascii_case(f)) {
                            out.push(f);
                        }
                    }
                }
                rustfig_model::ObjectKind::Compound(c) => walk(c.objects.iter(), out),
                _ => {}
            }
        }
    }
    let mut out = Vec::new();
    walk(doc.objects.iter().map(|o| &**o), &mut out);
    out
}

/// The file names of the figure's pictures (groups included), each once.
pub fn picture_names(doc: &Document) -> Vec<&str> {
    fn walk<'a>(objs: impl Iterator<Item = &'a rustfig_model::Object>, out: &mut Vec<&'a str>) {
        for o in objs {
            match &o.kind {
                rustfig_model::ObjectKind::Polyline(p) => {
                    if let Some(pic) = &p.picture {
                        if !pic.file.is_empty() && !out.contains(&pic.file.as_str()) {
                            out.push(&pic.file);
                        }
                    }
                }
                rustfig_model::ObjectKind::Compound(c) => walk(c.objects.iter(), out),
                _ => {}
            }
        }
    }
    let mut out = Vec::new();
    walk(doc.objects.iter().map(|o| &**o), &mut out);
    out
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
mod tests {
    use super::*;

    fn zip_of(entries: &[(&str, &[u8])]) -> Vec<u8> {
        let mut z = zip::ZipWriter::new(Cursor::new(Vec::new()));
        for (n, b) in entries {
            z.start_file(*n, zip::write::SimpleFileOptions::default()).unwrap();
            z.write_all(b).unwrap();
        }
        z.finish().unwrap().into_inner()
    }

    #[test]
    fn names() {
        assert!(valid_entry_name("pictures/a.png"));
        for n in ["", "/a", "../a", "a/../b", "a//b", "./a", "c:/a", "a\\b"] {
            assert!(!valid_entry_name(n), "{n}");
        }
    }

    #[test]
    fn a_figure_with_a_picture_packs_and_reads_back() {
        let fig = "#FIG 4.0\nfigure\npicture 0 0 1200 900 file=\"pictures/a.png\"\n";
        let src = zip_of(&[
            (FIGURE_ENTRY, fig.as_bytes()),
            ("pictures/a.png", b"\x89PNG..."),
            ("x.png", b"unused"),
        ]);
        let (doc, w) = read_figz(&src).unwrap();
        assert!(w.is_empty(), "{w:?}");
        assert_eq!(doc.packed_pictures.len(), 2);
        assert_eq!(doc.packed_picture("pictures/a.png").unwrap().as_slice(), b"\x89PNG...");
        let again = write_figz(&doc).unwrap();
        let (back, _) = read_figz(&again).unwrap();
        // The unused entry is left out.
        assert_eq!(back.packed_pictures.len(), 1);
        assert_eq!(write_figz(&back).unwrap(), again);
    }

    const KEY_FONT: &[u8] = include_bytes!("../../../assets/fonts/rustfig-key-symbols.ttf");

    #[test]
    fn fonts_the_texts_use_are_packed() {
        let fig = "#FIG 4.0\ntext 0 0 \"a\" font=\"Key Symbols\"\n";
        let src = zip_of(&[
            (FIGURE_ENTRY, fig.as_bytes()),
            ("fonts/Key Symbols.ttf", KEY_FONT),
            ("fonts/Unused.ttf", KEY_FONT),
            ("fonts/Broken.ttf", b"not a font"),
            ("fonts/a/b.ttf", KEY_FONT),
        ]);
        let (doc, w) = read_figz(&src).unwrap();
        assert_eq!(w.len(), 2, "{w:?}");
        assert_eq!(doc.packed_fonts.len(), 2);
        assert_eq!(font_names(&doc), vec!["Key Symbols"]);
        let again = write_figz(&doc).unwrap();
        let (back, w) = read_figz(&again).unwrap();
        assert!(w.is_empty(), "{w:?}");
        // The unused font is left out.
        assert_eq!(back.packed_fonts.len(), 1);
        assert_eq!(back.packed_fonts[0].name, "Key Symbols");
        assert_eq!(back.packed_fonts[0].bytes.as_slice(), KEY_FONT);
        assert_eq!(write_figz(&back).unwrap(), again);
        assert_eq!(font_entry_name("A/B", KEY_FONT), None);
        assert_eq!(
            font_entry_name("Fira Sans", b"OTTO").as_deref(),
            Some("fonts/Fira Sans.otf")
        );
    }

    #[test]
    fn too_many_fonts_are_left_out() {
        let names: Vec<String> = (0..MAX_FONTS + 3).map(|i| format!("fonts/F{i}.ttf")).collect();
        let mut entries: Vec<(&str, &[u8])> = vec![(FIGURE_ENTRY, b"#FIG 4.0\n")];
        entries.extend(names.iter().map(|n| (n.as_str(), KEY_FONT)));
        let (doc, w) = read_figz(&zip_of(&entries)).unwrap();
        assert_eq!(doc.packed_fonts.len(), MAX_FONTS);
        assert_eq!(w.len(), 3);
    }

    #[test]
    fn hostile_archives_are_refused() {
        assert!(read_figz(&zip_of(&[("pictures/a.png", b"x")])).is_err());
        assert!(read_figz(b"PK\x03\x04garbage").is_err());
        let inner = zip_of(&[(FIGURE_ENTRY, b"#FIG 4.0\n")]);
        assert!(read_figz(&zip_of(&[(FIGURE_ENTRY, &inner)])).is_err());
        // A path outside the archive is left out with a warning.
        let (_, w) = read_figz(&zip_of(&[(FIGURE_ENTRY, b"#FIG 4.0\n"), ("../evil", b"x")])).unwrap();
        assert_eq!(w.len(), 1);
    }

    #[test]
    fn a_zip_bomb_stops_at_the_cap() {
        // 300 MB of zeros deflate to a few hundred kilobytes.
        let mut z = zip::ZipWriter::new(Cursor::new(Vec::new()));
        z.start_file(FIGURE_ENTRY, zip::write::SimpleFileOptions::default())
            .unwrap();
        z.write_all(b"#FIG 4.0\n").unwrap();
        z.start_file(
            "pictures/big.bin",
            zip::write::SimpleFileOptions::default().large_file(true),
        )
        .unwrap();
        let chunk = vec![0u8; 1 << 20];
        for _ in 0..300 {
            z.write_all(&chunk).unwrap();
        }
        let src = z.finish().unwrap().into_inner();
        assert!(src.len() < 2 << 20);
        let e = read_figz(&src).unwrap_err().to_string();
        assert!(e.contains("too large"), "{e}");
    }
}
