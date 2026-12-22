//! Segments — styled text, the unit the console writes.

use crate::style::Style;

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
