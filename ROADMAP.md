# Product roadmap

The milestone sequence is ordered by capability and dependency. Accuracy, maintainability, transparency and engine independence take precedence over speed. A partially supported objective must identify its scope. The F00 documentation PR targets the **v0.0.1 Project Foundation** milestone and creates no release.

## Foundation and deterministic calculations

### v0.0.1 – Project Foundation

Establish how the project is built. Cover sources, provenance, architecture, governance and the development sequence.

- **Deliverables** · Approved product identity, research and rights register, architecture, ADRs, governance and this roadmap.
- **Dependencies** · Accepted product README and F00 decisions.
- **Acceptance criteria** · Named sources have pinned evidence and limitations. All required documents link to their owners and distinguish accepted decisions from proposals.
- **Exclusions** · Application, dependency installation, product license and release.
- **Technical risk** · Treating upstream parity or access as proof of a mechanic or a reuse grant.

### v0.1.0 – Desktop Character Builder

Give a player a durable profile. Start with manual identity and stat entry on Windows.

- **Deliverables** · Windows shell, local profile CRUD, manual race/class/level/stats and observation context, profile revisions and local storage.
- **Dependencies** · v0.0.1, desktop stack feasibility.
- **Acceptance criteria** · Create, edit and reopen a manual profile offline after restart. Preserve unknown values, units and observation conditions. Recover cleanly from an interrupted save.
- **Exclusions** · Item lookup, addon import, simulated results and inferred coefficients.
- **Technical risk** · Ambiguous manual totals, data loss and WebView2 availability.

### v0.2.0 – Game Data & Provenance

Anchor facts to a build. Limit the first pack to one documented race/class/level slice and a small set of joined facts.

- **Deliverables** · First narrow, rights-reviewed pack with manifest, source ledger, versioned loader, validation and semantic diff.
- **Dependencies** · v0.1.0 profile identifiers and a lawful source path.
- **Acceptance criteria** · Reproduce the same pack digest, reject a bad layout or unresolved join, and demonstrate a changed field invalidating its dependents while the previous pack remains usable.
- **Exclusions** · Full game database or unlicensed redistribution.
- **Technical risk** · Hotfix drift, schema mismatch and inaccessible build-specific sources.

### v0.3.0 – Talent Calculator

Preserve legal, unconventional allocations. Work within one verified talent-tree version, including cross-tree allocations.

- **Deliverables** · One supported build's versioned tree, rank/prerequisite validation and cross-tree allocation UI.
- **Dependencies** · v0.2.0 talent facts and v0.1.0 profiles.
- **Acceptance criteria** · Save and replay a legal hybrid allocation. Reject overspend, rank overflow and unmet prerequisites with reasons. Surface unmodeled talent effects.
- **Exclusions** · Automatic talent search and numerical effects without evidence.
- **Technical risk** · Mistaking shared IDs or historical trees for current talent behavior.

### v0.4.0 – Character Stat Engine

Explain displayed stats. Compose a supported subset of stats from explicit sources and preserve accompanying sheet observations.

- **Deliverables** · Independent Rust calculation and CLI, base and contribution layers, resource capacities and a stat trace.
- **Dependencies** · v0.2.0 verified facts, v0.3.0 grants and manual profile modes.
- **Acceptance criteria** · CLI and desktop agree on a scoped fixture. Demonstrate buff inclusion exactly once and a visible discrepancy between observed and calculated values.
- **Exclusions** · Combat rotations and general gear scoring.
- **Technical risk** · Rounding, order of modifiers and double-counting a sheet total.

### v0.5.0 – Ability Scaling Engine

Explain one cast or effect. Start with a named ability, rank and target under a documented set of conditions.

- **Deliverables** · Rank-specific direct, periodic, heal or shield formulas as supported, cost and school/target conditions.
- **Dependencies** · v0.4.0 stats, v0.2.0 effect evidence.
- **Acceptance criteria** · Verify a scoped ability against independent evidence and dimensional checks. Trace every term and return a named gap for an unsupported rank or target.
- **Exclusions** · Sustained DPS/HPS, raid throughput and invented fallback ranks.
- **Technical risk** · Hidden server coefficients, snapshot timing and downranking.

### v0.6.0 – Custom Stat Weights

Quantify local stat trade-offs. Measure local changes to deterministic objectives before introducing sampled runs.

- **Deliverables** · Analytical and finite-difference weights for supported deterministic objectives, normalization, direction and uncertainty/precision metadata.
- **Dependencies** · v0.4.0/v0.5.0 evaluators as relevant.
- **Acceptance criteria** · Check a hand-derived slope, a one-sided cap case and an unstable reference denominator. Export neutral, contextual results.
- **Exclusions** · Simulation-derived weights and blanket BiS rankings.
- **Technical risk** · Breakpoints, mixed units and misleading linear approximations.

## Interoperability, advice and simulation

### v0.7.0 – GearQuest & Pawn Compatibility

Make supported weights portable. Cover only addon versions, fields and units that have an evidenced interchange path.

- **Deliverables** · Independent, versioned mapping and export adapter. Pawn scale text and documented GearQuest field/contract findings.
- **Dependencies** · v0.6.0 weights, addon-specific rights and interchange evidence.
- **Acceptance criteria** · Round-trip original fixtures for verified fields in a supported Pawn version. For GearQuest demonstrate a supported native import or ship an explicitly labeled manual mapping with unmapped fields and gaps.
- **Exclusions** · Copying addon code, modifying addon files and representing nonlinear effects as a scale.
- **Technical risk** · Flavor-specific identifiers, incompatible units, absent public importer.

### v0.8.0 – FantasyCraft AI

Turn a player's intent into an inspectable request. Use the metrics already available to translate a player goal and explain a comparison.

