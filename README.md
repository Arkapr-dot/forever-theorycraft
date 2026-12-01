# Forever Theorycraft

*Your fantasy. Your build. Your rules.*

Forever Theorycraft is a Windows desktop application for World of Warcraft Forever. The Character Builder lets you keep local character sheets for conventional and hybrid builds. Future milestones add evidence-backed calculations and optional AI assistance.

**Current development milestone** · v0.1.0 — Desktop Character Builder

Create a character, enter its observed stats, units and buff context, then save it on this device. Reopen it after restarting to continue editing, duplicate it or delete it. Blank values remain unknown. The other four modules are planned. [Windows installer and manual smoke test](docs/DESKTOP_CHARACTER_BUILDER.md)

## Product modules

| Module | Planned scope |
| --- | --- |
| **Character Builder** | Create characters manually and configure race, class, level, stats, and talents. |
| **Theorycraft** | Model game mechanics and ability scaling, calculate stats, and generate custom stat weights. |
| **FantasyCraft** | Use conversation to understand player preferences and recommend builds for their goals. |
| **GearCraft** | Future item database integration and best-in-slot gear optimization. |
| **RaidCraft** | Future raid and boss optimization that accounts for creature types and encounter mechanics. |

Optimization goals include DPS, mana, critical strike, shield absorption, healing, survivability, threat, and damage from specific abilities or schools against particular creature types. GearQuest and Pawn compatibility is a future goal for custom stat weights. FantasyCraft will interpret player intent and explain results calculated by the project's independent Rust engine.

## Product principles

- Start with a Windows desktop application and manual character configuration. Item databases and WoW addon integration are outside the initial scope.
- Develop in the cloud with GitHub and Codex. Run the modular, data-driven Rust engine locally on Windows, independently of external simulation engines and AI services.
- Study existing tools for reference, validation and potential component reuse after licensing review. Prioritize accuracy, maintainability, transparency and independence over development speed.
- Track game versions and data sources. Clearly distinguish client-derived data, live-verified mechanics, simulation models, estimates, and unknown values.
- Never fabricate game mechanics, scaling coefficients, or simulation results.

## Desktop implementation

The React and TypeScript editor communicates with a Tauri host. The independent Rust character model validates manual input, and a separate SQLite adapter stores immutable revisions. GitHub Actions builds the unsigned Windows installer. [Desktop evaluation](docs/architecture/DESKTOP_ARCHITECTURE.md) · [Local development and testing](docs/DESKTOP_CHARACTER_BUILDER.md#development)

## Project documentation

- Follow the milestones and their acceptance criteria in the [roadmap](ROADMAP.md).
- Find the engine, character model, evidence, optimization and desktop designs in the [architecture overview](ARCHITECTURE.md) and [decision records](docs/adr/).
- Inspect the [engine comparisons](docs/research/ENGINE_RESEARCH.md), [game data research](docs/research/GAME_DATA_RESEARCH.md), [stat-weight and addon findings](docs/research/STAT_WEIGHTS_RESEARCH.md) and [licensing register](docs/research/LICENSING_RESEARCH.md).
- Use the [development instructions](AGENTS.md) and [changelog](CHANGELOG.md) when contributing.
