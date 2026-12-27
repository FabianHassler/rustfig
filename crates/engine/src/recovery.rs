//! Crash recovery (plan A6): a running RustFig keeps a copy of an unsaved
//! drawing in a recovery folder, so a crash or a killed process loses at
//! most a few seconds of work. xfig does the same in its emergency save
//! (`SAVE.fig`, `u_error.c`), but only when it notices the crash itself.
//!
//! Each running instance has an id; it writes `ID.recovery` (the drawing in
//! Fig 4, packed as a `.figz` when it carries pictures or fonts; before V6 a
//! JSON copy, still read; the betas named it `ID.rustfig`, still found) and `ID.path` (the file it came from, if any),
//! and holds an exclusive lock on `ID.lock` while it runs. The operating
//! system releases the lock when the process ends, however it ends (even
//! `kill -9`), so a drawing whose lock can be taken belongs to an instance
//! that stopped without cleaning up: it is offered for recovery at the next
//! start, right away. Native only: the web version keeps its drawings in
//! the browser (plan C3).

use crate::EngineError;
use rustfig_model::Document;
use std::fs::File;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::SystemTime;

/// The extension of a drawing's copy.
pub const COPY_EXT: &str = "recovery";
/// The extension the betas gave the copies: still offered and removed.
const OLD_COPY_EXT: &str = "rustfig";

/// The copy of instance `id` in `dir`, if there is one (old name too).
pub fn copy_file(dir: &Path, id: &str) -> Option<PathBuf> {
    [COPY_EXT, OLD_COPY_EXT]
        .into_iter()
        .map(|x| dir.join(format!("{id}.{x}")))
        .find(|p| p.exists())
}

/// The platform's folder for RustFig's recovery files.
pub fn default_dir() -> Option<PathBuf> {
    use crate::dirs::{data_dir, process_env, HostOs};
    // Scripts and agents (`rustfig --background`) keep their copies apart.
    if let Some(d) = process_env("RUSTFIG_RECOVERY_DIR") {
        return Some(d);
    }
    data_dir(HostOs::current(), &process_env).map(|b| b.join("recovery"))
}

/// A drawing left behind by an instance that stopped.
#[derive(Debug, Clone, PartialEq)]
pub struct Orphan {
    pub id: String,
    /// The recovery copy.
    pub file: PathBuf,
    /// The file the drawing was opened from or saved to, if any.
    pub original: Option<String>,
    pub saved: Option<SystemTime>,
}

/// One instance's recovery files.
#[derive(Debug)]
pub struct Recovery {
    dir: PathBuf,
    id: String,
    /// The lock held while this instance runs (none if it couldn't be made:
    /// then other instances may offer this one's copy too early).
    lock: Option<File>,
}

fn io(e: std::io::Error, what: &Path) -> EngineError {
    EngineError::io(format!("{}: {e}", what.display()))
}

impl Recovery {
    /// Recovery files of this process in `dir` (created when needed).
    pub fn new(dir: PathBuf) -> Recovery {
        let nanos = SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        // The clock alone can give two instances of one process the same
        // id (macOS: microseconds), so a counter makes it unique.
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let id = format!("{}-{nanos:x}-{n}", std::process::id());
        let lock = std::fs::create_dir_all(&dir)
            .ok()
            .and_then(|()| File::create(dir.join(format!("{id}.lock"))).ok())
            .filter(|f| f.try_lock().is_ok());
        sweep(&dir, &id);
        Recovery { dir, id, lock }
    }

    pub fn id(&self) -> &str {
        &self.id
    }

    fn file(&self, ext: &str) -> PathBuf {
        self.dir.join(format!("{}.{ext}", self.id))
    }

    /// Whether this instance holds its lock.
    pub fn locked(&self) -> bool {
        self.lock.is_some()
    }

