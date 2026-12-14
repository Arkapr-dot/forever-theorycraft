//! Game data files: every number carries a status and, when known, a source.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// How far a game number can be trusted.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    /// Checked in WoW Forever (tooltip, combat log or test).
    Verified,
    /// Taken from a linked public source, not yet checked in game.
    Sourced,
    /// Sources disagree; needs a check in game.
    Conflict,
    /// A guess, to be replaced once found or measured.
    Placeholder,
}

/// One game number with its status.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Tagged<T> {
    pub value: T,
    pub status: Status,
    #[serde(default)]
    pub source: String,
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
    pub rap_damage_divisor: Tagged<f64>,
    pub rap_normalized_speed: Tagged<f64>,
    pub crit_damage_multiplier: Tagged<f64>,
    pub base_miss_percent: Tagged<f64>,
    pub miss_per_skill_gap_near: Tagged<f64>,
    pub miss_per_skill_gap_far: Tagged<f64>,
    pub hit_suppression_gap: Tagged<f64>,
    pub hit_suppression_per_skill: Tagged<f64>,
    pub crit_suppression_per_level: Tagged<f64>,
    pub crit_gear_suppression_per_level: Tagged<f64>,
    pub armor_constant_base: Tagged<f64>,
    pub armor_constant_per_level: Tagged<f64>,
    pub gcd_seconds: Tagged<f64>,
    pub mana_tick_seconds: Tagged<f64>,
    pub lone_wolf_damage_percent: Tagged<f64>,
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
    /// Scales attack power with the normalized weapon speed, not the real one.
    #[serde(default)]
    pub normalized_speed: bool,
    #[serde(default)]
    pub flat_damage: f64,
    #[serde(default)]
    pub rap_coefficient: f64,
    #[serde(default)]
    pub armor_applies: bool,
    #[serde(default)]
    pub can_crit: bool,
    /// Casting this stops Auto Shot (false in Forever).
    #[serde(default)]
    pub blocks_auto_shot: bool,
    #[serde(default)]
    pub resets_auto_shot: bool,
    /// Abilities with the same group name share one cooldown.
    #[serde(default)]
    pub cooldown_group: Option<String>,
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
    /// Share of ranged attack power added over the whole duration.
    #[serde(default)]
    pub rap_total_coefficient: f64,
    #[serde(default)]
    pub can_crit: bool,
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

/// One non-verified value a result depends on.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Gap {
    pub name: String,
    pub status: Status,
    pub source: String,
}

/// Reads tagged values and remembers which non-verified ones a result used.
#[derive(Debug, Default)]
pub struct Usage {
    gaps: Vec<Gap>,
}

impl Usage {
    pub fn read<'a, T>(&mut self, name: &str, tagged: &'a Tagged<T>) -> &'a T {
        if tagged.status != Status::Verified && !self.gaps.iter().any(|g| g.name == name) {
            self.gaps.push(Gap {
                name: name.to_string(),
                status: tagged.status,
                source: tagged.source.clone(),
            });
        }
        &tagged.value
    }

    pub fn add(&mut self, gaps: &[Gap]) {
        for g in gaps {
            if !self.gaps.iter().any(|x| x.name == g.name) {
                self.gaps.push(g.clone());
            }
        }
    }

    pub fn into_gaps(self) -> Vec<Gap> {
        self.gaps
    }
}
