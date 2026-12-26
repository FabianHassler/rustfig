//! xfig 3.2.9a's test suite (`tests/testsuite.at`, Thomas Loimer), the
//! checks that run the program: "Report version" (`xfig -v`) and "ignore too
//! many comment lines, ticket #47" (`xfig -update` on a figure with 102
//! comment lines before an object). The rest of the suite is in
//! `crates/engine/tests/xfig_testsuite.rs`.
//!
//! Ported from xfig 3.2.9a `tests/testsuite.at` (xfig license, `LICENSE-xfig`).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
#![cfg(not(target_arch = "wasm32"))]

use std::process::Command;

fn rustfig(dir: &std::path::Path) -> Command {
    let mut c = Command::new(env!("CARGO_BIN_EXE_rustfig"));
    c.current_dir(dir)
        .env("RUSTFIG_SETTINGS_DIR", dir.join("settings"))
        .env("RUSTFIG_RECOVERY_DIR", dir.join("recovery"));
    c
}

fn scratch(name: &str) -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!("rustfig-xfig-cli-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    d
}

#[test]
fn report_version() {
    let dir = scratch("version");
    let out = rustfig(&dir).arg("-v").output().unwrap();
    assert_eq!(out.status.code(), Some(0));
    assert_eq!(
        String::from_utf8(out.stdout).unwrap(),
        format!("rustfig {}\n", env!("CARGO_PKG_VERSION"))
    );
    assert!(out.stderr.is_empty(), "{}", String::from_utf8_lossy(&out.stderr));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn update_ignores_too_many_comment_lines() {
    let dir = scratch("update");
    let mut src = String::from("#FIG 3.2\nLandscape\nCenter\nInches\nLetter\n100.\nSingle\n-2\n");
    for _ in 0..102 {
        src.push_str("#\n");
    }
    src.push_str("1200 2\n2 1 0 1 -1 -1 50 -1 -1 0.0 0 0 -1 0 0 2\n        0 0 100 100\n");
    let fig = dir.join("comments.fig");
    std::fs::write(&fig, &src).unwrap();
    let out = rustfig(&dir).args(["-update", "comments.fig"]).output().unwrap();
    assert_eq!(out.status.code(), Some(0), "{}", String::from_utf8_lossy(&out.stderr));
    assert_eq!(std::fs::read_to_string(dir.join("comments.fig.bak")).unwrap(), src);
    let new = std::fs::read_to_string(&fig).unwrap();
    assert!(new.starts_with("#FIG 3.2"), "{new}");
    // The polyline is kept (xfig's default color -1 is black, 0, since
    // V3), and the comment lines as the figure's (xfig reads comments
    // before the resolution line as the figure's).
    assert!(new.contains("2 1 0 1 0 0 50 -1 -1 0.000 0 0 -1 0 0 2"), "{new}");
    assert!(new.contains("\t0 0 100 100"), "{new}");
    assert!(new.lines().filter(|l| l.starts_with('#')).count() >= 102, "{new}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// RustFig's own (RV10): a file that cannot be read gets no backup, and a
/// second update keeps the first backup (the original) and takes the next
/// free name.
#[test]
fn update_keeps_earlier_backups() {
    let dir = scratch("update-bak");
    let src = "#FIG 3.2\nLandscape\nCenter\nInches\nLetter\n100.\nSingle\n-2\n1200 2\n\
2 1 0 1 -1 -1 50 -1 -1 0.0 0 0 -1 0 0 2\n        0 0 100 100\n";
    std::fs::write(dir.join("a.fig"), src).unwrap();
    std::fs::write(dir.join("bad.fig"), "not a figure").unwrap();
    let out = rustfig(&dir).args(["-update", "bad.fig"]).output().unwrap();
    assert_eq!(out.status.code(), Some(1));
    assert!(!dir.join("bad.fig.bak").exists());
    for _ in 0..2 {
        let out = rustfig(&dir).args(["-update", "a.fig"]).output().unwrap();
        assert_eq!(out.status.code(), Some(0), "{}", String::from_utf8_lossy(&out.stderr));
    }
    assert_eq!(std::fs::read_to_string(dir.join("a.fig.bak")).unwrap(), src);
    let second = std::fs::read_to_string(dir.join("a.fig.bak.1")).unwrap();
    assert!(second.starts_with("#FIG 3.2  Produced by RustFig"), "{second}");
    let _ = std::fs::remove_dir_all(&dir);
}
