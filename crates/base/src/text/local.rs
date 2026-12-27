//! Installed fonts named by a text's comment (`# rustfig-font: <Family Style>`,
//! RustFig plan F7).
//!
//! Fig 3.2 knows fonts only as numbers; RustFig keeps the family of an
//! installed font beside the nearest PostScript font number. A driver that
//! can use the family looks it up here, and falls back to the Fig number
//! when it is not installed.

use super::{Builder, Generic, Metrics, PathOp, Shaped, FIG_PER_POINT, LINE_SPACING, MAX_CHARS};
use fontdb::{Database, Style, Weight};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use ttf_parser::{Face, GlyphId, Tag};

/// The comment prefix (without the `# `).
pub const COMMENT_PREFIX: &str = "rustfig-font:";

/// Largest font file taken in (bytes).
const MAX_FONT_BYTES: usize = 128 << 20;

/// The font name a comment line carries, if it is a `rustfig-font:` line.
pub fn parse_comment(line: &str) -> Option<&str> {
    let l = line.trim();
    let l = l.strip_prefix('#').map_or(l, str::trim_start);
    let name = l.strip_prefix(COMMENT_PREFIX)?.trim();
    (!name.is_empty()).then_some(name)
}

/// What a font lets a document (PDF, a packed figure) carry of it, from
/// its OS/2 `fsType`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Embedding {
    /// A subset of the glyphs used (and so the whole font too).
    Subset,
    /// Only the whole font (0x0100 "no subsetting").
    Whole,
    /// Nothing: restricted license (0x0002), bitmaps only (0x0200), or
    /// outlines the PDF writer can't embed (CFF2, neither CFF nor `glyf`).
    Never,
}

impl Embedding {
    /// From `fsType` (`None`: no OS/2 table, embedding allowed) and
    /// whether the outlines can be embedded.
    pub fn from_fs_type(fs_type: Option<u16>, outlines_ok: bool) -> Embedding {
        let t = fs_type.unwrap_or(0);
        if !outlines_ok || t & 0x0202 != 0 {
            Embedding::Never
        } else if t & 0x0100 != 0 {
            Embedding::Whole
        } else {
            Embedding::Subset
        }
    }

    /// Anything may be embedded.
    pub fn allowed(self) -> bool {
        self != Embedding::Never
    }
}

/// An installed font face, with its file's bytes.
#[derive(Debug)]
pub struct LocalFont {
    /// The name asked for, as the installed fonts spell it (`Family Style`).
    pub name: String,
    pub family: String,
    pub post_script_name: String,
    pub data: Vec<u8>,
    /// Face number in a collection.
    pub index: u32,
    /// OpenType with CFF outlines (else TrueType `glyf`).
    pub cff: bool,
    /// What the font's `fsType` lets a document embed, where the subsetter
    /// can read the font ([`Embedding::Never`] where it can't).
    pub embedding: Embedding,
    pub bold: bool,
    pub italic: bool,
}

impl LocalFont {
    pub fn face(&self) -> Option<Face<'_>> {
        Face::parse(&self.data, self.index).ok()
    }

    /// The glyph of `ch` (0, `.notdef`, when the font has none).
    pub fn glyph(&self, face: &Face<'_>, ch: char) -> u16 {
        face.glyph_index(ch).map_or(0, |g| g.0)
    }

    /// Advance of a glyph in 1/1000 em.
    pub fn advance_1000(&self, face: &Face<'_>, gid: u16) -> f64 {
        let upm = f64::from(face.units_per_em().max(1));
        f64::from(face.glyph_hor_advance(GlyphId(gid)).unwrap_or(0)) * 1000.0 / upm
    }

    /// Glyph outlines and widths, laid out as figbase lays out any font
    /// (without kerning: embedded text uses the same advances).
    pub fn shape(&self, size_pt: f64, text: &str) -> Shaped {
        self.layout(size_pt, text, true)
    }

    /// The extent of `text`, as [`LocalFont::shape`] lays it out.
    pub fn measure(&self, size_pt: f64, text: &str) -> Metrics {
        self.layout(size_pt, text, false).metrics
    }

    fn layout(&self, size_pt: f64, text: &str, outlines: bool) -> Shaped {
        let size = if size_pt.is_finite() {
            size_pt.clamp(0.1, 5000.0)
        } else {
            12.0
        };
        let em = size * FIG_PER_POINT;
        let mut out = Shaped::default();
        let Some(face) = self.face() else {
            return out;
        };
        let scale = em / f64::from(face.units_per_em().max(1));
        let mut count = 0usize;
        let mut y = 0.0;
        let mut nlines = 0usize;
        for line in text.split('\n') {
            if count > MAX_CHARS {
                break;
            }
            // a line break counts as a character, too
            count += 1;
            nlines += 1;
            let mut ops: Vec<PathOp> = Vec::new();
            let mut x = 0.0;
            for ch in line.chars() {
                count += 1;
                if count > MAX_CHARS {
                    break;
                }
                let gid = GlyphId(self.glyph(&face, ch));
                if outlines {
                    let mut b = Builder {
                        ops: &mut ops,
                        scale,
                        dx: x,
                        dy: y,
                        skew: 0.0,
                    };
                    let _ = face.outline_glyph(gid, &mut b);
                }
                x += f64::from(face.glyph_hor_advance(gid).unwrap_or(0)) * scale;
            }
            out.line_widths.push(x);
            out.lines.push(ops);
            y += em * LINE_SPACING;
        }
        let nlines = nlines.max(1);
        out.metrics = Metrics {
            width: out.line_widths.iter().copied().fold(0.0, f64::max),
            ascent: f64::from(face.ascender()) * scale,
            descent: -f64::from(face.descender()) * scale + (nlines - 1) as f64 * em * LINE_SPACING,
            lines: nlines,
        };
        out
    }
}

