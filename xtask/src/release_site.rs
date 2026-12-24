//! Release-check step 10 (plan P10): the web site and the web app in a headless browser.
//!
//! The site is built as the Pages workflow builds it (`cargo xtask web --public-url
//! /rustfig/app/`, then `cargo xtask site --app dist`), served from a small static server on a
//! free local port under `/rustfig/`, and opened in headless Chrome:
//!
//! - the web app with `?selftest` (`rustfig_ui_egui::selftest`): it draws, saves, opens the
//!   saved bytes again and exports a PDF, and writes the result into the page;
//! - a screenshot of the app, in the report;
//! - the landing page: its title, and links to the app, the manual and the releases;
//! - every local `href` and `src` of every page of the site: the file is there.
//!
//! Without Chrome (or Chromium) the step fails and says so. Other browsers stay a manual check.

use std::fmt::Write as _;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;

/// The site's path on the server, as on GitHub Pages.
const BASE: &str = "/rustfig/";
/// What the self-test writes into the page (`rustfig_ui_egui::selftest::RESULT_ID`).
const RESULT: &str = "<pre id=\"rustfig-selftest\">";

fn esc(s: &str) -> String {
    super::esc(s)
}

/// Chrome or Chromium, if installed.
pub fn chrome() -> Option<PathBuf> {
    let fixed = [
        "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome",
        "/Applications/Chromium.app/Contents/MacOS/Chromium",
        "C:\\Program Files\\Google\\Chrome\\Application\\chrome.exe",
    ];
    if let Some(p) = fixed.iter().map(PathBuf::from).find(|p| p.is_file()) {
        return Some(p);
    }
    let path = std::env::var_os("PATH")?;
    std::env::split_paths(&path)
        .flat_map(|d| ["google-chrome", "google-chrome-stable", "chromium", "chromium-browser"].map(|n| d.join(n)))
        .find(|p| p.is_file())
}

/// The content type the browser needs (`application/wasm` for streaming compilation).
fn content_type(path: &Path) -> &'static str {
    match path.extension().and_then(|e| e.to_str()).unwrap_or("") {
        "html" => "text/html; charset=utf-8",
        "js" => "text/javascript",
        "wasm" => "application/wasm",
        "css" => "text/css",
        "json" => "application/json",
        "svg" => "image/svg+xml",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "ico" => "image/x-icon",
        "txt" | "md" => "text/plain; charset=utf-8",
        _ => "application/octet-stream",
    }
}

/// The file a request path names under `site` (`/rustfig/app/` → `site/app/index.html`), or
/// `None` outside the site or for `..`.
fn file_for(site: &Path, url: &str) -> Option<PathBuf> {
    let path = url.split(['?', '#']).next()?;
    let rel = path
        .strip_prefix(BASE)
        .or_else(|| (path == BASE.trim_end_matches('/')).then_some(""))?;
    if rel.split('/').any(|c| c == "..") {
        return None;
    }
    let mut p = site.join(percent_decode(rel));
    if rel.is_empty() || rel.ends_with('/') || p.is_dir() {
        p = p.join("index.html");
    }
    Some(p)
}

fn percent_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' {
            if let Some(v) = s.get(i + 1..i + 3).and_then(|h| u8::from_str_radix(h, 16).ok()) {
                out.push(v);
                i += 3;
                continue;
            }
        }
        out.push(b[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn serve_one(site: &Path, mut s: TcpStream) {
    let _ = s.set_read_timeout(Some(Duration::from_secs(10)));
    let mut first = String::new();
    let mut r = BufReader::new(match s.try_clone() {
        Ok(c) => c,
        Err(_) => return,
    });
    if r.read_line(&mut first).is_err() {
        return;
    }
    // The headers: read and dropped.
    let mut line = String::new();
    while r.read_line(&mut line).is_ok_and(|n| n > 2) {
        line.clear();
    }
    let url = first.split_whitespace().nth(1).unwrap_or("/");
    let reply = match file_for(site, url).and_then(|p| std::fs::read(&p).ok().map(|b| (p, b))) {
        Some((p, body)) => (200, content_type(&p), body),
        None => (404, "text/plain", b"not found".to_vec()),
    };
    let head = format!(
        "HTTP/1.1 {} {}\r\nContent-Type: {}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        reply.0,
        if reply.0 == 200 { "OK" } else { "Not Found" },
        reply.1,
        reply.2.len()
    );
    let _ = s.write_all(head.as_bytes());
    let _ = s.write_all(&reply.2);
}

/// Serves `site` on a free local port until the process ends; the port.
fn serve(site: &Path) -> Result<u16, String> {
    let l = TcpListener::bind("127.0.0.1:0").map_err(|e| format!("local server: {e}"))?;
    let port = l.local_addr().map_err(|e| e.to_string())?.port();
    let site = site.to_path_buf();
    std::thread::spawn(move || {
        for s in l.incoming().flatten() {
            let site = site.clone();
            std::thread::spawn(move || serve_one(&site, s));
        }
    });
    Ok(port)
}

/// Headless Chrome with a fresh profile: `args`, then `url`; its stdout and the page's console
/// errors (from Chrome's log on stderr).
fn headless(chrome: &Path, profile: &Path, args: &[&str], url: &str) -> Result<(String, Vec<String>), String> {
    let _ = std::fs::remove_dir_all(profile);
    let mut child = Command::new(chrome)
        .arg("--headless=new")
        .arg(format!("--user-data-dir={}", profile.display()))
        .args(["--no-first-run", "--no-default-browser-check", "--disable-extensions"])
        // WebGL without a GPU (egui draws with WebGL).
        .args(["--enable-unsafe-swiftshader", "--use-angle=swiftshader"])
        .args(["--virtual-time-budget=30000", "--window-size=1280,800"])
        .args(["--enable-logging=stderr", "--v=0"])
        .args(args)
        .arg(url)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("{}: {e}", chrome.display()))?;
    let err_reader = child.stderr.take().map(|mut e| {
        std::thread::spawn(move || {
            let mut s = String::new();
            let _ = e.read_to_string(&mut s);
            s
        })
    });
    let mut out = String::new();
    if let Some(mut o) = child.stdout.take() {
        // A reader thread, so a browser that hangs is stopped after the deadline.
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let mut s = String::new();
            let _ = o.read_to_string(&mut s);
            let _ = tx.send(s);
        });
        match rx.recv_timeout(Duration::from_secs(180)) {
            Ok(s) => out = s,
            Err(_) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err("the browser did not finish within 3 minutes".into());
            }
        }
    }
    let _ = child.wait();
    let log = err_reader.and_then(|t| t.join().ok()).unwrap_or_default();
    Ok((out, console_errors(&log)))
}

