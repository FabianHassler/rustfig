//! WYSIWYG LaTeX text (plan F8): special texts typeset by the installed TeX.
//!
//! The canvas asks [`LatexPreview::typesetter`] for a [`Typesetter`]; it
//! answers `None` for a text until a background job has run
//! `pdflatex`/`lualatex` on it and kept the PDF as a vector picture (the rasterizer renders it at the size shown, so it is sharp at every zoom), so the raw
//! source shows meanwhile (and when TeX is missing, off, or failed). Results
//! are cached per text, font, size and color. The texts waiting are typeset
//! together, one page each, in one TeX run (a figure's 40 labels cost one
//! start of TeX, not 40); when that run fails, each is run alone so an error
//! stays with its text. Nothing here touches the
//! drawing or the exports. Native only: on wasm no job ever starts.

use rustfig_render::{Typeset, TypesetRequest, Typesetter};
use std::collections::{HashMap, VecDeque};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};

/// A TeX run is killed after this many seconds.
pub const MAX_TEX_SECONDS: u64 = 20;
/// Longest text sent to TeX, in bytes.
pub const MAX_TEXT_BYTES: usize = 4000;
/// Longest extra preamble, in bytes.
pub const MAX_PREAMBLE_BYTES: usize = 8000;
/// Typeset pictures kept (oldest dropped first).
pub const MAX_CACHE: usize = 512;
/// Jobs waiting or running at once; further texts wait for the next frame.
pub const MAX_PENDING: usize = 64;
/// Most texts typeset in one TeX run.
pub const MAX_BATCH: usize = 64;
/// Largest PDF read back, in bytes.
pub const MAX_PDF_BYTES: u64 = 8 << 20;

/// The preferences that matter here.
#[derive(Debug, Clone, PartialEq)]
pub struct PreviewSettings {
    pub enabled: bool,
    /// Program name or path; empty looks for `pdflatex`, then `lualatex`.
    pub program: String,
    /// The open figure's own preamble ([`rustfig_model::Document::latex_preamble`]).
    /// Typesetting depends on nothing else, so a figure typesets the same
    /// everywhere; the user's preamble in the settings only starts new figures.
    pub document_preamble: String,
}

impl PreviewSettings {
    /// The preamble TeX gets after [`BASE_PREAMBLE`]: the figure's.
    pub fn tex_preamble(&self) -> String {
        self.document_preamble.clone()
    }
}

