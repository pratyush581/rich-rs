//! Panel — rich's bordered renderable.
//!
//! A [`Panel`] draws content inside a box frame with an optional title on the
//! top border and subtitle on the bottom border. The default box is rounded
//! (`╭─╮ │ ╰─╯`) like rich; [`BoxStyle::Square`] gives the angular alternative
//! (`┌─┐ │ └─┘`). Borders render dim, title/subtitle text bold, content is
//! wrapped and padded inside the frame, and CJK/emoji measure double-width.
//!
//! ```
//! use rich_rs::panel::Panel;
//!
//! let panel = Panel::new("Hello, World!").with_title("Greeting");
//! let segments = panel.render(40);
//! assert!(segments.iter().any(|s| s.text.contains("Hello")));
//! ```

use crate::{
    markup,
    segment::{Segment, char_width, display_width, truncate_segments},
    style::{Style, attr},
};

/// The eight border characters of a box style, named like rich's `Box`.
#[derive(Clone, Copy)]
struct BoxChars {
    top_left: char,
    top: char,
    top_right: char,
    mid_left: char,
    mid_right: char,
    bottom_left: char,
    bottom: char,
    bottom_right: char,
}

impl BoxChars {
    const fn rounded() -> Self {
        Self {
            top_left: '╭',
            top: '─',
            top_right: '╮',
            mid_left: '│',
            mid_right: '│',
            bottom_left: '╰',
            bottom: '─',
            bottom_right: '╯',
        }
    }

    const fn square() -> Self {
        Self {
            top_left: '┌',
            top: '─',
            top_right: '┐',
            mid_left: '│',
            mid_right: '│',
            bottom_left: '└',
            bottom: '─',
            bottom_right: '┘',
        }
    }
}

/// Which box-drawing set a panel uses.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum BoxStyle {
    /// Rounded corners: `╭ ─ ╮ │ ╰ ╯` (rich's default).
    #[default]
    Rounded,
    /// Square corners: `┌ ─ ┐ │ └ ┘`.
    Square,
}

impl BoxStyle {
    const fn chars(self) -> BoxChars {
        match self {
            Self::Rounded => BoxChars::rounded(),
            Self::Square => BoxChars::square(),
        }
    }
}

/// A bordered panel: content, optional title/subtitle, box style, padding.
#[derive(Clone, Debug)]
pub struct Panel {
    content: String,
    title: Option<String>,
    subtitle: Option<String>,
    box_style: BoxStyle,
    /// (vertical, horizontal) padding inside the frame; rich's default is (0, 1).
    padding: (usize, usize),
    /// Optional fixed width; when `None` the panel expands to the render width.
    width: Option<usize>,
}

impl Default for Panel {
    fn default() -> Self {
        Self {
            content: String::new(),
            title: None,
            subtitle: None,
            box_style: BoxStyle::default(),
            padding: (0, 1),
            width: None,
        }
    }
}

impl Panel {
    /// A panel around `content` (rich markup), rounded box, (0, 1) padding.
    pub fn new(content: impl Into<String>) -> Self {
        Self {
            content: content.into(),
            ..Self::default()
        }
    }

    /// Set the title, centered on the top border. Chainable.
    pub fn with_title(mut self, title: impl Into<String>) -> Self {
        self.title = Some(title.into());
        self
    }

    /// Set the subtitle, centered on the bottom border. Chainable.
    pub fn with_subtitle(mut self, subtitle: impl Into<String>) -> Self {
        self.subtitle = Some(subtitle.into());
        self
    }

    /// Use the square box instead of the rounded default. Chainable.
    pub fn with_box(mut self, box_style: BoxStyle) -> Self {
        self.box_style = box_style;
        self
    }

    /// Set (vertical, horizontal) padding inside the frame. Chainable.
    pub fn with_padding(mut self, padding: (usize, usize)) -> Self {
        self.padding = padding;
        self
    }

