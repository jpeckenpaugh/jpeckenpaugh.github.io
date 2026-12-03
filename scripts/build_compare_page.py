#!/usr/bin/env python3
"""Build the static Python-vs-Rust comparison page under docs/compare.

Input directory must contain capture pairs produced by:
  scripts/capture_tui.py  (Python: py-*-N.png/.txt)
  scripts/capture_rust.py (Rust:   <scenario>-N.png/.txt)

Optionally pass --before-src pointing at an older Rust capture directory. Its
`<scenario>-N` frames are shown as the "before" middle column, so the page can
show the drift and the change without deleting the earlier evidence.

Usage:
  uv run --no-project --with pillow python scripts/build_compare_page.py \
      --src /tmp/c1 --before-src /tmp/c0 --out docs/compare
"""
import argparse
import html
import shutil
from pathlib import Path

from PIL import Image

# (id, title, subtitle, python stem, rust stem, python caption, rust caption)
PAIRS = [
    (
        "main",
        "Main Street",
        "Both builds at the start of the avenue: Python at landscape position 15, "
        "Rust at row 15. Rust starts at the centre with a focal house behind the "
        "player and one-row travel steps.",
        "py-main-1",
        "street-1",
        "world_story_v01.py — Main Street (position 15)",
        "Rust — Main Street (row 15)",
    ),
    (
        "ave-a",
        "Ave A · Mushy's door",
        "Both are at their Ave A content row: Python at landscape position 30, "
        "Rust at row 30. The door is reachable from the road centre in both.",
        "py-avea-1",
        "door-1",
        "world_story_v01.py — Ave A, [A Knock] #10 Ave A",
        "Rust — Ave A, [ A / Knock ] #10 Ave A",
    ),
]

TOKENS = ["Objective", "Pebbles", "Throw", "Time:", "Knock", "HP ", "#10", "Ave A"]


def load_rows(path: Path) -> list[str]:
    return path.read_text(encoding="utf-8").splitlines()


def compare(py_txt: Path, rs_txt: Path) -> tuple[int, list[tuple[str, bool, bool]]]:
    a = load_rows(py_txt)
    b = load_rows(rs_txt)
    n = max(len(a), len(b))
    a += [""] * (n - len(a))
    b += [""] * (n - len(b))
    differing = sum(1 for x, y in zip(a, b) if x.rstrip() != y.rstrip())
    token_rows = []
    for token in TOKENS:
        in_py = any(token in line for line in a)
        in_rs = any(token in line for line in b)
        if in_py or in_rs:
            token_rows.append((token, in_py, in_rs))
    return differing, token_rows


