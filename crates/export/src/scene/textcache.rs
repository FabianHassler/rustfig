//! Cache of shaped text, keyed by font, size and string.

use super::TextPrim;
use rustfig_base::text::{Metrics, Shaped};
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

const MAX_ENTRIES: usize = 20_000;
/// The cache is emptied above this many bytes (an estimate of the outlines and keys).
const MAX_BYTES: usize = 64 << 20;

type Key = (i32, bool, u64, String, Option<String>);

#[derive(Default)]
struct Cache {
    map: HashMap<Key, Rc<Shaped>>,
    bytes: usize,
}

thread_local! {
    static CACHE: RefCell<Cache> = RefCell::new(Cache::default());
}

/// About how many bytes a shaped text and its key take.
fn size_of_entry(key: &Key, s: &Shaped) -> usize {
    let ops: usize = s.lines.iter().map(Vec::len).sum();
    ops * std::mem::size_of::<rustfig_base::text::PathOp>()
        + s.line_widths.len() * 8
        + key.3.len()
        + key.4.as_ref().map_or(0, String::len)
        + 128
}

/// Shaped outlines for a text primitive (cached).
pub(crate) fn shaped(t: &TextPrim) -> Rc<Shaped> {
    let key: Key = (
        t.font,
        t.postscript,
        t.size.to_bits(),
        t.text.clone(),
        t.local_font.clone(),
    );
    CACHE.with(|c| {
        let mut c = c.borrow_mut();
        if let Some(s) = c.map.get(&key) {
            return s.clone();
        }
        let s = Rc::new(match t.local() {
            Some(lf) => lf.shape(t.size, &t.text),
            None => rustfig_base::text::shape(&t.request(), t.size, &t.text),
        });
        let size = size_of_entry(&key, &s);
        if size > MAX_BYTES {
            return s;
        }
        if c.map.len() >= MAX_ENTRIES || c.bytes + size > MAX_BYTES {
            c.map.clear();
            c.bytes = 0;
        }
        c.bytes += size;
        c.map.insert(key, s.clone());
        s
    })
}

/// Metrics for a text primitive.
pub(crate) fn metrics(t: &TextPrim) -> Metrics {
    shaped(t).metrics
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bytes_of_the_cache_stay_bounded() {
        use rustfig_base::text::PathOp;
        let key: Key = (0, false, 0, "x".into(), None);
        let one = Shaped {
            lines: vec![vec![PathOp::Close; 1000]],
            ..Shaped::default()
        };
        let per = size_of_entry(&key, &one);
        assert!(per >= 1000 * std::mem::size_of::<PathOp>());
        // a megabyte-sized text counts for what it holds, not as one entry
        let big = Shaped {
            lines: vec![vec![PathOp::Close; 1_000_000]],
            ..Shaped::default()
        };
        assert!(size_of_entry(&key, &big) > MAX_BYTES / 4);
    }
}
