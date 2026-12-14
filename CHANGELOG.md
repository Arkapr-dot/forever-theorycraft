# Changelog

## Unreleased

- Reset the roadmap around a working hunter DPS simulator and a web app, with game numbers marked verified or placeholder, and shortened the agent rules. [Roadmap](ROADMAP.md)

- Added Claude Code project setup: a `CLAUDE.md` that imports the shared agent rules, a test and read-only command allowlist, and a `formula-verifier` agent for independent checks of numerical rules. [Agent rules](AGENTS.md)

- Added exact per-cast direct spell damage with ranked pack data, school-specific spell power, rounding and a synthetic level-1 Gnome Mage replay. [CLI example and evidence scope](docs/SPELL_DAMAGE.md)

- Integrated the character stat engine into the desktop Character Builder, including revision-bound component inputs, observed comparisons, exact traces and an isolated synthetic demonstration. [Desktop walkthrough](docs/DESKTOP_CHARACTER_BUILDER.md#calculated-statistics-in-the-development-build)

- Added observed and component character-stat calculations with exact modifier ordering, dependency traces and comparisons against the sheet. [Synthetic Gnome Mage results and limitations](docs/STAT_COMPOSITION.md)

- Added the v1 stat calculation contract and `forever-calc` CLI, including an exact, replayable synthetic result and structured evidence gaps. [CLI usage and compatibility](docs/STAT_CALCULATIONS.md)

- Added V03-01 stat input resolution from saved character revisions and validated data packs, with exact coefficients and evidence traces. [Resolver contract](docs/architecture/ENGINE_ARCHITECTURE.md#stat-input-resolution)

- Added the V03-00 engine prototype for Intellect's contribution to spell critical chance. It traces inputs, units and evidence and can be exercised with a synthetic level-1 Gnome Mage fixture. [Component evaluation](docs/research/V03_COMPONENT_EVALUATION.md)

## v0.2.0 · First desktop release

- Published the qualified Windows x64 Character Builder and Game Data Infrastructure installer with its SHA-256 checksum. Qualification covers a source revision, Rust checks and an installed Windows smoke test. [Release assets and source commit](https://github.com/Arkapr-dot/forever-theorycraft/releases/tag/v0.2.0) · [Release process](docs/RELEASING.md)

### RCR-002 · Roadmap and acceptance

- Accepted the implemented v0.2.0 Game Data Infrastructure after reviewing the bundled packs, Rust validation and installed Windows checks. The Talent Calculator retains the six outstanding allocation cases at v0.9.0. V03-00 and the initial stat engine can proceed with existing evidence. [Infrastructure acceptance evidence](docs/GAME_DATA_PACKS.md#infrastructure-acceptance-evidence)
- Adopted the DPS-first milestone order and development principles. The completed Research Toolkit is optional and its live-client compatibility remains unverified. These entries describe development milestones. At this review, no application version had been tagged or published. [Roadmap](ROADMAP.md) · [Development principles](README.md#development-principles)

### v0.2.0 Game Data Infrastructure

- Added the installable Forever Theorycraft Research Toolkit for manual, cross-class talent captures and a GitHub Actions job that exercises the packaged addon. Documented the DPS-first implementation sequence. [Research Toolkit guide](docs/RESEARCH_TOOLKIT.md) · [DPS-first scope](ROADMAP.md#approved-dps-first-implementation-strategy)

- Added an independent Rust pack format and CLI with field-level evidence, declared source rights, canonical SHA-256 manifests, coverage diagnostics and semantic patch comparisons.
- Added a rights-reviewed level-28 Troll warlock observation pack and a separate US build-index pack for wowf 1.60.1.71139. The observed rank and display range are usable for inspection. The talent scope and allocation evidence remained open when the pack was added. [Source ledger](docs/research/V02_SOURCE_VALIDATION.md)
- Added offline pack preview, local loading, atomic activation, previous-pack selection and character-build diagnostics. Manual character observations retain their original revisions. [Pack guide](docs/GAME_DATA_PACKS.md)
- Documented how to verify shared mechanics, trace derived results, select patch regressions and reserve player sessions for unresolved questions. [Scalable mechanics verification](docs/architecture/MECHANICS_VERIFICATION.md)

### v0.1.0 Character Builder milestone

- Added the offline Windows profile library and manual editor with create, edit, duplicate and confirmed delete. A sheet records its units, displayed precision, game build and observation conditions.
- Added the independent Rust character schema and transactional SQLite revision store. Conflicting edits retain the open draft, and retrying an identical write returns its original outcome.
- Added native Windows installer generation, artifact checksums and an installed-application smoke test in pull request CI. [Installation and acceptance checklist](docs/DESKTOP_CHARACTER_BUILDER.md)

### v0.0.1 Project Foundation milestone

- Established the Forever Theorycraft product identity, five modules and independent Rust engine direction.
- Recorded the F00 source and licensing research, including engine ancestry, build-specific data, evidence limits, custom stat weights and addon interoperability.
- Proposed the character, engine, optimization, FantasyCraft and Windows desktop contracts and documented the accepted product decisions separately.
- Added the milestone roadmap, implementation governance and eight architecture decision records.
- The F00 review defined the talent evidence required for a supported calculator, distinguished FantasyCraft comparisons from build generation, and specified qualifying live-game evidence for a supported rotation and encounter. RCR-002 assigns those criteria to their current milestones.

This entry tracks foundation documentation. The milestone has no published release or tag from F00.
