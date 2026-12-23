"""Prompt pyclass: stdin-fed ask/confirm/ask_path (pipes dup'd onto fd 0)."""

import os

import pytest

import rich_rs


@pytest.fixture
def fed():
    """Feed text to Rust's stdin by dup'ing a pipe onto fd 0; restore after."""
    saved = []

    def feed(text: str) -> None:
        r, w = os.pipe()
        os.write(w, text.encode())
        os.close(w)
        old = os.dup(0)
        os.dup2(r, 0)
        saved.append((r, old))

    yield feed

    for r, old in saved:
        os.dup2(old, 0)
        os.close(r)
        os.close(old)


def test_ask_returns_input(capfd, fed):
    fed("alice\n")
    prompt = rich_rs.Prompt()
    assert prompt.ask("Name?") == "alice"
    assert "Name?" in capfd.readouterr().out


def test_ask_default(capfd, fed):
    fed("\n")
    prompt = rich_rs.Prompt()
    assert prompt.ask("Name?", default="bob") == "bob"
    assert "bob" in capfd.readouterr().out  # echoed


def test_ask_choices_canonical(capfd, fed):
    fed("APPLE\n")
    prompt = rich_rs.Prompt()
    assert prompt.ask("Fruit?", choices=["apple", "pear"]) == "apple"


def test_ask_choices_invalid_reaks(capfd, fed):
    fed("banana\napple\n")
    prompt = rich_rs.Prompt()
    assert prompt.ask("Fruit?", choices=["apple", "pear"]) == "apple"
    assert "Please select" in capfd.readouterr().out


def test_ask_validate(capfd, fed):
    fed("12\nabcd\n")
    prompt = rich_rs.Prompt()
    assert prompt.ask("Word?", validate=lambda s: len(s) >= 3) == "abcd"


def test_confirm(capfd, fed):
    fed("y\n")
    assert rich_rs.Prompt().confirm("Sure?") is True
    fed("n\n")
    assert rich_rs.Prompt().confirm("Sure?", default=True) is False


def test_confirm_default(capfd, fed):
    fed("\n")
    assert rich_rs.Prompt().confirm("Sure?", default=False) is False
    out = capfd.readouterr().out
    assert "(n)" in out
    assert "\x1b[1;36m" in out


def test_confirm_invalid_reaks(capfd, fed):
    fed("maybe\ny\n")
    assert rich_rs.Prompt().confirm("Sure?") is True
    assert "Please enter Y or N" in capfd.readouterr().out


def test_ask_path(capfd, fed, tmp_path):
    target = tmp_path / "x.txt"
    target.write_text("")
    fed(f"{target}\n")
    prompt = rich_rs.Prompt()
    assert prompt.ask_path("File?") == str(target)


def test_ask_path_tilde(capfd, fed):
    fed("~\n")
    prompt = rich_rs.Prompt()
    assert prompt.ask_path("File?") == os.path.expanduser("~")


def test_ask_path_missing_reaks(capfd, fed, tmp_path):
    fed(f"{tmp_path / 'nope'}\n{tmp_path}\n")
    prompt = rich_rs.Prompt()
    assert prompt.ask_path("File?") == str(tmp_path)