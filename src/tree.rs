//! Tree — rich's tree renderable, in Rust.
//!
//! [`Tree`] renders a root label with children connected by rich's guide
//! characters (`├──`, `└──`, `│`), or the ASCII fallback (`` |-- ``, `` `-- ``,
//! `|`). Labels go through the markup engine; guides render dim. Nested
//! subtrees indent under their parent's guide.
//!
//! ```
//! use rich_rs::tree::Tree;
//! let mut tree = Tree::new("root");
//! tree.add("child a");
//! let mut sub = Tree::new("sub");
//! sub.add("grandchild");
//! tree.add_tree(sub);
//! let segs = tree.render(80);
//! assert!(segs.iter().any(|s| s.text.contains("child a")));
//! assert!(segs.iter().any(|s| s.text.contains("grandchild")));
//! ```

use crate::{
    markup,
    segment::{Segment, truncate_segments},
    style::Style,
};

/// Guide character set: rich's unicode default or the ASCII fallback.
#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub enum Guide {
    /// `├──`, `└──`, `│` (rich's default).
    #[default]
    Unicode,
    /// `` |-- ``, `` `-- ``, `| ` (rich's `ascii_only` fallback).
    Ascii,
}

impl Guide {
    fn branch(self, last: bool) -> &'static str {
        match (self, last) {
            (Guide::Unicode, false) => "├── ",
            (Guide::Unicode, true) => "└── ",
            (Guide::Ascii, false) => "|-- ",
            (Guide::Ascii, true) => "`-- ",
        }
    }

    fn continuation(self) -> &'static str {
        match self {
            Guide::Unicode => "│   ",
            Guide::Ascii => "|   ",
        }
    }

    fn blank(self) -> &'static str {
        match self {
            Guide::Unicode => "    ",
            Guide::Ascii => "    ",
        }
    }
}

/// A tree renderable: a root label plus children, recursively.
#[derive(Clone, Default)]
pub struct Tree {
    label: String,
    guide: Guide,
    children: Vec<Tree>,
}

impl Tree {
    /// A tree rooted at `label` (markup-supported).
    pub fn new(label: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            guide: Guide::Unicode,
            children: Vec::new(),
        }
    }

    /// Use ASCII guides instead of the unicode ones (rich's `ascii_only`).
    pub fn with_ascii_guide(mut self, ascii: bool) -> Self {
        self.guide = if ascii { Guide::Ascii } else { Guide::Unicode };
        self
    }

    /// Add a child labelled `label`; returns the new child for chaining.
    pub fn add(&mut self, label: impl Into<String>) -> &mut Tree {
        self.children.push(Tree::new(label));
        self.children.last_mut().expect("just pushed")
    }

    /// Add a pre-built subtree as a child; returns it for chaining.
    pub fn add_tree(&mut self, tree: Tree) -> &mut Tree {
        self.children.push(tree);
        self.children.last_mut().expect("just pushed")
    }

    /// Number of children.
    pub fn len(&self) -> usize {
        self.children.len()
    }

    /// True when the tree has no children.
    pub fn is_empty(&self) -> bool {
        self.children.is_empty()
    }

    /// Render the tree at `width` columns.
    pub fn render(&self, width: usize) -> Vec<Segment> {
        let mut out = Vec::new();
        // Root line: the label with no guide prefix.
        out.extend(markup::parse(&self.label));
        out.push(Segment::plain("\n"));
        for child in &self.children {
            child.render_child(&mut out, "", last_of(&self.children, child), self.guide);
        }
        truncate_segments(&out, width)
    }

    fn render_child(&self, out: &mut Vec<Segment>, prefix: &str, last: bool, guide: Guide) {
        // The connector line: inherited prefix + this level's branch, dim.
        let dim = Style::parse("dim").unwrap_or_default();
        let connector = format!("{prefix}{}", guide.branch(last));
        out.push(Segment::styled(connector, dim));
        out.extend(markup::parse(&self.label));
        out.push(Segment::plain("\n"));
        // Children indent under our continuation (or blank when we are last).
        let child_prefix = format!(
            "{prefix}{}",
            if last {
                guide.blank()
            } else {
                guide.continuation()
            }
        );
        for child in &self.children {
            child.render_child(out, &child_prefix, last_of(&self.children, child), guide);
        }
    }
}

fn last_of(children: &[Tree], child: &Tree) -> bool {
    children.len() == 1 || std::ptr::eq(children.last().expect("non-empty"), child)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(segs: &[Segment]) -> String {
        segs.iter().map(|s| s.text.clone()).collect()
    }

    #[test]
    fn root_renders_without_guide() {
        let tree = Tree::new("root");
        let segs = tree.render(80);
        let joined = text(&segs);
        assert!(joined.contains("root"));
        assert!(!joined.contains("├"));
    }

    #[test]
    fn children_use_branch_guides() {
        let mut tree = Tree::new("root");
        tree.add("first");
        tree.add("second");
        let joined = text(&tree.render(80));
        assert!(joined.contains("├── first"));
        assert!(joined.contains("└── second"));
    }

    #[test]
    fn ascii_guide_fallback() {
        let mut tree = Tree::new("root").with_ascii_guide(true);
        tree.add("first");
        tree.add("second");
        let joined = text(&tree.render(80));
        assert!(joined.contains("|-- first"));
        assert!(joined.contains("`-- second"));
    }

    #[test]
    fn nested_subtrees_indent_under_continuation() {
        let mut tree = Tree::new("root");
        tree.add("first");
        let sub = tree.add("sub");
        sub.add("deep");
        tree.add("third"); // make "sub" a middle child
        let joined = text(&tree.render(80));
        // "sub" is middle -> its child indents under the │ continuation.
        assert!(joined.contains("│   └── deep") || joined.contains("│   ├── deep"));
        assert!(joined.contains("├── sub"));
    }

    #[test]
    fn last_child_continuation_is_blank() {
        let mut tree = Tree::new("root");
        tree.add("only");
        let sub = tree.add("sub"); // last -> blank continuation under it
        sub.add("deep");
        let joined = text(&tree.render(80));
        assert!(
            joined.contains("    └── deep")
                || joined.contains("    ├── deep")
                || joined.contains("    `-- deep")
        );
    }

    #[test]
    fn markup_in_labels() {
        let mut tree = Tree::new("root");
        tree.add("[bold]fat[/] child");
        let segs = tree.render(80);
        assert!(
            segs.iter()
                .any(|s| s.style != Style::default() && s.text.contains("fat"))
        );
    }

    #[test]
    fn len_and_is_empty() {
        let mut tree = Tree::new("root");
        assert!(tree.is_empty());
        tree.add("a");
        assert_eq!(tree.len(), 1);
        assert!(!tree.is_empty());
    }
}
