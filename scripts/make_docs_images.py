#!/usr/bin/env python3
"""Render rich-rs demo output into terminal-card PNGs for the README.

Each scripts/demos/*.py prints real rich-rs output (ANSI included); this
script captures it and draws it as a dark terminal card - titlebar, traffic
lights, real colors produced by the wheel's own renderers. Deterministic:
rebuild the module, rerun, get the same images.

Usage:  python scripts/make_docs_images.py     (from the repo root)
Output: docs/images/<name>.png
"""
import os
import re
import subprocess
import sys

from PIL import Image, ImageDraw, ImageFont

REPO = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
IMG_DIR = os.path.join(REPO, "docs", "images")
DEMO_DIR = os.path.join(REPO, "scripts", "demos")

FONT_REGULAR = "/System/Library/Fonts/SFNSMono.ttf"
FONT_ITALIC = "/System/Library/Fonts/SFNSMonoItalic.ttf"
FONT_SIZE = 15
PAD_X, PAD_Y = 26, 22
TITLEBAR_H = 46
LINE_FACTOR = 1.42

BG = (24, 26, 38)
TITLEBAR_BG = (35, 39, 58)
DOTS = [(255, 95, 87), (255, 189, 46), (39, 201, 66)]
FG = (187, 198, 240)
TITLE_FG = (138, 148, 188)

PALETTE = [
    (55, 60, 86), (247, 118, 142), (158, 206, 106), (224, 175, 104),
    (122, 162, 247), (187, 154, 247), (125, 207, 255), (195, 204, 240),
    (88, 95, 124), (255, 140, 158), (180, 226, 130), (240, 199, 128),
    (150, 185, 255), (208, 180, 255), (160, 220, 255), (252, 252, 253),
]

OSC_RE = re.compile(r"\x1b\][^\x07\x1b]*(?:\x07|\x1b\\)")
SGR_RE = re.compile(r"\x1b\[([0-9;:]*)m")
CTRL_RE = re.compile(r"\x1b\[[0-9;]*[A-HJKSTufsu]")


