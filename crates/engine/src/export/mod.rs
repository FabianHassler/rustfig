//! fig2dev in the engine (`fig2dev`, a program of its own that
//! RustFig depends on, plan B12):
//!
//! - Every export goes through fig2dev: the document's objects, as fig2dev's
//!   reader would return them for the saved Fig 3.2 text, go straight to
//!   the language's driver with fig2dev's options ([`export`]); where the
//!   reader would print a message or refuse the file, the text is written
//!   and read ([`export_via_text`], as xfig hands a figure to fig2dev). A
//!   language is available as soon as `rustfig_export::drivers::driver` provides
//!   it; the combined LaTeX exports (`pstex`, `pdftex`, `pspdftex`) need
//!   both halves.
//! - Every Fig file (1.3 to 3.2) opens through fig2dev's reader, converted by
//!   `rustfig_format::bridge` (`rustfig_format::read_any`).
//! - Pictures as fig2dev reads them (`readpics.c`), where the `image`
//!   crate can't.
//!
//! fig2dev's language and option tables are re-exported here
//! ([`languages`], [`options`]) for the export dialog and the CLI.

pub use rustfig_export::util::pdfpic::PdfPicture;
pub use rustfig_export::util::readpics::LoadedPicture;
pub use rustfig_export::{languages, options};

use languages::Language;
use rustfig_export::object::Compound;
use rustfig_export::{read, Ctx, Driver};
use rustfig_model::{BoundingBox, Document};
use std::path::Path;

/// Whether the fig2dev crate writes language `id` (fig2dev's name).
pub fn driver_available(id: &str) -> bool {
    rustfig_export::drivers::driver(id).is_some()
}

/// Whether RustFig can export `lang`: fig2dev's driver for it is ported
/// (for the combined language, the drivers of both halves).
pub fn language_available(lang: &Language) -> bool {
    match lang.id {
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
    let user_bounds = bounds.map(|b| (b.x1, b.y1, b.x2, b.y2));
    let (mut dev, mut ctx) = setup(lang, options, dir)?;
    ctx.typesetter = typesetter.clone();
    ctx.user_bounds = user_bounds;
    match rustfig_format::bridge::export_objects(doc, &mut ctx) {
        Some(objects) => finish(lang, dev.as_mut(), &mut ctx, &objects),
        None => {
            let (mut dev, mut ctx) = setup(lang, options, dir)?;
            ctx.typesetter = typesetter;
            ctx.user_bounds = user_bounds;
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
    let (mut dev, mut ctx) = setup(lang, options, dir)?;
    let fig = rustfig_format::write_fig(doc);
    let objects = read::readfp_fig(&mut ctx, fig.as_bytes()).map_err(|_| ctx.messages.join("\n"))?;
    finish(lang, dev.as_mut(), &mut ctx, &objects)
}

/// The driver and the context with fig2dev's options applied.
fn setup(lang: &str, options: &[(char, Option<String>)], dir: Option<&Path>) -> Result<(Box<dyn Driver>, Ctx), String> {
    rustfig_export::prepare(lang, options, dir)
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
/// PCX, EPS, PDF and the common bitmaps).
pub fn load_picture(path: &Path) -> Result<LoadedPicture, String> {
    rustfig_export::util::readpics::load_picture(&mut Ctx::default(), &path.to_string_lossy())
}

/// [`load_picture`] for a picture stored in memory (the browser's files).
pub fn load_picture_bytes(name: &str, data: Vec<u8>) -> Result<LoadedPicture, String> {
    rustfig_export::util::readpics::load_picture_bytes(&mut Ctx::default(), name, data)
}

/// An EPS file as a PDF page by ghostscript, when it is installed (B15;
/// fig2dev's `util::gs`: `gs` on `PATH`, no shell, time and size limits).
#[cfg(not(target_arch = "wasm32"))]
pub fn gs_eps_to_pdf(eps: &[u8]) -> Result<std::sync::Arc<Vec<u8>>, String> {
    rustfig_export::util::gs::eps_to_pdf(eps)
}
