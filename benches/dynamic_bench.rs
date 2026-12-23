//! Criterion benches for the dynamic renderables.
//!
//! Bench target = separate crate → reference through `rich_rs::`, not `crate::`.

use criterion::{Criterion, criterion_group, criterion_main};
use rich_rs::live::{Live, LiveRenderable};
use rich_rs::progress::ProgressBar;
use rich_rs::spinner::Spinner;
use std::hint::black_box;

/// Progress bar layout: render a 10k-step bar at 50% and ANSI-encode it,
/// plus the pulse path (rich: `total=None`).
fn progress_layout(c: &mut Criterion) {
    let mut bar = ProgressBar::new(10_000);
    bar.set_description("Downloading");
    bar.advance(5_000);
    c.bench_function("progress_render_80", |b| {
        b.iter(|| rich_rs::console::render(black_box(&bar.render(80))))
    });

    let pulse = ProgressBar::pulse();
    c.bench_function("progress_pulse_40", |b| {
        b.iter(|| rich_rs::console::render(black_box(&pulse.render(40))))
    });
}

/// One spinner frame: frame char + label, styled and encoded.
fn spinner_frame(c: &mut Criterion) {
    let spinner = Spinner::new("dots", "Working");
    c.bench_function("spinner_frame", |b| {
        b.iter(|| rich_rs::console::render(black_box(&spinner.render_frame(0))))
    });
}

/// Live diff: the full-frame rewrite (cursor-home + clear-below + frame).
fn live_diff(c: &mut Criterion) {
    let bar = ProgressBar::new(100);
    let mut live = Live::new(80);
    live.add(LiveRenderable::progress(bar));
    c.bench_function("live_diff_string", |b| {
        b.iter(|| black_box(live.diff_string(None)))
    });
}

criterion_group!(benches, progress_layout, spinner_frame, live_diff);
criterion_main!(benches);
