# Mechanics provenance and validation

A mechanic is a scoped claim, such as which events can trigger a given aura for a particular spell rank and game build. Give each claim a stable ID. Attach evidence to the claim and record which version of the formula consumes it. A result must explain both its number and its coverage gaps.

## Evidence classes and resolution

| Classification | Required evidence | What the classification permits |
| --- | --- | --- |
| Officially documented | Dated Blizzard post or documentation with section, effective patch, product and relevant wording summarized | State the announced behavior within scope. A qualitative note may leave the parameter unknown. |
| Client-derived | Product/build/hotfix, table, layout, row ID, effect index, units, source hash, reader version and field interpretation | Cite the encoded field. Server application, proc sequencing and actual availability need separate support. |
| Live-game verified | Build-identified observation with rights for the intended use, capture date, conditions, measured outcome and reproducible method. Record event IDs for trace-based claims, denominators for rates, and relevant censoring and limits. | Apply the conclusion only under the tested conditions. A single cast can establish an event identity more readily than a probability. |
| External implementation | Repository, exact revision/path, modeled rule, fixture and upstream parents | Compare a candidate rule or run a regression. Matching a port with its parent adds no independent observation. |
| Estimated | Explicit assumption, method, bounds or sensitivity, reason for use and conditions of expiry | Include in opt-in exploratory output, label all affected metrics and keep it out of verified rankings/exports. |
| Conflicting evidence | At least two applicable observations or interpretations with incompatible conclusions and their scopes | Retain both. Report the dispute, withhold the affected definitive value and record a discriminating experiment. |
| Unknown | The required fact has no usable scoped evidence, or existing evidence does not identify the build, rank or unit needed | Return the named missing field and its consequence. Persist an absent value separately from a verified zero. |

Evidence items retain their own classes. Conflict and unknown are also resolution states of a claim. Independent observations can coexist with a client row and a simulator interpretation. There is no global numeric confidence score that turns three copies of a row into three observations.

