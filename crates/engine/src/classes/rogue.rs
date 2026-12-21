//! Rogue rules: melee attack power, crit from agility, the melee attack table
//! from behind, dual wield and energy.

use super::{Apply, ClassRules};
use crate::data::{ClassData, Usage};
use crate::melee::{HandTable, MeleeStats, melee_table};
use crate::stats::{Character, EnergyStats, Stats, attributes, off_hand_weapon, weapon};
use crate::talents::talent_bonuses;

pub struct Rogue;

impl ClassRules for Rogue {
    fn derive_stats(
        &self,
        data: &ClassData,
        c: &Character,
        used: &mut Usage,
    ) -> Result<Stats, String> {
        let a = attributes(data, c, used)?;
        let t = talent_bonuses(data, c, used)?;
        let (weapon, _) = weapon(data, c, used)?;
        let dual_wield = data.auto_attack.dual_wield;
        let off_hand = if dual_wield {
            Some(off_hand_weapon(data, c, used)?)
        } else {
            None
        };
        let hit = c.gear_hit_percent + a.racials.hit_percent + t.hit_percent;
        let table = melee_table(data, c, c.weapon_skill, hit, dual_wield, used)?;
        // Weapon Expertise and gear lower the boss's dodge chance (not below 0).
        let dodge = |table_dodge: f64| {
            (table_dodge + t.dodge_percent - c.gear_dodge_reduction_percent).max(0.0)
        };
        let off_hand_table = match c.off_hand_weapon_skill {
            Some(skill) if dual_wield && skill != c.weapon_skill => {
                let o = melee_table(data, c, skill, hit, dual_wield, used)?;
                Some(HandTable {
                    miss_percent: o.miss_percent,
                    auto_miss_percent: o.auto_miss_percent,
                    dodge_percent: dodge(o.dodge_percent),
                    glance_percent: o.glance_percent,
                    glance_low: o.glance_low,
                    glance_high: o.glance_high,
                })
            }
            _ => None,
        };
        let mut v = |name: &str| data.value(used, name);
        let diff = c.target_level_diff as f64;

        let attack_power = v("ap_per_level")? * c.level as f64
            + v("ap_per_strength")? * a.strength
            + v("ap_per_agility")? * a.agility
            + v("ap_offset")?
            + c.gear_attack_power
            + t.attack_power;

        // Level suppression as for the hunter: all crit loses 1% per level,
        // crit from gear, talents and racials loses extra.
        let bonus_crit = (c.gear_crit_percent + a.racials.crit_percent + t.crit_percent
            - v("crit_gear_suppression_per_level")? * diff)
            .max(0.0);
        let crit_percent =
            (v("base_crit_percent")? + a.agility / v("agility_per_crit_percent")? + bonus_crit
                - v("crit_suppression_per_level")? * diff)
                .max(0.0);

        let haste = (1.0 + a.racials.haste_percent / 100.0) * (1.0 + c.gear_haste_percent / 100.0);
        let off_hand_interval = off_hand.as_ref().map_or(0.0, |w| w.speed / haste);
        let off_hand_damage_multiplier = if dual_wield {
            v("off_hand_damage_multiplier")? * (1.0 + t.off_hand_damage_percent / 100.0)
        } else {
            0.0
        };
        let normalized_speed =
            if weapon.dagger && data.values.contains_key("rap_normalized_speed_dagger") {
                v("rap_normalized_speed_dagger")?
            } else {
                v("rap_normalized_speed")?
            };
        let energy = EnergyStats {
            max: v("energy_max")? + t.max_energy,
            per_tick: v("energy_per_tick")?,
            tick_seconds: v("energy_tick_seconds")?,
        };

        Ok(Stats {
            strength: a.strength,
            agility: a.agility,
            stamina: a.stamina,
            intellect: a.intellect,
            spirit: a.spirit,
            health: a.health,
            // Rogues have no mana pool.
            mana: 0.0,
            attack_interval: weapon.speed / haste,
            haste,
            weapon,
            ammo_dps: 0.0,
            attack_power,
            crit_percent,
            miss_percent: table.miss_percent,
            hit_cap_percent: table.hit_cap_percent,
            hit_percent: hit,
            sheet_crit_percent: 0.0, // set by derive_stats
            spell_power: 0.0,
            spell_crit_percent: 0.0,
            melee: Some(MeleeStats {
                off_hand,
                off_hand_table,
                off_hand_interval,
                off_hand_damage_multiplier,
                dodge_percent: dodge(table.dodge_percent),
                glance_percent: table.glance_percent,
                glance_low: table.glance_low,
                glance_high: table.glance_high,
                auto_miss_percent: table.auto_miss_percent,
                normalized_speed,
            }),
            energy: Some(energy),
            gaps: Vec::new(),
        })
    }

    fn weight_stats(&self) -> &'static [(&'static str, f64, Apply)] {
        &[
            ("agility", 20.0, |c, d| c.agility += d),
            ("attack_power", 40.0, |c, d| c.gear_attack_power += d),
            ("crit_percent", 1.0, |c, d| c.gear_crit_percent += d),
            ("hit_percent", 1.0, |c, d| c.gear_hit_percent += d),
            ("dodge_reduction_percent", 1.0, |c, d| {
                c.gear_dodge_reduction_percent += d
            }),
        ]
    }
}
