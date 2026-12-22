//! Criterion benches: markup parsing and ANSI rendering vs the rust core.

use criterion::{Criterion, criterion_group, criterion_main};

/// A markup document with ~100k tokens.
fn markup_doc() -> String {
    let mut s = String::new();
    for i in 0..12_000 {
        s.push_str(&format!(
            "[bold red]word{i}[/] [italic][link=https://example.com/{i}]link{i}[/link][/italic] "
        ));
    }
    s
}

fn bench_markup_parse(c: &mut Criterion) {
    let doc = markup_doc();
    c.bench_function("markup_parse_100k_tokens", |b| {
        b.iter(|| rich_rs::markup::parse(&doc));
    });
}

fn bench_ansi_render(c: &mut Criterion) {
    let segs = rich_rs::markup::parse(&markup_doc());
    c.bench_function("ansi_render_100k_segments", |b| {
        b.iter(|| rich_rs::console::render(&segs));
    });
}

criterion_group!(benches, bench_markup_parse, bench_ansi_render);
criterion_main!(benches);
