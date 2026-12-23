//! ProgressBar — rich's progress bar, in Rust.
//!
//! Mirrors rich 15's `ProgressBar` widget and the default `Progress` columns:
//! a bar built from `━` with `╸`/`╺` half-blocks, a `description` label, a
//! percentage column, and an elapsed/remaining time column. Colors match
//! rich's defaults: `bar.complete` = `rgb(249,38,114)`, `bar.finished` =
//! `rgb(114,156,31)`, `bar.back` = grey23 = `rgb(58,58,58)`; percentages are
//! magenta, remaining time cyan.
//!
//! ```
//! use rich_rs::progress::ProgressBar;
//!
//! let mut bar = ProgressBar::new(100);
//! bar.set_description("Loading");
//! bar.advance(50);
//! let segments = bar.render(80);
//! assert!(segments.iter().any(|s| s.text.contains("Loading")));
//! ```

use std::time::{Duration, Instant};

use crate::{
    segment::Segment,
    style::{BasicColor, Color, Style},
};

/// Rich's `PULSE_SIZE` — cells in one pulse animation cycle.
const PULSE_SIZE: usize = 20;

/// `bar.back` — grey23.
fn back_style() -> Style {
    Style {
        fg: Some(Color::Rgb(58, 58, 58)),
        ..Style::default()
    }
}

/// `bar.complete`.
fn complete_style() -> Style {
    Style {
        fg: Some(Color::Rgb(249, 38, 114)),
        ..Style::default()
    }
}

/// `bar.finished`.
fn finished_style() -> Style {
    Style {
        fg: Some(Color::Rgb(114, 156, 31)),
        ..Style::default()
    }
}

/// `progress.percentage` — magenta.
fn percentage_style() -> Style {
    Style {
        fg: Some(Color::Named(BasicColor::Magenta)),
        ..Style::default()
    }
}

/// `progress.remaining` / `progress.elapsed` — cyan / yellow.
fn remaining_style() -> Style {
    Style {
        fg: Some(Color::Named(BasicColor::Cyan)),
        ..Style::default()
    }
}

/// A progress bar: total, completed count, description, and timing.
///
/// `total: None` renders rich's pulse animation instead of a fill bar.
#[derive(Clone, Debug)]
pub struct ProgressBar {
    total: Option<usize>,
    completed: usize,
    description: Option<String>,
    /// Bar width override; `None` = fill the available width.
    bar_width: Option<usize>,
    /// When work started (for elapsed/remaining); set on first [`advance`].
    started: Option<Instant>,
    /// Injected clock for tests (rich's `animation_time`); overrides `started`.
    elapsed: Option<Duration>,
}

impl Default for ProgressBar {
    fn default() -> Self {
        Self {
            total: Some(100),
            completed: 0,
            description: None,
            bar_width: None,
            started: None,
            elapsed: None,
        }
    }
}

impl ProgressBar {
    /// A bar with `total` steps, empty.
    pub fn new(total: usize) -> Self {
        Self {
            total: Some(total),
            ..Self::default()
        }
    }

    /// A pulsing bar (rich: `total=None`).
    pub fn pulse() -> Self {
        Self {
            total: None,
            ..Self::default()
        }
    }

    /// Set the description label. Chainable.
    pub fn set_description(&mut self, description: impl Into<String>) -> &mut Self {
        self.description = Some(description.into());
        self
    }

    /// Override the bar width. Chainable.
    pub fn set_bar_width(&mut self, width: usize) -> &mut Self {
        self.bar_width = Some(width);
        self
    }

    /// Inject elapsed time (test hook — mirrors rich's `animation_time`).
    pub fn set_elapsed(&mut self, elapsed: Duration) -> &mut Self {
        self.elapsed = Some(elapsed);
        self
    }

    /// Advance by `n` steps (clamped at `total`).
    pub fn advance(&mut self, n: usize) {
        if self.started.is_none() {
            self.started = Some(Instant::now());
        }
        self.completed = match self.total {
            Some(total) => (self.completed + n).min(total),
            None => self.completed + n,
        };
    }

