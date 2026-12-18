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
    /// What the character attacks while adds are up (windows with an `add`).
    pub adds: AddPlan,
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
    /// Seconds between an ability becoming usable and its press (reaction time
    /// and latency); 0 presses at once.
    #[serde(skip_serializing_if = "is_zero")]
    pub reaction_seconds: f64,
    /// The boss attacking the character, for what depends on damage taken (Enrage,
    /// Revenge). None means it never does.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub boss_attacks: Option<BossAttacks>,
}

/// How the boss attacks the character: no boss data has it yet, so both numbers are the
/// user's to set.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct BossAttacks {
    /// Seconds between the boss's attacks on the character.
    pub interval_seconds: f64,
    /// Share of them the character blocks, dodges or parries, in percent: those do no
    /// damage (no Enrage) and open Revenge.
    #[serde(default)]
    pub avoided_percent: f64,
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

/// What the character attacks while adds are up.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum AddPlan {
    /// The boss stays the main target; adds in reach are extra targets. Windows'
    /// `add` is ignored.
    #[default]
    Boss,
    /// An add is the main target in windows with an `add`; abilities that hit
    /// several targets also hit the boss when it stands in reach.
    Focus,
}

/// The add attacked in a window, when the fight's `adds` is `Focus`.
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct AddTarget {
    /// Levels above the character.
    pub level_diff: u32,
    pub armor: f64,
    /// Other adds next to the one attacked, for abilities that hit several targets.
    #[serde(default)]
    pub others: u32,
    /// The boss stands next to the add: an ability that hits several targets hits it first.
    #[serde(default)]
    pub boss_in_reach: bool,
    /// Maximum health of each add. With it, the character's own damage kills adds (one
    /// after another, `others + 1` in the window); without it an add dies when its
    /// window ends. The web app leaves it out: in a raid the other players kill the adds,
    /// so a window's end is the better kill time.
    #[serde(default)]
    pub health: Option<f64>,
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

pub(super) fn is_zero(x: &f64) -> bool {
    *x == 0.0
}

/// From the previous window's end (or 0) until `until_seconds`, the character
/// has `access`, and every hit that lands is multiplied by `damage_factor`
/// (2 for a target taking double damage). After the last window: full access,
/// factor 1. An older file's window with factor 0 means no access. A window may
/// also put the character on an add (`add`) or give it haste and mana regeneration
/// (a boss buff on the raid).
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct UptimeWindow {
    pub until_seconds: f64,
    #[serde(default = "one", skip_serializing_if = "is_one")]
    pub damage_factor: f64,
    #[serde(default, skip_serializing_if = "is_all")]
    pub access: Access,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub add: Option<AddTarget>,
    /// Attack speed bonus in percent while the window lasts.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub haste_percent: f64,
    /// Spirit mana regeneration bonus in percent while the window lasts (1000 is 11
    /// times); mp5 is not multiplied.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub mana_regen_percent: f64,
}

impl UptimeWindow {
    /// A window with `access` and no damage multiplier.
    pub fn new(until_seconds: f64, access: Access) -> Self {
        Self {
            until_seconds,
            damage_factor: 1.0,
            access,
            add: None,
            haste_percent: 0.0,
            mana_regen_percent: 0.0,
        }
    }

    /// A window with full access in which hits deal `damage_factor` times their damage.
    pub fn factor(until_seconds: f64, damage_factor: f64) -> Self {
        Self {
            until_seconds,
            damage_factor,
            access: Access::All,
            add: None,
            haste_percent: 0.0,
            mana_regen_percent: 0.0,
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
            adds: AddPlan::Boss,
            energy_tick_phase: None,
            armor_ramp: Vec::new(),
            armor_groups: Vec::new(),
            creature_type: None,
            reaction_seconds: 0.0,
            boss_attacks: None,
        }
    }
}

impl Fight {
    /// The add the character attacks at time `t`, if any: with `adds: focus`, or
    /// whatever the plan while the boss cannot be hit.
    pub fn add_at(&self, t: f64) -> Option<&AddTarget> {
        self.window(t)
            .filter(|w| self.on_add(w))
            .and_then(|w| w.add.as_ref())
    }

    /// The add the character attacks at `t` and the end of its run: windows that
    /// follow with the same add (split by a buff or a fear) are one run.
    pub(super) fn add_run(&self, t: f64) -> Option<(&AddTarget, f64)> {
        let i = self
            .uptime
            .iter()
            .position(|w| t.min(self.duration_seconds - 2.0 * EPS) < w.until_seconds - EPS)?;
        let w = &self.uptime[i];
        let a = w.add.as_ref().filter(|_| self.on_add(w))?;
        let end = self.uptime[i..]
            .iter()
            .take_while(|n| self.on_add(n) && n.add.as_ref() == Some(a))
            .last()
            .map_or(w.until_seconds, |n| n.until_seconds);
        Some((a, end))
    }

    /// When an add the character attacks dies without health data: at the end of its
    /// window, unless the fight ends there or the next window goes on with the same
    /// add (a window split by a buff or a fear). Adds with `health` die to damage.
    pub fn kill_times(&self) -> Vec<f64> {
        self.uptime
            .iter()
            .enumerate()
            .filter(|&(i, w)| {
                self.on_add(w)
                    && w.add.as_ref().is_some_and(|a| a.health.is_none())
                    && w.until_seconds < self.duration_seconds - EPS
                    && !self
                        .uptime
                        .get(i + 1)
                        .is_some_and(|n| self.on_add(n) && n.add == w.add)
            })
            .map(|(_, w)| w.until_seconds)
            .collect()
    }

    /// Whether the character attacks window `w`'s add: always with `adds: focus`,
    /// and with any plan while the boss itself cannot be hit (no idle time).
    fn on_add(&self, w: &UptimeWindow) -> bool {
        w.add.is_some() && (self.adds == AddPlan::Focus || w.access() == Access::None)
    }

    /// Attack speed multiplier from the window at time `t`.
    pub fn haste_at(&self, t: f64) -> f64 {
        self.window(t)
            .map_or(1.0, |w| 1.0 + w.haste_percent / 100.0)
    }

    /// Mana regeneration multiplier from the window at time `t`.
    pub fn mana_regen_at(&self, t: f64) -> f64 {
        self.window(t)
            .map_or(1.0, |w| 1.0 + w.mana_regen_percent / 100.0)
    }

    /// Targets in reach besides the main one at time `t`: on an add, the other
    /// adds and the boss when it is in reach; else the adds next to the boss.
    pub fn extra_targets(&self, t: f64) -> u32 {
        if let Some(a) = self.add_at(t) {
            return a.others + u32::from(a.boss_in_reach);
        }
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

    /// Whether an add is up at `t`, whichever target the character attacks.
    pub fn add_up(&self, t: f64) -> bool {
        self.window(t).is_some_and(|w| w.add.is_some())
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
        self.window(t)
            .map_or(Access::All, |w| self.window_access(w))
    }

    /// What window `w` allows: on an add everything.
    fn window_access(&self, w: &UptimeWindow) -> Access {
        if self.on_add(w) {
            Access::All
        } else {
            w.access()
        }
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
            if w.until_seconds > at + EPS && start <= at + EPS && !keep(self.window_access(w)) {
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

    /// Seconds from `a` to `b` in which the boss itself can be hit.
    pub fn boss_hittable_seconds(&self, a: f64, b: f64) -> f64 {
        let mut sum = 0.0;
        let mut start = 0.0_f64;
        for w in &self.uptime {
            let (lo, hi) = (start.max(a), w.until_seconds.min(b));
            if hi > lo && w.access() != Access::None {
                sum += hi - lo;
            }
            start = start.max(w.until_seconds);
        }
        sum + (b - start.max(a)).max(0.0)
    }

    /// Seconds from `a` to `b` whose access matches `keep`.
    pub(super) fn seconds_with(&self, a: f64, b: f64, keep: impl Fn(Access) -> bool) -> f64 {
        let mut sum = 0.0;
        let mut start = 0.0_f64;
        for w in &self.uptime {
            let (lo, hi) = (start.max(a), w.until_seconds.min(b));
            if hi > lo && keep(self.window_access(w)) {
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
            if self.window_access(w) != Access::None {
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
