# Changelog

## Unreleased

- Added hunter stat derivation (M1): `data/hunter.json` with tagged values, a character file, and `forever-sim stats` printing ranged attack power, crit, miss chance, Auto Shot interval and the placeholders used. [Example character](examples/lone-wolf-hunter.json)
- Reset the project around a hunter DPS simulator: a new roadmap, short agent rules, a minimal Rust engine crate with the `forever-sim` CLI, a React web skeleton and one CI workflow. Removed the desktop app, evidence and data-pack system, storage, research toolkit and old documentation. [Roadmap](ROADMAP.md)
- Added Claude Code project setup: `CLAUDE.md`, a command allowlist and a `formula-verifier` agent.

## Before the reset

v0.2.0 and the work that followed (Character Builder, game data packs, stat and spell damage calculations) remain in Git history at `ca060c0`.