    /// Keep a copy of `doc` (opened from `original`).
    pub fn save(&self, doc: &Document, original: Option<&str>) -> Result<(), EngineError> {
        std::fs::create_dir_all(&self.dir).map_err(|e| io(e, &self.dir))?;
        let format = if doc.packed_pictures.is_empty() && doc.packed_fonts.is_empty() {
            rustfig_format::FileFormat::Fig
        } else {
            rustfig_format::FileFormat::Figz
        };
        let text = rustfig_format::write_bytes(doc, format).map_err(|e| EngineError::format(e.to_string()))?;
        // The file name first, each file replaced whole: a crash between the
        // two leaves the old copy with the new name, never a new copy that a
        // stale name would save over another file.
        let p = self.file("path");
        match original {
            Some(o) => crate::cmd::file::write_atomic(&p.to_string_lossy(), o.as_bytes())?,
            None => {
                // No original: a stale path file from an earlier drawing goes.
                let _ = std::fs::remove_file(&p); // absent is fine
            }
        }
        let f = self.file(COPY_EXT);
        crate::cmd::file::write_atomic(&f.to_string_lossy(), &text)
    }

    /// The drawing is saved (or discarded): no copy is needed.
    pub fn clear(&self) {
        for ext in [COPY_EXT, OLD_COPY_EXT, "path"] {
            let _ = std::fs::remove_file(self.file(ext)); // absent is fine
        }
    }

    /// A clean exit: remove everything of this instance.
    pub fn finish(&mut self) {
        self.clear();
        if let Some(l) = self.lock.take() {
            let _ = l.unlock(); // the file goes next; dropping unlocks too
        }
        let _ = std::fs::remove_file(self.file("lock")); // absent is fine
    }

    /// Drawings in the folder left by instances that stopped.
    pub fn orphans(&self) -> Vec<Orphan> {
        orphans(&self.dir, Some(&self.id))
    }
}

/// Whether the instance `id` in `dir` still runs: its lock is held.
fn running(dir: &Path, id: &str) -> bool {
    match File::open(dir.join(format!("{id}.lock"))) {
        Ok(f) => match f.try_lock() {
            Ok(()) => false, // nobody holds it; dropping `f` releases it
            Err(std::fs::TryLockError::WouldBlock) => true,
            Err(std::fs::TryLockError::Error(_)) => false,
        },
        Err(_) => false,
    }
}

/// Drawings in `dir` whose instance stopped (its lock is free).
pub fn orphans(dir: &Path, except: Option<&str>) -> Vec<Orphan> {
    let Ok(rd) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut out: Vec<Orphan> = rd
        .flatten()
        .filter_map(|e| {
            let file = e.path();
            if !matches!(file.extension().and_then(|x| x.to_str()), Some(COPY_EXT | OLD_COPY_EXT)) {
                return None;
            }
            let id = file.file_stem()?.to_str()?.to_string();
            if except == Some(id.as_str()) {
                return None;
            }
            if running(dir, &id) {
                return None;
            }
            let original = std::fs::read_to_string(dir.join(format!("{id}.path")))
                .ok()
                .filter(|s| !s.is_empty());
            let saved = e.metadata().and_then(|m| m.modified()).ok();
            Some(Orphan {
                id,
                file,
                original,
                saved,
            })
        })
        .take(64)
        .collect();
    out.sort_by_key(|o| std::cmp::Reverse(o.saved));
    out
}

/// Remove an orphan's files. False, removing nothing, when the instance
/// `id` still runs: its copy protects its unsaved work.
pub fn discard(dir: &Path, id: &str) -> bool {
    if running(dir, id) {
        return false;
    }
    for ext in [COPY_EXT, OLD_COPY_EXT, "path", "lock"] {
        let _ = std::fs::remove_file(dir.join(format!("{id}.{ext}"))); // absent is fine
    }
    true
}

/// Remove the lock and path files of instances that stopped without a copy
/// to recover (they were never swept before). `own` is this instance.
fn sweep(dir: &Path, own: &str) {
    let Ok(rd) = std::fs::read_dir(dir) else {
        return;
    };
    for e in rd.flatten().take(10_000) {
        let file = e.path();
        let ext = file.extension().and_then(|x| x.to_str());
        if !matches!(ext, Some("lock" | "path")) {
            continue;
        }
        let Some(id) = file.file_stem().and_then(|x| x.to_str()) else {
            continue;
        };
        if id == own || copy_file(dir, id).is_some() || running(dir, id) {
            continue;
        }
        let _ = std::fs::remove_file(&file); // best effort
    }
}

