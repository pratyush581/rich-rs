"""Demo: the dynamic trio - spinner, live, progress (README GIF source)."""
import time

import rich_rs as rich

console = rich.Console()

with rich.Spinner("Compiling"):
    time.sleep(1.6)

bar = rich.ProgressBar(100, "Testing")
live = rich.Live(80)
live.add(bar)
live.start()
for _ in range(40):
    bar.advance(2)
    time.sleep(0.045)
live.stop()
