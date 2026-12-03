#!/usr/bin/env python3
"""Capture the Rust terminal slice in a real PTY.

Scenarios script key presses and snapshot times, then save PNG + text frames.

    cargo build --manifest-path rust/Cargo.toml
    uv run --no-project --with pyte --with pillow \
        python scripts/capture_rust.py --scenario street --out /tmp/rust-shots
    uv run --no-project --with pyte --with pillow \
        python scripts/capture_rust.py --scenario shop --out /tmp/rust-shots

Scenarios:
    street  title -> new game -> street (front idle)
    walk    walk right, capture the side-facing step
    depth   walk down eight stops to Ave A (address follows depth)
    shop    Ave A, walk to the store, capture the prompt and the shop
    houses  Ave A, walk right to the #10 vial house
    actors  Ave A after a short walk, two frames of ambient actor motion
    battle  full quest flow: knock, dialog pages, weapon choice, battle

The script backs up `saves/rust-slot1.json` so captures start from New Game and
restores it afterwards.
"""
import argparse
import fcntl
import os
import pty
import re
import select
import shutil
import signal
import struct
import sys
import termios
import time
from pathlib import Path

from PIL import Image, ImageDraw, ImageFont
import pyte

REPO = Path(__file__).resolve().parents[1]
BIN = REPO / "rust" / "target" / "debug" / "lokarta-rust"
CWD = REPO / "rust"
SAVE = REPO / "saves" / "rust-slot1.json"
COLS, ROWS = 100, 30

DOWN = "\x1b[B"
UP = "\x1b[A"
LEFT = "\x1b[D"
RIGHT = "\x1b[C"

# scenario -> ([(time, keys)], [snapshot times])
SCENARIOS = {
    "street": ([(0.8, "a"), (1.4, "a")], [2.2]),
    "walk": ([(0.8, "a"), (1.4, "a"), (2.0, RIGHT), (2.3, RIGHT)], [2.7]),
    "step": ([(0.8, "a"), (1.4, "a"), (2.0, DOWN)], [1.8, 2.6]),
    "depth": (
        [(0.8, "a"), (1.4, "a")]
        + [(2.2 + 0.1 * i, DOWN) for i in range(15)],
        [5.2],
    ),
    "shop": (
        [(0.8, "a"), (1.4, "a")]
        + [(2.2 + 0.1 * i, DOWN) for i in range(15)]
        + [(5.0, LEFT * 13), (6.1, "a")],
        [5.9, 6.8],
    ),
    "houses": (
        [(0.8, "a"), (1.4, "a")]
        + [(2.2 + 0.1 * i, DOWN) for i in range(15)]
        + [(4.6 + 0.12 * i, RIGHT) for i in range(14)],
        [7.6],
    ),
    "actors": (
        [(0.8, "a"), (1.4, "a")]
        + [(2.2 + 0.1 * i, DOWN) for i in range(15)]
        + [(4.6, RIGHT * 5)],
        [5.4, 7.2],
    ),
    # Terrain isolation: row 15 (Main Street) and row 35 (crossroad band).
    "terrain": ([(0.8, "a"), (1.4, "a")], [2.2]),
    "terrain25": (
        [(0.8, "a"), (1.4, "a")]
        + [(2.2 + 0.1 * i, DOWN) for i in range(10)],
        [4.0],
    ),
    "terrain35": (
        [(0.8, "a"), (1.4, "a")]
        + [(2.2 + 0.1 * i, DOWN) for i in range(20)],
        [5.0],
    ),
    "terrain45": (
        [(0.8, "a"), (1.4, "a")]
        + [(2.2 + 0.1 * i, DOWN) for i in range(30)],
        [6.0],
    ),
    "collision": (
        [(0.8, "a"), (1.4, "a")]
        + [(2.2 + 0.1 * i, DOWN) for i in range(15)]
        + [(4.0, LEFT * 30)],
        [5.0],
    ),
    # Start x is 550 (world centre); six lefts put the player on Mushy's
    # x=515 door radius.
    "door": (
        [(0.8, "a"), (1.4, "a")]
        + [(2.2 + 0.1 * i, DOWN) for i in range(15)],
        [5.2],
    ),
    # Ave A, throw right toward the walking mushroom; capture the arc and the
    # startled reaction.
    "throw": (
        [(0.8, "a"), (1.4, "a")]
        + [(2.2 + 0.1 * i, DOWN) for i in range(15)]
        + [(4.6, "t")],
        [4.8, 5.7],
    ),
    "battle": (
        [(0.8, "a"), (1.4, "a")]
        + [(2.2 + 0.1 * i, DOWN) for i in range(15)]
        + [(5.8, "a"), (6.3, "a"), (6.8, "a"), (7.3, "a"), (7.8, "a"), (8.3, "a")],
        [5.6, 6.2, 7.6, 9.0],
    ),
}

