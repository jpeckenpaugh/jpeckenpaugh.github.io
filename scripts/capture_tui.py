#!/usr/bin/env python3
"""Capture a terminal (TUI) program's rendered screens as PNG + plain text.

WHY
    Lokarta is a 100x30 ANSI terminal game with no image output. To document
    what each prototype actually looks like (and to diff screens across
    generations), we run it in a real pseudo-terminal, feed it a screen parser,
    and rasterise the parsed screen to an image.

PIPELINE
    pty.fork() ──► child runs the game with a real TTY (so cbreak/termios works)
        │
        └─► we read the raw ANSI byte stream and feed it to pyte.ByteStream,
            which maintains an in-memory virtual screen (cells + colours +
            cursor state), exactly like an xterm would.
                │
                └─► at each --shots timestamp we snapshot that screen to
                    <out>-N.png (Pillow, monospace font) and <out>-N.txt
                    (screen.display, for text assertions/diffs).

    Using a PTY matters: these programs call tty.setcbreak()/termios and read
    single keys. Piping stdin instead would silently take a different code path.

USAGE
    uv run --no-project --with pyte --with pillow python scripts/capture_tui.py \\
        --cwd "$PWD" --script ui_v08.py \\
        --out /tmp/shots/ui_v08 \\
        --shots 2.0,4.5 --keys "3.0:enter,4.0:q" \\
        --cols 120 --rows 40 --timeout 9

    --shots   comma-separated seconds at which to snapshot (one per state).
    --keys    comma-separated "TIME:key[+key]" events, e.g. "3.0:down+down,4.0:a".
    --python  interpreter that runs the game (default: this interpreter, so
              `uv run --python 3.14 ...` also runs the game under 3.14).

    Supported key names: enter, return, esc, space, tab, backspace, up, down,
    left, right, and single characters (a, s, d, w, q, c, u, j, r, ...).

NOTES
    - The child is always sent "q" then SIGTERM on exit so no process leaks.
    - A sidecar <out>-1.json records the run parameters for reproducibility.
    - Terminal size is set *after* fork via TIOCSWINSZ; most TUI code reads it
      at startup, so keep --cols/--rows matching the game's native 100x30
      (120x40 is fine for prototypes that just render a larger canvas).
"""
from __future__ import annotations

import argparse
import fcntl
import json
import os
import pty
import re
import select
import signal
import struct
import sys
import termios
import time

from PIL import Image, ImageDraw, ImageFont
import pyte

# Human-readable key name -> bytes to write to the child's PTY.
KEYS = {
    "enter": "\r", "return": "\r", "esc": "\x1b", "space": " ",
    "up": "\x1b[A", "down": "\x1b[B", "right": "\x1b[C", "left": "\x1b[D",
    "tab": "\t", "backspace": "\x7f",
}

# ANSI colour name -> hex. pyte reports 16 named colours plus "default"; 256-
# colour values arrive separately as a numeric string and are expanded below.
PALETTE = {
    "black": "#000000", "red": "#c8433b", "green": "#4f9e4f", "brown": "#b0873f",
    "blue": "#4b6fbf", "magenta": "#a45c9e", "cyan": "#48a3a3", "white": "#d8d2c4",
    "default": "#d8d2c4",
    "brightblack": "#6b6b6b", "brightred": "#e8685f", "brightgreen": "#78c878",
    "brightbrown": "#d8b060", "brightblue": "#7f9fe8", "brightmagenta": "#c884c0",
    "brightcyan": "#78d8d8", "brightwhite": "#ffffff",
}
BG_OVERRIDE = "#0a0b0c"  # near-black, matches the game's xterm theme


