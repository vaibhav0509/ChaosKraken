#!/usr/bin/env python3
"""Draws docs/assets/{swarm-logo.svg,swarm-banner.png,social-preview.png}.

    venv/bin/python tools/brand.py FRAME.png

FRAME.png: tools/capture.py of `--demo` at size [99, 32], cell 13, all four agents at work.
The desks are that frame; the sky, name and logo are drawn here.
"""
import os, random, sys

from PIL import Image, ImageDraw, ImageFont

OUT = os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), "docs/assets")
NAME_FONT = "/System/Library/Fonts/LucidaGrande.ttc"
VIOLET, PALE, NIGHT = "#9966f8", "#f1effa", "#16161e"
# The kraken as strokes, in a box of 1044 by 956.
BODY, EYES = 58, 46
KRAKEN = [
    (BODY, [(210, 583), (210, 524), (56, 524), (56, 675), (300, 675), (354, 621), (354, 446), (252, 354), (252, 151), (340, 57),
            (704, 57), (792, 151), (792, 354), (690, 446), (690, 621), (744, 675), (988, 675), (988, 524), (834, 524), (834, 583)]),
    (BODY, [(457, 646), (457, 854), (408, 900), (224, 900), (224, 785), (322, 785)]),
    (BODY, [(587, 646), (587, 854), (636, 900), (820, 900), (820, 785), (722, 785)]),
    (EYES, [(402, 363), (460, 417)]),
    (EYES, [(642, 363), (584, 417)]),
]


def kraken(size):
    """Drawn large and shrunk, for smooth edges."""
    img = Image.new("RGBA", (1044, 956))
    d = ImageDraw.Draw(img)
    for width, points in KRAKEN:
        d.line(points, VIOLET, width, joint="curve")
    return img.resize((size * 1044 // 956, size), Image.LANCZOS)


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
    logo, big = kraken(name * 2), ImageFont.truetype(NAME_FONT, name, index=1)
    small = ImageFont.truetype(NAME_FONT, words)
    chaos, both = d.textlength("Chaos", big), d.textlength("ChaosKraken", big)
    left, middle = int(1280 - logo.width - name // 2 - both) // 2, (sky - 20) // 2
    img.paste(logo, (left, middle - name), logo)
    x, base = left + logo.width + name // 2, middle + name // 5
    over = {"stroke_width": 5, "stroke_fill": "#221e3a"}  # hides the stars behind the letters
    d.text((x + chaos, base), "Kraken", VIOLET, big, "ls", **over)
    d.text((x, base), "Chaos", PALE, big, "ls", **over)
    x += name // 20
    for letter in "ORCHESTRATE CHAOS.":
        d.text((x, base + words * 2), letter, "#b9bdd0", small, "ls", **over)
        x += d.textlength(letter, small) + words // 4
    img.save(os.path.join(OUT, file), optimize=True)


def main():
    os.makedirs(OUT, exist_ok=True)
    lines = "".join(
        f'<polyline stroke-width="{width}" points="{" ".join(f"{x},{y}" for x, y in points)}"/>' for width, points in KRAKEN)
    with open(os.path.join(OUT, "swarm-logo.svg"), "w") as f:
        f.write('<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1044 956" width="1044" height="956" fill="none" '
                f'stroke="{VIOLET}" stroke-linejoin="round" role="img" aria-label="ChaosKraken logo">{lines}</svg>\n')
    frame = Image.open(sys.argv[1]).convert("RGB")
    poster(frame, 480, 54, 17, "swarm-banner.png")
    poster(frame, 640, 100, 32, "social-preview.png")


if __name__ == "__main__":
    main()
