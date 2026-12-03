#!/usr/bin/env python3
"""Compare player/ambient actor-only Python and Rust captures."""
from __future__ import annotations

import argparse
from pathlib import Path

from horizon_diff import bbox, load_rows, row_span


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--python", required=True, type=Path)
    ap.add_argument("--rust", required=True, type=Path)
    args = ap.parse_args()

    py_rows = load_rows(args.python)
    rs_rows = load_rows(args.rust)
    span_mismatches = []
    for y in range(len(py_rows)):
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
    return 0 if not span_mismatches and exact == len(union) else 1


if __name__ == "__main__":
    raise SystemExit(main())
