//! Segments — styled text, the unit the console writes.

use crate::style::Style;
use unicode_width::{UnicodeWidthChar, UnicodeWidthStr};

/// A run of text with one style applied.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Segment {
    pub text: String,
    pub style: Style,
}

impl Segment {
    /// An unstyled segment.
    pub fn plain(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            style: Style::default(),
        }
    }

    /// A styled segment.
    pub fn styled(text: impl Into<String>, style: Style) -> Self {
        Self {
            text: text.into(),
            style,
        }
    }
}

/// Display width of `text` — CJK and emoji count as two columns
/// (rich's `cell_length` semantics).
pub fn display_width(text: &str) -> usize {
    UnicodeWidthStr::width(text)
}

/// Display width of one char (zero-width chars count as 0).
pub fn char_width(ch: char) -> usize {
    UnicodeWidthChar::width(ch).unwrap_or(0)
}

/// Truncate styled segments to `width` display columns **per line**, ending a
/// cut line with `…` (lines that already fit pass through untouched). Newline
/// segments reset the budget and un-cut the next line; styles survive per run.
pub fn truncate_segments(segs: &[Segment], width: usize) -> Vec<Segment> {
    let total: usize = segs.iter().map(|s| display_width(&s.text)).sum();
    if total <= width {
        return segs.to_vec();
    }
    let mut out = Vec::new();
    let mut used = 0usize;
    let mut cut = false;
    for seg in segs {
        if seg.text.contains('\n') {
            out.push(seg.clone());
            used = 0;
            cut = false;
            continue;
        }
        if cut {
            continue;
        }
        let w = display_width(&seg.text);
        if used + w <= width {
            out.push(seg.clone());
            used += w;
        } else {
            let room = width.saturating_sub(used);
            let mut truncated = String::new();
            let mut tw = 0;
            for ch in seg.text.chars() {
                let cw = char_width(ch);
                if tw + cw > room.saturating_sub(1) {
                    break;
                }
                truncated.push(ch);
                tw += cw;
            }
            truncated.push('…');
            out.push(Segment::styled(truncated, seg.style.clone()));
            cut = true;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plain_segment_has_default_style() {
        let seg = Segment::plain("hi");
        assert_eq!(seg.text, "hi");
        assert_eq!(seg.style, Style::default());
    }

    #[test]
    fn styled_segment_keeps_style() {
        let style = Style::parse("bold").unwrap();
        let seg = Segment::styled("hi", style.clone());
        assert_eq!(seg.style, style);
    }
}
