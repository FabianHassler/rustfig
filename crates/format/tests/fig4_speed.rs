//! Fig 4's KDL reader against the Fig 3.2 reader on the same figure (V4).
//! `cargo test --release -p rustfig-format --test fig4_speed -- --ignored --nocapture`
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::time::Instant;

#[test]
#[ignore]
fn fig4_reads_as_fast_as_fig32() {
    let n = 200_000;
    let mut f32 = String::from(
        "#FIG 3.2  Produced by xfig version 3.2.9\nLandscape\nCenter\nInches\nLetter\n100.00\nSingle\n-2\n1200 2\n",
    );
    let mut f4 = String::from("figure units=inches\n");
    for i in 0..n {
        f32.push_str(&format!(
            "2 1 1 2 1 7 40 -1 -1 4.000 0 0 -1 1 0 3\n\t1 1 1.00 60.00 120.00\n\t {} {} {} 300 600 1200\n",
            i,
            i + 1,
            i * 2
        ));
        f4.push_str(&format!(
            "polyline {} {} {} 300 600 1200 pen=blue width=2 dash=dashed depth=40 {{\n    arrow end kind=triangle filled=#true\n}}\n",
            i,
            i + 1,
            i * 2
        ));
        if i % 7 == 0 {
            f32.push_str(&format!(
                "4 1 0 50 -1 0 12 0.0000 2 135 405 {i} 300 $E_{{{i}}} \\\\to$\\001\n"
            ));
            f4.push_str(&format!(
                "text {i} 300 #\"$E_{{{i}}} \\to$\"# size=(pt)12 align=center\n"
            ));
        }
    }
    let t = Instant::now();
    let d = rustfig_format::read_fig(f32.as_bytes()).unwrap();
    let t32 = t.elapsed();
    let t = Instant::now();
    let v = rustfig_format::fig4::kdl::parse(&f4).unwrap();
    let t4 = t.elapsed();
    eprintln!(
        "Fig 3.2: {:.1} MB, {} objects, {t32:?} (to the model)\nFig 4:   {:.1} MB, {} nodes, {t4:?} (KDL tree only)",
        f32.len() as f64 / 1e6,
        d.objects.len(),
        f4.len() as f64 / 1e6,
        v.len()
    );
}
