//! Release-check step 12, error behavior (plan R2b): the Rust fig2dev and C fig2dev 3.2.9a on a
//! missing file, an unknown language, a bad option, broken figures, a missing picture, an output
//! that cannot be written, and input from stdin and output to stdout. Compared are the exit code,
//! whether an output file was written, the first line of stderr (C's program path read as
//! `fig2dev`) and, where the case says so, stdout. A case with a known difference names it, and
//! then that part is not compared.

use std::fmt::Write as _;
use std::path::Path;
use std::process::{Command, Stdio};

/// The figures the cases read, written to the work folder.
const FIXTURES: &[(&str, &str)] = &[
    (
        "ok.fig",
        "#FIG 3.2\nLandscape\nCenter\nInches\nLetter\n100.00\nSingle\n-2\n1200 2\n\
         2 1 0 1 0 7 50 -1 -1 0.000 0 0 -1 0 0 2\n\t 0 0 1200 1200\n",
    ),
    ("broken.fig", "#FIG 3.2\nLandscape\nCenter\ngarbage\n"),
    ("notfig.fig", "hello\n"),
    ("empty.fig", ""),
    (
        "picture.fig",
        "#FIG 3.2\nLandscape\nCenter\nInches\nLetter\n100.00\nSingle\n-2\n1200 2\n\
         2 5 0 1 0 -1 50 -1 -1 0.000 0 0 -1 0 0 5\n\t0 no-such-picture.png\n\
         \t 0 0 1200 0 1200 1200 0 1200 0 0\n",
    ),
];

/// An argument replaced by the side's own output file.
const OUT: &str = "@OUT";

pub struct Case {
    pub name: &'static str,
    pub args: &'static [&'static str],
    /// A fixture fed to stdin (none: stdin is empty).
    pub stdin: Option<&'static str>,
    /// Stdout is compared byte for byte.
    pub stdout: bool,
    /// A known difference of the message: why its first lines are not compared.
    pub message_differs: Option<&'static str>,
    /// A known difference of the output (stdout or the file's size): why it is not compared.
    pub output_differs: Option<&'static str>,
}

