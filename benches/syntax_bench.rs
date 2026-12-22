//! Criterion benches: syntect highlighting of a ~5k-line Python file.

use criterion::{Criterion, criterion_group, criterion_main};
use std::hint::black_box;

use rich_rs::syntax;

/// A ~5k-line Python file: classes with docstrings, methods, comments, and
/// type annotations — the kind of source a real highlighter sees.
fn big_python() -> String {
    const BLOCK: &str = "class Widget{I}:\n    \"\"\"A widget.\"\"\"\n\n    def __init__(self, name: str = 'w{I}'):\n        self.name = name\n        self.items: list[str] = []\n\n    def add(self, item) -> None:\n        # store the item when present\n        if item is not None:\n            self.items.append(item)\n\n    def count(self) -> int:\n        return len(self.items)\n\n\n";
    let mut s = String::new();
    for i in 0..330 {
        s.push_str(&BLOCK.replace("{I}", &i.to_string()));
        if s.len() > 200_000 {
            break;
        }
    }
    s
}

fn bench_highlight(c: &mut Criterion) {
    let code = big_python();
    c.bench_function("syntax_highlight_segments", |b| {
        b.iter(|| syntax::highlight(black_box(&code), "python"));
    });
    c.bench_function("syntax_highlight_to_ansi", |b| {
        b.iter(|| syntax::highlight_to_ansi(black_box(&code), "python"));
    });
}

criterion_group!(benches, bench_highlight);
criterion_main!(benches);