/// Most saved versions of one file the preference may ask for.
pub const MAX_VERSIONS: usize = 50;
/// Versions larger than this are not kept (a copy per save must stay cheap).
const MAX_VERSION_BYTES: u64 = 64 * 1024 * 1024;

/// A saved version of a file kept in the recovery folder (W10-14).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Version {
    /// Digits: the time the version was replaced (nanoseconds since 1970),
    /// unique per file; also the file's name.
    pub id: String,
    pub file: PathBuf,
    /// Milliseconds since 1970.
    pub time_ms: u64,
    pub size: u64,
}

/// FNV-1a of the path: a name for the file's folder that stays the same
/// across runs and versions of Rust.
fn path_key(path: &str) -> String {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in path.bytes() {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    format!("{h:016x}")
}

/// The folder of `path`'s versions: keyed by the file's canonical path, so
/// `a/../b.fig` and `b.fig` share their versions.
fn versions_dir(dir: &Path, path: &str) -> PathBuf {
    let key = std::fs::canonicalize(path).map_or_else(|_| path.to_string(), |p| p.to_string_lossy().into_owned());
    dir.join("versions").join(path_key(&key))
}

/// Versions of `path` in `dir`, newest first (at most [`MAX_VERSIONS`]).
pub fn versions(dir: &Path, path: &str) -> Vec<Version> {
    let mut v = all_versions(dir, path);
    v.truncate(MAX_VERSIONS);
    v
}

/// Every version of `path` in `dir` (up to 10,000 read), newest first.
fn all_versions(dir: &Path, path: &str) -> Vec<Version> {
    let vd = versions_dir(dir, path);
    let Ok(rd) = std::fs::read_dir(&vd) else {
        return Vec::new();
    };
    // All are read and sorted before the newest are taken (taking first hid
    // the newest behind older leftovers); a folder of thousands is hostile.
    let mut out: Vec<Version> = rd
        .flatten()
        .take(10_000)
        .filter_map(|e| {
            let file = e.path();
            let id = file.file_stem()?.to_str()?.to_string();
            if id.is_empty() || id.len() > 24 || !id.chars().all(|c| c.is_ascii_digit()) {
                return None;
            }
            let nanos: u128 = id.parse().ok()?;
            let size = e.metadata().ok()?.len();
            Some(Version {
                time_ms: u64::try_from(nanos / 1_000_000).unwrap_or(u64::MAX),
                id,
                file,
                size,
            })
        })
        .collect();
    out.sort_by(|a, b| b.id.len().cmp(&a.id.len()).then_with(|| b.id.cmp(&a.id)));
    out
}

/// The file of version `id` of `path`.
pub fn version_file(dir: &Path, path: &str, id: &str) -> Option<PathBuf> {
    versions(dir, path).into_iter().find(|v| v.id == id).map(|v| v.file)
}

/// The copy of a file about to be saved over, until the save succeeds
/// ([`stage_version`], [`commit_version`]).
#[derive(Debug)]
pub struct StagedVersion {
    temp: PathBuf,
    dest: PathBuf,
}

/// Most version folders (one per file) kept in the recovery folder: the
/// folders of files not saved for longest go first.
const MAX_VERSION_FOLDERS: usize = 200;

/// Copy the file at `path` (about to be overwritten by a save) to a hidden
/// name in its versions folder. Nothing to keep (no file yet, too big,
/// `keep` 0): `Ok(None)`. The copy becomes a version only through
/// [`commit_version`] after the save wrote the file.
pub fn stage_version(dir: &Path, path: &str, keep: usize) -> Result<Option<StagedVersion>, String> {
    if keep.min(MAX_VERSIONS) == 0 {
        return Ok(None);
    }
    let Ok(meta) = std::fs::metadata(path) else {
        return Ok(None);
    };
    if !meta.is_file() || meta.len() > MAX_VERSION_BYTES {
        return Ok(None);
    }
    let vd = versions_dir(dir, path);
    let ext = Path::new(path)
        .extension()
        .and_then(|x| x.to_str())
        .filter(|x| x.len() <= 8 && x.chars().all(|c| c.is_ascii_alphanumeric()))
        .unwrap_or("fig");
    std::fs::create_dir_all(&vd).map_err(|e| format!("{}: {e}", vd.display()))?;
    let mut nanos = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    // Strictly newer than the newest kept version, whatever the clock.
    if let Some(newest) = versions(dir, path).first().and_then(|v| v.id.parse::<u128>().ok()) {
        nanos = nanos.max(newest + 1);
    }
    let dest = vd.join(format!("{nanos:020}.{ext}"));
    // A name `versions` does not list until it is complete.
    let temp = vd.join(format!(".{nanos:020}.{ext}.tmp"));
    std::fs::copy(path, &temp).map_err(|e| {
        let _ = std::fs::remove_file(&temp);
        format!("{}: {e}", temp.display())
    })?;
    Ok(Some(StagedVersion { temp, dest }))
}

/// The save succeeded: the staged copy becomes the newest version, and all
/// but the newest `keep` go. `saved` false (the save failed): the copy goes,
/// the versions stay as they were. Returns a failure message.
pub fn commit_version(dir: &Path, path: &str, staged: StagedVersion, keep: usize, saved: bool) -> Option<String> {
    if !saved {
        let _ = std::fs::remove_file(&staged.temp); // best effort
        return None;
    }
    let err = std::fs::rename(&staged.temp, &staged.dest)
        .err()
        .map(|e| format!("{}: {e}", staged.dest.display()));
    for old in all_versions(dir, path).into_iter().skip(keep.min(MAX_VERSIONS)) {
        let _ = std::fs::remove_file(old.file); // best effort: a leftover is pruned next time
    }
    prune_version_folders(dir);
    err
}

/// Keep the file at `path` (about to be overwritten) as a version at once,
/// then drop all but the newest `keep` (0 keeps none and removes the old
/// ones). Returns a failure message.
pub fn keep_version(dir: &Path, path: &str, keep: usize) -> Option<String> {
    if keep.min(MAX_VERSIONS) == 0 {
        let _ = std::fs::remove_dir_all(versions_dir(dir, path)); // absent is fine
        return None;
    }
    match stage_version(dir, path, keep) {
        Ok(Some(s)) => commit_version(dir, path, s, keep, true),
        Ok(None) => None,
        Err(e) => Some(e),
    }
}

/// At most [`MAX_VERSION_FOLDERS`] files keep versions: the folders changed
/// longest ago go.
fn prune_version_folders(dir: &Path) {
    let Ok(rd) = std::fs::read_dir(dir.join("versions")) else {
        return;
    };
    let mut folders: Vec<(SystemTime, PathBuf)> = rd
        .flatten()
        .take(100_000)
        .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
        .map(|e| {
            let t = e
                .metadata()
                .and_then(|m| m.modified())
                .unwrap_or(SystemTime::UNIX_EPOCH);
            (t, e.path())
        })
        .collect();
    if folders.len() <= MAX_VERSION_FOLDERS {
        return;
    }
    folders.sort_by_key(|a| std::cmp::Reverse(a.0));
    for (_, f) in folders.into_iter().skip(MAX_VERSION_FOLDERS) {
        let _ = std::fs::remove_dir_all(f); // best effort
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rustfig_geom::Point;
    use rustfig_model::{Object, ObjectKind, PolyKind, Polyline, Style};
    use std::sync::Arc;

    fn tmp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("rustfig-recovery-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        d
    }

    fn doc() -> Document {
        let mut d = Document::new();
        d.objects.push(Arc::new(Object::new(ObjectKind::Polyline(Polyline::new(
            PolyKind::Box,
            Style::default(),
            vec![Point::new(0.0, 0.0), Point::new(600.0, 0.0), Point::new(600.0, 300.0)],
        )))));
        d.assign_ids();
        d
    }

    #[test]
    fn a_stopped_instance_leaves_an_orphan() {
        let dir = tmp("orphan");
        let a = Recovery::new(dir.clone());
        assert!(a.locked());
        a.save(&doc(), Some("/x/fig.fig")).unwrap();
        let b = Recovery::new(dir.clone());
        // A still runs: nothing to recover.
        assert!(b.orphans().is_empty());
        // A stops without cleaning up (as a crash or kill -9: the system
        // releases its lock).
        drop(a);
        // A process another test spawns at this moment can hold a copy of
        // A's lock until it has started (fork, then exec), so wait a little.
        let mut found = b.orphans();
        for _ in 0..50 {
            if !found.is_empty() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
            found = b.orphans();
        }
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].original.as_deref(), Some("/x/fig.fig"));
        let text = std::fs::read_to_string(&found[0].file).unwrap();
        assert!(text.starts_with("#FIG 4.0"), "{text}");
        let back = rustfig_format::read_any(text.as_bytes()).unwrap();
        assert_eq!(back.objects.len(), 1);
        assert!(discard(&dir, &found[0].id));
        assert!(b.orphans().is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn clear_and_finish_remove_the_copy() {
        let dir = tmp("clear");
        let mut a = Recovery::new(dir.clone());
        a.save(&doc(), None).unwrap();
        a.clear();
        assert!(orphans(&dir, None).is_empty());
        a.save(&doc(), None).unwrap();
        a.finish();
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 0);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn default_dir_is_named_after_rustfig() {
        if let Some(d) = default_dir() {
            assert!(d.to_string_lossy().to_lowercase().contains("rustfig"));
            assert!(d.ends_with("recovery"));
        }
    }

    /// RV5: a running instance's copy and lock are not discarded.
    #[test]
    fn a_running_instance_is_not_discarded() {
        let dir = tmp("running");
        let a = Recovery::new(dir.clone());
        a.save(&doc(), None).unwrap();
        assert!(!discard(&dir, a.id()));
        assert!(dir.join(format!("{}.recovery", a.id())).exists());
        assert!(dir.join(format!("{}.lock", a.id())).exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// RV5: lock and path files of stopped instances without a copy are swept
    /// at the next start; those with a copy stay for recovery.
    #[test]
    fn stale_locks_and_paths_are_swept() {
        let dir = tmp("sweep");
        std::fs::create_dir_all(&dir).unwrap();
        for f in [
            "1-dead-0.lock",
            "1-dead-0.path",
            "2-kept-0.lock",
            "2-kept-0.path",
            "2-kept-0.rustfig",
        ] {
            std::fs::write(dir.join(f), "x").unwrap();
        }
        let _a = Recovery::new(dir.clone());
        assert!(!dir.join("1-dead-0.lock").exists());
        assert!(!dir.join("1-dead-0.path").exists());
        assert!(dir.join("2-kept-0.path").exists());
        assert!(dir.join("2-kept-0.rustfig").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// RV5: many leftovers do not hide the newest versions (they were taken
    /// before sorting), a failed save leaves the versions as they were, and
    /// two spellings of one path share their versions.
    #[test]
    fn versions_are_kept_after_a_successful_save_only() {
        let dir = tmp("versions-rv5");
        let work = tmp("versions-rv5-work");
        std::fs::create_dir_all(work.join("sub")).unwrap();
        let fig = work.join("a.fig");
        let path = fig.to_string_lossy().into_owned();
        std::fs::write(&fig, "one").unwrap();
        let vd = versions_dir(&dir, &path);
        std::fs::create_dir_all(&vd).unwrap();
        for k in 0..300u32 {
            std::fs::write(vd.join(format!("{:020}.fig", 1000 + k)), "old").unwrap();
        }
        assert!(keep_version(&dir, &path, 5).is_none());
        let v = versions(&dir, &path);
        assert_eq!(v.len(), 5);
        assert_eq!(std::fs::read_to_string(&v[0].file).unwrap(), "one");
        // A failed save: staged, not committed.
        std::fs::write(&fig, "two").unwrap();
        let st = stage_version(&dir, &path, 5).unwrap().unwrap();
        assert!(versions(&dir, &path).len() == 5, "a staged copy is no version");
        assert!(commit_version(&dir, &path, st, 5, false).is_none());
        let after = versions(&dir, &path);
        assert_eq!(after, v);
        assert!(std::fs::read_dir(&vd)
            .unwrap()
            .all(|e| !e.unwrap().file_name().to_string_lossy().ends_with(".tmp")));
        // Another spelling of the same file.
        let other = work.join("sub/../a.fig").to_string_lossy().into_owned();
        assert_eq!(versions(&dir, &other), after);
        let _ = std::fs::remove_dir_all(&dir);
        let _ = std::fs::remove_dir_all(&work);
    }
}
