# Forever Theorycraft architecture

**Accepted foundation.** Forever Theorycraft is a Windows desktop application with its own data-driven Rust theorycrafting engine. Players start by creating a character and entering stats manually. Every numerical answer must be traceable to inputs, a game build and supported mechanics. External simulation engines are research and development references. A shipped calculation works using the local engine and compatible local data.

**Implemented in v0.1.0.** The Tauri host exposes list, open and change commands to a bundled React/TypeScript editor. The SQLite adapter persists profiles and revisions. The independent Rust library owns the manual character document and validates it headlessly. [Implemented paths and verification](docs/DESKTOP_CHARACTER_BUILDER.md#development)

**Accepted v0.2.0 infrastructure.** The headless `forever-data` crate owns the pack schema, evidence, ingestion, diagnostics and semantic comparison. Its CLI and the Tauri host share the same validation path. The storage adapter keeps immutable packs and an active pointer in a separate SQLite database. V01 character documents keep their own observed build and values. The first observation pack carries limited character and ability facts. V03-00 and initial stat calculations can proceed using available inputs. The open talent data prerequisite applies to v0.9.0 calculator coverage. [Pack contract](docs/GAME_DATA_PACKS.md)

**Later milestones.** The diagram also includes proposed calculations, result history and optional FantasyCraft integration.

```mermaid
flowchart LR
    Player[Player] --> UI[Windows desktop UI]
    UI --> App[Rust application commands]
    CLI[Independent CLI] --> Engine[Rust theorycrafting engine]
    App --> Engine
    App --> Store[(Profiles and run history)]
    Pack[Versioned local data and evidence] --> Engine
    Engine --> Result[Results with provenance]
    Result --> App
    Result --> CLI
    App --> Advisor[Optional FantasyCraft coordinator]
    Advisor -->|Validated tool requests| App
    Advisor -->|Opt-in intent summary| API[OpenAI API]
```

## Product boundaries

| Module | Owns | First useful outcome |
| --- | --- | --- |
| Character Builder | Identity, race, class, level, talents, manual stats and their observation conditions | Save, reopen and revise a character offline. |
| Theorycraft | Stat composition, damage, combat simulation, objectives and stat weights | Explain which inputs and rules support a calculated value, including what prevents an answer. |
| FantasyCraft | Player intent, locked choices, soft preferences, tool orchestration and explanations | Translate an unconventional build goal into a query the player can inspect. |
| GearCraft | Future available items, set/proc conditions and constrained equipment search | Compare obtainable loadouts against an explicit objective. |
| RaidCraft | Future creature types, encounter phases, raid composition and shared effects | Compare scenarios with documented encounter assumptions. |

## A calculation from input to result

1. The application freezes a character revision, observation mode, objective, encounter assumptions and data pack. It checks units, known fields and talent legality where the relevant module exists.
2. The engine identifies the facts and formula versions required by that objective. It returns explicit gaps for missing or conflicting mechanics. A provisional result identifies the assumption, applicable build, evidence and limits wherever the value is shown.
3. The engine evaluates rules locally. A simulation also records the random algorithm, seed, iterations and uncertainty. Results carry a dependency list and calculation trace.
4. The application stores the result with its inputs in one transaction. UI, CLI, comparison tools and AI read the same result record. Reopening an old profile preserves its original build binding.

## Design documents

| Question | Document |
| --- | --- |
| How are crates, event processing and CLI boundaries organized? | [Independent engine](docs/architecture/ENGINE_ARCHITECTURE.md) |
| How can sheet values and calculated modifiers coexist? | [Character data model](docs/architecture/CHARACTER_DATA_MODEL.md) |
| Which evidence supports a result, and what happens after a patch? | [Mechanics provenance](docs/architecture/MECHANICS_PROVENANCE.md) · [Shared rules and representative verification](docs/architecture/MECHANICS_VERIFICATION.md) · [Game data research](docs/research/GAME_DATA_RESEARCH.md) |
| Which objectives and search methods can a build request use? | [Optimization](docs/architecture/OPTIMIZATION_ARCHITECTURE.md) · [Custom stat weights](docs/research/STAT_WEIGHTS_RESEARCH.md) |
| What can the AI request and what data leaves the device? | [FantasyCraft](docs/architecture/AI_AGENT_ARCHITECTURE.md) |
| How does the Windows application store data and stay responsive? | [Desktop architecture](docs/architecture/DESKTOP_ARCHITECTURE.md) |
| Why build independently and what can be reused? | [Engine research](docs/research/ENGINE_RESEARCH.md) · [Licensing](docs/research/LICENSING_RESEARCH.md) · [Engine decision](docs/adr/0001-independent-rust-engine.md) |

ROADMAP.md owns the approved milestone order and acceptance criteria. These designs describe how each capability works within its supported scope. [Roadmap](ROADMAP.md)

## Decision records

| Decision | Status |
| --- | --- |
| [0001 · Independent Rust engine](docs/adr/0001-independent-rust-engine.md) | Accepted |
| [0002 · External engine reuse and licensing](docs/adr/0002-external-engine-reuse-and-licensing.md) | Accepted boundary, component-specific review |
| [0003 · Game data provenance](docs/adr/0003-game-data-provenance.md) | Accepted requirement, schema 1 implemented |
| [0004 · Manual character configuration first](docs/adr/0004-manual-character-first.md) | Accepted |
| [0005 · AI and deterministic calculations](docs/adr/0005-ai-and-deterministic-calculations.md) | Accepted responsibilities, proposed interface |
| [0006 · Desktop technology stack](docs/adr/0006-desktop-stack.md) | Adopted for the v0.1.0 Character Builder, future provider and job decisions open |
| [0007 · Stat weights before the item database](docs/adr/0007-stat-weights-before-item-database.md) | Accepted sequencing, proposed calculation methods |
| [0008 · Future addon integration](docs/adr/0008-future-addon-integration.md) | Accepted v1.1.0 placement, proposed interchange |
