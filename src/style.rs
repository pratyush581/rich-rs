//! Styles and colors — the atomic unit of rich-rs rendering.
//!
//! A [`Style`] carries attributes (bold, italic, underline, …), foreground
//! and background colors, and an optional hyperlink. [`Style::to_ansi`]
//! produces the SGR escape sequence a terminal understands; [`Style::parse`]
//! parses rich's inline style syntax (`"bold red"`, `"white on black"`,
//! `"#ff0000"`, `"color(204,153,0)"`, `"link=https://example.com"`).

use std::fmt::Write as _;

/// A terminal color.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Color {
    /// One of the 16 basic terminal colors.
    Named(BasicColor),
    /// A 256-color palette index.
    Indexed(u8),
    /// True 24-bit color.
    Rgb(u8, u8, u8),
}

/// The 16 basic colors rich knows by name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BasicColor {
    Black,
    Red,
    Green,
    Yellow,
    Blue,
    Magenta,
    Cyan,
    White,
    BrightBlack,
    BrightRed,
    BrightGreen,
    BrightYellow,
    BrightBlue,
    BrightMagenta,
    BrightCyan,
    BrightWhite,
}

impl BasicColor {
    /// Map a rich color name to a basic color (`bright_red` etc.).
    pub fn from_name(name: &str) -> Option<Self> {
        Some(match name {
            "black" => Self::Black,
            "red" => Self::Red,
            "green" => Self::Green,
            "yellow" => Self::Yellow,
            "blue" => Self::Blue,
            "magenta" => Self::Magenta,
            "cyan" => Self::Cyan,
            "white" => Self::White,
            "bright_black" | "brightblack" => Self::BrightBlack,
            "bright_red" | "brightred" => Self::BrightRed,
            "bright_green" | "brightgreen" => Self::BrightGreen,
            "bright_yellow" | "brightyellow" => Self::BrightYellow,
            "bright_blue" | "brightblue" => Self::BrightBlue,
            "bright_magenta" | "brightmagenta" => Self::BrightMagenta,
            "bright_cyan" | "brightcyan" => Self::BrightCyan,
            "bright_white" | "brightwhite" => Self::BrightWhite,
            _ => return None,
        })
    }

    /// SGR code for foreground use.
    pub const fn fg_sgr(self) -> u16 {
        match self {
            Self::Black => 30,
            Self::Red => 31,
            Self::Green => 32,
            Self::Yellow => 33,
            Self::Blue => 34,
            Self::Magenta => 35,
            Self::Cyan => 36,
            Self::White => 37,
            Self::BrightBlack => 90,
            Self::BrightRed => 91,
            Self::BrightGreen => 92,
            Self::BrightYellow => 93,
            Self::BrightBlue => 94,
            Self::BrightMagenta => 95,
            Self::BrightCyan => 96,
            Self::BrightWhite => 97,
        }
    }

    /// SGR code for background use.
    pub const fn bg_sgr(self) -> u16 {
        match self {
            Self::Black => 40,
            Self::Red => 41,
            Self::Green => 42,
            Self::Yellow => 43,
            Self::Blue => 44,
            Self::Magenta => 45,
            Self::Cyan => 46,
            Self::White => 47,
            Self::BrightBlack => 100,
            Self::BrightRed => 101,
            Self::BrightGreen => 102,
            Self::BrightYellow => 103,
            Self::BrightBlue => 104,
            Self::BrightMagenta => 105,
            Self::BrightCyan => 106,
            Self::BrightWhite => 107,
        }
    }
}

/// Attribute bits (see [`Style::attrs`]).
pub mod attr {
    pub const BOLD: u32 = 1 << 0;
    pub const DIM: u32 = 1 << 1;
    pub const ITALIC: u32 = 1 << 2;
    pub const UNDERLINE: u32 = 1 << 3;
    pub const BLINK: u32 = 1 << 4;
    pub const REVERSE: u32 = 1 << 5;
    pub const HIDDEN: u32 = 1 << 6;
    pub const STRIKETHROUGH: u32 = 1 << 7;

    /// SGR attribute name → bit.
    pub fn from_name(name: &str) -> Option<u32> {
        Some(match name {
            "bold" => BOLD,
            "dim" => DIM,
            "italic" => ITALIC,
            "underline" => UNDERLINE,
            "blink" => BLINK,
            "reverse" => REVERSE,
            "hidden" => HIDDEN,
            "strike" | "strikethrough" => STRIKETHROUGH,
            _ => return None,
        })
    }

