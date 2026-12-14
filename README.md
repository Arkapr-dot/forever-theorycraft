# Forever Theorycraft

*Your fantasy. Your build. Your rules.*

A DPS simulator for World of Warcraft Forever. It starts with a petless hunter using Lone Wolf, and runs a Rust engine through a command line and a browser app.

**Live demo:** https://arkapr-dot.github.io/forever-theorycraft/

**Status:** reset in December 2026 (M0). The simulator is being built milestone by milestone. [Roadmap](ROADMAP.md) · [Architecture](ARCHITECTURE.md) · [Changelog](CHANGELOG.md)

## How numbers work

Every game number lives in a data file under [`data/`](data/README.md) and is marked `verified` (measured in WoW Forever) or `placeholder` (a reasonable guess). Results list the placeholders they used, so the simulator runs now and gets more accurate as values are verified.

## Run it

```bash
cargo test
cargo run -q --bin forever-sim -- sim examples/lone-wolf-hunter.json
cargo run -q --bin forever-sim -- weights examples/lone-wolf-hunter.json --csv weights.csv
cd web && npm install && npm run dev   # builds the engine to WebAssembly, then serves the app
```
