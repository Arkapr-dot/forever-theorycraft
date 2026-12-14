//! Hunter stat derivation (M1).

use crate::data::{Gap, HunterData, Usage};
use crate::sim::Fight;
use serde::{Deserialize, Serialize};

/// A character as read from its character sheet and gear.
///
/// `agility` is the sheet total. The `gear_*` fields are bonuses from gear
/// and buffs only, so no contribution is counted twice.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Character {
    pub name: String,
    pub level: u32,
    pub agility: f64,
    #[serde(default)]
    pub gear_ranged_attack_power: f64,
    #[serde(default)]
    pub gear_crit_percent: f64,
    #[serde(default)]
    pub gear_hit_percent: f64,
    /// Ranged weapon skill; 300 is the cap for a level 60 character.
    #[serde(default = "default_skill")]
    pub weapon_skill: f64,
    pub weapon: Weapon,
    #[serde(default)]
    pub ammo_dps: f64,
    #[serde(default)]
    pub quiver_haste_percent: f64,
    #[serde(default)]
    pub target_level_diff: u32,
    #[serde(default)]
    pub mana: f64,
    #[serde(default)]
    pub mp5: f64,
    /// Ability names in priority order.
    #[serde(default)]
    pub rotation: Vec<String>,
    #[serde(default)]
    pub fight: Fight,
}

fn default_skill() -> f64 {
    300.0
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Weapon {
    pub min_damage: f64,
    pub max_damage: f64,
    /// Seconds between shots before haste.
    pub speed: f64,
}

impl Character {
    pub fn from_json(text: &str) -> Result<Self, String> {
        serde_json::from_str(text).map_err(|e| format!("invalid character: {e}"))
    }
}

/// Derived ranged stats. Percentages are 0 to 100.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct HunterStats {
    pub ranged_attack_power: f64,
    /// Crit chance against the chosen target, after level suppression.
    pub crit_percent: f64,
    /// Miss chance against the chosen target, after hit.
    pub miss_percent: f64,
    /// Hit needed to reach 0% miss against the chosen target.
    pub hit_cap_percent: f64,
    /// Seconds between Auto Shots after quiver haste.
    pub attack_interval: f64,
    /// Non-verified values this result used.
    pub gaps: Vec<Gap>,
}

pub fn derive_hunter_stats(data: &HunterData, c: &Character) -> Result<HunterStats, String> {
    if c.level == 0 {
        return Err("level must be at least 1".into());
    }
    if c.weapon.speed <= 0.0 {
        return Err("weapon speed must be above 0".into());
    }
    if c.weapon.min_damage > c.weapon.max_damage {
        return Err("weapon minimum damage is above its maximum".into());
    }

    let v = &data.values;
    let mut used = Usage::default();
    let diff = c.target_level_diff as f64;

    let ranged_attack_power = used.read("rap_per_level", &v.rap_per_level) * c.level as f64
        + used.read("rap_per_agility", &v.rap_per_agility) * c.agility
        + used.read("rap_offset", &v.rap_offset)
        + c.gear_ranged_attack_power;

    // Level suppression: all crit loses 1% per level, crit from gear loses extra.
    let gear_crit = (c.gear_crit_percent
        - used.read(
            "crit_gear_suppression_per_level",
            &v.crit_gear_suppression_per_level,
        ) * diff)
        .max(0.0);
    let crit_percent = (used.read("base_crit_percent", &v.base_crit_percent)
        + c.agility / used.read("agility_per_crit_percent", &v.agility_per_crit_percent)
        + gear_crit
        - used.read("crit_suppression_per_level", &v.crit_suppression_per_level) * diff)
        .max(0.0);

    // Attack table: defense is 5 per target level; skill closes the gap.
    let defense = (c.level as f64 + diff) * 5.0;
    let gap = defense - c.weapon_skill;
    let per_point = if gap <= *used.read("hit_suppression_gap", &v.hit_suppression_gap) {
        *used.read("miss_per_skill_gap_near", &v.miss_per_skill_gap_near)
    } else {
        *used.read("miss_per_skill_gap_far", &v.miss_per_skill_gap_far)
    };
    let base_miss =
        (used.read("base_miss_percent", &v.base_miss_percent) + gap * per_point).max(0.0);
    let suppression = ((gap - v.hit_suppression_gap.value)
        * used.read("hit_suppression_per_skill", &v.hit_suppression_per_skill))
    .max(0.0);
    let hit_cap_percent = base_miss + suppression;
    let miss_percent = (base_miss - (c.gear_hit_percent - suppression).max(0.0)).max(0.0);

    let attack_interval = c.weapon.speed / (1.0 + c.quiver_haste_percent / 100.0);

    Ok(HunterStats {
        ranged_attack_power,
        crit_percent,
        miss_percent,
        hit_cap_percent,
        attack_interval,
        gaps: used.into_gaps(),
    })
}
