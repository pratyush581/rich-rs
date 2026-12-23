//! Markdown — comrak parses, the engine renders.
//!
//! [`parse`] turns a markdown document into styled [`Segment`]s, mirroring
//! rich's `Markdown` renderable (rich 15's `default_styles.py`):
//!
//! - **headings** — bold + underline for every level, plus a per-level
//!   foreground (h2 magenta, h3 blue, h4 cyan, h5/h6 dim)
//! - `**strong**` bold, `*em*` italic, `~~strike~~` strikethrough
//! - **inline code** — bold cyan on black (rich's `markdown.code`)
//! - **fenced code** — syntax-highlighted via [`crate::syntax`] when the
//!   fence language is known, dim otherwise
//! - **lists** — rich-style markers: `• ` bold bullets, cyan right-aligned
//!   numbers, task-list checkboxes, nested items indented under their parent
//! - **blockquotes** — a `┃` prefix with dim content (rich uses `▌` +
//!   magenta; same structure, rich-rs's own glyph)
//! - **links** — OSC-8 hyperlink with blue underline (rich's
//!   `markdown.link_url`)
//! - **thematic breaks** — a dim rule
//! - **GFM tables** — AST rows become a [`table::Table`], rendered with its
//!   frame
//!
//! Paragraphs wrap at `width` columns (character count, like the table
//! module — full `wcwidth` is deferred). Every block ends with its own
//! newline segment; top-level blocks are separated by a blank line, exactly
//! like rich's `Markdown` output. HTML blocks and footnotes are skipped.

use comrak::nodes::{ListType, Node, NodeList, NodeValue};
use comrak::{Arena, Options, parse_document};

use crate::segment::Segment;
use crate::style::{BasicColor, Color, Style, attr};
use crate::{syntax, table};

/// Parse `markdown` into styled segments wrapped at `width` columns.
pub fn parse(markdown: &str, width: usize) -> Vec<Segment> {
    let arena = Arena::new();
    let mut options = Options::default();
    options.extension.strikethrough = true;
    options.extension.table = true;
    options.extension.autolink = true;
    options.extension.tasklist = true;
    let root = parse_document(&arena, markdown, &options);
    let mut out = Vec::new();
    render_blocks(root, width, &mut out, true);
    out
}

/// Render every block child of `container` into `out`. With `spaced`, blocks
/// are separated by a blank line (rich's `Markdown` does this at the top
/// level); list items pass `false` so their blocks stay tight.
fn render_blocks(container: Node, width: usize, out: &mut Vec<Segment>, spaced: bool) {
    let mut pending_break = false;
    for child in container.children() {
        let before = out.len();
        if pending_break && spaced {
            out.push(Segment::plain("\n"));
        }
        render_block(child, width, out, spaced);
        if out.len() > before {
            pending_break = true;
            push_newline(out);
        } else {
            // Nothing rendered (e.g. an HTML block): drop the separator.
            out.truncate(before);
        }
    }
}

/// Ensure `out` ends with a newline segment.
fn push_newline(out: &mut Vec<Segment>) {
    if !out.last().is_some_and(|s| s.text.ends_with('\n')) {
        out.push(Segment::plain("\n"));
    }
}

/// Append `text` with `style`, merging into the previous segment when the
/// style matches.
fn push_seg(out: &mut Vec<Segment>, text: &str, style: &Style) {
    if text.is_empty() {
        return;
    }
    match out.last_mut() {
        Some(last) if last.style == *style => last.text.push_str(text),
        _ => out.push(Segment::styled(text, style.clone())),
    }
}