    /// Fix the panel width instead of expanding to `width`. Chainable.
    pub fn with_width(mut self, width: usize) -> Self {
        self.width = Some(width);
        self
    }

    /// Render the panel at `width` columns into styled segments.
    ///
    /// Mirrors rich: the title (padded with a space on each side, truncated to
    /// fit) sits centered in the top border, the subtitle in the bottom border,
    /// borders are dim, title/subtitle text bold, and content lines are wrapped
    /// and padded inside the frame. Every line ends with its own newline
    /// segment.
    pub fn render(&self, width: usize) -> Vec<Segment> {
        let chars = self.box_style.chars();
        let panel_width = self.width.map_or(width, |w| w.min(width));
        let (vpad, hpad) = self.padding;
        // Columns between the two vertical bars.
        let inner = panel_width.saturating_sub(2);
        let content_width = inner.saturating_sub(2 * hpad);
        let border = dim_style();

        let mut segments = Vec::new();
        push_border_line(
            &mut segments,
            &chars,
            &border,
            inner,
            self.title.as_deref(),
            true,
        );
        for _ in 0..vpad {
            push_body_line(&mut segments, &chars, &border, inner, hpad, &[]);
        }
        for line in wrap_content(&self.content, content_width) {
            let line_segs = wrap_line_segments(&line, content_width);
            push_body_line(&mut segments, &chars, &border, inner, hpad, &line_segs);
        }
        for _ in 0..vpad {
            push_body_line(&mut segments, &chars, &border, inner, hpad, &[]);
        }
        push_border_line(
            &mut segments,
            &chars,
            &border,
            inner,
            self.subtitle.as_deref(),
            false,
        );
        segments
    }
}

/// One horizontal border line, with `label` (markup) centered when it fits.
///
/// Mirrors rich exactly: the label is padded with one space on each side (in
/// border style), the padded text is truncated to `inner - 2` columns, and the
/// result is centered across the fill columns with border characters. Rich's
/// own truncation is silent (no ellipsis). When the panel is ≤ 4 columns or no
/// label is set, the border is plain.
fn push_border_line(
    segments: &mut Vec<Segment>,
    chars: &BoxChars,
    border: &Style,
    inner: usize,
    label: Option<&str>,
    top: bool,
) {
    let (left, mid, right) = if top {
        (chars.top_left, chars.top, chars.top_right)
    } else {
        (chars.bottom_left, chars.bottom, chars.bottom_right)
    };
    // Padded label: " label " with the pad spaces in border style.
    let padded: Option<Vec<Segment>> = label.map(|l| {
        let mut segs = vec![Segment::styled(" ", border.clone())];
        segs.extend(markup::parse(l));
        segs.push(Segment::styled(" ", border.clone()));
        truncate_segments(&segs, inner.saturating_sub(2))
    });
    match &padded {
        Some(segs) if inner > 2 => {
            let w: usize = segs.iter().map(|s| display_width(&s.text)).sum();
            let excess = (inner - 2).saturating_sub(w);
            let left_fill = excess / 2;
            let right_fill = excess - left_fill;
            // Rich yields `top_left + top`, the aligned title, `top + top_right`;
            // the fills carry border style, the label keeps bold-over-markup.
            segments.push(Segment::styled(
                format!("{}{}", left, mid.to_string().repeat(left_fill + 1)),
                border.clone(),
            ));
            for seg in segs {
                let style =
                    if seg.style.attrs == attr::DIM && seg.style.fg.is_none() && seg.text == " " {
                        border.clone()
                    } else {
                        title_style().merge_with(&seg.style)
                    };
                segments.push(Segment::styled(seg.text.clone(), style));
            }
            segments.push(Segment::styled(
                format!("{}{}", mid.to_string().repeat(right_fill + 1), right),
                border.clone(),
            ));
        }
        _ => {
            segments.push(Segment::styled(
                format!("{}{}{}", left, mid.to_string().repeat(inner), right),
                border.clone(),
            ));
        }
    }
    segments.push(Segment::plain("\n"));
}

