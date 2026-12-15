# Forever Theorycraft

*Your fantasy. Your build. Your rules.*

A DPS simulator for World of Warcraft Forever. It starts with a petless hunter using Lone Wolf, and runs a Rust engine through a command line and a browser app.

**Live demo:** https://arkapr-dot.github.io/forever-theorycraft/

**Status:** the Hunter is simulated with talents, against Onyxia or a custom target. Items (M8) come next. [Roadmap](ROADMAP.md) · [Architecture](ARCHITECTURE.md) · [Changelog](CHANGELOG.md)

## How numbers work

Every game number lives in a data file under [`data/`](data/README.md) and is marked `verified` (checked in game), `sourced` (public source linked in [data/SOURCES.md](data/SOURCES.md)), `conflict` (sources disagree) or `placeholder` (a guess). Results list every non-verified value they used, so the simulator runs now and gets more accurate as values are checked.

## Run it

```bash
cargo test
cargo run -q --bin forever-sim -- sim examples/night-elf-hunter-60.json     # class, race and level only
cargo run -q --bin forever-sim -- sim examples/lone-wolf-hunter.json        # older style: sheet stats and a weapon
cargo run -q --bin forever-sim -- weights examples/lone-wolf-hunter.json --csv weights.csv
cd web && npm install && npm run dev   # builds the engine to WebAssembly, then serves the app
```
