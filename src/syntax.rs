//! Syntax highlighting — syntect powers the code highlighter.
//!
//! [`highlight`] turns `(code, language)` into styled [`Segment`]s using
//! syntect's embedded Sublime Text grammars; [`highlight_to_ansi`] renders
//! them through the console renderer. Unknown languages fall back to a single
//! plain segment instead of failing.

use std::sync::OnceLock;

use syntect::easy::HighlightLines;
use syntect::highlighting::{FontStyle, Theme, ThemeSet};
use syntect::parsing::SyntaxSet;
use syntect::util::LinesWithEndings;

use crate::console::render;
use crate::segment::Segment;
use crate::style::{Color, Style, attr};

/// The theme used by [`highlight`]: `base16-ocean.dark`.
///
/// Chosen because it ships inside syntect's `default-fancy` feature (no asset
/// files to load), is a true-color dark theme, and reads cleanly in terminals
/// — the closest bundled match to what rich's `Syntax` shows out of the box.
pub const DEFAULT_THEME: &str = "base16-ocean.dark";

/// The embedded syntax set (~100 Sublime Text grammars), loaded once.
fn syntax_set() -> &'static SyntaxSet {
    static SS: OnceLock<SyntaxSet> = OnceLock::new();
    SS.get_or_init(SyntaxSet::load_defaults_newlines)
}

/// The embedded theme set, loaded once.
fn theme_set() -> &'static ThemeSet {
    static TS: OnceLock<ThemeSet> = OnceLock::new();
    TS.get_or_init(ThemeSet::load_defaults)
}

/// The default theme.
fn default_theme() -> &'static Theme {
    &theme_set().themes[DEFAULT_THEME]
}

/// Map a syntect scope style onto a rich-rs [`Style`].
///
/// Foreground comes from the scope; the background is the theme's code-block
/// background (syntect scopes rarely set their own). Bold, italic, and
/// underline map to the matching attribute bits.
fn to_style(s: &syntect::highlighting::Style, bg: &Color) -> Style {
    let mut attrs = 0u32;
    if s.font_style.contains(FontStyle::BOLD) {
        attrs |= attr::BOLD;
    }
    if s.font_style.contains(FontStyle::ITALIC) {
        attrs |= attr::ITALIC;
    }
    if s.font_style.contains(FontStyle::UNDERLINE) {
        attrs |= attr::UNDERLINE;
    }
    Style {
        fg: Some(Color::Rgb(s.foreground.r, s.foreground.g, s.foreground.b)),
        bg: Some(bg.clone()),
        attrs,
        link: None,
    }
}

/// True when `language` names a syntax in the embedded set.
///
/// Used by the markdown renderer to decide between highlighting a fenced
/// code block and rendering it dim.
pub fn knows(language: &str) -> bool {
    syntax_set().find_syntax_by_token(language).is_some()
}

/// Highlight `code` in `language` into styled segments.
///
/// Adjacent spans sharing one style are merged. Unknown languages produce a
/// single plain segment.
pub fn highlight(code: &str, language: &str) -> Vec<Segment> {
    let ss = syntax_set();
    let Some(syntax) = ss.find_syntax_by_token(language) else {
        return vec![Segment::plain(code)];
    };
    let theme = default_theme();
    let bg_color = theme
        .settings
        .background
        .unwrap_or(syntect::highlighting::Color {
            r: 0x23,
            g: 0x2c,
            b: 0x31,
            a: 255,
        });
    let bg = Color::Rgb(bg_color.r, bg_color.g, bg_color.b);
    let mut hl = HighlightLines::new(syntax, theme);
    let mut segments: Vec<Segment> = Vec::new();
    for line in LinesWithEndings::from(code) {
        // A parse error mid-file degrades that line to plain text.
        let regions = hl
            .highlight_line(line, ss)
            .unwrap_or_else(|_| vec![(syntect::highlighting::Style::default(), line)]);
        for (style, text) in regions {
            let st = to_style(&style, &bg);
            match segments.last_mut() {
                Some(last) if last.style == st => last.text.push_str(text),
                _ => segments.push(Segment::styled(text, st)),
            }
        }
    }
    segments
}

/// Highlight `code` in `language` and render it to an ANSI string.
pub fn highlight_to_ansi(code: &str, language: &str) -> String {
    render(&highlight(code, language))
}

#[cfg(test)]
mod tests {
    use super::*;

    const PY: &str = "def greet(name):\n    \"\"\"Docstring.\"\"\"\n    return f\"hi {name}\"\n";

    #[test]
    fn syntax_set_and_theme_load() {
        assert!(syntax_set().find_syntax_by_token("python").is_some());
        assert!(theme_set().themes.contains_key(DEFAULT_THEME));
    }

    #[test]
    fn segments_cover_the_source() {
        let segs = highlight(PY, "python");
        assert!(!segs.is_empty());
        let joined: String = segs.iter().map(|s| s.text.as_str()).collect();
        assert_eq!(joined, PY);
    }

    #[test]
    fn different_scopes_get_different_colors() {
        let segs = highlight(PY, "python");
        let fgs: Vec<_> = segs.iter().filter_map(|s| s.style.fg.as_ref()).collect();
        assert!(
            fgs.windows(2).any(|w| w[0] != w[1]),
            "expected varied colors, got {fgs:?}"
        );
    }

    #[test]
    fn every_segment_carries_the_theme_background() {
        let theme = default_theme();
        let c = theme.settings.background.unwrap();
        let expected = Color::Rgb(c.r, c.g, c.b);
        let segs = highlight(PY, "python");
        assert!(segs.iter().all(|s| s.style.bg.as_ref() == Some(&expected)));
    }

    #[test]
    fn unknown_language_is_plain() {
        let segs = highlight("hello", "klingon");
        assert_eq!(segs.len(), 1);
        assert_eq!(segs[0].text, "hello");
        assert_eq!(segs[0].style, Style::default());
    }

    #[test]
    fn ansi_output_has_escapes_and_text() {
        let out = highlight_to_ansi(PY, "python");
        assert!(out.contains("def"));
        assert!(out.contains("\x1b["));
    }
}
