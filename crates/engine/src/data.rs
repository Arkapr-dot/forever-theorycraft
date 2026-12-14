//! Game data files: every number is tagged `verified` or `placeholder`.

use serde::Deserialize;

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

    pub fn into_placeholders(self) -> Vec<String> {
        self.placeholders
    }
}
