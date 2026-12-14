# Architecture

```mermaid
flowchart LR
    Data[data/*.json<br>verified or placeholder] --> Engine[crates/engine<br>Rust simulation]
    Engine --> CLI[forever-sim CLI]
    Engine -->|WASM, from M4| Web[web/ React app]
```

| Part | Owns |
| --- | --- |
| `data/` | Game numbers per class, each marked `verified` or `placeholder`. |
| `crates/engine` | Stat derivation and the event-driven combat simulation. No UI code; deterministic for a given seed. |
| `forever-sim` | Command line over the engine, for quick runs and tests. |
| `web/` | React app. From M4 it runs the engine in the browser and is published on GitHub Pages. |

**Results** carry DPS, a per-ability breakdown and the list of placeholders used.

**Tests:** hand-calculated cases for formulas and one fixed-seed golden test per simulation feature. CI runs `cargo fmt --check`, `cargo test` and the web build.

The earlier desktop app, evidence system and research toolkit were removed in the reset; they remain in Git history at `ca060c0`.
