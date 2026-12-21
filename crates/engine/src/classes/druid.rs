//! Druid rules: the character sheet in Cat Form (feral melee DPS), or in Dire Bear Form
//! with `form: "bear"`.
//!
//! A form replaces the weapon: auto attacks and weapon-damage abilities use the form's
//! own damage and attack speed. The cat's attack power comes from strength and agility,
//! and energy and combo points work as for the rogue; the bear has no energy, gets rage
//! from the damage it deals (the warrior's rage model) and its own attack power. The
//! druid stays in its form for the whole fight. The Balance spell model comes later.

use super::{Apply, ClassRules};
use crate::data::{ClassData, Usage};
use crate::melee::{MeleeStats, melee_table};
use crate::stats::{Character, EnergyStats, Stats, Weapon, attributes, pool};
use crate::talents::talent_bonuses;

pub struct Druid;

impl ClassRules for Druid {
    fn derive_stats(
        &self,
        data: &ClassData,
        c: &Character,
        used: &mut Usage,
    ) -> Result<Stats, String> {
        let mut a = attributes(data, c, used)?;
        let t = talent_bonuses(data, c, used)?;
        // Heart of the Wild: more intellect, which also raises the mana pool.
        if t.intellect_percent != 0.0 {
            let per_point = data.value(used, "mana_per_intellect")?;
            let more = a.intellect * (1.0 + t.intellect_percent / 100.0);
            a.mana += pool(more, per_point) - pool(a.intellect, per_point);
            a.intellect = more;
        }
        a.spirit *= 1.0 + t.spirit_base_percent / 100.0;
        let bear = match c.form.as_deref() {
            None | Some("cat") => false,
            Some("bear") => true,
            Some("moonkin") => {
                if c.talents.get("moonkin_form").copied().unwrap_or(0) == 0 {
                    return Err("Moonkin Form needs the Moonkin Form talent".into());
                }
                return moonkin(data, c, a, &t, used);
            }
            Some(f) => {
                return Err(format!(
                    "unknown druid form `{f}`; use cat, bear or moonkin"
                ));
            }
        };
        let form = if bear { "bear" } else { "cat" };
        let mut v = |name: &str| data.value(used, name);
        let diff = c.target_level_diff as f64;
        let level = c.level as f64;

        // Heart of the Wild raises strength in Cat Form (in Bear Form it raises stamina).
        let strength = if bear {
            a.strength
        } else {
            a.strength * (1.0 + t.strength_percent / 100.0)
        };
        let attack_power = v(&format!("{form}_ap_per_level"))? * level
            + v(&format!("{form}_ap_per_strength"))? * strength
            + v(&format!("{form}_ap_per_agility"))? * a.agility
            + v(&format!("{form}_ap_offset"))?
            + v(&format!("{form}_form_attack_power"))?
            + c.gear_attack_power
            + t.attack_power;

        // Level suppression as for the rogue.
        let bonus_crit = (c.gear_crit_percent + a.racials.crit_percent + t.crit_percent
            - v("crit_gear_suppression_per_level")? * diff)
            .max(0.0);
        let crit_percent =
            (v("base_crit_percent")? + a.agility / v("agility_per_crit_percent")? + bonus_crit
                - v("crit_suppression_per_level")? * diff)
                .max(0.0);

        // The cat's attack: the form's damage range at its own speed; the equipped weapon
        // only brings its stats.
        let speed = v(&format!("{form}_attack_speed"))?;
        let weapon = Weapon {
            min_damage: v("cat_damage_min_per_level")? * level.min(60.0) * speed,
            max_damage: v("cat_damage_max_per_level")? * level.min(60.0) * speed,
            speed,
            dagger: false,
            kind: String::new(),
        };

        let hit = c.gear_hit_percent + a.racials.hit_percent + t.hit_percent;
        let table = melee_table(data, c, c.weapon_skill, hit, false, used)?;
        let mut v = |name: &str| data.value(used, name);
        let dodge =
            (table.dodge_percent + t.dodge_percent - c.gear_dodge_reduction_percent).max(0.0);
        let haste = (1.0 + a.racials.haste_percent / 100.0) * (1.0 + c.gear_haste_percent / 100.0);
        let energy = if bear {
            None
        } else {
            Some(EnergyStats {
                max: v("energy_max")? + t.max_energy,
                per_tick: v("energy_per_tick")?,
                tick_seconds: v("energy_tick_seconds")?,
            })
        };

        Ok(Stats {
            strength,
            agility: a.agility,
            stamina: a.stamina,
            intellect: a.intellect,
            spirit: a.spirit,
            health: a.health,
            mana: a.mana,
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
            spell_crit_percent: 0.0,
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
                // The form's attack speed, not a weapon's, scales attack power.
                normalized_speed: speed,
            }),
            energy,
            spell_power: 0.0,
            gaps: Vec::new(),
        })
    }

    fn weight_stats(&self) -> &'static [(&'static str, f64, Apply)] {
        &[
            ("agility", 20.0, |c, d| c.agility += d),
            ("strength", 20.0, |c, d| c.strength += d),
            ("attack_power", 40.0, |c, d| c.gear_attack_power += d),
            ("crit_percent", 1.0, |c, d| c.gear_crit_percent += d),
            ("hit_percent", 1.0, |c, d| c.gear_hit_percent += d),
            ("dodge_reduction_percent", 1.0, |c, d| {
                c.gear_dodge_reduction_percent += d
            }),
        ]
    }
}

