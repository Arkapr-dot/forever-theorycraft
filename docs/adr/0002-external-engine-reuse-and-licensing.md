# ADR 0002 · External engine reuse and licensing

**Status** · Accepted boundary. Individual reuse decisions remain open.

**Context.** The inspected sources combine MIT, GPL, AGPL, Creative Commons and reserved-rights material. Engine code, definitions, client assets and observed data can have different owners within one repository.

**Decision.** Use public engines for implementation research and development-only validation. Consider an isolated reusable component after mapping its precise revision, path, ancestry, license, notices, distribution obligations and tests. Prefer an independent implementation when a rule needs our own evidence or the reuse boundary is unclear. Pawn and GearQuest are interoperability targets only.

**Consequences.** Review the Ltz-lab RNG as a possible isolated component. Retain separate reviews for data and fixtures. Shared Go ancestry reduces the independence of comparisons. A public repository or a separate executable does not supply a blanket reuse grant. F00 selects no license for Forever Theorycraft.

[License register](../research/LICENSING_RESEARCH.md) · [Component analysis](../research/ENGINE_RESEARCH.md)