/// Render one block node into `out`.
fn render_block(node: Node, width: usize, out: &mut Vec<Segment>, spaced: bool) {
    match &node.data().value {
        NodeValue::Paragraph => {
            let mut segs = Vec::new();
            render_inlines(node, &Style::default(), &mut segs);
            out.append(&mut wrap_lines(&segs, width));
        }
        NodeValue::Heading(heading) => {
            let style = heading_style(heading.level);
            let mut segs = Vec::new();
            render_inlines(node, &style, &mut segs);
            out.append(&mut wrap_lines(&segs, width));
        }
        NodeValue::CodeBlock(code) => {
            let language = code.info.split_whitespace().next().unwrap_or("");
            let text = code.literal.as_str();
            if !language.is_empty() && syntax::knows(language) {
                out.append(&mut syntax::highlight(text, language));
            } else {
                dim_lines(text, out);
            }
        }
        NodeValue::BlockQuote
        | NodeValue::MultilineBlockQuote(_)
        | NodeValue::Alert(_)
        | NodeValue::Callout(_) => {
            let inner = width.saturating_sub(2);
            let mut segs = Vec::new();
            render_blocks(node, inner, &mut segs, spaced);
            quote_lines(&segs, out);
        }
        NodeValue::List(list) => render_list(node, list, width, out),
        NodeValue::ThematicBreak => {
            let style = dim_style();
            out.push(Segment::styled("-".repeat(width.max(1)), style));
        }
        NodeValue::Table(_) => render_markdown_table(node, width, out),
        _ => {}
    }
}

/// Render inline children of `node`, accumulating onto `out` with `style`
/// building up through emphasis, links, and code spans.
fn render_inlines(node: Node, style: &Style, out: &mut Vec<Segment>) {
    for child in node.children() {
        match &child.data().value {
            NodeValue::Text(text) => push_seg(out, text, style),
            NodeValue::Code(code) => {
                let merged = style.merge_with(&inline_code_style());
                push_seg(out, &code.literal, &merged);
            }
            NodeValue::Emph => {
                let merged = style.merge_with(&emph_style());
                render_inlines(child, &merged, out);
            }
            NodeValue::Strong => {
                let merged = style.merge_with(&strong_style());
                render_inlines(child, &merged, out);
            }
            NodeValue::Strikethrough => {
                let merged = style.merge_with(&strike_style());
                render_inlines(child, &merged, out);
            }
            NodeValue::Link(link) => {
                let merged = style.merge_with(&link_style(&link.url));
                render_inlines(child, &merged, out);
            }
            NodeValue::Image(link) => {
                // The alt text lives in the image's inline children.
                let mut alt = Vec::new();
                render_inlines(child, &Style::default(), &mut alt);
                let alt_text: String = alt.iter().map(|s| s.text.as_str()).collect();
                let label = if alt_text.is_empty() {
                    link.url.rsplit('/').next().unwrap_or("").to_string()
                } else {
                    alt_text
                };
                let merged = style.merge_with(&link_style(&link.url));
                push_seg(out, &format!("🌆 {label}"), &merged);
            }
            NodeValue::SoftBreak => push_seg(out, " ", style),
            NodeValue::LineBreak => push_seg(out, "\n", style),
            NodeValue::HtmlInline(html) => push_seg(out, html, style),
            _ => render_inlines(child, style, out),
        }
    }
}

/// Bold cyan on black — rich's `markdown.code`.
fn inline_code_style() -> Style {
    Style::parse("bold cyan on black").unwrap()
}

/// Italic — rich's `markdown.em`.
fn emph_style() -> Style {
    Style {
        attrs: attr::ITALIC,
        ..Style::default()
    }
}

/// Bold — rich's `markdown.strong`.
fn strong_style() -> Style {
    Style {
        attrs: attr::BOLD,
        ..Style::default()
    }
}

/// Strikethrough — rich's `markdown.s`.
fn strike_style() -> Style {
    Style {
        attrs: attr::STRIKETHROUGH,
        ..Style::default()
    }
}

/// Blue underline + OSC-8 — rich renders links with `markdown.link_url`.
fn link_style(url: &str) -> Style {
    let mut style = Style::parse("blue underline").unwrap();
    style.link = Some(url.to_string());
    style
}

