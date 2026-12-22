"""Tests for the rich_rs.Table surface."""

import re

import pytest

import rich_rs as rich

ANSI = re.compile(r"\x1b\[[0-9;]*m")


def make_table():
    table = rich.Table()
    table.add_column("Name")
    table.add_column("Age")
    table.add_row(["Alice", "30"])
    table.add_row(["Bob", "9"])
    return table


def test_print_table_renders_frame(capfd):
    console = rich.Console()
    console.print(make_table())
    plain = ANSI.sub("", capfd.readouterr().out)
    assert "┌───────┬─────┐" in plain
    assert "│ Alice │ 30  │" in plain
    assert "└───────┴─────┘" in plain
    assert plain.endswith("\n")


def test_header_bold_and_borders_dim(capfd):
    console = rich.Console()
    console.print(make_table())
    out = capfd.readouterr().out
    assert "\x1b[1m" in out  # bold header
    assert "\x1b[2m" in out  # dim borders


def test_print_str_still_works(capfd):
    console = rich.Console()
    console.print("[bold red]hello[/] world")
    out = capfd.readouterr().out
    assert "hello" in out
    assert "\x1b[1;31m" in out


def test_print_plain_still_works(capfd):
    console = rich.Console()
    console.print_plain("[literal]")
    assert "[literal]" in capfd.readouterr().out


def test_print_rejects_other_types():
    console = rich.Console()
    with pytest.raises(TypeError):
        console.print(123)


def test_table_render_method():
    out = make_table().render(40)
    assert "┌───────┬─────┐" in out
    assert "Alice" in out


def test_narrow_console_truncates(capfd, monkeypatch):
    monkeypatch.setenv("COLUMNS", "12")
    console = rich.Console()
    assert console.width == 12
    console.print(make_table())
    out = capfd.readouterr().out
    plain = ANSI.sub("", out)
    assert "…" in plain
    for line in plain.splitlines():
        assert len(line) <= 12, f"line too wide: {line!r}"


def test_title_and_header_toggle():
    table = make_table()
    table.set_title("People")
    table.show_header(False)
    out = table.render(40)
    assert "People" in out
    assert "Name" not in out  # header hidden