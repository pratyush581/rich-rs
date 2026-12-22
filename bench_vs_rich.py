"""Benchmark rich-rs vs rich 15: render a table to string.

Both libraries render the same 10k-row x 6-col table (and a small 100-row
one) at a fixed width; rich writes through Console(file=StringIO,
force_terminal=True), rich-rs renders to an ANSI string. timeit loop,
best-of-repeats per table.

Run inside the worktree venv:  python bench_vs_rich.py
"""

import io
import timeit
from importlib.metadata import version as pkg_version

from rich.console import Console as RichConsole
from rich.table import Table as RichTable

import rich_rs

COLS = 6
WIDTH = 100  # the natural 10k table fits at this width (no truncation)


def build_rich(rows: int) -> RichTable:
    table = RichTable(*[f"Column {j}" for j in range(COLS)])
    for i in range(rows):
        table.add_row(*[f"cell-{i}-{j}" for j in range(COLS)])
    return table


def build_rich_rs(rows: int) -> rich_rs.Table:
    table = rich_rs.Table()
    for j in range(COLS):
        table.add_column(f"Column {j}")
    for i in range(rows):
        table.add_row([f"cell-{i}-{j}" for j in range(COLS)])
    return table


def bench(rows: int, number: int, repeat: int) -> tuple[float, float]:
    """Return (rich ms, rich-rs ms) per table render — best of repeats."""
    rt = build_rich(rows)
    buf = io.StringIO()
    console = RichConsole(file=buf, width=WIDTH, force_terminal=True)

    def run_rich() -> None:
        console.print(rt)

    rs = build_rich_rs(rows)

    def run_rich_rs() -> str:
        return rs.render(WIDTH)

    t_rich = min(timeit.repeat(run_rich, number=number, repeat=repeat)) / number * 1e3
    t_rs = min(timeit.repeat(run_rich_rs, number=number, repeat=repeat)) / number * 1e3
    return t_rich, t_rs


def main() -> None:
    print(f"rich {pkg_version('rich')} vs rich-rs {rich_rs.__version__} — table render @ width {WIDTH}")
    for rows, number, repeat in ((100, 200, 7), (10_000, 5, 7)):
        t_rich, t_rs = bench(rows, number, repeat)
        speedup = t_rich / t_rs if t_rs else float("inf")
        print(
            f"{rows:>6} rows x {COLS} cols:  "
            f"rich {t_rich:9.2f} ms  |  rich-rs {t_rs:8.2f} ms  |  {speedup:6.1f}x faster"
        )


if __name__ == "__main__":
    main()