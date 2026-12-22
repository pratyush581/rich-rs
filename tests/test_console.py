"""Smoke tests for the rich_rs python surface."""

import rich_rs as rich


def test_console_print_markup(capfd):
    c = rich.Console()
    c.print("[bold red]hello[/] world")
    out = capfd.readouterr().out
    assert "hello" in out
    assert "world" in out
    assert "\x1b[" in out  # ANSI styling present


def test_console_print_plain(capfd):
    c = rich.Console()
    c.print_plain("[not markup]")
    out = capfd.readouterr().out
    assert "[not markup]" in out


def test_console_width():
    c = rich.Console()
    assert c.width >= 20


def test_version():
    assert rich.__version__