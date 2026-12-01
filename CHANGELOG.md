# Changelog

## Unreleased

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
