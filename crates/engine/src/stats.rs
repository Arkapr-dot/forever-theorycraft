//! Characters and derived stats, shared by every class.

use crate::classes::rules_for;
use crate::data::{ClassData, Gap, Usage};
use crate::sim::Fight;
use serde::{Deserialize, Serialize};

/// A character as read from its character sheet and gear.
///
/// Primary stats are sheet totals. The `gear_*` fields are bonuses from gear
/// and buffs only, so no contribution is counted twice. A class reads only the
/// fields it uses.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Character {
    /// Class id, matching `data/<class>/class.json`. Older files have none and are hunters.
    #[serde(default = "default_class")]
    pub class: String,
    pub name: String,
    pub level: u32,
    #[serde(default)]
    pub agility: f64,
    #[serde(default)]
    pub strength: f64,
    #[serde(default)]
    pub intellect: f64,
    #[serde(default)]
    pub spirit: f64,
    #[serde(default, alias = "gear_ranged_attack_power")]
    pub gear_attack_power: f64,
    #[serde(default)]
    pub gear_crit_percent: f64,
    #[serde(default)]
    pub gear_hit_percent: f64,
    /// Weapon skill; 300 is the cap for a level 60 character.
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

fn default_class() -> String {
    "hunter".into()
}

fn default_skill() -> f64 {
    300.0
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Weapon {
    pub min_damage: f64,
    pub max_damage: f64,
    /// Seconds between attacks before haste.
    pub speed: f64,
}

impl Character {
    pub fn from_json(text: &str) -> Result<Self, String> {
        serde_json::from_str(text).map_err(|e| format!("invalid character: {e}"))
    }
}

/// Derived combat stats. Percentages are 0 to 100.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Stats {
    pub attack_power: f64,
    /// Crit chance against the chosen target, after level suppression.
    pub crit_percent: f64,
    /// Miss chance against the chosen target, after hit.
    pub miss_percent: f64,
    /// Hit needed to reach 0% miss against the chosen target.
    pub hit_cap_percent: f64,
    /// Seconds between auto attacks after haste from gear.
    pub attack_interval: f64,
    /// Non-verified values this result used.
    pub gaps: Vec<Gap>,
}

/// Derives stats with the rules of the character's class.
pub fn derive_stats(data: &ClassData, c: &Character) -> Result<Stats, String> {
    if data.class != c.class {
        return Err(format!(
            "character is a {} but the data file is for {}",
            c.class, data.class
        ));
    }
    if c.level == 0 {
        return Err("level must be at least 1".into());
    }
    if c.weapon.speed <= 0.0 {
        return Err("weapon speed must be above 0".into());
    }
    if c.weapon.min_damage > c.weapon.max_damage {
        return Err("weapon minimum damage is above its maximum".into());
    }
    let mut used = Usage::default();
    let mut s = rules_for(&c.class)?.derive_stats(data, c, &mut used)?;
    s.gaps = used.into_gaps();
    Ok(s)
}