type Cache = HashMap<String, Option<Arc<LocalFont>>>;

fn cache() -> std::sync::MutexGuard<'static, Cache> {
    static C: std::sync::OnceLock<Mutex<Cache>> = std::sync::OnceLock::new();
    C.get_or_init(|| Mutex::new(HashMap::new()))
        .lock()
        .unwrap_or_else(|e| e.into_inner())
}

pub(crate) fn clear_cache() {
    cache().clear();
    ps_cache().clear();
    *faces_cache() = None;
}

fn weight_label(w: u16) -> &'static str {
    match w {
        0..=150 => "Thin",
        151..=250 => "ExtraLight",
        251..=350 => "Light",
        351..=450 => "",
        451..=550 => "Medium",
        551..=650 => "Semibold",
        651..=750 => "Bold",
        751..=850 => "ExtraBold",
        _ => "Black",
    }
}

/// The face's style words (`Semibold Condensed Italic`); empty for the
/// regular face.
fn style_label(info: &fontdb::FaceInfo) -> String {
    let mut parts: Vec<&str> = Vec::new();
    let w = weight_label(info.weight.0);
    if !w.is_empty() {
        parts.push(w);
    }
    match info.stretch {
        fontdb::Stretch::Normal => {}
        fontdb::Stretch::UltraCondensed | fontdb::Stretch::ExtraCondensed => parts.push("ExtraCondensed"),
        fontdb::Stretch::Condensed | fontdb::Stretch::SemiCondensed => parts.push("Condensed"),
        _ => parts.push("Expanded"),
    }
    if info.style != Style::Normal {
        parts.push(if info.style == Style::Oblique {
            "Oblique"
        } else {
            "Italic"
        });
    }
    parts.join(" ")
}

/// `Family` for the regular face, `Family Label` for the others (the name
/// RustFig's chooser stores).
fn face_name(family: &str, label: &str) -> String {
    if label.is_empty() {
        family.to_string()
    } else {
        format!("{family} {label}")
    }
}

fn face_names(info: &fontdb::FaceInfo) -> Vec<String> {
    let label = style_label(info);
    info.families
        .iter()
        .map(|(family, _)| face_name(family, &label))
        .collect()
}

fn find_id(db: &Database, name: &str) -> Option<fontdb::ID> {
    let want = name.trim().to_lowercase();
    db.faces()
        .filter(|info| face_names(info).iter().any(|n| n.to_lowercase() == want))
        .min_by_key(|info| info.id.to_string())
        .map(|info| info.id)
}

fn fs_type(face: &Face<'_>) -> Option<u16> {
    let t = face.raw_face().table(Tag::from_bytes(b"OS/2"))?;
    let b = t.get(8..10)?;
    Some(u16::from_be_bytes([*b.first()?, *b.get(1)?]))
}

