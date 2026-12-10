# Per-cast spell damage

`forever-calc` calculates one direct damage effect for a ranked spell against one unmitigated target. The `direct-spell-damage/v1` formula uses a fixed base term. The first example models the level-1 Gnome Mage reference scope for Gigglex Manaflex, using the invented spell **Fixture Ember** rank 1 and synthetic build `0.0.0.42`. [CLI request](../examples/spell-damage/request.json) · [Data pack](../examples/spell-damage/pack.json) · [Character revision](../examples/stat-composition/profile.json)

Run from the repository root.

```sh
cargo run --locked --quiet -p forever-engine --bin forever-calc -- \
  examples/spell-damage/request.json \
  examples/stat-composition/profile.json \
  examples/spell-damage/pack.json
```

The version-1 request uses `statistic: "spellDamage"`, the saved revision ID, the pack digest and the full observed build. The `cast` object names the `abilityRank` record and the target `unmitigatedSingleTarget`. The rank must resolve to one direct effect. One `damageFormula` claim for that effect and target binds the exact race, class and level through its Playability record. The formula supplies school, coefficient, fixed mana cost and rounding. The chosen character stat basis is either `calculatedComponents` or `observedFinal`. Both consume the school-specific total from the Character Stat Engine. [Request and response contract](STAT_CALCULATIONS.md) · [Stat composition and comparisons](STAT_COMPOSITION.md)

A successful fixed-damage response has `status: "damage"` and includes the resolved IDs, rank, school, target, formula version, school spell power trace, exact damage, rounded damage and mana cost. Field evidence resolves in the digest-identified pack. A blocking dependency returns `status: "unavailable"` and a structured gap. Exploratory results with provisional inputs require `cast.allowProvisional: true` and carry the `provisional` label. A synthetic result carries the `synthetic` label. [Game data pack contract](GAME_DATA_PACKS.md#schema-1) · [Evidence policy](architecture/MECHANICS_PROVENANCE.md)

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

## Range and efficiency

`direct-spell-damage/v2` uses the same request schema and selects the formula from the pack for the requested rank. The rule carries `baseMinimum` and `baseMaximum` in the effect's `damagePerCast` unit, plus `distribution`, `castTime` and `castTimeUnit`. These fields extend schema 1 and older fixed-damage packs retain their original format. The existing `displayedRange` record retains tooltip observations. The range formula reads its own base claims. [Range fixture pack](../examples/spell-range/pack.json) · [Data pack schema](GAME_DATA_PACKS.md#schema-1)

The supported expectation model, `uniformInteger`, makes every integer between the two inclusive base bounds equally likely. The engine adds the same exact spell-power contribution to each outcome. `none` keeps each exact result and `floorFinal` floors each result after addition. Consecutive outcomes are one point apart under either rounding rule, so the exact expected damage is the midpoint of the resulting minimum and maximum. Cast time is expressed in `secondsPerCast` and mana cost in `manaPerCast`. Both efficiency measures divide expected damage by their respective per-cast denominator. The cast units cancel, giving `damagePerMana` and `damagePerCastSecond`. Cast time covers the cast itself.

The range response uses `status: "damage"` with individual entries under `metrics`. An available entry has its exact fraction and unit. An unavailable entry has a structured gap. Endpoints remain available when the distribution is unresolved. Mana cost and cast time remain available when damage inputs are unresolved. Zero mana and instant casts preserve the observed zeros and report `zeroManaCost` and `instantCast` for their respective ratios. The CLI returns 2 if any metric has a gap and prints the available results in the same JSON response.

From the repository root, run any of the three requests by choosing its filename.

```sh
cargo run --locked --quiet -p forever-engine --bin forever-calc -- \
  examples/spell-range/ember-rank-1.json \
  examples/stat-composition/profile.json \
  examples/spell-range/pack.json
```

### Range hand checks

| Request | Independent damage calculation | Expected damage | Mana | Cast time | DPM | DPCT |
| --- | --- | ---: | ---: | ---: | ---: | ---: |
| [Ember rank 1](../examples/spell-range/ember-rank-1.json) | Base 9, 10, 11, 12 plus 6 × 2/5 gives 11.4, 12.4, 13.4, 14.4. Flooring each leaves 11 through 14. | 25/2 | 3 | 3/2 s | 25/6 | 25/3 |
| [Ember rank 2](../examples/spell-range/ember-rank-2.json) | Base 14 through 18 plus 6 × 3/8 gives 65/4 through 81/4 with exact fractional outcomes. | 73/4 | 5 | 9/4 s | 73/20 | 73/9 |
| [Flurry rank 1](../examples/spell-range/flurry-rank-1.json) | Base 4, 5, 6 plus 4 × 1/2 gives 6, 7, 8. | 7 | 0 | 0 s | Undefined | Undefined |

These cases use synthetic data for the level-1 Gnome Mage reference scope. Ember rank 1 exercises composed fire spell power. The other requests use observed school totals. [Range tests](../crates/forever-engine/tests/damage_range.rs)

## Forever evidence

Gigglex's build and relevant sheet values remain unknown. The reviewed 71139 observations cover a Troll Warlock and contain a displayed Shadow Bolt range. That observation leaves the base damage and server coefficient unresolved. The inspected external engines provide reference models for ranked spells. Their shared lineage and different scopes leave this level-1 cast unverified. [Source validation](research/V02_SOURCE_VALIDATION.md) · [Component evaluation](research/V03_COMPONENT_EVALUATION.md)

Live comparison needs an eligible capture with the exact build and hotfix, a learned rank and effect, school, applicable sheet spell power, resource delta, measured cast time, target conditions and repeated damage observations. A controlled change in spell power and observations near rounding boundaries would help distinguish the scaling and rounding rules. The fixture establishes reproducibility and dimensional consistency for the stated model.
