# ADR 0008 · Optional companion addon after the stable desktop

**Status** · Accepted deferral of addon integration. The v1.1.0 interchange and schedule are proposed.

**Context.** Addon APIs and game builds change independently of the desktop. Imported gear and sheet values may describe the same bonuses in different forms. Characters must remain usable without a game client.

**Decision.** Keep the initial product independent of an addon. The proposed companion later emits a versioned, user-selected character snapshot. The desktop validates its build, units, source layers and omissions, previews changes and creates a new revision on acceptance.

The v0.2.0 Research Toolkit is a separate, optional maintainer instrument. A player manually saves observations for private evidence review. Pack publication still goes through source, rights and applicability review. The desktop import contract belongs to the later companion milestone. [Research Toolkit](../RESEARCH_TOOLKIT.md)

**Consequences.** Retries are idempotent, manual observations remain traceable and unknown export versions fail explicitly. Document which fields the client actually exposes before enabling a mapping. Direct modification of game files, hidden synchronization and automatic replacement of manual profiles are outside the proposed workflow.

[Character model](../architecture/CHARACTER_DATA_MODEL.md) · [Desktop import boundary](../architecture/DESKTOP_ARCHITECTURE.md)
