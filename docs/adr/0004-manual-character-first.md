# ADR 0004 · Manual character configuration first

**Status** · Accepted product decision.

**Context.** A player can describe an unusual build and read its character sheet before the project has a licensed item catalog or an addon. A displayed total may already include talents and buffs.

**Decision.** Deliver manual character creation and stat entry first. Preserve race, class, level, talents, observation conditions, units and unknowns. Keep observed totals distinct from values calculated from component layers. The model accepts legal combinations across talent trees.

**Consequences.** The initial app is useful offline and can save a partially known character. It must explain when an observation cannot be decomposed for a proposed change. Future item or addon inputs replace identified layers in a new revision. Requiring an armory import or a complete gear loadout would delay the first useful workflow.

[Character data model](../architecture/CHARACTER_DATA_MODEL.md)