/// A [`LocalFont`] over font data; `embedding` from the font's tables.
fn local_font(name: String, family: String, post_script_name: String, data: Vec<u8>, index: u32) -> Option<LocalFont> {
    if data.len() > MAX_FONT_BYTES {
        return None;
    }
    let face = Face::parse(&data, index).ok()?;
    let tables = face.raw_face();
    let cff = tables.table(Tag::from_bytes(b"CFF ")).is_some();
    let cff2 = tables.table(Tag::from_bytes(b"CFF2")).is_some();
    let glyf = tables.table(Tag::from_bytes(b"glyf")).is_some();
    let embedding = Embedding::from_fs_type(fs_type(&face), !cff2 && (cff || glyf));
    let (bold, italic) = (face.is_bold(), face.is_italic() || face.is_oblique());
    Some(LocalFont {
        name,
        family,
        post_script_name,
        cff,
        embedding,
        bold,
        italic,
        index,
        data,
    })
}

fn load(name: &str) -> Option<Arc<LocalFont>> {
    super::sysfonts::with_db(|db| {
        let id = find_id(db, name)?;
        let info = db.face(id)?;
        let (data, index) = db.with_face_data(id, |d, i| (d.to_vec(), i))?;
        let family = info.families.first().map(|(f, _)| f.clone()).unwrap_or_default();
        let mut font = local_font(
            name.trim().to_string(),
            family,
            info.post_script_name.clone(),
            data,
            index,
        )?;
        font.bold = info.weight >= Weight::SEMIBOLD;
        font.italic = info.style != Style::Normal;
        Some(Arc::new(font))
    })
    .flatten()
}

/// The face a PostScript font is drawn with, as a font a driver can embed.
#[derive(Debug, Clone)]
pub struct PsFace {
    pub font: Arc<LocalFont>,
    /// The face lacks the bold the font asks for: embolden by stroking
    /// (0.04 em wider, as figbase lays it out).
    pub synth_bold: bool,
    /// The face lacks the slant: skew by 0.2.
    pub synth_italic: bool,
}

fn ps_cache() -> std::sync::MutexGuard<'static, HashMap<usize, Arc<LocalFont>>> {
    static C: std::sync::OnceLock<Mutex<HashMap<usize, Arc<LocalFont>>>> = std::sync::OnceLock::new();
    C.get_or_init(|| Mutex::new(HashMap::new()))
        .lock()
        .unwrap_or_else(|e| e.into_inner())
}

/// A name of the face, from its `name` table.
fn face_name_entry(face: &Face<'_>, id: u16) -> Option<String> {
    face.names()
        .into_iter()
        .filter(|n| n.name_id == id && n.is_unicode())
        .find_map(|n| n.to_string())
        .filter(|s| !s.trim().is_empty())
}

/// The face figbase draws PostScript font `font` (0–34) with: the installed
/// clone (TeX Gyre or another) when found, else a built-in fallback.
pub fn ps_face(font: i32) -> Option<PsFace> {
    let req = super::FontRequest::for_fig(font, true);
    let (lf, synth_bold, synth_italic) = super::select(&req)?;
    let key = std::ptr::from_ref(lf) as usize;
    if let Some(f) = ps_cache().get(&key) {
        return Some(PsFace {
            font: f.clone(),
            synth_bold,
            synth_italic,
        });
    }
    let family = face_name_entry(&lf.face, ttf_parser::name_id::FAMILY).unwrap_or_else(|| lf.key.clone());
    let ps_name = face_name_entry(&lf.face, ttf_parser::name_id::POST_SCRIPT_NAME).unwrap_or_default();
    let font = Arc::new(local_font(lf.key.clone(), family, ps_name, lf.data.to_vec(), lf.index)?);
    let mut c = ps_cache();
    c.insert(key, font.clone());
    Some(PsFace {
        font,
        synth_bold,
        synth_italic,
    })
}

/// Most bytes of one font in a packed figure (`docs/fig4.md` section 11).
pub const MAX_PACKED_FONT_BYTES: usize = 32 << 20;

fn packed() -> std::sync::MutexGuard<'static, HashMap<String, Arc<LocalFont>>> {
    static C: std::sync::OnceLock<Mutex<HashMap<String, Arc<LocalFont>>>> = std::sync::OnceLock::new();
    C.get_or_init(|| Mutex::new(HashMap::new()))
        .lock()
        .unwrap_or_else(|e| e.into_inner())
}

/// The face of a font file that `name` (`Family Style`) denotes: in a
/// collection the face whose family and style give the name, else the first.
fn face_index(data: &[u8], name: &str) -> u32 {
    let want = name.trim().to_lowercase();
    let count = ttf_parser::fonts_in_collection(data).unwrap_or(1).min(64);
    (0..count)
        .find(|&i| {
            Face::parse(data, i).ok().is_some_and(|face| {
                let family = face_name_entry(&face, 16).or_else(|| face_name_entry(&face, ttf_parser::name_id::FAMILY));
                let style =
                    face_name_entry(&face, 17).or_else(|| face_name_entry(&face, ttf_parser::name_id::SUBFAMILY));
                let (Some(family), style) = (family, style.unwrap_or_default()) else {
                    return false;
                };
                let label = if style.eq_ignore_ascii_case("regular") {
                    ""
                } else {
                    style.as_str()
                };
                face_name(&family, label).to_lowercase() == want
            })
        })
        .unwrap_or(0)
}

