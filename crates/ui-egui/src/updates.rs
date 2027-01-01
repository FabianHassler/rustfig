//! Check for updates (Settings › General, off by default; owner 2027-01-01):
//! once per start, GitHub's latest release is asked for with the system's
//! `curl` on a thread of its own; a newer release than this build gives a
//! message with its page. Nothing about the user is sent. Desktop only.

use crate::App;

/// Where the latest release is described.
const LATEST: &str = "https://api.github.com/repos/FabianHassler/rustfig/releases/latest";
/// Most bytes of the answer read.
const MAX_ANSWER: usize = 1 << 20;

/// A version as `major.minor.patch[-pre]`; `pre` parts compare as numbers
/// where both are numbers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Version {
    pub nums: [u64; 3],
    pub pre: Vec<String>,
}

impl Version {
    /// "v1.0.0-beta.7" or "0.9.1"; `None` if it is not a version.
    pub fn parse(s: &str) -> Option<Version> {
        let s = s.trim().trim_start_matches(['v', 'V']);
        let (core, pre) = match s.split_once('-') {
            Some((c, p)) => (c, p.split('.').map(str::to_string).collect()),
            None => (s, Vec::new()),
        };
        let mut nums = [0u64; 3];
        let mut parts = core.split('.');
        for n in &mut nums {
            *n = parts.next()?.parse().ok()?;
        }
        if parts.next().is_some() {
            return None;
        }
        Some(Version { nums, pre })
    }

    /// Whether `self` is newer than `other` (a release is newer than its
    /// pre-releases).
    pub fn newer_than(&self, other: &Version) -> bool {
        use std::cmp::Ordering;
        match self.nums.cmp(&other.nums) {
            Ordering::Greater => return true,
            Ordering::Less => return false,
            Ordering::Equal => {}
        }
        match (self.pre.is_empty(), other.pre.is_empty()) {
            (true, true) => return false,
            (true, false) => return true,
            (false, true) => return false,
            (false, false) => {}
        }
        for (a, b) in self.pre.iter().zip(&other.pre) {
            let ord = match (a.parse::<u64>(), b.parse::<u64>()) {
                (Ok(x), Ok(y)) => x.cmp(&y),
                (Ok(_), Err(_)) => Ordering::Less,
                (Err(_), Ok(_)) => Ordering::Greater,
                (Err(_), Err(_)) => a.cmp(b),
            };
            if ord != Ordering::Equal {
                return ord == Ordering::Greater;
            }
        }
        self.pre.len() > other.pre.len()
    }
}

/// What GitHub's answer says: the release's tag and page.
pub fn read_answer(json: &str) -> Option<(String, String)> {
    let v: serde_json::Value = serde_json::from_str(json).ok()?;
    let tag = v.get("tag_name")?.as_str()?.to_string();
    let page = v
        .get("html_url")
        .and_then(serde_json::Value::as_str)
        .filter(|u| u.starts_with("https://github.com/"))
        .unwrap_or("https://github.com/FabianHassler/rustfig/releases")
        .to_string();
    Some((tag, page))
}

/// The message for a release `tag` at `page` when it is newer than
/// `running`, else `None`.
pub fn message_for(tag: &str, page: &str, running: &str) -> Option<String> {
    let (new, now) = (Version::parse(tag)?, Version::parse(running)?);
    new.newer_than(&now).then(|| {
        format!(
            "RustFig {} is out (this is {running}): {page}",
            tag.trim_start_matches(['v', 'V'])
        )
    })
}

/// The check under way, if any.
#[derive(Default)]
pub struct Check {
    #[cfg(not(target_arch = "wasm32"))]
    answer: Option<std::sync::mpsc::Receiver<Result<String, String>>>,
}

/// At start: ask GitHub when Settings' `check_updates` is on.
pub fn start(app: &mut App) {
    if app.engine.prefs.bool("check_updates") != Some(true) {
        return;
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let (tx, rx) = std::sync::mpsc::channel();
        let spawned = std::thread::Builder::new().name("update-check".into()).spawn(move || {
            let _ = tx.send(fetch());
        });
        if spawned.is_ok() {
            app.update_check.answer = Some(rx);
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn fetch() -> Result<String, String> {
    let mut cmd = std::process::Command::new("curl");
    cmd.args([
        "-fsSL",
        "--max-time",
        "15",
        "-H",
        "Accept: application/vnd.github+json",
        LATEST,
    ])
    .stdin(std::process::Stdio::null());
    // No console window flashing up on Windows (CREATE_NO_WINDOW).
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }
    let out = cmd.output().map_err(|e| format!("curl: {e}"))?;
    if !out.status.success() {
        return Err(format!("curl exited with {}", out.status));
    }
    let bytes = out.stdout.get(..MAX_ANSWER.min(out.stdout.len())).unwrap_or_default();
    Ok(String::from_utf8_lossy(bytes).into_owned())
}

/// Once per frame: the answer, once it came.
pub fn poll(app: &mut App) {
    #[cfg(not(target_arch = "wasm32"))]
    {
        let Some(rx) = &app.update_check.answer else { return };
        let answer = match rx.try_recv() {
            Ok(a) => a,
            Err(std::sync::mpsc::TryRecvError::Empty) => return,
            Err(std::sync::mpsc::TryRecvError::Disconnected) => Err("no answer".to_string()),
        };
        app.update_check.answer = None;
        match answer {
            Ok(json) => {
                if let Some(m) =
                    read_answer(&json).and_then(|(tag, page)| message_for(&tag, &page, env!("CARGO_PKG_VERSION")))
                {
                    app.info(m);
                }
            }
            // Offline is normal: a line in the log, no message.
            Err(e) => log::info!("update check: {e}"),
        }
    }
    #[cfg(target_arch = "wasm32")]
    let _ = app;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_compare_as_releases_do() {
        let v = |s| Version::parse(s).unwrap();
        assert!(v("v1.0.0").newer_than(&v("0.9.1")));
        assert!(v("1.0.0").newer_than(&v("1.0.0-beta.7")));
        assert!(v("1.0.0-beta.10").newer_than(&v("1.0.0-beta.7")));
        assert!(!v("0.9.1").newer_than(&v("0.9.1")));
        assert!(!v("0.9.0").newer_than(&v("0.9.1")));
        assert!(Version::parse("1.0").is_none() && Version::parse("x.y.z").is_none());
        assert!(Version::parse("1.2.3.4").is_none());
    }

    #[test]
    fn the_answer_gives_a_message_only_when_newer() {
        let json =
            r#"{"tag_name": "v9.0.0", "html_url": "https://github.com/FabianHassler/rustfig/releases/tag/v9.0.0"}"#;
        let (tag, page) = read_answer(json).unwrap();
        let m = message_for(&tag, &page, "0.9.0").unwrap();
        assert!(m.starts_with("RustFig 9.0.0 is out (this is 0.9.0)") && m.contains("/tag/v9.0.0"));
        assert!(message_for(&tag, &page, "9.0.0").is_none());
        // A page elsewhere is not linked.
        let (_, page) = read_answer(r#"{"tag_name": "v9.0.0", "html_url": "https://evil.example/x"}"#).unwrap();
        assert_eq!(page, "https://github.com/FabianHassler/rustfig/releases");
        assert!(read_answer("not json").is_none() && read_answer("{}").is_none());
    }
}