def cube(n):
    step = (0, 95, 135, 175, 215, 255)
    return (step[(n // 36) % 6], step[(n // 6) % 6], step[n % 6])


def color256(n):
    if n < 16:
        return PALETTE[n]
    if n < 232:
        return cube(n - 16)
    v = 8 + (n - 232) * 10
    return (v, v, v)


def parse(text):
    """ANSI -> list of lines; each line = list of (text, style) runs."""
    text = OSC_RE.sub("", text)
    text = CTRL_RE.sub("", text)
    lines = [[]]
    style = {}
    pos = 0

    def feed(chunk):
        for i, part in enumerate(chunk.split("\n")):
            if i:
                lines.append([])
            part = part.split("\r")[-1]
            if part:
                lines[-1].append((part, dict(style)))

    for m in SGR_RE.finditer(text):
        feed(text[pos:m.start()])
        pos = m.end()
        codes = m.group(1).split(";") if m.group(1) else ["0"]
        i = 0
        while i < len(codes):
            c = codes[i]
            if c in ("38", "48") and i + 2 < len(codes):
                if codes[i + 1] == "5":
                    val = ("c", color256(int(codes[i + 2])))
                    i += 3
                elif codes[i + 1] == "2" and i + 4 < len(codes):
                    val = ("c", (int(codes[i + 2]), int(codes[i + 3]), int(codes[i + 4])))
                    i += 5
                else:
                    i += 1
                    continue
                style["fg" if c == "38" else "bg"] = val
            elif c.isdigit():
                n = int(c)
                if n == 0:
                    style = {}
                elif n == 1:
                    style["bold"] = True
                elif n == 2:
                    style["dim"] = True
                elif n == 3:
                    style["italic"] = True
                elif n == 4:
                    style["underline"] = True
                elif n == 22:
                    style.pop("bold", None)
                    style.pop("dim", None)
                elif n == 23:
                    style.pop("italic", None)
                elif n == 24:
                    style.pop("underline", None)
                elif 30 <= n <= 37:
                    style["fg"] = n - 30
                elif 40 <= n <= 47:
                    style["bg"] = n - 40
                elif 90 <= n <= 97:
                    style["fg"] = 8 + n - 90
                elif 100 <= n <= 107:
                    style["bg"] = 8 + n - 100
                elif n == 39:
                    style.pop("fg", None)
                elif n == 49:
                    style.pop("bg", None)
                i += 1
            else:
                i += 1
    feed(text[pos:])
    return lines


def resolve(style, key):
    v = style.get(key)
    if v is None:
        return FG if key == "fg" else None
    rgb = v[1] if isinstance(v, tuple) else PALETTE[v]
    if key == "fg":
        if style.get("bold"):
            rgb = tuple(min(255, int(x * 1.3) + 36) for x in rgb)
        if style.get("dim"):
            rgb = tuple(int(x * 0.62) for x in rgb)
    return rgb


def draw(lines, title, path, bg=BG):
    font = ImageFont.truetype(FONT_REGULAR, FONT_SIZE)
    italic_font = ImageFont.truetype(FONT_ITALIC, FONT_SIZE)
    title_font = ImageFont.truetype(FONT_REGULAR, 13)
    asc, desc = font.getmetrics()
    line_h = int((asc + desc) * LINE_FACTOR)
    widths = [font.getlength("".join(t for t, _ in ln)) for ln in lines]
    cols = max((int(w) for w in widths), default=40)
    W = cols + PAD_X * 2
    H = TITLEBAR_H + len(lines) * line_h + PAD_Y * 2
    img = Image.new("RGBA", (W, H), (0, 0, 0, 0))
    d = ImageDraw.Draw(img)
    d.rounded_rectangle([0, 0, W - 1, H - 1], radius=14, fill=bg + (255,))
    d.rounded_rectangle([0, 0, W - 1, TITLEBAR_H + 13], radius=14, fill=TITLEBAR_BG + (255,))
    d.rectangle([0, TITLEBAR_H, W - 1, TITLEBAR_H + 13], fill=TITLEBAR_BG + (255,))
    mid = TITLEBAR_H // 2
    for i, dot in enumerate(DOTS):
        x = 22 + i * 24
        d.ellipse([x, mid - 7, x + 14, mid + 7], fill=dot + (255,))
    d.text((22 + 3 * 24 + 14, mid - 9), title, font=title_font, fill=TITLE_FG + (255,))
    y = TITLEBAR_H + PAD_Y
    for ln in lines:
        x = PAD_X
        for text, style in ln:
            f = italic_font if style.get("italic") else font
            tw = f.getlength(text)
            bg = resolve(style, "bg")
            if bg:
                d.rectangle([x - 2, y, x + tw + 2, y + line_h], fill=bg + (255,))
            fg = resolve(style, "fg")
            d.text((x, y + (line_h - (asc + desc)) // 2), text, font=f, fill=fg + (255,))
            if style.get("underline"):
                d.line([x, y + line_h - 3, x + tw, y + line_h - 3], fill=fg + (255,))
            x += tw
        y += line_h
    img.save(path)


DEMOS = [
    ("table", "rich-rs - table", None),
    ("markup", "rich-rs - markup", None),
    ("markdown", "rich-rs - markdown", (43, 48, 59)),
    ("structural", "rich-rs - panel / tree / columns", None),
    # The syntax theme paints its own background; match the card to it so the
    # per-token bands blend into one surface instead of staircasing.
    ("syntax", "rich-rs - syntax highlighting", (43, 48, 59)),
    ("progress", "rich-rs - progress bar", None),
]


def main():
    os.makedirs(IMG_DIR, exist_ok=True)
    env = dict(os.environ, COLUMNS="100")
    for name, title, bg in DEMOS:
        script = os.path.join(DEMO_DIR, f"{name}.py")
        out = subprocess.run(
            [sys.executable, script], capture_output=True, text=True, env=env, check=True
        )
        lines = parse(out.stdout)
        while lines and not lines[-1]:
            lines.pop()
        draw(lines, title, os.path.join(IMG_DIR, f"{name}.png"), bg=bg or BG)
        print(f"wrote docs/images/{name}.png ({len(lines)} lines)")


if __name__ == "__main__":
    main()