# Rust scene machines — work breakdown

Goal: bring `world_story_v01`'s scene density into the Rust slice by decomposing
it into orthogonal machines behind one composer. Sky first, then road, houses,
actors, HUD.

## Architecture

```
frame.rs      FrameContext { row, sky_rows, horizon, camera_x, time }
scene.rs      draw order + layer calls (the one place that knows order)
sky.rs        CloudField: 124-row field, drift, depth clip
ground.rs     ground texture + road geometry (width by horizon, pushed rows,
              crossroads) + scatter
houses.rs     facade + per-house label + window occupants/objects
actors/       mushroom.rs, fairy.rs (separate update/draw, own clocks)
hud.rs        objective / prompt / stats projection
world.rs      Player, save, interactions; calls scene::draw_world
```

Rules:

- Only `world.rs`/`main.rs` own game state. Machines get `&FrameContext`.
- Machines are updated in a fixed order and draw in a fixed order.
- No machine reads another machine's fields; shared values live in `FrameContext`.
- Deterministic seeds per machine for reproducible captures.
- Draw only on dirty frames; animate on a 33 ms tick.

## Tasks

### W1 — Foundation
- Add `frame.rs` and `scene.rs`.
- Move the existing street draw body into ordered layer calls with **no visual
  change**. Keep `StreetView` as the input struct.
- Acceptance: 28 tests pass, every capture scenario identical.

### W2 — Sky
- 124-row cloud field using `cloud_small/medium/large` from `objects.json`.
- 20–72 clouds (match `(100*124)/240`), random x/y, size-based speed.
- Drift left, wrap at the field edge.
- Anchor to the sky bottom and clip to `sky_rows` (25→5 with depth).
- Acceptance: clouds move over time; depth changes how much sky is visible;
  capture at two depths.

### W3 — Ground and road
- Ground from horizon to 30 with dense scatter (grass, pebbles, flowers).
- Road width by distance from horizon (port `road_width_for_horizon_distance`),
  pushed rows around the road (`build_road_pushed_row`), crossroads every 30
  depth rows, dashed edges.
- Acceptance: road narrows with depth; crossroad row visible; captures at two
  depths; no gameplay changes.

### W4 — Houses
- Per-house labels (`[#N Ave A]`) attached to facades.
- Window occupants (mushroom/fairy art) and window objects (vials/bottles) with
  blink; keep the row-based house culling.
- Acceptance: label matches address band; occupants visible; no duplicate glyphs.

### W5 — Actors
- Mushroom machine: hidden/emerging/idle/walking/frowning/burrow_blink/
  burrowing/retreat, `visible_rows`, direction, home.
- Fairy machine: flap sequence, flying, scared/frown.
- Keep the door Mushy (quest NPC) separate from ambient actors.
- Acceptance: state transitions unit-tested; visible animation in captures.

### W6 — HUD
- Objective line (from quest 00 active/complete), inline door prompt, existing
  stats. Timer optional. Throw/pebbles out of scope for this pass.
- Acceptance: objective updates when quest 00 completes.

### W7 — Closeout
- Tests for each machine, `cargo fmt`, zero warnings.
- New capture scenarios (`sky`, `houses`) and screenshots.
- README update.

## Verification

- `cd rust && cargo test` (all green, no warnings).
- `python scripts/capture_rust.py --scenario ...` for street/depth/shop/battle.
- Compare against `reports/playtest-2026-12-02` references.


## Status (2026-12-02)

W1–W6 landed in `rust/`: `frame.rs`, `scene.rs`, `sky.rs`, `ground.rs`,
`houses.rs`, `actors/{mushroom,fairy}.rs`, `hud.rs`. `cargo test` 44 green,
zero warnings. Capture scenarios `houses` and `actors` added; reference
screenshots in `reports/playtest-2026-12-02/rust-scene-*.png`.

Deviations: the sky cloud field is 240 columns (2.4 screens) for the
100-column slice.

## Gap pass (2026-12-02, later)

`throw.rs` now implements a real pebble throw (`t`, arc, cooldown, mushroom and
fairy reactions), so the `Pebbles / Throw / Time` HUD is live. Houses moved to
`house_02` with mask-window occupants, the avatar is centred, prompts carry the
address, and the ground starts at the sky window. `cargo test` is 49 green,
zero warnings. See `reports/rust-gap-analysis.md` and `docs/compare/`.

## Session closeout (2026-12-03)

Terrain, horizon, and actor parity are now isolated and validated:

- Terrain: sky/ground/road class maps match at rows 15 and 35; capture canvas
  is 1024×594 in both builds.
- Horizon: `horizon.rs` ports the focal house, flanking trees, and border
  treeline with the backside/foreground split. Horizon-only captures are exact
  at rows 15/25/35/45.
- Actors: player, Ave A mushroom, and Ave A fairy are exact at row 15 (player)
  and row 35 (player + mushroom + fairy), including palettes and frames.
- Transparency: plain spaces are transparent; `!` mask spaces are opaque,
  matching `travel_v01.draw_sprite`. Scene blank masks match at 0 mismatches.
- Sky field is now the full 1100 columns / 96 clouds (the old 240-column
  deviation is gone).
- `cargo test` is **58 green**, zero warnings. Result pages:
  `reports/terrain-2026-12-02`, `reports/horizon-2026-12-02`,
  `reports/actors-2026-12-02`.

Avenue facades now use Python's six-band layout, road-relative x, and
`horizon_depth_state` projection; house labels match Python at rows 25/35/45.
Per-house palettes/hat bands, moving window occupants, interhouse trees, and
road/actor collision landed in the same pass. Result page:
`reports/anchors-2026-12-03`.

Houses, interhouse trees, and horizon sprites now share one sorted draw list
(`props.rs`); house-only spans match at rows 25/35/45. Remaining open: exact
occupant patrol/blink timing; ground scatter remains generative; normal Rust
still generates its own cloud/tree layout unless `--parity` loads the Python
fixture. `cargo test` is 59 green.
