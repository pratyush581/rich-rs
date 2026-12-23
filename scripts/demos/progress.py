"""Demo: progress bar - static frame at 65%."""
import rich_rs as rich

console = rich.Console()
bar = rich.ProgressBar(10_000, "Parsing")
bar.advance(6_500)
console.print(bar)
