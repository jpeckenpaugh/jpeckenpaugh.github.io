# Lokarta Synthesis Plan

**One game, from four prototypes, without a rewrite**

Prepared: 2026-12-02  
Scope: `/Users/jarad/git/jpeckenpaugh.github.io`  
Constraint: use the parts that exist today; markdown only; no runtime code changes in this pass.

> **Update.** A Rust terminal slice now exists (`rust/`, 28 tests, runnable loop).
> The Python-original plans below still apply to the `docs/app` line. §9 is the
> plan for bringing the high-value world/art pieces into the Rust build before
> adding any new islands or space. **R1–R7 landed 2026-12-02**; see §9.7.

---

## 0. Executive verdict

Lokarta does not have a code-volume problem. It has a **spine problem**.

There are four runtimes:

1. **Root monoliths** — 58 files, 102,616 lines, forked copies of one 100x30 ANSI demo.
2. **`docs/app`** — 63 modules, 18,243 lines, plus 33 JSON content packs. **This is the deployed game.**
3. **Root `app/`** — 2,669 lines, a clean OO skeleton that stops after title/new-game.
4. **`prototype/world_story`** — 1,231 lines, ignored by its own 15-line launcher.

The deployed `docs/app` already has the hard, unglamorous parts: save slots, quest state, data loaders, command routing, browser input, audio, and a playable title → new game → story → battle loop. I verified that loop by driving the real program in a PTY: it creates a save, opens the Homestead story, transitions to Forest, and reaches a live Baby Crow battle.

The monoliths have the part that makes Lokarta *feel* like Lokarta: the scrolling cottage world, street travel, address HUD, and the richest battle presentation. But they have no save system, no data-driven quests, and three full-file language forks.

**The call: keep `docs/app` as the one runtime spine, and treat the monoliths as a component quarry.** Port the overworld renderer/travel controller and selected battle/menu presentation into `docs/app`; do not port `docs/app` into a monolith, and do not adopt the clean prototype as a fifth runtime.

The first proof is not "all four merged". It is one vertical slice:

> title → new game → overworld street → Mushy's door → quest 00 dialog → Baby Crow battle → quest reward → save → quit → Continue restores the street and the completed quest.

Gen 2 already proves five of those seven links. Only the overworld link is missing.

---

## 1. Honest assessment

### 1.1 What is actually good

| Asset | Evidence | Why it matters |
|---|---|---|
| **`docs/app` runtime** | 63 modules, 18,243 lines; boots via `cd docs && python3.14 main.py`; deployed by GitHub Pages | Only generation with save/load, 100 slots, quest state, data loaders, audio, and browser input in one loop. |
| **Content packs** | 33 distinct JSON documents: 24 quests, 70 items, 23 base opponents, 7 venues, 3 scenes, 6 NPCs, 5 followers, spells/effects, colors/glyphs/frames, music | The game already has content, not just code. Most packs are engine-agnostic. |
| **Quest engine** | `docs/app/questing.py` (995 lines): requirements, objectives, events, grants, flags, dialog, trials | This is the most reusable system in the repo. It is already wired to `quests.json` and `quest_events.json`. |
| **Save system** | `docs/app/data_access/save_data.py` (240 lines), `docs/saves/slotNN.json`, browser `syncSaves` | Versioned, multi-slot, already deployed. Gen 4's single-slot service is strictly weaker. |
| **Battle core** | `docs/app/loop.py` battle funcs (~843 lines) + `combat.py` (185) | Object-based, data-driven opponents, spells, loot, status, target selection. Works today. |
| **Overworld renderer** | `cottage_v04.py` (2,036) + `travel_v01.py` (3,714) | The distinctive 100x30 cottage/street look, camera, address lookup, NPC sprites, triggers. Nothing in Gen 2 looks like this. |
| **UIBox** | `prototype/world_story/ui_box.py` (348 lines); already imported by `travel_v01` | Clean `UIBoxSpec` / `UIBoxLayout` / `draw_ui_box(_animated)` API. The best menu/dialog primitive in the repo. |
| **Battle presentation** | `ui_v08.py` battle log/HUD/targeting, roughly lines 1908-4981 | Richer than Gen 2: typewriter log, party HUD, opponent HUD, spell/target choreography. |
| **Title panorama** | `docs/app/rendering/title_panorama.py` (440), byte-identical to root `app/` copy | Already deployed and already good. Do not rebuild it. |

### 1.2 What is duplicate

| Thing | Copies | Evidence |
|---|---|---|
| **Battle resolvers** | 3 (+ layout library) | `ui_v08.py` sim ~753 lines + presentation ~1,452; `docs/app/loop.py` ~843 + `combat.py` 185; `prototype/world_story/battle.py` 190; `battle_scene.py` 914 is a layout/demo library, not a fourth resolver. |
| **Title/new-game** | 4-5 | `ui_v08` specs, Gen 2 title flow, Gen 4 `TitleScene` + `NewGameWorkflow`, `title_new_v01.py`, `title_scene*.py`. |
| **World renderers** | 4 | `cottage_v04`, `world_v01`, `travel_v01`, `layers_v05b` (plus 13 `layers_*` variants). |
| **Save systems** | 3 | Gen 2 `SaveData` (100 slots), Gen 4 `SaveGameService` (1 slot), monoliths (none). |
| **i18n** | 3 full forks | `ui_v08.py`, `ui_v08_esp.py`, `ui_v08_pt_br.py`; ~544 changed lines EN→PT, ~1,141-line diff EN→ES. No `t()` function; copying the file *is* the translation system. |
| **JSON content** | 3 copies | 120 `.json` files total, but only **33 distinct content documents**; 99 are copies (`docs/data`, `legacy/data`, `legacy/docs/data`), the rest are saves/manifests. |
| **Tests** | 2 copies | `docs/tests` and `legacy/tests`; same 8 tests, same 2 failures. |

### 1.3 What is dead weight

- **Root monoliths**: 58 files / 102,616 lines, 45% of all Python in the repo. `ui_*` alone has 12 versions; `battle_scene_*` has 12; `layers_*` has 13. Most are complete forks of the same game.
- **`legacy/`**: 6.8 MB, 17,801 lines of app code, 33 duplicate data files, 112 scratch text files, and a stale test suite. It is an archive, not a branch.
- **Root `app/` (Gen 4)**: 2,669 lines. Good boundaries, but only title/asset explorer/new game; README's next steps are TownScene, battles, encounters — i.e. the game. Its title panorama is already duplicated into `docs/app`.
- **`prototype/world_story`**: 1,231 lines. Its 15-line launcher calls `travel_v01.main(world_story_mode=True)` and ignores the package. Only `ui_box.py` (348) is uniquely valuable.
- **Art scratch**: 230 `.txt` fragments (112 in `legacy/tmp`, 39 in `legacy/docs/tmp`, 39 in `docs/tmp`, 35 at root), 6 `.monojson` files (2.6 MB) with **zero code references**, and 99 duplicated JSON documents.

### 1.4 The single biggest structural risk

**There is no shared state/save/input contract, and the developer's instinct is to fork rather than integrate.**

