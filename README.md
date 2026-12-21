# Forever Theorycraft

*Your fantasy. Your build. Your rules.*

A DPS simulator for World of Warcraft Forever. A Rust engine runs through a command line and a browser app; a downloadable desktop app is the goal, and the website stays as a demo.

**Live demo:** https://arkapr-dot.github.io/forever-theorycraft/

**Status:** the Hunter and the Rogue are simulated with talents, gear from an item database, raid buffs and consumables, against Onyxia, other raid bosses or a custom target. Results list every part of a build the simulator leaves out; each gap is a [tracked issue](https://github.com/Arkapr-dot/forever-theorycraft/issues?q=is%3Aissue+label%3Abug). [Roadmap](ROADMAP.md) · [Architecture](ARCHITECTURE.md) · [Changelog](CHANGELOG.md)

## How numbers work

Every game number lives in a data file under [`data/`](data/README.md) and is marked `verified` (checked in game), `sourced` (public source linked in [data/SOURCES.md](data/SOURCES.md)), `conflict` (sources disagree) or `placeholder` (a guess). Results list every non-verified value they used, so the simulator runs now and gets more accurate as values are checked.

## Run it

```bash
cargo test
cargo run -q --bin forever-sim -- sim examples/night-elf-hunter-60.json     # class, race and level only
cargo run -q --bin forever-sim -- sim examples/lone-wolf-hunter.json        # older style: sheet stats and a weapon
cargo run -q --bin forever-sim -- weights examples/lone-wolf-hunter.json --csv weights.csv
cargo run -q --bin forever-sim -- sim examples/night-elf-hunter-60.json --reaction 0.25   # 0.25 s reaction time before each press
cd web && npm install && npm run dev   # builds the engine to WebAssembly, then serves the app
cd web && npm run desktop              # the desktop app (Tauri) with the native engine; needs the Tauri system libraries
cd web && npm run desktop:build        # an unsigned installer in src-tauri/target/release/bundle
```
