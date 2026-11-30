# ADR 0001 · Independent Rust engine

**Status** · Accepted product decision.

**Context.** Players need reproducible answers for individual abilities, defensive goals and unconventional builds on a specific Forever build. External engines have different input assumptions and partial coverage. Their agreement can reflect common code.

**Decision.** Forever Theorycraft owns a modular, data-driven Rust library for every shipped calculation. The desktop and an independent CLI call it locally. There is no runtime dependency on an external simulator, remote simulation service, AI provider or desktop framework. The CLI and library boundaries are proposed implementation details.

**Consequences.** Each capability needs evidence, tests and an explicit unsupported path before it can produce a result. This costs development time and gives the project control over scope, reproducibility and maintenance. A bundled external CLI, remote fallback and direct whole-engine embedding were considered and do not meet the independence requirement.

[Engine research](../research/ENGINE_RESEARCH.md) · [Workspace design](../architecture/ENGINE_ARCHITECTURE.md)
