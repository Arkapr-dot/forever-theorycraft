//! Hunter stat derivation (M1).

use crate::data::{HunterData, Usage};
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
    pub weapon: Weapon,
    #[serde(default)]
    pub ammo_dps: f64,
    #[serde(default)]
    pub quiver_haste_percent: f64,
    #[serde(default)]
    pub target_level_diff: usize,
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
    pub crit_percent: f64,
    pub miss_percent: f64,
    /// Seconds between Auto Shots after quiver haste.
    pub attack_interval: f64,
    /// Names of the placeholder values this result used.
    pub placeholders: Vec<String>,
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

    let ranged_attack_power = used.read("rap_per_level", &v.rap_per_level) * c.level as f64
        + used.read("rap_per_agility", &v.rap_per_agility) * c.agility
        + used.read("rap_offset", &v.rap_offset)
        + c.gear_ranged_attack_power;

    let crit_percent = used.read("base_crit_percent", &v.base_crit_percent)
        + c.agility / used.read("agility_per_crit_percent", &v.agility_per_crit_percent)
        + c.gear_crit_percent;

    let miss_table = used.read("miss_percent_by_level_diff", &v.miss_percent_by_level_diff);
    let base_miss = *miss_table.get(c.target_level_diff).ok_or_else(|| {
        format!(
            "target_level_diff {} is outside the miss table (0 to {})",
            c.target_level_diff,
            miss_table.len().saturating_sub(1)
        )
    })?;
    let miss_percent = (base_miss - c.gear_hit_percent).max(0.0);

    let attack_interval = c.weapon.speed / (1.0 + c.quiver_haste_percent / 100.0);

    Ok(HunterStats {
        ranged_attack_power,
        crit_percent,
        miss_percent,
        attack_interval,
        placeholders: used.into_placeholders(),
    })
}
