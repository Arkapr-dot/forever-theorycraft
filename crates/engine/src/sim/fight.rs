//! Fight settings: duration, boss level and armor, and the windows in which the target can be hit.

use super::*;

/// Fight settings, read from the character file.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields, default)]
pub struct Fight {
    pub duration_seconds: f64,
    pub target_armor: f64,
    pub iterations: u32,
    pub seed: u64,
    /// Share of normal damage the character can deal over time, for boss
    /// phases (an airborne boss, a landing). Empty means always full damage.
    pub uptime: Vec<UptimeWindow>,
    /// Share of the first cast-time ability in the rotation (0 to 100) that is
    /// cast before the pull: at 50 a 2 s cast lands 1 s into the fight.
    pub precast_percent: f64,
    /// Extra targets in reach (adds next to the boss), piecewise like `uptime`:
    /// from the previous window's end until `until_seconds`. Empty means the boss alone.
    pub targets: Vec<TargetWindow>,
    /// The damage the EP calculator and the rotation search maximise.
    pub goal: Goal,
    /// Seconds until the first energy tick; empty means a random point in the
    /// first interval, drawn per fight.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub energy_tick_phase: Option<f64>,
    /// The target's armor before its debuffs are all on (Sunder Armor builds its
    /// stacks): from the previous step's end until `until_seconds`. After the
    /// last step, `target_armor`. `apply_buffs` fills it from the debuff timings.
    #[serde(skip)]
    pub armor_ramp: Vec<ArmorStep>,
    /// The raid armor debuffs that belong to an `exclusive` group (Sunder Armor),
    /// already counted in `target_armor`: a debuff of the character's own in the same
    /// group (Expose Armor) replaces them while it is larger.
    #[serde(skip)]
    pub armor_groups: Vec<GroupArmor>,
    /// The boss's creature type (`Dragonkin`, `humanoid`, ...; case does not matter):
    /// attack power against it counts.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub creature_type: Option<String>,
}

/// From the previous step's end (or 0) until `until_seconds`, the target has `armor`.
#[derive(Debug, Clone, PartialEq)]
pub struct ArmorStep {
    pub until_seconds: f64,
    pub armor: f64,
}

/// A share of an exclusive raid armor debuff and when it lands.
#[derive(Debug, Clone, PartialEq)]
pub struct GroupArmor {
    pub group: String,
    pub at_seconds: f64,
    pub armor: f64,
}

/// The damage that counts for EP and the rotation search.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Goal {
    /// The boss and its adds, as Warcraft Logs counts damage done.
    #[default]
    AllTargets,
    /// The boss alone.
    Boss,
}

impl Fight {
    /// Whether the boss is of creature type `kind`, in any letter case.
    pub fn is_creature(&self, kind: &str) -> bool {
        self.creature_type
            .as_deref()
            .is_some_and(|t| t.eq_ignore_ascii_case(kind))
    }

    /// One fight's damage per second toward the goal.
    pub(crate) fn goal_dps(&self, r: &RunOut) -> f64 {
        match self.goal {
            Goal::AllTargets => (r.total + r.adds) / self.duration_seconds,
            Goal::Boss => r.total / self.duration_seconds,
        }
    }
}

/// From the previous window's end (or 0) until `until_seconds`, `extra_targets`
/// adds stand in reach of abilities that hit several targets.
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct TargetWindow {
    pub until_seconds: f64,
    pub extra_targets: u32,
}

/// What the character can do in a boss phase.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Access {
    /// Everything: swings, abilities and procs.
    #[default]
    All,
    /// Only ranged attacks: ranged abilities, a ranged auto attack and Shoot
    /// (Onyxia in the air). No melee swings or melee abilities.
    Ranged,
    /// Nothing (pull delay, landing, fear, running out). Running damage over
    /// time keeps ticking.
    None,
}

pub(super) fn one() -> f64 {
    1.0
}

pub(super) fn is_one(x: &f64) -> bool {
    *x == 1.0
}

pub(super) fn is_all(a: &Access) -> bool {
    *a == Access::All
}

/// From the previous window's end (or 0) until `until_seconds`, the character
/// has `access`, and every hit that lands is multiplied by `damage_factor`
/// (2 for a target taking double damage). After the last window: full access,
/// factor 1. An older file's window with factor 0 means no access.
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct UptimeWindow {
    pub until_seconds: f64,
    #[serde(default = "one", skip_serializing_if = "is_one")]
    pub damage_factor: f64,
    #[serde(default, skip_serializing_if = "is_all")]
    pub access: Access,
}

impl UptimeWindow {
    /// A window with `access` and no damage multiplier.
    pub fn new(until_seconds: f64, access: Access) -> Self {
        Self {
            until_seconds,
            damage_factor: 1.0,
            access,
        }
    }

