"""Demo: inline markup - styles, colors, links, escapes."""
import rich_rs as rich

console = rich.Console()
console.print("[bold #ff8800]warning:[/] disk at [bold]91%[/] [dim](see logs)[/]")
console.print("[italic]emphasis[/] . [bold red]red bold[/] . [green on #223344]bg[/] . [underline #7aa2f7]underlined[/]")
console.print("[link=https://github.com/pratyush581/rich-rs]github.com/pratyush581/rich-rs[/link]")
console.print(r"\[escaped brackets] render literally")
