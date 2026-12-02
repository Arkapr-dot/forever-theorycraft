# Objectives, constraints and optimization

The player defines what a good build does. An objective specifies a metric, units, direction, aggregation window, target population and required evidence. Bind those choices to a character revision, a build-specific pack and an encounter. Keep the objective independent of a standard spec label. The table includes long-term design targets. Healing, shielding, tanking and threat remain in the backlog. Initial optimization uses eligible DPS-first objectives. [Milestone scope](../../ROADMAP.md#approved-dps-first-implementation-strategy)

| Objective | Metric, direction and context | Earliest valid calculation |
| --- | --- | --- |
| DPS | Maximize damage to selected targets divided by measured encounter time. Specify rotation, duration, target count, resets and downtime. | Combat simulation with supported rotation and encounter. |
| Maximum mana | Maximize the mana pool after specified permanent and active modifiers. Record units of mana and buff state. | Verified character stat formula. A sheet observation can be displayed earlier. |
| Critical strike | Maximize eligible melee, ranged, school or selected ability crit chance against the specified target. Report probability or percentage points explicitly. | Stat or ability formula with conversions, target and cap conditions. |
| Shield absorption | Maximize a supported spell's nominal capacity, or separately maximize expected damage actually absorbed over a damage schedule. | Ability scaling for capacity. Combat events for consumed amount, replacement and expiry. |
| Specific ability damage | Maximize expected per-cast damage for a named ID/rank with a stated hit/crit policy, or its sustained contribution. | Verified per-cast rule for the first measure. Combat simulation for the second. |
| Spell-school damage | Aggregate selected school components per cast or over time. Specify split-school attribution and resistances. | Ability calculation for one cast. Simulation for school DPS over a rotation. |
| Creature-type-specific damage | Restrict damage to an identified type such as undead and apply supported predicates, defenses and immunities. | Validated type-aware ability model for one effect. Simulation for sustained performance. |
| Healing throughput | Maximize effective healing per second of incoming damage under a defined ally count, health deficit and overheal policy. Distinguish raw healing. | Ability scaling for raw heal per cast. Combat simulation for contextual HPS. |
| Mana efficiency | Maximize specified effect per mana spent. Record gross cost, refunds and net spend separately. An undefined ratio has no rank. | Cost and effect rules for one cast. Simulation for sustain, regen and time to exhaustion. |
| Survivability | Minimize death probability within a time horizon, or minimize incoming damage per second for a defined damage/healing schedule. These measure different outcomes. | Encounter, health, mitigation, absorbs and uncertainty model. |
| Threat | Maximize threat per second on designated targets, with stance, threat modifiers, transfers and encounter assumptions. | Per-event threat evidence and combat simulation. |
| Multiple objectives | Return the non-dominated set across explicitly oriented metrics. Show trade-offs and confidence. A scalar utility requires player-chosen scales and priorities. | All selected metrics and all hard constraints must be evaluable. |

## Search request and feasibility

The request names the editable variables and legal domain. Hard constraints can fix race/class, level, a weapon category, a required talent rank, an ability, encounter or group composition. At v0.13.0, candidate generation varies only unlocked choices. Check the original hard constraints before scoring, rank only feasible candidates, and verify each returned build against the player's requirements. Keep soft preferences, such as favoring shields, preserving a rotation or valuing mana after a fight, as named penalties, priorities or tie-breakers. Return an infeasible explanation when locked choices contradict the talent graph. List unknown feasibility separately.

For a player who wants to keep a shield and a particular healing talent while doing damage to undead, lock both choices and set the target type. The supported damage metric can be evaluated while the talent remains a hard constraint. A later model for healing could add a second objective. If the type-specific modifier is unknown, report that gap for the damage objective and keep the character editable. Do not relax a hard lock to manufacture a recommendation.

## Algorithms and comparison quality

| Method | Use | What may be claimed |
| --- | --- | --- |
| Exhaustive enumeration | Small legal talent/rank sets or constrained gear slots. Use canonical IDs to avoid equivalent permutations. | Optimal within the fully enumerated, stated domain and the verified objective. Use as an oracle on small cases. |
| Exact pruning | Reject illegal partial trees, unmet slot requirements and dominated equivalent partial states. Branch-and-bound needs an admissible upper bound that includes all possible synergies. | Exact only when the bound is sound. Test pruned versus exhaustive results on small spaces, including negative interactions and thresholds. |
| Heuristic search | Generate multiple diverse starts, including the user's hybrid baseline. Explore local changes or a bounded beam. Reserve evaluations for synergistic moves. | Best found within the stated compute budget and search space. Record seeds, candidates examined and termination reason. A preset is a starting point only. |
| Multi-objective search | Track non-dominated feasible candidates, optionally use epsilon bins with documented units, and compare adjacent choices on fresh runs. | Report a Pareto set and any approximation used. Show uncertainty when ordering candidates is unresolved. |

Use local stat weights to screen candidates only within their stated region. Re-score the shortlisted **complete** builds with the deterministic calculator or, when available, the same simulation revision. Use common random numbers for comparisons, independent held-out seeds to confirm selected winners and a stated stopping plan. Record the budget and range searched. Gear search later adds obtainability, unique-equip, set and weapon constraints. Raid search later adds group capacity, buff overlap, encounter phases and creature types. [Gunba talent search](https://github.com/gunba/wow-forever-sim/blob/8a956cdd4edb51560c02c3a330f93e4b9b2459f7/tools/forever_talents/README.md) · [Modeled gear assumptions](https://github.com/gunba/wow-forever-sim/blob/8a956cdd4edb51560c02c3a330f93e4b9b2459f7/docs/modelled_gear.md) · [Stat-weight limitations](../research/STAT_WEIGHTS_RESEARCH.md)

A result includes constraints and their evidence, the original baseline, alternatives, objective breakdown, immutable run IDs, uncertainty, coverage and reasons for exclusion. FantasyCraft can ask for that result through tools. The engine owns the numbers. [AI design](AI_AGENT_ARCHITECTURE.md)
