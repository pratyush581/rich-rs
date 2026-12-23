# VHS tape: records the dynamic renderables (spinner + live + progress)
# into docs/images/dynamic.gif for the README.
# Regenerate:  vhs scripts/demos.tape   (from the repo root)

Output docs/images/dynamic.gif

Set Shell "bash"
Set FontSize 24
Set Width 1200
Set Height 620
Set WindowBar Rings
Set Framerate 24
Set TypingSpeed 8ms

Type "/Users/pikul/.hermes/cache/scratch/rich-rs/.venv/bin/python scripts/demos/dynamic.py" Sleep 8ms  Enter

Sleep 4s
