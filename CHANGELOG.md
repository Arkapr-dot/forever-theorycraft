# Changelog

## Unreleased

### v0.2.0 Game Data & Provenance work

- Added the installable Forever Theorycraft Research Toolkit for manual, cross-class talent captures and a GitHub Actions job that exercises the packaged addon. Documented the DPS-first implementation sequence. [Install and collect evidence](docs/RESEARCH_TOOLKIT.md) · [DPS-first scope](ROADMAP.md#approved-dps-first-implementation-strategy)

- Added an independent Rust pack format and CLI with field-level evidence, declared source rights, canonical SHA-256 manifests, coverage diagnostics and semantic patch comparisons.
- Added a rights-reviewed level-28 Troll warlock observation pack and a separate US build-index pack for wowf 1.60.1.71139. The observed rank and display range are usable for inspection. The talent scope and allocation evidence needed for v0.3.0 remain open. [Source ledger](docs/research/V02_SOURCE_VALIDATION.md)
- Added offline pack preview, local loading, atomic activation, previous-pack selection and character-build diagnostics. Manual character observations retain their original revisions. [Pack guide](docs/GAME_DATA_PACKS.md)
- Documented how to verify shared mechanics, trace derived results, select patch regressions and reserve player sessions for unresolved questions. [Scalable mechanics verification](docs/architecture/MECHANICS_VERIFICATION.md)

### v0.1.0 Desktop Character Builder milestone

- Added the offline Windows profile library and manual editor with create, edit, duplicate and confirmed delete. A sheet records its units, displayed precision, game build and observation conditions.
- Added the independent Rust character schema and transactional SQLite revision store. Conflicting edits retain the open draft, and retrying an identical write returns its original outcome.
- Added native Windows installer generation, artifact checksums and an installed-application smoke test in pull request CI. [Installation and acceptance checklist](docs/DESKTOP_CHARACTER_BUILDER.md)

### v0.0.1 Project Foundation milestone

- Established the Forever Theorycraft product identity, five modules and independent Rust engine direction.
- Recorded the F00 source and licensing research, including engine ancestry, build-specific data, evidence limits, custom stat weights and addon interoperability.
- Proposed the character, engine, optimization, FantasyCraft and Windows desktop contracts and documented the accepted product decisions separately.
- Added the milestone roadmap, implementation governance and eight architecture decision records.
- Clarified which talent data v0.2.0 must supply to the calculator, when FantasyCraft can compare or generate builds, and what live-game evidence qualifies a rotation and encounter for v0.9.0.

This entry tracks foundation documentation. The milestone has no published release or tag from F00.