    /// Set completion to `n` steps (clamped at `total`).
    pub fn advance_to(&mut self, n: usize) {
        if self.started.is_none() {
            self.started = Some(Instant::now());
        }
        self.completed = match self.total {
            Some(total) => n.min(total),
            None => n,
        };
    }

    /// Completed steps.
    pub fn completed(&self) -> usize {
        self.completed
    }

    /// Total steps, if known.
    pub fn total(&self) -> Option<usize> {
        self.total
    }

    /// Percentage complete in `0.0..=100.0` (rich's `percentage_completed`).
    pub fn percentage(&self) -> Option<f64> {
        let total = self.total?;
        if total == 0 {
            return Some(100.0);
        }
        let pct = (self.completed as f64 / total as f64) * 100.0;
        Some(pct.clamp(0.0, 100.0))
    }

    /// True when `completed >= total`.
    pub fn is_finished(&self) -> bool {
        self.total.is_some_and(|total| self.completed >= total)
    }

    /// Elapsed wall time (injected value wins, like rich's `animation_time`).
    pub fn elapsed(&self) -> Option<Duration> {
        if let Some(elapsed) = self.elapsed {
            return Some(elapsed);
        }
        self.started.map(|start| start.elapsed())
    }

    /// Estimated time remaining, from the current rate (rich's
    /// `task.time_remaining`); `None` when total is unknown or nothing has
    /// completed yet.
    pub fn time_remaining(&self) -> Option<Duration> {
        let (total, elapsed) = (self.total?, self.elapsed()?);
        // Rich's `speed` is None when elapsed is falsy (`(now - start) or
        // None`), so a zero elapsed has no rate yet either.
        let elapsed_secs = elapsed.as_secs_f64();
        if self.completed == 0 || total == 0 || elapsed_secs <= 0.0 {
            return None;
        }
        let rate = self.completed as f64 / elapsed_secs;
        // Rich: `estimate = ceil(remaining / speed)`.
        let left = ((total - self.completed) as f64 / rate).ceil();
        Some(Duration::from_secs_f64(left))
    }

    /// Render the pulse animation (rich's `_render_pulse`): `PULSE_SIZE`
    /// cells blended between the pulse and back colors, tiled and offset by
    /// elapsed time.
    fn render_pulse(&self, width: usize) -> Vec<Segment> {
        let fore = (249u8, 38u8, 114u8); // bar.pulse
        let back = (58u8, 58u8, 58u8); // bar.back
        let pulse: Vec<Segment> = (0..PULSE_SIZE)
            .map(|index| {
                let position = index as f64 / PULSE_SIZE as f64;
                let fade = 0.5 + (position * std::f64::consts::PI * 2.0).cos() / 2.0;
                let blend = |a: u8, b: u8| (a as f64 + (b as f64 - a as f64) * fade) as u8;
                Segment::styled(
                    "━",
                    Style {
                        fg: Some(Color::Rgb(
                            blend(fore.0, back.0),
                            blend(fore.1, back.1),
                            blend(fore.2, back.2),
                        )),
                        ..Style::default()
                    },
                )
            })
            .collect();
        let offset =
            (self.elapsed().map(|e| e.as_secs_f64()).unwrap_or(0.0) * 15.0) as usize % PULSE_SIZE;
        let mut out = Vec::with_capacity(width);
        for i in 0..width {
            out.push(pulse[(offset + i) % PULSE_SIZE].clone());
        }
        out
    }