impl Default for PreviewSettings {
    fn default() -> Self {
        PreviewSettings {
            enabled: true,
            program: String::new(),
            document_preamble: String::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct Key {
    text: String,
    font: i32,
    postscript: bool,
    /// Size in hundredths of a point.
    size: i64,
    rgb: [u8; 3],
}

#[derive(Debug, Clone)]
enum Entry {
    Pending,
    Ready(Typeset),
    /// TeX's error, as the message panel shows it (no TeX runs on the web).
    #[cfg_attr(target_arch = "wasm32", allow(dead_code))]
    Failed(String),
}

#[derive(Debug, Default)]
struct Cache {
    map: HashMap<Key, Entry>,
    order: VecDeque<Key>,
    pending: usize,
    /// Texts waiting for the worker, in the order asked.
    queue: Vec<Key>,
    /// A worker thread is typesetting the queue (no threads on the web).
    #[cfg_attr(target_arch = "wasm32", allow(dead_code))]
    worker: bool,
    /// Errors not yet shown in the message panel.
    messages: Vec<String>,
}

impl Cache {
    /// Store a finished `entry` for `key`; a pending entry it replaces no
    /// longer counts as pending (the worker's `finish` then finds it done
    /// and leaves the count alone, which leaked one per text before).
    #[cfg_attr(target_arch = "wasm32", allow(dead_code))]
    fn put_done(&mut self, key: Key, entry: Entry) {
        match self.map.insert(key.clone(), entry) {
            Some(Entry::Pending) => self.pending = self.pending.saturating_sub(1),
            Some(_) => {}
            None => self.order.push_back(key),
        }
    }
}

#[derive(Debug)]
struct Inner {
    settings: Mutex<PreviewSettings>,
    /// The TeX program found for the settings.
    program: Mutex<Option<PathBuf>>,
    cache: Mutex<Cache>,
    /// Counts finished jobs (the canvas redraws when it changes).
    generation: AtomicU64,
    /// One TeX at a time.
    #[cfg_attr(target_arch = "wasm32", allow(dead_code))]
    gate: Mutex<()>,
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    // A poisoned lock only means a job thread died; the data is still usable.
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// The shared state of the preview: settings, cache, background jobs.
#[derive(Debug, Clone)]
pub struct LatexPreview {
    inner: Arc<Inner>,
}

impl Default for LatexPreview {
    fn default() -> Self {
        LatexPreview::new()
    }
}

impl LatexPreview {
    pub fn new() -> LatexPreview {
        let p = LatexPreview {
            inner: Arc::new(Inner {
                settings: Mutex::new(PreviewSettings::default()),
                program: Mutex::new(None),
                cache: Mutex::new(Cache::default()),
                generation: AtomicU64::new(0),
                gate: Mutex::new(()),
            }),
        };
        *lock(&p.inner.program) = find_tex("");
        p
    }

    /// Change the settings; a change drops the cache.
    pub fn configure(&self, mut s: PreviewSettings) {
        s.document_preamble
            .truncate(floor_boundary(&s.document_preamble, MAX_PREAMBLE_BYTES));
        let mut cur = lock(&self.inner.settings);
        if *cur == s {
            return;
        }
        let program_changed = cur.program != s.program;
        *cur = s.clone();
        drop(cur);
        if program_changed || lock(&self.inner.program).is_none() {
            *lock(&self.inner.program) = find_tex(&s.program);
        }
        {
            let mut c = lock(&self.inner.cache);
            // Running jobs find their entry gone and drop their result.
            c.map.clear();
            c.order.clear();
            c.messages.clear();
            c.queue.clear();
            c.pending = 0;
        }
        self.inner.generation.fetch_add(1, Ordering::Relaxed);
    }

    /// Use the open figure's preamble; a change drops the cache.
    pub fn set_document_preamble(&self, preamble: &str) {
        let mut s = self.settings();
        if s.document_preamble != preamble {
            s.document_preamble = preamble.to_string();
            self.configure(s);
        }
    }

    pub fn settings(&self) -> PreviewSettings {
        lock(&self.inner.settings).clone()
    }

    /// The TeX program in use, when there is one.
    pub fn program(&self) -> Option<PathBuf> {
        lock(&self.inner.program).clone()
    }

    /// Whether texts get typeset: on, native, and a TeX program found.
    pub fn active(&self) -> bool {
        cfg!(not(target_arch = "wasm32")) && lock(&self.inner.settings).enabled && self.program().is_some()
    }

    /// Changes whenever a job finishes or the settings change.
    pub fn generation(&self) -> u64 {
        self.inner.generation.load(Ordering::Relaxed)
    }

    /// Jobs waiting or running.
    pub fn pending(&self) -> usize {
        lock(&self.inner.cache).pending
    }

    /// Errors of finished jobs, once each, for the message panel.
    pub fn take_messages(&self) -> Vec<String> {
        std::mem::take(&mut lock(&self.inner.cache).messages)
    }

    /// The typeset picture for sizes (bounds, picking); never starts TeX.
    pub fn peek(&self, req: &TypesetRequest<'_>) -> Option<Typeset> {
        if !self.acceptable(req) {
            return None;
        }
        match lock(&self.inner.cache).map.get(&Self::base_key(req)) {
            Some(Entry::Ready(t)) => Some(t.clone()),
            _ => None,
        }
    }

    /// The typeset text, running TeX now when it is not cached yet (a
    /// command that needs the size at once: the box of `shape.text`).
    pub fn typeset_wait(&self, req: &TypesetRequest<'_>) -> Option<Typeset> {
        if !self.acceptable(req) {
            return None;
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            self.typeset_now(req).ok()
        }
        #[cfg(target_arch = "wasm32")]
        {
            None
        }
    }

    fn base_key(req: &TypesetRequest<'_>) -> Key {
        Key {
            text: req.text.to_string(),
            font: req.font,
            postscript: req.postscript,
            size: (req.size * 100.0).round() as i64,
            rgb: [req.color.r, req.color.g, req.color.b],
        }
    }

    fn acceptable(&self, req: &TypesetRequest<'_>) -> bool {
        self.active()
            && !req.text.trim().is_empty()
            && req.text.len() <= MAX_TEXT_BYTES
            && req.size.is_finite()
            && req.size > 0.0
            && req.size <= 1000.0
    }

    /// The source for the render crate, `None` when nothing would be typeset.
    pub fn typesetter(&self) -> Option<Arc<dyn Typesetter>> {
        self.active()
            .then(|| Arc::new(Handle(self.clone())) as Arc<dyn Typesetter>)
    }

    fn lookup(&self, req: &TypesetRequest<'_>) -> Option<Typeset> {
        if !self.acceptable(req) {
            return None;
        }
        let key = Self::base_key(req);
        {
            let mut c = lock(&self.inner.cache);
            match c.map.get(&key) {
                Some(Entry::Ready(t)) => return Some(t.clone()),
                Some(_) => return None,
                None => {}
            }
            if c.pending >= MAX_PENDING {
                return None;
            }
            c.map.insert(key.clone(), Entry::Pending);
            c.pending += 1;
        }
        self.spawn(key);
        None
    }

    /// Queue `key`; start the worker unless it runs.
    #[cfg(not(target_arch = "wasm32"))]
    fn spawn(&self, key: Key) {
        {
            let mut c = lock(&self.inner.cache);
            c.queue.push(key);
            if std::mem::replace(&mut c.worker, true) {
                return;
            }
        }
        let me = self.clone();
        let spawned = std::thread::Builder::new()
            .name("latex-preview".into())
            .spawn(move || me.work());
        if spawned.is_err() {
            // Cannot start a thread: forget the pending entries so a later
            // frame tries again.
            let mut c = lock(&self.inner.cache);
            c.map.retain(|_, e| !matches!(e, Entry::Pending));
            c.queue.clear();
            c.pending = 0;
            c.worker = false;
        }
    }

    #[cfg(target_arch = "wasm32")]
    fn spawn(&self, key: Key) {
        self.finish(key, Err("TeX does not run in the browser".to_string()));
    }

    /// The worker: typeset what is queued, one TeX run per batch, until
    /// the queue is empty.
    #[cfg(not(target_arch = "wasm32"))]
    fn work(&self) {
        loop {
            let batch: Vec<Key> = {
                let mut c = lock(&self.inner.cache);
                let take = c.queue.len().min(MAX_BATCH);
                let queued: Vec<Key> = c.queue.drain(..take).collect();
                // Dropped from the cache by a settings change while waiting?
                let keys: Vec<Key> = queued
                    .into_iter()
                    .filter(|k| matches!(c.map.get(k), Some(Entry::Pending)))
                    .collect();
                if keys.is_empty() && c.queue.is_empty() {
                    c.worker = false;
                    return;
                }
                keys
            };
            if batch.is_empty() {
                continue;
            }
            let _one_at_a_time = lock(&self.inner.gate);
            let settings = self.settings();
            let results = match self.program() {
                Some(p) => std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    typeset_batch(&p, &settings.tex_preamble(), &batch)
                }))
                .unwrap_or_else(|_| {
                    batch
                        .iter()
                        .map(|_| Err("internal error while typesetting".to_string()))
                        .collect()
                }),
                None => batch.iter().map(|_| Err("no TeX program found".to_string())).collect(),
            };
            for (key, result) in batch.into_iter().zip(results) {
                self.finish(key, result);
            }
        }
    }

    fn finish(&self, key: Key, result: Result<Typeset, String>) {
        let mut c = lock(&self.inner.cache);
        if !matches!(c.map.get(&key), Some(Entry::Pending)) {
            return;
        }
        c.pending = c.pending.saturating_sub(1);
        let entry = match result {
            Ok(t) => Entry::Ready(t),
            Err(e) => {
                let m = failure(&key, &e);
                c.messages.push(m.clone());
                Entry::Failed(m)
            }
        };
        c.map.insert(key.clone(), entry);
        c.order.push_back(key);
        while c.order.len() > MAX_CACHE {
            if let Some(old) = c.order.pop_front() {
                c.map.remove(&old);
            }
        }
        drop(c);
        self.inner.generation.fetch_add(1, Ordering::Relaxed);
    }
}

/// Typesets for an export: waits for TeX instead of answering later. Uses
/// the preview's program, preamble and cache, but not its on/off switch
/// (the export's option decides). `None` on wasm and without TeX.
impl LatexPreview {
    pub fn export_typesetter(&self) -> Option<Arc<ExportTypesetter>> {
        if cfg!(target_arch = "wasm32") {
            return None;
        }
        self.program().map(|_| {
            Arc::new(ExportTypesetter {
                preview: self.clone(),
                errors: Mutex::new(Vec::new()),
            })
        })
    }

