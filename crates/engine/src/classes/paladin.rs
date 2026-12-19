//! Paladin rules: melee attack power and the melee table with one two-handed
//! weapon, spell crit from intellect and spell damage for the Holy abilities.
//! Mana, seals, Judgement and Holy Strike are data read by the simulation.

use super::{Apply, ClassRules};
use crate::data::{ClassData, Usage};
use crate::melee::{MeleeStats, melee_table};
use crate::stats::{Character, Stats, attributes, weapon};
use crate::talents::talent_bonuses;

pub struct Paladin;

impl ClassRules for Paladin {
    fn derive_stats(
        &self,
        data: &ClassData,
        c: &Character,
        used: &mut Usage,
    ) -> Result<Stats, String> {
        let mut a = attributes(data, c, used)?;
        let t = talent_bonuses(data, c, used)?;
        // Divine Strength raises the total (talents apply after gear and buffs).
        a.strength *= 1.0 + t.strength_percent / 100.0;
        // Divine Intellect: more intellect, and its mana.
        let more = a.intellect * t.intellect_percent / 100.0;
        a.intellect += more;
        a.mana += more * data.value(used, "mana_per_intellect")?;
        let (weapon, _) = weapon(data, c, used)?;
        let hit = c.gear_hit_percent + a.racials.hit_percent + t.hit_percent;
        let table = melee_table(data, c, c.weapon_skill, hit, false, used)?;
        let dodge =
            (table.dodge_percent + t.dodge_percent - c.gear_dodge_reduction_percent).max(0.0);
        let mut v = |name: &str| data.value(used, name);
        let diff = c.target_level_diff as f64;

        let attack_power = v("ap_per_level")? * c.level as f64
            + v("ap_per_strength")? * a.strength
            + v("ap_offset")?
            + c.gear_attack_power
            + t.attack_power
            + t.attack_power_per_intellect * a.intellect;

        // Level suppression: all crit loses 1% per level, crit from gear, talents
        // and racials loses extra.
        let bonus_crit = (c.gear_crit_percent + a.racials.crit_percent + t.crit_percent
            - v("crit_gear_suppression_per_level")? * diff)
            .max(0.0);
        let crit_percent =
            (v("base_crit_percent")? + a.agility / v("agility_per_crit_percent")? + bonus_crit
                - v("crit_suppression_per_level")? * diff)
                .max(0.0);

        // Spell crit the same way, from intellect; gear crit counts for both.
        let spell_bonus = (c.gear_crit_percent
            + c.gear_spell_crit_percent
            + a.racials.crit_percent
            + t.crit_percent
            - v("crit_gear_suppression_per_level")? * diff)
            .max(0.0);
        let spell_crit_percent = (v("base_spell_crit_percent")?
            + a.intellect / v("intellect_per_spell_crit_percent")?
            + spell_bonus
            - v("crit_suppression_per_level")? * diff)
            .max(0.0);
        let spell_damage = c.gear_spell_power + t.spell_damage_per_intellect * a.intellect;

        let attack_interval = weapon.speed
            / (1.0 + a.racials.haste_percent / 100.0)
            / (1.0 + c.gear_haste_percent / 100.0);
        // Two-handed weapons scale attack power with a longer normalized speed.
        let normalized_speed = if c.holds_two_hander() {
            v("rap_normalized_speed_two_hand")?
        } else {
            v("rap_normalized_speed")?
        };

        Ok(Stats {
            strength: a.strength,
            agility: a.agility,
            stamina: a.stamina,
            intellect: a.intellect,
            spirit: a.spirit,
            health: a.health,
            mana: a.mana,
            weapon,
            ammo_dps: 0.0,
            attack_power,
            crit_percent,
            miss_percent: table.miss_percent,
            hit_cap_percent: table.hit_cap_percent,
            hit_percent: hit,
            sheet_crit_percent: 0.0, // set by derive_stats
            spell_power: spell_damage,
            spell_crit_percent,
            attack_interval,
            haste: (1.0 + a.racials.haste_percent / 100.0) * (1.0 + c.gear_haste_percent / 100.0),
            gaps: Vec::new(),
            melee: Some(MeleeStats {
                off_hand: None,
                off_hand_table: None,
                off_hand_interval: 0.0,
                off_hand_damage_multiplier: 0.0,
                dodge_percent: dodge,
                glance_percent: table.glance_percent,
                glance_low: table.glance_low,
                glance_high: table.glance_high,
                auto_miss_percent: table.auto_miss_percent,
                normalized_speed,
            }),
            energy: None,
        })
    }

    fn weight_stats(&self) -> &'static [(&'static str, f64, Apply)] {
        &[
            ("strength", 20.0, |c, d| c.strength += d),
            ("attack_power", 40.0, |c, d| c.gear_attack_power += d),
            ("crit_percent", 1.0, |c, d| c.gear_crit_percent += d),
            ("hit_percent", 1.0, |c, d| c.gear_hit_percent += d),
            ("intellect", 20.0, |c, d| c.intellect += d),
            ("spell_damage", 20.0, |c, d| c.gear_spell_power += d),
        ]
    }
}
