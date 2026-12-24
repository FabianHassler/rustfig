//! Programs RustFig starts and may have to stop (TeX, the spell checker):
//! each runs in a process group of its own, so a timeout stops the helpers
//! it started too (TeX's mktexpk, the shell's command), not only the program.

#![cfg(not(target_arch = "wasm32"))]

use std::process::{Child, Command};

/// Start `cmd` in a process group of its own (Unix; on Windows the tree is
/// found by its parent ids when it is stopped).
pub(crate) fn own_group(cmd: &mut Command) -> &mut Command {
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt as _;
        cmd.process_group(0);
    }
    cmd
}

/// Stop `child` and everything it started, then reap it. Errors are
/// ignored: the run is already failing (a timeout).
pub(crate) fn kill_tree(child: &mut Child) {
    let pid = child.id().to_string();
    #[cfg(unix)]
    let _ = Command::new("kill")
        .args(["-KILL", "--", &format!("-{pid}")])
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status();
    #[cfg(windows)]
    let _ = Command::new("taskkill")
        .args(["/T", "/F", "/PID", &pid])
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status();
    let _ = child.kill(); // in case the group kill could not run
    let _ = child.wait(); // reaps it
}

#[cfg(all(test, unix))]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;

    /// A helper the program started is stopped with it.
    #[test]
    fn the_helpers_go_with_the_program() {
        let dir = std::env::temp_dir().join(format!("rustfig-proc-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let pidfile = dir.join("helper.pid");
        let mut cmd = Command::new("sh");
        cmd.arg("-c")
            .arg(format!("sleep 60 & echo $! > '{}'; wait", pidfile.display()));
        let mut child = own_group(&mut cmd).spawn().unwrap();
        let start = std::time::Instant::now();
        let helper = loop {
            if let Ok(s) = std::fs::read_to_string(&pidfile) {
                if let Ok(p) = s.trim().parse::<u32>() {
                    break p;
                }
            }
            assert!(start.elapsed().as_secs() < 10, "the helper never started");
            std::thread::sleep(std::time::Duration::from_millis(20));
        };
        kill_tree(&mut child);
        // `kill -0` succeeds while the process exists.
        let start = std::time::Instant::now();
        loop {
            let alive = Command::new("kill")
                .args(["-0", &helper.to_string()])
                .stderr(std::process::Stdio::null())
                .status()
                .is_ok_and(|s| s.success());
            if !alive {
                break;
            }
            assert!(start.elapsed().as_secs() < 5, "the helper outlived the program");
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        let _ = std::fs::remove_dir_all(&dir);
    }
}
