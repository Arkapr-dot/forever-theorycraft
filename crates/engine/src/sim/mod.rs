//! Event-driven combat simulation, the same for every class.

use crate::data::{Ability, AutoAttack, ClassData, Gap, OnHitProc, Status, Usage};
use crate::items::OnUse;
use crate::melee::melee_table;
use crate::stats::{Character, Stats, Weapon, derive_stats};
use crate::talents::{ComboChance, EffectKind, TriggerEvent, TriggeredEffect, talent_bonuses};
use serde::{Deserialize, Serialize};
use std::cell::Cell;

mod attacks;
mod effects;
mod fight;
mod model;
mod pick;
mod run;
mod table;

use effects::*;
pub use fight::{
    Access, AddPlan, AddTarget, ArmorStep, BossAttacks, Fight, Goal, GroupArmor, TargetWindow,
    UptimeWindow,
};
pub(crate) use model::Model;
use model::*;
use pick::*;
use run::AddHp;
pub(crate) use run::RunOut;
use table::*;

const EPS: f64 = 1e-9;
/// Rotation policy, not a game number: Preparation waits until another ability has
/// at least this many seconds of its cooldown left.
const PREPARATION_WAIT: f64 = 60.0;
/// Seconds of cooldown a Frost spell must have left for Cold Snap to be used (assumed).
const COLD_SNAP_WAIT: f64 = 4.0;
/// Events kept from the first fight: enough for a long fight with fast melee and poisons.
const LOG_LIMIT: usize = 6000;
const MANA_SAMPLE_SECONDS: f64 = 5.0;
/// Width of one DPS timeline bucket.
pub const TIMELINE_SECONDS: f64 = 5.0;

/// Counts finished fights and passes `(done, total)` to a callback about 100
/// times per job, so a caller can show progress without slowing the fights.
pub struct Progress<'a> {
    done: u64,
    total: u64,
    every: u64,
    report: &'a mut dyn FnMut(u64, u64),
}

impl<'a> Progress<'a> {
    pub fn new(total: u64, report: &'a mut dyn FnMut(u64, u64)) -> Self {
        Self {
            done: 0,
            total,
            every: (total / 100).max(1),
            report,
        }
    }

    /// Counts `n` fights taken from the cache.
    pub(crate) fn advance(&mut self, n: u64) {
        self.done += n;
        (self.report)(self.done, self.total);
    }

    fn fight(&mut self) {
        self.done += 1;
        if self.done % self.every == 0 || self.done == self.total {
            (self.report)(self.done, self.total);
        }
    }
}

/// Result row of the bleed that crits start (Deep Wounds).
const BLEED_ON_CRIT_NAME: &str = "Deep Wounds";

/// Mixed into a fight's seed for the energy tick phase.
const ENERGY_PHASE_SEED: u64 = 0xd1b5_4a32_d192_ed03;
/// Mixed into a fight's seed for the rage a shapeshift gives before the pull.
const SHIFT_SEED: u64 = 0x5f1c_7a39_e2b4_6d85;

/// Averaged results of all simulated fights.
#[derive(Debug, Clone, Serialize)]
pub struct SimResult {
    /// Talents the character took that change nothing in the simulation, as
    /// "Name: why".
    pub talents_not_simulated: Vec<String>,
    pub iterations: u32,
    pub duration_seconds: f64,
    /// Damage to the boss per second.
    pub dps_mean: f64,
    pub dps_std_dev: f64,
    /// Damage to the boss and to adds per second; equals `dps_mean` without adds.
    pub total_dps_mean: f64,
    /// Seconds in which the damage the goal counts can be done: the boss or an
    /// add can be hit (goal `all_targets`), or the boss itself (goal `boss`).
    pub active_seconds: f64,
    /// Share of the fight with full access (every ability), in percent.
    pub uptime_percent: f64,
    /// Share of the fight in which only ranged attacks are possible, in percent.
    pub ranged_only_percent: f64,
    /// Actions per minute: rotation abilities used, not the automatic attack.
    pub apm: f64,
    /// Mean DPS of all fights in each `TIMELINE_SECONDS` bucket; the last
    /// bucket divides by its real width.
    pub dps_timeline: Vec<f64>,
    pub stats: Stats,
    /// Damage sources, the auto attack first, then the rotation in priority order.
    pub sources: Vec<SourceResult>,
    /// The sources' damage added up by school (physical, holy, fire, ...) and by kind
    /// (direct, dot, bleed, ...), in label order; a source with no label counts as "unlabeled".
    pub by_school: Vec<DamageGroup>,
    pub by_kind: Vec<DamageGroup>,
    pub gaps: Vec<Gap>,
    /// Events of the first fight, capped at 300 entries.
    pub log: Vec<LogEntry>,
    /// Mana of the first fight every 5 seconds.
    pub mana: Vec<ManaPoint>,
    /// Buffs from the rotation, then talent effects, with their mean uptime.
    pub buffs: Vec<BuffUptime>,
}