Every generation has its own loop, its own player object, its own input handling, and its own notion of a scene. That is why the June restart failed: `prototype/world_story` is a fifth clean implementation that never got wired to the launcher. The next merge is one bad afternoon away from becoming the sixth.

The mitigation is procedural as much as technical:

- One runtime: `docs/app`.
- One save schema: `docs/saves`.
- One input adapter.
- Port behind a narrow adapter, then delete the source from the working tree (after tagging).
- Ship the vertical slice before any content expansion or i18n work.

### 1.5 Conflicts the evidence creates, and the calls

| Conflict | Tradeoff | Call |
|---|---|---|
| Gen 2 is deployed but its battle UI is plainer | Monolith battle presentation is better; Gen 2 battle systems are actually wired to quests/saves | **Gen 2 runtime wins.** Port battle log/HUD/targeting presentation into Gen 2. Do not move save/quest/data into the monolith. |
| Monolith overworld is the identity, but monoliths have no save | Porting world into Gen 2 costs 6-8 days; porting save/quests into monolith costs 3-4 weeks and risks the i18n forks | **Port the world into Gen 2.** It is the smaller, safer direction. |
| Gen 4 has better scene/service boundaries | It is only a title screen; rewriting Gen 2 around it would be a rewrite | **Copy the boundary idea, not the code.** Delete Gen 4 after the title panorama is confirmed identical. |
| Prototype package is cleaner than `travel_v01` | It is incomplete, ignored, and reimplements battle/dialog/story | **Keep `ui_box.py` only.** Do not adopt the package. |
| Monoliths have richer language content | Three 7k-line forks that drift | **One catalog, EN source, ES/PT-BR dictionaries.** Localize UI chrome first; content localization is post-slice. |

---

## 2. Target architecture

### 2.1 Spine: `docs/app`, one-way imports

**Chosen spine:** `docs/main.py` + `docs/app/`.

Why, from evidence:

- It is the only runtime that actually runs end-to-end today (title, new game, save, quest dialog, Forest, battle).
- It is the only runtime with a save format and 100 slots.
- It is the only runtime with data-driven quests and 33 content packs.
- It is the GitHub Pages deployment root; browser input, IDBFS save sync, and `audio.js` already target it.
- It has tests, even if two are stale.
- The alternatives fail the "ship" test: monoliths have no save; Gen 4 has no game; the prototype has no launcher.

**One-way rule:** `docs/app` may import ported code from `docs/app/world`, `docs/app/ui`, `docs/app/combat`. It may **not** import `ui_v08`, `travel_v01`, `cottage_v04`, `battle_scene`, `legacy`, root `app/`, or `prototype/` at runtime. Ports are copies with tests, not live dependencies.

### 2.2 Target module boundaries

```
docs/
  main.py                  # boot + run loop only; target < 250 lines
  app/
    bootstrap.py           # composition root (keep)
    application.py         # NEW: Mode enum, dispatch, transitions (~250-350)
    state.py               # RunState + UIState + SaveMeta; target < 200
    models.py              # Player, Opponent, Frame (keep; split later)
    questing.py            # keep (995)
    combat.py              # grow into the single resolver (~600-800)
    loop.py                # TEMPORARY command handlers; shrink 4,121 -> < 1,200 by P5
    world/                 # NEW: overworld only
      controller.py        # movement, camera, triggers, HUD (~500-700)
      render.py            # cottage landscape -> 30-line canvas (~600-800)
      sprites.py           # house/tree/mushroom/fairy/crow builders (~300-400)
      triggers.py          # data-driven trigger lookup (~100)
    ui/
      rendering.py         # THE renderer (keep)
      screens.py           # frame builders (keep; split by screen later)
      box.py               # NEW: ported UIBox (348)
      dialogue.py          # NEW: quest dialog -> UIBox (~120-180)
      text.py              # i18n `t()` + format_text
      ansi.py, layout.py, constants.py
    data_access/           # one loader per JSON (keep)
    audio.py               # keep; unify with docs/music.py
  data/                    # canonical content
    i18n/en.json, es.json, pt-BR.json
  saves/                   # slotNN.json + last_slot.json
```

Do **not** rename `docs/app` or move 63 files in one commit. The boundaries above are logical targets achieved by extraction; directory churn is a separate, low-value risk.

### 2.3 Scene/state loop

Keep the existing 100x30 `Frame` renderer. Replace the 50-boolean decision tree incrementally with an explicit mode controller.

```text
main()
  ctx = create_app()                    # bootstrap
  state = GameState.new(ctx)
  while running:
      controller = controllers[state.mode]
      frame = controller.render(ctx, state)     # Frame, may set raw_lines
      render_frame(ctx, frame)                  # one renderer
      key = input.read(timeout=controller.timeout)
      result = controller.handle(ctx, state, key)
      apply(result)                             # transition / save / message
```

Modes:

- `TITLE` — title + new-game workflow + asset explorer entry.
- `OVERWORLD` — street travel, camera, address HUD, trigger prompts.
- `DIALOG` — quest dialog, choices, continue.
- `BATTLE` — existing battle state machine, rendered over an overworld or forest backdrop.
- `VENUE` — shop/hall/inn/temple/smithy/alchemist/portal.
- `MENU` — inventory, spellbook, quests, stats, followers, options.

Keep `GameState` as the root object for now. Add `mode` plus a small `ui` namespace; split `RunState` / `UIState` after the slice, not before. The current `state.py` is only 90 lines; the problem is not the dataclass, it is that `loop.py` branches on every flag.

**Renderer:** `docs/app/ui/rendering.py::render_frame` wins. It already supports `Frame.raw_lines` as a full-screen escape hatch (used by preflight and asset explorer). That is the integration seam: the overworld and custom battle HUD produce 30 ANSI lines into `raw_lines`; Gen 2 keeps input, save, quests, and transitions. There is no second global renderer.

**UI boxes:** port `prototype/world_story/ui_box.py` to `docs/app/ui/box.py` unchanged except imports. Use it for dialogue, quest prompts, and battle command panels. This is the fastest way to get the monolith's polish without importing the monolith.

### 2.4 Where save data lives

**Canonical:** `docs/saves/slotNN.json` + `docs/saves/last_slot.json`, owned by `docs/app/data_access/save_data.py`.

Keep the existing envelope:

```json
{ "version": 2, "player": {...}, "quests": {...}, "flags": {...}, "meta": {...} }
```

Add `player.world`:

```json
{ "x": 515, "y": 30, "facing": "right", "stage": "find_mushy" }
```

`Player.to_dict()` / `from_dict()` must round-trip it. Save on: new game, scene/location transition, battle end, quest complete, quit. Do not save on every keypress. Version 1 saves load with defaults; there is no Gen 4 save migration because Gen 4 was never deployed.

### 2.5 Where i18n lives

**Target:** `docs/data/i18n/en.json`, `es.json`, `pt-BR.json` + `docs/app/ui/text.py::t(key, **fmt)`.