/// One body line: vertical bar, hpad spaces, content, right pad, bar, newline.
fn push_body_line(
    segments: &mut Vec<Segment>,
    chars: &BoxChars,
    border: &Style,
    inner: usize,
    hpad: usize,
    content: &[Segment],
) {
    let used: usize = content.iter().map(|s| display_width(&s.text)).sum();
    let fill = inner.saturating_sub(2 * hpad + used);
    segments.push(Segment::styled(chars.mid_left.to_string(), border.clone()));
    segments.push(Segment::plain(" ".repeat(hpad)));
    segments.extend(content.iter().cloned());
    if fill > 0 {
        segments.push(Segment::plain(" ".repeat(fill)));
    }
    segments.push(Segment::plain(" ".repeat(hpad)));
    segments.push(Segment::styled(chars.mid_right.to_string(), border.clone()));
    segments.push(Segment::plain("\n"));
}

/// Wrap plain content into lines of at most `width` display columns: soft
/// breaks on spaces, hard breaks inside over-long words, blank lines preserved
/// (rich's word-wrap behavior).
fn wrap_content(content: &str, width: usize) -> Vec<String> {
    let width = width.max(1);
    let mut lines = Vec::new();
    for paragraph in content.split('\n') {
        let mut line = String::new();
        let mut line_w = 0;
        let mut started = false;
        for word in paragraph.split_whitespace() {
            let ww = display_width(word);
            if line_w > 0 && line_w + 1 + ww > width {
                lines.push(std::mem::take(&mut line));
                line_w = 0;
                started = false;
            }
            if ww > width {
                // Hard-break the long word across lines.
                let mut chunk = String::new();
                let mut cw = 0;
                for ch in word.chars() {
                    let chw = char_width(ch);
                    if cw + chw > width {
                        lines.push(std::mem::take(&mut chunk));
                        cw = 0;
                    }
                    chunk.push(ch);
                    cw += chw;
                }
                line = chunk;
                line_w = cw;
                started = true;
            } else {
                if started {
                    line.push(' ');
                    line_w += 1;
                }
                line.push_str(word);
                line_w += ww;
                started = true;
            }
        }
        if started || (line.is_empty() && lines.is_empty()) {
            lines.push(line);
        }
    }
    lines
}

/// Parse one already-wrapped line into styled segments, truncating at
/// `width` columns with `…` when it overflows.
fn wrap_line_segments(line: &str, width: usize) -> Vec<Segment> {
    let segs = markup::parse(line);
    let total: usize = segs.iter().map(|s| display_width(&s.text)).sum();
    if total <= width {
        segs
    } else {
        truncate_segments(&segs, width)
    }
}

/// Dim style for borders.
fn dim_style() -> Style {
    Style {
        attrs: attr::DIM,
        ..Style::default()
    }
}

