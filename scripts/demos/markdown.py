"""Demo: markdown - comrak parsing, rich styling."""
import rich_rs as rich

console = rich.Console()
doc = """# rich-rs

**Markdown** rendered by [comrak](https://github.com/okaneco/comrak),
styled by _Rust_ - headings, lists, quotes and code blocks.

- fast tables and syntax highlighting
- `inline code` and ~~strike~~
- links that actually work

```rust
fn main() {
    println!("hello from rust");
}
```

> Rendered at 3.6x the speed of pure-Python rich.
"""
console.print(rich.Markdown(doc))