/// The Balance druid: the mage's spell sheet with the druid's own constants.
fn moonkin(
    data: &ClassData,
    c: &Character,
    a: crate::stats::Attributes,
    t: &crate::talents::TalentBonuses,
    used: &mut Usage,
) -> Result<Stats, String> {
    let mut v = |name: &str| data.value(used, name);
    let diff = c.target_level_diff as f64;
    // Spell crit: intellect and base crit lose 1% per level of the target; crit from
    // gear, talents and racials loses extra.
    let bonus_crit = (c.gear_crit_percent + a.racials.crit_percent + t.crit_percent
        - v("crit_gear_suppression_per_level")? * diff)
        .max(0.0);
    let crit_percent = (v("base_spell_crit_percent")?
        + a.intellect / v("intellect_per_spell_crit_percent")?
        + bonus_crit
        - v("crit_suppression_per_level")? * diff)
        .max(0.0);
    // Spell hit table: miss chance by level difference, 3 and above share a row.
    let row = c.target_level_diff.min(3);
    let base_miss = v(&format!("spell_miss_percent_diff_{row}"))?;
    let hit = c.gear_hit_percent + a.racials.hit_percent + t.hit_percent;
    let floor = v("spell_miss_floor_percent")?.min(base_miss);
    let miss_percent = (base_miss - hit).max(floor);
    let haste = (1.0 + a.racials.haste_percent / 100.0) * (1.0 + c.gear_haste_percent / 100.0);
    Ok(Stats {
        strength: a.strength,
        agility: a.agility,
        stamina: a.stamina,
        intellect: a.intellect,
        spirit: a.spirit,
        health: a.health,
        mana: a.mana,
        // No weapon: a moonkin only casts.
        weapon: Weapon {
            min_damage: 0.0,
            max_damage: 0.0,
            speed: 2.0,
            dagger: false,
            kind: String::new(),
        },
        ammo_dps: 0.0,
        attack_power: 0.0,
        crit_percent,
        miss_percent,
        hit_cap_percent: base_miss - floor,
        hit_percent: hit,
        sheet_crit_percent: 0.0, // set by derive_stats
        spell_power: c.gear_spell_power,
        spell_crit_percent: 0.0,
        attack_interval: 2.0 / haste,
        haste,
        gaps: Vec::new(),
        melee: None,
        energy: None,
    })
}
