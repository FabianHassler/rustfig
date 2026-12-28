//! Exports and pictures through rustfig-export (fig2dev's drivers, ported):
//!
//! - Every export: the document's objects, as fig2dev's reader would return
//!   them for the saved Fig 3.2 text, go straight to the language's driver
//!   with fig2dev's options ([`export`]); where the reader would print a
//!   message or refuse the file, the text is written and read
//!   ([`export_via_text`], as xfig hands a figure to fig2dev). The combined
//!   LaTeX export (`pdftex`) needs both halves.
//! - Every Fig file (1.3 to 3.2) opens through fig2dev's reader, converted by
//!   `rustfig_format::bridge` (`rustfig_format::read_any`).
//! - Pictures as fig2dev reads them (`readpics.c`), where the `image`
//!   crate can't.
//!
//! The language and option tables are re-exported here ([`languages`],
//! [`options`]) for the export dialog and the CLI.

pub use rustfig_export::util::pdfpic::PdfPicture;
pub use rustfig_export::util::readpics::LoadedPicture;
pub use rustfig_export::{languages, options};

pub mod settings;

use languages::Language;
use rustfig_export::object::Compound;
use rustfig_export::{read, Ctx, Driver};
use rustfig_model::{BoundingBox, Document};
use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;

/// The export language "Fig 3.2 (xfig)": Save as Fig 3.2 (V6), written by
/// RustFig's Fig 3.2 writer, not by a driver.
pub const FIG32: &str = "fig32";

/// Whether rustfig-export writes language `id` (fig2dev's name).
pub fn driver_available(id: &str) -> bool {
    rustfig_export::drivers::driver(id).is_some()
}

/// Whether RustFig can export `lang`: fig2dev's driver for it is ported
/// (for the combined language, the drivers of both halves).
pub fn language_available(lang: &Language) -> bool {
    match lang.id {
        FIG32 => true,
        "pdftex" => driver_available("pdftex") && driver_available("pdftex_t"),
        id => driver_available(id),
    }
}

/// Export `doc` with fig2dev's driver for `lang` (fig2dev's `-L` name):
/// `options` are fig2dev's option letters and arguments, in order (general
/// ones too); `dir` is where relative picture names are found. The output
/// and fig2dev's messages (its warnings); fig2dev's errors are `Err`.
///
/// The drivers get the objects straight from the document
/// ([`rustfig_format::bridge::export_objects`]), the same as through
/// [`export_via_text`] (plan D7); where the Fig file would make fig2dev's
/// reader say something or read it differently, the text path runs.
pub fn export(
    doc: &Document,
    lang: &str,
    options: &[(char, Option<String>)],
    dir: Option<&Path>,
) -> Result<(Vec<u8>, Vec<String>), String> {
    export_typeset(doc, lang, options, dir, None, None)
}

/// [`export`] with special (LaTeX) texts drawn as `typesetter` typesets
/// them (the scene languages and SVG; the others ignore it), and the page
/// covering `bounds` (Fig units; plan F11) instead of the objects' bounds:
/// objects past it are cut off where the language can (the scene
/// languages, SVG, TikZ).
pub fn export_typeset(
    doc: &Document,
    lang: &str,
    options: &[(char, Option<String>)],
    dir: Option<&Path>,
    typesetter: Option<std::sync::Arc<dyn rustfig_export::scene::typeset::TextTypesetter>>,
    bounds: Option<BoundingBox>,
) -> Result<(Vec<u8>, Vec<String>), String> {
    // Save as Fig 3.2 (V6): the Fig 3.2 writer, with what it changed.
    if lang == FIG32 {
        return Ok((
            rustfig_format::write_fig(doc).into_bytes(),
            rustfig_format::fig32_changes(doc),
        ));
    }
    let user_bounds = bounds.map(|b| (b.x1, b.y1, b.x2, b.y2));
    let held = held_pictures(doc, dir);
    let (mut dev, mut ctx) = rustfig_export::prepare(lang, options, dir)?;
    ctx.typesetter = typesetter.clone();
    ctx.user_bounds = user_bounds;
    ctx.pictures = held.clone();
    match rustfig_format::bridge::export_objects(doc, &mut ctx) {
        Some(objects) => finish(lang, dev.as_mut(), &mut ctx, &objects),
        None => {
            let (mut dev, mut ctx) = rustfig_export::prepare(lang, options, dir)?;
            ctx.typesetter = typesetter;
            ctx.user_bounds = user_bounds;
            ctx.pictures = held;
            let fig = rustfig_format::write_fig(doc);
            let objects = read::readfp_fig(&mut ctx, fig.as_bytes()).map_err(|_| ctx.messages.join("\n"))?;
            finish(lang, dev.as_mut(), &mut ctx, &objects)
        }
    }
}

/// [`export`] the way xfig does it: the document written as Fig 3.2 text
/// and read by fig2dev's reader. The reference for [`export`].
pub fn export_via_text(
    doc: &Document,
    lang: &str,
    options: &[(char, Option<String>)],
    dir: Option<&Path>,
) -> Result<(Vec<u8>, Vec<String>), String> {
    let (mut dev, mut ctx) = rustfig_export::prepare(lang, options, dir)?;
    ctx.pictures = held_pictures(doc, dir);
    let fig = rustfig_format::write_fig(doc);
    let objects = read::readfp_fig(&mut ctx, fig.as_bytes()).map_err(|_| ctx.messages.join("\n"))?;
    finish(lang, dev.as_mut(), &mut ctx, &objects)
}

/// The picture files the program holds for `doc`'s pictures, by the name
/// the figure gives them: a packed figure's (V5), else those the browser
/// gave (`picture.store`) where no file on disk has the name.
fn held_pictures(doc: &Document, dir: Option<&Path>) -> HashMap<String, Arc<Vec<u8>>> {
    let mut out = HashMap::new();
    // Nothing held: the figure's pictures are not looked for (a walk over every object).
    if doc.packed_pictures.is_empty() && !crate::import::has_stored_pictures() {
        return out;
    }
    for name in rustfig_format::figz::picture_names(doc) {
        if let Some(b) = doc.packed_picture(name) {
            out.insert(name.to_string(), Arc::clone(b));
            continue;
        }
        let path = crate::import::resolve(name, dir);
        if cfg!(target_arch = "wasm32") || !path.exists() {
            if let Some(b) = crate::import::stored_picture(name) {
                out.insert(name.to_string(), b);
            }
        }
    }
    out
}

fn finish(
    lang: &str,
    dev: &mut dyn Driver,
    ctx: &mut Ctx,
    objects: &Compound,
) -> Result<(Vec<u8>, Vec<String>), String> {
    let status = rustfig_export::convert(ctx, dev, objects)?;
    let messages = std::mem::take(&mut ctx.messages);
    if status.exit != 0 && status.output.is_empty() {
        return Err(if messages.is_empty() {
            format!("fig2dev's {lang} driver failed")
        } else {
            messages.join("\n")
        });
    }
    Ok((status.output, messages))
}

/// Read picture `path` as fig2dev does (`.gz`/`.Z` variants, XBM, XPM,
/// PCX, PDF and the common bitmaps; EPS gives a message).
pub fn load_picture(path: &Path) -> Result<LoadedPicture, String> {
    rustfig_export::util::readpics::load_picture(&mut Ctx::default(), &path.to_string_lossy())
}

/// [`load_picture`] for a picture stored in memory (the browser's files).
pub fn load_picture_bytes(name: &str, data: Vec<u8>) -> Result<LoadedPicture, String> {
    rustfig_export::util::readpics::load_picture_bytes(&mut Ctx::default(), name, data)
}