/// Dim — blockquotes, thematic breaks, and unknown-language code.
fn dim_style() -> Style {
    Style {
        attrs: attr::DIM,
        ..Style::default()
    }
}

/// Heading style per level: bold + underline for all, plus a level color.
fn heading_style(level: u8) -> Style {
    let mut style = Style {
        attrs: attr::BOLD | attr::UNDERLINE,
        ..Style::default()
    };
    match level {
        2 => style.fg = Some(Color::Named(BasicColor::Magenta)),
        3 => style.fg = Some(Color::Named(BasicColor::Blue)),
        4 => style.fg = Some(Color::Named(BasicColor::Cyan)),
        5 | 6 => style.attrs |= attr::DIM,
        _ => {}
    }
    style
}

/// Prefix every line of `segs` with a dim `┃ ` (blockquote rendering).
fn quote_lines(segs: &[Segment], out: &mut Vec<Segment>) {
    let style = dim_style();
    for line in split_lines(segs) {
        push_seg(out, "┃ ", &style);
        for seg in &line {
            let merged = seg.style.merge_with(&style);
            push_seg(out, &seg.text, &merged);
        }
        let tail = line
            .last()
            .map(|s| s.style.clone())
            .unwrap_or_else(dim_style);
        push_seg(out, "\n", &tail);
    }
}

/// Split segments into lines at every `\n`; the trailing empty line a final
/// newline produces is dropped.
fn split_lines(segs: &[Segment]) -> Vec<Vec<Segment>> {
    let mut lines: Vec<Vec<Segment>> = vec![Vec::new()];
    for seg in segs {
        let mut first = true;
        for part in seg.text.split('\n') {
            if !first {
                lines.push(Vec::new());
            }
            first = false;
            if !part.is_empty() {
                lines
                    .last_mut()
                    .unwrap()
                    .push(Segment::styled(part, seg.style.clone()));
            }
        }
    }
    if lines.len() > 1 && lines.last().is_some_and(Vec::is_empty) {
        lines.pop();
    }
    lines
}

/// Render a list: rich-style markers (`• ` bold, numbers cyan), task-list
/// checkboxes, and continuation indents. Nested lists render inside their
/// parent item, so they inherit the parent's indent.
fn render_list(node: Node, list: &NodeList, width: usize, out: &mut Vec<Segment>) {
    let items: Vec<Node> = node.children().collect();
    let ordered = matches!(list.list_type, ListType::Ordered);
    let bullet = strong_style(); // rich's item.bullet is bold
    let number = Style {
        fg: Some(Color::Named(BasicColor::Cyan)),
        ..Style::default()
    };
    let last = list.start.saturating_add(items.len().saturating_sub(1));
    let number_width = if ordered {
        last.to_string().len() + 2
    } else {
        3
    };

    for (index, item) in items.iter().enumerate() {
        // Loose lists get a blank line between items (rich does too).
        if !list.tight && index > 0 {
            out.push(Segment::plain("\n"));
        }
        let (marker, marker_style): (String, Style) = match &item.data().value {
            NodeValue::TaskItem(task) => {
                let checkbox = if task.symbol.is_some() { '☑' } else { '☐' };
                (format!("{checkbox} "), Style::default())
            }
            _ if ordered => {
                let n = list.start + index;
                let pad = number_width - 1;
                (format!("{n:>pad$} "), number.clone())
            }
            _ => (" • ".to_string(), bullet.clone()),
        };
        let marker_width = marker.chars().count();
        let pad = " ".repeat(marker_width);
        let inner = width.saturating_sub(marker_width);
        let mut segs = Vec::new();
        render_blocks(item, inner, &mut segs, false);
        for (row, line) in split_lines(&segs).iter().enumerate() {
            let pre = if row == 0 { &marker } else { &pad };
            push_seg(out, pre, &marker_style);
            for seg in line {
                push_seg(out, &seg.text, &seg.style);
            }
            let tail = line.last().map(|s| s.style.clone()).unwrap_or_default();
            push_seg(out, "\n", &tail);
        }
    }
}