PALETTE = {
    "black": "#000000", "red": "#c8433b", "green": "#4f9e4f", "brown": "#b0873f",
    "blue": "#4b6fbf", "magenta": "#a45c9e", "cyan": "#48a3a3", "white": "#d8d2c4",
    "default": "#d8d2c4", "brightblack": "#6b6b6b", "brightred": "#e8685f",
    "brightgreen": "#78c878", "brightbrown": "#d8b060", "brightblue": "#7f9fe8",
    "brightmagenta": "#c884c0", "brightcyan": "#78d8d8", "brightwhite": "#ffffff",
}


def color(name, default):
    if name is None or name == "default":
        return default
    if name in PALETTE:
        return PALETTE[name]
    if re.fullmatch(r"[0-9a-fA-F]{6}", name):
        return "#" + name
    try:
        i = int(name)
    except ValueError:
        return default
    base = list(PALETTE.values())[:16]
    if i < 16:
        return base[i]
    if i < 232:
        i -= 16
        lv = [0, 95, 135, 175, 215, 255]
        return "#%02x%02x%02x" % (lv[i // 36], lv[(i % 36) // 6], lv[i % 6])
    v = 8 + (i - 232) * 10
    return "#%02x%02x%02x" % (v, v, v)


def render(screen, path):
    font_size, cw, ch = 15, 10, 19
    img = Image.new("RGB", (cw * COLS + 24, ch * ROWS + 24), "#0a0b0c")
    draw = ImageDraw.Draw(img)
    font = ImageFont.truetype("/System/Library/Fonts/Menlo.ttc", font_size)
    for y in range(ROWS):
        for x in range(COLS):
            cell = screen.buffer[y][x]
            if not cell.data or cell.data == " ":
                continue
            fg = color(cell.fg, "#d8d2c4")
            bg = color(cell.bg, None)
            px, py = 12 + x * cw, 12 + y * ch
            if bg:
                draw.rectangle([px, py, px + cw, py + ch], fill=bg)
            draw.text((px, py), cell.data, font=font, fill=fg)
    img.save(path)


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--scenario", choices=sorted(SCENARIOS), required=True)
    ap.add_argument("--out", default="/tmp/rust-shots")
    ap.add_argument("--layers", default=None, help="LOKARTA_LAYERS mask, e.g. terrain")
    ap.add_argument("--freeze", action="store_true", help="set LOKARTA_FREEZE=1")
    ap.add_argument(
        "--parity",
        action="store_true",
        help="load the Python cloud layout so sky spans match exactly",
    )
    ap.add_argument(
        "--actor-warmup",
        type=float,
        default=None,
        help="advance ambient actors to this many seconds, then freeze",
    )
    ap.add_argument("--no-blink", action="store_true", help="set LOKARTA_NO_BLINK=1")
    args = ap.parse_args()
    if not BIN.exists():
        sys.exit(f"build first: cargo build --manifest-path {REPO/'rust'/'Cargo.toml'}")
    os.makedirs(args.out, exist_ok=True)

    backup = None
    if SAVE.exists():
        backup = SAVE.with_suffix(".capture-bak")
        shutil.move(str(SAVE), str(backup))

    plan, shots = SCENARIOS[args.scenario]
    screen = pyte.Screen(COLS, ROWS)
    stream = pyte.ByteStream(screen)
    pid, fd = pty.fork()
    if pid == 0:
        os.environ["TERM"] = "xterm-256color"
        if args.layers is not None:
            os.environ["LOKARTA_LAYERS"] = args.layers
        if args.freeze:
            os.environ["LOKARTA_FREEZE"] = "1"
        if args.parity:
            os.environ["LOKARTA_PARITY"] = "1"
        if args.actor_warmup is not None:
            os.environ["LOKARTA_ACTOR_WARMUP"] = str(args.actor_warmup)
        if args.no_blink:
            os.environ["LOKARTA_NO_BLINK"] = "1"
        os.chdir(CWD)
        os.execv(str(BIN), [str(BIN)])
    fcntl.ioctl(fd, termios.TIOCSWINSZ, struct.pack("HHHH", ROWS, COLS, 0, 0))

    t0 = time.time()
    sent = 0
    made = 0
    try:
        while time.time() - t0 < 12 and made < len(shots):
            now = time.time() - t0
            while sent < len(plan) and now >= plan[sent][0]:
                os.write(fd, plan[sent][1].encode())
                sent += 1
            r, _, _ = select.select([fd], [], [], 0.02)
            if r:
                while True:
                    try:
                        chunk = os.read(fd, 65536)
                    except OSError:
                        chunk = b""
                    if not chunk:
                        break
                    stream.feed(chunk)
                    if not select.select([fd], [], [], 0)[0]:
                        break
            if made < len(shots) and now >= shots[made]:
                stem = f"{args.out}/{args.scenario}-{made + 1}"
                render(screen, stem + ".png")
                Path(stem + ".txt").write_text("\n".join(screen.display))
                made += 1
    finally:
        try:
            os.write(fd, b"q")
            os.kill(pid, signal.SIGTERM)
        except OSError:
            pass
        try:
            os.waitpid(pid, 0)
        except ChildProcessError:
            pass
        if backup:
            shutil.move(str(backup), str(SAVE))
    print(f"captured {made} shot(s) to {args.out}/{args.scenario}-*.png")


if __name__ == "__main__":
    main()
