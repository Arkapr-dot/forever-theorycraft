# Product roadmap

This is the authoritative milestone order and set of acceptance criteria for Forever Theorycraft. RCR-002 records the Product Owner's approved sequence. Foundation and Character Builder are implemented. The v0.2.0 infrastructure is accepted on the evidence below. **V03-00 is the next planned work and can start with the existing packs, fixtures and research.** The version labels identify development milestones. At the RCR-002 review the desktop package metadata read `0.2.0` and the repository had no release tags or published GitHub releases. [Package metadata](src-tauri/tauri.conf.json) · [Release history](https://github.com/Arkapr-dot/forever-theorycraft/releases)

## Approved DPS-first implementation strategy

Start with manual character inputs and one damage calculation whose terms can be inspected. Melee, ranged, caster and hybrid builds are eligible. Represent all stats, including non-DPS stats, with their units and evidence status. Introduce a formula when its inputs and scope are identified. A character sheet that already includes a racial, talent, gear or buff contribution may supply an observed final stat. Applying the same contribution again would count it twice. Healing, shielding, tanking and threat remain in the long-term backlog. [Product principles](README.md#development-principles) · [Character model](docs/architecture/CHARACTER_DATA_MODEL.md)

A result is **provisional** when it relies on a documented assumption or an externally modeled rule awaiting confirmation. Show the label alongside the value, the applicable Forever build, inputs, formula and source, assumptions, limits and uncertainty. Use estimates only in opt-in exploratory output. A missing required input or unresolved conflict yields a named gap for that metric. Preserve supported independent outputs and keep provisional results out of verified rankings and exports. Software tests can establish reproducibility. A claim of live verification requires an eligible observation for its scope. [Evidence policy](docs/architecture/MECHANICS_PROVENANCE.md)

## Foundation and infrastructure

### v0.0.1 — Project Foundation

- **Scope and dependencies** · Establish the product identity, independent Rust engine direction, rights review, architecture and governance from the approved product brief.
- **Acceptance** · Required research sources, ancestry, licenses, limitations and decision records are traceable. Product commitments and proposed technical choices are identified.
- **Boundary and risk** · Foundation documentation confers no distribution rights over an external engine or its data. [Architecture decisions](docs/adr/)

### v0.1.0 — Character Builder

- **Scope and dependencies** · Deliver an offline Windows character library and manual editor with durable revisions, building on the foundation.
- **Acceptance** · Create, edit, duplicate, reopen and delete a profile. Preserve race, class, level, observed sheet values, units, precision, buff context and unknown values across restart. Handle interrupted or conflicting edits.
- **Boundary and risk** · A manual sheet can contain modifiers whose contributions cannot be isolated. Item lookup and addon profile import belong to later work. [Implemented desktop and validation](docs/DESKTOP_CHARACTER_BUILDER.md)

### v0.2.0 — Game Data Infrastructure

**Accepted.** This milestone owns the versioned data path used by the desktop and independent Rust tools. The acceptance review used the two checked-in Forever packs and the passing checks for the same infrastructure sources now on main. [Acceptance evidence](docs/GAME_DATA_PACKS.md#infrastructure-acceptance-evidence)

| Infrastructure criterion | Verified behavior |
| --- | --- |
| Build identity, provenance and rights | Schema 1 binds stable records and source aliases to the product, build context, manifest and digest. Field-level evidence retains lineage, scope, limitations and permitted use. Unknown and conflicting facts remain visible and distinct from zero. |
| Reproducible ingestion and validation | Normalized inputs regenerate identical bytes. The loader rejects a changed manifest, unsupported schema, duplicate identifier or unresolved join. The reviewed source adapters check input identity and layout. |
| Semantic change detection | A changed field or evidence record invalidates dependent records and fixtures through old and new dependencies. Unrelated records remain replayable. |
| Offline management and compatibility | Preview and activate an eligible pack, retain and reselect the older pack, recover after failed or interrupted activation, and report a profile/pack build mismatch while preserving the original character revision. |
| Limited real data and coverage diagnostics | The regional build-index pack and rights-reviewed character/ability observation pack for wowf 1.60.1.71139 load with matching content digests. Diagnostics identify the uncovered talent scope. Synthetic fixtures exercise the checker and remain ineligible as game evidence. |

The initial character pack has eight records, no base-stat row and **zero real allocation witnesses**. Its contextual Shadow Bolt rank 2 tooltip leaves ownership, base damage and coefficient unresolved. The reader’s 19 spent points do not establish the level budget. These gaps limit the calculations that use them. The six talent cases belong to v0.9.0. [Source ledger](docs/research/V02_SOURCE_VALIDATION.md)

V03-00 and initial engine development can proceed with the existing evidence, without manual game data collection. The optional Research Toolkit is complete as a research utility. Its packaged Lua checks passed and its live-client compatibility remains unverified. [Toolkit validation](https://github.com/Arkapr-dot/forever-theorycraft/actions/runs/46851312421)

## Engine evaluation and damage calculations

### V03-00 — Engine Component Evaluation & Reuse

- **Scope and dependencies** · Use the accepted infrastructure and existing research to evaluate components relevant to the independent Rust engine. This is an evaluation checkpoint before v0.3.0.
- **Acceptance** · For each candidate in the initial calculation scope, record the upstream revision/path, ancestry, Forever applicability, code and data rights, dependencies, tests and maintenance cost. Record a disposition of direct reuse, adaptation, independent implementation or reference only, with the reason. Identify the first stat-engine boundary that can be tested locally.
- **Boundary and risk** · An unclear license precludes copying that component. A port and its parent share evidence. Evaluation can proceed with references, without a complete dataset or a new player observation. [Reuse decision](docs/adr/0002-external-engine-reuse-and-licensing.md) · [Existing engine research](docs/research/ENGINE_RESEARCH.md)

### v0.3.0 — Character Stat Engine

- **Scope and dependencies** · Use V03-00 dispositions, manual revisions and the v0.2.0 pack contract to implement local stat composition. Represent every supported input stat, its unit, source and observation basis. Start with the subset of formulas whose dependencies can be supplied.
- **Acceptance** · CLI and desktop give the same result for a scoped fixture. Trace base and modifier contributions, apply each once and show any discrepancy against a manual sheet. Preserve unknowns. A missing formula affects only its dependent outputs. Exercise both observed-final and calculated-component modes.
- **Boundary and risk** · Missing talent trees or racial models can limit a derived stat. An observed-final stat remains usable with its context. Full talent legality and future modifier engines are separate capabilities.

### v0.4.0 — Ability & Damage Engine

- **Scope and dependencies** · Use ranked ability/effect records and v0.3.0 stats to calculate per-cast damage for an explicitly supported damage ability, school and target.
- **Acceptance** · Trace the rank, base term, coefficient, stat basis, resource cost, units and rounding. Check a scoped cast against independent evidence, a hand calculation and dimensional analysis. Label provisional terms and report the gap for an unsupported rank or effect.
- **Boundary and risk** · A displayed damage range alone cannot establish server scaling. Direct damage and periodic damage require their own applicability evidence. Sustained DPS comes with a timed simulation.

### v0.5.0 — Combat Mechanics Engine

- **Scope and dependencies** · Resolve individual offensive events using v0.3.0 stats and v0.4.0 damage. Introduce the hit, miss, critical strike and mitigation rules needed by the first attack/target scope.
- **Acceptance** · Hand-check representative outcomes and boundaries. Reconcile their probabilities and damage units under the declared rules. Preserve event order, target conditions and unsupported outcomes in the trace.
- **Boundary and risk** · Hidden server ordering and resistance behavior may limit individual events. Advanced triggers and proc interactions belong to v0.11.0.

### v0.6.0 — Basic DPS Simulation

- **Scope and dependencies** · Use v0.5.0 combat events in a local timed encounter with one supported rotation, explicit resources, duration and seed policy.
- **Acceptance** · Replay a seed across worker counts, reconcile costs and individual events, and derive DPS from total damage and elapsed time. Report sample size and uncertainty. Select the first supported rotation/encounter for which a build-identified, rights-cleared combat trace or controlled in-game capture with documented methodology is available. Record the evidence ID, compare the measured events or metrics within predefined tolerances and identify unresolved discrepancies.
- **Boundary and risk** · A reproducible provisional run may be developed earlier. Live validation applies only to the measured scope. If an unmodeled talent, racial or proc materially affects the comparison, narrow the rotation or leave it provisional. [Validation policy](docs/architecture/MECHANICS_PROVENANCE.md#validation-strategy)

### v0.7.0 — Custom Stat Weights

- **Scope and dependencies** · Compute local sensitivities for supported stat or per-ability objectives. Timed DPS weights use the supported v0.6.0 simulation scope.
- **Acceptance** · Export a neutral weight set with its objective, raw units, direction, baseline, step, normalization and method. Check a hand-derived slope, a one-sided cap and an unstable denominator. Use paired sampling and report uncertainty for stochastic weights.
- **Boundary and risk** · Nonlinear interactions and breakpoints restrict where a weight applies. A marginal weight alone cannot rank every loadout. [Weight methods](docs/research/STAT_WEIGHTS_RESEARCH.md)

### v0.8.0 — GearQuest & Pawn Compatibility

- **Scope and dependencies** · Map eligible v0.7.0 weights to version-specific addon stat identifiers, units and formats through independent adapters.
- **Acceptance** · Round-trip an original Pawn fixture. For GearQuest, demonstrate a supported import or document a usable manual mapping with unsupported fields visible. Disclose normalization and mapping loss.
- **Boundary and risk** · Both addons are interoperability targets. Version drift, unavailable import contracts and nonlinear effects limit portability.

## Talent and advanced combat rules

### v0.9.0 — Talent Calculator & Talent Modifiers

- **Scope and dependencies** · Use the v0.2.0 data contract and the stat, damage and combat engines for a named Forever build, class, level and set of trees. Provide a cross-tree editor that saves and reopens legal hybrid allocations. Apply supported talent grants or modifiers once. Unverified numerical effects retain their own gaps.
- **Open data acceptance** · Establish tree and node inventories, rank caps and per-rank costs, prerequisite nodes and required ranks, tier thresholds and which points count, the shared level budget, cross-tree dependencies and applicable exclusions. Cite eligible evidence for every material rule. Build 71139 Affliction/Destruction remains a research candidate.
- **Acceptance of the calculator** · Replay all six game-backed cases below against one immutable pack, identify the deciding rule for each and distinguish illegal from unknown. Trace each supported modifier into a stat or damage result. Retain the allocation, baseline where needed, and evidence for the expected outcome. An invalid case may be derived from an independently established applicable rule. Synthetic cases and client previews alone cannot establish server enforcement. [Evidence and limitations](docs/research/V02_SOURCE_VALIDATION.md#talent-evidence-and-continuation)

| Outstanding allocation case | Expected result to substantiate |
| --- | --- |
| Legal hybrid | Accept a supported allocation spanning both trees. |
| Shared-budget overflow | Reject spending above the character’s shared level budget. |
| Rank-cap overflow | Reject one rank beyond a node’s cap. |
| Missing prerequisite rank | Reject a dependent node when the required predecessor rank is absent. |
| Locked tier | Reject a node when too few qualifying points have been spent in its tree. |
| Fixed-total move between trees | Reject a redistribution that preserves total spend but relocks a retained higher-tier talent. |

### v0.10.0 — Racial & Advanced Class Modifiers

- **Scope and dependencies** · Extend the existing stat, damage and combat rules with scoped racial and class behavior and interactions with the v0.9.0 talent modifiers.
- **Acceptance** · Trace applicability, stacking, order and exclusions. Compare an enabled case with a neighboring control and show that an observed sheet contribution is counted once.
- **Boundary and risk** · A shared spell ID or class name cannot establish a Forever exception. Surface uncovered combinations individually.

### v0.11.0 — Procs & Advanced Combat Mechanics

- **Scope and dependencies** · Extend v0.5.0 events and v0.6.0 simulation with supported triggers, aura interactions, internal cooldowns, stacking and refresh behavior.
- **Acceptance** · Count eligible opportunities, exclusions and outcomes. Replay timing boundaries and a seeded trigger chain. Check rate uncertainty and distinguish sampled behavior from a verified server rule.
- **Boundary and risk** · Censored logs, correlated events and unknown trigger order can limit a rate estimate or proc-dependent DPS claim.

## Player tools and optimization

### v0.12.0 — FantasyCraft AI

- **Scope and dependencies** · An optional provider interprets intent and explains supported local results. Use the existing calculation capabilities, opt-in credentials and an offline objective editor.
- **Acceptance** · Preserve locked choices and validate hard constraints while parsing intent and comparing existing character revisions. Explain values using stored calculation records, assumptions and gaps. Handle offline use and provider failure. Advertise only available tools.
- **Boundary and risk** · Build generation starts at v0.13.0. The independent engine supplies every numerical result. [AI tool contract](docs/architecture/AI_AGENT_ARCHITECTURE.md)

### v0.13.0 — Automatic Build Optimization

- **Scope and dependencies** · Search supported talent and stat choices using v0.9.0 legality, eligible objectives and the player’s soft preferences. Keep the search callable independently of the AI.
- **Acceptance** · Preserve locked choices during generation, enforce hard constraints before ranking and recheck each returned build against the request. Match exhaustive search on a small case and confirm stochastic finalists on held-out runs. Report the budget, termination, uncertainty and whether the search is approximate.
- **Boundary and risk** · Unknown legality or a missing hard-constraint metric removes that candidate from verified rankings. Pruning must preserve legal hybrids.

### v0.14.0 — GearCraft & BiS

- **Scope and dependencies** · Use v0.2.0 ingestion, supported combat/weight models and v0.13.0 search to compare eligible complete loadouts from a rights-reviewed item, enchant and set catalog.
- **Acceptance** · Enforce availability, weapon, slot and unique-equip constraints. Trace a set or proc interaction, replace overlapping manual equipment totals once and qualify a best-in-slot result by domain and search coverage.
- **Boundary and risk** · A catalog entry alone does not establish obtainability. Raid-specific rankings that need group or encounter rules depend on v0.15.0.

### v0.15.0 — RaidCraft

- **Scope and dependencies** · Extend supported encounter evaluation and search to a defined group composition, buff set and encounter. Use v0.14.0 loadouts where relevant.
- **Acceptance** · Reproduce a scoped group result and explain the effect of target type, phase or group buff. Apply stacking and exclusivity once. Report a missing immunity or phase rule before ranking.
- **Boundary and risk** · Keep conclusions within the evidenced encounter and damage-role scope.

## Stable distribution and companion integration

### v1.0.0 — Stable Release

- **Scope and dependencies** · Qualify the declared Windows support matrix, local contracts, migration, packaging, notices and documentation after the planned calculation and player tools.
- **Acceptance** · Restore a backup, migrate an earlier profile, replay a supported result and audit offline operation, rights, unsupported cases and distribution artifacts. A formal release requires a separate publication decision.
- **Boundary and risk** · State exactly which Forever builds and mechanics are supported. Schema migration and platform changes can invalidate prior assumptions.

### v1.1.0 — WoW Companion Addon

- **Scope and dependencies** · Add an optional player-facing snapshot export and local import using the stable desktop contract, supported client fields and reviewed rights.
- **Acceptance** · Preview a supported snapshot, retain the original manual revision, reject unknown formats and import twice without duplicate contributions. Verify build, units and observation context by comparing imported sheet values with a controlled capture.
- **Boundary and risk** · Client APIs change independently of the desktop. Characters remain usable offline. The earlier Research Toolkit serves private evidence review. [Addon decision](docs/adr/0008-future-addon-integration.md)
