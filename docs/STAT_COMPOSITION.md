# Character stat composition

Run the synthetic level-1 Gnome Mage from the repository root. The fixture uses Gigglex Manaflex as its reference scope. All numbers, effects, order and sheet readings below are original test inputs. Gigglex's actual build and statistics are still unknown. [Example files](../examples/stat-composition/) · [Original scalar contract](STAT_CALCULATIONS.md)

```sh
cargo run --locked -p forever-engine --bin forever-calc -- examples/stat-composition/request.json examples/stat-composition/profile.json examples/stat-composition/pack.json
```

## Choosing a result

Use the same v1 request, profile and validated pack as the scalar CLI. Set `statistic` to `characterStats` for the whole sheet or to a catalog ID such as `maximumMana` for that stat and its dependencies. Use either basis below. [Catalog of IDs, sheet labels and units](../crates/forever-engine/src/composition/catalog.rs)

- **Observed Final Stats** (`observedFinal`) reads each explicitly named sheet value once. A percentage reading such as `1.45`% becomes exactly 145 basis points and retains its printed text and unit. Generic “Critical strike” cannot identify spell crit. The isolated Intellect conversion can still use the observed Intellect. A missing hotfix blocks that conversion. Raw sheet readings require no coefficient or hotfix match.
- **Calculated Component Stats** (`calculatedComponents`) follows a scoped `statFormula` and its pre-modifier `baseStat`. Its playability, race, class, level, unit and full build must agree. Each stat with modifier stages needs an inventory claim for this revision and a complete list of effect instances. An explicitly empty list establishes no modifiers for that stat. An omitted inventory leaves a gap. Each entry supplies a stable effect ID, field-specific claim, layer, kind, signed exact value and unit. Use separate effect IDs for distinct attributes on the same item. Give a general spell-power effect only to general spell power.
- Results identify the basis as `observed`, `composed` or `derived`. Each calculated row records the rule/version, field-evidence IDs, inventory claims, ordered intermediate values, dependencies, verification and limitations. The weakest input governs the result. A manual inventory caps an otherwise verified rule at provisional. A comparison reports **calculated − observed** in the canonical unit and preserves the original reading. An unavailable calculation may still carry an explicitly labeled observation. Read `statistics[id].status` for every requested row. A batch exits 0 when it returns its report, including partial reports. A single unavailable stat exits 2.

## Arithmetic and fixture totals

The pack specifies every stage in order. A flat stage adds the signed sum, an additive percentage stage multiplies by `1 + sum(p)/100`, and a multiplicative percentage stage multiplies by each `1 + p/100`. A `floor` stage rounds down at that precise point. An unclaimed order, conflicting base, ambiguous rule, missing input, overlapping stage, repeated effect on a dependency path or cycle leaves a local gap. All arithmetic uses checked rational numbers and reports a range gap for an unrepresentable result. No sheet reading enters the component calculation.

| Statistic | Fixture expression | Calculated result |
| --- | --- | --- |
| Strength, Agility, Stamina, Spirit | Pre-modifier base + direct flat changes | 10, 10, 12, 10 points |
| Intellect | floor((10 + 3 equipment) × 1.20 racial) + 1.5 buff − 0.5 debuff | 16 points. Sheet `17.00`, difference −1 |
| Maximum Health | 35 + min(Stamina, 10) + 3 × max(Stamina − 10, 0) + 2 | 53 points |
| Maximum Mana | 40 + 1.5 × min(Intellect, 12) + 4 × max(Intellect − 12, 0) + 2 | 76 points |
| Mana regeneration | Spirit term S = 0.25 + 0.125 × Spirit. Independent term I = 0.1 + 0.4. Outside casting S + I, while casting 0.25 × S + I | 2 and 7/8 mana/s |
| Spell crit | Intellect contribution = Intellect × 5/2 basis points. Sheet total = 100 + contribution + 5 | 40 basis points from Intellect, 145 basis points total (1.45%) |
| Spell hit bonus | Base + flat bonus | 25 basis points (0.25%) |
| Spell power | General = 1 + 3. Each school adds its exclusive base and bonuses to general once | General 4. Fire 6. Arcane, Frost, Holy, Nature and Shadow 4 each |
| Armor and sheet Dodge | 3 + 2 × Agility + 7 armor. Dodge = 125 + 3.75 × Agility basis points | 30 armor, 325/2 basis points dodge (1.625%) |
| Resistance points | Per-school base + applicable direct modifiers | Arcane 3. Fire, Frost, Nature and Shadow each have an explicit fixture value of 0 |
| Health regeneration and spell hit chance | Health recovery conditions and coefficients, and target-dependent hit resolution, lack qualified models | Both return `unsupportedModel`. The fixture separately records a synthetic health regeneration reading of 0.33 health/s |

The Intellect trace runs through 10, 13, 78/5, 15 and 16 points. Switching the same request to `observedFinal` yields 17 Intellect and an isolated crit contribution of 85/2 basis points. Neither reading overrides the component calculation. Resistance mitigation, encounter avoidance, regeneration ticks and ability damage remain outside this sheet calculation.

## Evidence and minimum data for Gigglex

The reviewed implementations justify testing a low/high attribute range, scoped linear contributions, independent mana regeneration and ordered rounding. WoWSims' Mana path explicitly assumes at least 20 Intellect. Ltz prepares max-level statistics. These related implementations cannot establish the level-1 slopes, thresholds, order or Gnome racial effect on Forever. The fixture's numbers exercise these shapes. [WoWSims Health tests](https://github.com/wowsims/forever/blob/933a712647a31ac12184a430ad664a904ec385f6/sim/core/class_base_stats_test.go) · [WoWSims Mana](https://github.com/wowsims/forever/blob/933a712647a31ac12184a430ad664a904ec385f6/sim/core/mana.go) · [Ltz character preparation](https://github.com/Ltz-lab/forever-engine/blob/2b9a52954044456861edb12eb584e296fd44e40b/src/prepare/character.rs) · [BGannon2 stat initialization](https://github.com/BGannon2/foreversims/blob/ea291ead6723893c4e491197b2b6eb0fcb7b35a7/engine-rs/src/config.rs) · [Source relationships and rights](research/V03_COMPONENT_EVALUATION.md)

1. **One baseline, when available.** Identify Gigglex's exact product, build, region, locale and known hotfix, class, level, form, gear and active effects. Preserve one revision with the displayed primary stats, maximum resources, armor and explicitly named caster statistics with their units and precision. This supplies observations and comparison targets.
2. **Use client facts first.** Find rights-reviewed, build-specific pre-racial bases, Mage conversion rows, units and rounding evidence. A sheet total alone cannot distinguish the base, racial adjustment or coefficient. The shipped Forever packs have no eligible rule set for this character.
3. **Resolve the largest remaining ambiguity selectively.** If the scoped data leaves an Intellect dependency ambiguous, compare the baseline against one reversible, isolated known Intellect change on the same character. Record Intellect, maximum Mana and spell crit with unchanged conditions. This checks a local difference, subject to display rounding. It cannot establish an entire curve. Consider separate Stamina or timed regeneration observations only for an unresolved rule that needs them. Manual collection is optional for this implementation.
