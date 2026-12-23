# rich-rs

[![PyPI](https://img.shields.io/pypi/v/rich-rs)](https://pypi.org/project/rich-rs/)
![Python](https://img.shields.io/badge/python-3.8%20%E2%86%92%203.14-blue)
[![License: MIT OR Apache-2.0](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue)](#license)
[![CI](https://github.com/pratyush581/rich-rs/actions/workflows/CI.yml/badge.svg)](https://github.com/pratyush581/rich-rs/actions/workflows/CI.yml)

![Tables](docs/images/table.png)

**Python's `rich`, rebuilt in Rust.** The markup you already know — plus
tables, syntax highlighting, markdown, progress bars, spinners, live
displays, panels, trees, columns, and prompts — with the rendering core in
Rust: **tables 19.8× faster, progress 30× faster, GIL-free dynamic threads**,
one abi3 wheel per platform covering Python 3.8 → 3.14.

```pycon
>>> import rich_rs as rich
>>> console = rich.Console()
>>> console.print("[bold red]hello[/] [link=https://example.com]world[/link]")
```

`rich` (647M downloads/month) powers every modern Python CLI — and its hot
paths are pure Python. `rich-rs` rewrites the rendering core in Rust and aims
to be the fast subset, not a 1:1 clone: `import rich_rs as rich` covers the
rendering paths programs actually hit, with `rich`-compatible behavior where
it matters (markup semantics, literal fallbacks, table frames, markdown
styling). Everything is MIT OR Apache-2.0.

## See it

Every image below is rendered by the library itself — the demo scripts live in
[`scripts/demos/`](scripts/demos), and [`scripts/make_docs_images.py`](scripts/make_docs_images.py)
turns their real output into these PNGs. The GIF is recorded from a terminal
with [VHS](https://github.com/charmbracelet/vhs) (`scripts/demos.tape`).

### Markup

The full inline markup engine: styles, nesting, the 16 basic colors plus
`bright_*`, `#rrggbb`, `color(r,g,b)`, `color(n)` (256 palette), `on <color>`
backgrounds, OSC-8 hyperlinks, and `\[` escapes. Unknown tags render
literally — exactly like `rich`.

![Markup](docs/images/markup.png)

### Tables

Rich-style frame (`┌─┬┐ │ ├┼┤ └─┴┘`), bold headers, dim borders, centered
titles (`set_title`), header toggle, markup-styled cells with `…` truncation
on over-wide columns.

![Table](docs/images/table.png)

### Markdown

[comrak](https://github.com/okaneco/comrak)-parsed and rich-styled:
per-level headings, bold/italic/strikethrough, inline code, fenced code
(syntax-highlighted when the language is known), lists + tasklists,
blockquotes, OSC-8 links, thematic breaks, and GFM tables.

![Markdown](docs/images/markdown.png)

### Syntax highlighting

Powered by [syntect](https://github.com/trishume/syntect) — Sublime Text
grammars, the same engine behind fast editors — with the embedded
`base16-ocean.dark` theme. Unknown languages degrade to plain text instead of
raising.

![Syntax](docs/images/syntax.png)

### Panels, trees, columns

Rounded or square panels with centered titles, trees with rich's guide
characters (`├──`, `└──`, `│`) or an ASCII fallback, and column-first
multi-column layouts.

![Panels, trees, columns](docs/images/structural.png)

### Progress, spinners, live

Dynamic renderables driven by Rust threads that **never take the GIL** —
`rich` animates from a Python refresh thread; ours spin in Rust while Python
keeps working (free-threaded-ready by construction). Bar, percentage and ETA
mirror `rich` exactly: `━`/`╸`/`╺` half-cells, the cosine-blend pulse for
unknown totals, right-aligned percentages, and `ceil`-rounded ETAs.

![Dynamic](docs/images/dynamic.gif)

### Prompts

```pycon
>>> p = rich.Prompt()
>>> name = p.ask("Your name?", default="anon")            # empty → default
>>> ok = p.confirm("Continue?", default=True)             # y/n, case-insensitive
>>> path = p.ask_path("Config?", default="~/.config/app.toml")  # ~ + exists check
>>> choice = p.ask("Mode?", choices=["fast", "slow"])     # canonical choice back
```

## Install

```bash
pip install rich-rs        # wheel for your platform: macOS, Linux (glibc + musl), Windows
pip uninstall rich-rs      # done
```

One wheel per platform covers **Python 3.8 through 3.14** (abi3), including
free-threaded (no-GIL) builds — the console is `Send + Sync`, and the
spinner/live driver threads never take the GIL, so rendering parallelizes
where pure-Python `rich` serializes.

From source (needs Rust + [maturin](https://www.maturin.rs)):

```bash
git clone https://github.com/pratyush581/rich-rs && cd rich-rs
maturin develop            # build + install into your venv
```

## Quickstart

```pycon
>>> console.print(rich.Markdown(open("README.md").read()))
>>> console.print_code(open("big.py").read(), "python")
>>> t = rich.Table(); t.add_column("crate"); t.add_column("speedup")
>>> t.add_row(["rich-rs tables", "19.8x"]); console.print(t)
>>> console.print(rich.Panel("hello").set_title("Greeting").set_subtitle("v0.2"))
>>> tree = rich.Tree("root"); tree.add("child"); console.print(tree)
>>> console.print(rich.Columns(["a", "b", "c", "d"], column_count=2))
>>> bar = rich.ProgressBar(10_000, "Parsing"); bar.advance(5_000); console.print(bar)
```

Supported style grammar: attribute names (`bold`, `dim`, `italic`,
`underline`, `blink`, `reverse`, `hidden`, `strike`), the 16 basic colors and
`bright_*` variants, `#rrggbb`, `color(r,g,b)`, `color(n)` (256 palette),
`on <color>` backgrounds, `link=<url>` (OSC-8 hyperlinks), and `\[` escapes.

## Benchmarks

Apple M1 Max, release builds. Reproduce with `bench_vs_rich.py`,
`bench_syntax.py`, `bench_markdown.py`, `bench_structural.py`, and
`bench_dynamic.py` in the repo, and `cargo bench` for the rust core.

| Workload | rich 15.0.0 | rich-rs | Speedup |
|---|---|---|---|
| Render a 10k×6 table (width 100) | 1754 ms | 88.5 ms | **19.8×** |
| Render a 100×6 table | 18.1 ms | 1.1 ms | **16.1×** |
| Render a 10k-step progress bar (width 100) | 0.20 ms | 0.01 ms | **30.2×** |
| One spinner frame | 0.03 ms | 0.00 ms | **15.2×** |
| One Live refresh (ANSI diff) | 0.22 ms | 0.01 ms | **28.3×** |
| Render a 236-line markdown doc | 18.96 ms | 5.25 ms | **3.6×** |
| Panel (title + subtitle) | 0.088 ms | 0.022 ms | **4.1×** |
| Tree (20×3 nested) | 1.624 ms | 0.140 ms | **11.6×** |
| Columns (60 items, 4 cols) | 2.509 ms | 0.132 ms | **19.0×** |
| Highlight a 5,280-line Python file | ~330 ms | ~116 ms | **2.9×** |
| Parse 100k markup tokens | — | 5.1 ms | rust core |
| Render 100k styled segments | — | 3.3 ms | rust core |

Honest caveats: the syntax and markdown numbers include `rich`'s full render
path (gutter, wrap, export) — tokenize-only comparisons run higher. Rust-core
rows have no `rich` counterpart. And onig-backed highlighting wants a release
build: debug builds are ~6× slower.

## What's in the box

| Feature | Status |
|---|---|
| Inline markup (styles, colors, links, escapes) | ✅ |
| Tables (frame, headers, title, markup cells, truncation) | ✅ |
| Syntax highlighting (syntect, ~100 languages) | ✅ |
| Markdown (comrak: headings, lists, quotes, tables, code) | ✅ |
| Progress bars, spinners, live displays (GIL-free threads) | ✅ |
| Prompts (ask / confirm / ask_path, validation, choices) | ✅ |
| `Send + Sync` console — GIL-free rendering, free-threaded ready | ✅ |
| abi3 wheels: Python 3.8–3.14, 5 platforms | ✅ |
| Panels, trees, columns | ✅ |
| Word-wrap / scrollbar renderables | 🔜 |

## Why Rust?

- **Speed where it counts** — layout, parsing, and highlighting are
  CPU-bound; Rust turns `rich`'s slowest paths into microseconds.
- **The GIL is optional** — spinner and live driver threads render in Rust
  without touching Python, and the console holds no Python objects during
  render (`Box<dyn Write + Send + Sync>`).
- **One wheel, every Python** — abi3 means a single `cp38-abi3` wheel per
  platform instead of one per minor version.
- **Better highlighter** — syntect's Onig-powered Sublime grammars beat
  Pygments on speed and coverage; theme data ships inside the wheel.

## Development

```bash
uv venv && . .venv/bin/activate
uv pip install rich pytest          # rich = the benchmark incumbent
maturin develop
cargo test                          # 123 rust tests + doctests
pytest tests/ -q                    # 84 python tests
cargo bench                         # criterion: markup, render, syntax, progress, live
python bench_vs_rich.py             # table + syntax vs rich 15
python bench_markdown.py            # markdown vs rich 15
python bench_dynamic.py             # progress + spinner + live vs rich 15
python bench_structural.py          # panel + tree + columns vs rich 15
python scripts/make_docs_images.py  # regenerate the README screenshots
vhs scripts/demos.tape              # re-record the dynamic GIF
```

CI runs fmt, clippy (`-D warnings`), the rust tests, a wheel build, and the
python tests on every push; `v*` tags build the 4-platform wheel matrix and
publish to PyPI + GitHub Releases (the macOS x86_64 wheel is built locally —
cross-compiling it in CI lands in the free-tier preemption zone every time;
see the comment in `release.yml`).

## License

MIT OR Apache-2.0 — your choice.