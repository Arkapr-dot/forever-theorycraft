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

/// One class's game rules, loaded from `data/<class>/class.json`.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ClassData {
    pub class: String,
    pub game_build: String,
    pub auto_attack: AutoAttack,
    /// Numbers the class rules read by name; see `ClassData::value`.
    pub values: BTreeMap<String, Tagged<f64>>,
    #[serde(default)]
    pub abilities: BTreeMap<String, Tagged<Ability>>,
    /// Base attributes per playable race, from `scripts/import_base_stats.py`.
    #[serde(default)]
    pub races: BTreeMap<String, RaceData>,
    /// Talent trees from `data/<class>/talents.json`, attached by the caller.
    #[serde(default)]
    pub talents: Option<crate::talents::TalentTree>,
}

/// Base stats of one race for this class, without gear or talents.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RaceData {
    #[serde(default)]
    pub racials: Racials,
    pub status: Status,
    #[serde(default)]
    pub source: String,
    #[serde(default)]
    pub note: String,
    /// Index 0 is level 1: strength, agility, stamina, intellect, spirit, base health, base mana.
    pub levels: Vec<[f64; 7]>,
}

/// Passive racial bonuses that change stats.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Racials {
    pub crit_percent: f64,
    pub hit_percent: f64,
    pub haste_percent: f64,
    pub spirit_percent: f64,
}

/// The white-damage attack that runs on its own timer (Auto Shot, melee swings).
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AutoAttack {
    pub name: String,
    /// Game icon name, for display.
    #[serde(default)]
    pub icon: Option<String>,
    #[serde(default)]
    pub ranged: bool,
    /// Adds ammo damage per second times weapon speed.
    #[serde(default)]
    pub uses_ammo: bool,
}

/// An ability. Times are seconds; damage is before modifiers.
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
    /// Usable only with at least one rank of this talent; without it the rotation skips it.
    #[serde(default)]
    pub talent: Option<String>,
    /// Higher ranks the character trains by level; the highest rank at or below the level wins.
    #[serde(default)]
    pub ranks: Vec<AbilityRank>,
    /// Game icon name, for display.
    #[serde(default)]
    pub icon: Option<String>,
}

/// A trained rank of an ability: from `level` on, `flat_damage` replaces the base value.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AbilityRank {
    pub level: u32,
    pub flat_damage: f64,
}

impl Ability {
    /// Bonus damage at `level`: the highest trained rank, else the base value.
    pub fn flat_damage_at(&self, level: u32) -> f64 {
        self.ranks
            .iter()
            .filter(|r| r.level <= level)
            .max_by_key(|r| r.level)
            .map_or(self.flat_damage, |r| r.flat_damage)
    }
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

impl ClassData {
    pub fn from_json(text: &str) -> Result<Self, String> {
        serde_json::from_str(text).map_err(|e| format!("invalid class data: {e}"))
    }

    /// Attaches the class's talent trees (`talents.json`).
    pub fn with_talents_json(mut self, text: &str) -> Result<Self, String> {
        self.talents =
            Some(serde_json::from_str(text).map_err(|e| format!("invalid talent data: {e}"))?);
        Ok(self)
    }

    /// Reads a named value and records it in `used` unless it is verified.
    pub fn value(&self, used: &mut Usage, name: &str) -> Result<f64, String> {
        let tagged = self
            .values
            .get(name)
            .ok_or_else(|| format!("{} data is missing the value `{name}`", self.class))?;
        Ok(*used.read(name, tagged))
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

    /// Records a non-verified fact that is not a single tagged value, such as a race's base stats.
    pub fn note(&mut self, name: &str, status: Status, source: &str) {
        if status != Status::Verified && !self.gaps.iter().any(|g| g.name == name) {
            self.gaps.push(Gap {
                name: name.to_string(),
                status,
                source: source.to_string(),
            });
        }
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
