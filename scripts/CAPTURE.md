# Terminal capture tooling

Two scripts for documenting and diffing the ANSI terminal UI without a
screenshot app:

| Script | Does |
|---|---|
| `capture_tui.py` | Runs a TUI program in a real PTY, parses its ANSI output with `pyte`, and saves rendered screens as PNG + plain text. |
| `build_report.py` | Turns a JSON manifest of screenshots into a cover-page + one-page-per-entry PDF. |

Both are dependency-light and run through `uv`, so nothing is added to the
repo's runtime environment.

## Why a PTY

The game calls `tty.setcbreak()` / `termios` and reads single keys. Piping
stdin would take a different code path and render differently. `capture_tui.py`
forks a real pseudo-terminal, sets its window size with `TIOCSWINSZ`, and feeds
the raw byte stream into `pyte`, which maintains a virtual 100x30 screen.

## Capture

```bash
uv run --no-project --with pyte --with pillow python scripts/capture_tui.py \
  --cwd "$PWD" --script ui_v08.py \
  --out /tmp/shots/ui_v08 \
  --shots 2.0,4.5 \
  --keys "3.0:down+down,4.0:a" \
  --cols 120 --rows 40 --timeout 8
```

- `--shots` — seconds at which to snapshot. One PNG/TXT pair per timestamp.
- `--keys` — `TIME:key[+key]` events. Names: `enter`, `esc`, `up`, `down`,
  `left`, `right`, `space`, `tab`, `backspace`, or any single character.
- `--python` — interpreter that runs the game. Defaults to the interpreter
  running the capture (so `uv run --python 3.14 ...` runs the game under 3.14).
  Do **not** use macOS's `/usr/bin/python3` (3.9); the game needs 3.10+.

Outputs, per shot:

```
<out>-1.png   # what a 120x40 terminal would show
<out>-1.txt   # same screen as text; use for assertions/diffs
<out>-1.json  # run parameters (script, size, interpreter, timestamp)
```

If the first shot is blank, the program is still booting: push the snapshot
time out or add a key event. For multi-screen sequences, prefer **one capture
run per state** — some builds exit or change modes after a confirm, and a
single run cannot snapshot a screen that no longer exists.

## Terrain isolation (Python vs Rust)

Both renderers accept a capture-only layer mask and a frozen scene clock:

```bash
# Python: sky + ground + road only, no props/actors/HUD, clouds frozen
uv run --no-project --with pyte --with pillow python scripts/capture_tui.py \
  --cwd "$PWD" --python python3.14 --script world_story_v01.py \
  --out /tmp/terrain/py-row15 --shots 2.2 --cols 100 --rows 30 \
  --layers terrain --freeze

# Rust: same mask/state. --parity loads Python's cloud layout so sky spans match.
python3.14 scripts/export_cloud_layout.py
uv run --no-project --with pyte --with pillow python scripts/capture_rust.py \
  --scenario terrain --layers terrain --freeze --parity --out /tmp/terrain/rust-row15
```

`terrain` = `sky,ground,road`. Other layers: `decor`, `props`, `actors`,
`battle`, `hud`; `all` is the default. `LOKARTA_FREEZE=1` pins cloud drift and
the scene clock, which the scripts set via `--freeze`. `--parity` sets
`LOKARTA_PARITY=1`, which makes Rust load `docs/data/cloud_layout.json`.

Class-map diff (ignores glyph/colour scatter, checks sky/ground spans, road
bounds, edges, crossroad bands):

```bash
python3 scripts/terrain_diff.py \
  --python /tmp/terrain/py-row15-1.txt --python-row 15 \
  --rust /tmp/terrain/rust-row15/terrain-1.txt --rust-row 15
```

Reference captures and results: `reports/terrain-2026-12-02/index.html`.

### Horizon layer

