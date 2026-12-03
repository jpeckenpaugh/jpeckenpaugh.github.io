# Rust ↔ Python visual gap analysis (C0 matched captures)

Date: 2026-12-02
Scope: `docs/compare` (Main Street, Ave A / Mushy's door), Python `world_story_v01.py`
→ `travel_v01.py` / `cottage_v04.py`, Rust `rust/src/*`.
Capture sources: before `/tmp/c0`, after `/tmp/c1`.
Page: `docs/compare/index.html` (Python · Rust before · Rust after).

## Ranked gaps

| # | Element | Python | Rust (before) | Cause | Action taken | Still open | Risk |
|---|---------|--------|---------------|-------|--------------|------------|------|
| 1 | House facade | `house_02`: 32-col facade, awning, curtains, two 5×4 window openings, door | Plain `house` (25 cols), occupants center-cropped into drawn window frames | Rust used the wrong object and a crop, not the mask openings | Switched to `house_02` (legacy art merge already loads it); occupants/props are now overlaid only in mask `?` cells; #11 added east of the door | — | Low; culling/labels preserved |
| 2 | Camera framing | Avatar fixed near col 47–50, camera follows | Camera `player.x − 40`, start `x=20` → avatar at col 20 | Left-of-centre target plus a left-edge start | Camera targets `SCREEN_W/2`; `Player::default.x = 50`; home trigger moved to x=50 | — | Low; old saves with x=20 still load (left-of-centre until they walk) |
| 3 | HUD | `Pebbles / Throw: ready / Time` top-right, objective top-left | Objective + HP/MP/GP/XP only; no throw | Throw was explicitly out of scope | Real throw machine (`throw.rs`): `t` consumes a pebble, 30-col arc, 1.0 s cooldown, mushroom burrow + fairy flee reactions; HUD now shows real pebble/cooldown/time | Pebble pickups are not spawned (start with 6) | Medium; new code path, covered by 2 unit tests + capture |
| 4 | Door prompt composition | `[A Knock] #10 Ave A` inline near the door; per-house labels | `[ A / Knock ]` only; separate centred depth address at row 0 | Trigger had no address; address was a global line | `overworld.json` triggers carry `address`; prompt is `[ A / Knock ] #10 Ave A`; top-centre depth address removed | Prompt is still bottom-centre (Python also draws it at row 27, so this is now equivalent) | Low |
| 5 | Ground/vertical stage | Ground starts at sky window (row 5 at Ave A); full trees/houses in foreground; avatar feet row 23 | Ground started at `horizon+6` (row 12) leaving a dark band; houses at the horizon; avatar feet ~18 | Rust staged the facade at the horizon and reused an old anchor | Ground begins at `sky_rows`; trees/houses draw after ground; avatar/actors stand on `SCREEN_H−7`; houses use a foreground baseline | Houses are all on one flat baseline (no per-depth stagger) | Medium (visual, reversible) |
| 6 | Tree composition | Three tree variants, mixed sizes, inter-house trees | One `tree_large` every 36 cols | Single-object loop | Cycles `tree_large` / `_2` / `_3` | No inter-house gap trees or depth-scaled treeline | Low |
| 7 | Depth/content row model | Travel steps 1 row; knock triggers at `row: 30` | 5-row stops; Ave A at row 55 | Deliberate Rust simplification | None: captures kept at equivalent content bands (position 30 ≈ row 55) and documented on the page | To match numbers, Rust must move Ave A to row 30 and update address bands/tests — a gameplay change | Medium if changed |
| 8 | Depth projection | Nearer houses sit lower (`horizon_depth_state`), facades appear at different rows | All visible facades share one baseline | Staged projection, not a real depth window | Baseline moved to the foreground so the matched frame reads correctly | Per-house vertical staggering and backside culling | Medium (larger refactor) |
| 9 | Main Street focal house | A centred `house_02` focal object (treeline centre) occupies the start | First chain house `#7` at screen left | Rust start scene uses the avenue chain everywhere | None | Add a focal house at the start, or shift the first chain house | Low/medium; content decision |
| 10 | Actors | Walking mushroom + fairy, larger silhouettes, follower behavior | Ambient mushroom at x=84, fairy at x=64; no follower | Slice scope | Fairy starts at x=170 so it is visible at Ave A's right edge; reactions wired to throws | Mushroom placement/house association differs; no follower | Low |
| 11 | Sky/clouds | Wide cloud field clipped by `sky_rows` | Seeded 52-cloud field, same `sky_rows` | Ported earlier | None (both show no clouds at `sky_rows=5`) | Cloud density/placement A/B at `sky_rows` 15–25 | Low |
| 12 | Road/dashes/colours | Width formula + pushed rows + crossroads | Same formula/geometry; similar palette | Ported earlier | None | Dash spacing/edge glyphs differ subtly | Low |
| 13 | Objective copy | "Travel to Avenue A and knock on Mushy's door…" | "Choose a weapon and drive off the crow." | Different quest source (travel story vs quest 00) | None | Choose one narrative source | Content decision |

## What actually changed

- `rust/src/houses.rs` — `house_02` facades, mask-aware window occupancy, #11 band, label strips.
- `rust/src/main.rs` — centred camera target, `t` throw key, address-bearing prompts.
- `rust/src/throw.rs` (new) — projectile state, arc, cooldown, impact reaction.
- `rust/src/hud.rs` — objective + real pebbles/throw/time block; T added to the legend.
- `rust/src/scene.rs` — draw order (ground → trees → flowers → houses), feet line, tree variants.
- `rust/src/frame.rs` — ground starts at the sky window; `depth::horizon` kept for parity.
- `rust/src/actors/{mod,mushroom,fairy}.rs` — feet line, `startle_at`, fairy flee state.
- `rust/src/data.rs` + `docs/data/overworld.json` — trigger `address`, home x=50.
- `scripts/capture_rust.py` — new `throw` scenario; door/battle paths adjusted for x=50.
- `scripts/build_compare_page.py` — optional `--before-src`, three-column before/after cards.
- `docs/compare/` — regenerated page plus before/after Rust frames.

Verification: `cargo test` **49 passed**, `cargo fmt --check` clean, `cargo build` **0 warnings**.
Quest flow still captures end-to-end (`/tmp/rc/battle-*.png`).

## What needs a human call

1. **Depth model.** Keep Rust's 5-row stops / Ave A at row 55 (current, gameplay stable) or port Python's 1-row travel and row-30 triggers (changes address bands, saves, captures, tests). Evidence: `docs/compare/img/ave-a-*.png`.
2. **House vertical projection.** Current flat foreground baseline is a cheap approximation. A true `horizon_depth_state` port would stagger near/far houses and let the road show between them, but is a larger rewrite. Evidence: `ave-a-rust.png` vs `ave-a-python.png`.
3. **Main Street composition.** Python starts on a centred focal `house_02`; Rust starts beside chain house #7. Add a focal house (and perhaps suppress chain houses on Main Street) or accept the different start. Evidence: `main-rust.png` vs `main-python.png`.
4. **Objective copy.** Rust shows quest 00's "Choose a weapon…"; Python shows the travel story objective. Pick the canonical text.
5. **Pebble economy.** The throw is real but starts with 6 pebbles and has no pickups; decide whether to port `build_collectible_road_pebbles`.


## Second pass — anchoring, road, spawn (2026-12-02)

Follow-up to the checkpoint, addressing the reviewer's observations:

| Problem | Cause | Fix |
|---|---|---|
| Trees/flowers floated above the ground | Anchored to `ctx.horizon` (the sky line), while houses used `SCREEN_H-4` and actors `SCREEN_H-7` | Added `FrameContext.ground_base`; houses, trees, flowers, actors now share one foreground line (subtracted offsets), and the road corridor skips props |
| Road stuck to the viewport | `road_geometry` centred on `(SCREEN_W-1)/2` | Added `road_center_world = WORLD_W/2` and `road_center_screen = centre - camera_x`; the road and its vanishing point now move with the ground |
| Player started at the left edge and could only walk right | `Player.x=50`, content at x=10..190 | Start at x=550 (avenue centre), initialise the camera to the target, move triggers/houses around the centre; both directions are open |
| Houses hid the street | 32-wide facades every 36 columns | House slots leave a 22-column corridor at x=550; #10/#11 flank it; #10/#11 are also visible from Main Street as the focal pair |

Verification: 49 tests, zero warnings; comparison page rebuilt with
Python / previous Rust / new Rust (`docs/compare`).

Still open: the 5-row vs 1-row depth model, per-house vertical staggering,
objective copy (quest 00 vs travel story), and road pebble pickups.


## Third pass — starting frame, travel, tree anchoring (2026-12-02)

Follow-up to the reviewer's start-frame notes:

| Problem | Cause | Fix |
|---|---|---|
| Player had no house behind them at spawn | Only the avenue chain existed | Focal `house_02` behind the spawn at world row +8, centred on the road; visible while `row < 25` |
| Stepping up/down jumped several spaces | Travel moved one 5-row depth stop per press | `TRAVEL_STEP=1`; the horizon and projected props move one row per press |
| Trees did not follow the ground | Trees were fixed to screen rows | Trees are generated on world rows at the road sides and projected through `window_start`; they scroll past the player |
| Ave A houses too close | 36-column spacing | 54-column spacing; #10/#11 remain the pair around the road corridor |
| Door needed a long walk off the road | Trigger x radius 20 | Door x radius 45 so it is reachable from the road centre, matching travel_v01's wide trigger |

Also moved Ave A content to row 30 (matching `travel_v01`'s trigger row) and
updated the capture scenarios to 15 travel presses. 49 tests, zero warnings.

Still open: per-house vertical staggering, objective copy, pebble pickups.


## Closeout — terrain, horizon, actors (2026-12-03)

The ad-hoc focal house behind spawn and the flat ±40 treeline were replaced by
`rust/src/horizon.rs`, which ports `build_world_treeline_sprites` and
`build_border_treeline_sprites` plus the `horizon_depth_state` backside /
foreground split. Terrain, horizon, player, and the Ave A mushroom/fairy now
have isolated capture layers and exact comparisons:

- Terrain class maps: 0 mismatches at rows 15 and 35.
- Horizon-only: 100% exact glyphs at rows 15/25/35/45.
- Player-only row 15: 100% exact.
- Player + mushroom + fairy row 35: 100% exact.
- Transparency blank masks: 0 mismatches for scene captures at rows 15/25/35/45.
- `cargo test`: **58 passed**; capture canvas is 1024×594 in both builds.

Result pages: `reports/terrain-2026-12-02`, `reports/horizon-2026-12-02`,
`reports/actors-2026-12-02`.

Avenue facades now use Python's six-band layout, road-relative x, and
`horizon_depth_state` projection. House labels match Python exactly at rows
25/35/45 (rows 23/13/3 respectively); the fixed-row Rust flower-box pass was
removed. Interhouse trees, per-house accent/eye/hat variants, moving
window-clipped occupants, and road/actor collision landed in the same pass.
Result page: `reports/anchors-2026-12-03`.

Houses, interhouse trees, and horizon sprites now share one sorted draw list
(`props.rs`); house-only span checks match at rows 25/35/45.

Still open: exact occupant patrol/blink timing; ground scatter remains
generative; blink is disabled for exact actor captures; normal Rust uses its
own cloud/tree generation unless `--parity` loads the Python fixtures.
`cargo test` is 59 green.
