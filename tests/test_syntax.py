"""Tests for the syntax-highlighting surface (syntect engine)."""

import rich_rs as rich

PY = "def greet(name):\n    \"\"\"Docstring.\"\"\"\n    return f\"hi {name}\"\n"


def test_highlight_returns_ansi():
    out = rich.highlight(PY, "python")
    assert "def" in out
    assert "greet" in out
    assert "\x1b[" in out  # theme colors present
    assert out.endswith("\x1b[0m")


def test_highlight_plain_text_fallback():
    out = rich.highlight("just words", "not-a-language")
    assert out == "just words"  # no styling, no escapes


def test_highlight_unknown_language_empty_code():
    assert rich.highlight("", "python") == ""


def test_console_print_code(capfd):
    c = rich.Console()
    c.print_code(PY, "python")
    out = capfd.readouterr().out
    assert "greet" in out
    assert "\x1b[38;2;" in out  # truecolor fg from base16-ocean.dark


def test_console_print_code_plain_fallback(capfd):
    c = rich.Console()
    c.print_code("hello", "klingon")
    assert capfd.readouterr().out == "hello\n"