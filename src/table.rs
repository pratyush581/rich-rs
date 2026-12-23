//! Table — rich's box-drawing table renderable.
//!
//! A [`Table`] renders header columns and rows inside a rich-style box frame
//! (`┌─┬┐`, `│`, `├┼┤`, `└─┴┘`). Column widths follow the widest header or
//! cell, clamped to the available console width (overflowing cells truncate
//! with `…`). Every cell carries one space of padding on each side; headers
//! render bold, borders and separators render dim.
//!
//! ```
//! use rich_rs::table::Table;
//!
//! let mut table = Table::new();
//! table.add_column("Name").add_column("Age");
//! table.add_row(vec!["Alice", "30"]);
//! let segments = table.render(40);
//! assert!(segments.iter().any(|s| s.text.contains("Alice")));
//! ```

use crate::{
    markup,
    segment::Segment,
    style::{Style, attr},
};

/// Truncation marker for over-wide cells.
const ELLIPSIS: char = '…';

/// A box-drawing table: header columns, rows, and an optional title.
#[derive(Clone, Debug)]
pub struct Table {
    columns: Vec<String>,
    rows: Vec<Vec<String>>,
    title: Option<String>,
    show_header: bool,
}

impl Default for Table {
    fn default() -> Self {
        Self {
            columns: Vec::new(),
            rows: Vec::new(),
            title: None,
            show_header: true,
        }
    }
}

impl Table {
    /// An empty table (the header row shows by default).
    pub fn new() -> Self {
        Self::default()
    }

    /// Add a header column. Chainable.
    pub fn add_column(&mut self, name: impl Into<String>) -> &mut Self {
        self.columns.push(name.into());
        self
    }

    /// Add a row of cell values. Chainable.
    ///
    /// Rows shorter than the column count pad with blanks; extra values
    /// beyond the column count are ignored — exactly like rich.
    pub fn add_row(&mut self, values: impl IntoIterator<Item = impl Into<String>>) -> &mut Self {
        self.rows.push(values.into_iter().map(Into::into).collect());
        self
    }

    /// Set the title, rendered centered above the frame. Chainable.
    pub fn set_title(&mut self, title: impl Into<String>) -> &mut Self {
        self.title = Some(title.into());
        self
    }

    /// Show or hide the header row. Chainable.
    pub fn show_header(&mut self, show: bool) -> &mut Self {
        self.show_header = show;
        self
    }

    /// Render the table at `width` columns into styled segments.
    ///
    /// Headers are bold, borders and separators dim, cells unstyled. Every
    /// line (including the bottom border) ends with its own newline segment.
    pub fn render(&self, width: usize) -> Vec<Segment> {
        let n = self.columns.len();
        let mut segments = Vec::new();
        if n == 0 {
            return segments;
        }
        let widths = self.column_widths(width);
        // Every line carries n+1 vertical bars and 2 spaces of padding per
        // column, so the frame alone costs 3n+1 columns.
        let total = 3 * n + 1 + widths.iter().sum::<usize>();

        let border = dim_style();
        if let Some(title) = &self.title {
            segments.push(Segment::plain(center_line(title, total)));
            segments.push(Segment::plain("\n"));
        }
        segments.push(Segment::styled(
            horizontal_line('┌', '┬', '┐', &widths),
            border.clone(),
        ));
        segments.push(Segment::plain("\n"));
        if self.show_header {
            push_row(
                &mut segments,
                &self.columns,
                &widths,
                &bold_style(),
                &border,
            );
            segments.push(Segment::plain("\n"));
            segments.push(Segment::styled(
                horizontal_line('├', '┼', '┤', &widths),
                border.clone(),
            ));
            segments.push(Segment::plain("\n"));
        }
        for row in &self.rows {
            for (i, w) in widths.iter().enumerate() {
                let cell = row.get(i).map(String::as_str).unwrap_or("");
                push_data_cell(&mut segments, cell, *w, &border);
            }
            segments.push(Segment::styled("│", border.clone()));
            segments.push(Segment::plain("\n"));
        }
        segments.push(Segment::styled(
            horizontal_line('└', '┴', '┘', &widths),
            border,
        ));
        segments.push(Segment::plain("\n"));
        segments
    }