def color(name: str | None, default: str | None) -> str | None:
    """Resolve a pyte colour token (name, #rrggbb, or 0-255 index) to hex."""
    if name is None or name == "default":
        return default
    if name in PALETTE:
        return PALETTE[name]
    if re.fullmatch(r"[0-9a-fA-F]{6}", name):
        return "#" + name
    try:
        i = int(name)
    except (TypeError, ValueError):
        return default
    base = ["#000000", "#c8433b", "#4f9e4f", "#b0873f", "#4b6fbf", "#a45c9e",
            "#48a3a3", "#d8d2c4", "#6b6b6b", "#e8685f", "#78c878", "#d8b060",
            "#7f9fe8", "#c884c0", "#78d8d8", "#ffffff"]
    if i < 16:
        return base[i]
    if i < 232:  # 6x6x6 colour cube
        i -= 16
        lv = [0, 95, 135, 175, 215, 255]
        return "#%02x%02x%02x" % (lv[i // 36], lv[(i % 36) // 6], lv[i % 6])
    v = 8 + (i - 232) * 10  # 24-step greyscale ramp
    return "#%02x%02x%02x" % (v, v, v)


def load_font(path: str, size: int) -> ImageFont.FreeTypeFont:
    """Load a monospace font, falling back to common system fonts."""
    candidates = [path,
                  "/System/Library/Fonts/Menlo.ttc",
                  "/System/Library/Fonts/Monaco.ttf",
                  "/usr/share/fonts/truetype/dejavu/DejaVuSansMono.ttf"]
    for candidate in candidates:
        try:
            return ImageFont.truetype(candidate, size)
        except OSError:
            continue
    return ImageFont.load_default()


def render(screen: pyte.Screen, path: str, cols: int, rows: int,
           font_path: str, font_size: int) -> None:
    """Rasterise the current virtual screen to a PNG that looks like a terminal."""
    # Match capture_rust.py's 10x19 cells at font size 15 so Python and Rust
    # snapshots share the same 1024x594 canvas.
    cw = max(6, int(round(font_size * 2 / 3)))
    ch = max(8, int(round(font_size * 19 / 15)))
    img = Image.new("RGB", (cw * cols + 24, ch * rows + 24), BG_OVERRIDE)
    draw = ImageDraw.Draw(img)
    font = load_font(font_path, font_size)
    for y in range(rows):
        line = screen.buffer[y]
        for x in range(cols):
            cell = line[x]
            if not cell.data or cell.data == " ":
                continue  # leave background untouched for blank cells
            fg = color(cell.fg, PALETTE["default"])
            bg = color(cell.bg, None)
            if cell.reverse:
                fg, bg = (bg or BG_OVERRIDE), fg
            px, py = 12 + x * cw, 12 + y * ch
            if bg:
                draw.rectangle([px, py, px + cw, py + ch], fill=bg)
            draw.text((px, py), cell.data, font=font, fill=fg)
    img.save(path)


def parse_events(spec: str) -> list[tuple[float, str]]:
    """Parse '3.0:down+down,4.0:a' into [(3.0, ESC+DOWN), (4.0, 'a')]."""
    events: list[tuple[float, str]] = []
    for item in spec.split(","):
        if not item.strip():
            continue
        when, _, raw = item.partition(":")
        payload = "".join(KEYS.get(part.strip(), part) for part in raw.split("+"))
        events.append((float(when), payload))
    events.sort()
    return events


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__,
                                 formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--cwd", default=".", help="working directory for the game")
    ap.add_argument("--script", required=True, help="entry-point .py to run")
    ap.add_argument("--out", required=True, help="output prefix (writes <out>-N.png/.txt)")
    ap.add_argument("--shots", default="2.0,4.5", help="comma-separated snapshot times (s)")
    ap.add_argument("--keys", default="", help='key events, e.g. "3.0:enter,4.0:q"')
    ap.add_argument("--cols", type=int, default=120)
    ap.add_argument("--rows", type=int, default=40)
    ap.add_argument("--timeout", type=float, default=9.0, help="hard stop (s)")
    ap.add_argument("--python", default=sys.executable,
                    help="interpreter used to run the game (default: this one)")
    ap.add_argument("--font-size", type=int, default=15)
    ap.add_argument("--font", default="/System/Library/Fonts/Menlo.ttc")
    ap.add_argument("--layers", default=None, help="LOKARTA_LAYERS mask, e.g. terrain")
    ap.add_argument("--freeze", action="store_true", help="set LOKARTA_FREEZE=1")
    ap.add_argument(
        "--actor-warmup",
        type=float,
        default=None,
        help="advance ambient actors to this many seconds, then freeze",
    )
    ap.add_argument("--no-blink", action="store_true", help="set LOKARTA_NO_BLINK=1")
    args = ap.parse_args()

    os.makedirs(os.path.dirname(os.path.abspath(args.out)), exist_ok=True)
    shots = sorted(float(s) for s in args.shots.split(",") if s.strip())
    events = parse_events(args.keys)

    # Independent virtual terminal + parser; the child gets a real PTY.
    screen = pyte.Screen(args.cols, args.rows)
    stream = pyte.ByteStream(screen)

    pid, fd = pty.fork()
    if pid == 0:  # child: become the game process
        os.chdir(args.cwd)
        os.environ["TERM"] = "xterm-256color"
        os.environ["LANG"] = "en_US.UTF-8"
        if args.layers is not None:
            os.environ["LOKARTA_LAYERS"] = args.layers
        if args.freeze:
            os.environ["LOKARTA_FREEZE"] = "1"
        if args.actor_warmup is not None:
            os.environ["LOKARTA_ACTOR_WARMUP"] = str(args.actor_warmup)
        if args.no_blink:
            os.environ["LOKARTA_NO_BLINK"] = "1"
        os.execvp(args.python, [args.python, args.script])

    # Tell the child how big its terminal is (TIOCSWINSZ), else it may default
    # to 80x24 and clip the 100x30 layout.
    fcntl.ioctl(fd, termios.TIOCSWINSZ,
                struct.pack("HHHH", args.rows, args.cols, 0, 0))

    t0 = time.time()
    made = 0
    deadline = t0 + args.timeout
    while time.time() < deadline and made < len(shots):
        now = time.time() - t0

        # Deliver any scheduled keystrokes whose time has arrived.
        while events and events[0][0] <= now:
            os.write(fd, events.pop(0)[1].encode())

        if select.select([fd], [], [], 0.05)[0]:
            try:
                chunk = os.read(fd, 65536)
            except OSError:
                break
            if not chunk:
                break
            stream.feed(chunk)  # update the virtual screen

        if shots and now >= shots[0]:
            base = f"{args.out}-{made + 1}"
            render(screen, base + ".png", args.cols, args.rows,
                   args.font, args.font_size)
            with open(base + ".txt", "w", encoding="utf-8") as fh:
                fh.write("\n".join(screen.display))
            shots.pop(0)
            made += 1

    # Shut the game down without leaving a stray process behind.
    try:
        os.write(fd, b"q\x03")
    except OSError:
        pass
    try:
        os.kill(pid, signal.SIGTERM)
    except ProcessLookupError:
        pass
    try:
        os.waitpid(pid, 0)
    except ChildProcessError:
        pass

    with open(f"{args.out}-1.json", "w", encoding="utf-8") as fh:
        json.dump({
            "script": args.script, "cwd": os.path.abspath(args.cwd),
            "cols": args.cols, "rows": args.rows, "shots": made,
            "python": args.python, "layers": args.layers, "freeze": args.freeze,
            "captured_at": time.strftime("%Y-%m-%dT%H:%M:%S%z"),
        }, fh, indent=2)

    print(f"captured {made} shot(s) to {args.out}-*.png")
    return 0 if made else 1


if __name__ == "__main__":
    sys.exit(main())
