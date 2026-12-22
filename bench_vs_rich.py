"""Bench: rich 15.0 (Pygments) vs rich-rs (syntect) on a ~5k-line Python file.

rich side times `rich.Syntax` rendering into a recording console (tokenize +
ANSI render + export). rich-rs side times `rich_rs.highlight` (highlight +
ANSI render, GIL released). Same source, same job; the multiplier is what the
engine swap buys.

Run (release build — debug makes syntect's onig regexes crawl):
  . .venv/bin/activate && maturin develop --release && python bench_vs_rich.py
"""

import io
import timeit
from importlib.metadata import version as pkg_version

from rich.console import Console
from rich.syntax import Syntax

import rich_rs as rich_rs

rich_version = pkg_version("rich")

BLOCK = '''class Widget{I}:
    """A widget."""

    def __init__(self, name: str = 'w{I}'):
        self.name = name
        self.items: list[str] = []

    def add(self, item) -> None:
        # store the item when present
        if item is not None:
            self.items.append(item)

    def count(self) -> int:
        return len(self.items)


'''


def big_python() -> str:
    return "".join(BLOCK.replace("{I}", str(i)) for i in range(330))


def main() -> None:
    code = big_python()
    lines = code.count("\n")
    print(f"source: {lines} lines, {len(code)} bytes")
    print(f"rich {rich_version} (pygments) vs rich-rs (syntect)\n")

    # --- rich: Syntax render into a recording console ---
    def rich_run():
        console = Console(record=True, width=200, file=io.StringIO())
        console.print(Syntax(code, "python", theme="monokai", line_numbers=False))
        return console.export_text()

    n = 5
    t_rich = min(timeit.repeat(rich_run, number=n, repeat=5)) / n

    # --- rich-rs: highlight + ANSI render ---
    def rs_run():
        return rich_rs.highlight(code, "python")

    t_rs = min(timeit.repeat(rs_run, number=n, repeat=5)) / n

    # Note: rich 15's Syntax ctor is lazy — pygments tokenization happens
    # during render, so the full-path numbers above are the honest compare.

    print(f"rich   (Syntax + export_text): {t_rich * 1000:8.2f} ms")
    print(f"rich-rs (highlight + ansi)   : {t_rs * 1000:8.2f} ms")
    print(f"multiplier: {t_rich / t_rs:.1f}x faster")


if __name__ == "__main__":
    main()