const fn case(name: &'static str, args: &'static [&'static str]) -> Case {
    Case {
        name,
        args,
        stdin: None,
        stdout: false,
        message_differs: None,
        output_differs: None,
    }
}

pub const CASES: &[Case] = &[
    case("a missing file", &["-L", "pdf", "missing.fig", OUT]),
    case("an unknown language", &["-L", "nolang", "ok.fig", OUT]),
    case("no language", &["ok.fig", OUT]),
    Case {
        message_differs: Some(
            "the platform's getopt words it: macOS \"illegal option -- Q\", the port as glibc \"invalid option -- 'Q'\"",
        ),
        ..case("an unknown option", &["-L", "pdf", "-Q", "ok.fig", OUT])
    },
    case("an option the language lacks", &["-L", "mp", "-b", "x", "ok.fig", OUT]),
    case("a bad depth list", &["-L", "tikz", "-D", "zz", "ok.fig", OUT]),
    Case {
        message_differs: Some("C reads it as 0 without a word (C-bug #98); the port warns"),
        output_differs: Some("C draws at magnification 0, the port keeps magnification 1 (C-bug #98)"),
        stdout: true,
        ..case("a bad magnification", &["-L", "tikz", "-m", "abc", "ok.fig"])
    },
    case("a broken figure", &["-L", "pdf", "broken.fig", OUT]),
    case("not a figure", &["-L", "pdf", "notfig.fig", OUT]),
    case("an empty file", &["-L", "pdf", "empty.fig", OUT]),
    case("a missing picture", &["-L", "pdf", "picture.fig", OUT]),
    case("an output that cannot be written", &["-L", "tikz", "ok.fig", "/nonexistent-folder/out.tikz"]),
    Case {
        stdin: Some("ok.fig"),
        stdout: true,
        ..case("stdin to stdout", &["-L", "tikz"])
    },
    Case {
        stdin: Some("broken.fig"),
        ..case("a broken figure on stdin", &["-L", "tikz"])
    },
    Case {
        stdout: true,
        ..case("a file to stdout", &["-L", "tikz", "ok.fig"])
    },
    Case {
        stdout: true,
        ..case("the version", &["-V"])
    },
    Case {
        output_differs: Some(
            "the port's usage line reads \"fig2dev -h -L language\" (both orders work in both programs) and its help lists asy",
        ),
        ..case("the help", &["-h"])
    },
];

#[derive(Debug, PartialEq)]
pub struct Behavior {
    pub code: Option<i32>,
    pub wrote: bool,
    pub stdout: Vec<u8>,
    pub message: String,
}

fn run(program: &Path, pre: &[&str], c: &Case, dir: &Path, out: &Path) -> Behavior {
    let _ = std::fs::remove_file(out);
    let args = c
        .args
        .iter()
        .map(|a| if *a == OUT { out.as_os_str() } else { a.as_ref() });
    let stdin = match c.stdin.and_then(|f| std::fs::File::open(dir.join(f)).ok()) {
        Some(f) => Stdio::from(f),
        None => Stdio::null(),
    };
    let r = Command::new(program)
        .args(pre)
        .args(args)
        .current_dir(dir)
        .stdin(stdin)
        .output();
    let wrote = std::fs::metadata(out).is_ok_and(|m| m.len() > 0);
    match r {
        Ok(o) => Behavior {
            code: o.status.code(),
            wrote,
            stdout: o.stdout,
            message: String::from_utf8_lossy(&o.stderr)
                .lines()
                .next()
                .unwrap_or_default()
                .replace(&program.to_string_lossy().into_owned(), "fig2dev"),
        },
        Err(e) => Behavior {
            code: None,
            wrote,
            stdout: Vec::new(),
            message: format!("did not start: {e}"),
        },
    }
}

/// What differs between C's behavior and the port's beyond the case's known differences.
pub fn differences(c: &Case, a: &Behavior, b: &Behavior) -> Vec<String> {
    let mut v = Vec::new();
    if a.code != b.code {
        v.push(format!("exit code {:?} against {:?}", a.code, b.code));
    }
    if a.wrote != b.wrote {
        v.push(format!("output file written: {} against {}", a.wrote, b.wrote));
    }
    if c.message_differs.is_none() && a.message != b.message {
        v.push(format!("message {:?} against {:?}", a.message, b.message));
    }
    if c.stdout && c.output_differs.is_none() && a.stdout != b.stdout {
        v.push(format!(
            "stdout {:?} against {:?}",
            String::from_utf8_lossy(&a.stdout).chars().take(80).collect::<String>(),
            String::from_utf8_lossy(&b.stdout).chars().take(80).collect::<String>()
        ));
    }
    v
}

/// Runs every case; whether all agree, and the report's section.
pub fn check(c_bin: &Path, r_bin: &Path, dir: &Path) -> (bool, String) {
    let _ = std::fs::remove_dir_all(dir);
    if let Err(e) = std::fs::create_dir_all(dir) {
        return (
            false,
            format!("<p class=bad>Error behavior: {}: {e}</p>", dir.display()),
        );
    }
    for (name, text) in FIXTURES {
        if let Err(e) = std::fs::write(dir.join(name), text) {
            return (false, format!("<p class=bad>Error behavior: {name}: {e}</p>"));
        }
    }
    let mut ok = true;
    let mut h = String::from(
        "<h3>Error behavior</h3><table><tr><th>case</th><th>arguments</th><th>exit code</th><th>C's message</th><th>result</th></tr>",
    );
    for c in CASES {
        let a = run(c_bin, &[], c, dir, &dir.join("out-c"));
        let b = run(r_bin, &["fig2dev"], c, dir, &dir.join("out-r"));
        let d = differences(c, &a, &b);
        ok &= d.is_empty();
        let known: Vec<&str> = [c.message_differs, c.output_differs].into_iter().flatten().collect();
        let result = if d.is_empty() {
            if known.is_empty() {
                "same".to_string()
            } else {
                format!("same but for: {}", super::esc(&known.join("; ")))
            }
        } else {
            format!("<span class=bad>{}</span>", super::esc(&d.join("; ")))
        };
        let _ = write!(
            h,
            "<tr><td>{}</td><td><code>{}</code></td><td>{:?}</td><td><code>{}</code></td><td>{result}</td></tr>",
            c.name,
            super::esc(&c.args.join(" ").replace(OUT, "out")),
            a.code,
            super::esc(&a.message),
        );
    }
    h.push_str("</table>");
    let _ = std::fs::remove_dir_all(dir);
    println!(
        "release-check: step 12: error behavior {}",
        if ok { "the same" } else { "differs" }
    );
    (ok, h)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn b(code: i32, wrote: bool, stdout: &str, message: &str) -> Behavior {
        Behavior {
            code: Some(code),
            wrote,
            stdout: stdout.into(),
            message: message.into(),
        }
    }

    /// Each part of the behavior is compared, and a known difference excuses only its own part.
    #[test]
    fn differences_are_found_and_known_ones_excused() {
        let plain = case("x", &[]);
        let base = b(1, false, "", "File \"m.fig\" is not accessible");
        assert!(differences(&plain, &base, &base).is_empty());
        assert_eq!(differences(&plain, &base, &b(0, false, "", &base.message)).len(), 1);
        assert_eq!(differences(&plain, &base, &b(1, true, "", &base.message)).len(), 1);
        assert_eq!(differences(&plain, &base, &b(1, false, "", "other")).len(), 1);
        let worded = Case {
            message_differs: Some("getopt"),
            ..case("x", &[])
        };
        assert!(differences(&worded, &base, &b(1, false, "", "other")).is_empty());
        assert_eq!(differences(&worded, &base, &b(0, false, "", "other")).len(), 1);
        let out = Case {
            stdout: true,
            ..case("x", &[])
        };
        assert_eq!(differences(&out, &b(0, false, "a", ""), &b(0, false, "b", "")).len(), 1);
        assert!(differences(&plain, &b(0, false, "a", ""), &b(0, false, "b", "")).is_empty());
    }

    /// Every fixture a case reads exists, and every case's name is its own.
    #[test]
    fn cases_read_existing_fixtures() {
        let names: Vec<&str> = FIXTURES.iter().map(|f| f.0).collect();
        for c in CASES {
            for a in c.args.iter().chain(c.stdin.iter()) {
                if a.ends_with(".fig") && *a != "missing.fig" {
                    assert!(names.contains(a), "{}: {a}", c.name);
                }
            }
            assert_eq!(CASES.iter().filter(|d| d.name == c.name).count(), 1, "{}", c.name);
        }
    }
}
