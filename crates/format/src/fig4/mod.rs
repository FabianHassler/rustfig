//! The Fig 4 format (RustFig 1.0, `docs/fig4.md`): line 1 the header, then
//! one KDL 2.0 document.

pub mod kdl;
mod names;
mod read;
mod text;
mod write;

pub use read::{read_fig4, KNOWN_MINOR};
pub use write::{write_fig4, VERSION};

/// The comment lines at the top of a Fig 4 text (what a library shows
/// under "Object comments"): the figure node's, else the first object's.
/// Reads only the top-level nodes it needs, each from its first line to
/// its closing brace at the start of a line, so a cut-off file still gives
/// them.
pub fn top_comments(text: &str) -> Vec<String> {
    fn comments(node: &kdl::Node<'_>) -> Vec<String> {
        node.children
            .iter()
            .flatten()
            .filter(|c| c.name == "comment")
            .filter_map(|c| match c.entries.first().map(|e| &e.value) {
                Some(kdl::Value::Str(s)) => Some(s.to_string()),
                _ => None,
            })
            .take(100)
            .collect()
    }
    // The top-level blocks after the `#FIG` line: a block is one line, or
    // runs to a line that is just `}`.
    let mut lines = text.lines().skip(1).filter(|l| !l.trim().is_empty());
    let mut blocks = Vec::new();
    while blocks.len() < 2 {
        let Some(first) = lines.next() else { break };
        let mut block = first.to_string();
        if first.trim_end().ends_with('{') {
            for l in lines.by_ref() {
                block.push('\n');
                block.push_str(l);
                if l.trim_end() == "}" {
                    break;
                }
            }
        }
        blocks.push(block);
    }
    let mut out = Vec::new();
    for b in &blocks {
        if let Ok(nodes) = kdl::parse(b) {
            if let Some(n) = nodes.first() {
                out = comments(n);
            }
        }
        if !out.is_empty() {
            break;
        }
    }
    out
}