- English is the source of truth.
- Keys are namespaced: `title.new_game`, `battle.command.attack`, `quest.island_01_quest_00.dialog.0`.
- `docs/data/text.json` becomes the default `battle.*` namespace or is folded into `en.json`.
- ES/PT-BR strings are extracted from the `ui_v08_esp` / `ui_v08_pt_br` forks once, then the forks are retired.
- Runtime switch via `LOKARTA_LANG` and a title/options control.
- Ship English first. Localize UI chrome for ES/PT-BR; content/quest text localization is a later content pass.

This replaces the current "copy 7,000 lines and translate literals" mechanism, which has already drifted.

### 2.6 KEEP / PORT / RETIRE

Line counts are measured; effort is a range for one developer plus AI agents, including verification.

| Subsystem | Source | LOC | Decision | Effort |
|---|---|---|---:|---|
| Gen 2 runtime | `docs/main.py`, `docs/app/**` | 18,243 | **KEEP** | 0 |
| Content packs | `docs/data/*.json` | 33 files | **KEEP** | 0.5d merge |
| Save slots | `docs/app/data_access/save_data.py` | 240 | **KEEP** | 1d schema v2 |
| Quest engine | `docs/app/questing.py` | 995 | **KEEP** | 2d tests/edge cases |
| Battle core | `loop.py` 3278-4121 + `combat.py` | ~1,030 | **KEEP→extract** | 3-4d |
| Title panorama | `docs/app/rendering/title_panorama.py` | 440 | **KEEP** | 0.5d |
| Input | `docs/app/input.py` | 143 | **KEEP→fix** | 1-2d |
| Audio | `docs/app/audio.py` + `docs/music.py` | 795 | **KEEP** | 1d unify |
| Tests | `docs/tests` | 247 | **KEEP→fix** | 1d |
| UIBox | `prototype/world_story/ui_box.py` | 348 | **PORT** | 0.5-1d |
| Overworld renderer | `cottage_v04.py` | 2,036 | **PORT ~50%** | 4-6d |
| Travel controller | `travel_v01.py` | 3,714 | **PORT ~30%** | 4-6d |
| Story triggers | `travel_v01` trigger table | ~300 | **PORT as JSON** | 1-2d |
| Battle presentation | `ui_v08.py` 1908-4981 | ~2,300 | **PORT ~35%** | 4-6d |
| i18n strings | `ui_v08_esp/pt_br` diffs | ~544 strings | **PORT** | 2-3d |
| Water biome | `battle_v03_water.py` | 2,522 | **DEFER** | 2-3d |
| Root monoliths | 58 `*.py` | 102,616 | **RETIRE** | 1-2d archive |
| Gen 4 `app/` | `app/**` | 2,669 | **RETIRE** | 0.5d |
| `legacy/` | app/data/tests/tmp | 17,801 | **RETIRE** | 1-2d |
| `prototype/` | except `ui_box.py` | 883 | **RETIRE** | 0.5d |
| Scratch art | `.monojson`, `tmp/*.txt` | 2.6 MB + 190 files | **ARCHIVE** | 1d audit |

**Net:** keep ~21k lines of Gen 2 plus port ~3,000-4,500 lines of proven monolith code. Retire ~124k lines from the working tree. That is a merge, not a rewrite.

---

## 3. The vertical slice

### 3.1 The loop

```text
Title
  └─ New Game (existing TITLE_* flow, slot 1, save)
       └─ Overworld: spawn on Main Street near #10 Ave A
            ├─ walk left/right/up/down, camera follows, address HUD
            ├─ approach Mushy's door -> [A Knock]
            ├─ DIALOG: quest 00 "A Crow and a Mushroom" (6 entries)
            ├─ BATTLE: Baby Crow over the street backdrop
            ├─ victory -> quest complete flag + loot + return to street
            └─ SAVE: player.world, quests, flags
Continue
  └─ restores street position, quest complete state, HP/MP/GP
```

This is deliberately the existing `island_01_quest_00` content. It already has a `baby_crow` trial, six dialog entries, a `mycostaff` grant, and a completion flag. The only new content needed is the street trigger row.

### 3.2 What must be ported

| Port | From | To | Size | Notes |
|---|---|---|---:|---|
| Box primitive | `prototype/world_story/ui_box.py` | `docs/app/ui/box.py` | 348 | Copy nearly verbatim; change package import only. |
| Movement/camera | `travel_v01.py` (`main`, `update_*`, camera, address) | `docs/app/world/controller.py` | ~500-700 | Strip `world_story_mode` battle/graft branches; expose `handle_key`, `render_canvas`. |
| Landscape | `cottage_v04.py` (`build_scene_zones`, `build_ground_rows`, road/crossroad, houses, treeline, player) | `docs/app/world/render.py` | ~600-800 | Keep the 100x30 layering model; drop demo main and layer inspector. |
| Sprites | `cottage_v04.py` / `ui_v08.py` builders | `docs/app/world/sprites.py` | ~300-400 | House, tree, mushroom/fairy, crow, player frame; data from `objects.json`/`opponents.json`. |
| Trigger data | `travel_v01.WORLD_STORY_TRIGGERS` | `docs/data/overworld.json` | 1 row | `id`, `x`, `y`, `address`, `prompt`, `title`, `body`, `quest_id`, `battle_opponent`. |
| Dialog adapter | `quests.json` + `ui_box.py` | `docs/app/ui/dialogue.py` | ~120-180 | Load quest 00 dialog; A advances; S cancels. |
| Battle reuse | `docs/app/loop.py` battle path | `docs/app/combat.py` / controller | ~150-250 | Make battle location-agnostic; pass the overworld canvas as backdrop. |
| Save fields | `Player.to_dict/from_dict` | `docs/app/models.py` | ~60 | `world: {x,y,facing,stage}`; bump schema to 2. |
| Frame adapter | `Frame(raw_lines=...)` | `docs/app/ui/screens.py` | ~50 | Already supported by `render_frame`. |

**Do not port:** `travel_v01`'s battle simulation, story HUD, `world_story_mode` flag soup, `prototype/world_story` battle/dialog/travel, or `world_v01` demo director. Gen 2 already owns those responsibilities.

### 3.3 Exact files involved

Runtime after the slice:

- `docs/main.py` — boot, preflight, loop.
- `docs/app/bootstrap.py` — context.
- `docs/app/application.py` — mode dispatch (new).
- `docs/app/state.py` — `mode`, `overworld`, UI fields.
- `docs/app/loop.py` — title/new-game/battle/venue command handlers.
- `docs/app/models.py` — `Player.world`.
- `docs/app/questing.py` — quest 00 start/complete.
- `docs/app/combat.py` — battle resolution (extracted).
- `docs/app/world/controller.py`, `render.py`, `sprites.py`, `triggers.py` — new.
- `docs/app/ui/box.py`, `dialogue.py`, `text.py` — new/updated.
- `docs/app/ui/screens.py`, `rendering.py` — raw-lines adapter.
- `docs/app/data_access/quests_data.py`, `save_data.py` — existing.
- `docs/data/overworld.json` — one trigger.
- `docs/data/quests.json` — existing quest 00; no rewrite.
- `docs/data/opponents.json` — `baby_crow`; verify art/stat block.

### 3.4 Acceptance

Runnable:

```bash
cd docs
python3.14 main.py
```

