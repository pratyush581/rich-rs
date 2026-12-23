"""Markdown renderable: rich_rs.Markdown, console.print(Markdown), render_markdown."""

import re

import pytest

import rich_rs

ANSI = re.compile(r"\x1b\[[0-9;]*m|\x1b\]8;;[^\x1b]*\x1b\\")


def strip(s: str) -> str:
    """Remove SGR and OSC-8 escapes."""
    return ANSI.sub("", s)


def test_heading_bold_underline():
    out = rich_rs.Markdown("# Title").render(40)
    assert "Title" in out
    assert "\x1b[1;4m" in out


def test_heading_levels_differ():
    h1 = rich_rs.Markdown("# A").render(40)
    h2 = rich_rs.Markdown("## B").render(40)
    assert h1 != h2
    assert "\x1b[1;4;35m" in h2


def test_emphasis():
    out = rich_rs.Markdown("**b** *i* ~~s~~").render(40)
    assert "\x1b[1m" in out
    assert "\x1b[3m" in out
    assert "\x1b[9m" in out


def test_inline_code():
    out = rich_rs.Markdown("use `code` here").render(40)
    assert "\x1b[1;36;40m" in out
    assert "code" in out


def test_code_block_highlight_and_dim():
    hot = rich_rs.Markdown("```python\nprint(1)\n```").render(40)
    assert "print" in hot
    assert "48;2;" in hot  # theme background
    cold = rich_rs.Markdown("```klingon\nqapla\n```").render(40)
    assert "\x1b[2m" in cold
    assert "qapla" in cold


def test_list_markers():
    out = rich_rs.Markdown("- one\n- two").render(40)
    assert "\x1b[1m • \x1b[0m" in out
    ordered = rich_rs.Markdown("1. first").render(40)
    assert "\x1b[36m 1 \x1b[0m" in ordered


def test_task_list():
    out = rich_rs.Markdown("- [x] done\n- [ ] todo").render(40)
    plain = strip(out)
    assert "☑ done" in plain
    assert "☐ todo" in plain


def test_blockquote():
    out = rich_rs.Markdown("> quoted").render(40)
    assert "\x1b[2m┃ quoted" in out


def test_link_osc8():
    out = rich_rs.Markdown("[a link](https://example.com)").render(40)
    assert "\x1b]8;;https://example.com\x1b\\" in out
    assert "\x1b[4;34ma link" in out


def test_table_frame():
    src = "| a | b |\n|---|---|\n| 1 | 2 |\n"
    out = rich_rs.Markdown(src).render(40)
    plain = strip(out)
    assert "┌" in plain
    assert "a" in plain and "1" in plain


def test_wraps_at_width():
    src = "word " * 30
    plain = strip(rich_rs.Markdown(src).render(20))
    lines = plain.splitlines()
    assert len(lines) > 1
    assert all(len(line) <= 20 for line in lines)


def test_render_markdown_pyfunction():
    out = rich_rs.render_markdown("**hi**", 40)
    assert "\x1b[1m" in out
    assert "hi" in out


def test_render_markdown_default_width():
    out = rich_rs.render_markdown("# hi")
    assert "hi" in out


def test_console_print_markdown(monkeypatch, capfd):
    monkeypatch.setenv("COLUMNS", "40")
    console = rich_rs.Console()
    console.print(rich_rs.Markdown("# Printed"))
    out = capfd.readouterr().out
    assert "Printed" in out
    assert "\x1b[1;4m" in out


def test_console_print_still_rejects_other_types():
    console = rich_rs.Console()
    with pytest.raises(TypeError):
        console.print(123)