- **Deliverables** · Opt-in provider adapter, constrained tool calls, results-linked explanation and ordinary offline objective editor.
- **Dependencies** · v0.4.0–v0.7.0 supported calculations, desktop credential handling.
- **Acceptance criteria** · Preserve a required hybrid talent. Render numerical claims from engine results, show missing capabilities and recover from a failed API call.
- **Exclusions** · AI-calculated numbers, sustained simulation metrics and automatic optimal-build claims.
- **Technical risk** · Untrusted text, ambiguous intent and data leakage.

### v0.9.0 – Combat Simulation Engine

Evaluate time-dependent objectives. Start with a fully specified rotation and encounter, then widen measured coverage.

- **Deliverables** · Independent local event queue, seeded RNG, resources, auras/procs, one scoped encounter and rotation, per-event trace, sampled weights.
- **Dependencies** · v0.2.0 provenance and v0.4.0–v0.6.0 verified rules.
- **Acceptance criteria** · Replay the same seeded run independent of worker count, reconcile costs and outcomes, compare an eligible live trace and report statistical uncertainty plus unsupported events.
- **Exclusions** · External runtime engines and all-class/raid completeness.
- **Technical risk** · Equal-time ordering, hidden procs, correlated samples and model drift.

### v0.10.0 – Automatic Build Optimization

Search the player's legal space. Vary only eligible, unlocked choices and show the quality of the search.

- **Deliverables** · Talent and stat allocation search, hard locks, soft preferences, Pareto alternatives and bounded search records.
- **Dependencies** · v0.3.0 legality, supported objectives and v0.9.0 for combat goals.
- **Acceptance criteria** · Match an exhaustive small-case oracle, preserve every hard lock and verify finalists on held-out runs when stochastic. Record budgets and approximate status.
- **Exclusions** · Global optimality claims for heuristic runs and full item-catalog search.
- **Technical risk** · Unsound pruning, overfitting seeds and missing hybrid interactions.

### v0.11.0 – RaidCraft

Model encounter and group context. Model one supported group and encounter before generalizing raid composition.

- **Deliverables** · Data-backed creature types, phases, group composition, stacking and encounter-specific objectives.
- **Dependencies** · v0.9.0 combat, v0.10.0 search, verified encounter data.
- **Acceptance criteria** · Reproduce a scoped encounter and explain how a target type or group buff changes a result. A missing immunity or phase rule blocks the affected ranking.
- **Exclusions** · Universal boss coverage and undocumented mechanics.
- **Technical risk** · Sparse observations, overlapping raid effects and target classification.

### v0.12.0 – GearCraft & BiS

Compare attainable equipment. Search available loadouts under acquisition, equip and set constraints.

- **Deliverables** · Licensed, versioned item/enchants/sets catalog, availability constraints, full-loadout evaluation and bounded BiS search.
- **Dependencies** · v0.2.0 ingestion, v0.9.0/v0.10.0 evaluation/search, v0.11.0 for raid-specific rankings.
- **Acceptance criteria** · Enforce slot and availability rules, exercise a set/proc interaction, replace manual equipment totals without duplication and qualify every “best” claim by domain.
- **Exclusions** · Unlicensed catalogs and hypothetical loot presented as obtainable.
- **Technical risk** · Redistribution rights, combinatorial search and nonlinear effects.

### v1.0.0 – Stable Release

Establish a dependable Windows product. Qualify the declared feature and build matrix for stable distribution.

- **Deliverables** · Stable profile/result contracts, supported-build matrix, migrations, packaging/recovery and user documentation.
- **Dependencies** · Prior milestones within the declared support matrix and a distribution review.
- **Acceptance criteria** · Restore a backup, migrate an earlier profile, replay a supported result, demonstrate offline operation and audit notices, unsupported cases and release artifacts.
- **Exclusions** · All future patches or every theoretical build.
- **Technical risk** · Migration loss, platform regressions and stale data.

### v1.1.0 – WoW Companion Addon

Reduce manual entry. Move selected character observations from a supported game client to the desktop on request.

- **Deliverables** · Optional read-only character export and versioned desktop import with preview and deduplication.
- **Dependencies** · Stable v1.0.0 contract, addon policy/rights review and actual client fields.
- **Acceptance criteria** · Import a supported fixture twice without double-counting. Preserve the manual profile, reject unknown versions and compare imported sheet values to a controlled capture.
- **Exclusions** · Mandatory addon, gameplay automation and silent uploads.
- **Technical risk** · API churn, missing fields and incompatible sheet contexts.

## Research-supported refinements to the baseline

- **Keep weight milestones in place and split calculation methods by prerequisite.** Static slopes can ship at v0.6.0. Rotation-dependent weights require v0.9.0 event semantics and paired sampling. [Weight research](docs/research/STAT_WEIGHTS_RESEARCH.md)
- **Qualify compatibility by target version.** Pawn has a discoverable import grammar. GearQuest's inspected repository exposes generated weights and scoring logic. Track a native GearQuest importer as unresolved until independently demonstrated. [Interoperability findings](docs/research/STAT_WEIGHTS_RESEARCH.md#independent-export-adapter)
- **Use a narrow evidence-backed slice at each engine milestone.** Change one build, one rule and one affected output in a patch exercise before expanding class coverage. Compare related engines as a shared source family. [Engine research](docs/research/ENGINE_RESEARCH.md) · [Evidence model](docs/architecture/MECHANICS_PROVENANCE.md)

For the **first v0.1.0 implementation task**, build an offline create → save → reopen flow for one manually entered character. Persist a stat's unit, observed/computed mode and buff context, including an unknown field. This tests the highest-impact input and persistence contracts without requiring an item catalog or a simulator.