Scripted, headless (new `scripts/smoke_slice.py`, PTY + pyte):

```bash
uv run --with pyte python scripts/smoke_slice.py
```

Assertions:

- screen is exactly 100x30 and contains `Lokarta` on title;
- New Game creates `docs/saves/slot1.json`;
- after input sequence, frame contains `#10 Ave A` and `[A Knock]`;
- dialog contains `A Crow and a Mushroom` text;
- battle frame contains `Baby Crow` and `Attack`;
- after victory, save JSON has `quests.island_01_quest_00.state == "complete"` (or the actual flag key used by `questing.py`);
- Continue reload restores `player.world.x/y/stage` and the quest flag;
- no import of retired modules appears in `docs/app` or `docs/main.py`.

---

## 4. Phased plan

Assumptions: one developer, AI agents for porting/test scaffolding, 3-5 focus days per phase. Estimates include verification; AI does not remove the need to playtest.

### P0 — Freeze and baseline (1-2 days)

**Goal:** make the current state recoverable and measurable before deleting anything.

Tasks:
- `git tag -a archive/pre-synthesis-2026-12-02 -m "All four generations, pre-synthesis"`; push tag.
- `git bundle create ../lokarta-archive-2026-12-02.bundle --all`.
- Run and record the baseline: `cd docs && python3.14 -m unittest discover -s tests -v` → 8 tests, 6 pass, 2 errors (RouterContext missing 16 args). Record the same for `legacy/tests`.
- Capture a 60-second PTY transcript of title → new game → Homestead → Forest → battle, and save it under `reports/` (text/JSON, not code).
- Inventory script output: file counts, duplicate groups, unreferenced `.monojson`.

Delete at end: nothing.

### P1 — Spine, input, save correctness (3-4 days)

**Goal:** the existing loop becomes trustworthy.

Tasks:
- Fix Enter semantics: `ENTER` should be `CONFIRM` in title/dialog/menus; it currently maps to `START` and opens the Options overlay at the title. I reproduced this. Keep Options on a deliberate key (`?`/`Tab`) or only in free-roam.
- One input adapter: persistent cbreak for the session, timeout reads, arrow escape handling, browser queue. Stop setting/restoring termios on every key.
- Remove `Player.__setattr__` debug logging to `tmp/quest_debug.log` (models.py); it writes on every temp ATK/DEF change.
- Remove dynamic `title_*` / `asset_explorer_*` attributes from `Player`; put them in `UIState`.
- Move data validation out of the boot path into `scripts/check_data.py`; preflight should be a progress splash, not a per-file sleep loop.
- Add `scripts/run.sh` and `scripts/smoke_boot.py`.
- Add tests: title render, new-game save, save reload, Enter=confirm, quest event.

Acceptance:
- `cd docs && python3.14 -m unittest discover -s tests -v` → 8/8, plus new tests.
- PTY: pressing Enter on title starts New Game (or is ignored), never opens Options.
- New game → save → quit → restart → Continue restores the same player.
- Terminal boot to title < 2s on the dev machine.

Delete at end: the stale `legacy/tests` duplicate (after recording baseline), the debug log code.

### P2 — Overworld port (5-7 days)

**Goal:** prove the world can live inside Gen 2 without a fifth runtime.