`horizon` = centered player house + flanking trees + the left/right border
treeline. Export its generative layout once, then capture with the layer mask.
Rust scenarios also include `collision` (travel to row 35, then left into the
#10 house) for the road/actor collision stop.

```bash
python3.14 scripts/export_horizon_layout.py

uv run --no-project --with pyte --with pillow python scripts/capture_tui.py \
  --cwd "$PWD" --python python3.14 --script world_story_v01.py \
  --out /tmp/horizon/py-15 --shots 2.2 --cols 100 --rows 30 \
  --layers terrain,horizon --freeze

uv run --no-project --with pyte --with pillow python scripts/capture_rust.py \
  --scenario terrain --layers terrain,horizon --freeze --parity \
  --out /tmp/horizon/rust-15
```

Use `--layers horizon` for the exact horizon-only diff:

```bash
python3 scripts/horizon_diff.py \
  --python /tmp/horizon/py-only-15-1.txt \
  --rust /tmp/horizon/rust-only-15/terrain-1.txt
```

Reference captures and results: `reports/horizon-2026-12-02/index.html`.

### Actor layer

`player` is the avatar; `ambient` is the walking mushroom + fairy; `npc` is the
door Mushy. `actors` aliases all three.

```bash
uv run --no-project --with pyte --with pillow python scripts/capture_tui.py \
  --cwd "$PWD" --python python3.14 --script world_story_v01.py \
  --out /tmp/actors/py-35 --shots 4.9 --cols 100 --rows 30 \
  --layers player,ambient --freeze --no-blink --actor-warmup 12 \
  --keys "2.6:down,2.68:down,..."

uv run --no-project --with pyte --with pillow python scripts/capture_rust.py \
  --scenario terrain35 --layers player,ambient --freeze --parity --no-blink \
  --actor-warmup 12 --out /tmp/actors/rust-35
```

`--actor-warmup` advances both ambient actors by a fixed simulated time and
freezes them; `--no-blink` pins the eyes open for exact frame comparisons.

```bash
python3 scripts/actor_diff.py \
  --python /tmp/actors/py-35-1.txt \
  --rust /tmp/actors/rust-35/terrain35-1.txt
```

Reference captures and results: `reports/actors-2026-12-02/index.html`.

### House anchoring

The `houses` layer is independently capturable. Avenue facades project through
`horizon_depth_state`; their labels should be at row 23 for depth 25, row 13
for depth 35, and row 3 for depth 45.

```bash
python3.14 scripts/export_house_layout.py
uv run --no-project --with pyte --with pillow python scripts/capture_rust.py \
  --scenario terrain25 --layers houses --freeze --parity --out /tmp/anchors/rust-25
```

Reference captures and results: `reports/anchors-2026-12-03/index.html`.

## Report

```bash
uv run --no-project --with reportlab --with pillow python scripts/build_report.py \
  --manifest reports/manifest.json \
  --out reports/capture.pdf
```

Manifest:

```json
{
  "title": "Lokarta — Capture Report",
  "subtitle": "loaded-state inventory",
  "intro": "What this report covers.",
  "entries": [
    {
      "name": "ui_v08.py",
      "kind": "monolith",
      "lines": 7000,
      "run": "python3.14 ui_v08.py",
      "description": "What the file is and what the shot shows.",
      "notes": "optional note",
      "shots": [
        {"path": "/tmp/shots/ui_v08-1.png", "caption": "Title screen"}
      ]
    }
  ]
}
```

Screenshots are scaled to the page width (halved when an entry has two) and
missing files produce an inline note instead of a failed build. Text fields are
XML-escaped, so `&`, `<`, `>` and arrows are safe.

## Verifying a generated PDF

PDFs can't be eyeballed by every tool; render pages to PNG and look:

```bash
uv run --no-project --with pymupdf python -c \
  "import pymupdf; d=pymupdf.open('reports/capture.pdf'); \
   [d[i].get_pixmap(dpi=100).save(f'/tmp/page-{i:02d}.png') for i in range(d.page_count)]; \
   print(d.page_count, 'pages')"
```

## Scope

These scripts are documentation/dev tooling. They are not imported by the
game and must not be: the game only needs the standard library, while these
need `pyte`/`Pillow`/`reportlab` supplied by `uv`.