/// The page's errors in Chrome's log: uncaught exceptions, Rust panics, wasm traps.
fn console_errors(log: &str) -> Vec<String> {
    log.lines()
        .filter(|l| l.contains(":CONSOLE"))
        .filter(|l| {
            ["Uncaught", "panicked", "RuntimeError", "TypeError", "CompileError"]
                .iter()
                .any(|k| l.contains(k))
        })
        .map(|l| l.split_once("] ").map_or(l, |(_, m)| m).chars().take(300).collect())
        .collect()
}

/// The local link targets of an HTML page (`href` and `src`), without anchors and queries.
fn local_links(html: &str) -> Vec<String> {
    let mut out = Vec::new();
    for attr in ["href=\"", "src=\""] {
        let mut rest = html;
        while let Some(i) = rest.find(attr) {
            rest = &rest[i + attr.len()..];
            let Some(end) = rest.find('"') else { break };
            let t = &rest[..end];
            let t = t.split(['#', '?']).next().unwrap_or("");
            if !t.is_empty()
                && !t.contains("://")
                && !t.starts_with("mailto:")
                && !t.starts_with("data:")
                && !t.starts_with("javascript:")
            {
                out.push(t.to_string());
            }
        }
    }
    out
}

/// Every HTML page of `site` with links whose file is missing: (page, link).
fn broken_site_links(site: &Path) -> Vec<(String, String)> {
    let mut bad = Vec::new();
    let mut dirs = vec![site.to_path_buf()];
    while let Some(d) = dirs.pop() {
        let Ok(rd) = std::fs::read_dir(&d) else { continue };
        for e in rd.flatten() {
            let p = e.path();
            if p.is_dir() {
                dirs.push(p);
                continue;
            }
            if p.extension().and_then(|e| e.to_str()) != Some("html") {
                continue;
            }
            let Ok(html) = std::fs::read_to_string(&p) else {
                continue;
            };
            let page = p.strip_prefix(site).unwrap_or(&p).to_string_lossy().replace('\\', "/");
            let dir = p.parent().unwrap_or(site);
            for l in local_links(&html) {
                let target = if let Some(abs) = l.strip_prefix('/') {
                    match abs.strip_prefix(BASE.trim_start_matches('/')) {
                        Some(r) => site.join(percent_decode(r)),
                        None => {
                            bad.push((page.clone(), l));
                            continue;
                        }
                    }
                } else {
                    dir.join(percent_decode(&l))
                };
                let ok = target.is_file() || target.join("index.html").is_file();
                if !ok {
                    bad.push((page.clone(), l));
                }
            }
        }
    }
    bad.sort();
    bad
}

