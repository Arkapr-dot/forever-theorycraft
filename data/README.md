# Game data

Game numbers live here, one folder per class, never in code. Each number has a status: `verified` (checked in game or in a combat log), `sourced` (public source linked, see [SOURCES.md](SOURCES.md)), `conflict` (sources disagree) or `placeholder` (a guess). See [`hunter/class.json`](hunter/class.json); a value's `note` says where it comes from.

## Checking values in game (M6)

Only values with no source, or with conflicting sources, need this. Change a value's `status` to `verified` and update its `note` with the build and method once checked.

| Value | How to measure |
| --- | --- |
| `rap_per_level`, `rap_per_agility` | Note sheet ranged attack power with no gear, then equip one agility item and compare. Repeat after a level-up. |
| `agility_per_crit_percent`, `base_crit_percent` | Read the sheet's ranged crit naked and with known agility gear; the slope gives the ratio. |
| `base_miss_percent`, `miss_per_skill_gap_near`, `miss_per_skill_gap_far` | Auto Shot a training dummy or mob of each level difference for 500+ shots and count misses in the combat log. |
| `crit_damage_multiplier` | Compare crit and normal hit damage on the same target in the combat log. |
| `rap_damage_divisor` | Compare Auto Shot damage before and after a known attack power change (for example Hunter's Mark). |
| `armor_constant_base`, `armor_constant_per_level` | Compare Auto Shot damage on targets with known armor, or before and after an armor-reduction debuff. |
| `gcd_seconds`, `mana_tick_seconds` | Timestamps between instant shots and mana changes in the combat log. |
| Abilities | Each tooltip gives damage, cost, cast time and cooldown; record the rank shown. |
