# Changelog

## Unreleased

- Raid boss benchmark (M9a): pick a raid, then a boss in order; Onyxia's Lair is ready, the Barrow Deeps and Hyjal Summit are listed as coming soon. Onyxia sets level +3, armor 4691 and the typical full-raid kill time (607 s), and lowers damage while she flies, during the landing and in phase 3 (Hunters keep about 89% over the fight; model values, marked in the app). The engine gains damage-uptime windows (`fight.uptime`) and reports the mean uptime; a "Custom target" keeps the manual fields. [Example](examples/night-elf-hunter-onyxia.json)

- First in-game character check (Human Hunter, level 1, `data/hunter/checks.json`, compared by a test): attributes match; ranged attack power is 2 x level + 2 x agility - 20 in Forever (Classic: -10), now verified at level 1; Human Hunter base spirit corrected; the stand-in weapon now matches the starting weapon. Health, mana and crit at level 1 still differ and are listed as known differences.

- Characters are now just class, race and level: base attributes, health and mana come from Classic 1.12 tables per race, class and level (cmangos), with Forever racials from ForeverChanges (Human +1% crit and +10% spirit, Dwarf +1% hit, Skyborne +2% haste). New Forever pairings such as Human Hunter use estimated stats, and Skyborne waits for in-game data. Until items exist, a stand-in weapon scaling with level is used. The presets and manual gear fields are gone from the web app, which now shows the character's stats. Known limit: abilities use their highest rank at every level.

- Class picker and class-neutral engine (M10a): class data now lives in `data/<class>/` with values read by name, class-specific formulas sit behind `ClassRules`, and the web app lists all nine classes (Hunter ready, the rest coming soon). Hunter results are unchanged. Old character files and browser saves still load.
- Fixed Auto Shot firing late during Aimed Shot and Multi-Shot casts; old browser saves no longer break the engine; added a Simulate again button. Imported 50 Hunter talents from ForeverChanges (build 1.60.1.71427).

- Replaced guessed formulas with values from the Forever hunter wiki: weapon-skill attack table with hit and crit suppression, normalized attack power for Aimed Shot and Multi-Shot, shared Aimed/Multi cooldown, Auto Shot firing during casts, Arcane Shot and Serpent Sting attack power scaling and Serpent Sting crits. Values now carry a status (`verified`, `sourced`, `conflict`, `placeholder`) and a source register ([data/SOURCES.md](data/SOURCES.md)); Lone Wolf (15%) is verified against the in-game tooltip and ForeverChanges, which supersedes the older 20% in the wiki. New roadmap for talents, items, bosses, more classes, an optimizer and an AI builder.
- Redesigned the web app: results update live as you type, three preset hunters, characters saved in the browser, a DPS-first layout with grouped inputs, a drag-and-drop rotation, an out-of-mana warning, collapsible placeholder list and a phone-friendly layout.
- Added the web app (M4, M5): the Rust engine compiled to WebAssembly runs in the browser; enter a hunter, edit the rotation, simulate, see DPS, damage by source, mana and stat weights with a CSV download, and every placeholder used with its note. A manual GitHub Pages workflow is ready.
- Added the combat simulation (M2, M3) and stat weights engine (M5): seeded, event-driven fights with Auto Shot, a priority rotation of six placeholder hunter abilities, cast and Auto Shot clipping, global cooldown, mana, damage over time, buffs, armor and Lone Wolf. `forever-sim sim` prints DPS, a per-ability breakdown, mana and an optional cast log; `forever-sim weights` prints DPS per stat point with 95% intervals and exports CSV.
- Added hunter stat derivation (M1): `data/hunter.json` with tagged values, a character file, and `forever-sim stats` printing ranged attack power, crit, miss chance, Auto Shot interval and the placeholders used. [Example character](examples/lone-wolf-hunter.json)
- Reset the project around a hunter DPS simulator: a new roadmap, short agent rules, a minimal Rust engine crate with the `forever-sim` CLI, a React web skeleton and one CI workflow. Removed the desktop app, evidence and data-pack system, storage, research toolkit and old documentation. [Roadmap](ROADMAP.md)
- Added Claude Code project setup: `CLAUDE.md`, a command allowlist and a `formula-verifier` agent.

## Before the reset

v0.2.0 and the work that followed (Character Builder, game data packs, stat and spell damage calculations) remain in Git history at `ca060c0`.
