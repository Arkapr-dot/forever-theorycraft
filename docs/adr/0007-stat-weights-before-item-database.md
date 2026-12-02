# ADR 0007 · Custom stat weights before the item database

**Status** · Accepted sequencing under RCR-002. The roadmap places weights at v0.7.0, interoperability at v0.8.0 and GearCraft at v0.14.0. Calculation and export methods remain design proposals.

**Context.** A player can ask how a small stat change affects a personal objective without identifying any individual item. Weights vary with build, target, breakpoints, units and nonlinear interactions.

**Proposal.** Deliver local sensitivities for supported deterministic objectives first. Return raw units, method, step, direction, normalization and assumptions. Add independent addon export adapters next. Rotation-dependent sampled weights use only the builds and encounters supported by v0.6.0 Basic DPS Simulation. Complete-loadout search requires eligible GearCraft data.

**Consequences.** A neutral weight set is useful before item acquisition or BiS search. A near-zero reference, unsupported field or crossed threshold may prevent meaningful export. A full item catalog first would add licensing and data dependencies unrelated to a marginal stat question.

[Stat-weight research](../research/STAT_WEIGHTS_RESEARCH.md) · [Roadmap](../../ROADMAP.md)
