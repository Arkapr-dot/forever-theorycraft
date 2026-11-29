# Forever Theorycraft

Forever Theorycraft is a planned Windows desktop application for World of Warcraft Forever. It will use AI to help players build characters around the way they want to play, including unconventional and hybrid builds, without requiring advanced theorycrafting knowledge or manual simulation runs.

**Current milestone:** v0.0.1 — Project Foundation

## Product modules

| Module | Planned scope |
| --- | --- |
| **Character Builder** | Create characters manually and configure race, class, level, stats, and talents. |
| **Theorycraft** | Model game mechanics and ability scaling, calculate stats, and generate custom stat weights. |
| **FantasyCraft** | Use conversation to understand player preferences and recommend builds for their goals. |
| **GearCraft** | Future item database integration and best-in-slot gear optimization. |
| **RaidCraft** | Future raid and boss optimization that accounts for creature types and encounter mechanics. |

Optimization will support DPS, mana, critical strike, shield absorption, healing, survivability, and damage from specific abilities. GearQuest and Pawn compatibility is a future goal for custom stat weights. The AI advisor will use existing simulation engines internally where technically and legally appropriate.

## Product principles

- Start with a Windows desktop application and manual character configuration. Item databases and WoW addon integration are outside the initial scope.
- Reuse existing tools and open-source projects where technically and legally appropriate.
- Track game versions and data sources. Clearly distinguish client-derived data, live-verified mechanics, simulation models, estimates, and unknown values.
- Never fabricate game mechanics, scaling coefficients, or simulation results.

## Provisional technology stack

Tauri, React, TypeScript, Rust, SQLite, OpenAI API, and GitHub Actions are under consideration pending technical research.
