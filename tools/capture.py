#!/usr/bin/env python3
"""Runs the real swarm binary in a pseudo-terminal and saves what it draws.

    python3 -m venv venv && venv/bin/pip install pyte pillow
    venv/bin/python tools/capture.py shots.json OUT_DIR

shots.json: {"args": ["--demo"], "size": [160, 50], "cell": 8,
             "keys": [[12.0, "2"]],                  seconds, keys to press
             "shots": [[11.5, "office.png"]],        seconds, file name
             "gif": {"file": "demo.gif", "from": 0, "to": 30, "fps": 8}}  (needs ffmpeg)

macOS fonts by default; set SWARM_FONT to another monospaced TrueType font.
"""
import fcntl, json, os, pty, select, struct, subprocess, sys, tempfile, termios, time

import pyte
from PIL import Image, ImageDraw, ImageFont

FONT = os.environ.get("SWARM_FONT", "/System/Library/Fonts/Menlo.ttc")
BLOCKS = " ▁▂▃▄▅▆▇█"
LEFTS = " ▏▎▍▌▋▊▉█"
ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))


def rgb(c, default):
    return default if c == "default" else tuple(int(c[i:i + 2], 16) for i in (0, 2, 4)) if len(c) == 6 else default


def draw(screen, cw, fonts):
    ch = cw * 2
    img = Image.new("RGB", (screen.columns * cw, screen.lines * ch), (26, 27, 38))
    d = ImageDraw.Draw(img)
    for y in range(screen.lines):
        row = screen.buffer[y]
        for x in range(screen.columns):
            c = row[x]
            fg, bg = rgb(c.fg, (192, 202, 245)), rgb(c.bg, (26, 27, 38))
            if c.reverse:
                fg, bg = bg, fg
            px, py = x * cw, y * ch
            d.rectangle((px, py, px + cw - 1, py + ch - 1), fill=bg)
            s = c.data or " "  # the second half of a wide character is empty
            if s == "▀":
                d.rectangle((px, py, px + cw - 1, py + cw - 1), fill=fg)
            elif s in BLOCKS[1:]:
                d.rectangle((px, py + ch - ch * BLOCKS.index(s) // 8, px + cw - 1, py + ch - 1), fill=fg)
            elif s in LEFTS[1:]:
                d.rectangle((px, py, px + max(cw * LEFTS.index(s) // 8, 1) - 1, py + ch - 1), fill=fg)
            elif s == "░":
                d.rectangle((px, py, px + cw - 1, py + ch - 1), fill=tuple((a * 3 + b) // 4 for a, b in zip(bg, fg)))
            elif s.strip():
                d.text((px + cw / 2, py + ch * 0.78), s, font=fonts[c.bold], fill=fg, anchor="ms")
    return img


def main():
    spec, out = json.load(open(sys.argv[1])), sys.argv[2]
    os.makedirs(out, exist_ok=True)
    cols, rows = spec["size"]
    cw = spec.get("cell", 8)
    fonts = {b: ImageFont.truetype(FONT, round(cw * 1.64), index=int(b) if FONT.endswith(".ttc") else 0) for b in (False, True)}
    pid, fd = pty.fork()
    if pid == 0:
        time.sleep(0.3)  # until the size below is set
        binary = spec.get("bin", os.path.join(ROOT, "target/release/swarm"))
        env = dict(os.environ, TERM="xterm-256color", COLORTERM="truecolor", **spec.get("env", {}))
        os.execve(binary, [binary, *spec["args"]], env)
    fcntl.ioctl(fd, termios.TIOCSWINSZ, struct.pack("HHHH", rows, cols, 0, 0))
    screen = pyte.Screen(cols, rows)
    stream = pyte.ByteStream(screen)
    gif = spec.get("gif")
    todo = [(t, 0, k) for t, k in spec.get("keys", [])] + [(t, 1, f) for t, f in spec.get("shots", [])]
    frames = tempfile.mkdtemp()
    if gif:
        n = int((gif["to"] - gif["from"]) * gif["fps"])
        todo += [(gif["from"] + i / gif["fps"], 1, os.path.join(frames, f"{i:04}.png")) for i in range(n)]
    start = None
    for at, kind, what in sorted(todo):
        while start is None or time.time() - start < at:
            wait = 5 if start is None else max(0, min(0.05, start + at - time.time()))
            if select.select([fd], [], [], wait)[0]:
                stream.feed(os.read(fd, 1 << 16))
                start = start or time.time()
        if kind == 0:
            os.write(fd, what.encode())
        else:
            draw(screen, cw, fonts).save(os.path.join(out, what))
    os.write(fd, b"q")
    if gif:
        subprocess.run(["ffmpeg", "-y", "-loglevel", "error", "-framerate", str(gif["fps"]), "-i", f"{frames}/%04d.png",
                        "-vf", "split[a][b];[a]palettegen=max_colors=128:stats_mode=diff[p];[b][p]paletteuse=dither=none:diff_mode=rectangle",
                        os.path.join(out, gif["file"])], check=True)


if __name__ == "__main__":
    main()
