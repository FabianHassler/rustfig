//! The document model as JSON: the lossless copy of an unsaved drawing in
//! the recovery folder (`ID.recovery`). Not a file format for users any
//! more (`.rustfig`, removed in 0.9.0): nothing opens or saves it.

use crate::FormatError;
use rustfig_model::Document;
use serde::{Deserialize, Serialize};

/// Current native format version.
pub const NATIVE_VERSION: u32 = 1;

/// Most objects a document may hold, as fig2dev's reader for a Fig file:
/// a file of tiny objects within the size limit was tens of millions of
/// objects, gigabytes once read.
pub const MAX_OBJECTS: usize = 2_000_000;

/// Refuses a document with more than `max` objects before it is read:
/// every object has a `"type"` key (`ObjectKind`'s tag), so their number
/// is at most the number of times `"type"` occurs in the text. One pass,
/// no allocation; an escaped `\"type\"` in a string does not match.
fn check_object_count(src: &[u8], max: usize) -> Result<(), FormatError> {
    let n = src.windows(6).filter(|w| *w == b"\"type\"").take(max + 1).count();
    if n > max {
        return Err(FormatError::new(format!("the document has more than {max} objects")));
    }
    Ok(())
}

#[derive(Serialize, Deserialize)]
struct Envelope {
    format: String,
    version: u32,
    document: Document,
}

/// Serialize a document in the native format.
pub fn write_native(doc: &Document) -> Result<String, FormatError> {
    let env = Envelope {
        format: "rustfig".into(),
        version: NATIVE_VERSION,
        document: doc.clone(),
    };
    serde_json::to_string_pretty(&env).map_err(|e| FormatError::new(format!("cannot serialize: {e}")))
}

/// Parse a native document.
pub fn read_native(src: &[u8]) -> Result<Document, FormatError> {
    check_object_count(src, MAX_OBJECTS)?;
    let env: Envelope = serde_json::from_slice(src).map_err(|e| FormatError::at(e.line(), e.to_string()))?;
    if env.format != "rustfig" {
        return Err(FormatError::new("not a RustFig document"));
    }
    if env.version > NATIVE_VERSION {
        return Err(FormatError::new(format!(
            "document version {} is newer than this RustFig supports ({NATIVE_VERSION})",
            env.version
        )));
    }
    let mut doc = env.document;
    // RustFig 0.9 kept names as comment lines.
    doc.take_data_comments();
    doc.assign_ids();
    Ok(doc)
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
mod object_cap_tests {
    use super::*;

    /// RV39: more objects than the cap are refused before reading.
    #[test]
    fn too_many_objects_are_refused() {
        let one = r#"{"type":"text","text":"a"}"#;
        let doc = |n: usize| format!("{{\"objects\":[{}]}}", vec![one; n].join(","));
        assert!(check_object_count(doc(3).as_bytes(), 3).is_ok());
        assert!(check_object_count(doc(4).as_bytes(), 3).is_err());
        // an escaped "type" inside a text is no object
        assert!(check_object_count(br#"{"text":"\"type\" \"type\""}"#, 0).is_ok());
    }
}
