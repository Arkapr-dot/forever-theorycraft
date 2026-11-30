# ADR 0005 · Player intent and numerical authority

**Status** · Accepted division of responsibility. The tool interface is proposed.

**Context.** A player may prioritize an ability, resource or play style that a standard damage ranking misses. Natural language helps express this goal. Reproducing a numerical answer requires concrete inputs and executable rules.

**Decision.** FantasyCraft translates intent, preserves hard constraints, orchestrates approved tools and explains their results. The independent Rust engine supplies all calculated values, comparisons and ranks. Unavailable evidence or unsupported objectives produce a named gap.

**Consequences.** Provider choice can change without changing arithmetic. Every displayed numerical claim links to a stored result or explicitly identified observation. A player can configure objectives and use supported calculations offline. Free-form model estimates and provider-side simulation are outside this architecture.

[AI agent architecture](../architecture/AI_AGENT_ARCHITECTURE.md) · [Objectives](../architecture/OPTIMIZATION_ARCHITECTURE.md)
