# Lokarta — Rust terminal slice

A playable Rust port of the `world_story_v01` idea: title → street → walk the
avenue → knock on Mushy's door → dialog → battle → shop → recruit → fuse, with
save/continue. It reads the game's JSON assets rather than re-inventing them.

```sh
cd rust
cargo run
```

## Controls

| Key | Action |
| --- | --- |
| `←` / `→` or `H` / `L` | Walk the avenue (camera eases behind you) |
| `↑` / `↓` | Travel depth: one row per press, wrapping at 5 ↔ 200 |
| `A` / `Enter` | Confirm, talk, advance dialog, attack |
| `T` | Throw a pebble (real arc, 1 s cooldown, actors react) |
| `S` | Back / skip dialog page / cancel targeting |
| `M` | Journal (stats, quest, items, depth) |
| `P` | Stat-point allocation |
| `Q` / `Esc` | Quit (writes the save) |

Travel **down** (↓) to row 30 for Ave A, where the shop, temple, and Mushy's
door are. Keep going down for Ave B and the roaming fight.

## World and depth

- 100×30 terminal, 1,100-column avenue.
- Depth is real state: `row` runs 5..200 in 1-row travel steps and wraps.
- The address is a function of depth, matching `travel_v01`:
  `Main Street < 50`, `#1 Ave A ≥ 50`, `Ave B ≥ 60`, `Ave C ≥ 90`.
- The horizon, houses, ground band, and road shift with depth
  (`depth.rs` mirrors `cottage_v04`'s sky/ground window math).
- The horizon layer (focal house + treeline), avenue facades, and ambient actors
  project through `horizon_depth_state`: near sprites are backside and draw under
  the ground, far ones are foreground and draw over it. Avenue facades are
  placed relative to the road width at their projected depth.
- The road is projected from a world centre (x=549), not the viewport; strafing
  carries it with the ground.
- New games start at the avenue centre (x=550) with the camera already centred,
  so both directions are walkable.
- Houses are assigned to an avenue row and culled when you are on another one;
  walking depth changes the facades, not just the address.
- Interactions are 2D: `docs/data/overworld.json` gives each trigger an
  `x`, `row`, and radii. The shop at the same x on the wrong row does nothing.
- The camera eases toward the player and keeps them centred in the 100-column
  view (start x=50), matching `travel_v01`'s framing.

## Scene machines

The scene is composed from independent machines rather than one draw function:

| Module | Responsibility |
| --- | --- |
| `frame.rs` | `FrameContext`: depth, sky window, horizon, camera, time |
| `scene.rs` | The one place that knows draw order |
| `sky.rs` | 1100-column cloud field, drift, clipped by `sky_rows` (25→5 with depth) |
| `ground.rs` | Ground scatter + road that widens with distance; crossroads every 30 rows |
| `horizon.rs` | Centered `house_02`, flanking trees, border treeline; backside/foreground split |
| `houses.rs` | Six avenue bands of depth-projected facades, interhouse trees, moving occupants/labels |
| `actors/mushroom.rs` | Crosses Ave A at row 35; pebble → frown → burrow → hidden → emerge |
| `actors/fairy.rs` | Crosses Ave A at row 31; five-frame flap and pebble flee |
| `hud.rs` | Objective, real pebbles/throw/time block, prompt, stats band |
| `throw.rs` | Pebble projectile, cooldown, and impact reactions |

Houses are assigned to avenue rows and culled when you are elsewhere; the sky
window and horizon shift with depth. The HUD objective follows quest 00's
active/complete text.

## Art

- Player: the real 10×7 avatar from `players.json`, with `front`/`back`/
  `left`/`right` facings, `idle`/`step_a`/`step_b` frames, and a blink timer.
- Mushy: `mushroom_baby` art everywhere (street and battle), with its `a`/
  `primary`/`b` walk frames; after fusion it becomes `mushroom_teen`.
- Ambient actors: the Ave A mushroom (world x 466, row 35) and fairy (world x
  627, row 31), with Python's house palettes, hat band, five-frame fairy flap,
  and depth projection.
- Houses: `house_02` facades with labels `[#N Ave A]`, occupants placed in the
  mask window openings, the #10 vial rack, and #11 east of the door.
- Sprites keep their `color_map` from `colors.json`; plain spaces are
  transparent, while `!` mask spaces are opaque (player clothing and the focal
  house interior). Blink swaps the eye glyph during normal play.

## Data

`docs/data` is authoritative for quests/items/triggers. For art, the loader
prefers the richer `legacy/data/objects.json` and fills any docs-only ids;
avatar facing sets and mushroom variants also come from legacy. New files:

- `docs/data/overworld.json` — trigger list with both axes.
- `docs/data/cloud_layout.json` — Python-generated cloud layout for parity captures.
- `docs/data/horizon_layout.json` — Python-generated horizon layout for parity captures.
- `docs/data/house_layout.json` — per-house palettes/hat bands and interhouse trees.

## Capture

```sh
cargo build --manifest-path rust/Cargo.toml
uv run --no-project --with pyte --with pillow \
  python scripts/capture_rust.py --scenario shop --out /tmp/rust-shots
```

Scenarios: `street`, `walk`, `depth`, `shop`, `battle`, `houses`, `actors`,
`door`, `throw`, `terrain`, `terrain25`, `terrain35`, `terrain45`. The script
backs up `saves/rust-slot1.json` so captures always start from New Game.

Parity captures use `--layers terrain,horizon,player,ambient --freeze
--parity`, plus `--actor-warmup 12 --no-blink` for deterministic actor frames.
See `scripts/CAPTURE.md` and the result pages in
`reports/terrain-2026-12-02`, `reports/horizon-2026-12-02`,
`reports/actors-2026-12-02`, and `reports/anchors-2026-12-03`.

## Tests

```sh
cd rust && cargo test
```

59 tests: depth/horizon projection vs `cottage_v04` fixtures, sky/road, cloud
field sizing, layer masks, avatar facings/frames, palette keys, sprite
transparency, mushroom variants, 2D trigger gating, house bands/depths, window
openings and road collision, actor state machines and actor collision, throw
cooldown/direction/reactions, HUD objective, combat, items, shop, stat points,
recruitment, fusion, and save-shaped state.

## Deliberate simplifications

- Depth is a staged projection: the band/horizon shifts and props cull by row,
  but sprites are not re-scaled per depth like a full 3D projection.
- Pebble throwing is implemented, but there are no collectible pebble pickups
  yet; the player starts with 6.
- Occupant patrol is a deterministic continuous approximation; Python's stepped
  random pose update and occupant blink phase are not ported yet.
- Python sorts houses and horizon sprites together; Rust draws houses after the
  horizon foreground for now.
- Window occupants are center-cropped into the window openings rather than
  redrawn at larger scale.
- Battle Mushy uses the base art (same sprite family as the street variants).
- One questline, one avenue, one shop, one temple.
