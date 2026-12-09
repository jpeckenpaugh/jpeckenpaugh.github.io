<p align="center">
  <a href="https://www.livive.net/">
    <img src="docs/assets/livive-banner.png" alt="Livive — interactive portfolio of games, AI/ML, vision, language, and dev tools" width="100%">
  </a>
</p>

# jpeckenpaugh.github.io

Source and live browser build for **Lokarta**, a 100×30 ASCII terminal RPG with
a data-driven Python engine, JSON content packs, and a Rust/crossterm parity port.

[![CI](https://github.com/jpeckenpaugh/jpeckenpaugh.github.io/actions/workflows/ci.yml/badge.svg)](https://github.com/jpeckenpaugh/jpeckenpaugh.github.io/actions/workflows/ci.yml)
[![Demo](https://img.shields.io/badge/demo-lok.livive.net-6f42c1.svg)](https://lok.livive.net/)

**▶ [Play Lokarta in the browser](https://lok.livive.net/)** — the Python game runs
under Pyodide in an xterm.js terminal; click the terminal to capture the keyboard,
or use the on-screen keys on mobile.

<p align="center">
  <a href="https://lok.livive.net/">
    <img src="docs/compare/img/main-python.png" alt="Lokarta running in a terminal on Avenue A: ASCII houses, trees, the player, and the Mushy NPC" width="100%">
  </a>
</p>
<p align="center"><sub>Python build on Avenue A · <a href="https://lok.livive.net/">Play live</a> · <a href="https://lok.livive.net/compare/">Python vs Rust parity captures</a></sub></p>

## What it is

- **BBS-style terminal RPG.** A fixed 100×30 frame, ANSI color, single-key
  controls, a scrolling title panorama, and melt/build scene transitions.
- **Content in JSON, not code.** Scenes, quests, spells, items, followers,
  elemental continents, venues, NPCs, and synthesized music live in `docs/data`
  and `legacy/data`.
- **Playable in the browser.** `docs/` runs the Python game under Pyodide in
  xterm.js at [lok.livive.net](https://lok.livive.net/), with a virtual keyboard
  for mobile.
- **Rust parity port.** `rust/` reimplements the avenue slice with depth-projected
  houses, horizon, ambient actors, pebble throws, battle, shop, recruit/fuse, and
  save/continue — covered by 60 tests.
- **Rebuild + tooling.** The OO Python skeleton in `app/` separates scenes,
  workflows, services, and IO; scripts capture real PTY screenshots and build
  Python-vs-Rust diff reports.

## Quick start

Requires Python 3.10+ and a terminal at least 100 columns × 30 rows.

```sh
python3 main.py
python3 -m unittest discover -s tests -v
```

Run the browser build locally:

```sh
scripts/build.sh                          # refresh docs cache-busting metadata
python3 -m http.server -d docs 8080       # open http://localhost:8080
```

Build and test the Rust port:

```sh
cd rust
cargo test
cargo run
```

Docker:

```sh
docker compose -f docker/compose.yaml up --build
```

## Documentation

| Doc | Contents |
| --- | --- |
| [Design notes & systems](docs/README.md) | feature inventory, 100×30 layout contract, JSON data formats, quests, spells, music |
| [Architecture & scope](docs/architecture.md) | scene/service boundaries, current scope, asset explorer controls |
| [UI layout](docs/UI.md) | title and explorer screen regions, input map, rendering rules |
| [Rust port](rust/README.md) | depth projection, scene machines, controls, test coverage |
| [Capture tooling](scripts/CAPTURE.md) | PTY screenshots, parity diffs, PDF reports |
| [Legacy notes](legacy/README.md) | original monolith overview and content formats |

## Project layout

```
app/        OO Python rebuild: scenes, workflows, services, IO adapters
docs/       GitHub Pages web build (Pyodide + xterm.js), full game, JSON data
legacy/     original monolith and authoritative art/content JSON
rust/       Rust/crossterm parity port (avenue, battle, shop, save)
textcore/   no_std Rust text-cell crate
scripts/    build, capture, parity-diff, and report tooling
reports/    parity captures, playtests, and design plans
prototype/  world_story prototype
config/     app config (entrypoint, save slot, viewport)
docker/     container build/run
tests/      Python unit tests
```

## License

No license file is included in this repository. The source is public for viewing
and play-testing; reuse rights are not granted unless a license is added.

-----

[![Mapped by AI-Atlas](https://getaiatlas.com/api/badge/jpeckenpaugh/jpeckenpaugh.github.io)](https://getaiatlas.com/projects/jpeckenpaugh/jpeckenpaugh.github.io)