    /// SGR codes for each attribute that is set.
    pub fn sgr_codes(attrs: u32) -> Vec<u16> {
        let mut codes = Vec::new();
        if attrs & BOLD != 0 {
            codes.push(1);
        }
        if attrs & DIM != 0 {
            codes.push(2);
        }
        if attrs & ITALIC != 0 {
            codes.push(3);
        }
        if attrs & UNDERLINE != 0 {
            codes.push(4);
        }
        if attrs & BLINK != 0 {
            codes.push(5);
        }
        if attrs & REVERSE != 0 {
            codes.push(7);
        }
        if attrs & HIDDEN != 0 {
            codes.push(8);
        }
        if attrs & STRIKETHROUGH != 0 {
            codes.push(9);
        }
        codes
    }
}

/// A resolved render style.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Style {
    pub fg: Option<Color>,
    pub bg: Option<Color>,
    pub attrs: u32,
    pub link: Option<String>,
}

impl Style {
    /// Parse rich's inline style grammar (space-separated tokens).
    ///
    /// Tokens: attribute names (`bold`, `italic`, …), color names, `#rrggbb`,
    /// `color(r,g,b)`, `color(n)` (256 palette), and `on <color>` for the
    /// background. `link=<url>` sets the hyperlink.
    pub fn parse(source: &str) -> Result<Self, String> {
        let mut style = Self::default();
        let tokens: Vec<&str> = source.split_whitespace().collect();
        let mut i = 0;
        while i < tokens.len() {
            let tok = tokens[i];
            if tok == "on" {
                let next = *tokens
                    .get(i + 1)
                    .ok_or_else(|| "`on` needs a color".to_string())?;
                style.bg = Some(parse_color(next)?);
                i += 2;
                continue;
            }
            if let Some(url) = tok.strip_prefix("link=") {
                style.link = Some(url.to_string());
                i += 1;
                continue;
            }
            if let Some(bit) = attr::from_name(tok) {
                style.attrs |= bit;
                i += 1;
                continue;
            }
            // A bare color sets the foreground.
            style.fg = Some(parse_color(tok)?);
            i += 1;
        }
        Ok(style)
    }

    /// Merge `other` on top of `self` (other's fields win).
    pub fn merge_with(&self, other: &Self) -> Self {
        Self {
            fg: other.fg.clone().or_else(|| self.fg.clone()),
            bg: other.bg.clone().or_else(|| self.bg.clone()),
            attrs: self.attrs | other.attrs,
            link: other.link.clone().or_else(|| self.link.clone()),
        }
    }

    /// True when this style carries any attribute, color, or link.
    pub fn is_styled(&self) -> bool {
        self.attrs != 0 || self.fg.is_some() || self.bg.is_some() || self.link.is_some()
    }

    /// SGR escape sequence for this style (`""` when nothing is set).
    pub fn to_ansi(&self) -> String {
        let mut codes: Vec<u16> = Vec::new();
        codes.extend(attr::sgr_codes(self.attrs));
        if let Some(fg) = &self.fg {
            push_fg(&mut codes, fg);
        }
        if let Some(bg) = &self.bg {
            push_bg(&mut codes, bg);
        }
        if codes.is_empty() {
            return String::new();
        }
        let mut out = String::with_capacity(16);
        out.push_str("\x1b[");
        for (i, code) in codes.iter().enumerate() {
            if i > 0 {
                out.push(';');
            }
            let _ = write!(out, "{code}");
        }
        out.push('m');
        out
    }

    /// OSC-8 hyperlink opener (`""` when no link).
    pub fn link_open(&self) -> String {
        match &self.link {
            Some(url) => format!("\x1b]8;;{url}\x1b\\"),
            None => String::new(),
        }
    }

    /// OSC-8 hyperlink closer (`""` when no link).
    pub fn link_close(&self) -> String {
        if self.link.is_some() {
            "\x1b]8;;\x1b\\".to_string()
        } else {
            String::new()
        }
    }
}

fn push_fg(codes: &mut Vec<u16>, color: &Color) {
    match color {
        Color::Named(basic) => codes.push(basic.fg_sgr()),
        Color::Indexed(n) => {
            codes.push(38);
            codes.push(5);
            codes.push(*n as u16);
        }
        Color::Rgb(r, g, b) => {
            codes.push(38);
            codes.push(2);
            codes.push(*r as u16);
            codes.push(*g as u16);
            codes.push(*b as u16);
        }
    }
}

