//! Priest rules: spell crit from intellect, the spell hit table and spell power.
//! The casts run in the shared spell model (`sim/`); `crit_percent` and
//! `miss_percent` in the result are the spell values.

use super::{Apply, ClassRules};
use crate::data::{ClassData, Usage};
use crate::stats::{Character, Stats, attributes, weapon};
use crate::talents::talent_bonuses;

pub struct Priest;

impl ClassRules for Priest {
    fn derive_stats(
        &self,
        data: &ClassData,
        c: &Character,
        used: &mut Usage,
    ) -> Result<Stats, String> {
        let mut a = attributes(data, c, used)?;
        let t = talent_bonuses(data, c, used)?;
        // Mental Strength: more total intellect, and the mana it brings.
        let more = a.intellect * t.intellect_percent / 100.0;
        a.intellect += more;
        a.mana += more * data.value(used, "mana_per_intellect")?;
        let (weapon, ammo_dps) = weapon(data, c, used)?;
        let mut v = |name: &str| data.value(used, name);
        let diff = c.target_level_diff as f64;

        let attack_power = v("ap_per_strength")? * a.strength
            + v("ap_offset")?
            + c.gear_attack_power
            + t.attack_power;

        let bonus_crit = (c.gear_crit_percent + a.racials.crit_percent + t.crit_percent
            - v("spell_crit_gear_suppression_per_level")? * diff)
            .max(0.0);
        let crit_percent = (v("base_spell_crit_percent")?
            + a.intellect / v("spell_crit_per_intellect_divisor")?
            + bonus_crit
            - v("spell_crit_suppression_per_level")? * diff)
            .max(0.0);

        // Spell hit table: 1% per level up to +2, a jump at +3, a floor that hit cannot pass.
        let mut base_miss =
            v("spell_base_miss_percent")? + diff.min(2.0) * v("spell_miss_per_level")?;
        if diff >= 3.0 {
            base_miss += v("spell_miss_boss_extra_percent")?;
        }
        let floor = v("spell_min_miss_percent")?;
        let hit_cap_percent = (base_miss - floor).max(0.0);
        let hit = c.gear_hit_percent + a.racials.hit_percent + t.hit_percent;
        let miss_percent = (base_miss - hit).max(floor.min(base_miss));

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
            mana: a.mana,
            weapon,
            ammo_dps,
            attack_power,
            crit_percent,
            miss_percent,
            hit_cap_percent,
            hit_percent: hit,
            sheet_crit_percent: 0.0, // set by derive_stats
            // Spiritual Guidance: a share of total spirit becomes spell power.
            spell_power: c.gear_spell_power + a.spirit * t.spell_power_per_spirit / 100.0,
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
            ("intellect", 20.0, |c, d| c.intellect += d),
            ("spell_power", 20.0, |c, d| c.gear_spell_power += d),
            ("crit_percent", 1.0, |c, d| c.gear_crit_percent += d),
            ("hit_percent", 1.0, |c, d| c.gear_hit_percent += d),
        ]
    }
}