def build(src: Path, out: Path, before: Path | None = None) -> Path:
    out.mkdir(parents=True, exist_ok=True)
    img_dir = out / "img"
    img_dir.mkdir(exist_ok=True)

    cards = []
    for pair_id, title, subtitle, py, rs, py_cap, rs_cap in PAIRS:
        py_png = src / f"{py}.png"
        rs_png = src / f"{rs}.png"
        py_txt = src / f"{py}.txt"
        rs_txt = src / f"{rs}.txt"
        for required in (py_png, rs_png, py_txt, rs_txt):
            if not required.exists():
                raise SystemExit(f"missing capture file: {required}")

        before_png = before / f"{rs}.png" if before else None
        has_before = bool(before_png and before_png.exists())

        # Normalize both captures to the same display width in the page.
        py_dst = img_dir / f"{pair_id}-python.png"
        rs_dst = img_dir / f"{pair_id}-rust.png"
        shutil.copyfile(py_png, py_dst)
        shutil.copyfile(rs_png, rs_dst)

        with Image.open(py_png) as im:
            py_size = im.size
        with Image.open(rs_png) as im:
            rs_size = im.size

        figures = [
            f"""
    <figure>
      <img src="img/{pair_id}-python.png" alt="{html.escape(py_cap)}">
      <figcaption>{html.escape(py_cap)} <span class="dim">({py_size[0]}×{py_size[1]})</span></figcaption>
    </figure>"""
        ]
        if has_before:
            before_dst = img_dir / f"{pair_id}-rust-before.png"
            shutil.copyfile(before_png, before_dst)
            with Image.open(before_png) as im:
                before_size = im.size
            figures.append(
                f"""
    <figure>
      <img src="img/{pair_id}-rust-before.png" alt="Rust before — {html.escape(rs_cap)}">
      <figcaption>Rust — before (row/position matched) <span class="dim">({before_size[0]}×{before_size[1]})</span></figcaption>
    </figure>"""
            )
        figures.append(
            f"""
    <figure>
      <img src="img/{pair_id}-rust.png" alt="{html.escape(rs_cap)}">
      <figcaption>{html.escape(rs_cap)} <span class="dim">({rs_size[0]}×{rs_size[1]})</span></figcaption>
    </figure>"""
        )

        differing, tokens = compare(py_txt, rs_txt)
        token_html = "".join(
            f"<tr><td>{html.escape(t)}</td>"
            f"<td class=\"{'yes' if p else 'no'}\">{'✓' if p else '—'}</td>"
            f"<td class=\"{'yes' if r else 'no'}\">{'✓' if r else '—'}</td></tr>"
            for t, p, r in tokens
        )
        before_note = (
            "The middle frame is the previous Rust build; the right frame is this pass."
            if has_before
            else ""
        )
        cards.append(
            f"""
<section class="card">
  <header>
    <h2>{html.escape(title)}</h2>
    <p>{html.escape(subtitle)}</p>
  </header>
  <div class="pair{' three' if has_before else ''}">
    {''.join(figures)}
  </div>
  <div class="diff">
    <p><strong>{differing}/30 rows differ.</strong> {before_note}
    The builds still differ in font scale and depth projection, so row diffing is
    only a rough signal. Use the checklist below and the frames themselves.</p>
    <table>
      <thead><tr><th>Element</th><th>Python</th><th>Rust</th></tr></thead>
      <tbody>{token_html}</tbody>
    </table>
  </div>
</section>"""
        )

    page = f"""<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>Lokarta — Python vs Rust</title>
<style>
  :root {{ color-scheme: dark; }}
  * {{ box-sizing: border-box; }}
  body {{
    margin: 0; padding: 28px;
    background: #0a0b0c; color: #d8d2c4;
    font: 14px/1.5 "IBM Plex Mono", ui-monospace, Menlo, monospace;
  }}
  a {{ color: #7f9fe8; }}
  h1 {{ font-size: 22px; margin: 0 0 6px; letter-spacing: .5px; }}
  h2 {{ font-size: 16px; margin: 0; color: #e8c86a; }}
  p {{ margin: 6px 0; color: #b9b3a6; }}
  .top {{ max-width: 1500px; margin: 0 auto 22px; }}
  .top .links {{ margin-top: 10px; }}
  .grid {{ max-width: 1500px; margin: 0 auto; display: grid; gap: 22px; }}
  .card {{
    border: 1px solid #2a2f36; border-radius: 10px; padding: 16px;
    background: #101216;
  }}
  .card header {{ margin-bottom: 12px; }}
  .pair {{ display: grid; grid-template-columns: 1fr 1fr; gap: 14px; align-items: start; }}
  .pair.three {{ grid-template-columns: repeat(3, 1fr); }}
  figure {{ margin: 0; }}
  img {{ width: 100%; height: 380px; object-fit: contain; display: block; border-radius: 6px; background: #050607; }}
  .pair.three img {{ height: 270px; }}
  figcaption {{ margin-top: 6px; font-size: 12px; color: #9aa3ad; }}
  .dim {{ color: #6d7680; }}
  .diff {{ margin-top: 14px; display: grid; grid-template-columns: 1.4fr 1fr; gap: 16px; }}
  .diff p {{ font-size: 12.5px; }}
  table {{ border-collapse: collapse; width: 100%; font-size: 12.5px; }}
  th, td {{ text-align: left; padding: 4px 8px; border-bottom: 1px solid #23272e; }}
  th {{ color: #8d96a0; font-weight: 600; }}
  .yes {{ color: #78c878; }}
  .no {{ color: #77504d; }}
  .notes {{ max-width: 1500px; margin: 22px auto 0; }}
  .notes li {{ margin: 4px 0; color: #b9b3a6; }}
  pre {{
    background: #0b0d10; border: 1px solid #23272e; border-radius: 6px;
    padding: 10px 12px; overflow-x: auto; font-size: 12px; color: #c9c2b2;
  }}
  @media (max-width: 1000px) {{
    .pair, .pair.three {{ grid-template-columns: 1fr; }}
    .diff {{ grid-template-columns: 1fr; }}
  }}
</style>
</head>
<body>
  <div class="top">
    <h1>Lokarta — Python vs Rust, side by side</h1>
    <p>Static C0 capture comparison. All frames are 100×30 terminal snapshots rendered
    through the same PTY → pyte → PNG pipeline. Python runs
    <code>world_story_v01.py</code>; Rust is the native <code>lokarta-rust</code> slice.</p>
    <p class="links"><a href="../">← Lokarta web demo</a></p>
  </div>
  <div class="grid">
    {''.join(cards)}
  </div>
  <div class="notes">
    <h2>What changed in this pass</h2>
    <ul>
      <li><strong>Camera/spawn:</strong> Rust starts at the avenue centre (x=550) with the camera centred and a focal house directly behind the player, like Python's opening frame.</li>
      <li><strong>Depth travel:</strong> one landscape row per press (was five), so the horizon, trees, and houses shift one row at a time instead of jumping.</li>
      <li><strong>Trees:</strong> two rows of trees line the north/south street at the road sides and are projected from world rows, so they scroll past the player as depth changes.</li>
      <li><strong>Ground:</strong> houses, trees, flowers, and actors now share one foreground baseline (<code>FrameContext.ground_base</code>); they no longer anchor to the sky line.</li>
      <li><strong>Road:</strong> the road is projected from a world centre (550), so it travels with the ground when you strafe instead of sticking to the viewport.</li>
      <li><strong>Houses:</strong> wider 54-column spacing, with the <code>#10</code>/<code>#11</code> pair flanking the road corridor; the door trigger is reachable from the road centre.</li>
      <li><strong>Prompt:</strong> the inline prompt now carries the address (<code>[ A / Knock ] #10 Ave A</code>), matching <code>[A Knock] #10 Ave A</code>; the separate top-centre depth address is gone.</li>
      <li><strong>HUD:</strong> <code>Pebbles / Throw / Time</code> are real: <code>t</code> consumes a pebble, a projectile arcs, the cooldown ticks, and the mushroom/fairy react. Evidence: <code>img/rust-throw-arc.png</code>, <code>img/rust-throw-reaction.png</code>, <code>img/python-throw.png</code>.</li>
      <li><strong>Sky:</strong> the cloud field is clipped by the depth window; at Ave A only five rows of sky remain, as in Python.</li>
      <li><strong>Still open:</strong> Python's depth stagger (nearer houses sit lower) and the focal Main Street house are not ported; Rust keeps a flat staged baseline.</li>
    </ul>
    <h2>Reproduce</h2>
<pre>cd /Users/jarad/git/jpeckenpaugh.github.io
# Python: Main Street, then 15 downs to the Ave A trigger row
uv run --no-project --with pyte --with pillow python scripts/capture_tui.py \\
  --cwd "$PWD" --python python3.14 --script world_story_v01.py \\
  --out /tmp/c1/py-main --shots 2.2 --cols 100 --rows 30
uv run --no-project --with pyte --with pillow python scripts/capture_tui.py \\
  --cwd "$PWD" --python python3.14 --script world_story_v01.py \\
  --out /tmp/c1/py-avea --shots 4.2 --cols 100 --rows 30 \\
  --keys "2.6:down+down+down+down+down+down+down+down+down+down+down+down+down+down+down"

# Rust: same states (street/door) plus the throw capture
uv run --no-project --with pyte --with pillow python scripts/capture_rust.py \\
  --scenario street --out /tmp/c1
uv run --no-project --with pyte --with pillow python scripts/capture_rust.py \\
  --scenario door --out /tmp/c1
uv run --no-project --with pyte --with pillow python scripts/capture_rust.py \\
  --scenario throw --out /tmp/c1

uv run --no-project --with pillow python scripts/build_compare_page.py \\
  --src /tmp/c1 --before-src /tmp/c0 --out docs/compare</pre>
  </div>
</body>
</html>"""
    index = out / "index.html"
    index.write_text(page, encoding="utf-8")
    print(f"wrote {index} ({len(cards)} pair(s))")
    return index


def main() -> None:
    ap = argparse.ArgumentParser()
    ap.add_argument("--src", default="/tmp/c0")
    ap.add_argument("--before-src", default=None, help="older Rust capture dir for before/after columns")
    ap.add_argument("--out", default="docs/compare")
    args = ap.parse_args()
    build(Path(args.src), Path(args.out), Path(args.before_src) if args.before_src else None)


if __name__ == "__main__":
    main()
