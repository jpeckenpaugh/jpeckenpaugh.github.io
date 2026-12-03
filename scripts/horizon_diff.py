#!/usr/bin/env python3
"""Compare horizon-only Python/Rust captures.

Checks that the central house, flanking trees, and border treeline occupy the
same rows/columns. Glyph differences are reported separately: with the legacy
art and parity fixture they should be zero, but spans are the required check.
"""
from __future__ import annotations

import argparse
from pathlib import Path

SCREEN_W = 100
SCREEN_H = 30


def load_rows(path: Path) -> list[str]:
    rows = path.read_text(encoding="utf-8").splitlines()
    rows = [row[:SCREEN_W].ljust(SCREEN_W) for row in rows[:SCREEN_H]]
    while len(rows) < SCREEN_H:
        rows.append(" " * SCREEN_W)
    return rows


def row_span(line: str) -> tuple[int, int] | None:
    xs = [x for x, ch in enumerate(line) if ch != " "]
    return (min(xs), max(xs)) if xs else None


def bbox(rows: list[str]) -> tuple[int, int, int, int] | None:
    cells = [
        (x, y)
        for y, line in enumerate(rows)
        for x, ch in enumerate(line)
        if ch != " "
    ]
    if not cells:
        return None
    xs = [x for x, _y in cells]
    ys = [y for _x, y in cells]
    return (min(xs), min(ys), max(xs), max(ys))


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--python", required=True, type=Path)
    ap.add_argument("--rust", required=True, type=Path)
    args = ap.parse_args()

    py_rows = load_rows(args.python)
    rs_rows = load_rows(args.rust)
    span_mismatches = []
    for y in range(SCREEN_H):
        a = row_span(py_rows[y])
        b = row_span(rs_rows[y])
        if a != b:
            span_mismatches.append((y, a, b))

    py_cells = {
        (x, y)
        for y, line in enumerate(py_rows)
        for x, ch in enumerate(line)
        if ch != " "
    }
    rs_cells = {
        (x, y)
        for y, line in enumerate(rs_rows)
        for x, ch in enumerate(line)
        if ch != " "
    }
    union = py_cells | rs_cells
    exact = sum(
        1 for x, y in py_cells & rs_cells if py_rows[y][x] == rs_rows[y][x]
    )

    print(f"python: {args.python}  bbox={bbox(py_rows)}  cells={len(py_cells)}")
    print(f"rust:   {args.rust}  bbox={bbox(rs_rows)}  cells={len(rs_cells)}")
    print(f"span mismatches: {len(span_mismatches)} rows")
    for y, a, b in span_mismatches[:10]:
        print(f"  row {y:02d}: python={a} rust={b}")
    print(
        f"cell overlap: {len(py_cells & rs_cells)} / {len(union)} "
        f"({(len(py_cells & rs_cells) / len(union) * 100 if union else 100):.1f}%)"
    )
    print(
        f"exact glyphs: {exact} / {len(union)} "
        f"({(exact / len(union) * 100 if union else 100):.1f}%)"
    )
    return 0 if not span_mismatches else 1


if __name__ == "__main__":
    raise SystemExit(main())