    /// The typeset text, or TeX's error (`None`: not a text TeX is asked for).
    #[cfg(not(target_arch = "wasm32"))]
    fn typeset_now(&self, req: &TypesetRequest<'_>) -> Result<Typeset, Option<String>> {
        if req.text.trim().is_empty()
            || req.text.len() > MAX_TEXT_BYTES
            || !(req.size.is_finite() && req.size > 0.0 && req.size <= 1000.0)
        {
            return Err(None);
        }
        let key = Self::base_key(req);
        match lock(&self.inner.cache).map.get(&key) {
            Some(Entry::Ready(t)) => return Ok(t.clone()),
            Some(Entry::Failed(m)) => return Err(Some(m.clone())),
            _ => {}
        }
        let program = self.program().ok_or(None)?;
        let settings = self.settings();
        let result = {
            let _one_at_a_time = lock(&self.inner.gate);
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                run_tex(&program, &settings.tex_preamble(), &key)
            }))
            .unwrap_or_else(|_| Err("internal error while typesetting".to_string()))
        };
        let mut c = lock(&self.inner.cache);
        match result {
            Ok(t) => {
                if !matches!(c.map.get(&key), Some(Entry::Pending)) {
                    c.map.insert(key.clone(), Entry::Ready(t.clone()));
                    c.order.push_back(key);
                    while c.order.len() > MAX_CACHE {
                        if let Some(old) = c.order.pop_front() {
                            c.map.remove(&old);
                        }
                    }
                }
                Ok(t)
            }
            Err(e) => {
                let m = failure(&key, &e);
                c.messages.push(m.clone());
                Err(Some(m))
            }
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
impl LatexPreview {
    /// An export's special texts, all in one TeX run, so that they are
    /// pages of one file and the export has their fonts once; nothing when
    /// they already are (the canvas typeset them together).
    fn prepare_now(&self, requests: &[TypesetRequest<'_>]) {
        let mut keys: Vec<Key> = Vec::new();
        for r in requests {
            if r.text.trim().is_empty()
                || r.text.len() > MAX_TEXT_BYTES
                || !(r.size.is_finite() && r.size > 0.0 && r.size <= 1000.0)
            {
                continue;
            }
            let k = Self::base_key(r);
            if !keys.contains(&k) {
                keys.push(k);
            }
        }
        if keys.len() < 2 {
            return;
        }
        {
            let c = lock(&self.inner.cache);
            let ready: Vec<&Typeset> = keys
                .iter()
                .filter_map(|k| match c.map.get(k) {
                    Some(Entry::Ready(t)) => Some(t),
                    _ => None,
                })
                .collect();
            if ready.len() == keys.len() && ready.windows(2).all(|w| w[0].pdf.shares_file(&w[1].pdf)) {
                return;
            }
        }
        let Some(program) = self.program() else {
            return;
        };
        let settings = self.settings();
        let mut all = Vec::new();
        for chunk in keys.chunks(MAX_BATCH) {
            let results = {
                let _one_at_a_time = lock(&self.inner.gate);
                std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    typeset_batch(&program, &settings.tex_preamble(), chunk)
                }))
                .unwrap_or_default()
            };
            all.extend(chunk.iter().cloned().zip(results));
        }
        let mut c = lock(&self.inner.cache);
        for (key, result) in all {
            // A failed text is left as it was: `typeset` runs it alone and
            // reports its error.
            if let Ok(t) = result {
                c.put_done(key, Entry::Ready(t));
            }
        }
        while c.order.len() > MAX_CACHE {
            if let Some(old) = c.order.pop_front() {
                if let Some(Entry::Pending) = c.map.remove(&old) {
                    c.pending = c.pending.saturating_sub(1);
                }
            }
        }
    }
}