fn push_bg(codes: &mut Vec<u16>, color: &Color) {
    match color {
        Color::Named(basic) => codes.push(basic.bg_sgr()),
        Color::Indexed(n) => {
            codes.push(48);
            codes.push(5);
            codes.push(*n as u16);
        }
        Color::Rgb(r, g, b) => {
            codes.push(48);
            codes.push(2);
            codes.push(*r as u16);
            codes.push(*g as u16);
            codes.push(*b as u16);
        }
    }
}

/// Parse one color token: a name, `#rrggbb`, or `color(...)`.
fn parse_color(token: &str) -> Result<Color, String> {
    if let Some(named) = BasicColor::from_name(token) {
        return Ok(Color::Named(named));
    }
    if let Some(hex) = token.strip_prefix('#') {
        if hex.len() == 6 {
            let r =
                u8::from_str_radix(&hex[0..2], 16).map_err(|_| format!("bad hex color {token}"))?;
            let g =
                u8::from_str_radix(&hex[2..4], 16).map_err(|_| format!("bad hex color {token}"))?;
            let b =
                u8::from_str_radix(&hex[4..6], 16).map_err(|_| format!("bad hex color {token}"))?;
            return Ok(Color::Rgb(r, g, b));
        }
        return Err(format!("hex colors need #rrggbb, got {token}"));
    }
    if let Some(inner) = token
        .strip_prefix("color(")
        .and_then(|s| s.strip_suffix(')'))
    {
        let parts: Vec<&str> = inner.split(',').map(str::trim).collect();
        if parts.len() == 3 {
            let r = parts[0]
                .parse::<u8>()
                .map_err(|_| format!("bad rgb {token}"))?;
            let g = parts[1]
                .parse::<u8>()
                .map_err(|_| format!("bad rgb {token}"))?;
            let b = parts[2]
                .parse::<u8>()
                .map_err(|_| format!("bad rgb {token}"))?;
            return Ok(Color::Rgb(r, g, b));
        }
        if parts.len() == 1 {
            let n = parts[0]
                .parse::<u8>()
                .map_err(|_| format!("bad palette index {token}"))?;
            return Ok(Color::Indexed(n));
        }
        return Err(format!("color() takes 1 or 3 arguments, got {token}"));
    }
    Err(format!("unknown color {token:?}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_attributes_and_colors() {
        let style = Style::parse("bold red").unwrap();
        assert_eq!(style.attrs, attr::BOLD);
        assert_eq!(style.fg, Some(Color::Named(BasicColor::Red)));
    }

    #[test]
    fn parses_on_background() {
        let style = Style::parse("white on black").unwrap();
        assert_eq!(style.fg, Some(Color::Named(BasicColor::White)));
        assert_eq!(style.bg, Some(Color::Named(BasicColor::Black)));
    }

    #[test]
    fn parses_hex_and_color_functions() {
        let style = Style::parse("#ff8800").unwrap();
        assert_eq!(style.fg, Some(Color::Rgb(255, 136, 0)));
        let style = Style::parse("color(0,128,255)").unwrap();
        assert_eq!(style.fg, Some(Color::Rgb(0, 128, 255)));
        let style = Style::parse("color(52)").unwrap();
        assert_eq!(style.fg, Some(Color::Indexed(52)));
    }

    #[test]
    fn parses_links() {
        let style = Style::parse("link=https://example.com").unwrap();
        assert_eq!(style.link.as_deref(), Some("https://example.com"));
        assert!(style.is_styled());
    }

    #[test]
    fn sgr_output() {
        let style = Style::parse("bold red").unwrap();
        assert_eq!(style.to_ansi(), "\x1b[1;31m");
        assert_eq!(Style::default().to_ansi(), "");
    }

    #[test]
    fn rgb_sgr_output() {
        let style = Style::parse("#ff0000").unwrap();
        assert_eq!(style.to_ansi(), "\x1b[38;2;255;0;0m");
    }

    #[test]
    fn merge_other_wins() {
        let base = Style::parse("bold red").unwrap();
        let other = Style::parse("italic").unwrap();
        let merged = base.merge_with(&other);
        assert_eq!(merged.attrs, attr::BOLD | attr::ITALIC);
        assert_eq!(merged.fg, Some(Color::Named(BasicColor::Red)));
    }
}