/// Flatten inline nodes to plain text (table cells carry no styling).
fn flatten_inlines(node: Node) -> String {
    let mut text = String::new();
    for child in node.children() {
        match &child.data().value {
            NodeValue::Text(value) => text.push_str(value),
            NodeValue::Code(code) => text.push_str(&code.literal),
            NodeValue::SoftBreak | NodeValue::LineBreak => text.push(' '),
            NodeValue::HtmlInline(_) => {}
            _ => {
                let inner = flatten_inlines(child);
                text.push_str(&inner);
            }
        }
    }
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Build a [`table::Table`] from the AST's table rows and render it.
fn render_markdown_table(node: Node, width: usize, out: &mut Vec<Segment>) {
    let mut table = table::Table::new();
    let mut headers: Vec<String> = Vec::new();
    let mut body_rows = 0;
    for row in node.children() {
        let is_header = match &row.data().value {
            NodeValue::TableRow(header) => *header,
            _ => continue,
        };
        let cells: Vec<String> = row
            .children()
            .filter_map(|cell| match &cell.data().value {
                NodeValue::TableCell => Some(flatten_inlines(cell)),
                _ => None,
            })
            .collect();
        if is_header {
            headers = cells;
        } else if !cells.is_empty() {
            table.add_row(cells);
            body_rows += 1;
        }
    }
    if headers.is_empty() && body_rows == 0 {
        return;
    }
    for header in &headers {
        table.add_column(header.as_str());
    }
    out.append(&mut table.render(width));
}

/// Dim every line of an unhighlighted code block.
fn dim_lines(code: &str, out: &mut Vec<Segment>) {
    let style = dim_style();
    for line in code.split_inclusive('\n') {
        push_seg(out, line, &style);
    }
}

/// One wrapping token: a styled word, or a forced line break.
enum Tok<'a> {
    Word(&'a str, &'a Style),
    /// A run of original whitespace between words; runs containing `\n`
    /// become `Break` instead.
    Space(&'a str),
    Break,
}

/// Split segments into words and forced breaks. Whitespace runs separate
/// words; a run containing `\n` forces a break (hard breaks and softbreaks
/// both survive as breaks).
fn tokenize<'a>(segs: &'a [Segment]) -> Vec<Tok<'a>> {
    let mut toks = Vec::new();
    for seg in segs {
        let mut rest = seg.text.as_str();
        loop {
            let cut = rest.find(|c: char| c.is_whitespace()).unwrap_or(rest.len());
            let (word, after) = rest.split_at(cut);
            if !word.is_empty() {
                toks.push(Tok::Word(word, &seg.style));
            }
            if after.is_empty() {
                break;
            }
            let ws = after.trim_start_matches(|c: char| c.is_whitespace());
            let run = &after[..after.len() - ws.len()];
            if run.contains('\n') {
                toks.push(Tok::Break);
            } else {
                // Keep the original spacing: a word glued to the next one
                // (e.g. a link followed by ",") must not gain a separator.
                toks.push(Tok::Space(run));
            }
            rest = ws;
        }
    }
    toks
}

