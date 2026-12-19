//! Mage rules: spell crit from intellect, the spell hit table and spell power.
//! The casts themselves run in the shared spell model (`sim/`).

use super::{Apply, ClassRules};
use crate::data::{ClassData, Usage};
use crate::stats::{Character, Stats, attributes, weapon};
use crate::talents::talent_bonuses;

pub struct Mage;

impl ClassRules for Mage {
    fn derive_stats(
        &self,
        data: &ClassData,
        c: &Character,
        used: &mut Usage,
    ) -> Result<Stats, String> {
        let mut a = attributes(data, c, used)?;
        let t = talent_bonuses(data, c, used)?;
        // Arcane Mind: more intellect, and with it more mana when the pool comes from the race.
        if t.intellect_percent > 0.0 {
            let more = a.intellect * t.intellect_percent / 100.0;
            a.intellect += more;
            if c.race.is_some() {
                a.mana += more * data.value(used, "mana_per_intellect")?;
            }
        }
        let (weapon, ammo_dps) = weapon(data, c, used)?;
        let mut v = |name: &str| data.value(used, name);
        let diff = c.target_level_diff as f64;

        // Melee attack power, shown for completeness; mages cast.
        let attack_power = (v("ap_per_strength")? * a.strength
            + v("ap_offset")?
            + c.gear_attack_power
            + t.attack_power)
            .max(0.0);

        // Spell crit: intellect and base crit lose 1% per level of the
        // target; crit from gear, talents and racials loses extra.
        let bonus_crit = (c.gear_crit_percent + a.racials.crit_percent + t.crit_percent
            - v("crit_gear_suppression_per_level")? * diff)
            .max(0.0);
        let crit_percent = (v("base_spell_crit_percent")?
            + a.intellect / v("spell_crit_per_intellect")?
            + bonus_crit
            - v("crit_suppression_per_level")? * diff)
            .max(0.0);

        // Spell hit table: miss chance by level difference, 3 and above share a row.
        let row = c.target_level_diff.min(3);
        let base_miss = v(&format!("spell_miss_percent_diff_{row}"))?;
        let hit = c.gear_hit_percent + a.racials.hit_percent + t.hit_percent;
        // A part of the miss cannot be removed by hit.
        let floor = v("spell_miss_floor_percent")?.min(base_miss);
        let miss_percent = (base_miss - hit).max(floor);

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
            hit_cap_percent: base_miss - floor,
            hit_percent: hit,
            sheet_crit_percent: 0.0, // set by derive_stats
            spell_power: c.gear_spell_power,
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
