#!/usr/bin/env python3
"""Export Python's wide cloud layout for Rust parity captures.

The cloud field is generative, but both builds should span the same rows and
columns. This writes the exact initial layout from
`travel_v01.spawn_clouds_wide` so Rust can load it in parity mode.

    python scripts/export_cloud_layout.py
"""
from __future__ import annotations

import json
import sys
from pathlib import Path

REPO = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(REPO))

import battle_scene  # noqa: E402
import travel_v01  # noqa: E402


def main() -> int:
    objects = battle_scene.load_json(str(REPO / "legacy" / "data" / "objects.json"))
    if not isinstance(objects, dict):
        raise SystemExit("legacy/data/objects.json is not a JSON object")
    templates = battle_scene.cloud_templates(objects)
    clouds = travel_v01.spawn_clouds_wide(templates)
    payload = {
        "source": "travel_v01.spawn_clouds_wide",
        "seed": 14113,
        "field_width": travel_v01.TRAVEL_WORLD_WIDTH,
        "sky_layer_height": travel_v01.world.SKY_LAYER_HEIGHT,
        "clouds": [
            {
                "id": cloud["template"]["id"],
                "x": cloud["x"],
                "y": cloud["y"],
                "speed": cloud["speed"],
            }
            for cloud in clouds
        ],
    }
    out = REPO / "docs" / "data" / "cloud_layout.json"
    out.write_text(json.dumps(payload, indent=2) + "\n", encoding="utf-8")
    print(f"wrote {len(payload['clouds'])} clouds to {out}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