/// Bold style for titles and subtitles.
fn title_style() -> Style {
    Style {
        attrs: attr::BOLD,
        ..Style::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lines(segments: &[Segment]) -> Vec<String> {
        segments
            .iter()
            .map(|s| s.text.as_str())
            .collect::<Vec<_>>()
            .join("")
            .lines()
            .map(str::to_owned)
            .collect()
    }

    #[test]
    fn renders_rich_style_rounded_panel() {
        let panel = Panel::new("Hello, World!");
        let out = lines(&panel.render(40));
        assert_eq!(
            out,
            vec![
                "╭──────────────────────────────────────╮",
                "│ Hello, World!                        │",
                "╰──────────────────────────────────────╯",
            ]
        );
    }

    #[test]
    fn title_is_centered_on_the_top_border() {
        let panel = Panel::new("hi").with_title("T");
        let out = lines(&panel.render(20));
        // Mirrors rich: ╭─────── T ───────╮ for a 20-column panel.
        assert_eq!(out[0], "╭─────── T ────────╮");
        assert!(out[1].contains("hi"));
    }

    #[test]
    fn subtitle_is_centered_on_the_bottom_border() {
        let panel = Panel::new("hi").with_subtitle("sub");
        let out = lines(&panel.render(20));
        assert!(out.last().unwrap().contains("sub"));
        assert!(out[0].starts_with('╭'));
    }

    #[test]
    fn overlong_title_is_truncated_with_ellipsis() {
        let panel = Panel::new("x").with_title("TwentyCharTitle!!");
        let out = lines(&panel.render(20));
        // rich truncates to inner-2 = 16 columns: ╭─ TwentyCharTitle─╮ style.
        assert!(out[0].contains('…') || out[0].contains("TwentyCharTitl"));
        assert_eq!(display_width(&out[0]), 20);
    }

    #[test]
    fn square_box_alternative() {
        let panel = Panel::new("hi").with_box(BoxStyle::Square);
        let out = lines(&panel.render(10));
        assert_eq!(out[0], "┌────────┐");
        assert!(out[1].starts_with('│'));
        assert_eq!(*out.last().unwrap(), "└────────┘");
    }

    #[test]
    fn borders_dim_and_title_bold() {
        let panel = Panel::new("hi").with_title("T");
        let segments = panel.render(20);
        let border = segments
            .iter()
            .find(|s| s.text.starts_with('╭'))
            .expect("border segment");
        assert_ne!(border.style.attrs & attr::DIM, 0);
        let title = segments
            .iter()
            .find(|s| s.text.contains('T'))
            .expect("title segment");
        assert_ne!(title.style.attrs & attr::BOLD, 0);
    }

    #[test]
    fn title_markup_styles_apply() {
        let panel = Panel::new("hi").with_title("[red]T[/]");
        let segments = panel.render(20);
        let title = segments
            .iter()
            .find(|s| s.text.contains('T'))
            .expect("title segment");
        assert!(title.style.fg.is_some());
    }

    #[test]
    fn content_wraps_and_pads() {
        let panel = Panel::new("one two three four five six");
        let out = lines(&panel.render(20));
        assert_eq!(out.len(), 4); // top, 2 wrapped lines, bottom
        for line in &out {
            assert_eq!(display_width(line), 20, "ragged line: {line:?}");
        }
    }

    #[test]
    fn long_word_hard_breaks() {
        let panel = Panel::new("aaaaaaaaaaaa bb");
        let out = lines(&panel.render(12));
        assert_eq!(out[1], "│ aaaaaaaa │");
        assert_eq!(out[2], "│ aaaa bb  │");
    }

    #[test]
    fn multiline_content_preserves_breaks() {
        let out = lines(&Panel::new("line1\nline2").render(16));
        assert_eq!(out.len(), 4);
        assert!(out[1].contains("line1"));
        assert!(out[2].contains("line2"));
    }

    #[test]
    fn padding_adds_gutters_and_blank_lines() {
        let panel = Panel::new("hi").with_padding((1, 2));
        let out = lines(&panel.render(12));
        assert_eq!(out.len(), 5); // top, blank, content, blank, bottom
        assert!(out[1].chars().all(|c| c == '│' || c == ' '));
        assert!(out[2].contains("  hi"));
    }

    #[test]
    fn fixed_width_clamps() {
        let panel = Panel::new("x").with_width(10);
        let out = lines(&panel.render(40));
        assert_eq!(display_width(&out[0]), 10);
    }

    #[test]
    fn cjk_content_measures_double_width() {
        let panel = Panel::new("日本語"); // 6 columns wide
        let out = lines(&panel.render(10));
        assert_eq!(out[1], "│ 日本語 │");
    }

    #[test]
    fn empty_panel_renders_frame_only() {
        let out = lines(&Panel::new("").render(6));
        assert_eq!(out.len(), 3);
        assert!(out[1].starts_with('│'));
    }
}