#[derive(Debug, Clone, Serialize)]
pub struct BuffUptime {
    pub name: String,
    /// Share of the fight the buff is active, in percent.
    pub uptime_percent: f64,
}

/// Damage of the sources that share a school or a kind.
#[derive(Debug, Clone, Serialize)]
pub struct DamageGroup {
    pub name: String,
    /// Damage to the boss per fight.
    pub damage: f64,
    pub dps: f64,
    /// Damage to adds per fight.
    pub add_damage: f64,
    /// Share of all damage (boss and adds), in percent.
    pub share_percent: f64,
}

const SCHOOL_ORDER: [&str; 7] = [
    "physical", "holy", "fire", "frost", "shadow", "nature", "arcane",
];
const KIND_ORDER: [&str; 11] = [
    "direct",
    "dot",
    "bleed",
    "channel",
    "auto_attack",
    "weapon_proc",
    "item_proc",
    "pet",
    "totem",
    "trap",
    "other",
];

/// Adds up `sources` by the label `key` picks, in `order` (labels outside it, and sources
/// without one, last as "unlabeled").
fn group_damage(
    sources: &[SourceResult],
    order: &[&str],
    key: impl Fn(&SourceResult) -> Option<&str>,
    d: f64,
) -> Vec<DamageGroup> {
    let total: f64 = sources.iter().map(|s| s.damage + s.add_damage).sum();
    let mut names: Vec<&str> = order.to_vec();
    names.push("unlabeled");
    names
        .into_iter()
        .filter_map(|n| {
            let mut found = false;
            let (mut damage, mut add) = (0.0, 0.0);
            for s in sources {
                let k = key(s).filter(|k| order.contains(k)).unwrap_or("unlabeled");
                if k == n {
                    found = true;
                    damage += s.damage;
                    add += s.add_damage;
                }
            }
            found.then(|| DamageGroup {
                name: n.to_string(),
                damage,
                dps: damage / d,
                add_damage: add,
                share_percent: if total > 0.0 {
                    100.0 * (damage + add) / total
                } else {
                    0.0
                },
            })
        })
        .collect()
}

/// Per-fight averages for one damage source.
#[derive(Debug, Clone, Default, Serialize)]
pub struct SourceResult {
    pub name: String,
    /// What its damage is (physical, holy, ...) and what kind of source it is (direct, dot,
    /// bleed, ...), from the data tables; absent for a source the data has no label for.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub school: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub kind: Option<String>,
    /// Damage to the boss per fight.
    pub damage: f64,
    pub dps: f64,
    /// Damage to adds per fight.
    pub add_damage: f64,
    /// Share of all damage (boss and adds), in percent.
    pub share_percent: f64,
    pub casts: f64,
    pub hits: f64,
    pub crits: f64,
    pub misses: f64,
    pub ticks: f64,
    pub dodges: f64,
    pub glances: f64,
}

#[derive(Debug, Clone, Serialize)]
pub struct LogEntry {
    pub time: f64,
    pub source: String,
    pub event: String,
    pub damage: f64,
    /// For a buff: when it runs out, unless it is refreshed first.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub until: Option<f64>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ManaPoint {
    pub time: f64,
    pub mana: f64,
}

/// Simulates `fight.iterations` fights and averages them.
pub fn simulate(data: &ClassData, c: &Character) -> Result<SimResult, String> {
    simulate_with_progress(data, c, &mut |_, _| {})
}

