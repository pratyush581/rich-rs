"""Benchmark rich-rs vs rich 15: the dynamic renderables.

Three workloads, mirroring bench_vs_rich.py:
  1. a 10k-step progress bar at 50% rendered to a string — rich's default
     `Progress` columns vs `rich_rs.ProgressBar`,
  2. one spinner frame — rich's `Spinner` printed through a console vs
     `rich_rs.Spinner.render`,
  3. one live refresh — rich's `Live.refresh` (diff + frame) vs
     `rich_rs.Live.diff`.

rich writes through Console(file=StringIO, force_terminal=True); rich-rs
renders to an ANSI string (its thread drivers write to stdout). timeit loop,
best-of-repeats, ms per call + multiplier.

Run inside the worktree venv:  .venv/bin/python bench_dynamic.py
"""

import io
import timeit
from importlib.metadata import version as pkg_version

from rich.console import Console as RichConsole
from rich.live import Live as RichLive
from rich.progress import Progress as RichProgress
from rich.spinner import Spinner as RichSpinner

import rich_rs

WIDTH = 100
TOTAL = 10_000
DONE = TOTAL // 2


def bench_progress(number: int, repeat: int) -> tuple[float, float]:
    """Render the 10k-step bar (at 50%) to a string."""
    buf = io.StringIO()
    console = RichConsole(file=buf, width=WIDTH, force_terminal=True)
    progress = RichProgress(console=console)
    tid = progress.add_task("Downloading", total=TOTAL)
    progress.update(tid, completed=DONE)

    def run_rich() -> None:
        console.print(progress)

    bar = rich_rs.ProgressBar(TOTAL, "Downloading")
    bar.advance_to(DONE)

    def run_rich_rs() -> str:
        return bar.render(WIDTH)

    t_rich = min(timeit.repeat(run_rich, number=number, repeat=repeat)) / number * 1e3
    t_rs = min(timeit.repeat(run_rich_rs, number=number, repeat=repeat)) / number * 1e3
    return t_rich, t_rs


def bench_spinner(number: int, repeat: int) -> tuple[float, float]:
    """Render one spinner frame."""
    buf = io.StringIO()
    console = RichConsole(file=buf, width=WIDTH, force_terminal=True)
    spinner = RichSpinner("dots", "Working")

    def run_rich() -> None:
        console.print(spinner)

    rs = rich_rs.Spinner("Working")

    def run_rich_rs() -> str:
        return rs.render()

    t_rich = min(timeit.repeat(run_rich, number=number, repeat=repeat)) / number * 1e3
    t_rs = min(timeit.repeat(run_rich_rs, number=number, repeat=repeat)) / number * 1e3
    return t_rich, t_rs


def bench_live(number: int, repeat: int) -> tuple[float, float]:
    """One live refresh — the diffed frame rewrite."""
    buf = io.StringIO()
    console = RichConsole(file=buf, width=WIDTH, force_terminal=True)
    progress = RichProgress(console=console)
    tid = progress.add_task("Working", total=TOTAL)
    progress.update(tid, completed=DONE)
    # auto_refresh=False → start() registers the render hook without spawning
    # rich's refresh thread, so refresh() is the unit being timed.
    live = RichLive(progress, console=console, auto_refresh=False)
    live.start(refresh=False)

    def run_rich() -> None:
        live.refresh()

    bar = rich_rs.ProgressBar(TOTAL, "Working")
    bar.advance_to(DONE)
    live_rs = rich_rs.Live(WIDTH)
    live_rs.add(bar)

    def run_rich_rs() -> str:
        return live_rs.diff(WIDTH)

    t_rich = min(timeit.repeat(run_rich, number=number, repeat=repeat)) / number * 1e3
    live.stop()
    t_rs = min(timeit.repeat(run_rich_rs, number=number, repeat=repeat)) / number * 1e3
    return t_rich, t_rs


def main() -> None:
    print(
        f"rich {pkg_version('rich')} vs rich-rs {rich_rs.__version__}"
        f" — dynamic renderables @ width {WIDTH}"
    )
    for name, bench, number in (
        ("progress bar 10k/50%", bench_progress, 1_000),
        ("spinner frame", bench_spinner, 2_000),
        ("live refresh (diff)", bench_live, 1_000),
    ):
        t_rich, t_rs = bench(number, 7)
        speedup = t_rich / t_rs if t_rs else float("inf")
        print(
            f"{name:>20}:  rich {t_rich:9.2f} ms  |  rich-rs {t_rs:8.2f} ms"
            f"  |  {speedup:6.1f}x faster"
        )


if __name__ == "__main__":
    main()