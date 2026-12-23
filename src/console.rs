//! Console — writes styled segments to a writer with ANSI styling.

use std::io::{self, Write};
use std::sync::{Arc, Mutex};

use crate::{markup, segment::Segment, style::Style};

/// A shared, lockable writer — background threads (spinner/live drivers) and
/// the console both write through it, so frames never interleave mid-line.
pub type SharedOut = Arc<Mutex<Box<dyn Write + Send + Sync>>>;

/// Render segments to an ANSI-styled string (pure — no writer).
///
/// Emits the minimum number of escape sequences: style changes only when the
/// style actually differs, plus one reset per styled run.
pub fn render(segments: &[Segment]) -> String {
    let mut buf = String::new();
    let mut current: Option<Style> = None;
    for seg in segments {
        let changed = current.as_ref() != Some(&seg.style);
        if changed {
            if let Some(prev) = &current
                && prev.is_styled()
            {
                buf.push_str(&prev.link_close());
                buf.push_str("\x1b[0m");
            }
            if seg.style.is_styled() {
                buf.push_str(&seg.style.link_open());
                buf.push_str(&seg.style.to_ansi());
            }
            current = Some(seg.style.clone());
        }
        buf.push_str(&seg.text);
    }
    if let Some(last) = &current
        && last.is_styled()
    {
        buf.push_str(&last.link_close());
        buf.push_str("\x1b[0m");
    }
    buf
}

/// Output console: renders markup and segments with ANSI styling.
pub struct Console {
    out: Box<dyn Write + Send + Sync>,
    /// Detected terminal width (columns).
    pub width: usize,
}

impl Console {
    /// Console on stdout with detected width.
    pub fn stdout() -> Self {
        Self {
            out: Box::new(io::stdout()),
            width: detect_width(),
        }
    }

    /// Console on any writer (tests, files, buffers).
    pub fn with_writer(out: Box<dyn Write + Send + Sync>) -> Self {
        Self {
            out,
            width: detect_width(),
        }
    }

    /// Print rich markup (`[bold]hi[/]`), newline-terminated like `rich`.
    pub fn print_markup(&mut self, text: &str) {
        let segments = markup::parse(text);
        self.write_segments(&segments);
    }

    /// Print literal text (no markup parsing), newline-terminated.
    pub fn print_plain(&mut self, text: &str) {
        let mut rendered = render(&[Segment::plain(text)]);
        if !rendered.ends_with('\n') {
            rendered.push('\n');
        }
        let _ = self.out.write_all(rendered.as_bytes());
        let _ = self.out.flush();
    }

    /// Write segments with SGR styling, OSC-8 links, and resets; always
    /// newline-terminated (rich's print adds one after every object).
    pub fn write_segments(&mut self, segments: &[Segment]) {
        let mut rendered = render(segments);
        if !rendered.ends_with('\n') {
            rendered.push('\n');
        }
        let _ = self.out.write_all(rendered.as_bytes());
        let _ = self.out.flush();
    }
}

/// Terminal width from `COLUMNS`, falling back to 80.
pub fn detect_width() -> usize {
    std::env::var("COLUMNS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(80)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn markup_renders_ansi() {
        let out = render(&markup::parse("[bold red]hi[/]"));
        assert!(out.contains("hi"));
        assert!(out.contains("\x1b[1;31m"));
        assert!(out.ends_with("\x1b[0m"));
    }

    #[test]
    fn plain_renders_no_style() {
        let out = render(&[Segment::plain("[literal]")]);
        assert_eq!(out, "[literal]");
    }

    #[test]
    fn style_changes_emit_escapes() {
        let out = render(&markup::parse("[bold]a[/][red]b[/]"));
        assert!(out.contains("\x1b[1m"));
        assert!(out.contains("\x1b[31m"));
    }

    #[test]
    fn identical_consecutive_styles_emit_once() {
        let out = render(&markup::parse("[bold]a[/][bold]b[/]"));
        assert_eq!(out.matches("\x1b[1m").count(), 1);
        assert!(out.contains("ab"));
    }

    #[test]
    fn link_renders_osc8() {
        let out = render(&markup::parse("[link=https://example.com]click[/link]"));
        assert!(out.contains("\x1b]8;;https://example.com\x1b\\"));
        assert!(out.contains("click"));
    }
}
