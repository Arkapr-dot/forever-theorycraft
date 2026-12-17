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
| `crates/engine` | The event-driven combat simulation, shared by all classes, in `sim/`: `model.rs` compiles a character's data, gear and talents into one model before its fights, `run.rs` is the fight loop, `table.rs` the rolls, `attacks.rs` swings and shots, `effects.rs` ability effects, procs and poisons, `pick.rs` whether an ability can be used, and `fight.rs` the fight settings and uptime windows. A window can also give the raid haste and mana regeneration (a boss buff), or put the character on an add (`adds: focus`, the "adds first" role): its own level and armor, damage counted as add damage, the boss as the first extra target when in reach; damage over time is counted by when it ticks. `classes/<class>.rs` implements `ClassRules` (stat derivation, class damage multiplier, stats to weigh); class mechanics such as stealth or the Auto Shot clock are ability flags in the data, so any class can use them. No UI code; deterministic for a given seed. |
| `scripts/` | Imports that write the tables. `import_items.py` reads the item pages; `item_effects.py` sorts each effect text into a kind (damage, damage over time, extra attack or buff proc, on-use buff, attack power against a creature type, spell, utility or unknown), and the importer turns the known kinds into a proc, a use or a stat. `cmangos_procs.py` extracts proc rates from a cmangos classic-db dump into `data/raw/cmangos-item-procs.json`, which the importer reads. Unknown effects stay warnings in the results. |
| `forever-sim` | Command line over the engine, for quick runs and tests. |
| `web/` | React app running the engine as WebAssembly, published on GitHub Pages; the engine runs in a Web Worker. `App.tsx` holds the state, the character card, encounter header and tabs are separate components, and `style.css` defines both themes as CSS variables. `classes.ts` holds each class's input fields; the class picker offers a class once it has data, rules and UI parts. |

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
    "mechanic_kind" ||--o{ "mechanic_access" : "kind"
    "mechanic_kind" ||--o{ "boss_window" : "kind"
    "boss" ||--o{ "boss_window" : "boss_id"
    "boss" ||--o{ "boss_add" : "boss_id"
```
<!-- er-diagram:end -->

**Results** carry DPS, a per-ability breakdown and the list of placeholders used.

**Tests:** hand-calculated cases for formulas and one fixed-seed golden test per simulation feature. CI runs `cargo fmt --check`, `cargo test` and the web build.

The earlier desktop app, evidence system and research toolkit were removed in the reset; they remain in Git history at `ca060c0`.
