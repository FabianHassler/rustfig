//! The Fig 4 KDL reader against the `kdl` crate (the reference KDL 2.0
//! implementation): both must read the same documents to the same tree.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use proptest::prelude::*;
use rustfig_format::fig4::kdl::{parse, Node, Value};

/// The reference tree in our shape (offsets left at 0).
fn reference(src: &str) -> Option<Vec<Node<'static>>> {
    fn conv(d: &kdl::KdlDocument) -> Vec<Node<'static>> {
        d.nodes()
            .iter()
            .map(|n| Node {
                ty: n.ty().map(|t| t.value().to_string().into()),
                name: n.name().value().to_string().into(),
                offset: 0,
                entries: n
                    .entries()
                    .iter()
                    .map(|e| rustfig_format::fig4::kdl::Entry {
                        name: e.name().map(|k| k.value().to_string().into()),
                        ty: e.ty().map(|t| t.value().to_string().into()),
                        value: match e.value() {
                            kdl::KdlValue::String(s) => Value::Str(s.clone().into()),
                            kdl::KdlValue::Integer(i) => i64::try_from(*i).map_or(Value::Float(*i as f64), Value::Int),
                            kdl::KdlValue::Float(f) => Value::Float(*f),
                            kdl::KdlValue::Bool(b) => Value::Bool(*b),
                            kdl::KdlValue::Null => Value::Null,
                        },
                    })
                    .collect(),
                children: n.children().map(conv),
            })
            .collect()
    }
    kdl::KdlDocument::parse(src).ok().map(|d| conv(&d))
}

fn ours(src: &str) -> Option<Vec<Node<'_>>> {
    fn strip(v: &mut [Node]) {
        for n in v {
            n.offset = 0;
            if let Some(c) = &mut n.children {
                strip(c);
            }
        }
    }
    let mut v = parse(src).ok()?;
    strip(&mut v);
    Some(v)
}

/// NaN equals NaN here.
fn same(a: &[Node], b: &[Node]) -> bool {
    format!("{a:?}") == format!("{b:?}")
}

/// KDL's own test suite (shipped in the `kdl` crate's package): every
/// document the reference reads, ours reads to the same tree. Documents
/// the reference refuses may be read (the reader is lenient). Run with
/// `KDL_SUITE=<kdl crate>/tests/test_cases/input`.
#[test]
#[ignore]
fn kdl_test_suite() {
    let Some(dir) = std::env::var_os("KDL_SUITE") else {
        return;
    };
    let (mut ok, mut bad) = (0, Vec::new());
    for e in std::fs::read_dir(dir).unwrap() {
        let p = e.unwrap().path();
        if p.extension().is_none_or(|x| x != "kdl") {
            continue;
        }
        let src = std::fs::read_to_string(&p).unwrap().replace("\r\n", "\n");
        // Cases KDL calls invalid (the crate reads some), and escapes in a
        // multi-line string's closing line: the reader is lenient and
        // leaves these out.
        let name = p.file_name().unwrap().to_string_lossy().to_string();
        if name.contains("_fail") || name.starts_with("multiline_string_escape_") {
            continue;
        }
        let Some(want) = reference(&src) else { continue };
        match ours(&src) {
            Some(got) if same(&got, &want) => ok += 1,
            got => bad.push(format!("{}: ours {got:?}\nkdl  {want:?}", p.display())),
        }
    }
    assert!(bad.is_empty(), "{ok} same, {} differ:\n{}", bad.len(), bad.join("\n\n"));
}

fn word() -> impl Strategy<Value = String> {
    prop_oneof!["[a-z][a-z0-9-]{0,6}", Just("-".to_string()), "[a-z]{1,3}\\.[a-z]{0,2}",]
}

fn string_form() -> impl Strategy<Value = String> {
    let text = "[ a-z\\\\\"#$_{}()=;/*-]{0,12}";
    prop_oneof![
        word(),
        text.prop_map(|t| format!("\"{}\"", t.replace('\\', "\\\\").replace('"', "\\\""))),
        "[ a-z\\\\$_{}\"]{0,12}".prop_map(|t| format!("##\"{t}\"##")),
        ("[ a-z]{0,8}", "[ a-z\\\\]{0,8}").prop_map(|(a, b)| format!("#\"\"\"\n    {a}\n\n      {b}\n    \"\"\"#")),
    ]
}

fn value() -> impl Strategy<Value = String> {
    prop_oneof![
        string_form(),
        any::<i32>().prop_map(|i| i.to_string()),
        (any::<i16>(), 0u16..1000).prop_map(|(a, b)| format!("{a}.{b}")),
        Just("#true".into()),
        Just("#null".into()),
        Just("0x1f_ff".into()),
        Just("1e-3".into()),
        string_form().prop_map(|s| format!("(pt){s}")),
        (any::<i16>()).prop_map(|i| format!("(cm){i}")),
    ]
}

fn entry() -> impl Strategy<Value = String> {
    prop_oneof![value(), (word(), value()).prop_map(|(k, v)| format!("{k}={v}"))]
}

fn sep() -> impl Strategy<Value = &'static str> {
    prop_oneof![Just(" "), Just("  "), Just(" /* c */ "), Just(" \\\n  "), Just("\t")]
}

fn node(depth: u32) -> BoxedStrategy<String> {
    let leaf = (word(), prop::collection::vec((sep(), entry()), 0..5)).prop_map(|(n, es)| {
        let mut s = n;
        for (sp, e) in es {
            s.push_str(sp);
            s.push_str(&e);
        }
        s
    });
    if depth == 0 {
        return leaf.boxed();
    }
    (leaf, prop::option::of(prop::collection::vec(node(depth - 1), 0..3)))
        .prop_map(|(head, kids)| match kids {
            None => head,
            Some(k) => format!("{head} {{\n{}\n}}", k.join("\n")),
        })
        .boxed()
}

fn document() -> impl Strategy<Value = String> {
    prop::collection::vec(
        (
            node(2),
            prop_oneof![Just("\n"), Just(";"), Just(" // note\n"), Just("\n/- skipped 1\n")],
        ),
        0..6,
    )
    .prop_map(|v| v.into_iter().map(|(n, t)| format!("{n}{t}")).collect())
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(2000))]

    /// Random documents in the shapes Fig 4 files have (and comments,
    /// slashdash, continuations): read alike, or refused alike.
    #[test]
    fn same_tree_as_the_reference(src in document()) {
        let want = reference(&src);
        let got = ours(&src);
        match (&got, &want) {
            (Some(g), Some(w)) => prop_assert!(same(g, w), "{src}\nours {g:?}\nkdl  {w:?}"),
            (None, None) => {}
            // Lenient: ours may read what the reference refuses.
            (Some(_), None) => {}
            (None, Some(w)) => prop_assert!(false, "{src}\nrefused; kdl read {w:?}"),
        }
    }

    /// Arbitrary text never panics.
    #[test]
    fn never_panics(s in "\\PC{0,200}") {
        let _ = parse(&s);
    }
}
