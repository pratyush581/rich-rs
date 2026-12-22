# rich-rs

**Python's `rich`, rebuilt in Rust.** Tables 19.8× faster, syntax highlighting 2.9× faster, markup rendered with the GIL released — one abi3 wheel per platform, covering Python 3.8 → 3.14.

[![CI](https://github.com/pratyush581/rich-rs/actions/workflows/CI.yml/badge.svg)](https://github.com/pratyush581/rich-rs/actions/workflows/CI.yml)
[![PyPI](https://img.shields.io/pypi/v/rich-rs)](https://pypi.org/project/rich-rs/)
![Python](https://img.shields.io/badge/python-3.8%20%E2%86%92%203.14-blue)
[![License: MIT OR Apache-2.0](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue)](#license)

`rich` (647M downloads/month) powers every modern Python CLI — and its hot
paths are pure Python. `rich-rs` rewrites the rendering core in Rust: the
markup you already know, plus table and syntax rendering, measured against
`rich` itself.

```pycon
>>> import rich_rs as rich
>>> console = rich.Console()
>>> console.print("[bold red]hello[/] [link=https://example.com]world[/link]")
```

## Benchmarks

Apple M1 Max, release builds. Reproduce with `bench_vs_rich.py` and
`bench_syntax.py` in the repo, and `cargo bench` for the rust core.

| Workload | rich 15.0.0 | rich-rs 0.1.0 | Speedup |
|---|---|---|---|
| Render a 10k×6 table (width 100) | 1754 ms | 88.5 ms | **19.8×** |
| Render a 100×6 table | 18.1 ms | 1.1 ms | **16.1×** |
| Highlight a 5,280-line Python file | ~330 ms | ~116 ms | **2.9×** |
| Parse 100k markup tokens | — | 5.1 ms | rust core |
| Render 100k styled segments | — | 3.3 ms | rust core |

Honest caveats: the syntax number includes `rich`'s full render path (gutter,
wrap, export) — tokenize-only comparisons run higher. And syntax highlighting
wants a release build: debug builds are ~6× slower (Onig regexes).

## Install

```bash
pip install rich-rs        # wheel for your platform: macOS, Linux (glibc + musl), Windows
pip uninstall rich-rs      # done
```

One wheel per platform covers **Python 3.8 through 3.14** (abi3), including
free-threaded (no-GIL) builds — the console is `Send + Sync`, so it works
where pure-Python `rich` serializes on the GIL.

From source (needs Rust + [maturin](https://www.maturin.rs)):

```bash
git clone https://github.com/pratyush581/rich-rs && cd rich-rs
maturin develop            # build + install into your venv
```

## Quickstart

### Markup

The full inline markup engine: styles, nesting, colors, links, escapes.

```pycon
>>> console.print("[bold underline #ff8800]warning:[/] disk at 91% [dim](see [/][link=https://example.com]logs[/][dim])[/]")
>>> console.print(r"\[literal brackets] and [italic]emphasis[/]")
```

Supported style grammar: attribute names (`bold`, `dim`, `italic`,
`underline`, `blink`, `reverse`, `hidden`, `strike`), the 16 basic colors and
`bright_*` variants, `#rrggbb`, `color(r,g,b)`, `color(n)` (256 palette),
`on <color>` backgrounds, `link=<url>` (OSC-8 hyperlinks), and `\[` escapes.
Unknown tags render literally — exactly like `rich`.

### Tables

```pycon
>>> t = rich.Table()
>>> t.add_column("crate"); t.add_column("speedup")
>>> t.add_row(["rich-rs tables", "19.8x"])
>>> t.add_row(["syntax highlighting", "2.9x"])
>>> console.print(t)          # or t.render(width) for the ANSI string
```

Rich-style frame (`┌─┬┐ │ ├┼┤ └─┴┘`), bold headers, dim borders, centered
title (`set_title`), header toggle (`show_header`), width-clamped columns with
`…` truncation.

### Syntax highlighting

Powered by [syntect](https://github.com/trishume/syntect) — Sublime Text
grammars, the same engine behind fast editors — with the embedded
`base16-ocean.dark` theme:

```pycon
>>> console.print_code(open("big.py").read(), "python")
>>> styled = rich.highlight(code, "python")   # ANSI string, embed anywhere
```

Unknown languages degrade to plain text instead of raising.

## What's in the box

| Feature | Status |
|---|---|
| Inline markup (styles, colors, links, escapes) | ✅ |
| Tables (frame, headers, title, truncation) | ✅ |
| Syntax highlighting (syntect, ~100 languages) | ✅ |
| `Send + Sync` console — GIL-free rendering, free-threaded ready | ✅ |
| abi3 wheels: Python 3.8–3.14, 5 platforms | ✅ |
| Panels, trees, columns | 🔜 next |
| Progress bars, spinners, live display | 🔜 |
| Markdown-in-terminal (comrak) | 🔜 |
| Prompts, file dialogs | 🔜 |

`rich-rs` aims to be the fast subset, not a 1:1 clone: `import rich_rs as
rich` covers the rendering paths programs actually hit, with `rich`-compatible
behavior where it matters (markup semantics, literal fallbacks, table frames).
Everything is MIT OR Apache-2.0.

## Why Rust?

- **Speed where it counts** — table layout and markup parsing are CPU-bound;
  Rust turns `rich`'s slowest paths into microseconds.
- **The GIL is optional** — the console holds no Python objects during render
  (`Box<dyn Write + Send + Sync>`), so rendering parallelizes on free-threaded
  CPython and in threaded servers.
- **One wheel, every Python** — abi3 means a single `cp38-abi3` wheel per
  platform instead of one per minor version.
- **Better highlighter** — syntect's Onig-powered Sublime grammars beat
  Pygments on both speed and language coverage; the theme data ships inside
  the wheel (+638 KB).

## Development

```bash
uv venv && . .venv/bin/activate
uv pip install rich pytest          # rich = the benchmark incumbent
maturin develop
cargo test                          # 41 rust tests
pytest tests/ -q                    # 17 python tests
cargo bench                         # criterion: markup + render + syntax
python bench_vs_rich.py             # table + syntax vs rich 15
```

CI runs fmt, clippy (`-D warnings`), the rust tests, a wheel build, and the
python tests on every push; `v*` tags build the 5-platform wheel matrix and
publish to PyPI + GitHub Releases.

## License

MIT OR Apache-2.0 — your choice.