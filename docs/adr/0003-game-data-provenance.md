# ADR 0003 · Build-scoped game data and provenance

**Status** · Accepted requirement. Pack format and schema are proposed.

**Context.** Game patches can preserve an ID while changing its value. A client coefficient, an announced change and an observed server event answer different questions.

**Decision.** Bind every factual calculation to a Forever build, data identity, formula version and evidence chain. Preserve upstream relationships, conditions, date, uncertainty, limitations and tests. Use explicit estimated, conflicting and unknown states. A missing required fact prevents the affected numerical result.

**Consequences.** Immutable pack manifests and dependency-based invalidation are proposed. Older profiles retain their original evidence references. A single mutable “latest” table would lose replayability. Storage rights may restrict which source bytes can be retained or shipped.

[Data research](../research/GAME_DATA_RESEARCH.md) · [Mechanics provenance](../architecture/MECHANICS_PROVENANCE.md)