/// A packed font file as the font `name`; `None` when it is too large or
/// does not parse.
pub fn packed_font(name: &str, data: Vec<u8>) -> Option<LocalFont> {
    if data.len() > MAX_PACKED_FONT_BYTES {
        return None;
    }
    let index = face_index(&data, name);
    let face = Face::parse(&data, index).ok()?;
    let family = face_name_entry(&face, ttf_parser::name_id::FAMILY).unwrap_or_else(|| name.trim().to_string());
    let ps_name = face_name_entry(&face, ttf_parser::name_id::POST_SCRIPT_NAME).unwrap_or_default();
    local_font(name.trim().to_string(), family, ps_name, data, index)
}

/// Fonts a packed figure carries, drawn where the font is not installed.
/// They stay private to this program (never installed on the system); a
/// name given again takes the new file.
pub fn use_packed_fonts(fonts: &[(String, Arc<Vec<u8>>)]) {
    for (name, data) in fonts {
        let Some(font) = packed_font(name, data.to_vec()) else {
            continue;
        };
        let key = name.trim().to_lowercase();
        let mut p = packed();
        if p.len() >= 256 && !p.contains_key(&key) {
            continue;
        }
        p.insert(key.clone(), Arc::new(font));
        drop(p);
        cache().remove(&key);
    }
}

/// The installed face a `rustfig-font:` name denotes, else the packed font
/// of that name ([`use_packed_fonts`]); with the built-in fonts only, the
/// packed font alone.
pub fn find_local_font(name: &str) -> Option<Arc<LocalFont>> {
    let key = name.trim().to_lowercase();
    if super::builtin_fonts() {
        return packed().get(&key).cloned();
    }
    if let Some(hit) = cache().get(&key) {
        return hit.clone();
    }
    let found = load(name).or_else(|| packed().get(&key).cloned());
    let mut c = cache();
    if c.len() > 256 {
        c.clear();
    }
    c.insert(key, found.clone());
    found
}

/// One face of an installed family, as a font chooser lists it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LocalFace {
    pub family: String,
    /// `Regular`, `Bold`, `Italic`, `Semibold Italic`, ...
    pub label: String,
    /// What a text stores and the chooser shows: the family for the regular
    /// face, `Family Label` for the others.
    pub name: String,
    pub generic: Generic,
    pub bold: bool,
    pub italic: bool,
}

fn faces_cache() -> std::sync::MutexGuard<'static, Option<Arc<Vec<LocalFace>>>> {
    static C: std::sync::OnceLock<Mutex<Option<Arc<Vec<LocalFace>>>>> = std::sync::OnceLock::new();
    C.get_or_init(|| Mutex::new(None))
        .lock()
        .unwrap_or_else(|e| e.into_inner())
}

/// Every installed face with the Latin letters, by family (empty with the
/// built-in fonts).
pub fn local_faces() -> Arc<Vec<LocalFace>> {
    if super::builtin_fonts() {
        return Arc::new(Vec::new());
    }
    if let Some(v) = faces_cache().as_ref() {
        return v.clone();
    }
    let list = Arc::new(super::sysfonts::with_db(describe).unwrap_or_default());
    *faces_cache() = Some(list.clone());
    list
}

fn is_serif_name(n: &str) -> bool {
    let n = n.to_lowercase();
    if [
        "sans",
        "gothic",
        "grotesk",
        "grotesque",
        "helvet",
        "arial",
        "verdana",
        "tahoma",
        "calibri",
    ]
    .iter()
    .any(|k| n.contains(k))
    {
        return false;
    }
    [
        "serif",
        "roman",
        "times",
        "georgia",
        "garamond",
        "palatino",
        "book",
        "minion",
        "caslon",
        "baskerville",
        "didot",
        "cambria",
        "century",
        "charter",
        "cmu",
        "latin modern",
        "termes",
        "antiqua",
    ]
    .iter()
    .any(|k| n.contains(k))
}

/// macOS's private system fonts (".SF NS", ".Apple Color Emoji UI"): their
/// names start with a dot, they are not meant for documents and can change
/// with every system update, so the list leaves them out.
fn is_hidden_family(family: &str) -> bool {
    family.starts_with('.')
}

