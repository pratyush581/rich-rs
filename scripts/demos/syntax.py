"""Demo: syntect syntax highlighting (base16-ocean.dark theme)."""
import rich_rs as rich

console = rich.Console()
code = """fn fib(n: u64) -> u64 {
    if n <= 1 {
        n
    } else {
        fib(n - 1) + fib(n - 2)
    }
}

fn main() {
    println!("{}", fib(64));
}
"""
console.print_code(code, "rust")
