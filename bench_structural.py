"""Bench Panel / Tree / Columns against rich 15.

Run with the venv active:  python bench_structural.py
Prints rich vs rich-rs milliseconds and the speedup, best-of-N.
"""

import time

from rich.console import Console as RichConsole
from rich.panel import Panel as RichPanel
from rich.tree import Tree as RichTree
from rich.columns import Columns as RichColumns

import rich_rs

WIDTH = 100
N = 50


def best_of(fn, n=N):
    best = float("inf")
    for _ in range(n):
        t0 = time.perf_counter()
        fn()
        best = min(best, time.perf_counter() - t0)
    return best * 1000.0  # ms


def bench_panel():
    rich_console = RichConsole(record=True, width=WIDTH, force_terminal=False)
    rich_panel = RichPanel("body text " * 5, title="Bench", subtitle="Sub")

    def rich_run():
        rich_console.print(rich_panel)

    panel = rich_rs.Panel("body text " * 5)
    panel.set_title("Bench")
    panel.set_subtitle("Sub")

    def rs_run():
        panel.render(WIDTH)

    return best_of(rich_run), best_of(rs_run)


def bench_tree():
    def build_rich():
        t = RichTree("root")
        for i in range(20):
            branch = t.add(f"branch {i}")
            for j in range(3):
                branch.add(f"leaf {i}.{j}")
        return t

    rich_tree = build_rich()
    rich_console = RichConsole(record=True, width=WIDTH, force_terminal=False)

    def rich_run():
        rich_console.print(rich_tree)

    def build_rs():
        t = rich_rs.Tree("root")
        for i in range(20):
            branch = rich_rs.Tree(f"branch {i}")
            for j in range(3):
                branch.add(f"leaf {i}.{j}")
            t.add(branch)
        return t

    rs_tree = build_rs()

    def rs_run():
        rs_tree.render(WIDTH)

    return best_of(rich_run), best_of(rs_run)


def bench_columns():
    items = [f"item {i}" for i in range(60)]
    rich_cols = RichColumns(items, column_first=True)
    rich_console = RichConsole(record=True, width=WIDTH, force_terminal=False)

    def rich_run():
        rich_console.print(rich_cols)

    rs_cols = rich_rs.Columns(items, column_count=4)

    def rs_run():
        rs_cols.render(WIDTH)

    return best_of(rich_run), best_of(rs_run)


def main():
    for name, (rich_ms, rs_ms) in [
        ("Panel  (title+subtitle)", bench_panel()),
        ("Tree   (20x3 nested)", bench_tree()),
        ("Columns (60 items, 4 cols)", bench_columns()),
    ]:
        speedup = rich_ms / rs_ms if rs_ms else float("inf")
        print(f"{name}: rich {rich_ms:8.3f} ms  rich-rs {rs_ms:8.3f} ms  = {speedup:5.1f}x")


if __name__ == "__main__":
    main()