/// `simulate`, reporting `(fights done, total)` to `report` as it goes.
pub fn simulate_with_progress(
    data: &ClassData,
    c: &Character,
    report: &mut dyn FnMut(u64, u64),
) -> Result<SimResult, String> {
    let model = Model::new(data, c)?;
    let runs = model.run_all(&mut Progress::new(model.fight.iterations as u64, report));
    let n = runs.len() as f64;
    let d = c.fight.duration_seconds;
    let dps: Vec<f64> = runs.iter().map(|r| r.total / d).collect();
    let (dps_mean, dps_std_dev) = mean_sd(&dps);
    let total_dps_mean = runs.iter().map(|r| (r.total + r.adds) / d).sum::<f64>() / n;

    let mut sources: Vec<SourceResult> = model
        .source_names()
        .into_iter()
        .zip(model.source_labels(data))
        .map(|(name, (school, kind))| SourceResult {
            name,
            school,
            kind,
            ..Default::default()
        })
        .collect();
    for r in &runs {
        for (s, t) in sources.iter_mut().zip(&r.tally) {
            s.damage += t.damage / n;
            s.add_damage += t.add_damage / n;
            s.casts += t.casts / n;
            s.hits += t.hits / n;
            s.crits += t.crits / n;
            s.misses += t.misses / n;
            s.ticks += t.ticks / n;
            s.dodges += t.dodges / n;
            s.glances += t.glances / n;
        }
    }
    let mut dps_timeline = vec![0.0; runs.first().map_or(0, |r| r.timeline.len())];
    for r in &runs {
        for (x, b) in dps_timeline.iter_mut().zip(&r.timeline) {
            *x += b / n;
        }
    }
    for (i, x) in dps_timeline.iter_mut().enumerate() {
        let start = i as f64 * TIMELINE_SECONDS;
        *x /= (d - start).min(TIMELINE_SECONDS);
    }
    let total: f64 = sources.iter().map(|s| s.damage + s.add_damage).sum();
    for s in &mut sources {
        s.dps = s.damage / d;
        s.share_percent = if total > 0.0 {
            100.0 * (s.damage + s.add_damage) / total
        } else {
            0.0
        };
    }

    let by_school = group_damage(&sources, &SCHOOL_ORDER, |s| s.school.as_deref(), d);
    let by_kind = group_damage(&sources, &KIND_ORDER, |s| s.kind.as_deref(), d);

    let mut buffs: Vec<BuffUptime> = Vec::new();
    // Uptime over the time the target can be hit: a buff is no use while it cannot be.
    let hittable = model.fight.hittable_seconds(0.0, d);
    let uptime = |time: &dyn Fn(&RunOut) -> f64| {
        if hittable > 0.0 {
            100.0 * runs.iter().map(|r| time(r)).sum::<f64>() / n / hittable
        } else {
            0.0
        }
    };
    for (i, (name, a)) in model.abilities.iter().enumerate() {
        if a.buff.is_some() {
            buffs.push(BuffUptime {
                name: name.clone(),
                uptime_percent: uptime(&|r| r.buff_time[i]),
            });
        }
    }
    for (k, e) in model.triggered.iter().enumerate() {
        buffs.push(BuffUptime {
            name: e.name.clone(),
            uptime_percent: uptime(&|r| r.trigger_time[k]),
        });
    }

    let first = model.run(model.fight.seed, true);
    Ok(SimResult {
        talents_not_simulated: crate::talents::not_simulated(data, c),
        iterations: model.fight.iterations,
        duration_seconds: d,
        dps_mean,
        dps_std_dev,
        total_dps_mean,
        active_seconds: match model.fight.goal {
            Goal::AllTargets => model.fight.hittable_seconds(0.0, d),
            Goal::Boss => model.fight.boss_hittable_seconds(0.0, d),
        },
        uptime_percent: 100.0 * model.fight.access_share(Access::All),
        ranged_only_percent: 100.0 * model.fight.access_share(Access::Ranged),
        dps_timeline,
        apm: sources
            .iter()
            .skip(1)
            .zip(&model.abilities)
            // An imbue (Windfury Weapon) counts its extra attacks, which are not actions.
            .filter(|(_, (_, a))| a.weapon_proc.as_ref().is_none_or(|p| p.extra_attacks == 0))
            .map(|(s, _)| s.casts)
            .sum::<f64>()
            / (d / 60.0),
        stats: model.stats.clone(),
        sources,
        by_school,
        by_kind,
        gaps: model.gaps.clone(),
        log: first.log,
        mana: first.mana,
        buffs,
    })
}

/// Which result rows (`Model::source_names` order) a goal's objective counts.
pub(crate) fn goal_mask(model: &Model, data: &ClassData, goal: &crate::goal::Goal) -> Vec<bool> {
    model
        .source_labels(data)
        .iter()
        .map(|(school, kind)| goal.counts(school.as_deref(), kind.as_deref()))
        .collect()
}

/// One fight's damage per second of the rows `mask` counts, to the boss and (goal
/// `all_targets`) to adds.
pub(crate) fn goal_dps(model: &Model, r: &RunOut, mask: &[bool]) -> f64 {
    let adds = model.fight.goal == Goal::AllTargets;
    r.tally
        .iter()
        .zip(mask)
        .filter(|(_, m)| **m)
        .map(|(t, _)| t.damage + if adds { t.add_damage } else { 0.0 })
        .sum::<f64>()
        / model.fight.duration_seconds
}

/// The `(school, kind)` labels of the result rows.
pub(crate) fn row_labels(model: &Model, data: &ClassData) -> Vec<(Option<String>, Option<String>)> {
    model.source_labels(data)
}

/// Adds one fight's damage per result row (boss, and adds for goal `all_targets`) to `rows`.
pub(crate) fn add_row_damage(model: &Model, r: &RunOut, rows: &mut [f64]) {
    let adds = model.fight.goal == Goal::AllTargets;
    for (row, t) in rows.iter_mut().zip(&r.tally) {
        *row += t.damage + if adds { t.add_damage } else { 0.0 };
    }
}

pub(crate) fn mean_sd(xs: &[f64]) -> (f64, f64) {
    let n = xs.len() as f64;
    if n == 0.0 {
        return (0.0, 0.0);
    }
    let mean = xs.iter().sum::<f64>() / n;
    let var = if n > 1.0 {
        xs.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / (n - 1.0)
    } else {
        0.0
    };
    (mean, var.sqrt())
}
