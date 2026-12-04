# Independent Rust engine

The accepted architecture is one locally executable, data-driven engine. The workspace implements the manual character document in `crates/forever-engine` and the schema-1 pack contract and data CLI in `crates/forever-data`. The SQLite adapter and Tauri host depend inward on the Rust contracts. The table includes proposed calculation modules and a future calculation CLI. Introduce each when its first supported rule needs it.

| Workspace boundary | Responsibilities | Dependencies |
| --- | --- | --- |
| `crates/forever-data` | Game/build identifiers, immutable typed data pack, evidence records, units and manifest validation | Rust libraries selected for local parsing and validation. No UI, AI client or remote service. |
| `crates/forever-engine` | Character, stat, talent, ability, resource, aura, encounter and event models. Objective evaluation, weights, search and result construction. | `forever-data`. Accept validated in-memory data and explicit inputs. |
| `crates/forever-cli` (proposed) | Read local profile/scenario documents, validate, calculate or replay, print structured diagnostics and results | The same data and engine crates as the desktop. Version the request and result formats. |
| Desktop host and maintainer tools | The host adapts IPC, persistence and cancellation. The existing data CLI prepares and validates eligible packs offline. | Depend inward on the data/engine APIs. Desktop, SQLite, OpenAI and external simulators have no place in the engine dependency graph. |

Cargo workspaces support shared package membership, lockfile and build configuration while preserving separate dependency graphs. Use modules inside the engine until separate consumers or dependencies justify another crate. No service deployment is needed for a calculation. [Cargo workspace reference](https://github.com/rust-lang/cargo/blob/dbaabd2d3c045323c87087dcb31f05bdef67aaad/doc/book/src/reference/workspaces.md)

## Module contracts

| Module | Input and output |
| --- | --- |
| Character and stats | Freeze identity, manual observation mode and contribution layers. Evaluate a dependency graph of stats with units, order and trace. Return observed and calculated values with distinct origins. |
| Talents | Resolve stable tree, node and rank IDs from the build-specific pack. Check rank caps and costs, prerequisite ranks, tier investment in each tree, the shared budget at the character's level and applicable exclusions across trees. Return grants for a legal allocation, the failed rule for an illegal allocation, or a coverage gap for a missing rule. A spec label is descriptive. |
| Abilities and resources | Resolve the learned rank, effect, coefficient basis, school and target. Apply a versioned scaling expression with sourced conditional terms. Track resource capacity, spend, gain, regeneration, waste and time of application. |
| Auras and triggers | Keep distinct instances by source, effect and target. Define stack, refresh, expiry, exclusivity, triggering event, eligibility and internal cooldown in a versioned rule. Bound trigger chains and explain suppressed effects. |
| Encounters and combat | Describe targets, creature types, resistances, immunities, incoming attacks, phases, durations and movement. Schedule casts, ticks, damage and resource events for the supported DPS scope. Healing, shielding, tanking and threat remain in the long-term backlog. |
| Objectives and stat weights | Consume a typed snapshot or an event-series result. Return a unit, direction, support state and contributing values. Compute local analytical or numerical sensitivities at the same snapshot. |
| Search | Generate legal talent allocations, later eligible gear and raid assignments. Apply hard constraints before scoring, then evaluate with the same objective interface. Record explored candidates, budget and termination. |
| Results | Bind scenario, data pack, engine revision, formula/evidence IDs, limitations and optional random sample metadata. Output immutable metric records and structured reasons for unavailable metrics. |

Prefer versioned rows for ranks, multipliers, costs and applicability. Use small, typed Rust implementations for behaviors that need event state. Bind each implementation to a formula version and evidence IDs. An unsupported effect kind carries its ID to the caller. Game data cannot supply executable scripts.

## Execution and replay

The caller supplies profile revision, pack hash, requested metrics, observation context and scenario assumptions. For a deterministic sheet or ability request, validate the relevant dependency closure and evaluate once. For a stochastic request, also require iteration count, seed and algorithm version. Distinguish malformed input, a missing fact, a conflicting rule, an unsupported capability and a cancelled job. An unavailable result has no numerical payload.

The v0.5.0 combat rules resolve individual offensive events. The v0.6.0 Basic DPS Simulation queue needs stable ordering by time, explicit phase/priority and monotonic insertion sequence. Advanced proc chains enter at v0.11.0. A cancelled event has an identity. Represent simulation time in integral ticks with a documented conversion. Keep the ordering decision separate from evidence that the game applies two effects in that order. A materially unresolved tie blocks the affected metric. Ltz-lab's queue and cancellation tests are comparison material. [Scheduler](https://github.com/Ltz-lab/forever-engine/blob/2b9a52954044456861edb12eb584e296fd44e40b/src/core/queue.rs) · [Determinism cases](https://github.com/Ltz-lab/forever-engine/blob/2b9a52954044456861edb12eb584e296fd44e40b/tests/determinism.rs)

Derive an iteration stream from the master seed and iteration index, independently of worker count. Use deterministic reduction order. Record floating-point mode, seeds, formula versions and elapsed-time exclusions in replay metadata. Permit bounded parallel jobs, cancellation at iteration boundaries and progress events without publishing a partial result as complete. Preserve the original revision when a character changes while a job is running.

The headless `forever-calc` CLI uses the engine's versioned calculation request and response. Its first statistic exposes the V03-01 resolver and V03-00 formula. The same entry point now resolves scoped base records and ordered, field-evidenced composition steps. A missing dependency affects only its consumers. The CLI can compare each result with the original sheet revision. [Composition contract](../STAT_COMPOSITION.md) A later replay command can compare recorded outputs under the documented tolerances. [Calculation contract and example](../STAT_CALCULATIONS.md) · [Validation specification](MECHANICS_PROVENANCE.md)

### Stat input resolution

V03-01 borrows a saved revision ID and its character document together with a `ValidatedPack`. The caller supplies any separately captured full build context for that revision. Schema-1 profiles store the observed version string, so the resolver also checks this string and reports a gap when full context or a hotfix identity is missing. Build, region, locale and hotfix must agree with the pack. Persistence stays with the caller.

The resolver selects one rule by stat pair and exact race, class and level. Missing, unresolved and overlapping rules produce gaps. The V03-00 formula reads the observed final Intellect once. Its trace carries the formula version, exact coefficient, observed input, and evidence status. The result also identifies the saved revision, pack digest and field-level rule claims. Manual sheet readings keep the overall result provisional even when rule evidence is verified.

The original synthetic level-1 Gnome Mage fixture resolves `17.00` observed Intellect at `5/2` basis points per point, yielding `85/2` basis points (0.425 percentage points) with synthetic support. For Gigglex Manaflex, the observed Intellect and capture conditions, full applicable Forever build context, and scoped conversion coefficient still need evidence. [Fixture](../../crates/forever-engine/tests/stat_inputs.rs) · [Reference data requirements](../research/V03_COMPONENT_EVALUATION.md)