    /// A window with full access in which hits deal `damage_factor` times their damage.
    pub fn factor(until_seconds: f64, damage_factor: f64) -> Self {
        Self {
            until_seconds,
            damage_factor,
            access: Access::All,
        }
    }

    /// What the window allows; an older window with factor 0 allows nothing.
    pub fn access(&self) -> Access {
        if self.damage_factor <= 0.0 {
            Access::None
        } else {
            self.access
        }
    }
}

impl Default for Fight {
    fn default() -> Self {
        Self {
            duration_seconds: 180.0,
            target_armor: 0.0,
            iterations: 1000,
            seed: 1,
            uptime: Vec::new(),
            precast_percent: 0.0,
            targets: Vec::new(),
            goal: Goal::AllTargets,
            energy_tick_phase: None,
            armor_ramp: Vec::new(),
            armor_groups: Vec::new(),
            creature_type: None,
        }
    }
}

impl Fight {
    /// Adds in reach at time `t`.
    pub fn extra_targets(&self, t: f64) -> u32 {
        self.targets
            .iter()
            .find(|w| t < w.until_seconds - EPS)
            .map_or(0, |w| w.extra_targets)
    }

    /// The window at time `t`, if any. At the fight's last moment the window
    /// that runs to the end still holds, so held actions don't all fire there.
    pub(super) fn window(&self, t: f64) -> Option<&UptimeWindow> {
        let t = t.min(self.duration_seconds - 2.0 * EPS);
        self.uptime.iter().find(|w| t < w.until_seconds - EPS)
    }

    /// Damage multiplier at time `t` (1 outside the windows).
    pub fn damage_factor(&self, t: f64) -> f64 {
        // An older window's factor 0 means no access, not a multiplier.
        self.window(t).map_or(1.0, |w| {
            if w.damage_factor > 0.0 {
                w.damage_factor
            } else {
                1.0
            }
        })
    }

    /// What the character can do at time `t`.
    pub fn access(&self, t: f64) -> Access {
        self.window(t).map_or(Access::All, UptimeWindow::access)
    }

    /// The first time from `t` on whose access passes `keep`; infinity when a
    /// window that fails it runs to the fight's end.
    pub fn first_time_with(&self, t: f64, keep: impl Fn(Access) -> bool) -> f64 {
        let at = self.first_time_with_inner(t, keep);
        if at > t + EPS && at >= self.duration_seconds - EPS {
            f64::INFINITY
        } else {
            at
        }
    }

    pub(super) fn first_time_with_inner(&self, t: f64, keep: impl Fn(Access) -> bool) -> f64 {
        let mut at = t;
        let mut start = 0.0_f64;
        for w in &self.uptime {
            if w.until_seconds > at + EPS && start <= at + EPS && !keep(w.access()) {
                at = w.until_seconds;
            }
            start = start.max(w.until_seconds);
        }
        at
    }

    /// The next window edge after `t`, or infinity.
    pub fn next_edge(&self, t: f64) -> f64 {
        self.uptime
            .iter()
            .map(|w| w.until_seconds)
            .find(|&u| u > t + EPS)
            .unwrap_or(f64::INFINITY)
    }

    /// Seconds from `a` to `b` in which the target can be hit at all (any
    /// access but `none`).
    pub fn hittable_seconds(&self, a: f64, b: f64) -> f64 {
        self.seconds_with(a, b, |x| x != Access::None)
    }

    /// Seconds from `a` to `b` whose access matches `keep`.
    pub(super) fn seconds_with(&self, a: f64, b: f64, keep: impl Fn(Access) -> bool) -> f64 {
        let mut sum = 0.0;
        let mut start = 0.0_f64;
        for w in &self.uptime {
            let (lo, hi) = (start.max(a), w.until_seconds.min(b));
            if hi > lo && keep(w.access()) {
                sum += hi - lo;
            }
            start = start.max(w.until_seconds);
        }
        sum + if keep(Access::All) {
            (b - start.max(a)).max(0.0)
        } else {
            0.0
        }
    }

    /// The pull: the end of the no-access opening (Onyxia's first seconds), else 0.
    pub fn pull_seconds(&self) -> f64 {
        let mut open = 0.0;
        for w in &self.uptime {
            if w.access() != Access::None {
                break;
            }
            open = w.until_seconds;
        }
        open
    }

    /// Share of the fight with access `access`, 0 to 1.
    pub fn access_share(&self, access: Access) -> f64 {
        let end = self.duration_seconds;
        if end > 0.0 {
            self.seconds_with(0.0, end, |x| x == access) / end
        } else {
            0.0
        }
    }
}
