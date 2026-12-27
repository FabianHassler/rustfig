#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! Where fig2dev 3.2.9a's drivers were wrong and this port is not: arc
//! arrowheads in PiCTeX, TextYL and epic, TikZ's cap style on open arcs,
//! turned ellipses in epic and PiCTeX.

mod tex_common;
use tex_common::run_with;

const HEAD: &str = "#FIG 3.2\nLandscape\nCenter\nInches\nLetter\n100.00\nSingle\n-2\n1200 2\n";

fn run(lang: &str, body: &str) -> String {
    run_with(lang, format!("{HEAD}{body}").as_bytes(), None, &[], false)
        .unwrap()
        .0
}

#[test]
fn tikz_open_arc_keeps_its_round_cap() {
    let out = run(
        "tikz",
        "5 1 0 1 0 7 50 -1 -1 0.000 1 1 0 0 3000 3000 4000 3000 3000 2000 2000 3000\n",
    );
    assert!(out.contains("\\pgfsetroundcap"), "{out}");
}
