//! Game data files: every number is tagged `verified` or `placeholder`.

use serde::Deserialize;
use std::collections::BTreeMap;

/// Where a game number comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    /// Measured in WoW Forever (tooltip, combat log or test).
    Verified,
    /// A reasonable guess, to be replaced once measured.
    Placeholder,
}

/// One game number with its status.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Tagged<T> {
    pub value: T,
    pub status: Status,
    #[serde(default)]
    pub note: String,
}

/// Hunter game rules, loaded from `data/hunter.json`.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HunterData {
    pub class: String,
    pub game_build: String,
    pub values: HunterValues,
    #[serde(default)]
    pub abilities: BTreeMap<String, Tagged<Ability>>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HunterValues {
    pub rap_per_level: Tagged<f64>,
    pub rap_per_agility: Tagged<f64>,
    pub rap_offset: Tagged<f64>,
    pub agility_per_crit_percent: Tagged<f64>,
    pub base_crit_percent: Tagged<f64>,
    pub miss_percent_by_level_diff: Tagged<Vec<f64>>,
    pub lone_wolf_damage_percent: Tagged<f64>,
    pub crit_damage_multiplier: Tagged<f64>,
    pub rap_damage_divisor: Tagged<f64>,
    pub armor_constant_base: Tagged<f64>,
    pub armor_constant_per_level: Tagged<f64>,
    pub gcd_seconds: Tagged<f64>,
    pub mana_tick_seconds: Tagged<f64>,
}

/// A hunter ability. Times are seconds; damage is before modifiers.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Ability {
    #[serde(default)]
    pub cast_time: f64,
    #[serde(default)]
    pub cooldown: f64,
    #[serde(default)]
    pub mana_cost: f64,
    #[serde(default = "yes")]
    pub on_gcd: bool,
    /// Adds a weapon damage roll, ammo and attack power, like Auto Shot.
    #[serde(default)]
    pub weapon_damage: bool,
    #[serde(default)]
    pub flat_damage: f64,
    #[serde(default)]
    pub rap_coefficient: f64,
    #[serde(default)]
    pub armor_applies: bool,
    #[serde(default)]
    pub can_crit: bool,
    #[serde(default)]
    pub resets_auto_shot: bool,
    #[serde(default)]
    pub dot: Option<Dot>,
    #[serde(default)]
    pub buff: Option<Buff>,
}

fn yes() -> bool {
    true
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Dot {
    pub total_damage: f64,
    pub duration: f64,
    pub tick_interval: f64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Buff {
    pub duration: f64,
    #[serde(default)]
    pub haste_percent: f64,
    #[serde(default)]
    pub rap_bonus: f64,
}

impl Ability {
    pub fn deals_direct_damage(&self) -> bool {
        self.weapon_damage || self.flat_damage > 0.0 || self.rap_coefficient > 0.0
    }
}

impl HunterData {
    pub fn from_json(text: &str) -> Result<Self, String> {
        serde_json::from_str(text).map_err(|e| format!("invalid hunter data: {e}"))
    }
}

/// Reads tagged values and remembers which placeholders a result used.
#[derive(Debug, Default)]
pub struct Usage {
    placeholders: Vec<String>,
}

impl Usage {
    pub fn read<'a, T>(&mut self, name: &str, tagged: &'a Tagged<T>) -> &'a T {
        if tagged.status == Status::Placeholder && !self.placeholders.iter().any(|p| p == name) {
            self.placeholders.push(name.to_string());
        }
        &tagged.value
    }

    pub fn add(&mut self, names: &[String]) {
        for n in names {
            if !self.placeholders.contains(n) {
                self.placeholders.push(n.clone());
            }
        }
    }

    pub fn into_placeholders(self) -> Vec<String> {
        self.placeholders
    }
}