/// Jobs started (each TeX run gets its own folder).
#[cfg(not(target_arch = "wasm32"))]
static JOBS: AtomicU64 = AtomicU64::new(0);

/// The typesetter of one export ([`LatexPreview::export_typesetter`]): it
/// keeps the errors of the texts TeX could not typeset, which the export
/// reports as warnings (the texts show as their source).
#[derive(Debug)]
pub struct ExportTypesetter {
    #[cfg_attr(target_arch = "wasm32", allow(dead_code))]
    preview: LatexPreview,
    errors: Mutex<Vec<String>>,
}

impl ExportTypesetter {
    /// TeX's errors so far, each once.
    pub fn errors(&self) -> Vec<String> {
        lock(&self.errors).clone()
    }
}

impl Typesetter for ExportTypesetter {
    #[cfg(not(target_arch = "wasm32"))]
    fn typeset(&self, req: &TypesetRequest<'_>) -> Option<Typeset> {
        match self.preview.typeset_now(req) {
            Ok(t) => Some(t),
            Err(m) => {
                if let Some(m) = m {
                    let mut errors = lock(&self.errors);
                    if !errors.contains(&m) {
                        errors.push(m);
                    }
                }
                None
            }
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn prepare(&self, requests: &[TypesetRequest<'_>]) {
        self.preview.prepare_now(requests);
    }

    #[cfg(target_arch = "wasm32")]
    fn typeset(&self, _req: &TypesetRequest<'_>) -> Option<Typeset> {
        None
    }
}

#[derive(Debug)]
struct Handle(LatexPreview);

impl Typesetter for Handle {
    fn typeset(&self, req: &TypesetRequest<'_>) -> Option<Typeset> {
        self.0.lookup(req)
    }
}

/// A text's TeX error for the message panel and the export's warnings.
fn failure(key: &Key, e: &str) -> String {
    let first = key.text.lines().next().unwrap_or_default();
    format!("LaTeX text \"{}\": {e}", shorten(first, 30))
}

fn floor_boundary(s: &str, max: usize) -> usize {
    let mut n = max.min(s.len());
    while n > 0 && !s.is_char_boundary(n) {
        n -= 1;
    }
    n
}

fn shorten(s: &str, n: usize) -> String {
    let end = floor_boundary(s, n);
    if end < s.len() {
        format!("{}...", s.get(..end).unwrap_or_default())
    } else {
        s.to_string()
    }
}

/// `program` as a path, or `pdflatex` / `lualatex` on the `PATH` and in the
/// usual TeX folders.
pub fn find_tex(program: &str) -> Option<PathBuf> {
    if cfg!(target_arch = "wasm32") {
        return None;
    }
    let names: Vec<&str> = if program.trim().is_empty() {
        vec!["pdflatex", "lualatex"]
    } else {
        vec![program.trim()]
    };
    let mut dirs: Vec<PathBuf> = std::env::var_os("PATH")
        .map(|p| std::env::split_paths(&p).collect())
        .unwrap_or_default();
    for extra in ["/Library/TeX/texbin", "/usr/local/bin", "/opt/homebrew/bin", "/usr/bin"] {
        dirs.push(PathBuf::from(extra));
    }
    for name in names {
        let direct = PathBuf::from(name);
        if direct.components().count() > 1 {
            if direct.is_file() {
                return Some(direct);
            }
            continue;
        }
        for d in &dirs {
            for ext in ["", ".exe"] {
                let p = d.join(format!("{name}{ext}"));
                if p.is_file() {
                    return Some(p);
                }
            }
        }
    }
    None
}

/// A preamble as figures keep it: lines without trailing blank lines.
pub fn tidy_preamble(pre: &str) -> String {
    pre.lines().collect::<Vec<_>>().join("\n").trim_end().to_string()
}

/// The packages every typeset text gets, before the figure's preamble: what
/// the `pdftex` export's overlay needs from the document that includes it.
pub const BASE_PREAMBLE: &str = "\\usepackage{color,graphicx}";

/// The LaTeX file for one text: [`BASE_PREAMBLE`], the figure's preamble,
/// and the text in a box whose size and depth go to `doc.dim`.
pub fn latex_document(preamble: &str, key_text: &str, font: i32, postscript: bool, size: f64, rgb: [u8; 3]) -> String {
    format!(
        "{}{}{}",
        document_head(preamble),
        text_page(key_text, font, postscript, size, rgb),
        DOCUMENT_TAIL
    )
}

/// The start of a typesetting document: the preamble, then `doc.dim`
/// opened for the boxes' sizes.
fn document_head(preamble: &str) -> String {
    format!(
        "\\documentclass{{article}}\n{base}\n{preamble}\n\
         \\pagestyle{{empty}}\n\\newwrite\\rfdim\n\\newdimen\\rfw \\newdimen\\rfh\n\
         \\begin{{document}}\n\\immediate\\openout\\rfdim=doc.dim\n",
        base = BASE_PREAMBLE,
    )
}

/// The end of a typesetting document.
const DOCUMENT_TAIL: &str = "\\immediate\\closeout\\rfdim\n\\end{document}\n";

/// One text as one page: its box's size and depth as a line of `doc.dim`,
/// the page the box plus the margin.
fn text_page(key_text: &str, font: i32, postscript: bool, size: f64, rgb: [u8; 3]) -> String {
    let family = if postscript {
        // Times, Helvetica, Courier families of the PostScript set.
        match font {
            12..=15 => "\\sffamily",
            16..=19 => "\\ttfamily",
            _ => "\\rmfamily",
        }
    } else {
        match font {
            2 => "\\rmfamily\\bfseries",
            3 => "\\rmfamily\\itshape",
            4 => "\\sffamily",
            5 => "\\ttfamily",
            1 => "\\rmfamily",
            // Default: the document's font, `\familydefault` as fig2dev's
            // `texfontfamily` writes it (so the preamble can change it).
            _ => "\\normalfont",
        }
    };
    let c = |v: u8| format!("{:.3}", f64::from(v) / 255.0);
    format!(
        "\\setbox0\\hbox{{\\fontsize{{{size:.2}}}{{{lead:.2}}}\\selectfont {family}\\color[rgb]{{{r},{g},{b}}}{text}}}\n\
         \\immediate\\write\\rfdim{{\\the\\wd0,\\the\\ht0,\\the\\dp0}}\n\
         \\rfw=\\wd0 \\advance\\rfw by {m2:.3}bp\n\
         \\rfh=\\ht0 \\advance\\rfh by \\dp0 \\advance\\rfh by {m2:.3}bp\n\
         \\ifdefined\\pagewidth\\pagewidth=\\rfw \\pageheight=\\rfh\\else\\pdfpagewidth=\\rfw \\pdfpageheight=\\rfh\\fi\n\
         \\hoffset=-1in \\advance\\hoffset by {m:.3}bp \\voffset=-1in \\advance\\voffset by {m:.3}bp\n\
         \\shipout\\hbox{{\\box0}}\n",
        m = margin_pt(size),
        m2 = 2.0 * margin_pt(size),
        lead = size * 1.2,
        r = c(rgb[0]),
        g = c(rgb[1]),
        b = c(rgb[2]),
        text = key_text,
    )
}

/// Room around TeX's box on the page, in PostScript points: ink may reach
/// outside the box (the integral sign below its depth, italic overhangs), and
/// a page cut exactly at the box clips it.
pub fn margin_pt(size: f64) -> f64 {
    if size.is_finite() {
        (size * 0.3).clamp(2.0, 60.0)
    } else {
        2.0
    }
}

/// Parse `doc.dim`: width, height and depth in TeX points ("12.0pt 5.0pt 1.0pt").
#[cfg(not(target_arch = "wasm32"))]
fn parse_dim(s: &str) -> Option<(f64, f64, f64)> {
    let mut v = s
        .split(|c: char| c == ',' || c.is_whitespace())
        .filter(|t| !t.is_empty())
        .map(|t| t.trim_end_matches("pt").parse::<f64>().ok());
    let (w, h, d) = (v.next()??, v.next()??, v.next()??);
    // TeX points (1/72.27 in) to PostScript points.
    let k = 72.0 / 72.27;
    [w, h, d]
        .iter()
        .all(|x| x.is_finite() && *x >= 0.0)
        .then_some((w * k, h * k, d * k))
}

/// Typeset `keys` in one TeX run; when that run fails (a text with an
/// error stops TeX) or gives other pages than asked, each half again, so a
/// bad text costs a few runs and fails alone (one result per key, in order).
#[cfg(not(target_arch = "wasm32"))]
fn typeset_batch(program: &std::path::Path, preamble: &str, keys: &[Key]) -> Vec<Result<Typeset, String>> {
    if let [key] = keys {
        return vec![run_tex(program, preamble, key)];
    }
    match run_batch(program, preamble, keys) {
        Ok(v) if v.len() == keys.len() => v,
        _ => {
            let (a, b) = keys.split_at(keys.len() / 2);
            let mut v = typeset_batch(program, preamble, a);
            v.extend(typeset_batch(program, preamble, b));
            v
        }
    }
}

/// A new work folder for one TeX run.
#[cfg(not(target_arch = "wasm32"))]
fn work_dir() -> Result<PathBuf, String> {
    let n = JOBS.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("rustfig-tex-{}-{n}", std::process::id()));
    std::fs::create_dir_all(&dir).map_err(|e| format!("cannot make a work folder: {e}"))?;
    Ok(dir)
}

/// All `keys` as the pages of one document, each page cut out as a PDF of
/// its own.
#[cfg(not(target_arch = "wasm32"))]
fn run_batch(program: &std::path::Path, preamble: &str, keys: &[Key]) -> Result<Vec<Result<Typeset, String>>, String> {
    let dir = work_dir()?;
    let result = (|| {
        let mut tex = document_head(preamble);
        for k in keys {
            tex.push_str(&text_page(&k.text, k.font, k.postscript, k.size as f64 / 100.0, k.rgb));
        }
        tex.push_str(DOCUMENT_TAIL);
        let pdf = run_document(program, &dir, &tex)?;
        let dims = std::fs::read_to_string(dir.join("doc.dim")).unwrap_or_default();
        let dims: Vec<&str> = dims.lines().filter(|l| !l.trim().is_empty()).collect();
        let file = Arc::new(pdf);
        let doc = hayro::hayro_syntax::Pdf::new(file.clone()).map_err(|_| "TeX's PDF cannot be read".to_string())?;
        let pages = doc.pages().len();
        if pages != keys.len() || dims.len() != keys.len() {
            return Err(format!("TeX made {pages} pages for {} texts", keys.len()));
        }
        Ok(keys
            .iter()
            .zip(dims)
            .enumerate()
            .map(|(i, (k, dim))| {
                let (w, h, d) =
                    parse_dim(dim).ok_or_else(|| format!("TeX gave no size ({:?})", shorten(dim.trim(), 40)))?;
                // Each text is its page of the one file: the exports copy
                // the pages of one file together, with their fonts once.
                let page = fig2dev::util::pdfpic::PdfPicture::open_page(file.clone(), i)
                    .ok_or("the TeX output cannot be shown")?;
                render_pdf(page, (w, h, d), margin_pt(k.size as f64 / 100.0))
            })
            .collect())
    })();
    // Best effort: a stray temp folder is harmless.
    let _ = std::fs::remove_dir_all(&dir);
    result
}

/// Run TeX on `tex` in `dir`: the PDF, or the first error of TeX's log.
#[cfg(not(target_arch = "wasm32"))]
fn run_document(program: &std::path::Path, dir: &std::path::Path, tex: &str) -> Result<Vec<u8>, String> {
    use std::process::{Command, Stdio};
    std::fs::write(dir.join("doc.tex"), tex).map_err(|e| format!("cannot write the TeX file: {e}"))?;
    let mut child = Command::new(program)
        .args([
            "-interaction=nonstopmode",
            "-halt-on-error",
            "-no-shell-escape",
            "doc.tex",
        ])
        .current_dir(dir)
        .env("openin_any", "p")
        .env("openout_any", "p")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("cannot start {}: {e}", program.display()))?;
    let start = std::time::Instant::now();
    let status = loop {
        match child.try_wait() {
            Ok(Some(s)) => break s,
            Ok(None) if start.elapsed().as_secs() >= MAX_TEX_SECONDS => {
                let _ = child.kill(); // already failing; the wait below reaps it
                let _ = child.wait(); // same
                return Err(format!("TeX took longer than {MAX_TEX_SECONDS} s"));
            }
            Ok(None) => std::thread::sleep(std::time::Duration::from_millis(20)),
            Err(e) => return Err(format!("TeX did not finish: {e}")),
        }
    };
    let pdf = status.success().then(|| read_limited(&dir.join("doc.pdf"))).flatten();
    pdf.ok_or_else(|| tex_error(&dir.join("doc.log")))
}

#[cfg(not(target_arch = "wasm32"))]
fn run_tex(program: &std::path::Path, preamble: &str, key: &Key) -> Result<Typeset, String> {
    let dir = work_dir()?;
    let result = (|| {
        let size = key.size as f64 / 100.0;
        let tex = latex_document(preamble, &key.text, key.font, key.postscript, size, key.rgb);
        let pdf = run_document(program, &dir, &tex)?;
        let dim = std::fs::read_to_string(dir.join("doc.dim")).unwrap_or_default();
        let (w, h, d) = parse_dim(&dim).ok_or_else(|| format!("TeX gave no size ({:?})", shorten(dim.trim(), 40)))?;
        let pic = fig2dev::util::pdfpic::PdfPicture::open(pdf).ok_or("the TeX output cannot be shown")?;
        render_pdf(pic, (w, h, d), margin_pt(size))
    })();
    // Best effort: a stray temp folder is harmless.
    let _ = std::fs::remove_dir_all(&dir);
    result
}

#[cfg(not(target_arch = "wasm32"))]
fn read_limited(p: &std::path::Path) -> Option<Vec<u8>> {
    use std::io::Read;
    let f = std::fs::File::open(p).ok()?;
    let mut buf = Vec::new();
    f.take(MAX_PDF_BYTES + 1).read_to_end(&mut buf).ok()?;
    (buf.len() as u64 <= MAX_PDF_BYTES).then_some(buf)
}

/// The first "! ..." line of TeX's log, or a general message.
#[cfg(not(target_arch = "wasm32"))]
fn tex_error(log: &std::path::Path) -> String {
    let text = read_limited(log).map(|b| String::from_utf8_lossy(&b).into_owned());
    text.as_deref()
        .and_then(|t| t.lines().find(|l| l.starts_with('!')))
        .map(|l| with_hint(&shorten(l.trim_start_matches('!').trim(), 80)))
        .unwrap_or_else(|| "TeX failed".to_string())
}

/// A TeX error, with where the missing package goes when the error is an
/// unknown command or environment (texts get no packages besides
/// [`BASE_PREAMBLE`] and the figure's own preamble).
pub fn with_hint(err: &str) -> String {
    if err.starts_with("Undefined control sequence") || (err.contains("Environment") && err.ends_with("undefined.")) {
        format!("{err} (a package missing? add it in Edit > Page setup > LaTeX preamble)")
    } else {
        err.to_string()
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn render_pdf(
    pic: fig2dev::util::pdfpic::PdfPicture,
    (w, h, d): (f64, f64, f64),
    margin: f64,
) -> Result<Typeset, String> {
    // The page is TeX's box (height plus depth) with `margin` on every side;
    // TeX's depth places the baseline.
    let (pw, ph) = pic.size();
    // A page that is not the box plus the margin (a TeX that ignored the page
    // size) is taken as the box itself.
    let fits = (pw - (w + 2.0 * margin)).abs() < 0.5 && (ph - (h + d + 2.0 * margin)).abs() < 0.5;
    let m = if fits { margin } else { 0.0 };
    Ok(Typeset {
        pdf: Arc::new(pic),
        width_pt: (pw - 2.0 * m).max(0.0),
        height_pt: (ph - 2.0 * m).max(0.0),
        depth_pt: d.min((ph - 2.0 * m).max(0.0)),
        margin_pt: m,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(n: i64) -> Key {
        Key {
            text: format!("$x_{n}$"),
            font: 0,
            postscript: false,
            size: 1200,
            rgb: [0, 0, 0],
        }
    }

    /// RV4: an export's batch result stored over a pending text frees its
    /// place; after 64 such texts the preview stopped for good before.
    #[test]
    fn a_batch_result_over_a_pending_text_frees_its_place() {
        let mut c = Cache::default();
        for n in 0..(MAX_PENDING as i64 * 2) {
            c.map.insert(key(n), Entry::Pending);
            c.pending += 1;
            c.put_done(key(n), Entry::Failed(String::new()));
        }
        assert_eq!(c.pending, 0);
        c.put_done(key(1000), Entry::Failed(String::new()));
        assert_eq!(c.pending, 0);
        assert!(c.order.contains(&key(1000)));
    }
}
