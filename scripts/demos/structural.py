"""Demo: panel, tree, columns."""
import rich_rs as rich

console = rich.Console()
console.print(rich.Panel("[bold]Hello[/] from [green]Rust[/] - rendered at 4.1x").set_title("Greeting"))

tree = rich.Tree("rich-rs 0.2.0")
tree.add("table.rs - 19.8x")
tree.add("markup.rs")
sub = rich.Tree("dynamic/")
sub.add("spinner.rs - GIL-free thread")
sub.add("live.rs - ANSI diff refresh")
tree.add(sub)
tree.add("columns.rs - 19.0x")
console.print(tree)

console.print(rich.Columns(["fast", "faster", "fastest", "pyo3 + abi3"], column_count=2))
