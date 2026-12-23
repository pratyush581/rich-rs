//! Columns — rich's column-flow renderable, in Rust.
//!
//! [`Columns`] flows items into multiple columns, column-first (like rich),
//! with equal-width columns, padding between columns, a fixed column count or
//! auto sizing that fills the available width. Items go through the markup
//! engine; lines truncate at the render width.
//!
//! ```
//! use rich_rs::columns::Columns;
//! let cols = Columns::new(["alpha", "beta", "gamma", "delta", "epsilon"])
//!     .with_column_count(2);
//! let segs = cols.render(80);
//! let joined: String = segs.iter().map(|s| s.text.clone()).collect();
//! assert!(joined.contains("alpha"));
//! assert!(joined.contains("epsilon"));
//! ```

use crate::{
    markup,
    segment::{Segment, display_width, truncate_segments},
};

/// A column-flow renderable: items packed column-first.
#[derive(Clone, Default)]
pub struct Columns {
    items: Vec<String>,
    equal: bool,
    column_count: Option<usize>,
    padding: usize,
}

impl Columns {
    /// Columns holding `items` (markup-supported labels).
    pub fn new(items: impl IntoIterator<Item = impl Into<String>>) -> Self {
        Self {
            items: items.into_iter().map(Into::into).collect(),
            equal: false,
            column_count: None,
            padding: 1,
        }
    }

    /// Append an item (markup-supported).
    pub fn add(&mut self, item: impl Into<String>) {
        self.items.push(item.into());
    }

    /// Make every column as wide as the widest item (rich's `equal`).
    pub fn with_equal(mut self, equal: bool) -> Self {
        self.equal = equal;
        self
    }

    /// Force a column count instead of auto-sizing to `width`.
    pub fn with_column_count(mut self, count: usize) -> Self {
        self.column_count = Some(count.max(1));
        self
    }

    /// Spaces between columns (default 1, like rich's `padding`).
    pub fn with_padding(mut self, padding: usize) -> Self {
        self.padding = padding;
        self
    }

    /// Number of items.
    pub fn len(&self) -> usize {
        self.items.len()
    }

    /// True when there are no items.
    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    /// Render the columns at `width` (truncating lines that overflow).
    pub fn render(&self, width: usize) -> Vec<Segment> {
        if self.items.is_empty() {
            return Vec::new();
        }
        let count = self
            .column_count
            .unwrap_or_else(|| self.auto_column_count(width));
        let count = count.max(1);
        // Column-first assignment: column 0 gets items[0..rows], etc.
        let rows = self.items.len().div_ceil(count);
        let mut columns: Vec<Vec<usize>> = vec![Vec::new(); count];
        for (idx, _) in self.items.iter().enumerate() {
            columns[idx / rows].push(idx);
        }
        // Column widths: equal -> widest item overall; else per-column max.
        let item_width = |i: usize| display_width(&strip_markup(&self.items[i]));
        let global_max = (0..self.items.len()).map(item_width).max().unwrap_or(0);
        let widths: Vec<usize> = columns
            .iter()
            .map(|col| {
                if self.equal {
                    global_max
                } else {
                    col.iter().map(|&i| item_width(i)).max().unwrap_or(0)
                }
            })
            .collect();
        // Render row by row: each cell padded to its column width.
        let mut out = Vec::new();
        for row in 0..rows {
            let mut line: Vec<Segment> = Vec::new();
            for (ci, col) in columns.iter().enumerate() {
                if row >= col.len() {
                    continue;
                }
                let idx = col[row];
                let cell_w = widths[ci];
                let label = &self.items[idx];
                let pad = cell_w.saturating_sub(item_width(idx));
                let mut cell_segs = markup::parse(label);
                if pad > 0 {
                    cell_segs.push(Segment::plain(" ".repeat(pad)));
                }
                if ci + 1 < columns.len() {
                    // Separator before the next column; trailing ones get
                    // trimmed below (only the last column can be short).
                    cell_segs.push(Segment::plain(" ".repeat(self.padding)));
                }
                line.extend(cell_segs);
            }
            // Trim trailing spaces of the row, then newline.
            while line.last().is_some_and(|s| s.text.trim().is_empty()) {
                line.pop();
            }
            line.push(Segment::plain("\n"));
            out.extend(line);
        }
        truncate_segments(&out, width)
    }

    fn auto_column_count(&self, width: usize) -> usize {
        let widest = self
            .items
            .iter()
            .map(|i| display_width(&strip_markup(i)))
            .max()
            .unwrap_or(1)
            .max(1);
        let per_column = widest + self.padding;
        ((width / per_column).max(1)).min(self.items.len())
    }
}

/// Rough visible width of a markup label (tags stripped).
fn strip_markup(label: &str) -> String {
    let mut out = String::new();
    let mut depth = 0usize;
    for ch in label.chars() {
        match ch {
            '[' if depth == 0 => depth = 1,
            ']' if depth == 1 => depth = 0,
            _ if depth == 0 => out.push(ch),
            _ => {}
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(segs: &[Segment]) -> String {
        segs.iter().map(|s| s.text.clone()).collect()
    }

    #[test]
    fn renders_all_items() {
        let cols = Columns::new(["alpha", "beta", "gamma"]);
        let joined = text(&cols.render(80));
        assert!(joined.contains("alpha"));
        assert!(joined.contains("beta"));
        assert!(joined.contains("gamma"));
    }

    #[test]
    fn fixed_column_count_packs_column_first() {
        let cols = Columns::new(["a", "b", "c", "d"]).with_column_count(2);
        // rows = 2; column 0 = [a, c], column 1 = [b, d]
        // Row 0: "a" and "b" side by side.
        let joined = text(&cols.render(80));
        let first_line: String = joined.lines().next().unwrap().to_string();
        assert!(first_line.contains('a'));
        assert!(first_line.contains('c'));
        // Column-first: row 0 = a + c, row 1 = b + d.
        let second_line: String = joined.lines().nth(1).unwrap().to_string();
        assert!(second_line.contains('b'));
        assert!(second_line.contains('d'));
    }

    #[test]
    fn equal_widths_pad_to_widest() {
        let cols = Columns::new(["x", "yyyy"])
            .with_column_count(2)
            .with_equal(true);
        let joined = text(&cols.render(80));
        let first_line: String = joined.lines().next().unwrap().to_string();
        // "x" padded to width 4 before the separator.
        assert!(first_line.starts_with("x   "));
    }

    #[test]
    fn add_appends_items() {
        let mut cols = Columns::new(Vec::<String>::new());
        cols.add("one");
        cols.add("two");
        assert_eq!(cols.len(), 2);
        let joined = text(&cols.render(80));
        assert!(joined.contains("one"));
        assert!(joined.contains("two"));
    }

    #[test]
    fn empty_renders_nothing() {
        let cols = Columns::new(Vec::<String>::new());
        assert!(cols.is_empty());
        assert!(cols.render(80).is_empty());
    }

    #[test]
    fn strip_markup_drops_tags() {
        assert_eq!(strip_markup("[bold]hi[/]"), "hi");
        assert_eq!(strip_markup("plain"), "plain");
    }
}