    /// Natural column widths (widest header or cell), clamped to `width`.
    fn column_widths(&self, width: usize) -> Vec<usize> {
        let mut widths: Vec<usize> = self.columns.iter().map(|h| display_width(h)).collect();
        for row in &self.rows {
            for (i, cell) in row.iter().enumerate().take(widths.len()) {
                widths[i] = widths[i].max(visible_width(cell));
            }
        }
        let frame = 3 * widths.len() + 1;
        fit_widths(&widths, width.saturating_sub(frame))
    }
}

/// One table line: `│`, then each cell wrapped in padding, then the final `│`.
fn push_row(
    segments: &mut Vec<Segment>,
    cells: &[String],
    widths: &[usize],
    cell_style: &Style,
    border: &Style,
) {
    for (i, w) in widths.iter().enumerate() {
        segments.push(Segment::styled("│", border.clone()));
        let cell = cells.get(i).map(String::as_str).unwrap_or("");
        segments.push(Segment::styled(
            format!(" {} ", pad_cell(cell, *w)),
            cell_style.clone(),
        ));
    }
    segments.push(Segment::styled("│", border.clone()));
}

/// Char-count display width (full wcwidth grapheme handling is deferred).
fn display_width(text: &str) -> usize {
    text.chars().count()
}

/// Dim style for borders and separators.
fn dim_style() -> Style {
    Style {
        attrs: attr::DIM,
        ..Style::default()
    }
}

/// Bold style for header cells.
fn bold_style() -> Style {
    Style {
        attrs: attr::BOLD,
        ..Style::default()
    }
}

/// One horizontal border line: `left`, `─`×(w+2) per column joined by `mid`,
/// then `right`.
fn horizontal_line(left: char, mid: char, right: char, widths: &[usize]) -> String {
    let mut out = String::new();
    out.push(left);
    for (i, w) in widths.iter().enumerate() {
        if i > 0 {
            out.push(mid);
        }
        out.extend(std::iter::repeat_n('─', *w + 2));
    }
    out.push(right);
    out
}

/// Shrink `widths` — widest column first — until they fit `avail` columns.
fn fit_widths(widths: &[usize], avail: usize) -> Vec<usize> {
    let total: usize = widths.iter().sum();
    if total <= avail {
        return widths.to_vec();
    }
    let mut fitted = widths.to_vec();
    let mut total = total;
    while total > avail {
        let (i, widest) = fitted
            .iter()
            .enumerate()
            .max_by_key(|&(_, w)| w)
            .expect("widths is non-empty");
        if *widest == 0 {
            break;
        }
        fitted[i] -= 1;
        total -= 1;
    }
    fitted
}

/// Pad `cell` to exactly `width` chars, truncating with `…` when too long.
fn pad_cell(cell: &str, width: usize) -> String {
    let chars: Vec<char> = cell.chars().collect();
    let mut out: String;
    if chars.len() > width {
        out = chars.iter().take(width.saturating_sub(1)).collect();
        if width > 0 {
            out.push(ELLIPSIS);
        }
    } else {
        out = chars.iter().collect();
    }
    out.extend(std::iter::repeat_n(
        ' ',
        width.saturating_sub(display_width(&out)),
    ));
    out
}

/// Display width of a markup cell: the visible text, tags removed.
fn visible_width(cell: &str) -> usize {
    markup::parse(cell)
        .iter()
        .map(|s| display_width(&s.text))
        .sum()
}

/// One data cell: `│`, gutter, the cell's markup-parsed segments truncated to
/// the column width (overflow gets rich's `…`), padding, trailing gutter.
fn push_data_cell(segments: &mut Vec<Segment>, cell: &str, w: usize, border: &Style) {
    segments.push(Segment::styled("│", border.clone()));
    segments.push(Segment::plain(" "));
    let parsed = markup::parse(cell);
    let mut used = 0usize;
    for seg in parsed {
        let avail = w.saturating_sub(used);
        if display_width(&seg.text) <= avail {
            used += display_width(&seg.text);
            segments.push(seg);
        } else if avail > 0 {
            let mut truncated: String = seg.text.chars().take(avail - 1).collect();
            truncated.push(ELLIPSIS);
            segments.push(Segment::styled(&truncated, seg.style));
            used = w;
        } else {
            break;
        }
    }
    if used < w {
        segments.push(Segment::plain(" ".repeat(w - used)));
    }
    segments.push(Segment::plain(" "));
}

