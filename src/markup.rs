//! The markup parser: `[bold red]hello[/]` → styled [`Segment`]s.
//!
//! Supports rich's inline markup: style tags, closing tags (`[/]` and
//! `[/style]`), `link=<url>` tags, and `\[` escapes. Unknown tags are
//! rendered literally, exactly like rich.

use crate::{segment::Segment, style::Style};

/// What a markup tag means.
enum TagAction {
    /// `[/]` — pop one level.
    Pop,
    /// `[/link]` — pop the enclosing link.
    PopLink,
    /// `[/style]` — pop until the matching style.
    PopMatching(Style),
    /// `[style]` or `[link=url]` — push a style.
    Push(Style),
    /// Unknown — render literally.
    Literal,
}

/// Classify a tag against the open-style stack.
fn classify(tag: &str, stack: &[Style]) -> TagAction {
    if tag == "/" {
        return TagAction::Pop;
    }
    if let Some(rest) = tag.strip_prefix('/') {
        if rest == "link" {
            return if stack.last().is_some_and(|s| s.link.is_some()) {
                TagAction::PopLink
            } else {
                TagAction::Literal
            };
        }
        if let Ok(target) = Style::parse(rest) {
            return TagAction::PopMatching(target);
        }
        return TagAction::Literal;
    }
    match Style::parse(tag) {
        Ok(style) => TagAction::Push(style),
        Err(_) => TagAction::Literal,
    }
}

/// The style active at the stack top: every open style merged (inner wins).
fn active_style(stack: &[Style]) -> Style {
    stack
        .iter()
        .fold(Style::default(), |acc, s| acc.merge_with(s))
}

/// Parse rich markup into segments.
pub fn parse(input: &str) -> Vec<Segment> {
    let mut segments: Vec<Segment> = Vec::new();
    let mut stack: Vec<Style> = vec![Style::default()];
    let mut buf = String::new();
    let bytes = input.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        let b = bytes[i];
        if b == b'\\' && i + 1 < bytes.len() && bytes[i + 1] == b'[' {
            buf.push('[');
            i += 2;
            continue;
        }
        if b == b'['
            && let Some(rel) = find_close(input, i)
        {
            let tag = &input[i + 1..rel];
            let consumed = rel + 1 - i;
            match classify(tag, &stack) {
                TagAction::Pop | TagAction::PopLink => {
                    // Flush with the style active while the text buffered.
                    flush(&mut buf, &mut segments, &active_style(&stack));
                    if stack.len() > 1 {
                        stack.pop();
                    }
                }
                TagAction::PopMatching(target) => {
                    if let Some(k) = (1..stack.len()).rev().find(|&k| stack[k] == target) {
                        flush(&mut buf, &mut segments, &active_style(&stack));
                        stack.truncate(k);
                    } else {
                        // Unmatched close tag: literal.
                        buf.push_str(&input[i..i + consumed]);
                    }
                }
                TagAction::Push(style) => {
                    flush(&mut buf, &mut segments, &active_style(&stack));
                    stack.push(style);
                }
                TagAction::Literal => {
                    buf.push_str(&input[i..i + consumed]);
                }
            }
            i += consumed;
            continue;
        }
        // Plain run up to the next '[' or '\'.
        let start = i;
        while i < bytes.len() && bytes[i] != b'[' && bytes[i] != b'\\' {
            i += 1;
        }
        buf.push_str(&input[start..i]);
    }
    flush(&mut buf, &mut segments, &active_style(&stack));
    segments
}

fn flush(buf: &mut String, segments: &mut Vec<Segment>, style: &Style) {
    if !buf.is_empty() {
        segments.push(Segment::styled(std::mem::take(buf), style.clone()));
    }
}

/// Index of the `]` closing the `[` at `open` (backslash escapes a char).
fn find_close(input: &str, open: usize) -> Option<usize> {
    let bytes = input.as_bytes();
    let mut j = open + 1;
    while j < bytes.len() {
        match bytes[j] {
            b']' => return Some(j),
            b'\\' => j += 1,
            _ => j += 1,
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::style::{BasicColor, Color, attr};

    fn texts(segs: &[Segment]) -> Vec<String> {
        segs.iter().map(|s| s.text.clone()).collect()
    }

    #[test]
    fn plain_text_passes_through() {
        let segs = parse("hello world");
        assert_eq!(texts(&segs), vec!["hello world"]);
        assert_eq!(segs[0].style, Style::default());
    }

    #[test]
    fn bold_tag_styles_following_text() {
        let segs = parse("[bold]hello[/]");
        assert_eq!(texts(&segs), vec!["hello"]);
        assert_ne!(segs[0].style.attrs & attr::BOLD, 0);
    }

    #[test]
    fn nested_tags_compose() {
        let segs = parse("[bold][red]x[/red]y[/]");
        assert_eq!(texts(&segs), vec!["x", "y"]);
        assert_ne!(segs[0].style.attrs & attr::BOLD, 0);
        assert_eq!(segs[0].style.fg, Some(Color::Named(BasicColor::Red)));
        assert_ne!(segs[1].style.attrs & attr::BOLD, 0);
        assert!(segs[1].style.fg.is_none());
    }

    #[test]
    fn color_names_and_hex() {
        let segs = parse("[#ff0000]x[/][color(0,128,255)]y[/]");
        assert_eq!(segs[0].style.fg, Some(Color::Rgb(255, 0, 0)));
        assert_eq!(segs[1].style.fg, Some(Color::Rgb(0, 128, 255)));
    }

    #[test]
    fn link_tags() {
        let segs = parse("[link=https://example.com]click[/link]");
        assert_eq!(texts(&segs), vec!["click"]);
        assert_eq!(segs[0].style.link.as_deref(), Some("https://example.com"));
    }

    #[test]
    fn escaped_bracket_is_literal() {
        let segs = parse(r"\[bold]");
        assert_eq!(texts(&segs), vec!["[bold]"]);
        assert_eq!(segs[0].style, Style::default());
    }

    #[test]
    fn unknown_tag_is_literal() {
        let segs = parse("[not-a-style]");
        assert_eq!(texts(&segs), vec!["[not-a-style]"]);
    }

    #[test]
    fn close_without_open_is_literal() {
        let segs = parse("a[/bold]b");
        assert_eq!(texts(&segs), vec!["a[/bold]b"]);
    }

    #[test]
    fn empty_input_yields_no_segments() {
        assert!(parse("").is_empty());
    }
}