/// Word-wrap segments at `width` columns; every emitted line ends with its
/// own newline segment. Words longer than `width` are hard-split.
fn wrap_lines(segs: &[Segment], width: usize) -> Vec<Segment> {
    let width = width.max(1);
    let toks = tokenize(segs);
    let mut out: Vec<Segment> = Vec::new();
    let mut line: Vec<Segment> = Vec::new();
    let mut used = 0usize;
    let mut pending: &str = "";
    for tok in &toks {
        let (word, style) = match tok {
            Tok::Space(run) => {
                pending = run;
                continue;
            }
            Tok::Break => {
                flush_line(&mut line, &mut out, &mut used);
                pending = "";
                continue;
            }
            Tok::Word(word, style) => (word, style),
        };
        let word_width = word.chars().count();
        if word_width > width {
            if used > 0 {
                flush_line(&mut line, &mut out, &mut used);
            }
            let chars: Vec<char> = word.chars().collect();
            let mut i = 0;
            while i < chars.len() {
                let end = (i + width).min(chars.len());
                let chunk: String = chars[i..end].iter().collect();
                push_seg(&mut line, &chunk, style);
                used += end - i;
                if end < chars.len() {
                    flush_line(&mut line, &mut out, &mut used);
                }
                i = end;
            }
            pending = "";
            continue;
        }
        let pending_width = pending.chars().count();
        if used > 0 && used + pending_width + word_width > width {
            flush_line(&mut line, &mut out, &mut used);
        }
        if used > 0 {
            // The separator carries the *next* word's style, so same-style
            // words stay one run (rich keeps the space inside `a link`).
            push_seg(&mut line, pending, style);
            used += pending_width;
        }
        push_seg(&mut line, word, style);
        used += word_width;
        pending = "";
    }
    flush_line(&mut line, &mut out, &mut used);
    out
}