pub fn step(root: &Path, out: &Path, cargo: impl Fn() -> Command) -> Result<(bool, String), String> {
    let Some(chrome) = chrome() else {
        return Ok((
            false,
            "<p class=bad>No Chrome or Chromium installed: the step needs a headless browser.</p>".into(),
        ));
    };
    let work = out.join("site");
    let _ = std::fs::remove_dir_all(&work);
    std::fs::create_dir_all(&work).map_err(|e| e.to_string())?;
    let site = work.join("rustfig");

    println!("release-check: building the web app and the site");
    let st = cargo()
        .current_dir(root)
        .args(["xtask", "web", "--public-url", "/rustfig/app/"])
        .stdout(Stdio::null())
        .status()
        .map_err(|e| e.to_string())?;
    if !st.success() {
        return Ok((
            false,
            "<p class=bad><code>cargo xtask web</code> failed (is trunk installed?).</p>".into(),
        ));
    }
    let st = cargo()
        .current_dir(root)
        .args(["xtask", "site", "--out"])
        .arg(&site)
        .args(["--app", "dist"])
        .stdout(Stdio::null())
        .status()
        .map_err(|e| e.to_string())?;
    if !st.success() {
        return Ok((false, "<p class=bad><code>cargo xtask site</code> failed.</p>".into()));
    }

    let port = serve(&site)?;
    let url = |p: &str| format!("http://127.0.0.1:{port}{BASE}{p}");
    let mut bad: Vec<String> = Vec::new();
    let mut notes: Vec<String> = Vec::new();

    // The web app's self-test.
    let (dom, console) = headless(
        &chrome,
        &work.join("profile-app"),
        &["--dump-dom"],
        &url("app/?selftest"),
    )?;
    for e in &console {
        bad.push(format!("web app console: {e}"));
    }
    match dom.find(RESULT).map(|i| &dom[i + RESULT.len()..]) {
        Some(r) => {
            let r = r.split('<').next().unwrap_or("");
            if r.starts_with("ok") {
                notes.push(format!("web app self-test: {r}"));
            } else {
                bad.push(format!("web app self-test: {r}"));
            }
        }
        None => bad.push("web app self-test: no result in the page (the app did not start?)".into()),
    }
    // A screenshot of the app.
    let shot = out.join("web-app.png");
    let _ = std::fs::remove_file(&shot);
    let arg = format!("--screenshot={}", shot.display());
    headless(&chrome, &work.join("profile-shot"), &[&arg], &url("app/"))?;
    let shot_ok = image::open(&shot).is_ok_and(|img| {
        let rgb = img.to_rgb8();
        // Not blank: the app drew something of more than one color.
        let first = rgb.get_pixel(0, 0);
        rgb.pixels().filter(|p| *p != first).count() > 1000
    });
    if !shot_ok {
        bad.push("screenshot of the web app: blank or missing".into());
    }

    // The landing page.
    let (landing, _) = headless(&chrome, &work.join("profile-landing"), &["--dump-dom"], &url(""))?;
    for (what, needle) in [
        ("title", "<title>"),
        ("link to the web app", "app/"),
        ("link to the manual", "manual/"),
        ("link to the releases", "github.com/FabianHassler/rustfig/releases"),
    ] {
        if !landing.contains(needle) {
            bad.push(format!("landing page: no {what}"));
        }
    }

    // The packages the landing page names are the ones `cargo xtask package` makes.
    let package = std::fs::read_to_string(root.join("xtask/src/package.rs")).unwrap_or_default();
    for (named, made) in [
        ("rustfig-VERSION-windows.zip", "\"rustfig-{version}-windows\""),
        ("RustFig-VERSION-macos.dmg", "\"RustFig-{version}-macos.dmg\""),
        ("rustfig_VERSION_amd64.deb", "\"rustfig_{version}_{arch}.deb\""),
    ] {
        if !landing.contains(named) {
            bad.push(format!("landing page: the package {named} is not named"));
        } else if !package.contains(made) {
            bad.push(format!(
                "landing page names {named}, cargo xtask package makes another name"
            ));
        }
    }

    // Local links.
    let broken = broken_site_links(&site);
    for (page, link) in broken.iter().take(30) {
        bad.push(format!("{page}: link to {link} goes nowhere"));
    }
    if broken.len() > 30 {
        bad.push(format!("… {} broken links in all", broken.len()));
    }
    notes.push(format!(
        "site served under {BASE} on port {port}; local links checked on every page"
    ));

    let ok = bad.is_empty();
    let mut h = String::from("<ul>");
    for n in &notes {
        let _ = write!(h, "<li>{}</li>", esc(n));
    }
    for b in &bad {
        let _ = write!(h, "<li class=bad>{}</li>", esc(b));
    }
    h.push_str("</ul>");
    if shot.is_file() {
        h.push_str("<p><img src=\"web-app.png\" width=640 alt=\"the web app in headless Chrome\"></p>");
    }
    Ok((ok, h))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn request_paths_map_to_files() {
        let site = Path::new("/s");
        assert_eq!(file_for(site, "/rustfig/"), Some(PathBuf::from("/s/index.html")));
        assert_eq!(
            file_for(site, "/rustfig/app/?selftest"),
            Some(PathBuf::from("/s/app/index.html"))
        );
        assert_eq!(file_for(site, "/rustfig/a%20b.js"), Some(PathBuf::from("/s/a b.js")));
        assert_eq!(file_for(site, "/rustfig/../etc/passwd"), None);
        assert_eq!(file_for(site, "/other/x"), None);
    }

    #[test]
    fn links_are_found() {
        let l = local_links(
            "<a href=\"manual/#x\">m</a><img src=\"a.png\"><a href=\"https://x\">x</a><a href=\"#top\">t</a>",
        );
        assert_eq!(l, ["manual/", "a.png"]);
    }
}
