## What changed

<!-- One milestone task per PR. Say which formula, table or screen changed. -->

## How it was tested

<!-- Hand-calculated cases, the golden that moved (and why), e2e scripts run. -->

## Values and sources

<!-- Every non-verified value this PR adds or touches: status (sourced / conflict / placeholder) and the link in data/SOURCES.md. -->

## Checks

- [ ] `cargo test -p forever-engine --release --no-fail-fast`
- [ ] `cargo fmt --all --check`
- [ ] `cargo run -p forever-data -- check`
- [ ] `cd web && npm run typecheck && npm run build`
- [ ] CHANGELOG entry under `## Unreleased` (at most three sentences)
- [ ] `formula-verifier` run, if a formula changed
