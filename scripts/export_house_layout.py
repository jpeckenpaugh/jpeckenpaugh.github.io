#!/usr/bin/env python3
"""Export Python's house variants and interhouse trees for Rust.

Facade positions are generated procedurally in Rust from the same six avenue
bands; this fixture carries the parts that are easier to keep identical:
per-house accent/eye palettes, mushroom hat bands, and the interhouse trees.

    python3.14 scripts/export_house_layout.py
"""
from __future__ import annotations

import json
import sys
from pathlib import Path

REPO = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(REPO))

import cottage_v04 as world  # noqa: E402


def main() -> int:
    objects = world.load_json(str(REPO / "legacy" / "data" / "objects.json"))
    colors = world.load_json(str(REPO / "legacy" / "data" / "colors.json"))
    sprites = world.build_crossroad_house_sprites(objects, colors)

    variants = {}
    for number in range(1, 21):
        mushroom_accent, mushroom_eye = world.mushroom_palette_indices_for_house(number)
        fairy_accent, fairy_eye = world.fairy_palette_indices_for_house(number)
        accent_bright, accent_base = world.HOUSE_ACCENT_PALETTES[mushroom_accent]
        eye_bright, eye_base = world.HOUSE_ACCENT_PALETTES[mushroom_eye]
        fairy_accent_bright, fairy_accent_base = world.HOUSE_ACCENT_PALETTES[fairy_accent]
        fairy_eye_bright, fairy_eye_base = world.HOUSE_ACCENT_PALETTES[fairy_eye]
        variants[str(number)] = {
            "mushroom": {
                "accent_bright": accent_bright,
                "accent_base": accent_base,
                "eye_bright": eye_bright,
                "eye_base": eye_base,
                "hat_band": world._mushroom_hat_band_pattern(number),
            },
            "fairy": {
                "accent_bright": fairy_accent_bright,
                "accent_base": fairy_accent_base,
                "eye_bright": fairy_eye_bright,
                "eye_base": fairy_eye_base,
            },
        }

    trees = []
    for sprite in sprites:
        if "label" in sprite or "road_anchor" not in sprite:
            continue
        trees.append(
            {
                "object_id": sprite["object_id"],
                "horizon_depth": sprite["horizon_depth"],
                "road_anchor": sprite["road_anchor"],
                "road_offset": sprite["road_offset"],
                "width": sprite.get("width", 0),
                "height": sprite.get("height", 0),
            }
        )

    payload = {
        "source": "cottage_v04.build_crossroad_house_sprites",
        "variants": variants,
        "interhouse_trees": trees,
    }
    out = REPO / "docs" / "data" / "house_layout.json"
    out.write_text(json.dumps(payload, indent=2) + "\n", encoding="utf-8")
    print(f"wrote {len(variants)} house variants and {len(trees)} interhouse trees")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
