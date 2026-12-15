# Architecture

```mermaid
flowchart LR
    Data[data/&lt;class&gt;/*.json<br>status per value] --> Engine[crates/engine<br>Rust simulation]
    Engine --> CLI[forever-sim CLI]
    Engine -->|WASM, from M4| Web[web/ React app]
```

| Part | Owns |
| --- | --- |
| `data/` | `classes.json` lists all classes; `data/<class>/class.json` holds that class's numbers and abilities, `talents.json` its talents (tree, rank texts and simulated `effects`, read by `crates/engine/src/talents.rs`; callers attach it to the class data). `raids.json` lists raids and bosses in order; a boss sets the fight's level, armor, duration and damage-uptime windows. `buffs.json` holds raid buffs, boss debuffs and consumables; `buffs.rs` (`apply_buffs`) folds a character's list into its stats, target armor and weapons after `items.rs` (`apply_gear`). Every value has a status (see AGENTS.md). |
| `crates/engine` | The event-driven combat simulation, shared by all classes; `classes/<class>.rs` implements `ClassRules` (stat derivation, class damage multiplier, stats to weigh). No UI code; deterministic for a given seed. |
| `forever-sim` | Command line over the engine, for quick runs and tests. |
| `web/` | React app running the engine as WebAssembly, published on GitHub Pages; the engine runs in a Web Worker. `App.tsx` holds the state, the character card, encounter header and tabs are separate components, and `style.css` defines both themes as CSS variables. `classes.ts` holds each class's input fields; the class picker offers a class once it has data, rules and UI parts. |

**Adding a class:** add `data/<class>/class.json`, a rules module in `crates/engine/src/classes/`, its entry in `rules_for`, UI parts in `web/src/classes.ts`, then set `ready` in `data/classes.json`. The lead hands this to the class's agent (`.claude/agents/<class>-builder.md`) and reviews it. Melee classes share `melee.rs` (attack table) and the energy and combo-point options in `sim.rs`; `data/<class>/spellbook.json` holds every ability rank but is not read by the engine yet.

**Results** carry DPS, a per-ability breakdown and the list of placeholders used.

**Tests:** hand-calculated cases for formulas and one fixed-seed golden test per simulation feature. CI runs `cargo fmt --check`, `cargo test` and the web build.

The earlier desktop app, evidence system and research toolkit were removed in the reset; they remain in Git history at `ca060c0`.
