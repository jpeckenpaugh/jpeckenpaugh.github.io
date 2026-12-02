#!/usr/bin/env python3
"""Build the static Python-vs-Rust comparison page under docs/compare.

Input directory must contain capture pairs produced by:
  scripts/capture_tui.py  (Python: py-*-N.png/.txt)
  scripts/capture_rust.py (Rust:   <scenario>-N.png/.txt)

Usage:
  uv run --no-project --with pillow python scripts/build_compare_page.py \
      --src /tmp/c0 --out docs/compare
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
        "Both builds at the start of the avenue: Python at landscape position 15, Rust at depth row 15.",
        "py-main-1",
        "street-1",
        "world_story_v01.py — Main Street (position 15)",
        "Rust — Main Street (row 15)",
    ),
    (
        "ave-a",
        "Ave A · Mushy's door",
        "Python at landscape position ~30 (trigger row), Rust at row 55. Both show the #10 house and the knock prompt.",
        "py-avea-1",
        "door-1",
        "world_story_v01.py — Ave A, [A Knock] #10 Ave A",
        "Rust — Ave A, [ A / Knock ]",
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


def build(src: Path, out: Path) -> Path:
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

        # Normalize both captures to the same display width in the page.
        py_dst = img_dir / f"{pair_id}-python.png"
        rs_dst = img_dir / f"{pair_id}-rust.png"
        shutil.copyfile(py_png, py_dst)
        shutil.copyfile(rs_png, rs_dst)

        with Image.open(py_png) as im:
            py_size = im.size
        with Image.open(rs_png) as im:
            rs_size = im.size

        differing, tokens = compare(py_txt, rs_txt)
        token_html = "".join(
            f"<tr><td>{html.escape(t)}</td>"
            f"<td class=\"{'yes' if p else 'no'}\">{'✓' if p else '—'}</td>"
            f"<td class=\"{'yes' if r else 'no'}\">{'✓' if r else '—'}</td></tr>"
            for t, p, r in tokens
        )
        cards.append(
            f"""
<section class="card">
  <header>
    <h2>{html.escape(title)}</h2>
    <p>{html.escape(subtitle)}</p>
  </header>
  <div class="pair">
    <figure>
      <img src="img/{pair_id}-python.png" alt="{html.escape(py_cap)}">
      <figcaption>{html.escape(py_cap)} <span class="dim">({py_size[0]}×{py_size[1]})</span></figcaption>
    </figure>
    <figure>
      <img src="img/{pair_id}-rust.png" alt="{html.escape(rs_cap)}">
      <figcaption>{html.escape(rs_cap)} <span class="dim">({rs_size[0]}×{rs_size[1]})</span></figcaption>
    </figure>
  </div>
  <div class="diff">
    <p><strong>{differing}/30 rows differ.</strong> The builds are not at the same x, depth
    projection, or font scale, so row diffing is only a rough signal. Use the
    checklist below and the frames themselves.</p>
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
  figure {{ margin: 0; }}
  img {{ width: 100%; height: 430px; object-fit: contain; display: block; border-radius: 6px; background: #050607; }}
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
  .notes ul {{ margin: 8px 0 0 18px; }}
  .notes li {{ margin: 4px 0; color: #b9b3a6; }}
  pre {{
    background: #0b0d10; border: 1px solid #23272e; border-radius: 6px;
    padding: 10px 12px; overflow-x: auto; font-size: 12px; color: #c9c2b2;
  }}
  @media (max-width: 900px) {{
    .pair {{ grid-template-columns: 1fr; }}
    .diff {{ grid-template-columns: 1fr; }}
  }}
</style>
</head>
<body>
  <div class="top">
    <h1>Lokarta — Python vs Rust, side by side</h1>
    <p>Static C0 capture comparison. Both frames are 100×30 terminal snapshots rendered
    through the same PTY → pyte → PNG pipeline. Python runs
    <code>world_story_v01.py</code>; Rust is the native <code>lokarta-rust</code> slice.</p>
    <p class="links"><a href="../">← Lokarta web demo</a></p>
  </div>
  <div class="grid">
    {''.join(cards)}
  </div>
  <div class="notes">
    <h2>What this shows</h2>
    <ul>
      <li><strong>Both:</strong> depth-based street, house labels (#10 Ave A), window occupants, an objective line, and a door prompt.</li>
      <li><strong>Python-only:</strong> pebble/throw HUD, timer, inline <code>[A Knock]</code> at the door, denser window dressing and a larger walking mushroom with a follower.</li>
      <li><strong>Rust-only:</strong> HP/MP/GP/XP band, cleaner HUD rows, 5-row depth stops instead of 1-row travel, fixed 100-column framing.</li>
      <li><strong>Not comparable pixel-for-pixel:</strong> different x positions, depth projections, and font sizes; the checklist and the frames are the useful artifacts.</li>
    </ul>
    <h2>Reproduce</h2>
<pre>cd /Users/jarad/git/jpeckenpaugh.github.io
uv run --no-project --with pyte --with pillow python scripts/capture_tui.py \\
  --cwd "$PWD" --python python3.14 --script world_story_v01.py \\
  --out /tmp/c0/py-main --shots 2.2 --cols 100 --rows 30

uv run --no-project --with pyte --with pillow python scripts/capture_rust.py \\
  --scenario street --out /tmp/c0

uv run --no-project --with pillow python scripts/build_compare_page.py \\
  --src /tmp/c0 --out docs/compare</pre>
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
    ap.add_argument("--out", default="docs/compare")
    args = ap.parse_args()
    build(Path(args.src), Path(args.out))


if __name__ == "__main__":
    main()