Tasks:
- Create `docs/app/world/`; copy the cottage zone/ground/road/house/treeline/player builders.
- Copy travel movement, camera clamping, address lookup, and walk frames. Strip `world_story_mode`, battle sim, and story HUD.
- Add `Mode.OVERWORLD`; render through `Frame(raw_lines=canvas)`.
- Add `docs/data/overworld.json` with the street layout and one trigger (Mushy's door).
- Add `player.world` to save schema; save on entry/exit.
- Add a temporary debug key to return to Town for testing.
- Add snapshot test: render a fixed world position, compare visible text (not ANSI codes) to a fixture.

Acceptance:
- New Game → overworld; walk Main Street; address HUD changes; camera clamps at edges; `q`/Esc returns to title.
- `rg -n "from (ui_v08|travel_v01|cottage_v04|battle_scene)|import (ui_v08|travel_v01|cottage_v04|battle_scene)" docs/app docs/main.py` → no matches.
- 100x30 frame; no writes outside `docs/saves`.
- 60-second playtest with no traceback.

Delete at end: root `app/` (Gen 4) after `diff -q app/rendering/title_panorama.py docs/app/rendering/title_panorama.py` confirms identical; `docs/ui_v07*`; `docs/battle_scene.py` if only `ui_v07` used it.

### P3 — Vertical slice: quest → battle → save (4-6 days)

**Goal:** one complete, reloadable game loop.

Tasks:
- Trigger at #10 Ave A opens UIBox dialog from `island_01_quest_00`.
- Start quest 00 via `questing.start_quest`; grant `mycostaff`; set flags as the JSON says.
- Transition to battle with `baby_crow`; reuse the Gen 2 resolver; render over the street backdrop.
- On victory: apply loot, complete quest 00, return to street, save.
- On defeat: existing retry/defeat path; no save corruption.
- Port the `ui_v08` typewriter battle log and party/opponent HUD only if the base battle frame is stable; otherwise ship the Gen 2 battle panel for the slice and port polish in P4.
- Build `scripts/smoke_slice.py` with the assertions in §3.4.

Acceptance:
- Scripted slice passes twice in a row from a clean `docs/saves`.
- Manual playthrough: title → new game → walk → knock → 6 dialog entries → battle → victory → save → quit → Continue restores street and completed quest.
- `docs/saves/slot1.json` contains `world`, `quests.island_01_quest_00`, `flags.island_01_quest_00_complete`.
- No new root `.py` files.

Delete at end: root monoliths (all 58 `*.py`, `*.monojson`, root `main.py`) after port; `battle_scene_*` variants; `travel_v01.py`, `cottage_v04.py`, `world_v01.py`, `quest_v01.py`, `story_scene*`, `title_*`, `layers_*`, `battle_v0*`; `prototype/` and `world_story_v01.py` after `ui_box.py` extraction. Tag `archive/root-prototypes`.

### P4 — Consolidation, i18n, content merge (4-5 days)

**Goal:** remove the duplicate mechanisms that will otherwise re-drift.

Tasks:
- Merge the 3 legacy-only objects (`house_02`, `small_vial`, `vials`) into `docs/data/objects.json`; verify `render.py` previews.
- Create `docs/data/i18n/` catalogs; add `t()`; extract EN/ES/PT-BR UI strings from the `ui_v08` forks.
- Replace hardcoded UI labels in `screens.py`, `loop.py`, and the new box/dialogue code with keys.
- Add a catalog-parity test: all locales have the same keys; missing keys fall back to EN.
- Unify audio: `docs/music.py` schema + `legacy/instruments` timbres into `docs/app/audio.py`; one song/sfx registry.
- Port the battle log/HUD polish and the `UIBox` command panel if not already done.
- Fix the two router tests with a shared `make_router_context()` fixture; delete the duplicated legacy tests.
- Add `scripts/check_duplicates.py` (base-name + similarity) and a CI/pre-commit hook.

Acceptance:
- `LOKARTA_LANG=es python3.14 main.py` renders Spanish title/commands; `pt-BR` likewise; unknown keys fall back.
- `python3.14 scripts/check_duplicates.py` reports zero new variant groups.
- `python3.14 -m unittest discover -s tests -v` → 12+ tests, all pass.
- Same save file loads under all locales.

Delete at end: `legacy/` entirely after data merge; `docs/tmp`; root `*.txt`; `.monojson`; `ui_v08_esp/pt_br`; `docs/ui_v07*`; `prototype/`; `app/`.

### P5 — Hardening and release (3-5 days)

**Goal:** make "single game" true on disk and in the browser.

Tasks:
- Test the deployed page in Chromium/WebKit: Pyodide boot, input, save sync, reload, Continue.
- Add save migration test v1→v2; add corrupt-save recovery (rename bad slot, show message).
- Profile the cold boot; lazy-load nonessential JSON; precompute validation; target < 8s cold / < 2s warm.
- Remove dead mode flags and dynamic attributes; shrink `loop.py` toward < 1,200 lines.
- Update `docs/README.md` and root `README.md` to describe one game and one entry point.
- Final kill-list pass; update asset manifest; tag `v0.1.0-slice`.

Acceptance:
- Deployed URL completes the same slice; save survives reload.
- `git ls-files '*.py'` shows only `docs/app/**`, `docs/main.py`, `scripts/**` (plus tests).
- No `legacy/`, `app/`, root monolith, `prototype/` in the working tree; archive tag exists.
- Definition of done §8 passes.

Delete at end: anything still on the kill list; the plan's temporary scripts if superseded.

---

## 5. Content inventory and salvage

### 5.1 What exists

- **120 `.json` files = 33 distinct content documents × 3 copies + 21 saves/manifests.**
- **230 `.txt` files**, mostly ANSI fragments: 35 root, 39 `docs/tmp`, 39 `legacy/docs/tmp`, 112 `legacy/tmp`, 5 loose.
- **6 `.monojson`** (2.6 MB): crow, fairy_baby, guy_01, mushrooms, trees, vial_and_bottle. **No code references found.**
- **17 root saves** + 2 legacy saves; `docs/saves` is the canonical runtime save directory.
- **Git:** single `main`; recent history is mostly "wip"; no tags before this plan.

### 5.2 Salvage map

| Pack / asset | Used by | Maps to | Verdict |
|---|---|---|---|
| `objects.json` (53 objects) | title panorama, scene render, cottage/travel sprites | title, town, forest, overworld | **KEEP**; merge `house_02`, `small_vial`, `vials` from `legacy/data` |
| `scenes.json` (3: town/forest/title) | Gen 2 command lists, backgrounds | town/forest/title | **KEEP**; add `street` only if command routing needs it |
| `venues.json` (7) | shop/hall/inn/temple/smithy/alchemist/portal | town services | **KEEP** |
| `quests.json` (24) + `quest_objectives.json` + `quest_events.json` + `stories.json` | `questing.py` | quest arcs, quest 00 | **KEEP**; quest 00 is the slice |
| `opponents.json` (23 base + variants) | battle | encounters | **KEEP**; verify `baby_crow` art/arrival |
| `items.json` (70) | inventory/economy | loot/shop | **KEEP**; `mycostaff` needed by quest 00 |
| `spells.json` + `spell_effects.json` + `spells_art.json` + `abilities.json` | combat/spellbook | battle | **KEEP** |
| `players.json` (2), `npcs.json` (6), `followers.json` (5), `characters.json` (1) | avatars/party/town | new game, dialog, followers | **KEEP** |
| `colors.json` (51), `glyphs.json`, `frames.json` | renderer | all screens | **KEEP** |
| `music.json` (17 KB) | audio/browser Web Audio | all screens | **KEEP**; unify legacy synth instruments |
| `title_screen.json`, `menus.json`, `commands.json` | title/options | UI | **KEEP** |
| `portal_screen`, `spellbook_screen`, `quests_screen`, `followers_screen` | menus | UI | **KEEP** |
| `legacy/data` extra 3 objects | cottage scenes | overworld | **MERGE 3 objects**, then archive |
| Root `.monojson` (6) | none found | raw sprite source | **ARCHIVE** |
| Root `*.txt` (35), `docs/tmp` (39), `legacy/tmp` (112) | old prototypes/scratch | raw art fragments | **AUDIT then ARCHIVE** |
| `battle_v03_water` water palette/arenas | battle demo | optional second biome | **DEFER** |
| `layers_v05b` zone schema | layer inspector | documentation | **REFERENCE only** |

### 5.3 What is orphaned

- `battle_v03_water.py` (2,522) and `battle_v01/v02/v03` presentation forks.
- `layers_v01` through `layers_v05b` (13 files) — useful only as a zone-schema reference.
- `story_scene.py` + v2/v3/v4; `title_new_v01.py`; `title_scene*.py`; `world_v01.py`; `quest_v01.py`.
- `docs/ui_v07*` and `docs/ui_v08*` (the forks) after string extraction.
- `legacy/tmp` (112 files), `legacy/docs/tmp` (39), `docs/tmp` (39).
- All 6 `.monojson` files (2.6 MB) until someone proves a loader.
- Root `saves/` (17 old saves) — archive; do not mix with `docs/saves`.

---

## 6. Risks and fuses

| # | Risk / fuse | Evidence | Mitigation |
|---|---|---|---|
| 1 | **The "10-second preflight" is mostly boot theatre** | `run_data_preflight` loops 33 files, renders a full frame per file, and sleeps to `start + progress * 1.0`; only quests/events/spells get schema checks. Terminal is ~1s; web cold start adds Pyodide 0.29.2 + 4.5 MB `docs/` copy. | Move validation to `scripts/check_data.py` at build time; lazy-load nonessential packs; keep a splash but don't block on 33 full renders; measure cold/warm separately. |
| 2 | **Enter opens Options instead of confirming** | Reproduced in the running Gen 2: Enter on title sets `options_mode`; `normalize_input_action` maps `ENTER`→`START`; Gen 4's `InputAdapter` maps `\r`→`options` too. | One input mapper: `ENTER`→`CONFIRM` in title/dialog/menus; Options only in free-roam on `?`/`Tab`. Add a PTY regression test. |
| 3 | **Terminal input differences** | Gen 2 calls `tty.setcbreak`/restore per key; `read_keypress_timeout` uses `select`; ESC alone blocks reading two more bytes; browser path uses a queue. | Persistent cbreak for the session; one adapter for POSIX/Windows/browser; timeout reads; test under real PTY and in Pyodide. |
| 4 | **State duplication / "duplicate-key-init" class bugs** | AST audit found **zero** live duplicate keywords in current dict/call literals. The real duplication: `GameState` has ~50 fields; `Player` receives dynamic `title_*`, `asset_explorer_*`, `has_save`; `current_venue_id` exists on both; `Player.__setattr__` writes a debug log. | Split `UIState` from `RunState`; delete dynamic `setattr`; one owner per flag; add a test that enumerates `Player` fields; remove debug logging. |
| 5 | **i18n drift** | Three full 7k-line forks; ~544 changed lines EN→PT; no `t()`; `text.json` is 464 bytes of battle strings only. | One catalog; EN source; parity test; forks retired after extraction; UI chrome first, content later. |
| 6 | **Test staleness** | Both `docs/tests` and `legacy/tests`: 8 tests, 6 pass, 2 error because `RouterContext` now needs 16 more data sources. No tests for title, input, travel, or battle end. | One shared fixture builder; delete legacy duplicate; add 5 smoke tests (boot, Enter, save round-trip, quest event, slice). |
| 7 | **The duplicate-file habit** | 58 root `.py`; 12 `battle_scene*`; 13 `layers*`; 12 `ui*`; 70% "wip" commits. `prototype` is the fifth fork. | No new root `.py`; all runtime code under `docs/app`; archive tag before deletion; `check_duplicates.py`; one file per subsystem; delete source after each port. |
| 8 | **Browser/runtime drift** | Local Python 3.14; Pyodide pinned 0.29.2; save sync via `js.syncSaves`; terminal-only code paths. | Test the deployed page every phase; avoid 3.14-only syntax in new code unless Pyodide proves it; keep a `WEB_MODE` smoke test. |
| 9 | **Save compatibility / corruption** | v1 saves in the wild (17 root saves, docs slots); new `world` fields; save writes on many actions. | Schema v2 with defaults; migration test; atomic write (temp + rename); corrupt-slot recovery; back up before migration. |
| 10 | **The port becomes a fifth prototype** | `prototype/world_story` already failed this way: clean package, ignored launcher. | Timebox P2; port behind one `OverworldController` adapter; delete originals after P3; ship slice before polish. |

---

## 7. Kill list

Do this in order. Nothing is lost: tag + push + bundle first.

### Step 0 — Preserve (before any deletion)

```bash
git tag -a archive/pre-synthesis-2026-12-02 -m "All four generations before synthesis"
git push origin archive/pre-synthesis-2026-12-02
git bundle create ../lokarta-archive-2026-12-02.bundle --all
```

Optionally create `archive/monoliths` pointing at the same commit and push it. Tags are enough; a branch is convenient for browsing.

### Step 1 — Delete Gen 4 (after P2)

- `app/` (2,669 lines, 15 modules)
- root `main.py` (9-line launcher)

Gate: `diff -q app/rendering/title_panorama.py docs/app/rendering/title_panorama.py` is empty; Gen 2 title works.

Tag: `archive/gen4-skeleton`.

### Step 2 — Delete the prototype (after P3)

- `prototype/world_story/battle.py`, `dialog.py`, `input.py`, `main.py`, `story.py`, `travel.py`, `constants.py`, `assets.py`
- `prototype/world_story/__init__.py`
- `world_story_v01.py`

Keep only `ui_box.py` until it is copied to `docs/app/ui/box.py` and tested.

Tag: `archive/prototype-restart`.

### Step 3 — Delete root monoliths (after P3 port is green)

Delete **all** root `*.py`:

`battle_scene.py` + 11 `battle_scene_*`; `battle_v01/v02/v03/v03_water`; `cottage_v01-v04`; `layers_v01-v05b` (13); `quest_v01`; `story_scene*` (4); `title_scene*` (2); `title_new_v01`; `travel_v01`; `ui_v01-v08` + `_esp`/`_pt_br` (12); `world_v01`; `world_story_v01`; `cloud_demo`; `main.py`.

Also archive root `*.monojson` (6, 2.6 MB) and root `*.txt` (35) after an art audit.

Gate: `rg` proves `docs/app` and `docs/main.py` do not import any of them; slice passes from a clean checkout.

Tag: `archive/root-prototypes`.

### Step 4 — Delete legacy (after P4 data merge)

- Merge `legacy/data/objects.json` extra keys: `house_02`, `small_vial`, `vials`.
- Verify `docs/data` previews; then delete:
  - `legacy/app/` (17,801 lines)
  - `legacy/docs/` (including the 820-line duplicate entry)
  - `legacy/tests/`
  - `legacy/tmp/` (112 files)
  - `legacy/saves/`
  - `legacy/data/` after merge
  - `legacy/music.py`, `legacy/render.py`, `legacy/color_map.py`, `legacy/instruments/` after audio/tool decisions

Keep `docs/render.py` and `docs/color_map.py` as developer tools, moved to `scripts/tools/` if desired.

Tag: `archive/legacy-tree`.

### Step 5 — Delete duplicate docs forks (after P4 i18n)

- `docs/ui_v07.py`, `docs/ui_v07_esp.py`, `docs/ui_v07_pt_br.py`
- `docs/ui_v08.py`, `docs/ui_v08_esp.py`, `docs/ui_v08_pt_br.py` after strings/battle presentation are extracted
- `docs/battle_scene.py` after confirming only `ui_v07*` imported it
- `docs/tmp/` and `docs/tmp1.txt`
- `docs/saves` is runtime data: keep, but clean test slots before release.

Tag: `archive/ui-forks`.

### Step 6 — Cleanup

- Update `docs/asset-manifest.json` / `scripts/build.sh` so deleted files are not shipped.
- Remove `__pycache__`, stale build artifacts.
- Add `.gitignore` entries for `docs/saves/slot*.json` if saves should not be tracked (checked-in saves are currently tracked; decide explicitly).
- Final tag: `v0.1.0-slice`.

**Rule:** delete in a normal commit after the archive tag; never rewrite history. If a file is needed later, recover it from the tag, not from a live copy in the working tree.

---

## 8. Definition of done for "single game"

The owner can self-verify all of these:

- [ ] **One entry point:** `cd docs && python3.14 main.py` runs the game; the deployed page runs the same code.
- [ ] **One save location:** all progress is in `docs/saves/slotNN.json`; no root `saves/`, no Gen 4 save service, no monolith-only state.
- [ ] **One input contract:** single-key cbreak/queue input works in terminal and browser; Enter confirms; Options is deliberate.
- [ ] **One renderer:** gameplay frames come from `docs/app/ui/rendering.py`; overworld/battle custom canvases use `Frame.raw_lines`; no second global renderer.
- [ ] **One battle resolver:** damage/spells/status live in one module; presentation may differ by screen but resolves through the same functions.
- [ ] **One quest engine:** `questing.py` is the only place that starts/completes quests and applies flags/rewards.
- [ ] **One i18n catalog:** `docs/data/i18n/*.json`; `t()` is the only lookup; `en/es/pt-BR` key sets match; no `ui_v08_*` forks at runtime.
- [ ] **Vertical slice passes:** scripted `scripts/smoke_slice.py` and a manual playthrough: title → new game → street → knock → dialog → battle → victory → save → quit → Continue.
- [ ] **Persistence:** reload restores world position, quest state, flags, HP/MP/GP, inventory, and equipment.
- [ ] **Failure paths:** battle defeat/retry, no-save Continue, corrupt save, and missing data file all show a clear message and do not crash.
- [ ] **Tests:** `python3.14 -m unittest discover -s tests -v` → 12+ tests, all pass; includes title, input, save, quest, battle-end, slice.
- [ ] **No runtime imports of retired code:** `rg` finds no `ui_v08`, `travel_v01`, `cottage_v04`, `battle_scene`, `legacy`, root `app/`, or `prototype/` imports in `docs/app`/`docs/main.py`.
- [ ] **Repo shape:** working tree has `docs/app`, `docs/data`, `docs/saves`, `scripts`, `reports`; root has no game `.py`; `legacy/`, root `app/`, `prototype/`, monoliths, `.monojson`, and scratch `tmp/` are gone from the working tree.
- [ ] **Archive exists:** `archive/pre-synthesis-2026-12-02` tag and `lokarta-archive-2026-12-02.bundle` exist; `git status` is clean apart from intended saves.
- [ ] **Performance:** terminal title < 2s; browser cold boot < 8s on a normal connection; frame time < 50ms at 100x30.
- [ ] **Docs:** `README.md` describes one game, one architecture, one run command; this plan is linked from `reports/`.

---

## Appendix A — Evidence log

Commands and observations used for this plan:

- `git log --oneline` → single `main`, mostly "wip"; no tags before this plan.
- `find . -name '*.py' | xargs wc -l` → 228,173 total; root monoliths 102,616; `docs/app` 18,243; `legacy/app` 17,801; root `app/` 2,669; `prototype` 1,231.
- `find . -name '*.json'` → 120 files; `docs/data` 33, `legacy/data` 33, `legacy/docs/data` 33, plus saves/manifests.
- `find . -name '*.txt'` → 230; `find . -name '*.monojson'` → 6, no code references.
- `diff -q app/rendering/title_panorama.py docs/app/rendering/title_panorama.py` → identical (440 lines each).
- `diff` of `ui_v08.py` vs `ui_v08_pt_br.py` → ~544 changed lines; vs `_esp` → ~1,141 line diff.
- `grep` of `ui_v08.py` → no `i18n`/`t()`/string-table mechanism; language files are full forks.
- PTY run of `docs/main.py` at 100x30: title → Enter opens Options (bug); `a` → New Game → avatar → auto name → fortune → start; Homestead story; Forest; Baby Crow battle; `docs/saves/slot1.json` created.
- `python3.14 -m unittest discover -s tests` in `docs/` and `legacy/` → 8 tests, 6 pass, 2 errors: `RouterContext.__init__() missing 16 required positional arguments`.
- `grep -n "raw_lines" docs/app/ui/rendering.py` → `Frame.raw_lines` is a full-screen path, already used by preflight/asset explorer.
- `grep -n "target_time = start" docs/main.py` → preflight sleeps to `start + progress * 1.0`; 33 files, full frame per file.
- `grep -n "class UIBoxSpec\|def draw_ui_box" ui_v08.py` → UIBox at 78-1353; `_build_screen_spec` 1908; battle sim 2775; battle log 3529; main 4982.
- `grep -n "def resolve_player_action\|def handle_offensive_action\|def run_opponent_turns\|def handle_battle_end" docs/app/loop.py` → 3278, 3585, 3698, 3951.
- `grep -n "world_story_mode" travel_v01.py` → trigger/story/battle branches throughout `main`; `world_story_v01.py` is a 15-line launcher that calls `travel_v01.main(world_story_mode=True)`.
- `grep -n "monojson"` → no Python references.

Visual evidence:

- `reports/lokarta-monoliths-capture.pdf` (20 pages): `ui_v08` title/menu/avatar/battle, `battle_scene` battle layout, `cottage_v04` world, `world_v01` demo, `travel_v01` street, `quest_v01` dialog, `title_new_v01`, `layers_v05b`, `battle_v03_water`, `story_scene_v4`, `world_story_v01`, deployed `docs` title/avatar, Gen 4 title/avatar/options.
- `reports/lokarta-legacy-capture.pdf` (14 pages): legacy title, avatar, Homestead, Musk dialogue, Options overlay, web-build title, render/color/music CLIs, instruments usage, data packs, tests, scratch.

The screenshots confirm the architectural read: the monoliths are visually richer; Gen 2 is functionally deeper; Gen 4 is a beautiful title screen with no game behind it; the prototype is a clean package with no launcher.

---

## 9. Rust slice — depth and sprite parity plan

### 9.0 Why this section exists

The Rust slice currently proves the systems loop (quest → choose weapon → battle →
shop → stat points → recruit → fuse), but its presentation is a flattened copy of
the original:

| Piece | Rust today | Python original |
|---|---|---|
| Player | 3×3 hand-typed glyph, one facing, no animation | 10×7 data art, 4 facings × 3 poses, color masks |
| Street Mushy | 4×5 hand-typed glyph, different from the battle art | `mushroom_baby` art everywhere, 6 variants, walk/blink/burrow |
| World | 240-wide, one row, left/right only | 1,100-wide, 200 depth rows in 5-row stops, up/down travel |
| Address | Function of `x` | Function of `landscape_position` (depth) |
| Triggers | `abs(x - door_x) <= 7` | `row ±5` **and** `x ±90` |
| Camera | Jumps to `player.x - 40` | Eases 1 col per 0.02 s toward a 2-col target |

The goal is parity of *feeling and rules*, not a line-for-line port of
`travel_v01`. Data is the source of truth; there is exactly one sprite per
entity; depth is gameplay state, not a drawing trick.

### 9.1 Contracts

**Avatar** (`docs/data/players.json`, key `player_01` etc.)
- `art`: 10 rows × 7 cols; `color_map`: same shape.
- `facing_sets`: `front|back|left|right`, each `{idle, step_a, step_b}`.
- `names`: display-name pool. Pick one per save, not per frame.

**Mushroom** (`docs/data/opponents.json`)
- `base_opponents.mushroom_baby`: 4×7 art + `color_map` + `art_variations`
  (`primary`, `a`, `b`, `back_*`).
- `mushroom_teen`: 7 rows, used after fusion.
- Street and battle must resolve to the *same* sprite struct.

**Depth** (mirror `cottage_v04.py`, do not re-invent)
- `STEP = 5`, `TOTAL = 200` (40 stops, wrap at the ends).
- `SKY_MAX = 25`, `SKY_MIN = 5`, `VISIBLE_GROUND = 25`.
- `window_start(p) = max(0, visible_total(p) - visible_rows(p))`,
  `sky_rows(p) = clamp(SKY_MAX - (visible_total(p) - STEP), SKY_MIN, SKY_MAX)`.
- Address thresholds: `Main Street < 50`, `#1 Ave A ≥ 50`, `Ave B ≥ 60`,
  `Ave C ≥ 90` (from `current_address_label`).

**Triggers** (new `docs/data/overworld.json`, generated by hand for now)
```json
{ "id": "mushy_door", "kind": "quest", "x": 130, "row": 55,
  "x_radius": 90, "row_radius": 5, "prompt": "Knock", "quest": "island_01_quest_00" }
```
Rows matter. A door on Ave A must not open from Ave B even at the same x.

### 9.2 Target module shape

```text
rust/src/
  avatar.rs    # load players.json, facing state, step/blink clock, draw
  depth.rs     # window_start/sky_rows/address + projection helpers
  triggers.rs  # 2D lookup + prompt text
  scene.rs     # street composition, extracted from world.rs
  world.rs     # Player/state, save, rest/shop/temple logic
  battle.rs    # unchanged systems; ally sprite uses avatar/mushroom module
```

`canvas.rs` already supports color-masked sprites; it does not need a rewrite.
Animation needs a small clock (`Instant` → frame index) because rendering is
currently dirty-only; add a 120 ms animation tick when a sprite is moving.

### 9.3 Slices, in order

No time estimates. Each slice ships, is captured, and deletes what it replaces.

**R1 — Real avatar**
- Load `players.json`; render the 10×7 front idle sprite at the player's feet.
- Re-anchor the street for a 10-row body: houses move up (y≈3), ground starts
  higher, feet at row 22, HUD stays 28–29.
- Facing: left/right movement sets `left`/`right` and cycles `step_a/step_b`
  every 120 ms; standing still returns to `idle`.
- Acceptance: `cargo test` avatar-load test; capture front/left/right; no HUD or
  prompt overlap; the hand-typed `draw_player` is deleted.

**R2 — One Mushy**
- Delete the hand-drawn street Mushy. Both street and battle use `mushroom_baby`
  (then `mushroom_teen`).
- Idle 4-frame sequence (`a → primary → b → primary`, 200 ms) and `back_*` when
  the player walks up.
- Acceptance: street and battle screenshots show the same art; capture the walk
  cycle; no duplicate sprite code remains.

**R3 — Depth state and vertical travel**
- Add `row` to `Player` (start 15) and up/down input: ±1 stop (5 rows), wrap
  5↔200, persist in the save.
- Implement `depth.rs` with the four window functions and unit tests against a
  Python-generated fixture (`scripts/gen_depth_fixture.py` → `rust/tests/depth.json`).
- Address label comes from `row`, not `x`.
- Visual: shift the ground/road band vertically and shrink the sky band using
  `sky_rows(row)`; do **not** yet re-project every prop.
- Acceptance: fixture test passes for positions 5, 15, 50, 60, 90, 200; walking
  up changes the address; screenshot at two depths.

**R4 — 2D triggers**
- Add `docs/data/overworld.json`; load it in `triggers.rs`.
- Assign rows: Mushy door on Main Street row, shop/temple on Ave A rows, Ave B
  roaming on its row. Keep `x_radius` 90 / `row_radius` 5 to match the original.
- Prompts show only when both axes match.
- Acceptance: a door at the right x but wrong row does nothing; tests cover
  row gating; all existing prompts still work from their intended row.

**R5 — Width, camera, and depth-aware props**
- Widen `WORLD_W` to 1,100; camera eases 1 col per 20 ms toward a 2-col target.
- Place houses/props with a `row`; render only those inside the visible ground
  window. Crossroads every 30 depth rows, roads widen with distance from the
  horizon (reuse `road_width_for_horizon_distance` logic).
- Acceptance: walk the full avenue and back; houses appear/disappear by depth;
  camera never jumps; capture at both ends.

**R6 — Animation and flavour**
- Blink (swap eye rows on a timer), hat-band recolor per house (optional), Mushy
  facing the player, NPC wander with `world_x`/`world_row`.
- Acceptance: capture blink and a facing change; no regressions in R1–R5.

**R7 — Parity closeout**
- Delete all hand-typed entity glyphs; one sprite source per entity.
- Add a capture matrix script (front/back/left/right, walk frames, depths
  15/50/60/90/200, prompts) and commit the screenshots.
- Update `rust/README.md` with the depth rules and the new data contract.

### 9.4 Decisions and trade-offs

1. **Stage depth instead of a full projection engine.** R3 gets the *rules* right
   (row state, address, triggers, sky/ground band) without re-projecting every
   prop. R5 adds prop placement. A full projection port is what makes the Python
   code hard to reason about; the Rust slice should not copy that cost up front.
2. **The avatar is 3× taller than the current glyph.** The scene anchors must
   move (R1), not the art. Do not scale the 10-row avatar down to fit the old
   layout.
3. **One Mushy.** The street/battle split was an artifact of moving fast; it is
   the exact "duplicate file" habit in miniature. R2 removes it before any new
   content.
4. **Rows are content.** Once triggers are 2D, the same x can host different
   interactions on different avenues. That is the hook for future islands.
5. **No island 02, no WASM, no pebble/burrow systems** until R7 is green.

### 9.5 Acceptance for "parity done"

- [x] Player is the 10×7 data avatar with left/right/up/down facings and walk frames.
- [x] Mushy in the street and in battle is the same `mushroom_baby`/`mushroom_teen` art.
- [x] `row` persists; up/down travels 5-row stops with wrap; address follows depth.
- [x] Doors/triggers require the correct row and x; `overworld.json` is the source.
- [x] World is 1,100 wide; camera eases; props cull by depth.
- [x] `cargo test` includes the depth fixture and avatar/trigger tests.
- [x] Capture matrix committed under `reports/playtest-*`.
- [x] No hand-typed player or mushroom glyph remains in `rust/src`.

### 9.6 Risks

| Risk | Mitigation |
|---|---|
| Re-anchoring for the tall avatar breaks prompts/HUD | Do R1 first, capture every prompt before R2 |
| Animation starves on the dirty-only renderer | Add a 120 ms tick; only redraw while moving or blinking |
| Depth fixture drifts from `cottage_v04` | Generate from the Python functions once, commit the JSON, test both directions |
| Camera easing + 1,100 width hides triggers | Add a debug overlay (x/row) behind a flag during R4–R5 |
| Scope creep into NPC AI | R6 is explicitly optional flavour; stop at R5 if the feel is enough |


### 9.7 Status — R1–R7 landed (2026-12-02)

| Slice | Result |
|---|---|
| R1 | `players.json` 10×7 avatar, 4 facings × 3 poses, blink; scene re-anchored for the taller body |
| R2 | One Mushy: street and battle both use `mushroom_baby` variants (`a`/`primary`/`b`) and `mushroom_teen` after fusion |
| R3 | `depth.rs` mirrors `cottage_v04` (sky/window math, 5-row stops, wrap); address is depth-based; horizon/ground/road shift with depth |
| R4 | `docs/data/overworld.json`; `active_trigger(x,row)` requires both radii; shop/temple/door live on Ave A, roaming on Ave B |
| R5 | 1,100-wide avenue, eased camera, depth-assigned houses culled by row |
| R6 | Blink, left/right/back/front facings, walking step frames |
| R7 | `scripts/capture_rust.py` scenarios, 9 parity screenshots, README, 28 tests |

Deviations from the first draft:

- Depth is a **staged projection**: the horizon/ground/road band shifts and
  houses cull by avenue row, but sprites are not re-scaled per depth.
- NPC wander, hat-band recolouring, burrow/frown, and pebble throwing remain
  out of scope (§9.3 R6 marks them optional).
- Battle Mushy keeps the base art (same family as the street variants).
- `legacy/data` is still read at runtime to supply avatar facings and mushroom
  variants that `docs/data` does not contain; the loader merges both.
