//! What an object carries beyond its kind and attributes (V3, decided
//! 2026-12-26, `docs/redesign/extras.md`): its name, the named style it
//! follows, and content of a newer Fig 4 file this version does not know
//! (`docs/fig4.md` section 12), kept and written back unchanged.

use serde::{Deserialize, Serialize};

/// The prefix of the comment line that keeps an object's name in Fig 3.2.
pub const NAME_COMMENT: &str = "rustfig-name:";

/// The longest object name.
pub const MAX_NAME_CHARS: usize = 100;

/// Most levels of nested unknown nodes kept, as the reader's nesting limit.
pub const MAX_RAW_DEPTH: usize = 256;

/// The comment line (without the `# `) for a name.
pub fn name_comment(name: &str) -> String {
    format!("{NAME_COMMENT} {name}")
}

/// The name a comment line gives, if it is a name line with a name.
pub fn parse_name_comment(line: &str) -> Option<&str> {
    line.strip_prefix(NAME_COMMENT).map(str::trim).filter(|n| !n.is_empty())
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Extras {
    /// The object's name (Fig 4 `name`; Fig 3.2: a `rustfig-name:` comment).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// The named style the object follows (Fig 4 `style`, V19).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub style: Option<String>,
    /// Properties and child nodes a newer 4.x wrote that this version does
    /// not know.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub unknown: Vec<RawNode>,
    /// What defines the object when it draws an annotation (V16: a mark,
    /// brace or axes; Fig 4 writes the definition).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub annotation: Option<crate::annotation::Annotation>,
    /// The top-level object this one labels (V16, Text's middle button;
    /// Fig 4 `to=`): it keeps its place beside that object when the object
    /// moves or changes, and turns into a plain object when it is deleted.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label_of: Option<crate::ObjectId>,
}

impl Extras {
    pub fn is_empty(&self) -> bool {
        self.name.is_none()
            && self.style.is_none()
            && self.unknown.is_empty()
            && self.annotation.is_none()
            && self.label_of.is_none()
    }
}

/// A format-neutral copy of a file node the reader did not know: its
/// name, arguments, properties and children, as text (the model does not
/// depend on the KDL crate).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct RawNode {
    pub name: String,
    pub args: Vec<String>,
    pub props: Vec<(String, String)>,
    pub children: Vec<RawNode>,
}

impl RawNode {
    /// The number of nodes in the tree, or `None` when it nests deeper
    /// than `max_depth` (the reader refuses such a file). Iterative: a
    /// hostile tree cannot overflow the stack.
    pub fn count(&self, max_depth: usize) -> Option<usize> {
        let mut n = 0usize;
        let mut stack = vec![(self, 1usize)];
        while let Some((node, depth)) = stack.pop() {
            if depth > max_depth {
                return None;
            }
            n = n.saturating_add(1);
            stack.extend(node.children.iter().map(|c| (c, depth + 1)));
        }
        Some(n)
    }
}

impl crate::Document {
    /// [`crate::Object::take_data_comments`] for every object, members of
    /// compounds too (documents read from formats that kept names as
    /// comments). Iterative over the nesting.
    pub fn take_data_comments(&mut self) {
        fn fix(o: &mut crate::Object) {
            let taken = std::mem::replace(o, crate::Object::new(crate::ObjectKind::Compound(Default::default())));
            *o = taken.take_data_comments();
        }
        let mut stack: Vec<&mut crate::Object> = self.objects.iter_mut().map(std::sync::Arc::make_mut).collect();
        while let Some(o) = stack.pop() {
            fix(o);
            if let crate::ObjectKind::Compound(c) = &mut o.kind {
                stack.extend(c.objects.iter_mut());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Object, ObjectKind, PolyKind, Polyline, Style};
    use rustfig_geom::Point;

    #[test]
    fn names_move_between_comments_and_extras() {
        let mut o = Object::new(ObjectKind::Polyline(Polyline::new(
            PolyKind::Polyline,
            Style::default(),
            vec![Point::new(0.0, 0.0), Point::new(10.0, 0.0)],
        )));
        o.comments = vec!["note".into(), "rustfig-name: pump".into(), "rustfig-name: old".into()];
        let o = o.take_data_comments();
        assert_eq!(o.name(), Some("pump"));
        assert_eq!(o.comments, vec!["note".to_string()]);
        assert_eq!(
            crate::comments_for_file(&o),
            vec!["rustfig-name: pump".to_string(), "note".to_string()]
        );
        let mut o = o;
        o.set_name(Some("  ".into()));
        assert!(o.extras.is_none(), "an empty name leaves no extras");
    }

    #[test]
    fn deep_raw_trees_are_measured_without_recursion() {
        let mut t = RawNode::default();
        for _ in 0..10_000 {
            t = RawNode {
                name: "n".into(),
                children: vec![t],
                ..RawNode::default()
            };
        }
        assert_eq!(t.count(MAX_RAW_DEPTH), None);
        assert_eq!(t.count(20_000), Some(10_001));
        // (Dropping a deep tree recurses: the reader refuses it before
        // building it. Leak it here so the test checks only `count`.)
        std::mem::forget(t);
    }
}
