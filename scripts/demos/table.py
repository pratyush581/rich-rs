"""Demo: styled table — the bench rows, rendered by the library itself."""
import rich_rs as rich

console = rich.Console()
t = rich.Table()
t.add_column("workload")
t.add_column("speedup")
t.add_row(["[bold]rich-rs tables[/]", "[green]19.8x[/]"])
t.add_row(["columns", "19.0x"])
t.add_row(["live refresh", "28.3x"])
t.add_row(["markdown", "3.6x"])
t.set_title("Benchmarks vs rich 15")
console.print(t)
