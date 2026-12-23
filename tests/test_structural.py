"""Panel, Tree, Columns — the structural renderables, against rich semantics."""

import re

import pytest

from rich_rs import Columns, Console, Panel, Tree

ANSI = re.compile(r"\x1b\[[0-9;]*m")


def strip(s: str) -> str:
    """Remove ANSI sequences so frame/guide assertions read the plain text."""
    return ANSI.sub("", s)


def printed(console: Console, obj, capfd) -> str:
    """console.print(obj), captured at the fd level."""
    console.print(obj)
    return capfd.readouterr().out


# --------------------------------------------------------------------------
# Panel
# --------------------------------------------------------------------------

class TestPanel:
    def test_rounded_frame_by_default(self):
        out = strip(Panel("Hello, World!").render(40))
        assert "╭" in out and "╰" in out and "│" in out
        assert "Hello, World!" in out

    def test_square_box(self):
        panel = Panel("boxy")
        panel.set_box("square")
        out = strip(panel.render(40))
        assert "┌" in out and "┐" in out and "╭" not in out

    def test_title_and_subtitle(self):
        panel = Panel("body")
        panel.set_title("Greeting")
        panel.set_subtitle("Farewell")
        out = strip(panel.render(40))
        assert "Greeting" in out and "Farewell" in out

    def test_padding_and_width(self):
        panel = Panel("x" * 30)
        panel.set_padding(2, 3)
        panel.set_width(20)
        out = strip(panel.render(60))
        # Fixed width 20 -> every frame line at most 20 columns.
        for line in out.splitlines():
            assert len(line) <= 20

    def test_truncation_at_width(self):
        out = strip(Panel("y" * 100).render(20))
        longest = max(len(line) for line in out.splitlines())
        assert longest <= 20

    def test_markup_in_content(self):
        out = strip(Panel("[bold]fat[/] content").render(40))
        assert "fat" in out and "content" in out

    def test_print_dispatch(self, capfd):
        out = printed(Console(), Panel("dispatched"), capfd)
        assert "dispatched" in out


# --------------------------------------------------------------------------
# Tree
# --------------------------------------------------------------------------

class TestTree:
    def test_root_has_no_guide(self):
        out = strip(Tree("root").render(80))
        assert "├" not in out

    def test_branch_guides(self):
        tree = Tree("root")
        tree.add("first")
        tree.add("second")
        out = strip(tree.render(80))
        assert "├── first" in out
        assert "└── second" in out

    def test_nested_indentation(self):
        tree = Tree("root")
        tree.add("first")
        sub = Tree("sub")
        sub.add("deep")
        tree.add(sub)
        tree.add("third")  # makes "sub" a middle child
        out = strip(tree.render(80))
        assert "├── sub" in out
        assert "│   └── deep" in out

    def test_ascii_guide(self):
        tree = Tree("root")
        tree.with_ascii_guide(True)
        tree.add("first")
        tree.add("second")
        out = strip(tree.render(80))
        assert "|-- first" in out
        assert "`-- second" in out

    def test_add_subtree(self):
        tree = Tree("root")
        sub = Tree("sub")
        sub.add("leaf")
        tree.add(sub)
        out = strip(tree.render(80))
        assert "└── sub" in out
        assert "leaf" in out
        assert tree.len == 1
        assert not tree.is_empty

    def test_add_bad_type(self):
        tree = Tree("root")
        with pytest.raises(TypeError):
            tree.add(42)

    def test_markup_in_label(self):
        tree = Tree("root")
        tree.add("[bold]fat[/] child")
        out = strip(tree.render(80))
        assert "fat" in out and "child" in out

    def test_print_dispatch(self, capfd):
        tree = Tree("root")
        tree.add("kid")
        out = printed(Console(), tree, capfd)
        assert "root" in out and "kid" in out


# --------------------------------------------------------------------------
# Columns
# --------------------------------------------------------------------------

class TestColumns:
    def test_renders_items(self):
        out = strip(Columns(["alpha", "beta", "gamma"]).render(80))
        assert "alpha" in out and "beta" in out and "gamma" in out

    def test_column_first_packing(self):
        out = strip(Columns(["a", "b", "c", "d"], column_count=2).render(80))
        lines = out.splitlines()
        # Column-first: row 0 = a + c, row 1 = b + d.
        assert "a" in lines[0] and "c" in lines[0]
        assert "b" in lines[1] and "d" in lines[1]

    def test_equal_padding(self):
        out = strip(Columns(["x", "yyyy"], column_count=2, equal=True).render(80))
        assert out.splitlines()[0].startswith("x   ")

    def test_add_and_len(self):
        cols = Columns()
        cols.add("one")
        cols.add("two")
        assert cols.len == 2
        out = strip(cols.render(80))
        assert "one" in out and "two" in out

    def test_empty(self):
        cols = Columns()
        assert cols.len == 0
        assert cols.render(80) == ""

    def test_print_dispatch(self, capfd):
        out = printed(Console(), Columns(["x", "y", "z"]), capfd)
        assert "x" in out and "z" in out


# --------------------------------------------------------------------------
# Dispatch errors
# --------------------------------------------------------------------------

def test_print_type_error_message():
    console = Console()
    with pytest.raises(TypeError) as excinfo:
        console.print(42)
    msg = str(excinfo.value)
    for name in ("Table", "Markdown", "Panel", "Tree", "Columns", "ProgressBar", "Spinner", "Live"):
        assert name in msg
