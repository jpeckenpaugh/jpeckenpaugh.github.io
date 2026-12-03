#!/usr/bin/env python3
"""Compare terrain-only Python/Rust captures by cell class.

This deliberately ignores glyph scatter and colour. It answers the first
parity question: do both builds put the sky band, ground, road, road edges,
and crossroad bands in the same cells?

    python scripts/terrain_diff.py \
        --python reports/terrain-2026-12-02/py-row15-1.txt --python-row 15 \
        --rust reports/terrain-2026-12-02/rust-row15/terrain-1.txt --rust-row 15
"""
from __future__ import annotations

import argparse
from pathlib import Path

SCREEN_W = 100
SCREEN_H = 30
ROAD_CHARS = set(".,'`")
STONE_CHARS = set("oO")
STEP = 5
TOTAL = 200
VISIBLE_GROUND = 25


def sky_rows(position: int) -> int:
    total = max(STEP, min(TOTAL, int(round(float(position)))))
    return max(5, 25 - (total - STEP))


def window_start(position: int) -> int:
    total = max(STEP, min(TOTAL, int(round(float(position)))))
    return max(0, total - min(VISIBLE_GROUND, total))


def road_width(distance: int) -> int:
    distance = max(0, int(distance))
    perspective_row = min(distance, 14)
    return min(SCREEN_W, 7 + (perspective_row // 2) * 2)


def road_bounds(distance: int) -> tuple[int, int]:
    width = road_width(distance)
    start = max(0, 49 - width // 2)
    return start, min(SCREEN_W - 1, start + width - 1)


def crossroad_phase(world_row: int) -> str | None:
    if world_row < 30:
        return None
    offset = world_row % 30
    if offset in (0, 6):
        return "stone"
    if 1 <= offset <= 5:
        return "dirt"
    return None


def load_rows(path: Path) -> list[str]:
    rows = path.read_text(encoding="utf-8").splitlines()
    rows = [row[:SCREEN_W].ljust(SCREEN_W) for row in rows[:SCREEN_H]]
    while len(rows) < SCREEN_H:
        rows.append(" " * SCREEN_W)
    return rows


def row_span(line: str) -> tuple[int, int] | None:
    xs = [x for x, ch in enumerate(line) if ch != " "]
    return (min(xs), max(xs)) if xs else None


def layer_spans(rows: list[str], position: int) -> tuple[list, list]:
    sky = sky_rows(position)
    sky_span = [row_span(rows[y]) for y in range(sky)]
    ground_span = [row_span(rows[y]) for y in range(sky, SCREEN_H)]
    return sky_span, ground_span


def summarize_span_diff(
    name: str,
    py_spans: list,
    rs_spans: list,
    offset: int,
) -> int:
    mismatches = [
        (offset + idx, a, b)
        for idx, (a, b) in enumerate(zip(py_spans, rs_spans))
        if a != b
    ]
    print(f"{name} span mismatches: {len(mismatches)} rows")
    for y, a, b in mismatches[:8]:
        print(f"  row {y:02d}: python={a} rust={b}")
    return len(mismatches)


def classify(rows: list[str], position: int) -> list[str]:
    """Classify cells: space=sky, C=cloud, R=road, E=edge, X=crossroad, g=ground."""
    sky = sky_rows(position)
    start_row = window_start(position)
    out: list[str] = []
    for y in range(SCREEN_H):
        line = rows[y]
        for x in range(SCREEN_W):
            ch = line[x]
            if y < sky:
                out.append("C" if ch != " " else " ")
                continue
            distance = y - sky
            world_row = start_row + distance
            phase = crossroad_phase(world_row)
            road_start, road_end = road_bounds(distance)
            if phase is not None:
                out.append("X" if ch != " " else " ")
            elif road_start <= x <= road_end:
                out.append("R" if ch in ROAD_CHARS else "?")
            elif x in (road_start - 1, road_end + 1):
                out.append("E" if ch in STONE_CHARS else "?")
            else:
                out.append("g" if ch != " " else "?")
    return out


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--python", required=True, type=Path)
    ap.add_argument("--python-row", required=True, type=int)
    ap.add_argument("--rust", required=True, type=Path)
    ap.add_argument("--rust-row", required=True, type=int)
    args = ap.parse_args()

    py_rows = load_rows(args.python)
    rs_rows = load_rows(args.rust)
    py_map = classify(py_rows, args.python_row)
    rs_map = classify(rs_rows, args.rust_row)

    print(f"python: {args.python}  row={args.python_row}  sky_rows={sky_rows(args.python_row)}  window_start={window_start(args.python_row)}")
    print(f"rust:   {args.rust}  row={args.rust_row}  sky_rows={sky_rows(args.rust_row)}  window_start={window_start(args.rust_row)}")
    if sky_rows(args.python_row) != sky_rows(args.rust_row) or window_start(
        args.python_row
    ) != window_start(args.rust_row):
        print("error: depth windows differ; capture both at the same row")
        return 2

    # Sky is compared separately: layout depends on the cloud generator, so only
    # report coverage/containment here.
    py_sky = sum(1 for y in range(sky_rows(args.python_row)) for c in py_map[y * SCREEN_W:(y + 1) * SCREEN_W] if c == "C")
    rs_sky = sum(1 for y in range(sky_rows(args.rust_row)) for c in rs_map[y * SCREEN_W:(y + 1) * SCREEN_W] if c == "C")
    print(f"sky cloud cells: python={py_sky}  rust={rs_sky}")

    py_sky_spans, py_ground_spans = layer_spans(py_rows, args.python_row)
    rs_sky_spans, rs_ground_spans = layer_spans(rs_rows, args.rust_row)
    sky_span_bad = summarize_span_diff("sky", py_sky_spans, rs_sky_spans, 0)
    ground_span_bad = summarize_span_diff(
        "ground", py_ground_spans, rs_ground_spans, sky_rows(args.python_row)
    )

    ground_start = sky_rows(args.python_row) * SCREEN_W
    py_ground = py_map[ground_start:]
    rs_ground = rs_map[ground_start:]
    mismatches: list[tuple[int, int, str, str]] = []
    for idx, (a, b) in enumerate(zip(py_ground, rs_ground)):
        if a != b:
            y = sky_rows(args.python_row) + idx // SCREEN_W
            x = idx % SCREEN_W
            mismatches.append((y, x, a, b))

    print(f"ground/road mismatches: {len(mismatches)} / {len(py_ground)} cells")
    if mismatches:
        by_row: dict[int, int] = {}
        for y, _x, _a, _b in mismatches:
            by_row[y] = by_row.get(y, 0) + 1
        print("mismatch rows: " + ", ".join(f"{y}:{n}" for y, n in sorted(by_row.items())))

    # Show the road band per row; this is the part that must match exactly.
    print("\nroad bounds by row (screen y, world row, phase, start..end):")
    for y in range(sky_rows(args.python_row), SCREEN_H):
        distance = y - sky_rows(args.python_row)
        world_row = window_start(args.python_row) + distance
        start, end = road_bounds(distance)
        phase = crossroad_phase(world_row)
        print(f"  {y:02d} world={world_row:03d} phase={phase or '-':5s} road={start:02d}..{end:02d}")

    if mismatches:
        mismatch_cells = {y * SCREEN_W + x for y, x, _a, _b in mismatches}
        print("\nclass difference map (# = mismatch, . = match):")
        for _y in range(sky_rows(args.python_row)):
            print("sky " + "." * SCREEN_W)
        for y in range(sky_rows(args.python_row), SCREEN_H):
            row = "".join(
                "#" if y * SCREEN_W + x in mismatch_cells else "."
                for x in range(SCREEN_W)
            )
            print(f"{y:02d}  {row}")

    return 0 if not mismatches and not sky_span_bad and not ground_span_bad else 1


if __name__ == "__main__":
    raise SystemExit(main())
