//! Warlock rules: attributes, spell crit, spell power and the spell attack table.
//!
//! Stats mean: `crit_percent` is spell crit, `miss_percent` and `hit_cap_percent`
//! use the spell table, `attack_power` is melee, and the weapon is the wand.

use super::{Apply, ClassRules};
use crate::data::{ClassData, Usage};
use crate::stats::{Character, Stats, attributes, weapon};
use crate::talents::talent_bonuses;

pub struct Warlock;

impl ClassRules for Warlock {
    fn derive_stats(
        &self,
        data: &ClassData,
        c: &Character,
        used: &mut Usage,
    ) -> Result<Stats, String> {
        let a = attributes(data, c, used)?;
        let t = talent_bonuses(data, c, used)?;
        let (weapon, ammo_dps) = weapon(data, c, used)?;
        let mut v = |name: &str| data.value(used, name);
        let diff = c.target_level_diff as f64;

        let attack_power = v("ap_per_strength")? * a.strength
            + v("ap_offset")?
            + c.gear_attack_power
            + t.attack_power;

        // Spell crit: intellect plus gear, talents and racials; Classic has no
        // level suppression for spells.
        let crit_percent = (v("base_spell_crit_percent")?
            + a.intellect / v("intellect_per_spell_crit_percent")?
            + c.gear_crit_percent
            + a.racials.crit_percent
            + t.crit_percent)
            .max(0.0);

        // Spell attack table: miss grows with the target's level, never below the floor.
        let near = v("spell_miss_near_levels")?;
        let base_miss = v("spell_miss_base_percent")?
            + diff.min(near) * v("spell_miss_per_level_near")?
            + (diff - near).max(0.0) * v("spell_miss_per_level_far")?;
        let floor = v("spell_miss_floor_percent")?;
        let hit = c.gear_hit_percent + a.racials.hit_percent + t.hit_percent;
        let miss_percent = (base_miss - hit).max(floor);
        let hit_cap_percent = (base_miss - floor).max(0.0);

        let attack_interval = weapon.speed
            / (1.0 + a.racials.haste_percent / 100.0)
            / (1.0 + c.gear_haste_percent / 100.0);

        Ok(Stats {
            strength: a.strength,
            agility: a.agility,
            stamina: a.stamina,
            intellect: a.intellect,
            spirit: a.spirit,
            health: a.health,
            mana: a.mana * (1.0 + t.max_mana_percent / 100.0),
            weapon,
            ammo_dps,
            attack_power,
            crit_percent,
            miss_percent,
            hit_cap_percent,
            hit_percent: hit,
            sheet_crit_percent: 0.0, // set by derive_stats
            spell_power: c.gear_spell_power + t.spell_damage,
            spell_crit_percent: 0.0,
            attack_interval,
            haste: (1.0 + a.racials.haste_percent / 100.0) * (1.0 + c.gear_haste_percent / 100.0),
            gaps: Vec::new(),
            melee: None,
            energy: None,
        })
    }

    fn weight_stats(&self) -> &'static [(&'static str, f64, Apply)] {
        &[
            ("spell_power", 20.0, |c, d| c.gear_spell_power += d),
            ("intellect", 20.0, |c, d| c.intellect += d),
            ("crit_percent", 1.0, |c, d| c.gear_crit_percent += d),
            ("hit_percent", 1.0, |c, d| c.gear_hit_percent += d),
        ]
    }
}
