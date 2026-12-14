# Working on Forever Theorycraft

A DPS simulator for World of Warcraft Forever: a Rust engine, a CLI and a web app. [ROADMAP.md](ROADMAP.md) sets the milestone order. Speed to a working simulator beats completeness.

## Rules

- One milestone task per branch. Never merge into `main` without approval.
- Keep the engine free of UI code. The CLI and web app call the same engine.
- Game numbers go in data files marked `verified` or `placeholder`, never hard-coded. Use a placeholder rather than stop to ask, and show which placeholders a result used.
- Tests: hand-calculated cases for formulas and one fixed-seed golden test per simulation feature. Run only the tests the change touches.
- Docs: README (what it is), ROADMAP, ARCHITECTURE (one page) and CHANGELOG. Update the one that owns the fact. Skip new design documents.
- Read only the files the task needs. Keep reports short: what changed, how it was tested, what is blocked.
- Keep credentials and personal data out of commits and prompts.