    /// Render the fill bar alone (rich's `ProgressBar.__rich_console__`).
    fn render_bar(&self, width: usize) -> Vec<Segment> {
        if self.total.is_none() {
            return self.render_pulse(width);
        }
        let total = self.total.unwrap();
        let completed = self.completed.min(total);
        let is_finished = completed >= total;
        let complete_style = if is_finished {
            finished_style()
        } else {
            complete_style()
        };

        // Rich works in half-cells: `━` fills, `╸` is a right half-block.
        let complete_halves = (width * 2 * completed)
            .checked_div(total)
            .unwrap_or(width * 2);
        let bar_count = complete_halves / 2;
        let half_bar_count = complete_halves % 2;

        let mut segments = Vec::new();
        if bar_count > 0 {
            segments.push(Segment::styled(
                "━".repeat(bar_count),
                complete_style.clone(),
            ));
        }
        if half_bar_count > 0 {
            segments.push(Segment::styled("╸".repeat(half_bar_count), complete_style));
        }
        let mut remaining_bars = width - bar_count - half_bar_count;
        if remaining_bars > 0 {
            // Rich shows a `╺` left half-block where the fill ends mid-cell.
            if half_bar_count == 0 && bar_count > 0 {
                segments.push(Segment::styled("╺", back_style()));
                remaining_bars -= 1;
            }
            if remaining_bars > 0 {
                segments.push(Segment::styled("━".repeat(remaining_bars), back_style()));
            }
        }
        segments
    }

    /// Render the full progress line at `width` columns into segments:
    /// `description ━━━╸━━━ 45% 0:00:03` (description, bar, percentage,
    /// remaining — rich's default columns minus the spinner), cells joined by
    /// rich's unstyled pad space.
    pub fn render(&self, width: usize) -> Vec<Segment> {
        let mut segments = Vec::new();

        // Fixed-width columns first, so the bar gets whatever is left.
        let percentage = self
            .percentage()
            .map(|p| format!("{p:>3.0}%"))
            .unwrap_or_default();
        // rich's TimeRemainingColumn: "" when total is unknown (pulse bars),
        // "-:--:--" before a rate exists, else H:MM:SS.
        let remaining = if self.total.is_none() {
            String::new()
        } else {
            self.time_remaining()
                .map(format_duration)
                .unwrap_or_else(|| "-:--:--".to_string())
        };
        let percentage_col = if percentage.is_empty() {
            String::new()
        } else {
            format!(" {percentage}")
        };
        // rich's TimeRemainingColumn renders "" when total is unknown, so the
        // cell (and its pad space) disappears entirely — pulse bars end at the
        // bar, like rich's table with an empty cell.
        let remaining_col = if remaining.is_empty() {
            String::new()
        } else {
            format!(" {remaining}")
        };

        let fixed = percentage_col.chars().count() + remaining_col.chars().count();
        let description_col = match &self.description {
            Some(desc) if !desc.is_empty() => format!("{desc} "),
            _ => String::new(),
        };
        let desc_width = description_col.chars().count();

        let bar_width = self
            .bar_width
            .unwrap_or(width.saturating_sub(fixed + desc_width).max(1))
            .min(width.saturating_sub(fixed + desc_width).max(1));

        if !description_col.is_empty() {
            segments.push(Segment::plain(description_col));
        }
        segments.extend(self.render_bar(bar_width));
        // Rich's table joins cells with one unstyled pad space
        // (`Table.grid(padding=(0, 1))`); the cell itself carries its style —
        // including the right-align space of `{:>3.0f}` (" 50%", "100%").
        if !percentage_col.is_empty() {
            segments.push(Segment::plain(" "));
            segments.push(Segment::styled(percentage, percentage_style()));
        }
        if !remaining_col.is_empty() {
            segments.push(Segment::plain(" "));
            segments.push(Segment::styled(remaining, remaining_style()));
        }
        segments
    }
}

