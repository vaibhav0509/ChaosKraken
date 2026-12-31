#!/usr/bin/env python3
"""Draws docs/assets/{swarm-logo.svg,swarm-banner.png,social-preview.png}.

    venv/bin/python tools/brand.py FRAME.png

FRAME.png: tools/capture.py of `--demo` at size [99, 32], cell 13, all four agents at work.
The desks are that frame; the sky, name and logo are drawn here.
"""
import os, random, sys

from PIL import Image, ImageDraw, ImageFont

OUT = os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), "docs/assets")
FONT = os.environ.get("SWARM_FONT", "/System/Library/Fonts/Menlo.ttc")
LAVENDER, CYAN, PALE, NIGHT = "#bb9af7", "#7dcfff", "#eee8fd", "#16161e"
NAME = [
    ".## #...# .#. ##. #...# q.q .qq.",
    "#.. #...# #.# #.# ##.## q.q q..q",
    ".#. #.#.# ### ##. #.#.# qqq q..q",
    "..# ##.## #.# #.# #...# q.q q.q.",
    "##. #...# #.# #.# #...# q.q .q.q",
]
HEX = [
    "......pp......",
    "....pppppp....",
    "..pppp..pppp..",
    ".ppp......ppp.",
    ".pp...cc...pp.",
    ".pp..cccc..pp.",
    ".pp.cccccc.pp.",
    ".pp.cccccc.pp.",
    ".pp..cccc..pp.",
    ".pp...cc...pp.",
    ".ppp......ppp.",
    "..pppp..pppp..",
    "....pppppp....",
    "......pp......",
]


def stamp(d, rows, x, y, s, ink):
    for j, row in enumerate(rows):
        for i, c in enumerate(row):
            if c in ink:
                d.rectangle((x + i * s, y + j * s, x + i * s + s - 1, y + j * s + s - 1), fill=ink[c])


def poster(frame, height, name, words, file):
    desks = frame.crop((0, 104, 1280, 442))
    sky = height - desks.height
    img = Image.new("RGB", (1280, height), NIGHT)
    d, rnd, s = ImageDraw.Draw(img), random.Random(4), 10
    for y in range(0, sky, s):
        part = y / sky
        d.rectangle((0, y, 1280, y + s), fill=tuple(int(a + (b - a) * part) for a, b in zip((22, 22, 34), (46, 38, 84))))
    for _ in range(sky // 4):
        x, y = rnd.randrange(128) * s, rnd.randrange(max(sky // s - 4, 1)) * s
        d.rectangle((x, y, x + 3, y + 3), fill="#a9b1d6")
    x = 0
    while x < 1280:
        w, h = rnd.randrange(4, 10) * s, rnd.randrange(2, 6) * s
        d.rectangle((x, sky - h, x + w - 1, sky), fill="#1a1b2b")
        for wx in range(x + s, x + w - s, 2 * s):
            for wy in range(sky - h + s, sky - s, 2 * s):
                if rnd.random() < 0.3:
                    d.rectangle((wx, wy, wx + 4, wy + 4), fill=rnd.choice(["#e0af68", "#7aa2f7"]))
        x += w
    img.paste(desks, (0, sky))
    mark = name * 5 // len(HEX) + 1
    wide = len(HEX[0]) * mark + 2 * name + len(NAME[0]) * name
    left, top = (1280 - wide) // 2, (sky - 5 * name - words * 2) // 2
    stamp(d, HEX, left, top + (5 * name - len(HEX) * mark) // 2, mark, {"p": LAVENDER, "c": CYAN})
    stamp(d, NAME, left + len(HEX[0]) * mark + 2 * name, top, name, {"#": PALE, "q": LAVENDER})
    line, font = "Your AI engineering team. One terminal.", ImageFont.truetype(FONT, words, index=1)
    d.text((640, top + 5 * name + words * 3 // 2), line, font=font, fill="#e6e9fb", anchor="mm", stroke_width=4, stroke_fill="#1a1b2b")
    img.save(os.path.join(OUT, file), optimize=True)


def main():
    os.makedirs(OUT, exist_ok=True)
    ink = {"p": LAVENDER, "c": CYAN}
    dots = "".join(
        f'<rect x="{x}" y="{y}" width="1" height="1" fill="{ink[c]}"/>'
        for y, row in enumerate(HEX) for x, c in enumerate(row) if c in ink)
    with open(os.path.join(OUT, "swarm-logo.svg"), "w") as f:
        f.write('<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 14 14" width="112" height="112" '
                f'shape-rendering="crispEdges" role="img" aria-label="SwarmHQ logo">{dots}</svg>\n')
    frame = Image.open(sys.argv[1]).convert("RGB")
    poster(frame, 480, 12, 24, "swarm-banner.png")
    poster(frame, 640, 22, 36, "social-preview.png")


if __name__ == "__main__":
    main()
