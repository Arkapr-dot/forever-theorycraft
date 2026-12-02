# ADR 0003 · Build-scoped game data and provenance

**Status** · Accepted requirement. Pack schema 1 and its loader are implemented.

**Context.** Game patches can preserve an ID while changing its value. A client coefficient, an announced change and an observed server event answer different questions.

**Decision.** Bind every factual calculation to a Forever build, data identity, formula version and evidence chain. Preserve upstream relationships, conditions, date, uncertainty, limitations and tests. Use explicit estimated, conflicting and unknown states. A missing required fact prevents the affected numerical result.

Verify shared rules over explicit domains and reuse them for eligible parameter values and modifiers. Record derived outcomes with the rule and its applicability evidence. Direct live verification belongs to the captured case. Select representative checks and scope patch retesting through dependencies. [Scalable mechanics verification](../architecture/MECHANICS_VERIFICATION.md)

**Consequences.** Immutable manifests and changed-field invalidation are implemented. V01 profiles retain their observed build and manual sheet values. A single mutable “latest” table would lose replayability. Storage rights may restrict which source bytes can be retained or shipped.

[Data research](../research/GAME_DATA_RESEARCH.md) · [Mechanics provenance](../architecture/MECHANICS_PROVENANCE.md)

[Accepted infrastructure and outstanding v0.9.0 talent evidence](../GAME_DATA_PACKS.md)