Evidence class names the origin. A conclusion also records how it was obtained. Reserve **live-game verified** for the measured outcome under its captured conditions. A conclusion **derived from a verified rule** cites that rule, the evidence that the present case falls within its domain, and the inputs used. Its trace can lead to a live observation of another case while preserving the distinction. [Rules for inheritance and reuse](MECHANICS_VERIFICATION.md#what-a-rule-can-inherit)

The implemented schema-1 loader preserves these classes and resolves each field independently. Coverage diagnostics report unknown, conflicting, unverified and unsupported inputs. A known value in a third-party snapshot can describe a reported display without establishing its server-side effect. The full digest includes evidence and rights. Only the scoped fields needed for allocation validity and their admissible evidence can unlock the witness checks. [Implementation and diagnostics](../GAME_DATA_PACKS.md) · [First observation pack](../research/V02_SOURCE_VALIDATION.md)

For a provisional calculation, display its status with the value and carry the applicable Forever build, source, formula, assumptions, uncertainty and limitations through the CLI, desktop and explanations. Exploratory estimates require opt-in. A missing required fact leaves its metric unavailable. Verified rankings and exports use only results whose required evidence is supported.

## Record and result contract

| Record | Minimum contents |
| --- | --- |
| Evidence | Evidence ID and class, source URL/path, revision or content digest, source family, parent evidence IDs, method, game variant/build/hotfix, date captured and date verified, units, applicability, rights and limitations. For logs retain minimal permitted event references, controls, eligible trials and outcomes. |
| Mechanic version | Claim ID, expression or rule implementation version, input/output units, parent rule, parameter sources, conditional predicates, modifiers and exceptions, supporting/contradicting evidence, assumptions, decision/reviewer, uncertainty model, test IDs and unsupported contexts. Preserve superseded versions. |
| Result | Metric ID, value or unavailable reason, unit/direction, observed/calculated/modeled status, character revision, scenario and pack hashes, engine/calculation version, contributing claims, coverage gaps, seed policy/sample size where applicable and links to evidence. For a derived conclusion include the rule version, matched conditions, applied exceptions and input evidence. |

For example, WoWSims' Shadow Oil record reports a minimum gap despite a missing client cooldown field. It includes opportunities and outcomes but omits the game build. Register the log study and client-field observation separately. The report can motivate a same-build timing experiment. It cannot by itself populate a verified cooldown for the current pack. The Fresh Thunder Clap record explicitly identifies a different ruleset. [Shadow Oil](https://github.com/wowsims/forever/blob/933a712647a31ac12184a430ad664a904ec385f6/docs/evidence/EV-0016-shadow-oil-internal-cooldown.md) · [Thunder Clap](https://github.com/wowsims/forever/blob/933a712647a31ac12184a430ad664a904ec385f6/docs/evidence/EV-0055-thunder-clap-rolls-spell-hit-crit.md)

## Validation strategy

Group cases by the calculation path they exercise. Use automated checks for representative members, boundaries and exceptions. Spend player time where competing explanations predict measurably different outcomes. [Case selection](MECHANICS_VERIFICATION.md#which-cases-to-run) · [Research character selection](MECHANICS_VERIFICATION.md#spend-player-time-on-the-remaining-question)

Select the first supported v0.6.0 Basic DPS Simulation rotation and encounter for which matching live-game evidence is available. Event development and provisional replay can proceed with declared inputs before a scope qualifies. Either a rights-cleared combat trace for the identified build or a controlled in-game experimental capture can qualify. For an experiment, document the build, rotation, target, controls, procedure and measured outcomes so the comparison can be reproduced. For either source, record permission for its intended use and which events or metrics it can resolve. If the build is unknown or the observations cannot distinguish the claimed behavior, keep the claim unverified and narrow or defer the simulation scope.

| Layer | Test and acceptance evidence |
| --- | --- |
| Unit | Hand-derived fixtures for unit conversion, rank resolution, direct/periodic scaling, order of modifiers, resource caps and rounding. Cover invalid input, zero and missing data independently. Keep fixture author, formula version and build alongside expected results. |
| Regression | Pin independently authored inputs to a pack/revision. Store output plus trace for a supported case and refusal reason for an unsupported one. A changed result identifies the triggering evidence change. Keep earlier fixtures reproducible. |
| Property-based | Generate valid and invalid talent allocations, mixed observation/component modes, event orders and resource transactions. Check point budgets, deterministic tie ordering, unique contribution application, resource conservation with explicit waste, and nonnegative shield remainder. Restrict monotonicity tests to domains where a proven rule guarantees it. |
| Cross-engine | Map the same rank, talents, stats/units, buffs, target, duration, rotation and metrics. Reconcile omitted defaults. Record upstream commit, client build, family and fixture rights. Compare intermediate traces before aggregates. Treat differences as hypotheses and record non-comparable cases. External tools are development-only. |
| Live-game comparison | For a combat trace, match casts, aura applications/removals, ticks and damage/heal/absorb events by spell ID and pseudonymous actor/target. Exclude partial pulls, identify misses and overheal, and count eligible opportunities. For a controlled experiment, vary one candidate cause while holding other relevant conditions constant, including ranks, stats, target and buffs. Compare like outcomes and preserve independent trials for confirmation. |

Compare integer IDs, counts and specified event order exactly. For floating-point quantities define per-metric tolerances before viewing the comparison, using an absolute floor plus a relative term scaled to the magnitudes. Set the floor from unit precision, rounding and accumulated error. A relative-only threshold fails near zero. Validate display rounding separately from internal values. A stochastic difference needs a sampling interval as well as a numerical tolerance.

Pin PRNG algorithm/version and master seed. Assign randomness by stable iteration identity and use deterministic reduction. Use same-seed pairs when comparing scenarios, repeat across independent seeds and report confidence level, sample count and effective sampling unit. Cluster correlated combat events by fight or player where appropriate. Document selection bias, measurement error and sensitivity separately from Monte Carlo error. A narrow simulation interval says little about an incorrect game rule. [Seeded replay example](https://github.com/Ltz-lab/forever-engine/blob/2b9a52954044456861edb12eb584e296fd44e40b/tests/determinism.rs) · [Paired-weight example](https://github.com/wowsims/forever/blob/933a712647a31ac12184a430ad664a904ec385f6/sim/core/statweight.go)

## Patch and failure policy

A changed build, hotfix, layout, source license or formula marks dependent evidence and cached results for re-evaluation. Distinguish a stale observation from a disproven rule. Preserve the last reproducible record with its original status and date. For a multi-metric request, return supported metrics individually and explicit gaps for the rest. Withhold an optimization ranking that depends on an unavailable metric or an unevaluable hard constraint. [Data pipeline](../research/GAME_DATA_RESEARCH.md) · [Optimization](OPTIMIZATION_ARCHITECTURE.md)

Use the changed facts and rule domains to select regression cases. A dated server-side discrepancy can reopen a claim on the same client build. [Patch and hotfix procedure](MECHANICS_VERIFICATION.md#patch-changes-and-server-only-hotfixes)
