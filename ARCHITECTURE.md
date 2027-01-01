# Architecture

```mermaid
flowchart LR
    Tables[data/db/*.jsonl + schema.sql<br>one row per line, status per value] --> Data[crates/data<br>forever-data]
    Import[scripts/import_*.py] --> Tables
    Data --> DB[(SQLite<br>keys and checks)]
    Data -->|export| Json[data/**/*.json<br>generated, committed]
    Json --> Engine[crates/engine<br>Rust simulation]
    Engine --> CLI[forever-sim CLI]
    Engine -->|WASM| Web[web/ React app]
    Json --> Web
```

| Part | Owns |
| --- | --- |
| `data/db/` | The game data as relational tables: `schema.sql` declares the tables, keys and checks, each table is a `.jsonl` file with one row per line, and `checks.sql` holds the rules a key cannot express (a set bonus needs no more pieces than the set has, ability ranks rise with level, a sourced value names a known source). `crates/data` (`forever-data build`) loads them into SQLite with foreign keys on and runs every check. |
| `data/` JSON | Generated from the tables by `forever-data export` and committed, so the engine and the web read the same shapes as before: `classes.json`, `<class>/class.json` (numbers and abilities), `<class>/talents.json` (read by `talents.rs`), `raids.json` (bosses set the fight's level, armor, duration and uptime windows), `buffs.json` (folded in by `buffs.rs` after `items.rs`) and `items.json`. A test fails when a file differs from the export. Every value has a status (see AGENTS.md). |
| `crates/engine` | The event-driven combat simulation, shared by all classes, in `sim/`: `model.rs` compiles a character's data, gear and talents into one model before its fights, `run.rs` is the fight loop, `table.rs` the rolls, `attacks.rs` swings and shots, `effects.rs` ability effects, procs and poisons, `pick.rs` whether an ability can be used, and `fight.rs` the fight settings and uptime windows. A window can also give the raid haste and mana regeneration (a boss buff), or put the character on an add (`adds: focus`, the "adds first" role, and with any role while the boss cannot be hit): its own level and armor, damage counted as add damage, the boss as the first extra target when in reach; damage over time is counted by when it ticks. `SimResult.active_seconds` is the time in which damage the goal counts can be done (the boss or an add for `all_targets`, the boss alone for `boss`); the web shows DPS over the whole fight or over that time. `classes/<class>.rs` implements `ClassRules` (stat derivation, class damage multiplier, stats to weigh); class mechanics such as stealth or the Auto Shot clock are ability flags in the data, so any class can use them. A spell is an ability with a `spell_school`: its direct and over-time damage add the character's spell damage (gear, enchants, buffs) times a coefficient, read when it is cast, and it rolls the class's spell hit and crit; a caster's wand is `disabled` in `class_attack`. No UI code; deterministic for a given seed. |
| `scripts/` | Imports that write the tables. `import_items.py` reads the item pages; `item_effects.py` sorts each effect text into a kind (damage, damage over time, extra attack or buff proc, on-use buff, attack power against a creature type, spell, utility or unknown), and the importer turns the known kinds into a proc, a use or a stat. `cmangos_procs.py` extracts proc rates from a cmangos classic-db dump into `data/raw/cmangos-item-procs.json`, which the importer reads. Unknown effects stay warnings in the results. |
| `src-tauri/` | The desktop app, a Tauri 2 shell in its own Cargo workspace (so root `cargo test` and CI never need the system webview libraries). It serves `web/dist` and has one command, `simulate`, that calls `forever_engine::request::run_request`, the same function behind the WASM bridge, and streams progress through a channel. `web/src/backend.ts` picks native or WASM at runtime (`isNative`); nothing else in the web app knows which. Only `allow-simulate` is granted (`build.rs` app manifest, `capabilities/default.json`), and the CSP in `tauri.conf.json` allows the bundled files, WASM, and WoW icon images. Build with `npm run desktop:build` in `web` (on Linux needs `libwebkit2gtk-4.1-dev`); `.github/workflows/release.yml` makes unsigned draft releases on a `v*` tag. Saved characters stay in the webview's `localStorage`, not an app data folder; the version lives in the workspace `Cargo.toml`, `src-tauri/Cargo.toml`, `tauri.conf.json` and `web/package.json`, and a test in `src-tauri` checks they agree. |
| `forever-sim` | Command line over the engine, for quick runs and tests. |
| `web/` | React app running the engine as WebAssembly, published on GitHub Pages; the engine runs in a Web Worker. `App.tsx` holds the state, the character card, encounter header and tabs are separate components, and `style.css` defines both themes as CSS variables. `classes.ts` holds each class's input fields; the class picker offers a class once it has data, rules and UI parts. |

## How the parts talk

**One simulation from the web app.** The CLI does the same from files: `forever-sim <stats|sim|weights|rotation> <character.json>` reads `data/<class>/class.json`, `data/items.json` and `data/buffs.json`, then calls the same engine functions.

```mermaid
sequenceDiagram
    actor U as Player
    participant App as App.tsx (React state)
    participant E as engine.ts call()/runLatest()
    participant W as engine.worker.ts
    participant R as WASM run() (crates/wasm)
    participant G as engine: gear, buffs
    participant S as engine: sim, EP, rotation
    U->>App: Simulate
    App->>E: call("sim", ClassData, Character, items subset, buffs subset)
    E->>W: postMessage {id, request: JSON}
    W->>R: alloc(len), copy bytes, run(ptr, len)
    R->>G: Character with ItemDb → gear stats, with BuffDb → raid buffs
    G->>S: Character with gear and buffs
    S-->>W: env.progress(done, total) during the fights
    W-->>E: {id, done, total}
    S->>R: SimResult
    R->>W: output_ptr/output_len: result JSON or {"error"}
    W->>E: {id, ok, text}
    E->>App: SimResult → Overview, EP, rotation tabs
```

**Inside the engine.** Everything left of the fight loop runs once per request; the loop runs once per fight, with seeds `seed, seed+1, …`.

```mermaid
flowchart LR
    C[Character JSON] --> Gear[items.rs apply_gear]
    Gear --> Buffs[buffs.rs apply_buffs]
    Buffs --> Stats["stats.rs derive_stats<br>+ classes/&lt;class&gt;.rs ClassRules"]
    Stats --> Model["sim/model.rs Model::new<br>talents.rs talent_bonuses, add stats, fight windows"]
    Model --> Loop
    subgraph Loop[sim/run.rs Model::run, per fight]
        Pick[pick.rs gate_allows, reachable] --> Act[attacks.rs swing, shoot, direct_damage<br>effects.rs use_active, hit_procs, poison_proc]
        Act --> Roll[table.rs roll, roll_table, hand_armor]
        Roll --> Tally[run.rs Tally credit, add_to_boss, add_to_adds]
        Fight[fight.rs windows: access, add_at, haste_at, mana_regen_at] -.-> Pick
        Fight -.-> Roll
    end
    Loop --> Res[sim/mod.rs SimResult<br>mean, sd, sources (with school and kind), by school and kind, buffs, gaps]
    Res --> W[weights.rs stat_weights<br>reruns with +1 of each stat]
    Res --> O[optimize.rs optimize_rotation<br>screens rotation candidates]
```

**Contracts between the parts.** Each of these is a format one part writes and another reads, with what keeps the two in step.

| From → to | What crosses | Kept in step by |
| --- | --- | --- |
| `scripts/import_*.py` → `data/db/*.jsonl` | Rows imported from foreverchanges.pro item pages and the cmangos dump | `schema.sql` keys and `checks.sql` in `forever-data build` |
| `data/db/` → `data/**/*.json` | The engine's and the web's JSON shapes, from `forever-data export` | `forever-data check` and a test fail on any difference |
| `data/**/*.json` → web | `classes.json`, `races.json`, `<class>/class.json`, `talents.json`, `raids.json` and `buffs.json` bundled at build time; `items.json` fetched on first use (`items.ts loadItems`) | The engine's serde types, mirrored by the TypeScript types in `engine.ts`; `npm run typecheck` |
| web → engine (`backend.ts`) | One JSON request `{command, data, character, items, buffs}`, with only the items and buffs the character uses (`items.ts subset`, `buffs.ts buffSubset`) | `Request` in `crates/engine/src/request.rs`, run by `crates/wasm` or the desktop `simulate` command; the character's types refuse unknown fields (`deny_unknown_fields`), so a typo is an error, not a silent default |
| WASM → web | `Stats`, `SimResult`, `WeightsResult` or `RotationResult` as JSON, or `{"error"}`; progress through the `env.progress` import | The types in `engine.ts`; the e2e tests |
| web ↔ `localStorage` | `forever-theorycraft:characters` (every saved build, the open one), a rotation search per character, the theme; the older single save is read once and migrated | `classes.ts migrateBuild` on every load |
| web ↔ file | Export and import of a build: the same JSON the CLI reads | `characters.ts readBuild` (the class must exist and be ready), then `migrateBuild` |
| `scripts/log_timeline.py` ← combat log | A raw `WoWCombatLog.txt` in, boss pull timelines out, with player names dropped | A test checks that no name reaches the output; logs are gitignored |
| `main` → GitHub Pages | `web/dist` from `pages.yml`; CI (`ci.yml`) runs fmt, the engine tests and the web build on every PR | Pinned action versions; only the deploy job may publish |

**Where each function lives (web).**

| File | Main functions |
| --- | --- |
| `App.tsx` | The state of the open character, saving on every change, the tabs |
| `characters.ts` | `loadStore`, `saveStore`, `add`, `duplicate`, `remove`, `readBuild`, `exportBuild` |
| `classes.ts` | `newCharacter`, `migrateBuild`, `addTalentAbilities`, the input fields per class |
| `bosses.ts` | `withBoss` (a character fighting a boss), `uptimeWindows`, `mechanicWindows`, `targetWindows`, `bossGaps` |
| `buffs.ts` / `items.ts` | Buff presets and `buffSubset`; `loadItems`, `fits`, `subset`, `enchantsFor` |
| `talents.ts` / `ep.ts` | Talent point rules and `iconUrl`; `epOf`, `itemEp` |
| `engine.ts` / `engine.worker.ts` | `call` (one request), `runLatest` (runs only the newest waiting request once the running one ends; a running request is not stopped); the worker owns the WASM instance |

**Adding a class:** add `data/<class>/class.json`, a rules module in `crates/engine/src/classes/`, its entry in `rules_for`, UI parts in `web/src/classes.ts`, then set `ready` in `data/classes.json`. The lead hands this to the class's agent (`.claude/agents/<class>-builder.md`) and reviews it. Melee classes share `melee.rs` (attack table) and the energy and combo-point options in `sim/`; `data/<class>/spellbook.json` holds every ability rank but is not read by the engine yet.

**Data tables:** generated from `schema.sql` by `forever-data diagram`; a test keeps this copy current. Only key columns are shown.

<!-- er-diagram:start -->
```mermaid
erDiagram
    "source" {
        TEXT id PK
    }
    "stat" {
        TEXT id PK
    }
    "file_meta" {
        TEXT file PK
        TEXT key PK
    }
    "class" {
        TEXT id PK
    }
    "class_armor" {
        TEXT class PK, FK
        TEXT armor_type PK
    }
    "class_weapon" {
        TEXT class PK, FK
        TEXT list PK
        TEXT weapon_type PK
    }
    "class_attack" {
        TEXT class PK, FK
        TEXT kind PK
    }
    "class_value" {
        TEXT class PK, FK
        TEXT key PK
        TEXT source_id FK
    }
    "race" {
        TEXT id PK
        TEXT source_id FK
    }
    "race_racial" {
        TEXT race PK, FK
        TEXT stat PK, FK
    }
    "class_race" {
        TEXT class PK, FK
        TEXT race PK, FK
        TEXT source_id FK
    }
    "base_stats" {
        TEXT class PK, FK
        TEXT race PK, FK
        INTEGER level PK
    }
    "talent" {
        TEXT class PK, FK
        TEXT id PK
        TEXT requires FK
        TEXT effects_source_id FK
    }
    "talent_rank_text" {
        TEXT class PK, FK
        TEXT talent PK, FK
        INTEGER rank PK
    }
    "talent_effect" {
        TEXT class PK, FK
        TEXT talent PK, FK
        INTEGER position PK
    }
    "ability" {
        TEXT class PK, FK
        TEXT id PK
        TEXT source_id FK
        TEXT talent FK
    }
    "ability_rank" {
        TEXT class PK, FK
        TEXT ability PK, FK
        INTEGER position PK
    }
    "damage_source" {
        TEXT class PK, FK
        TEXT name PK
    }
    "proc" {
        TEXT name PK
        TEXT source_id FK
    }
    "item_set" {
        INTEGER id PK
    }
    "item" {
        INTEGER id PK
        INTEGER set_id FK
        TEXT proc FK
    }
    "weapon" {
        INTEGER item_id PK, FK
    }
    "item_stat" {
        INTEGER item_id PK, FK
        TEXT stat PK, FK
    }
    "item_effect" {
        INTEGER item_id PK, FK
        INTEGER position PK
    }
    "item_use" {
        INTEGER item_id PK, FK
        TEXT source_id FK
    }
    "item_class" {
        INTEGER item_id PK, FK
        TEXT class PK, FK
    }
    "item_source" {
        INTEGER item_id PK, FK
        INTEGER position PK
    }
    "set_item" {
        INTEGER set_id PK, FK
        INTEGER item_id PK
    }
    "set_bonus" {
        INTEGER set_id PK, FK
        INTEGER position PK
        TEXT proc FK
    }
    "set_bonus_stat" {
        INTEGER set_id PK, FK
        INTEGER bonus PK, FK
        TEXT stat PK, FK
    }
    "set_bonus_effect" {
        INTEGER set_id PK, FK
        INTEGER bonus PK, FK
        INTEGER position PK
    }
    "enchant" {
        TEXT name PK
        TEXT proc FK
    }
    "enchant_slot" {
        TEXT enchant PK, FK
        TEXT slot PK
    }
    "enchant_stat" {
        TEXT enchant PK, FK
        TEXT stat PK, FK
    }
    "buff" {
        TEXT id PK
        TEXT proc FK
        TEXT source_id FK
    }
    "buff_for" {
        TEXT buff PK, FK
        TEXT family PK
    }
    "buff_stat" {
        TEXT buff PK, FK
        TEXT stat PK, FK
    }
    "buff_weapon_kind" {
        TEXT buff PK, FK
        TEXT kind PK
    }
    "buff_ramp" {
        TEXT buff PK, FK
        TEXT source_id FK
    }
    "buff_ramp_step" {
        TEXT buff PK, FK
        INTEGER position PK
    }
    "raid" {
        TEXT id PK
    }
    "boss" {
        TEXT id PK
        TEXT raid_id FK
    }
    "boss_target" {
        TEXT boss_id PK, FK
        INTEGER position PK
        TEXT source_id FK
    }
    "boss_value" {
        TEXT boss_id PK, FK
        TEXT key PK
        TEXT source_id FK
    }
    "boss_health_change" {
        TEXT boss_id PK, FK
        TEXT date PK
        TEXT source_id FK
    }
    "mechanic_kind" {
        TEXT id PK
    }
    "mechanic_access" {
        TEXT kind PK, FK
        TEXT family PK
    }
    "boss_window" {
        TEXT boss_id PK, FK
        INTEGER position PK
        TEXT kind FK
    }
    "boss_add" {
        TEXT boss_id PK, FK
        INTEGER position PK
    }
    "class" ||--o{ "class_armor" : "class"
    "class" ||--o{ "class_weapon" : "class"
    "class" ||--o{ "class_attack" : "class"
    "source" ||--o{ "class_value" : "source_id"
    "class" ||--o{ "class_value" : "class"
    "source" ||--o{ "race" : "source_id"
    "stat" ||--o{ "race_racial" : "stat"
    "race" ||--o{ "race_racial" : "race"
    "source" ||--o{ "class_race" : "source_id"
    "race" ||--o{ "class_race" : "race"
    "class" ||--o{ "class_race" : "class"
    "class_race" ||--o{ "base_stats" : "class, race"
    "talent" ||--o{ "talent" : "class, requires"
    "source" ||--o{ "talent" : "effects_source_id"
    "class" ||--o{ "talent" : "class"
    "talent" ||--o{ "talent_rank_text" : "class, talent"
    "talent" ||--o{ "talent_effect" : "class, talent"
    "talent" ||--o{ "ability" : "class, talent"
    "source" ||--o{ "ability" : "source_id"
    "class" ||--o{ "ability" : "class"
    "ability" ||--o{ "ability_rank" : "class, ability"
    "class" ||--o{ "damage_source" : "class"
    "source" ||--o{ "proc" : "source_id"
    "proc" ||--o{ "item" : "proc"
    "item_set" ||--o{ "item" : "set_id"
    "item" ||--o{ "weapon" : "item_id"
    "stat" ||--o{ "item_stat" : "stat"
    "item" ||--o{ "item_stat" : "item_id"
    "item" ||--o{ "item_effect" : "item_id"
    "source" ||--o{ "item_use" : "source_id"
    "item" ||--o{ "item_use" : "item_id"
    "class" ||--o{ "item_class" : "class"
    "item" ||--o{ "item_class" : "item_id"
    "item" ||--o{ "item_source" : "item_id"
    "item_set" ||--o{ "set_item" : "set_id"
    "proc" ||--o{ "set_bonus" : "proc"
    "item_set" ||--o{ "set_bonus" : "set_id"
    "set_bonus" ||--o{ "set_bonus_stat" : "set_id, bonus"
    "stat" ||--o{ "set_bonus_stat" : "stat"
    "set_bonus" ||--o{ "set_bonus_effect" : "set_id, bonus"
    "proc" ||--o{ "enchant" : "proc"
    "enchant" ||--o{ "enchant_slot" : "enchant"
    "stat" ||--o{ "enchant_stat" : "stat"
    "enchant" ||--o{ "enchant_stat" : "enchant"
    "source" ||--o{ "buff" : "source_id"
    "proc" ||--o{ "buff" : "proc"
    "buff" ||--o{ "buff_for" : "buff"
    "stat" ||--o{ "buff_stat" : "stat"
    "buff" ||--o{ "buff_stat" : "buff"
    "buff" ||--o{ "buff_weapon_kind" : "buff"
    "source" ||--o{ "buff_ramp" : "source_id"
    "buff" ||--o{ "buff_ramp" : "buff"
    "buff_ramp" ||--o{ "buff_ramp_step" : "buff"
    "raid" ||--o{ "boss" : "raid_id"
    "source" ||--o{ "boss_target" : "source_id"
    "boss" ||--o{ "boss_target" : "boss_id"
    "source" ||--o{ "boss_value" : "source_id"
    "boss" ||--o{ "boss_value" : "boss_id"
    "source" ||--o{ "boss_health_change" : "source_id"
    "boss" ||--o{ "boss_health_change" : "boss_id"
    "mechanic_kind" ||--o{ "mechanic_access" : "kind"
    "mechanic_kind" ||--o{ "boss_window" : "kind"
    "boss" ||--o{ "boss_window" : "boss_id"
    "boss" ||--o{ "boss_add" : "boss_id"
```
<!-- er-diagram:end -->

**Boss kill times:** `boss_value.kill_seconds` keeps the measured median and the day it was measured. `boss_health_change` lists each health hotfix, and the export scales the health and kill time by every change from that day on (a `placeholder`, because it assumes the same raid damage). A new hotfix is one row; a new measurement replaces the value and its day.

**Results** carry DPS, a per-ability breakdown and the list of placeholders used.

**Tests:** hand-calculated cases for formulas and one fixed-seed golden test per simulation feature. CI runs `cargo fmt --check`, `cargo test` and the web build.

The earlier desktop app, evidence system and research toolkit were removed in the reset; they remain in Git history at `ca060c0`.

## Performance

Measured 21 Dec 2026 on a shared cloud VM, so read them as orders of magnitude. Repeat with `scripts/bench.sh` (CLI, release build: iterations per second, EP calculation and rotation search per example) and `cd web && npm run build && node e2e/perf.mjs` (Chromium against `vite preview`, median of N cold loads).

- Simulation, CLI: 1000 iterations take 0.03 to 0.13 s, 7,500 to 31,000 iterations/s depending on the class (rogue about 8,000 to 10,000, mage and bear 30,000). EP weights take 0.15 to 0.7 s, a rotation search 0.35 to 12.7 s (rogue 3 to 8 s, hunter at Onyxia 12.7 s).
- WASM engine: `[profile.wasm]` in the root `Cargo.toml` (`opt-level z`, LTO, one codegen unit, stripped) gives 732 kB, 271 kB gzip, down from 1351 kB, 397 kB gzip with the plain release profile; `opt-level s` gave 858 kB. In the browser 1000 fights take about 0.6 s either way, with the same DPS, and the default release profile still runs the CLI and the tests.
- Web build, gzip: engine 266 kB, `items.json` 124 kB (loaded on first use), react 66 kB, app 43 kB, icons 7 kB, fights 10 kB, one 15 to 20 kB chunk per class (data and talents), CSS 8 kB, fonts 16 to 25 kB each. The Vite chunk size warning came from one 1145 kB script holding the class data.
- Page load, Chromium, 1280x900, cold cache: first render (Simulate button) about 120 to 160 ms, 350 to 400 ms with a 4x throttled CPU; the first result arrives about 0.65 to 0.75 s after the click on both, because the engine runs in a worker that CPU throttling does not slow.

## Result cache

`crates/engine/src/cache.rs` keeps the DPS of simulated fights so a search that evaluates the same request again does not simulate it again. The key is an FNV-1a 64 hash of the engine version, a hash of the class data (rules, abilities, talents, races, so a changed data value is a new key), the canonical JSON of the character (gear, talents, rotation, settings, fight, iterations, seed; keys sorted, no whitespace), whether the fights are search fights, and the fight range. The rotation search and stat weights use it. It lives in the process, holds 4096 entries (least recently used goes first), is never written to disk and starts empty on every run and page reload. Results are identical with and without it. On the rogue and hunter examples a rotation search finds about 8% of its lookups already cached (7 to 15% less time), and a repeated search is all hits (50 and 130 ms instead of 2.9 and 4.3 s).

## Idea search

An idea (`data/ideas.json`, `idea.rs`) is a `Goal` with rules. `optimize_idea` runs the same search with the rules, without them and, on request, without each one: `goal.rs` climbs talents and calls the rotation search, `gear_search.rs` picks items, and a broken rule only lowers the score, so the search can start from a build that breaks it. The CLI (`goal --idea`), the web app and the desktop app (request command `idea`) all call it, and it applies gear and buffs itself because it changes what is worn.