/// Center `title` within `total` columns, truncating when wider.
fn center_line(title: &str, total: usize) -> String {
    let w = display_width(title);
    if w >= total {
        return pad_cell(title, total);
    }
    let left = (total - w) / 2;
    let right = total - w - left;
    let mut out = String::with_capacity(total);
    out.extend(std::iter::repeat_n(' ', left));
    out.push_str(title);
    out.extend(std::iter::repeat_n(' ', right));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn joined(segments: &[Segment]) -> String {
        segments
            .iter()
            .map(|s| s.text.as_str())
            .collect::<Vec<_>>()
            .join("")
    }

    fn lines(segments: &[Segment]) -> Vec<String> {
        joined(segments).lines().map(str::to_owned).collect()
    }

    fn sample() -> Table {
        let mut table = Table::new();
        table.add_column("Name").add_column("Age");
        table.add_row(vec!["Alice", "30"]).add_row(vec!["Bob", "9"]);
        table
    }

    #[test]
    fn renders_rich_style_frame() {
        let out = lines(&sample().render(40));
        assert_eq!(
            out,
            vec![
                "┌───────┬─────┐",
                "│ Name  │ Age │",
                "├───────┼─────┤",
                "│ Alice │ 30  │",
                "│ Bob   │ 9   │",
                "└───────┴─────┘",
            ]
        );
    }

    #[test]
    fn header_is_bold_and_borders_dim() {
        let segments = sample().render(40);
        let header = segments
            .iter()
            .find(|s| s.text.contains("Name"))
            .expect("header segment");
        assert_ne!(header.style.attrs & attr::BOLD, 0);
        let border = segments
            .iter()
            .find(|s| s.text.starts_with('┌'))
            .expect("border segment");
        assert_ne!(border.style.attrs & attr::DIM, 0);
        let cell = segments
            .iter()
            .find(|s| s.text.contains("Alice"))
            .expect("cell segment");
        assert_eq!(cell.style, Style::default());
    }

    #[test]
    fn narrow_width_truncates_with_ellipsis() {
        let segments = sample().render(12);
        let out = joined(&segments);
        assert!(out.contains('…'));
        for line in out.lines() {
            assert!(display_width(line) <= 12, "line too wide: {line:?}");
        }
    }

    #[test]
    fn natural_widths_are_not_truncated_when_they_fit() {
        let out = joined(&sample().render(80));
        assert!(!out.contains('…'));
    }

    #[test]
    fn title_is_centered_above_the_frame() {
        let mut table = sample();
        table.set_title("T");
        let out = lines(&table.render(40));
        // Table total width is 15; "T" centers with 7 spaces each side.
        assert_eq!(out[0], "       T       ");
        assert!(out[1].starts_with('┌'));
    }

    #[test]
    fn header_can_be_hidden() {
        let mut table = sample();
        table.show_header(false);
        let out = lines(&table.render(40));
        assert_eq!(out.len(), 4); // top border, 2 rows, bottom border
        assert!(!out.join("\n").contains("Name"));
    }

    #[test]
    fn empty_table_renders_nothing() {
        assert!(Table::new().render(80).is_empty());
    }

    #[test]
    fn short_rows_pad_and_extra_values_are_ignored() {
        let mut table = Table::new();
        table.add_column("A").add_column("B");
        table.add_row(vec!["x"]); // short row
        table.add_row(vec!["y", "z", "w"]); // extra value
        let out = lines(&table.render(40));
        assert!(out.contains(&"│ x │   │".to_string()));
        assert!(out.contains(&"│ y │ z │".to_string()));
    }

    #[test]
    fn fit_widths_shrinks_widest_first() {
        assert_eq!(fit_widths(&[10, 2], 5), vec![3, 2]);
        assert_eq!(fit_widths(&[2, 2], 10), vec![2, 2]);
        assert_eq!(fit_widths(&[0], 0), vec![0]);
    }

    #[test]
    fn pad_cell_pads_and_truncates() {
        assert_eq!(pad_cell("hi", 5), "hi   ");
        assert_eq!(pad_cell("hello", 3), "he…");
        assert_eq!(pad_cell("x", 0), "");
        assert_eq!(pad_cell("", 2), "  ");
    }

    #[test]
    fn center_line_centers_and_truncates() {
        assert_eq!(center_line("ab", 6), "  ab  ");
        assert_eq!(center_line("abcdef", 3), "ab…");
    }
}
