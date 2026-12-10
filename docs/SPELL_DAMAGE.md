# Per-cast spell damage

`forever-calc` can calculate one fixed direct damage effect for a ranked spell against one unmitigated target. The first example models the level-1 Gnome Mage reference scope for Gigglex Manaflex, using the invented spell **Fixture Ember** rank 1 and synthetic build `0.0.0.42`. [CLI request](../examples/spell-damage/request.json) · [Data pack](../examples/spell-damage/pack.json) · [Character revision](../examples/stat-composition/profile.json)

Run from the repository root.

```sh
cargo run --locked --quiet -p forever-engine --bin forever-calc -- \
  examples/spell-damage/request.json \
  examples/stat-composition/profile.json \
  examples/spell-damage/pack.json
```

The version-1 request uses `statistic: "spellDamage"`, the saved revision ID, the pack digest and the full observed build. The `cast` object names the `abilityRank` record and the target `unmitigatedSingleTarget`. The rank must resolve to one direct effect with a fixed base term. One `damageFormula` claim for that effect and target binds the exact race, class and level through its Playability record. The formula supplies school, coefficient, fixed mana cost and rounding. The chosen character stat basis is either `calculatedComponents` or `observedFinal`. Both consume the school-specific total from the Character Stat Engine. [Request and response contract](STAT_CALCULATIONS.md) · [Stat composition and comparisons](STAT_COMPOSITION.md)

A successful response has `status: "damage"` and includes the resolved IDs, rank, school, target, formula version, school spell power trace, exact damage, rounded damage and mana cost. Field evidence resolves in the digest-identified pack. Missing, conflicting or unsupported dependencies return `status: "unavailable"` and a structured gap. Exploratory results with provisional inputs require `cast.allowProvisional: true` and carry the `provisional` label. A synthetic result carries the `synthetic` label. [Game data pack contract](GAME_DATA_PACKS.md#schema-1) · [Evidence policy](architecture/MECHANICS_PROVENANCE.md)

## Hand check

| Term | Independent calculation from the fixture inputs |
| --- | --- |
| General spell power | 1 base + 3 equipment = 4 points |
| Fire spell power | 4 general + 2 fire-only equipment = 6 points |
| Spell power contribution | 6 points × 2/5 damage per cast per point = 12/5 damage per cast |
| Exact damage | 23/2 base + 12/5 spell power contribution = **139/10 damage per cast** |
| Final damage | `floorFinal` floors the sum to **13 damage per cast**. `none` returns the exact sum. |
| Resource cost | **3 mana per cast** under either rounding rule |

Spell power points cancel in the product. Both terms in the sum are damage per cast. Mana is a separate quantity. Reducing the observed fire total from 6 to 3.5 points reduces exact damage from 13.9 to 12.9 and leaves cost at 3 mana. The checked-in test checks those values, both stat bases, and unsupported or unresolved dependencies. [Replay tests](../crates/forever-engine/tests/damage.rs)

## Forever evidence

Gigglex's build and relevant sheet values remain unknown. The reviewed 71139 observations cover a Troll Warlock and contain a displayed Shadow Bolt range. That observation leaves the base damage and server coefficient unresolved. The inspected external engines provide reference models for ranked spells. Their shared lineage and different scopes leave this level-1 cast unverified. [Source validation](research/V02_SOURCE_VALIDATION.md) · [Component evaluation](research/V03_COMPONENT_EVALUATION.md)

Live comparison needs an eligible capture with the exact build and hotfix, a learned rank and effect, school, applicable sheet spell power, resource delta, target conditions and observed damage. A controlled change in spell power and observations near rounding boundaries would help distinguish the scaling and rounding rules. The fixture establishes reproducibility and dimensional consistency for the stated model.