/// End the current line: append it plus a newline segment, reset the ruler.
fn flush_line(line: &mut Vec<Segment>, out: &mut Vec<Segment>, used: &mut usize) {
    if line.is_empty() {
        *used = 0;
        return;
    }
    out.append(line);
    *used = 0;
    out.push(Segment::plain("\n"));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::console::render;

    fn ansi(markdown: &str, width: usize) -> String {
        render(&parse(markdown, width))
    }

    fn plain(markdown: &str, width: usize) -> String {
        strip_ansi(&ansi(markdown, width))
    }

    /// Remove SGR and OSC-8 escapes so tests can assert on text and widths.
    fn strip_ansi(s: &str) -> String {
        let mut out = String::new();
        let mut chars = s.chars().peekable();
        while let Some(c) = chars.next() {
            if c != '\x1b' {
                out.push(c);
                continue;
            }
            match chars.peek() {
                Some(']') => {
                    chars.next();
                    while let Some(c2) = chars.next() {
                        if c2 == '\x1b' {
                            chars.next();
                            break;
                        }
                    }
                }
                Some('[') => {
                    chars.next();
                    for c2 in chars.by_ref() {
                        if c2.is_ascii_alphabetic() {
                            break;
                        }
                    }
                }
                _ => {
                    chars.next();
                }
            }
        }
        out
    }

    #[test]
    fn heading_is_bold_underlined() {
        let out = ansi("# Title", 40);
        assert!(out.contains("Title"));
        assert!(out.contains("\x1b[1;4m"));
    }

    #[test]
    fn heading_levels_differ() {
        let h1 = ansi("# A", 40);
        let h2 = ansi("## B", 40);
        assert_ne!(h1, h2);
        assert!(h2.contains("\x1b[1;4;35m"));
    }

    #[test]
    fn emphasis_styles() {
        let out = ansi("**b** *i* ~~s~~", 40);
        assert!(out.contains("\x1b[1m")); // bold
        assert!(out.contains("\x1b[3m")); // italic
        assert!(out.contains("\x1b[9m")); // strike
        let p = strip_ansi(&out);
        assert!(p.contains('b') && p.contains('i') && p.contains('s'));
    }

    #[test]
    fn inline_code_is_bold_cyan_on_black() {
        let out = ansi("use `code` here", 40);
        assert!(out.contains("\x1b[1;36;40m"));
        assert!(out.contains("code"));
    }

    #[test]
    fn fenced_code_known_language_highlights() {
        let out = ansi("```python\nprint(1)\n```", 40);
        assert!(out.contains("print"));
        assert!(out.contains("48;2;")); // theme background
    }

    #[test]
    fn fenced_code_unknown_language_is_dim() {
        let out = ansi("```klingon\nqapla\n```", 40);
        assert!(out.contains("\x1b[2m"));
        assert!(out.contains("qapla"));
    }

    #[test]
    fn bullet_list_renders_markers() {
        let out = ansi("- one\n- two", 40);
        assert!(out.contains("\x1b[1m • \x1b[0m"));
        assert!(plain("- one\n- two", 40).contains("• one"));
    }

    #[test]
    fn ordered_list_numbers_are_cyan() {
        let out = ansi("1. first\n2. second", 40);
        assert!(out.contains("\x1b[36m 1 \x1b[0m"));
        assert!(out.contains("\x1b[36m 2 \x1b[0m"));
    }

    #[test]
    fn nested_list_indents() {
        let p = plain("- outer\n  - inner\n", 40);
        assert!(p.contains("outer"));
        assert!(
            p.lines()
                .any(|l| l.starts_with("   ") && l.contains("inner")),
            "expected indented nested item, got {p:?}"
        );
    }

    #[test]
    fn task_list_renders_checkboxes() {
        let p = plain("- [x] done\n- [ ] todo\n", 40);
        assert!(p.contains("☑ done"));
        assert!(p.contains("☐ todo"));
    }

    #[test]
    fn blockquote_prefixes_and_dims() {
        let out = ansi("> a quote", 40);
        assert!(out.contains("\x1b[2m┃ a quote"));
    }

    #[test]
    fn link_renders_osc8() {
        let out = ansi("[a link](https://example.com)", 40);
        assert!(out.contains("\x1b]8;;https://example.com\x1b\\"));
        assert!(out.contains("\x1b[4;34ma link"));
    }

    #[test]
    fn autolink_bare_url() {
        let out = ansi("see https://example.com now", 40);
        assert!(out.contains("\x1b]8;;https://example.com"));
    }

    #[test]
    fn image_renders_alt_with_link() {
        let out = ansi("![the alt](https://x.com/y.png)", 40);
        assert!(out.contains("🌆 the alt"));
        assert!(out.contains("\x1b]8;;https://x.com/y.png"));
    }

    #[test]
    fn thematic_break_is_dim_rule() {
        let out = ansi("---", 40);
        assert!(out.contains("\x1b[2m"));
        assert!(plain("---", 40).contains(&"-".repeat(40)));
    }

    #[test]
    fn markdown_table_uses_table_frame() {
        let text = "| a | b |\n|---|---|\n| 1 | 2 |\n";
        let out = ansi(text, 40);
        let p = strip_ansi(&out);
        assert!(p.contains('┌'));
        assert!(p.contains('a'));
        assert!(p.contains('1'));
    }

    #[test]
    fn paragraphs_wrap_at_width() {
        let text = "word ".repeat(30);
        let p = plain(&text, 20);
        let lines: Vec<&str> = p.lines().collect();
        assert!(lines.len() > 1);
        for line in &lines {
            assert!(line.chars().count() <= 20, "line too long: {line:?}");
        }
    }

    #[test]
    fn long_word_hard_splits() {
        let p = plain("supercalifragilisticexpialidociousx", 10);
        let lines: Vec<&str> = p.lines().collect();
        assert!(lines.len() >= 4);
        assert!(lines.iter().all(|l| l.chars().count() <= 10));
    }

    #[test]
    fn soft_break_joins_with_space() {
        let p = plain("Soft\nbreak here.", 40);
        assert!(p.contains("Soft break here."));
    }

    #[test]
    fn blocks_separated_by_blank_line() {
        let p = plain("a\n\nb", 40);
        assert_eq!(p, "a\n\nb\n");
    }

    #[test]
    fn empty_document_renders_nothing() {
        assert!(parse("", 40).is_empty());
        assert!(parse("\n\n", 40).is_empty());
    }
}
