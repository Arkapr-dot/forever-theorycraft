# Character data model

A saved character is a local profile with immutable revisions. A revision can contain a useful observation even when the engine cannot yet reconstruct it. This lets a player record a hybrid build before item catalogs, stat conversions or a complete simulator exist.

The v0.1.0 document schema implements manual identity, observation context and final sheet readings. A decimal string retains displayed precision, including a recorded zero such as `0.00`. JSON `null` represents an unknown reading. Each row has an explicit unit and the basis `observedFinal`. Recording an active buff describes the reading and applies no modifier. Component calculations, talents, objectives and pack identifiers in the target design below belong to later schemas. [Rust types and validation](../../crates/forever-engine/src/lib.rs) · [SQLite schema](../../crates/forever-storage/src/schema.sql)

| Group | Proposed fields and meaning |
| --- | --- |
| Identity | Local profile ID, revision ID, display name or alias, race ID, class ID, level and optional descriptive build name. Character names are optional for calculations. |
| Rules and context | Game product, build, hotfix/pack identity, schema version, observation time, level, form/stance, active buffs, target where applicable and display precision. Unknown context is explicit. |
| Measured stats | Per-stat value, original unit, displayed precision, observation source and which layers are known to be included. Mark a manually entered final sheet value as observed. |
| Component stats | Base and level contributions, manual flat equipment totals, talent/racial effects, buff/debuff contributions and explicit overrides with reason. Preserve source IDs and units. Item IDs are optional in the initial schema. |
| Display and resources | Final observed sheet values, separately computed unrounded and displayed values, discrepancy, resource type, maximum/current value and regen context. A capacity and its current fill are separate fields. |
| Talents and abilities | Build-scoped node/rank allocations, granted/learned ability IDs and ranks, explicit locks, availability and unmet requirements. Preserve legal multi-tree allocations without assigning a standard spec. |
| Intent | Objective IDs, units, priority/direction, hard constraints, soft preferences, optional weapon category, intended creature type, encounter and selected comparison baseline. |
| Record history | Creator/source (manual, future item assignment or future addon import), change reason, parent revision, timestamp, input digest and migration version. Store calculation outputs as separate immutable records. |

## Two ways to enter a stat

**Observed final value.** Store the sheet reading and the conditions under which it was taken. It is valid as a baseline for questions that consume exactly that measured quantity. Mark known included layers, such as a selected talent and an active buff. Do not apply them again. If the buff state is unknown, an operation that removes that buff or reconstructs unbuffed base stats is unavailable. A player can still save and compare the original snapshots.

**Computed from components.** Start from an explicitly identified base. Apply available equipment totals, talent grants, buffs, conditional modifiers and rounding according to each versioned formula. Record contribution identity, source layer, applies-to predicate, operation, unit and ordering dependency. Additive conversions and multiplicative stages have explicit order. Each contribution occurs once per its documented stacking scope.

Mode applies per stat and context. A profile can have observed maximum mana and component-based armor. Decompose an observation only when the necessary components, inverse transformation and precision are known. Never add a computed final value to its observed counterpart. Keep both when available, display residual and tolerance, and investigate a mismatch. Absence of a component is distinct from a measured zero.

## Example of a double-counting error

A player enters displayed Intellect while a talent and a group buff are active. They also record both in their profile. The observed value already includes their effects. A query for current Intellect returns the observed value and its conditions. A query for Intellect after dropping the buff must either calculate both states from a complete component basis or use a separately observed unbuffed snapshot. Subtracting a guessed bonus from a rounded total is insufficient.

A later item import that explains an existing manual equipment total offers a **replacement for that layer** in a new revision. Show the old/new sources and resulting discrepancy before accepting. Key occurrences by source instance and effect, so two legitimate item slots can contribute while re-importing one item produces one contribution. Preserve import build, units and the original observation. A future addon supplies input to this same validation boundary. [Addon decision](../adr/0008-future-addon-integration.md)

## Validation and change handling

Validate finite numbers, admissible units, level/race/class availability against a known pack, resource bounds and talent legality where data are available. In v0.1.0, unavailable game-rule validation is displayed as unchecked. Distinguish structurally invalid input from a valid observation with insufficient evidence for a requested calculation.

Persist profile, revision and selected current revision in one transaction. A save specifies the expected parent revision. On a concurrent edit, preserve both sets of edits for reconciliation. Retry of the same save/import identifier is idempotent. Schema migrations keep the source representation and its precision. Historical results continue to refer to their original profile and pack. [Desktop persistence](DESKTOP_ARCHITECTURE.md) · [Provenance](MECHANICS_PROVENANCE.md)
