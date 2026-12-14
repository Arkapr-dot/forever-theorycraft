@AGENTS.md

## Claude Code

- Default model Opus at medium effort; raise effort for formula, simulation or architecture work. Use Sonnet for UI, documentation and CI fixes.
- Run targeted tests, for example `cargo test -p forever-engine --test damage` or `npm run typecheck`, never the whole workspace by default.
- Before a PR that adds or changes a numerical rule, ask the `formula-verifier` agent to check it independently.
- Use `/clear` between unrelated tasks and plan mode for changes that span crates and the desktop UI.
