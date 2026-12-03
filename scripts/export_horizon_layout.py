#!/usr/bin/env python3
"""Export Python's horizon composition for Rust parity captures.

Covers the centered focal house, its flanking trees, and the left/right border
treeline. The projection (backside vs foreground) is still computed by each
renderer; this fixes only the generative layout.

    python3.14 scripts/export_horizon_layout.py
"""
from __future__ import annotations

import json
import sys
from pathlib import Path

REPO = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(REPO))

import travel_v01  # noqa: E402

world = travel_v01.world


def main() -> int:
    objects = world.load_json(str(REPO / "legacy" / "data" / "objects.json"))
    colors = world.load_json(str(REPO / "legacy" / "data" / "colors.json"))
    center_object_id = travel_v01.WORLD_MODELS[0][1]

    world_sprites = [
        travel_v01.recenter_sprite_x(sprite)
        for sprite in world.build_world_treeline_sprites(
            objects, colors, center_object_id
        )
    ]
    border_sprites = [
        travel_v01.recenter_border_sprite_x(sprite)
        for sprite in world.build_border_treeline_sprites(objects, colors)
    ]

    payload = {
        "source": "cottage_v04.build_world_treeline_sprites + build_border_treeline_sprites",
        "world_seed": 6611,
        "border_seed": 77421,
        "starting_camera_x": travel_v01.starting_camera_x(),
        "center_object_id": center_object_id,
        "world_treeline": [
            {
                "object_id": sprite["object_id"],
                "x": sprite["x"],
                "anchor_offset": sprite.get("anchor_offset", 0),
                # travel_v01 applies the centered-object +1 to every world
                # treeline sprite, not just the house.
                "y_offset": 1,
            }
            for sprite in world_sprites
        ],
        "border_treeline": [
            {
                "object_id": sprite["object_id"],
                "x": sprite["x"],
                "horizon_depth": sprite["horizon_depth"],
            }
            for sprite in border_sprites
        ],
    }

    out = REPO / "docs" / "data" / "horizon_layout.json"
    out.write_text(json.dumps(payload, indent=2) + "\n", encoding="utf-8")
    print(
        f"wrote {len(payload['world_treeline'])} world sprites and "
        f"{len(payload['border_treeline'])} border trees to {out}"
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
