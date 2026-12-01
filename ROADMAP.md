# Product roadmap

The milestone sequence is ordered by capability and dependency. Accuracy, maintainability, transparency and engine independence take precedence over speed. A partially supported objective must identify its scope. The F00 documentation PR targets the **v0.0.1 Project Foundation** milestone and creates no release.

## Approved DPS-first implementation strategy

Prioritize damage-dealing builds, including melee, ranged, caster and unconventional hybrids. Select the first ability and character scope by the quality of the available evidence. Start with build-specific talent legality, offensive stats, ability ranks, damage scaling and resource costs that affect that ability. A class can contribute useful talent evidence in any role. The optional Research Toolkit supplies manual observations for this work. [Toolkit and first capture](docs/RESEARCH_TOOLKIT.md)

Implement per-ability damage and deterministic stat sensitivities as their dependencies become available. Sustained damage per second requires a verified rotation, elapsed time, encounter and live validation at v0.9.0. A tooltip range alone cannot establish DPS. Healing throughput, shield absorption, tanking, survivability and threat remain later objectives. Keep the milestone order and the evidence gates for talent allocation and combat simulation. [Mechanics verification](docs/architecture/MECHANICS_VERIFICATION.md)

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

The Windows installer, verification steps and manual acceptance checklist are in the [Character Builder guide](docs/DESKTOP_CHARACTER_BUILDER.md).

### v0.2.0 – Game Data & Provenance

Anchor facts to a build. Name the initial race, class, level and talent trees in the pack manifest. Include the trees needed for the first supported hybrid allocations.

- **Deliverables** · First narrow, rights-reviewed pack with manifest, source ledger, versioned loader, validation and semantic diff.
- **Dependencies** · v0.1.0 profile identifiers and a lawful source path.
- **Acceptance criteria** · For the declared scope, verify talent nodes, available ranks and point costs, prerequisite nodes and required ranks, tier unlock requirements, level-based point budgets and all dependencies needed to validate cross-tree allocations. Supply a legal hybrid allocation and invalid variants with expected outcomes traced to those records. Reproduce the same pack digest, reject a bad layout or unresolved join, and show that a changed field invalidates its dependents while the previous pack remains usable.
- **Exclusions** · Full game database or unlicensed redistribution.
- **Technical risk** · Hotfix drift, schema mismatch and inaccessible build-specific sources.

**Implementation status** · The data foundation, offline pack management and a narrow observed character and ability pack are implemented. The first hybrid talent scope and its six evidence-backed allocation cases remain blocked. v0.2.0 acceptance and the v0.3.0 data prerequisite remain open. [Evidence and continuation conditions](docs/research/V02_SOURCE_VALIDATION.md#talent-evidence-and-continuation)

### v0.3.0 – Talent Calculator

Preserve legal, unconventional allocations. Work within one verified talent-tree version, including cross-tree allocations.

- **Deliverables** · A talent calculator and cross-tree allocation UI for the trees covered by the verified pack.
- **Dependencies** · v0.1.0 profiles and the v0.2.0 talent pack and allocation fixtures for the same build, class and level.
- **Acceptance criteria** · Save and replay the legal hybrid fixture. Reject variants that exceed the shared point budget or rank cap, miss a prerequisite rank, or spend too few points in the required tree to unlock a tier. Identify the failed rule and surface unmodeled talent effects separately.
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
- **Acceptance criteria** · Preserve locked build choices during intent parsing and validate hard constraints. Compare existing character revisions against the same constraints and identify any violation or unknown. Explain supported results from engine records using only the tools available at v0.8.0. Show missing capabilities and recover from a failed API call.
- **Exclusions** · AI-calculated numbers, sustained simulation metrics, candidate generation and build-search tools.
- **Technical risk** · Untrusted text, ambiguous intent and data leakage.

### v0.9.0 – Combat Simulation Engine

Evaluate time-dependent objectives. Select the first supported rotation and encounter based on the availability of eligible live-game evidence for that combination.

- **Deliverables** · Independent local event queue, seeded RNG, resources, auras/procs, one scoped encounter and rotation, per-event trace, sampled weights.
- **Dependencies** · v0.2.0 provenance, v0.4.0–v0.6.0 verified rules, and either a build-identified, rights-cleared combat trace or a controlled in-game experimental capture with documented methodology for the same build and scope.
- **Acceptance criteria** · Replay the same seeded run across worker counts and reconcile costs and outcomes. Demonstrate that the selected rotation and encounter reproduce the measured events or metrics within predefined tolerances under the capture conditions. Record the evidence ID, statistical uncertainty, unresolved discrepancies and unsupported events. Limit live-game verification claims to the outcomes supported by that comparison.
- **Exclusions** · External runtime engines and all-class/raid completeness.
- **Technical risk** · Equal-time ordering, hidden procs, correlated samples and model drift.

### v0.10.0 – Automatic Build Optimization

Search the player's legal space. Vary only eligible, unlocked choices and show the quality of the search.

- **Deliverables** · Talent and stat allocation search, hard locks, soft preferences, Pareto alternatives and bounded search records.
- **Dependencies** · v0.3.0 legality, supported objectives and v0.9.0 for combat goals.
- **Acceptance criteria** · Generate candidates with locked choices fixed. Enforce hard constraints throughout search and ranking, and verify each returned build against the player's original requirements. Match an exhaustive small-case oracle and verify finalists on held-out runs when stochastic. Record budgets and approximate status.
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

The first v0.1.0 implementation exercises offline create → save → reopen for one manually entered character, preserving each stat's observed-final basis, unit, buff context and unknown values. The [manual acceptance checklist](docs/DESKTOP_CHARACTER_BUILDER.md#first-manual-smoke-test) exercises this boundary before game-data work begins.
