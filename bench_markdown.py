"""Bench: render a large markdown doc with rich vs rich-rs.

Builds a ~200-line markdown document (headings, lists, code fences,
quotes, links, tables), renders it with rich's Markdown + Console
(record_only) and with rich_rs.Markdown, and reports best-of-N ms
plus the multiplier.
"""

import io
import timeit

from rich.console import Console
from rich.markdown import Markdown

import rich_rs

WIDTH = 100
NUMBER = 50
REPEAT = 7

BASE_DOC = """\
# The Rich-Rs Markdown Benchmark Document

This document exercises every construct the renderers support, in
the middle of **bold** text with *italic* emphasis, ~~strikethrough~~,
inline `code`, and a [link to the spec](https://commonmark.org).

## Lists

1. First ordered item
2. Second ordered item
3. Third ordered item

- Bullet one
- Bullet two with **bold** and `code` inside
- Bullet three

- [x] Completed task
- [ ] Incomplete task

## Quotes

> This is a blockquote, and it is fairly long so that the
> wrapping code has something to chew on at this width.
>
> It contains a nested list:
>
> - deeply nested bullet
> - another deeply nested bullet

## Code

```python
def fib(n: int) -> int:
    \"\"\"Return the n-th Fibonacci number.\"\"\"
    if n < 2:
        return n
    return fib(n - 1) + fib(n - 2)
```

```klingon
qapla Qapla' — a language syntect does not know,
so the block falls back to dim plain text.
```

## Tables

| Feature | Status | Speed |
|---------|--------|-------|
| Tables | done | 19.8x |
| Syntax highlighting | done | 2.9x |
| Markup | done | — |
| Markdown | done | — |

## More prose

The quick brown fox jumps over the lazy dog. The quick brown
fox jumps over the lazy dog. The quick brown fox jumps over
the lazy dog. The quick brown fox jumps over the lazy dog.

---

![An image](https://example.com/image.png)

### Final notes

Both renderers produce styled terminal output from the same
source; this benchmark times the *rendering* step only, with no
I/O, so the comparison is apples to apples.
"""


def build_doc() -> str:
    """Base document plus generated appendices, ~200 lines total."""
    parts = [BASE_DOC]
    parts.append("## Appendix A — Changelog\n")
    for i in range(1, 61):
        parts.append(
            f"- Release {i}: fixed a bug in module `m{i % 7}`,"
            f" added feature **f{i % 5}** with `api_{i % 3}`"
        )
    parts.append("\n## Appendix B — Dataset\n")
    parts.append("| idx | name | value |")
    parts.append("|-----|------|-------|")
    for i in range(1, 101):
        parts.append(f"| {i} | item-{i} | {(i * 7919) % 1000} |")
    return "\n".join(parts)


DOC = build_doc()


def bench_rich() -> str:
    console = Console(record=True, width=WIDTH, file=io.StringIO())
    console.print(Markdown(DOC))
    return console.export_text(styles=True)


def bench_rich_rs() -> str:
    return rich_rs.Markdown(DOC).render(WIDTH)


def best_of(fn) -> float:
    return min(timeit.repeat(fn, number=NUMBER, repeat=REPEAT)) / NUMBER * 1e3


def main() -> None:
    rich_ms = best_of(bench_rich)
    rs_ms = best_of(bench_rich_rs)
    lines = len(DOC.splitlines())
    print(f"markdown doc: {lines} lines @ width {WIDTH}, "
          f"best-of-{NUMBER}x{REPEAT}")
    print(f"rich 15.0.0  : {rich_ms:8.3f} ms")
    print(f"rich-rs      : {rs_ms:8.3f} ms")
    if rs_ms > 0:
        print(f"multiplier   : {rich_ms / rs_ms:6.2f}x (rich-rs vs rich)")
    # Sanity: both renderers emit the document's text.
    assert "Fibonacci" in bench_rich()
    assert "Fibonacci" in bench_rich_rs()
    assert "item-100" in bench_rich()
    assert "item-100" in bench_rich_rs()


if __name__ == "__main__":
    main()