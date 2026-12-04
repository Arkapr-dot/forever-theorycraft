# Forever Theorycraft

*Your fantasy. Your build. Your rules.*

Forever Theorycraft is a Windows desktop application for World of Warcraft Forever. The Character Builder lets you keep local character sheets for conventional and hybrid builds. Future milestones add evidence-backed calculations and optional AI assistance.

**Desktop release** · v0.2.0 ships the offline Character Builder and Game Data Infrastructure. The Windows x64 installer and its SHA-256 checksum are available on the release page. [Download v0.2.0](https://github.com/Arkapr-dot/forever-theorycraft/releases/tag/v0.2.0) · [Release process](docs/RELEASING.md)

**Development build** · Character Builder and the headless CLI now use the same Rust engine for observed and composed statistics. Open a saved revision to inspect values, differences, evidence and per-stat gaps, or run the isolated synthetic Gnome Mage demonstration. Gigglex Manaflex is the first reference character. [Desktop walkthrough and screenshots](docs/DESKTOP_CHARACTER_BUILDER.md#calculated-statistics-in-the-development-build) · [Example totals and CLI](docs/STAT_COMPOSITION.md) · [Roadmap](ROADMAP.md)

Create a character, enter its observed stats, units and buff context, then save it on this device. Reopen it after restarting to continue editing, duplicate it or delete it. Blank values remain unknown. The other four modules are planned. [Windows installer and manual smoke test](docs/DESKTOP_CHARACTER_BUILDER.md)

The offline Game data panel previews and activates local packs. The first observation pack records a level-28 Troll warlock and a separate reader’s Shadow Bolt rank 2 tooltip on Forever build 1.60.1.71139. It contains zero talent allocation witnesses. The six required cases belong to v0.9.0, Talent Calculator & Talent Modifiers. [Pack inspection and commands](docs/GAME_DATA_PACKS.md) · [Evidence and rights](docs/research/V02_SOURCE_VALIDATION.md)

The optional **Forever Theorycraft Research Toolkit** is complete. Its packaged read-only capture paths passed synthetic Lua checks. Live-client compatibility remains unverified. Engine development can proceed independently of the toolkit and player sessions. [Research Toolkit](docs/RESEARCH_TOOLKIT.md)

## Product modules

| Module | Planned scope |
| --- | --- |
| **Character Builder** | Create characters manually and configure race, class, level, stats, and talents. |
| **Theorycraft** | Model game mechanics and ability scaling, calculate stats, and generate custom stat weights. |
| **FantasyCraft** | Use conversation to understand player preferences and recommend builds for their goals. |
| **GearCraft** | Future item database integration and best-in-slot gear optimization. |
| **RaidCraft** | Future raid and boss optimization that accounts for creature types and encounter mechanics. |

Early optimization goals include damage from a specific ability or school, DPS against a stated target, mana and critical strike where their models are supported. GearQuest and Pawn are interoperability targets for custom stat weights. FantasyCraft will interpret player intent and explain results from the local engine.

## Development principles

| Principle | How it guides development |
| --- | --- |
| **Functionality First** | Deliver a usable calculation for a narrow, declared scope. Missing data limits the outputs that actually depend on it. |
| **Progressive Verification** | Show a provisional result’s evidence status, build, assumptions and limits alongside its value. Keep estimates opt-in, distinguish an observation from a derived result and identify unknown inputs explicitly. |
| **Reuse Before Reinvent** | Evaluate existing components, their test coverage, ancestry and separate code and data rights before choosing reuse, adaptation or independent implementation. |
| **Forever Only** | Bind game facts to an identified WoW Forever build. Other products can suggest methods and comparison cases. |
| **DPS First** | Prioritize damage-dealing builds, including hybrids. Healing, shielding, tanking and threat remain in the long-term backlog. |
| **All Stats** | Preserve DPS and non-DPS stats with units, observation context and unknown values. Each derived metric needs its own supported inputs. |
| **No Double Counting** | Track the basis of each stat. Apply each contribution once and keep a final sheet reading separate from its components. |
| **Data Driven** | Keep build-specific parameters, applicability and evidence in versioned local packs. Bind each formula to the records it consumes. |
| **Independent Rust Engine** | Calculate locally through the same engine for the CLI and desktop. External simulators and AI can assist development or interpretation. |
| **Selective Live Testing** | Reuse evidenced rules and test representative cases. Reserve live comparisons for unresolved server behavior, conflicts, exceptions and relevant regressions. |
| **Cloud First** | Develop and review through GitHub and Codex. The desktop editor works offline, as must every shipped calculation. |

## Desktop implementation

The React and TypeScript editor communicates with a Tauri host. The independent Rust character model validates manual input, and a separate SQLite adapter stores immutable revisions. GitHub Actions builds the unsigned Windows installer. [Desktop evaluation](docs/architecture/DESKTOP_ARCHITECTURE.md) · [Local development and testing](docs/DESKTOP_CHARACTER_BUILDER.md#development)

## Project documentation

- Follow the milestones and their acceptance criteria in the [roadmap](ROADMAP.md).
- Find the engine, character model, evidence, optimization and desktop designs in the [architecture overview](ARCHITECTURE.md) and [decision records](docs/adr/).
- Inspect the [engine comparisons](docs/research/ENGINE_RESEARCH.md), [game data research](docs/research/GAME_DATA_RESEARCH.md), [stat-weight and addon findings](docs/research/STAT_WEIGHTS_RESEARCH.md) and [licensing register](docs/research/LICENSING_RESEARCH.md).
- Use the [development instructions](AGENTS.md) and [changelog](CHANGELOG.md) when contributing.