/// Format seconds as rich's `TimeRemainingColumn`: `H:MM:SS` (or `M:SS` when
/// under an hour and compact — we always use the full form).
fn format_duration(d: Duration) -> String {
    let secs = d.as_secs();
    let (minutes, seconds) = (secs / 60, secs % 60);
    let (hours, minutes) = (minutes / 60, minutes % 60);
    format!("{hours}:{minutes:02}:{seconds:02}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_bar_starts_empty() {
        let bar = ProgressBar::new(100);
        assert_eq!(bar.completed(), 0);
        assert_eq!(bar.percentage(), Some(0.0));
        assert!(!bar.is_finished());
    }

    #[test]
    fn advance_and_advance_to() {
        let mut bar = ProgressBar::new(10);
        bar.advance(3);
        assert_eq!(bar.completed(), 3);
        bar.advance(100); // clamps at total
        assert_eq!(bar.completed(), 10);
        assert!(bar.is_finished());

        let mut bar = ProgressBar::new(10);
        bar.advance_to(7);
        assert_eq!(bar.completed(), 7);
        bar.advance_to(99);
        assert_eq!(bar.completed(), 10);
    }

    #[test]
    fn percentage_clamps() {
        let mut bar = ProgressBar::new(200);
        bar.advance(50);
        assert_eq!(bar.percentage(), Some(25.0));
        let bar = ProgressBar::new(0);
        assert_eq!(bar.percentage(), Some(100.0));
    }

    #[test]
    fn bar_uses_rich_half_blocks() {
        // 50% of 10 = 5 full bars, no half.
        let mut bar = ProgressBar::new(10);
        bar.advance(5);
        let segs = bar.render_bar(10);
        assert_eq!(segs[0].text, "━━━━━");
        assert!(segs.iter().any(|s| s.text == "╺"));

        // 25% of 4: 10*2*1/4 = 5 halves → 2 full + 1 half (╸).
        let mut bar = ProgressBar::new(4);
        bar.advance(1);
        let segs = bar.render_bar(10);
        assert_eq!(segs[0].text, "━━");
        assert!(segs.iter().any(|s| s.text == "╸"));
    }

    #[test]
    fn finished_bar_uses_finished_style() {
        let mut bar = ProgressBar::new(4);
        bar.advance(4);
        let segs = bar.render_bar(4);
        assert!(segs[0].style.fg == Some(Color::Rgb(114, 156, 31)));
    }

    #[test]
    fn pulse_renders_when_total_unknown() {
        let mut bar = ProgressBar::pulse();
        let _ = bar.set_elapsed(Duration::from_secs(1));
        let segs = bar.render_pulse(40);
        assert_eq!(segs.len(), 40);
        assert!(segs.iter().all(|s| s.text == "━"));
    }

    #[test]
    fn full_line_has_description_percentage_and_time() {
        let mut bar = ProgressBar::new(100);
        bar.set_description("Downloading");
        bar.set_elapsed(Duration::from_secs(2));
        bar.advance(45);
        let line = crate::console::render(&bar.render(80));
        assert!(line.contains("Downloading"));
        assert!(line.contains("━"));
        assert!(line.contains("45%"));
        // 55 left at 22.5/s = 2.44s — rich ceils → 3s.
        assert!(line.contains("0:00:03"));
    }

    #[test]
    fn time_remaining_none_before_progress() {
        let mut bar = ProgressBar::new(10);
        bar.set_elapsed(Duration::from_secs(5));
        assert_eq!(bar.time_remaining(), None);
        bar.advance(5);
        assert!(bar.time_remaining().is_some());
    }

    #[test]
    fn format_duration_matches_rich() {
        assert_eq!(format_duration(Duration::from_secs(5)), "0:00:05");
        assert_eq!(format_duration(Duration::from_secs(65)), "0:01:05");
        assert_eq!(format_duration(Duration::from_secs(3661)), "1:01:01");
    }

    #[test]
    fn pulse_line_has_no_time_column() {
        // rich's TimeRemainingColumn renders "" when total is unknown.
        let bar = ProgressBar::pulse();
        let line = crate::console::render(&bar.render(40));
        assert_eq!(line.chars().filter(|&c| c == '━').count(), 40);
        assert!(!line.contains("-:--:--"));
        assert!(!line.contains('%'));
    }
}
