//! Perf budget: PDF, PNG and SVG of a large synthetic figure (circles with fills
//! and patterns, polylines with arrowheads, X-splines, arcs, texts) within a time
//! budget each. Measured on xfig's corpus sample, this program is about 9 times
//! faster than C fig2dev 3.2.9a for PDF, 4 times for PNG and as fast for SVG (see
//! the CHANGELOG, 0.9.19); the budgets catch a structural slowdown, not noise.
//!
//! Timing needs an optimized build, so the test is ignored by default:
//! `cargo test --release -p fig2dev-rs-lib --test perf_budget -- --ignored --nocapture`
//! (CI runs it). The budgets are four to five times the time on an Apple M4 (85, 494 and 28 ms for
//! 20,000 objects).

use std::fmt::Write as _;
use std::io::Cursor;
use std::time::{Duration, Instant};

/// A figure with `n` objects of each kind, spread over a 10 × 10 inch page.
fn big_fig(n: usize) -> Vec<u8> {
    let mut s = String::from("#FIG 3.2\nLandscape\nCenter\nInches\nLetter\n100.00\nSingle\n-2\n1200 2\n");
    let pos = |i: usize, salt: usize| {
        let k = (i * 7919 + salt * 104_729) % 10_007;
        (600 + (k % 100) * 120, 600 + (k / 100) * 120)
    };
    for i in 0..n {
        let (x, y) = pos(i, 1);
        let (fill, area) = match i % 4 {
            0 => (-1i64, 20),
            1 => (20, 7),
            2 => (41 + (i % 22) as i64, 4),
            _ => (10, 2),
        };
        let r = 30 + i % 90;
        let _ = writeln!(
            s,
            "1 3 0 {} {area} 7 {} -1 {fill} 0.000 1 0.0000 {x} {y} {r} {r} {x} {y} {} {y}",
            1 + i % 3,
            40 + i % 20,
            x + r
        );
        let (x, y) = pos(i, 2);
        let _ = writeln!(
            s,
            "2 1 {} 2 {} 7 50 -1 -1 4.000 0 0 -1 1 0 3\n\t{} 1 1.00 60.00 120.00\n\t {x} {y} {} {} {} {y}",
            i % 3,
            i % 8,
            i % 15,
            x + 300,
            y + 200,
            x + 500
        );
        let (x, y) = pos(i, 3);
        let _ = writeln!(
            s,
            "3 4 0 1 {} 7 50 -1 -1 0.000 0 0 0 4\n\t {x} {y} {} {} {} {y} {} {}\n\t 0.000 1.000 -1.000 0.000",
            i % 8,
            x + 200,
            y - 250,
            x + 400,
            x + 600,
            y + 150
        );
        let (x, y) = pos(i, 4);
        let _ = writeln!(
            s,
            "5 1 0 1 0 7 50 -1 {} 0.000 0 0 0 0 {x}.000 {y}.000 {} {y} {x} {} {} {y}",
            if i % 2 == 0 { -1 } else { 15 },
            x - 150,
            y - 150,
            x + 150
        );
        let (x, y) = pos(i, 5);
        let _ = writeln!(
            s,
            "4 {} 0 50 -1 {} 12 0.0000 4 135 600 {x} {y} Text {i}\\001",
            i % 3,
            i % 35
        );
    }
    s.into_bytes()
}

fn convert(lang: &str, fig: &[u8]) -> (Duration, usize) {
    let args = ["-L", lang].iter().map(|s| s.to_string()).collect();
    let mut stdin = Cursor::new(fig.to_vec());
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let t = Instant::now();
    let code = fig2dev::cli::run(args, &mut stdin, &mut out, &mut err);
    let elapsed = t.elapsed();
    assert_eq!(code, 0, "{lang}: {}", String::from_utf8_lossy(&err));
    (elapsed, out.len())
}

#[test]
#[ignore = "timing; run with --release -- --ignored"]
fn large_figure_within_budget() {
    std::env::set_var("FIG2DEV_BUILTIN_FONTS", "1");
    let fig = big_fig(4000);
    let mut over = Vec::new();
    for (lang, budget_ms) in [("pdf", 400), ("png", 2000), ("svg", 150)] {
        // The best of three runs, so a busy machine does not fail the test.
        let (best, size) = (0..3).map(|_| convert(lang, &fig)).min().unwrap();
        println!(
            "{lang}: {:.0} ms (budget {budget_ms} ms), {size} bytes",
            best.as_secs_f64() * 1e3
        );
        assert!(size > 1000, "{lang}: no output");
        if best > Duration::from_millis(budget_ms) {
            over.push(format!("{lang} {best:?} > {budget_ms} ms"));
        }
    }
    assert!(over.is_empty(), "over budget: {over:?}");
}
