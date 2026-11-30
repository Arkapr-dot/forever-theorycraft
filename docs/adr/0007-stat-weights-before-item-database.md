# ADR 0007 · Custom stat weights before the item database

**Status** · Proposed sequencing within the accepted manual-first product scope.

**Context.** A player can ask how a small stat change affects a personal objective without identifying any individual item. Weights vary with build, target, breakpoints, units and nonlinear interactions.

**Proposal.** Deliver local sensitivities for supported deterministic objectives first. Return raw units, method, step, direction, normalization and assumptions. Add independent addon export adapters next. Defer rotation-dependent sampled weights until the combat engine exists and complete-loadout search until GearCraft has eligible data.

**Consequences.** A neutral weight set is useful before item acquisition or BiS search. A near-zero reference, unsupported field or crossed threshold may prevent meaningful export. A full item catalog first would add licensing and data dependencies unrelated to a marginal stat question.

[Stat-weight research](../research/STAT_WEIGHTS_RESEARCH.md) · [Roadmap](../../ROADMAP.md)
