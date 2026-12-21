//! Shaman rules (Enhancement): melee attack power from strength and, with Mental
//! Dexterity, intellect; the melee attack table and dual wield. Mana, the abilities
//! (Stormstrike, shocks) and the Windfury Weapon imbue are data read by the simulation.
//! Spell crit from intellect is not modeled: spells (shocks) use the melee crit chance.

use super::{Apply, ClassRules};
use crate::data::{ClassData, Usage};
use crate::melee::{HandTable, MeleeStats, melee_table};
use crate::stats::{Character, Stats, attributes, off_hand_weapon, weapon};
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
        let (weapon, _) = weapon(data, c, used)?;
        // Ancestral Knowledge and Toughness: a share of total intellect and stamina; the
        // extra points add mana and health at the same rate as the first ones above 20.
        let intellect = a.intellect * (1.0 + t.intellect_percent / 100.0);
        let stamina = a.stamina * (1.0 + t.stamina_percent / 100.0);
        let mana = a.mana + (intellect - a.intellect) * data.value(used, "mana_per_intellect")?;
        let health = a.health + (stamina - a.stamina) * data.value(used, "health_per_stamina")?;
        // Dual wield with a weapon in each hand; a chosen main-hand weapon alone
        // (a two-hander, or an empty off hand) swings by itself.
        let dual_wield =
            data.auto_attack.dual_wield && (c.off_hand.is_some() || c.weapon.is_none());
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
        // The off hand has its own table when its skill differs or Furious Precision adds hit.
        let off_skill = c.off_hand_weapon_skill.unwrap_or(c.weapon_skill);
        let off_hand_table =
            if dual_wield && (off_skill != c.weapon_skill || t.off_hand_hit_percent > 0.0) {
                let o = melee_table(
                    data,
                    c,
                    off_skill,
                    hit + t.off_hand_hit_percent,
                    dual_wield,
                    used,
                )?;
                Some(HandTable {
                    miss_percent: o.miss_percent,
                    auto_miss_percent: o.auto_miss_percent,
                    dodge_percent: dodge(o.dodge_percent),
                    glance_percent: o.glance_percent,
                    glance_low: o.glance_low,
                    glance_high: o.glance_high,
                })
            } else {
                None
            };
        let mut v = |name: &str| data.value(used, name);
        let diff = c.target_level_diff as f64;

        let attack_power = v("ap_per_level")? * c.level as f64
            + v("ap_per_strength")? * a.strength
            + v("ap_offset")?
            + c.gear_attack_power
            + t.attack_power
            + t.attack_power_per_intellect * intellect
            + imbue_attack_power(data, c, &t);

        // Agility per 1% crit moves linearly from level 1 to level 60 (Classic shaman).
        let level = c.level as f64;
        let rate = (v("agility_per_crit_percent_level_1")? * (60.0 - level)
            + v("agility_per_crit_percent_level_60")? * (level - 1.0))
            / 59.0;
        // Level suppression as for the hunter: all crit loses a point per level, crit
        // from gear, talents and racials loses extra.
        let bonus_crit = (c.gear_crit_percent + a.racials.crit_percent + t.crit_percent
            - v("crit_gear_suppression_per_level")? * diff)
            .max(0.0);
        let crit_percent = (v("base_crit_percent")? + a.agility / rate + bonus_crit
            - v("crit_suppression_per_level")? * diff)
            .max(0.0);

        let haste = (1.0 + a.racials.haste_percent / 100.0) * (1.0 + c.gear_haste_percent / 100.0);
        let attack_interval = weapon.speed / haste;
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

        Ok(Stats {
            strength: a.strength,
            agility: a.agility,
            stamina,
            intellect,
            spirit: a.spirit,
            health,
            mana,
            weapon,
            ammo_dps: 0.0,
            attack_power,
            crit_percent,
            miss_percent: table.miss_percent,
            hit_cap_percent: table.hit_cap_percent,
            hit_percent: hit,
            sheet_crit_percent: 0.0, // set by derive_stats
            spell_power: c.gear_spell_power + t.spell_damage_per_intellect * intellect,
            spell_crit_percent: 0.0,
            attack_interval,
            haste,
            gaps: Vec::new(),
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
            energy: None,
        })
    }

    fn weight_stats(&self) -> &'static [(&'static str, f64, Apply)] {
        &[
            ("strength", 20.0, |c, d| c.strength += d),
            ("attack_power", 40.0, |c, d| c.gear_attack_power += d),
            ("intellect", 20.0, |c, d| c.intellect += d),
            ("agility", 20.0, |c, d| c.agility += d),
            ("crit_percent", 1.0, |c, d| c.gear_crit_percent += d),
            ("hit_percent", 1.0, |c, d| c.gear_hit_percent += d),
            ("dodge_reduction_percent", 1.0, |c, d| {
                c.gear_dodge_reduction_percent += d
            }),
        ]
    }
}

/// Attack power of a Rockbiter Weapon imbue: the best one on either weapon, with Elemental
/// Weapons (it does not stack with itself; not checked in game).
fn imbue_attack_power(data: &ClassData, c: &Character, t: &crate::talents::TalentBonuses) -> f64 {
    data.coatings(c)
        .iter()
        .flatten()
        .filter_map(|id| {
            let a = data
                .abilities
                .get(id)?
                .value
                .at_rank(c.level, c.ability_ranks.get(id).copied());
            let p = a.weapon_proc?;
            Some(p.attack_power * (1.0 + t.weapon_proc_power_percent(id) / 100.0))
        })
        .fold(0.0, f64::max)
}
