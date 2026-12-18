//! Shaman rules: melee attack power from strength and the melee attack table.
//!
//! Phase 0: derived stats only. Spell crit (values `spell_crit_*` in the data)
//! has no field in `Stats` yet.

use super::{Apply, ClassRules};
use crate::data::{ClassData, Usage};
use crate::stats::{Character, Stats, attributes, weapon};
use crate::talents::talent_bonuses;

pub struct Shaman;

impl ClassRules for Shaman {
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
        let level = c.level as f64;

        let attack_power = v("ap_per_level")? * level
            + v("ap_per_strength")? * a.strength
            + v("ap_offset")?
            + c.gear_attack_power
            + t.attack_power;

        // Agility per 1% crit moves linearly from level 1 to level 60.
        let rate = (v("agility_per_crit_percent_level_1")? * (60.0 - level)
            + v("agility_per_crit_percent_level_60")? * (level - 1.0))
            / 59.0;
        let bonus_crit = (c.gear_crit_percent + a.racials.crit_percent + t.crit_percent
            - v("crit_gear_suppression_per_level")? * diff)
            .max(0.0);
        let crit_percent = (v("base_crit_percent")? + a.agility / rate + bonus_crit
            - v("crit_suppression_per_level")? * diff)
            .max(0.0);

        // Attack table: same skill rules as the Hunter's (placeholder for melee).
        let defense = (level + diff) * 5.0;
        let gap = defense - c.weapon_skill;
        let suppression_gap = v("hit_suppression_gap")?;
        let per_point = if gap <= suppression_gap {
            v("miss_per_skill_gap_near")?
        } else {
            v("miss_per_skill_gap_far")?
        };
        let base_miss = (v("base_miss_percent")? + gap * per_point).max(0.0);
        let suppression = ((gap - suppression_gap) * v("hit_suppression_per_skill")?).max(0.0);
        let hit_cap_percent = base_miss + suppression;
        let hit = c.gear_hit_percent + a.racials.hit_percent + t.hit_percent;
        let miss_percent = (base_miss - (hit - suppression).max(0.0)).max(0.0);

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
            spell_damage: 0.0,
            spell_crit_percent: 0.0,
            attack_interval,
            gaps: Vec::new(),
            melee: None,
            energy: None,
        })
    }

    fn weight_stats(&self) -> &'static [(&'static str, f64, Apply)] {
        &[
            ("strength", 20.0, |c, d| c.strength += d),
            ("attack_power", 40.0, |c, d| c.gear_attack_power += d),
            ("agility", 20.0, |c, d| c.agility += d),
            ("crit_percent", 1.0, |c, d| c.gear_crit_percent += d),
            ("hit_percent", 1.0, |c, d| c.gear_hit_percent += d),
        ]
    }
}
