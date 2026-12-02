# Lokarta — Rust terminal slice

A playable Rust port of the `world_story_v01` idea: title → street → knock on
Mushy's door → dialog → baby-crow battle → reward → save/continue. It reads the
game's existing JSON assets (`docs/data`, falling back to `legacy/data`) rather
than re-inventing them.

```sh
cd rust
cargo run
```

Run from the repo root instead if you prefer:

```sh
cargo run --manifest-path rust/Cargo.toml
```

## Controls

| Key | Action |
| --- | --- |
| `←` / `→` or `H` / `L` | Walk the street (camera follows) |
| `A` / `Enter` | Confirm, talk, advance dialog, attack |
| `S` | Back / skip dialog page / cancel targeting |
| `↑` / `↓` | Menu, battle command, and weapon selection |
| `←` / `→` | Pick a battle target when several enemies live |
| `M` | Open the journal (stats, quest, items) |
| `P` | Open the stat-point screen |
| `Q` / `Esc` | Quit (writes the save) |

You start at home on Main Street (`[ A / Rest ]`). Walk east until the HUD
shows `[ A / Knock ]`, then press `A`. Keep going east to Ave B for a two-crow
fight (`[ A / Investigate ]`).

## What is implemented

- 100×30 true-color ANSI canvas (`src/canvas.rs`) with sprites, masks, boxes,
  bars, and a single-frame serializer.
- Street scene (`src/world.rs`): houses, trees, clouds, grass, a road, player,
  Mushy, address readout (`#N Ave A` / `Ave B`), HUD, and camera clamping.
- Two encounters: Mushy's door (quest 00, one crow) and the east end of Ave B
  (optional, two crows). The optional fight is where target selection shows up.
- Home at the west end: `A` rests to full HP/MP.
- After quest 00, knocking again plays `island_01_quest_01a`'s follow-up
  dialog (the "Once upon a time..." thank-you scene) once, then a short summary.
- Temple on Ave A (`[ A / Temple ]`): after 01c, fuses the three mushrooms
  (quest 01d). Mushy becomes a Mushroom Teen: +6 max HP, +4 max MP, +80 XP,
  a new battle sprite, and a stronger strike. Afterwards Ave B offers a
  repeatable training fight (15 GP / 20 XP).
- Shop on Ave A (`[ A / Shop ]`): consumables stack; gear is one-time and
  applies stats immediately (Cloth Robe, Iron Ring, Iron Sword, Wood Shield,
  Leather Armor). Prices and bonuses come from `items.json`.
- Beba the fairy (from `followers.json`) joins after the Ave B fight and heals
  the most-hurt party member for 3 HP each turn.
- Mushy's HP/MP persist between battles (seeded from the `followers.json`
  values) and are restored by resting at home.
- Quest 01c ("Three's a Team"): after 01b, knocking at Mushy's door starts it.
  The Ave B prompt becomes `[ A / Seek Crows ]` and repeats; each win recruits
  one mini mushroom (two needed, +50 XP, each recruit also adds +1 to Mushy's
  strike). The journal tracks progress.
- Stat points: the 01a epilogue grants 10 (quest 01b, "First Steps, First
  Stats"). `P` opens the allocation screen; A spends a point on HP/MP (+2) or
  ATK/DEF (+1). Spending the last point completes 01b and grants 50 XP.
- Journal (`M`): name, level, HP/MP, ATK, GP, XP, weapon, quest title with
  active/complete text from `quests.json`, and carried items.
- Weapon choice at the door: the **Mycostaff** (+10 max MP, unlocks Magic Spark
  and Healing Touch) or the **Mycoclub** (+5 ATK, no spells). The choice is
  saved and shown in the HUD. Spells stays closed without the staff.
- Quest 00 is data-driven: title, six dialog entries, the opponent and its
  count come from `quests.json` (`island_01_quest_00`), not hardcoded strings.
- Dialog box with word wrapping and paging.
- Battle (`src/battle.rs`): two Baby Crows from `opponents.json`, Attack /
  Spells / Defend, target selection when multiple enemies live, a spell
  submenu (Magic Spark, Healing Touch), an Items menu (Herbal Tea, Mushroom
  Tea from `items.json`), Flee, Mushy as an ally, shared log, HP/MP bars,
  XP/GP rewards, level-up, defeat/retry.
- Save/continue to `saves/rust-slot1.json` (same field shape as `Player` in the
  Python game).
- Title screen using the `lokarta_logo` and `cloud_small_*` objects.

## Tests

```sh
cd rust && cargo test
```

Twenty tests cover the damage floor, target cycling (skipping dead enemies),
MP costs, healing caps at max HP, item consumption, staff-gated spells, shop
purchases (gear once, consumables stack, affordability), stat spending and
01b completion, 01c recruitment (and no recruiting before the quest), 01d
fusion gating and effects, Beba's heal, Mushy's persisted HP, battle
termination/rewards, and that the encounter is driven by `quests.json`.
The weapon choice itself is covered by the capture harness rather than a unit
test, because it lives in the state machine.

## Deliberate differences from the Python build

- **Panels do not overlap.** The deployed `ui_v08` draws its 40-column battle log
  at x=60 and then draws the 45-column command box on top, clipping the log's
  first characters. Here the command panel is 36 wide at x=1 and the log is 61
  wide at x=38.
- **Only dirty frames are drawn.** The loop redraws on input, not at 20–30 fps.
- **Input is never dropped during animation.** There is no box open/close
  animation to gate input on.

## Why `std` and not `no_std`

A terminal build needs raw mode, stdin key events, window size, and stdout. In
`no_std` those require a custom platform layer, which is exactly the part this
crate exists to exercise. `canvas`, `data`, `world`, and `battle` are written
without platform assumptions, so they can move behind a `Platform` trait (and
`no_std + alloc`) when the browser/WASM front-end is added.

## Known gaps

- No equipment slots yet: gear adds stats on purchase and stays equipped.
- One quest, one map slice. The quest trial is a single crow; the optional Ave B
  fight has two, which is where target selection is exercised in normal play.
- Rest fully heals; there is no day/night or food economy yet.
- No audio.
- No WASM/browser target yet.