/// Whether the face has the Latin letters. Text is laid out left to right
/// without shaping, so a font for Arabic, Hebrew or an Indic script would
/// come out wrong; the list offers only fonts with Latin letters.
fn has_latin(db: &Database, id: fontdb::ID) -> bool {
    db.with_face_data(id, |data, index| {
        let face = Face::parse(data, index).ok()?;
        Some(
            ('a'..='z')
                .chain('A'..='Z')
                .all(|c| face.glyph_index(c).is_some_and(|g| g.0 != 0)),
        )
    })
    .flatten()
    .unwrap_or(false)
}

fn describe(db: &Database) -> Vec<LocalFace> {
    let mut out: Vec<LocalFace> = Vec::new();
    for info in db.faces() {
        let Some((family, _)) = info
            .families
            .iter()
            .find(|(_, l)| *l == fontdb::Language::English_UnitedStates)
            .or_else(|| info.families.first())
        else {
            continue;
        };
        if is_hidden_family(family) || !has_latin(db, info.id) {
            continue;
        }
        let style = style_label(info);
        let name = face_name(family, &style);
        if out.iter().any(|f| f.name == name) {
            continue;
        }
        let generic = if info.monospaced {
            Generic::Mono
        } else if is_serif_name(family) {
            Generic::Serif
        } else {
            Generic::Sans
        };
        out.push(LocalFace {
            family: family.clone(),
            label: if style.is_empty() { "Regular".to_string() } else { style },
            name,
            generic,
            bold: info.weight >= Weight::SEMIBOLD,
            italic: info.style != Style::Normal,
        });
    }
    out.sort_by_key(|f| {
        (
            f.family.to_lowercase(),
            u8::from(f.bold) * 2 + u8::from(f.italic),
            f.name.clone(),
        )
    });
    out
}

#[cfg(test)]
mod tests {
    #[test]
    fn packed_fonts_stand_in_for_missing_ones() {
        const KEY_FONT: &[u8] = include_bytes!("../../../../assets/fonts/rustfig-key-symbols.ttf");
        let name = "RustFig Packed Test Bold";
        assert!(super::packed_font(name, b"junk".to_vec()).is_none());
        let before = super::find_local_font(name);
        assert!(before.is_none());
        super::use_packed_fonts(&[(name.to_string(), std::sync::Arc::new(KEY_FONT.to_vec()))]);
        let f = super::find_local_font(&name.to_lowercase()).expect("the packed font");
        assert_eq!(f.name, name);
        assert_eq!(f.data.as_slice(), KEY_FONT);
        assert!(f.face().is_some());
    }

    #[test]
    fn embedding_from_fs_type() {
        use Embedding::*;
        assert_eq!(Embedding::from_fs_type(None, true), Subset);
        assert_eq!(Embedding::from_fs_type(Some(0), true), Subset);
        assert_eq!(Embedding::from_fs_type(Some(0x0004), true), Subset);
        assert_eq!(Embedding::from_fs_type(Some(0x0008), true), Subset);
        assert_eq!(Embedding::from_fs_type(Some(0x0100), true), Whole);
        assert_eq!(Embedding::from_fs_type(Some(0x0108), true), Whole);
        assert_eq!(Embedding::from_fs_type(Some(0x0002), true), Never);
        assert_eq!(Embedding::from_fs_type(Some(0x0200), true), Never);
        assert_eq!(Embedding::from_fs_type(Some(0x0302), true), Never);
        assert_eq!(Embedding::from_fs_type(Some(0), false), Never);
        assert!(Whole.allowed() && Subset.allowed() && !Never.allowed());
    }

    use super::*;

    #[test]
    fn parses_the_comment() {
        assert_eq!(parse_comment("# rustfig-font: Foo Bold"), Some("Foo Bold"));
        assert_eq!(parse_comment("rustfig-font:Foo"), Some("Foo"));
        assert_eq!(parse_comment("rustfig-font:  "), None);
        assert_eq!(parse_comment("other"), None);
    }

    #[test]
    fn dot_families_are_hidden_and_serifs_guessed() {
        assert!(is_hidden_family(".SF NS"));
        assert!(is_hidden_family(".Apple Color Emoji UI"));
        assert!(!is_hidden_family("Helvetica"));
        assert!(is_serif_name("Minion Pro"));
        assert!(!is_serif_name("DejaVu Sans"));
    }

    #[test]
    fn missing_family_is_none() {
        assert!(find_local_font("No Such Family Anywhere").is_none());
    }
}
