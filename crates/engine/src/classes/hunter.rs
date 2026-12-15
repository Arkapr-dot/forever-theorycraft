//! Hunter rules: ranged attack power, the ranged attack table and Lone Wolf.

use super::{Apply, ClassRules};
use crate::data::{ClassData, Usage};
use crate::stats::{Character, Stats};

pub struct Hunter;

impl ClassRules for Hunter {
    fn derive_stats(
        &self,
        data: &ClassData,
        c: &Character,
        used: &mut Usage,
    ) -> Result<Stats, String> {
        let mut v = |name: &str| data.value(used, name);
        let diff = c.target_level_diff as f64;

        let attack_power = v("rap_per_level")? * c.level as f64
            + v("rap_per_agility")? * c.agility
            + v("rap_offset")?
            + c.gear_attack_power;

        // Level suppression: all crit loses 1% per level, crit from gear loses extra.
        let gear_crit =
            (c.gear_crit_percent - v("crit_gear_suppression_per_level")? * diff).max(0.0);
        let crit_percent =
            (v("base_crit_percent")? + c.agility / v("agility_per_crit_percent")? + gear_crit
                - v("crit_suppression_per_level")? * diff)
                .max(0.0);

        // Attack table: defense is 5 per target level; skill closes the gap.
        let defense = (c.level as f64 + diff) * 5.0;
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
        let miss_percent = (base_miss - (c.gear_hit_percent - suppression).max(0.0)).max(0.0);

        let attack_interval = c.weapon.speed / (1.0 + c.quiver_haste_percent / 100.0);

        Ok(Stats {
            attack_power,
            crit_percent,
            miss_percent,
            hit_cap_percent,
            attack_interval,
            gaps: Vec::new(),
        })
    }

    fn damage_multiplier(&self, data: &ClassData, used: &mut Usage) -> Result<f64, String> {
        Ok(1.0 + data.value(used, "lone_wolf_damage_percent")? / 100.0)
    }

    fn weight_stats(&self) -> &'static [(&'static str, f64, Apply)] {
        &[
            ("agility", 20.0, |c, d| c.agility += d),
            ("ranged_attack_power", 40.0, |c, d| c.gear_attack_power += d),
            ("crit_percent", 1.0, |c, d| c.gear_crit_percent += d),
            ("hit_percent", 1.0, |c, d| c.gear_hit_percent += d),
        ]
    }
}
