# Roadmap

Reset in December 2026. Goal: a working DPS simulator first, accuracy improves afterwards. The previous evidence-first roadmap lives in Git history (`ca060c0`).

## Rules for every milestone

- **Done means it runs.** Each milestone ends with something you can run and see.
- **Numbers live in data, not code.** Every game number sits in a data file, marked `verified` (from WoW Forever tooltips, logs or tests) or `placeholder` (a reasonable guess). The UI and CLI show which placeholders affected a result.
- **Lean tests.** Hand-calculated unit tests for formulas, one fixed-seed golden test per simulation feature, and CI that runs `cargo test` and the web build. Nothing more unless a bug calls for it.

## Milestones

### M0 — Reset ✓
Remove what the new plan does not use: the evidence and provenance machinery, the research toolkit, the Tauri shell and the outdated docs (all kept in Git history). Keep a Rust `engine` crate, a `web` app and the docs README, ROADMAP, ARCHITECTURE (one page) and CHANGELOG.
**Done:** `cargo test` and the web build pass on a clean, much smaller repo.

### M1 — Hunter stats ✓
A hunter data file (base stats, agility to ranged attack power and crit, hit, weapon and ammo, quiver haste, target level) and a character input with gear stat totals. The engine derives ranged attack power, crit, hit and attack speed.
**Done:** `forever-sim stats examples/lone-wolf-hunter.json` prints the derived stats and lists the placeholders used.

### M2 — Auto Shot simulation ✓
Event-driven fight timeline with a seeded random generator: Auto Shot, the hit, miss and crit table against the target level, and Lone Wolf (+15% damage with no active pet).
**Done:** the CLI simulates a fight of chosen length and prints DPS, the hit, miss and crit counts, and identical results for the same seed.

### M3 — Hunter rotation ✓
Shots and cooldowns from the data file (for example Arcane Shot, Multi-Shot, Aimed Shot, Serpent Sting, Rapid Fire, Hunter's Mark, whatever WoW Forever has), mana, global cooldown, Auto Shot clipping and a priority list rotation.
**Done:** the simulation reports DPS per ability, mana over time and the cast log.

### M4 — Web app ✓ (publishing waits on GitHub Pages being enabled)
React page running the Rust engine in the browser (WASM): enter stats, choose the rotation, run, and see DPS, a damage breakdown and the placeholder warnings. Published on GitHub Pages as a public demo.
**Done:** the hosted page simulates a Lone Wolf hunter end to end.

### M5 — Stat weights ✓
Run many simulations per stat change and report the DPS value of each stat, with confidence intervals. Export results as CSV.
**Done:** the web app shows stat weights and a chart for the current character.

### M6 — Forever accuracy
A test plan for measuring placeholders in game, and a combat-log import that turns logs into a dataset and compares real damage with the simulation. Replace placeholders with verified values.
**Done:** a report of sim vs log for one real fight, and fewer placeholders.

### Later
Hunter talents beyond Lone Wolf, saved characters, more classes and hybrid builds, gear comparison, an AI build assistant, and a desktop wrapper.
