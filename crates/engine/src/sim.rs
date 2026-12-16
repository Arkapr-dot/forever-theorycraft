//! Event-driven combat simulation, the same for every class.

use crate::data::{Ability, AutoAttack, ClassData, Gap, OnHitProc, Status, Usage};
use crate::melee::melee_table;
use crate::stats::{Character, Stats, Weapon, derive_stats};
use crate::talents::{ComboChance, EffectKind, TriggerEvent, TriggeredEffect, talent_bonuses};
use serde::{Deserialize, Serialize};

const EPS: f64 = 1e-9;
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

    fn fight(&mut self) {
        self.done += 1;
        if self.done % self.every == 0 || self.done == self.total {
            (self.report)(self.done, self.total);
        }
    }
}

/// Mixed into a fight's seed for the energy tick phase.
const ENERGY_PHASE_SEED: u64 = 0xd1b5_4a32_d192_ed03;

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
}

/// From the previous step's end (or 0) until `until_seconds`, the target has `armor`.
#[derive(Debug, Clone, PartialEq)]
pub struct ArmorStep {
    pub until_seconds: f64,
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

fn one() -> f64 {
    1.0
}

fn is_one(x: &f64) -> bool {
    *x == 1.0
}

fn is_all(a: &Access) -> bool {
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
    fn window(&self, t: f64) -> Option<&UptimeWindow> {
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

    fn first_time_with_inner(&self, t: f64, keep: impl Fn(Access) -> bool) -> f64 {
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
    fn seconds_with(&self, a: f64, b: f64, keep: impl Fn(Access) -> bool) -> f64 {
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

/// Per-fight averages for one damage source.
#[derive(Debug, Clone, Default, Serialize)]
pub struct SourceResult {
    pub name: String,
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
        .map(|name| SourceResult {
            name,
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
        uptime_percent: 100.0 * model.fight.access_share(Access::All),
        ranged_only_percent: 100.0 * model.fight.access_share(Access::Ranged),
        dps_timeline,
        apm: sources
            .iter()
            .skip(1)
            .take(model.abilities.len())
            .map(|s| s.casts)
            .sum::<f64>()
            / (d / 60.0),
        stats: model.stats.clone(),
        sources,
        gaps: model.gaps.clone(),
        log: first.log,
        mana: first.mana,
        buffs,
    })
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

/// SplitMix64: small, fast and identical on every platform.
struct Rng(u64);

impl Rng {
    fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// Uniform in [0, 1).
    fn unit(&mut self) -> f64 {
        (self.next_u64() >> 11) as f64 / (1u64 << 53) as f64
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Outcome {
    Miss,
    Hit,
    Crit,
    /// Melee only: the boss dodged.
    Dodge,
    /// Melee auto attacks only: a hit for reduced damage.
    Glance,
}

/// The attack connected (not a miss or a dodge).
fn landed(o: Outcome) -> bool {
    !matches!(o, Outcome::Miss | Outcome::Dodge)
}

#[derive(Default, Clone)]
struct Tally {
    damage: f64,
    add_damage: f64,
    casts: f64,
    hits: f64,
    crits: f64,
    misses: f64,
    ticks: f64,
    dodges: f64,
    glances: f64,
}

struct DotState {
    next_tick: f64,
    ticks_left: u32,
    tick_damage: f64,
    rap_per_tick: f64,
    /// Talent damage multiplier and armor, fixed when the damage over time is applied.
    modifier: f64,
    can_crit: bool,
    /// A bleed takes extra damage while the target carries the caster's bleed debuff.
    bleed: bool,
}

/// A target marked by a stored-damage finisher (Death Mark).
struct Mark {
    until: f64,
    source: usize,
    /// Share of the damage stored (0 to 1) and the multiplier on damage over time.
    rate: f64,
    dot_multiplier: f64,
    cap: f64,
    stored: f64,
}

/// Effects of abilities that outlast their use, besides buffs and damage over time.
#[derive(Default)]
struct Extra {
    /// Energy given back by hits since the last check.
    energy_gain: f64,
    /// The bleed debuff on the target: until when and by how much in percent.
    bleed_until: f64,
    bleed_percent: f64,
    /// A sure-crit cooldown (Cold Blood) is waiting: the index of the ability that set it.
    sure_crit: Option<usize>,
    /// A window without the stealth requirement (Ghostly Strike): the ability that
    /// opened it and when it ends.
    stealth_free: Option<(usize, f64)>,
    /// Energy the next finisher costs less (Boot Knife).
    finisher_discount: f64,
}

pub(crate) struct RunOut {
    pub(crate) total: f64,
    /// Damage to adds.
    pub(crate) adds: f64,
    tally: Vec<Tally>,
    log: Vec<LogEntry>,
    /// Whether this run keeps its log (the first fight only).
    record: bool,
    mana: Vec<ManaPoint>,
    /// Damage per timeline bucket.
    timeline: Vec<f64>,
    /// Seconds each ability's buff and each talent effect was active.
    buff_time: Vec<f64>,
    trigger_time: Vec<f64>,
    end: f64,
    /// The active mark that stores damage dealt to the target.
    mark: Option<Mark>,
    /// The stacking poison on the target (Deadly Poison).
    poison_dot: Option<PoisonDot>,
    /// When each proc's buff runs out.
    proc_until: Vec<f64>,
    /// Energy restored by procs, not yet added.
    energy_gain: f64,
}

/// A stacking poison on the target: its ability, stacks, expiry and next tick.
struct PoisonDot {
    source: usize,
    stacks: u32,
    until: f64,
    next_tick: f64,
}

impl RunOut {
    /// Adds damage dealt to the target at time `t`: it is also stored by an active mark.
    fn add(&mut self, t: f64, damage: f64) {
        self.store(t, damage, false);
        self.add_raw(t, damage);
    }

    /// Adds damage over time dealt at time `t`.
    fn add_dot(&mut self, t: f64, damage: f64) {
        self.store(t, damage, true);
        self.add_raw(t, damage);
    }

    fn store(&mut self, t: f64, damage: f64, dot: bool) {
        if let Some(m) = &mut self.mark {
            if t < m.until - EPS {
                m.stored += damage * m.rate * if dot { m.dot_multiplier } else { 1.0 };
            }
        }
    }

    /// Adds damage at time `t` to the total and to its timeline bucket.
    fn add_raw(&mut self, t: f64, damage: f64) {
        self.total += damage;
        let last = self.timeline.len().saturating_sub(1);
        if let Some(b) = self
            .timeline
            .get_mut(((t / TIMELINE_SECONDS) as usize).min(last))
        {
            *b += damage;
        }
    }

    /// Starts or refreshes an effect at `t` that lasts until `new_until`, replacing
    /// what was left of the old one, and counts its time inside the fight.
    /// Only time the target can be hit counts (`Fight::hittable_seconds`).
    fn refresh(&self, fight: &Fight, covered: &mut f64, until: &mut f64, t: f64, new_until: f64) {
        let start = t.max(0.0);
        *covered -= fight.hittable_seconds(start, until.min(self.end));
        *covered += fight.hittable_seconds(start, new_until.min(self.end));
        *until = new_until;
    }

    /// Damage to adds: in the timeline (which shows all damage) but not in `total`.
    fn add_to_adds(&mut self, t: f64, damage: f64) {
        self.adds += damage;
        self.total -= damage;
        self.add_raw(t, damage);
    }
}

/// Per rotation entry: the conditions of `RotationCondition` beyond target count
/// and maximum energy, with ability ids turned into rotation indexes.
#[derive(Debug, Clone, Default)]
struct Gate {
    min_energy: f64,
    min_combo: u32,
    max_combo: u32,
    min_mana_percent: f64,
    refresh_below: f64,
    buff_up: Option<usize>,
    buff_down: Option<usize>,
    ready: Option<usize>,
    not_ready: Option<usize>,
}

/// Everything fixed for one character and data file.
pub(crate) struct Model<'a> {
    fight: &'a Fight,
    stats: Stats,
    auto: &'a AutoAttack,
    /// Abilities after talents (mana cost, cooldown).
    abilities: Vec<(String, Ability)>,
    /// Per damage source (auto attack first, then the rotation): crit and talent multipliers.
    crit_mult: Vec<f64>,
    damage_mult: Vec<f64>,
    /// Armor multipliers for the main hand and the off hand, whose weapon kind
    /// may give other talent bonuses (Hack and Slash), once every debuff is on.
    armor_mult: [f64; 2],
    /// The same while the debuffs build up: until each step's time.
    armor_ramp: Vec<(f64, [f64; 2])>,
    /// Crit bonus for the off hand over the main hand.
    off_crit_delta: f64,
    rap_divisor: f64,
    gcd: f64,
    mana_tick: f64,
    /// Mana per tick from spirit (paused within five seconds of spending
    /// mana) and from mp5 (always).
    spirit_tick: f64,
    mp5_tick: f64,
    five_second_rule: f64,
    regen_cap_percent: f64,
    regen_while_casting_percent: f64,
    triggered: Vec<TriggeredEffect>,
    gaps: Vec<Gap>,
    rap_norm_speed: f64,
    /// Energy classes: maximum, gain per tick and seconds per tick (0 maximum for other classes).
    energy_max: f64,
    energy_per_tick: f64,
    energy_tick: f64,
    /// Combo points: the most a target holds, and per ability the points a finisher waits for.
    combo_max: u32,
    min_combo: Vec<u32>,
    /// Target-count limits per rotation entry: (at least, at most).
    target_limits: Vec<(u32, u32)>,
    has_finisher: bool,
    /// Buff duration multiplier per ability (talents).
    duration_mult: Vec<f64>,
    /// Index in `abilities` of the poison on each hand [main, off]: with two
    /// poisons in the rotation and two weapons, the first coats the main hand
    /// and the second the off hand; otherwise the first coats both.
    poisons: [Option<usize>; 2],
    /// Chances on weapon hits from gear and buffs; each has a result row after the abilities.
    procs: Vec<OnHitProc>,
    /// Attack power each proc's Strength buff gives while it lasts.
    proc_attack_power: Vec<f64>,
    /// Flat seconds added to an ability's damage over time (talents).
    duration_bonus: Vec<f64>,
    /// Energy a landed hit gives back, per ability (talents included).
    energy_gain: Vec<f64>,
    /// The fight starts out of combat and stealthed.
    starts_stealthed: bool,
    /// Energy cost reduction of the first ability out of combat at full energy.
    opener_discount: f64,
    /// Always-on poison bonuses from talents: chance in points, damage in percent.
    poison_chance_bonus: f64,
    poison_damage_bonus: f64,
    /// Normalized weapon speed of the off hand.
    off_hand_norm_speed: f64,
    /// Per rotation entry: crit chance added by talents (points), the chance in
    /// percent that a crit or a landed hit adds a combo point, and the most
    /// energy it may be used at.
    crit_bonus: Vec<f64>,
    combo_on_crit: Vec<f64>,
    combo_on_hit: Vec<Vec<ComboChance>>,
    max_energy_use: Vec<f64>,
    gates: Vec<Gate>,
    /// Finishers: chance in percent to add a combo point; per point, chance and energy restored.
    finisher_combo_percent: f64,
    finisher_energy: Vec<(f64, f64)>,
    /// Chance in percent that a landed melee hit gives an extra main-hand swing.
    /// Chance in percent of an extra attack after a landed hit, by hand [main, off].
    hand_extra_attack: [f64; 2],
    /// Per rotation entry: usable while only ranged attacks are possible.
    ranged_ok: Vec<bool>,
    /// A melee class's Shoot, when it has a ranged weapon and the fight has
    /// ranged-only windows; its result row comes after the procs.
    shoot: Option<ShootModel>,
}

/// Shoot for a melee class: the ranged weapon on its own timer.
struct ShootModel {
    name: String,
    weapon: Weapon,
    ammo_dps: f64,
    attack_power: f64,
    crit_mult: f64,
    /// Miss chance from the ranged weapon's own skill.
    miss_percent: f64,
}

impl<'a> Model<'a> {
    pub(crate) fn new(data: &'a ClassData, c: &'a Character) -> Result<Self, String> {
        let f = &c.fight;
        if f.uptime
            .iter()
            .any(|w| !(w.damage_factor.is_finite() && w.damage_factor >= 0.0))
        {
            return Err("uptime damage factors must be 0 or more".into());
        }
        if f.uptime
            .windows(2)
            .any(|p| p[1].until_seconds < p[0].until_seconds)
        {
            return Err("uptime windows must be in time order".into());
        }
        if !(f.duration_seconds > 0.0) {
            return Err("fight duration must be above 0".into());
        }
        if f.targets
            .windows(2)
            .any(|p| p[1].until_seconds < p[0].until_seconds)
        {
            return Err("target windows must be in time order".into());
        }
        if !(0.0..=100.0).contains(&f.precast_percent) {
            return Err("precast_percent must be between 0 and 100".into());
        }
        if f.iterations == 0 {
            return Err("iterations must be at least 1".into());
        }
        let stats = derive_stats(data, c)?;
        let mut used = Usage::default();
        used.add(&stats.gaps);
        let talents = talent_bonuses(data, c, &mut used)?;

        // Weapon poisons join the abilities after the rotation (older files list them in it).
        let coats = data.coatings(c);
        let mut names: Vec<String> = c.rotation.clone();
        if c.weapon_poisons.iter().any(Option::is_some) {
            if let Some(p) = c.rotation.iter().find(|id| data.is_weapon_proc(id)) {
                return Err(format!(
                    "{p} is a weapon poison: put it on a weapon (weapon_poisons), not in the rotation"
                ));
            }
            for p in coats.iter().flatten() {
                if !data.is_weapon_proc(p) {
                    return Err(format!("{p} is not a weapon poison of this class"));
                }
                if !names.contains(p) {
                    names.push(p.clone());
                }
            }
        }
        let mut abilities = Vec::new();
        for name in &names {
            let tagged = data
                .abilities
                .get(name)
                .ok_or_else(|| format!("unknown ability in rotation: {name}"))?;
            if let Some(t) = &tagged.value.talent {
                if c.talents.get(t).copied().unwrap_or(0) == 0 {
                    continue; // talent not taken: the rotation skips the ability
                }
            }
            let chosen = c.ability_ranks.get(name).copied();
            if let Some(r) = chosen {
                if !tagged.value.has_rank(r) || r > c.level {
                    return Err(format!(
                        "{name} has no rank learned at level {r} for a level {} character",
                        c.level
                    ));
                }
                // A lower rank keeps the attack power share of the top rank: not checked yet.
                let top = tagged.value.at_level(c.level);
                if top
                    .dot
                    .as_ref()
                    .is_some_and(|d| d.rap_total_coefficient > 0.0)
                    && tagged
                        .value
                        .ranks
                        .iter()
                        .any(|x| x.level > r && x.level <= c.level)
                {
                    used.note(
                        &format!("ability:{name}: attack power share of a lower rank"),
                        Status::Placeholder,
                        "assumed the same as the highest rank; not checked in game",
                    );
                }
            }
            let mut a = used
                .read(&format!("ability:{name}"), tagged)
                .at_rank(c.level, chosen);
            a.mana_cost = (a.mana_cost * (1.0 + talents.mana_cost_percent(name) / 100.0)).max(0.0);
            a.energy_cost = (a.energy_cost + talents.energy_cost(name)).max(0.0);
            a.cooldown = (a.cooldown + talents.cooldown_seconds(name)).max(0.0);
            if a.weapon_proc.is_none() && a.cooldown <= 0.0 && !a.on_gcd && a.cast_time <= 0.0 {
                return Err(format!(
                    "{name} needs a cooldown, a cast time or the global cooldown"
                ));
            }
            if let Some(d) = &a.dot {
                let shortest = if d.by_points.is_empty() {
                    d.duration
                } else {
                    d.by_points
                        .iter()
                        .map(|p| p.duration)
                        .fold(f64::INFINITY, f64::min)
                };
                if d.tick_interval <= 0.0 || shortest < d.tick_interval {
                    return Err(format!("{name} has an invalid damage-over-time"));
                }
            }
            abilities.push((name.clone(), a));
        }

        let armored = f.target_armor > 0.0 || f.armor_ramp.iter().any(|s| s.armor > 0.0);
        let armor_k = if armored {
            data.value(&mut used, "armor_constant_base")?
                + data.value(&mut used, "armor_constant_per_level")? * c.level as f64
        } else {
            0.0
        };
        let hands = |target_armor: f64| {
            let ignore = [
                talents.armor_ignore_percent,
                talents.armor_ignore_percent - talents.hand_armor_ignore_percent[0]
                    + talents.hand_armor_ignore_percent[1],
            ];
            ignore.map(|ignore_percent| {
                if target_armor > 0.0 {
                    let armor = target_armor * (1.0 - ignore_percent / 100.0);
                    1.0 - (armor / (armor + armor_k)).clamp(0.0, 0.75)
                } else {
                    1.0
                }
            })
        };
        let armor_mult = hands(f.target_armor);
        let armor_ramp = f
            .armor_ramp
            .iter()
            .map(|s| (s.until_seconds, hands(s.armor)))
            .collect();
        let off_crit_delta = talents.hand_crit_percent[1] - talents.hand_crit_percent[0];
        let base_crit = data.value(&mut used, "crit_damage_multiplier")?;
        let sources: Vec<&str> = std::iter::once(data.auto_attack.name.as_str())
            .chain(abilities.iter().map(|(n, _)| n.as_str()))
            .collect();
        let damage_mult = sources
            .iter()
            .map(|s| talents.damage_multiplier(s))
            .collect();
        let crit_mult = sources
            .iter()
            .map(|s| base_crit + talents.crit_damage_percent(s) / 100.0 * (base_crit - 1.0))
            .collect();
        let rap_divisor = data.value(&mut used, "rap_damage_divisor")?;
        let gcd = if abilities.iter().any(|(_, a)| a.on_gcd) {
            data.value(&mut used, "gcd_seconds")?
        } else {
            0.0
        };
        // Classes without mana (energy classes) leave the mana values out.
        let (mana_tick, spirit_tick, five_second_rule, regen_cap_percent) =
            if data.values.contains_key("mana_tick_seconds") {
                let mana_tick = data.value(&mut used, "mana_tick_seconds")?;
                if !(mana_tick > 0.0) {
                    return Err("mana_tick_seconds must be above 0".into());
                }
                // Classic: spirit gives base + per_spirit x spirit mana every 2 s.
                let spirit_tick = (data.value(&mut used, "spirit_regen_base")?
                    + data.value(&mut used, "spirit_regen_per_spirit")? * stats.spirit)
                    * mana_tick
                    / 2.0;
                (
                    mana_tick,
                    spirit_tick,
                    data.value(&mut used, "five_second_rule_seconds")?,
                    data.value(&mut used, "regen_while_casting_cap_percent")?,
                )
            } else {
                (f64::INFINITY, 0.0, 0.0, 0.0)
            };
        let (energy_max, energy_per_tick, energy_tick) = stats
            .energy
            .as_ref()
            .map_or((0.0, 0.0, f64::INFINITY), |e| {
                (e.max, e.per_tick, e.tick_seconds)
            });
        if energy_max > 0.0 && !(energy_tick > 0.0) {
            return Err("energy_tick_seconds must be above 0".into());
        }
        if energy_max > 0.0
            && c.fight
                .energy_tick_phase
                .is_some_and(|p| !(p > 0.0 && p <= energy_tick))
        {
            return Err("energy_tick_phase must be above 0 and at most the energy tick".into());
        }
        let combo_max = if data.values.contains_key("combo_points_max") {
            data.value(&mut used, "combo_points_max")? as u32
        } else {
            0
        };
        let min_combo = abilities
            .iter()
            .map(|(n, _)| {
                c.rotation_conditions
                    .get(n)
                    .and_then(|k| k.min_combo_points)
                    .or_else(|| c.min_combo_points.get(n).copied())
                    .unwrap_or(5)
                    .clamp(1, combo_max.max(1))
            })
            .collect();
        let target_limits = abilities
            .iter()
            .map(|(n, _)| {
                c.rotation_conditions.get(n).map_or((1, u32::MAX), |k| {
                    (
                        k.min_targets.unwrap_or(1),
                        k.max_targets.unwrap_or(u32::MAX),
                    )
                })
            })
            .collect();
        let has_finisher = abilities.iter().any(|(_, a)| a.finisher);
        let duration_mult = abilities
            .iter()
            .map(|(n, _)| 1.0 + talents.duration_percent(n) / 100.0)
            .collect();
        let coat = |h: usize| {
            coats[h]
                .as_ref()
                .and_then(|p| abilities.iter().position(|(n, _)| n == p))
        };
        let dual =
            c.off_hand.is_some() || stats.melee.as_ref().is_some_and(|m| m.off_hand.is_some());
        let poisons = if dual {
            [coat(0), coat(1)]
        } else {
            [coat(0); 2]
        };
        let procs: Vec<OnHitProc> = if stats.melee.is_some() {
            c.procs.clone()
        } else {
            Vec::new()
        };
        // A Strength buff counts as the attack power the same Strength gives on
        // the character sheet (talents and raid buffs that scale Strength included).
        let mut proc_attack_power = Vec::with_capacity(procs.len());
        for p in &procs {
            proc_attack_power.push(if p.strength > 0.0 {
                let mut more = c.clone();
                more.strength += p.strength;
                derive_stats(data, &more)?.attack_power - stats.attack_power
            } else {
                0.0
            });
        }
        if let Some((n, _)) = abilities.iter().find(|(_, a)| {
            a.dot
                .as_ref()
                .is_some_and(|d| !d.by_points.is_empty() && (d.by_points.len() as u32) < combo_max)
        }) {
            return Err(format!(
                "{n} needs a damage-over-time entry per combo point"
            ));
        }
        let duration_bonus = abilities
            .iter()
            .map(|(n, _)| talents.duration_seconds(n))
            .collect();
        let energy_gain = abilities
            .iter()
            .map(|(n, a)| a.energy_gain + talents.energy_gain(n))
            .collect();
        let starts_stealthed = data
            .values
            .contains_key("starts_stealthed")
            .then(|| data.value(&mut used, "starts_stealthed"))
            .transpose()?
            .is_some_and(|v| v >= 0.5);
        let opener_discount =
            if starts_stealthed && data.values.contains_key("poised_energy_discount") {
                data.value(&mut used, "poised_energy_discount")? + talents.opener_energy_discount
            } else {
                0.0
            };
        let off_hand_dagger = stats
            .melee
            .as_ref()
            .and_then(|m| m.off_hand.as_ref())
            .is_some_and(|w| w.dagger);
        let off_hand_norm_speed =
            if off_hand_dagger && data.values.contains_key("rap_normalized_speed_dagger") {
                data.value(&mut used, "rap_normalized_speed_dagger")?
            } else {
                data.value(&mut used, "rap_normalized_speed")?
            };
        let crit_bonus = abilities
            .iter()
            .map(|(n, a)| {
                talents.crit_bonus_percent(n) + if a.off_hand { off_crit_delta } else { 0.0 }
            })
            .collect();
        let combo_on_crit = abilities
            .iter()
            .map(|(n, a)| {
                if a.combo_points > 0 {
                    talents.combo_on_crit_percent(n)
                } else {
                    0.0
                }
            })
            .collect();
        let combo_on_hit = abilities
            .iter()
            .map(|(n, _)| talents.combo_on_hit(n))
            .collect();
        let max_energy_use = abilities
            .iter()
            .map(|(n, _)| {
                c.rotation_conditions
                    .get(n)
                    .and_then(|k| k.max_energy)
                    .unwrap_or(f64::INFINITY)
            })
            .collect();
        let index_of =
            |entry: &str, field: &str, id: &Option<String>| -> Result<Option<usize>, String> {
                match id {
                    None => Ok(None),
                    Some(id) => abilities
                        .iter()
                        .position(|(n, _)| n == id)
                        .map(Some)
                        .ok_or_else(|| {
                            format!(
                                "rotation condition {field} of {entry}: {id} is not in the rotation"
                            )
                        }),
                }
            };
        let gates = abilities
            .iter()
            .map(|(n, _)| {
                let Some(k) = c.rotation_conditions.get(n) else {
                    return Ok(Gate {
                        max_combo: u32::MAX,
                        ..Gate::default()
                    });
                };
                Ok(Gate {
                    min_energy: k.min_energy.unwrap_or(0.0),
                    min_combo: k.min_combo_points.unwrap_or(0),
                    max_combo: k.max_combo_points.unwrap_or(u32::MAX),
                    min_mana_percent: k.min_mana_percent.unwrap_or(0.0),
                    refresh_below: k.refresh_below.unwrap_or(0.0).max(0.0),
                    buff_up: index_of(n, "buff_up", &k.buff_up)?,
                    buff_down: index_of(n, "buff_down", &k.buff_down)?,
                    ready: index_of(n, "ready", &k.ready)?,
                    not_ready: index_of(n, "not_ready", &k.not_ready)?,
                })
            })
            .collect::<Result<Vec<_>, String>>()?;
        let stats_melee_norm = stats.melee.as_ref().map(|m| m.normalized_speed);
        let ranged_ok = abilities
            .iter()
            .map(|(_, a)| a.ranged.unwrap_or(data.auto_attack.ranged))
            .collect();
        let shoot = match (&data.shoot, &c.ranged_weapon) {
            (Some(sh), Some(w))
                if !data.auto_attack.ranged
                    && f.uptime.iter().any(|x| x.access() == Access::Ranged) =>
            {
                let attack_power = data.value(&mut used, "shoot_rap_per_level")? * c.level as f64
                    + data.value(&mut used, "shoot_rap_per_agility")? * stats.agility
                    + data.value(&mut used, "shoot_rap_offset")?
                    + c.gear_attack_power
                    - c.melee_only_attack_power
                    + c.ranged_only_attack_power;
                // The melee table's special-attack miss, from the ranged weapon's skill.
                let skill = c.ranged_weapon_skill.unwrap_or(c.weapon_skill);
                let miss_percent = if skill == c.weapon_skill {
                    stats.miss_percent
                } else {
                    melee_table(data, c, skill, stats.hit_percent, false, &mut used)?.miss_percent
                };
                Some(ShootModel {
                    miss_percent,
                    name: sh.name.clone(),
                    weapon: w.clone(),
                    // Thrown weapons need no ammo.
                    ammo_dps: if w.kind == "thrown" { 0.0 } else { c.ammo_dps },
                    attack_power: attack_power.max(0.0),
                    crit_mult: base_crit,
                })
            }
            _ => None,
        };
        Ok(Self {
            fight: f,
            stats,
            auto: &data.auto_attack,
            abilities,
            crit_mult,
            damage_mult,
            armor_mult,
            armor_ramp,
            off_crit_delta,
            rap_divisor,
            gcd,
            mana_tick,
            spirit_tick,
            mp5_tick: if mana_tick.is_finite() {
                c.mp5 * mana_tick / 5.0
            } else {
                0.0
            },
            five_second_rule,
            regen_cap_percent,
            regen_while_casting_percent: talents.regen_while_casting_percent,
            triggered: talents.triggered.clone(),
            rap_norm_speed: {
                let v = data.value(&mut used, "rap_normalized_speed")?;
                stats_melee_norm.unwrap_or(v)
            },
            energy_max,
            energy_per_tick,
            energy_tick,
            combo_max,
            min_combo,
            target_limits,
            has_finisher,
            duration_mult,
            poisons,
            duration_bonus,
            energy_gain,
            starts_stealthed,
            opener_discount,
            poison_chance_bonus: talents.poison_chance_percent,
            poison_damage_bonus: talents.poison_damage_percent,
            off_hand_norm_speed,
            crit_bonus,
            combo_on_crit,
            combo_on_hit,
            max_energy_use,
            gates,
            finisher_combo_percent: talents.finisher_combo_percent,
            finisher_energy: talents.finisher_energy.clone(),
            hand_extra_attack: talents.hand_extra_attack_percent,
            ranged_ok,
            gaps: {
                let mut g = used.into_gaps();
                if let Some(sh) = &shoot {
                    g.push(Gap {
                        name: format!("ability:{}", sh.name),
                        status: Status::Placeholder,
                        source: "Classic: one shot per ranged weapon speed, miss and crit \
                                 only, no poisons or procs (Forever not checked)"
                            .into(),
                    });
                }
                for p in &procs {
                    if p.status != Status::Verified {
                        g.push(Gap {
                            name: format!("proc:{}", p.name),
                            status: p.status,
                            source: p.source.clone(),
                        });
                    }
                }
                g
            },
            procs,
            proc_attack_power,
            shoot,
        })
    }

    pub(crate) fn gaps(&self) -> &[Gap] {
        &self.gaps
    }

    fn source_names(&self) -> Vec<String> {
        std::iter::once(self.auto.name.clone())
            .chain(self.abilities.iter().map(|(n, _)| n.clone()))
            .chain(self.procs.iter().map(|p| p.name.clone()))
            .chain(self.shoot.iter().map(|sh| sh.name.clone()))
            .collect()
    }

    pub(crate) fn run_all(&self, progress: &mut Progress) -> Vec<RunOut> {
        (0..self.fight.iterations as u64)
            .map(|i| {
                let out = self.run(self.fight.seed.wrapping_add(i), false);
                progress.fight();
                out
            })
            .collect()
    }

    /// A ranged attack: a hit roll, then a crit roll on a shot that landed (the
    /// Forever hunter wiki's two-roll system; cmangos). Drawn once: the part of
    /// the roll past the miss chance is scaled to the landed shots.
    fn roll(&self, rng: &mut Rng, can_crit: bool) -> Outcome {
        self.roll_with_miss(rng, self.stats.miss_percent, can_crit)
    }

    /// `roll` with another miss chance (Shoot's ranged weapon skill).
    fn roll_with_miss(&self, rng: &mut Rng, miss: f64, can_crit: bool) -> Outcome {
        let u = rng.unit() * 100.0;
        if u < miss {
            Outcome::Miss
        } else if can_crit && u < miss + (100.0 - miss) * self.stats.crit_percent / 100.0 {
            Outcome::Crit
        } else {
            Outcome::Hit
        }
    }

    /// Weapon roll, ammo and attack power for one weapon attack.
    fn weapon_hit(&self, rng: &mut Rng, rap: f64, normalized: bool) -> f64 {
        let rap_speed = if normalized {
            self.rap_norm_speed
        } else {
            self.stats.weapon.speed
        };
        let w = &self.stats.weapon;
        w.min_damage
            + rng.unit() * (w.max_damage - w.min_damage)
            + if self.auto.uses_ammo {
                self.stats.ammo_dps * w.speed
            } else {
                0.0
            }
            + rap / self.rap_divisor * rap_speed
    }

    /// An attack that cannot miss or be dodged: a crit roll at the character's crit chance.
    fn roll_sure(&self, rng: &mut Rng, can_crit: bool) -> Outcome {
        if can_crit && rng.unit() * 100.0 < self.stats.crit_percent {
            Outcome::Crit
        } else {
            Outcome::Hit
        }
    }

    /// Energy ability `i` costs; `discounted` while the opener discount (Poised) applies,
    /// less `finisher_discount` for a finisher (Boot Knife).
    fn energy_cost(&self, i: usize, discounted: bool, finisher_discount: f64) -> f64 {
        let a = &self.abilities[i].1;
        let mut cost = a.energy_cost;
        if discounted && cost > 0.0 {
            cost -= self.opener_discount;
        }
        if a.finisher {
            cost -= finisher_discount;
        }
        cost.max(0.0)
    }

    /// The melee attack table (see `crate::melee`), drawn once: miss, dodge,
    /// glancing blow (auto attacks), crit, else hit, with a special attack's crit
    /// counted on landed hits only. An attack that cannot crit hits instead.
    fn roll_table(
        &self,
        rng: &mut Rng,
        auto: bool,
        off_hand: bool,
        can_crit: bool,
        crit_bonus: f64,
    ) -> Outcome {
        let Some(o) = self.stats.outcomes_with_crit(auto, off_hand, crit_bonus) else {
            return Outcome::Hit;
        };
        let u = rng.unit() * 100.0;
        let mut edge = o.miss;
        if u < edge {
            return Outcome::Miss;
        }
        edge += o.dodge;
        if u < edge {
            return Outcome::Dodge;
        }
        edge += o.glance;
        if u < edge {
            return Outcome::Glance;
        }
        edge += o.crit;
        if can_crit && u < edge {
            Outcome::Crit
        } else {
            Outcome::Hit
        }
    }

    /// Armor multiplier for a hit at time `t` with the main hand or the off hand.
    fn hand_armor(&self, off_hand: bool, t: f64) -> f64 {
        let m = self
            .armor_ramp
            .iter()
            .find(|(until, _)| t < *until - EPS)
            .map_or(&self.armor_mult, |(_, m)| m);
        m[usize::from(off_hand)]
    }

    /// One auto attack swing with the main hand or the off hand.
    fn swing(
        &self,
        off_hand: bool,
        t: f64,
        rap: f64,
        rng: &mut Rng,
        out: &mut RunOut,
        trigger_until: &[f64],
        log: &impl Fn(&mut RunOut, f64, usize, &str, f64),
        extra_ok: bool,
    ) {
        let m = self
            .stats
            .melee
            .as_ref()
            .expect("melee swing needs melee stats");
        let w = if off_hand {
            m.off_hand.as_ref().unwrap_or(&self.stats.weapon)
        } else {
            &self.stats.weapon
        };
        let o = self.roll_table(
            rng,
            true,
            off_hand,
            true,
            if off_hand { self.off_crit_delta } else { 0.0 },
        );
        let table = m.hand(off_hand, self.stats.miss_percent);
        let tl = &mut out.tally[0];
        tl.casts += 1.0;
        let mut dmg = 0.0;
        match o {
            Outcome::Miss => tl.misses += 1.0,
            Outcome::Dodge => tl.dodges += 1.0,
            Outcome::Glance => tl.glances += 1.0,
            Outcome::Hit => tl.hits += 1.0,
            Outcome::Crit => tl.crits += 1.0,
        }
        if landed(o) {
            let base = w.min_damage
                + rng.unit() * (w.max_damage - w.min_damage)
                + rap / self.rap_divisor * w.speed;
            let shape = match o {
                Outcome::Crit => self.crit_mult[0],
                Outcome::Glance => {
                    table.glance_low + rng.unit() * (table.glance_high - table.glance_low)
                }
                _ => 1.0,
            };
            let hand = if off_hand {
                m.off_hand_damage_multiplier
            } else {
                1.0
            };
            dmg = base
                * hand
                * self.damage_mult[0]
                * self.hand_armor(off_hand, t)
                * shape
                * self.fight.damage_factor(t);
        }
        out.tally[0].damage += dmg;
        out.add(t, dmg);
        log(out, t, 0, outcome_name(o), dmg);
        if landed(o) {
            self.poison_proc(off_hand, t, rng, out, trigger_until, log);
            self.hit_procs(
                off_hand,
                t,
                rap,
                rng,
                out,
                trigger_until,
                log,
                extra_ok,
                true,
            );
            if extra_ok {
                self.extra_attack(off_hand, t, rap, rng, out, trigger_until, log);
            }
        }
    }

    /// The unhasted speed of the main hand or the off hand weapon.
    fn hand_speed(&self, off_hand: bool) -> f64 {
        let off = self.stats.melee.as_ref().and_then(|m| m.off_hand.as_ref());
        match off {
            Some(w) if off_hand => w.speed,
            _ => self.stats.weapon.speed,
        }
    }

    /// Chances on a landed weapon hit from gear and buffs: damage that ignores
    /// armor, or an extra main-hand attack (not from an extra attack).
    #[allow(clippy::too_many_arguments)]
    fn hit_procs(
        &self,
        off_hand: bool,
        t: f64,
        rap: f64,
        rng: &mut Rng,
        out: &mut RunOut,
        trigger_until: &[f64],
        log: &impl Fn(&mut RunOut, f64, usize, &str, f64),
        extra_ok: bool,
        white: bool,
    ) {
        let row0 = self.abilities.len() + 1;
        for (k, p) in self.procs.iter().enumerate() {
            if (p.main_hand_only && off_hand)
                || (p.off_hand_only && !off_hand)
                || (p.swings_only && !white)
                || (p.extra_attack_power.is_some() && !extra_ok)
            {
                continue;
            }
            let chance = match p.procs_per_minute {
                Some(ppm) => ppm * self.hand_speed(off_hand) / 60.0 * 100.0,
                None => p.chance_percent,
            };
            if rng.unit() * 100.0 >= chance {
                continue;
            }
            if p.strength > 0.0 || p.energy > 0.0 {
                // A buff or energy, no damage of its own.
                if p.duration > 0.0 {
                    out.proc_until[k] = t + p.duration;
                }
                out.energy_gain += p.energy;
                let tl = &mut out.tally[row0 + k];
                tl.casts += 1.0;
                tl.hits += 1.0;
                log(out, t, row0 + k, "proc", 0.0);
                continue;
            }
            if let Some(bonus) = p.extra_attack_power {
                self.proc_attack(row0 + k, t, rap + bonus, rng, out, trigger_until, log);
                continue;
            }
            let mut dmg = p.min_damage + rng.unit() * (p.max_damage - p.min_damage);
            let crit = rng.unit() * 100.0 < self.stats.crit_percent;
            if crit {
                dmg *= p.crit_multiplier;
            }
            dmg *= self.fight.damage_factor(t);
            let tl = &mut out.tally[row0 + k];
            tl.casts += 1.0;
            if crit {
                tl.crits += 1.0;
            } else {
                tl.hits += 1.0;
            }
            tl.damage += dmg;
            out.add(t, dmg);
            log(out, t, row0 + k, if crit { "crit" } else { "hit" }, dmg);
        }
    }

    /// An extra main-hand attack from a proc (Windfury Totem) with its bonus
    /// attack power in `rap`: rolled like an ability, so it cannot glance.
    fn proc_attack(
        &self,
        row: usize,
        t: f64,
        rap: f64,
        rng: &mut Rng,
        out: &mut RunOut,
        trigger_until: &[f64],
        log: &impl Fn(&mut RunOut, f64, usize, &str, f64),
    ) {
        let o = self.roll_table(rng, false, false, true, 0.0);
        let tl = &mut out.tally[row];
        tl.casts += 1.0;
        match o {
            Outcome::Miss => tl.misses += 1.0,
            Outcome::Dodge => tl.dodges += 1.0,
            Outcome::Glance => tl.glances += 1.0,
            Outcome::Hit => tl.hits += 1.0,
            Outcome::Crit => tl.crits += 1.0,
        }
        let mut dmg = 0.0;
        if landed(o) {
            let w = &self.stats.weapon;
            let base = w.min_damage
                + rng.unit() * (w.max_damage - w.min_damage)
                + rap / self.rap_divisor * w.speed;
            let shape = if o == Outcome::Crit {
                self.crit_mult[0]
            } else {
                1.0
            };
            dmg = base
                * self.damage_mult[0]
                * self.hand_armor(false, t)
                * shape
                * self.fight.damage_factor(t);
        }
        out.tally[row].damage += dmg;
        out.add(t, dmg);
        log(out, t, row, outcome_name(o), dmg);
        if landed(o) {
            self.poison_proc(false, t, rng, out, trigger_until, log);
            self.hit_procs(false, t, rap, rng, out, trigger_until, log, false, true);
        }
    }

    /// One Shot with a melee class's ranged weapon: a miss or crit roll (no
    /// dodge or glancing blow), weapon and ammo damage plus ranged attack power
    /// at the weapon's speed, after armor. It starts no poisons or procs.
    fn shoot(
        &self,
        sh: &ShootModel,
        t: f64,
        rng: &mut Rng,
        out: &mut RunOut,
        log: &impl Fn(&mut RunOut, f64, usize, &str, f64),
    ) {
        let row = self.abilities.len() + 1 + self.procs.len();
        let o = self.roll_with_miss(rng, sh.miss_percent, true);
        let tl = &mut out.tally[row];
        tl.casts += 1.0;
        let mut dmg = 0.0;
        match o {
            Outcome::Crit => tl.crits += 1.0,
            Outcome::Hit => tl.hits += 1.0,
            _ => tl.misses += 1.0,
        }
        if landed(o) {
            let w = &sh.weapon;
            let base = w.min_damage
                + rng.unit() * (w.max_damage - w.min_damage)
                + sh.ammo_dps * w.speed
                + sh.attack_power / self.rap_divisor * w.speed;
            let shape = if o == Outcome::Crit {
                sh.crit_mult
            } else {
                1.0
            };
            dmg = base * self.hand_armor(false, t) * shape * self.fight.damage_factor(t);
        }
        out.tally[row].damage += dmg;
        out.add(t, dmg);
        log(out, t, row, outcome_name(o), dmg);
    }

    /// A landed melee hit may give one extra main-hand swing (Hack and Slash), by the
    /// chance of the hand that hit; it cannot chain.
    fn extra_attack(
        &self,
        off_hand: bool,
        t: f64,
        rap: f64,
        rng: &mut Rng,
        out: &mut RunOut,
        trigger_until: &[f64],
        log: &impl Fn(&mut RunOut, f64, usize, &str, f64),
    ) {
        let chance = self.hand_extra_attack[off_hand as usize];
        if chance > 0.0 && rng.unit() * 100.0 < chance {
            self.swing(false, t, rap, rng, out, trigger_until, log, false);
        }
    }

    /// A finisher that spent `points` combo points may add a combo point to the
    /// target (Ruthlessness) and restore energy (Relentless Strikes).
    fn finisher_perks(&self, points: u32, rng: &mut Rng, combo: &mut u32, extra: &mut Extra) {
        if self.finisher_combo_percent > 0.0 && rng.unit() * 100.0 < self.finisher_combo_percent {
            *combo = (*combo + 1).min(self.combo_max);
        }
        for &(per_point, energy) in &self.finisher_energy {
            if rng.unit() * 100.0 < per_point * points as f64 {
                extra.energy_gain += energy;
            }
        }
    }

    /// A weapon hit may start the character's poison: a chance to proc, a
    /// chance the target resists it, then nature damage that ignores armor.
    fn poison_proc(
        &self,
        off_hand: bool,
        t: f64,
        rng: &mut Rng,
        out: &mut RunOut,
        trigger_until: &[f64],
        log: &impl Fn(&mut RunOut, f64, usize, &str, f64),
    ) {
        let Some(i) = self.poisons[off_hand as usize] else {
            return;
        };
        let Some(p) = &self.abilities[i].1.weapon_proc else {
            return;
        };
        // Temporary talent bonuses (Venom) that are running at `t`.
        let active = |kind: EffectKind| -> f64 {
            self.triggered
                .iter()
                .zip(trigger_until)
                .filter(|(e, until)| e.kind == kind && **until > t + EPS)
                .map(|(e, _)| e.amount)
                .sum()
        };
        let chance =
            p.chance_percent + self.poison_chance_bonus + active(EffectKind::PoisonChancePercent);
        if rng.unit() * 100.0 >= chance {
            return;
        }
        if rng.unit() * 100.0 < p.resist_percent {
            out.tally[i + 1].misses += 1.0;
            log(out, t, i + 1, "resist", 0.0);
            return;
        }
        if let Some(sd) = &p.stack_dot {
            // A new stack refreshes the duration; the ticks keep their rhythm.
            match &mut out.poison_dot {
                Some(d) if d.source == i => {
                    d.stacks = (d.stacks + 1).min(sd.max_stacks);
                    d.until = t + sd.duration;
                }
                _ => {
                    out.poison_dot = Some(PoisonDot {
                        source: i,
                        stacks: 1,
                        until: t + sd.duration,
                        next_tick: t + sd.tick_interval,
                    })
                }
            }
            out.tally[i + 1].hits += 1.0;
            log(out, t, i + 1, "apply", 0.0);
            return;
        }
        let mut dmg = p.min_damage + rng.unit() * (p.max_damage - p.min_damage);
        let crit = rng.unit() * 100.0 < self.stats.crit_percent;
        if crit {
            dmg *= p.crit_multiplier;
        }
        dmg *= self.damage_mult[i + 1]
            * (1.0 + (self.poison_damage_bonus + active(EffectKind::PoisonDamagePercent)) / 100.0)
            * self.fight.damage_factor(t);
        let tl = &mut out.tally[i + 1];
        if crit {
            tl.crits += 1.0;
        } else {
            tl.hits += 1.0;
        }
        tl.damage += dmg;
        out.add(t, dmg);
        log(out, t, i + 1, if crit { "crit" } else { "hit" }, dmg);
    }

    pub(crate) fn run(&self, seed: u64, record: bool) -> RunOut {
        let n = self.abilities.len();
        let end = self.fight.duration_seconds;
        let mut rng = Rng(seed);
        let mut out = RunOut {
            total: 0.0,
            adds: 0.0,
            tally: vec![Tally::default(); n + 1 + self.procs.len() + self.shoot.is_some() as usize],
            log: Vec::new(),
            record,
            mana: Vec::new(),
            timeline: vec![0.0; (end / TIMELINE_SECONDS).ceil().max(1.0) as usize],
            buff_time: vec![0.0; n],
            trigger_time: vec![0.0; self.triggered.len()],
            end,
            mark: None,
            poison_dot: None,
            proc_until: vec![0.0; self.procs.len()],
            energy_gain: 0.0,
        };
        let mut t = 0.0;
        // Auto attacks start at the pull: nothing can be hit before it.
        let pull = self.fight.pull_seconds();
        let mut next_auto = pull;
        let mut casting: Option<(f64, usize)> = None;
        // Adds in reach when the current cast started.
        let mut cast_adds = 0;
        let mut gcd_ready = 0.0;
        let mut cd_ready = vec![0.0; n];
        let mut buff_until = vec![f64::NEG_INFINITY; n];
        let mut dots: Vec<Option<DotState>> = (0..n).map(|_| None).collect();
        let mut mana = self.stats.mana;
        let mut last_mana_use = f64::NEG_INFINITY;
        let mut trigger_until = vec![f64::NEG_INFINITY; self.triggered.len()];
        let mut next_mana_tick = self.mana_tick;
        let mut next_sample = 0.0;
        // Melee: the off-hand swing timer, energy, and combo points on the target.
        let dual_wield = self
            .stats
            .melee
            .as_ref()
            .is_some_and(|m| m.off_hand.is_some());
        let mut next_off = pull;
        let mut next_shot = pull;
        let mut energy = self.energy_max;
        // The server ticks energy on its own clock, so the first tick comes at a
        // random point in the first interval. Its own generator keeps the combat
        // rolls the same.
        let mut next_energy_tick = self
            .fight
            .energy_tick_phase
            .unwrap_or_else(|| self.energy_tick * (1.0 - Rng(seed ^ ENERGY_PHASE_SEED).unit()));
        let mut combo: u32 = 0;
        let mut extra = Extra::default();
        // Out of combat until the first swing or ability; stealthed likewise when the fight starts so.
        let mut ooc = self.starts_stealthed;
        let mut stealthed = self.starts_stealthed;
        // A stealth opener the rotation can afford holds the first swings back until it has been used.
        let dagger = self.stats.weapon.dagger;
        let mut defer_swings = stealthed
            && (0..n).any(|i| {
                let a = &self.abilities[i].1;
                a.requires_stealth
                    && (dagger || !a.requires_dagger)
                    && energy + EPS >= self.energy_cost(i, ooc, 0.0)
                    && self.targets_allow(i, 0.0)
            });
        // Swings wait at most a global cooldown per ability that keeps stealth, and one for
        // the opener, after the pull: a rotation condition may never let the opener go.
        let hold_until = pull
            + self.gcd
                * (1.0
                    + (0..n)
                        .filter(|&i| self.abilities[i].1.keeps_stealth)
                        .count() as f64);

        let log = |out: &mut RunOut, t: f64, src: usize, event: &str, damage: f64| {
            if record && out.log.len() < LOG_LIMIT {
                let source = if src == 0 {
                    self.auto.name.clone()
                } else if src <= n {
                    self.abilities[src - 1].0.clone()
                } else if src <= n + self.procs.len() {
                    self.procs[src - 1 - n].name.clone()
                } else {
                    self.shoot
                        .as_ref()
                        .map_or_else(String::new, |sh| sh.name.clone())
                };
                out.log.push(LogEntry {
                    time: t,
                    source,
                    event: event.into(),
                    damage,
                    until: None,
                });
            }
        };

        // Mana sample at time s: the mana after every event up to and including s.
        let sample = |out: &mut RunOut, next_sample: &mut f64, until: f64, mana: f64| {
            while *next_sample < until {
                out.mana.push(ManaPoint {
                    time: *next_sample,
                    mana,
                });
                *next_sample += MANA_SAMPLE_SECONDS;
            }
        };

        // Precast: the first cast-time ability in the rotation, timed so that
        // `precast_percent` of it is cast before damage may start: the pull, or
        // the end of a no-damage opening (Onyxia's first seconds). Until it lands
        // the rotation waits. Its cooldown runs from the real start; the cost is
        // paid when it lands, as for any cast.
        if self.fight.precast_percent > 0.0 {
            let first = (0..n).find(|&i| {
                let a = &self.abilities[i].1;
                a.cast_time > 0.0
                    && a.weapon_proc.is_none()
                    && mana + EPS >= a.mana_cost
                    && energy + EPS >= a.energy_cost
                    && self.targets_allow(i, 0.0)
            });
            if let Some(i) = first {
                let a = &self.abilities[i].1;
                let early = a.cast_time * self.fight.precast_percent / 100.0;
                let open = pull;
                casting = Some((open + a.cast_time - early, i));
                cast_adds = self.fight.extra_targets(0.0);
                for j in 0..n {
                    let b = &self.abilities[j].1;
                    if j == i
                        || (a.cooldown_group.is_some() && b.cooldown_group == a.cooldown_group)
                    {
                        cd_ready[j] = open + a.cooldown - early;
                    }
                }
                out.tally[i + 1].casts += 1.0;
                log(
                    &mut out,
                    (open - early).max(0.0),
                    i + 1,
                    "cast start (precast)",
                    0.0,
                );
            }
        }

        loop {
            if record {
                sample(&mut out, &mut next_sample, t - EPS, mana);
            }
            let rap = self.stats.attack_power
                + (0..n)
                    .filter(|&i| buff_until[i] > t + EPS)
                    .filter_map(|i| self.abilities[i].1.buff.as_ref())
                    .map(|b| b.rap_bonus)
                    .sum::<f64>()
                + (0..self.procs.len())
                    .filter(|&k| out.proc_until[k] > t + EPS)
                    .map(|k| self.proc_attack_power[k])
                    .sum::<f64>();
            let haste: f64 = (0..n)
                .filter(|&i| buff_until[i] > t + EPS)
                .filter_map(|i| self.abilities[i].1.buff.as_ref())
                .map(|b| 1.0 + b.haste_percent / 100.0)
                .product();
            let interval = self.stats.attack_interval / haste;

            // Finish a cast.
            if let Some((cast_end, i)) = casting {
                if cast_end <= t + EPS && !self.reachable(i, t) {
                    // The target left reach (took off, feared, despawned): the cast
                    // fails, costs nothing and leaves the cooldown ready.
                    casting = None;
                    out.tally[i + 1].casts -= 1.0;
                    let group = self.abilities[i].1.cooldown_group.as_ref();
                    for j in 0..n {
                        if j == i
                            || (group.is_some()
                                && self.abilities[j].1.cooldown_group.as_ref() == group)
                        {
                            cd_ready[j] = cd_ready[j].min(t);
                        }
                    }
                    log(&mut out, t, i + 1, "cast failed", 0.0);
                } else if cast_end <= t + EPS {
                    casting = None;
                    // Mana is taken when the cast finishes (checked when it starts),
                    // which is also when the five-second rule starts.
                    let cost = self.abilities[i].1.mana_cost;
                    mana -= cost;
                    if cost > 0.0 {
                        last_mana_use = t;
                    }
                    energy -= self.abilities[i].1.energy_cost;
                    let dealt = self.resolve(
                        i,
                        t,
                        rap,
                        &mut rng,
                        &mut out,
                        &mut dots,
                        &mut buff_until,
                        &mut trigger_until,
                        &mut combo,
                        &mut extra,
                        cast_adds,
                        &log,
                    );
                    out.add(t, dealt);
                    energy = (energy + extra.energy_gain + out.energy_gain).min(self.energy_max);
                    extra.energy_gain = 0.0;
                    out.energy_gain = 0.0;
                    if self.abilities[i].1.resets_auto_shot {
                        next_auto = t + interval;
                    }
                }
            }

            // The auto attack fires during casts unless the cast blocks it.
            let blocked = casting.is_some_and(|(_, i)| self.abilities[i].1.blocks_auto_shot);
            let access = self.fight.access(t);
            // Out of reach, the attack timers wait for the next time they may attack.
            let ranged_auto = self.stats.melee.is_none();
            let may_attack = |a: Access| a == Access::All || (ranged_auto && a == Access::Ranged);
            if !may_attack(access) {
                let resume = self.fight.first_time_with(t, may_attack);
                next_auto = next_auto.max(resume);
                next_off = next_off.max(resume);
            }
            if let Some(sh) = &self.shoot
                && access == Access::Ranged
                && next_shot <= t + EPS
            {
                self.shoot(sh, t, &mut rng, &mut out, &log);
                next_shot = t + sh.weapon.speed;
            }
            if self.stats.melee.is_some() {
                if next_auto <= t + EPS && !defer_swings {
                    self.swing(
                        false,
                        t,
                        rap,
                        &mut rng,
                        &mut out,
                        &trigger_until,
                        &log,
                        true,
                    );
                    next_auto = t + interval;
                    ooc = false;
                    stealthed = false;
                }
                if dual_wield && next_off <= t + EPS && !defer_swings {
                    self.swing(true, t, rap, &mut rng, &mut out, &trigger_until, &log, true);
                    let off_interval = self
                        .stats
                        .melee
                        .as_ref()
                        .map_or(0.0, |m| m.off_hand_interval);
                    next_off = t + off_interval / haste;
                }
                energy = (energy + out.energy_gain).min(self.energy_max);
                out.energy_gain = 0.0;
            } else if !blocked && next_auto <= t + EPS {
                let o = self.roll(&mut rng, true);
                let tl = &mut out.tally[0];
                tl.casts += 1.0;
                let dmg = match o {
                    Outcome::Miss | Outcome::Dodge | Outcome::Glance => {
                        tl.misses += 1.0;
                        0.0
                    }
                    Outcome::Hit | Outcome::Crit => {
                        let crit = if o == Outcome::Crit {
                            tl.crits += 1.0;
                            self.crit_mult[0]
                        } else {
                            tl.hits += 1.0;
                            1.0
                        };
                        self.weapon_hit(&mut rng, rap, false)
                            * self.damage_mult[0]
                            * self.hand_armor(false, t)
                            * crit
                            * self.fight.damage_factor(t)
                    }
                };
                out.tally[0].damage += dmg;
                out.add(t, dmg);
                log(&mut out, t, 0, outcome_name(o), dmg);
                next_auto = t + interval;
            }

            // Damage over time ticks.
            for i in 0..n {
                if let Some(d) = &mut dots[i] {
                    if d.next_tick <= t + EPS {
                        let mut dmg = (d.tick_damage + d.rap_per_tick * rap)
                            * d.modifier
                            * self.fight.damage_factor(t);
                        if d.bleed && extra.bleed_until > t + EPS {
                            dmg *= 1.0 + extra.bleed_percent / 100.0;
                        }
                        if d.can_crit && rng.unit() * 100.0 < self.stats.crit_percent {
                            dmg *= self.crit_mult[i + 1];
                            out.tally[i + 1].crits += 1.0;
                        }
                        d.ticks_left -= 1;
                        d.next_tick += self.abilities[i]
                            .1
                            .dot
                            .as_ref()
                            .map_or(0.0, |x| x.tick_interval);
                        if d.ticks_left == 0 {
                            dots[i] = None;
                        }
                        out.tally[i + 1].damage += dmg;
                        out.tally[i + 1].ticks += 1.0;
                        out.add_dot(t, dmg);
                        log(&mut out, t, i + 1, "tick", dmg);
                    }
                }
            }

            // The stacking poison ticks on its rhythm, and once more when it expires.
            if let Some(d) = out.poison_dot.as_mut().filter(|d| d.next_tick <= t + EPS) {
                let i = d.source;
                let p = self.abilities[i].1.weapon_proc.as_ref().expect("a poison");
                let sd = p.stack_dot.as_ref().expect("a stacking poison");
                // Temporary poison damage bonuses (Venom) running at the tick.
                let venom: f64 = self
                    .triggered
                    .iter()
                    .zip(&trigger_until)
                    .filter(|(e, until)| {
                        e.kind == EffectKind::PoisonDamagePercent && **until > t + EPS
                    })
                    .map(|(e, _)| e.amount)
                    .sum();
                let per_stack = sd.total_damage / (sd.duration / sd.tick_interval).round().max(1.0)
                    + sd.ap_per_tick * rap;
                let mut dmg = per_stack
                    * d.stacks as f64
                    * self.damage_mult[i + 1]
                    * (1.0 + (self.poison_damage_bonus + venom) / 100.0)
                    * self.fight.damage_factor(t);
                let crit = rng.unit() * 100.0 < self.stats.crit_percent;
                if crit {
                    dmg *= p.crit_multiplier;
                }
                if d.next_tick >= d.until - EPS {
                    out.poison_dot = None;
                } else {
                    d.next_tick = (d.next_tick + sd.tick_interval).min(d.until);
                }
                let tl = &mut out.tally[i + 1];
                tl.ticks += 1.0;
                if crit {
                    tl.crits += 1.0;
                }
                tl.damage += dmg;
                out.add_dot(t, dmg);
                log(&mut out, t, i + 1, "tick", dmg);
            }

            // A mark pays out the damage it stored, up to its cap.
            if out.mark.as_ref().is_some_and(|m| m.until <= t + EPS) {
                let m = out.mark.take().expect("checked above");
                let dmg = m.stored.min(m.cap) * self.damage_mult[m.source + 1];
                let tl = &mut out.tally[m.source + 1];
                tl.hits += 1.0;
                tl.damage += dmg;
                out.add_raw(t, dmg);
                log(&mut out, t, m.source + 1, "payout", dmg);
            }

            // Mana regeneration.
            if next_mana_tick <= t + EPS {
                let share = if t < last_mana_use + self.five_second_rule - EPS {
                    let active: f64 = self
                        .triggered
                        .iter()
                        .zip(&trigger_until)
                        .filter(|(e, until)| {
                            e.kind == EffectKind::RegenWhileCastingPercent && **until > t + EPS
                        })
                        .map(|(e, _)| e.amount)
                        .sum();
                    (self.regen_while_casting_percent + active).min(self.regen_cap_percent) / 100.0
                } else {
                    1.0
                };
                mana = (mana + self.mp5_tick + self.spirit_tick * share).min(self.stats.mana);
                next_mana_tick += self.mana_tick;
            }

            // Energy regeneration: a fixed gain every tick, no five-second rule.
            if next_energy_tick <= t + EPS {
                let regen = 1.0
                    + (0..n)
                        .filter(|&i| buff_until[i] > t + EPS)
                        .filter_map(|i| self.abilities[i].1.buff.as_ref())
                        .map(|b| b.energy_regen_percent)
                        .sum::<f64>()
                        / 100.0;
                energy = (energy + self.energy_per_tick * regen).min(self.energy_max);
                next_energy_tick += self.energy_tick;
            }

            // Rotation: first usable ability in priority order.
            while casting.is_none() {
                // A landed Ghostly Strike lets its named abilities skip the stealth requirement.
                let stealth_free = |i: usize, t: f64| {
                    extra.stealth_free.is_some_and(|(src, until)| {
                        until > t + EPS
                            && self.abilities[src]
                                .1
                                .ignores_stealth_for
                                .as_ref()
                                .is_some_and(|w| w.abilities.contains(&self.abilities[i].0))
                    })
                };
                let pick = (0..n).find(|&i| {
                    let a = &self.abilities[i].1;
                    cd_ready[i] <= t + EPS
                        && mana + EPS >= a.mana_cost
                        && energy + EPS
                            >= self.energy_cost(
                                i,
                                ooc && energy + EPS >= self.energy_max,
                                extra.finisher_discount,
                            )
                        && a.weapon_proc.is_none()
                        && !(a.requires_stealth && !stealthed && !stealth_free(i, t))
                        // Stealthed at the pull with an opener in the rotation: it opens the
                        // fight, whatever its place; nothing that would break stealth goes first.
                        && !(defer_swings && stealthed && !a.requires_stealth && !a.keeps_stealth)
                        && !(a.requires_dagger && !dagger)
                        && !((a.finisher || a.needs_combo_points) && combo < self.min_combo[i])
                        && energy <= self.max_energy_use[i] + EPS
                        && !(!a.next_crit_abilities.is_empty() && extra.sure_crit.is_some())
                        && self.targets_allow(i, t)
                        // A builder at the combo point cap would waste points: wait for the finisher.
                        && !(a.combo_points > 0 && self.has_finisher && combo >= self.combo_max)
                        && !(a.on_gcd && gcd_ready > t + EPS)
                        && self.gate_allows(i, t, energy, mana, combo, &cd_ready, &buff_until, &dots)
                        && !(a.buff.is_some()
                            && buff_until[i] - self.gates[i].refresh_below > t + EPS)
                        && !(a.dot.is_some()
                            && dots[i].as_ref().is_some_and(|d| {
                                self.gates[i].refresh_below <= 0.0
                                    || self.dot_end(i, d) - self.gates[i].refresh_below > t + EPS
                            }))
                        && self.reachable(i, t)
                });
                let Some(i) = pick else { break };
                let a = &self.abilities[i].1;
                if a.requires_stealth && !stealthed {
                    extra.stealth_free = None; // the window is used up by this cast
                }
                if a.cast_time <= 0.0 {
                    mana -= a.mana_cost;
                    energy -= self.energy_cost(
                        i,
                        ooc && energy + EPS >= self.energy_max,
                        extra.finisher_discount,
                    );
                    if a.finisher {
                        extra.finisher_discount = 0.0;
                    }
                    if a.mana_cost > 0.0 {
                        last_mana_use = t;
                    }
                }
                cd_ready[i] = t + a.cooldown;
                if let Some(g) = &a.cooldown_group {
                    for j in 0..n {
                        if self.abilities[j].1.cooldown_group.as_ref() == Some(g) {
                            cd_ready[j] = t + a.cooldown;
                        }
                    }
                }
                if a.on_gcd {
                    gcd_ready = t + self.gcd;
                }
                out.tally[i + 1].casts += 1.0;
                if a.cast_time > 0.0 {
                    casting = Some((t + a.cast_time, i));
                    cast_adds = self.fight.extra_targets(t);
                    log(&mut out, t, i + 1, "cast start", 0.0);
                } else {
                    let dealt = self.resolve(
                        i,
                        t,
                        rap,
                        &mut rng,
                        &mut out,
                        &mut dots,
                        &mut buff_until,
                        &mut trigger_until,
                        &mut combo,
                        &mut extra,
                        self.fight.extra_targets(t),
                        &log,
                    );
                    out.add(t, dealt);
                    energy = (energy + extra.energy_gain + out.energy_gain).min(self.energy_max);
                    extra.energy_gain = 0.0;
                    out.energy_gain = 0.0;
                }
                if !a.keeps_stealth {
                    ooc = false;
                    stealthed = false;
                }
            }
            // The opener has had its chance once the target can be hit, unless an ability that
            // keeps stealth (Premeditation) was used first: swings then wait while it is still possible.
            let opener_possible = stealthed
                && (0..n).any(|i| {
                    let a = &self.abilities[i].1;
                    a.requires_stealth && (dagger || !a.requires_dagger) && self.targets_allow(i, t)
                });
            if defer_swings && t + EPS >= pull && (!opener_possible || t + EPS >= hold_until) {
                defer_swings = false;
                // Swings held past their time start now, not back in time.
                next_auto = next_auto.max(t);
                next_off = next_off.max(t);
            }

            // Advance to the next event.
            let mut next = f64::INFINITY;
            if let Some((e, _)) = casting {
                next = next.min(e);
            }
            // Auto Shot keeps its own clock unless the current cast blocks it.
            // A held-back swing waits for the opener, at most until `hold_until`.
            if defer_swings && hold_until > t + EPS {
                next = next.min(hold_until);
            }
            let held = |x: f64| {
                if defer_swings && x <= t + EPS {
                    f64::INFINITY
                } else {
                    x
                }
            };
            if !casting.is_some_and(|(_, i)| self.abilities[i].1.blocks_auto_shot) {
                next = next.min(held(next_auto));
            }
            if dual_wield {
                next = next.min(held(next_off));
            }
            next = next.min(next_energy_tick).min(self.fight.next_edge(t));
            if self.shoot.is_some() && access == Access::Ranged {
                next = next.min(next_shot.max(t + EPS));
            }
            if let Some(m) = &out.mark {
                next = next.min(m.until);
            }
            if let Some(d) = &out.poison_dot {
                next = next.min(d.next_tick);
            }
            let later = |x: f64| if x > t + EPS { x } else { f64::INFINITY };
            next = next
                .min(later(gcd_ready))
                .min(later(pull))
                .min(next_mana_tick);
            for i in 0..n {
                next = next.min(later(cd_ready[i])).min(later(buff_until[i]));
                let rb = self.gates[i].refresh_below;
                if rb > 0.0 {
                    next = next.min(later(buff_until[i] - rb));
                }
                if let Some(d) = &dots[i] {
                    next = next.min(d.next_tick);
                    if rb > 0.0 {
                        next = next.min(later(self.dot_end(i, d) - rb));
                    }
                }
            }
            if next > end + EPS {
                if record {
                    sample(&mut out, &mut next_sample, end + EPS, mana);
                }
                break;
            }
            t = next;
        }
        out
    }

    /// Applies ability `i` at time `t`; returns its direct damage.
    #[allow(clippy::too_many_arguments)]
    fn resolve(
        &self,
        i: usize,
        t: f64,
        rap: f64,
        rng: &mut Rng,
        out: &mut RunOut,
        dots: &mut [Option<DotState>],
        buff_until: &mut [f64],
        trigger_until: &mut [f64],
        combo: &mut u32,
        extra: &mut Extra,
        adds_in_reach: u32,
        log: &impl Fn(&mut RunOut, f64, usize, &str, f64),
    ) -> f64 {
        let a = &self.abilities[i].1;
        // A finisher spends every combo point; its effect scales with the points it had.
        let points = *combo;
        // A finisher that rolls an attack (direct damage or a bleed) keeps its points if
        // it misses or is dodged; one that rolls none spends them now.
        if a.finisher && !a.deals_direct_damage() && a.dot.is_none() {
            *combo = 0;
            self.finisher_perks(points, rng, combo, extra);
        }
        if let Some(b) = &a.buff {
            let until = t
                + (b.duration + b.duration_per_combo_point * points as f64) * self.duration_mult[i];
            let mut covered = out.buff_time[i];
            out.refresh(self.fight, &mut covered, &mut buff_until[i], t, until);
            out.buff_time[i] = covered;
            if out.record && out.log.len() < LOG_LIMIT {
                out.log.push(LogEntry {
                    time: t,
                    source: self.abilities[i].0.clone(),
                    event: "buff".into(),
                    damage: 0.0,
                    until: Some(until.min(out.end)),
                });
            }
        }
        if let Some(sd) = &a.stored_damage {
            // Marks the target: part of the damage dealt in the next seconds is paid back.
            let n = points.max(1) as f64;
            let cap = (sd.cap_one_point
                + sd.cap_per_extra_point * (n - 1.0)
                + sd.cap_ap_per_point * n * rap)
                * if sd.cap_crit_scaling {
                    1.0 + self.stats.crit_percent / 100.0
                } else {
                    1.0
                };
            out.mark = Some(Mark {
                until: t + sd.duration,
                source: i,
                rate: sd.percent_per_point / 100.0 * n * self.damage_mult[i + 1],
                dot_multiplier: sd.dot_multiplier,
                cap,
                stored: 0.0,
            });
            log(out, t, i + 1, "mark", 0.0);
            return 0.0;
        }
        if !a.deals_direct_damage() && a.dot.is_none() {
            // No attack to roll: combo points it grants (Premeditation) and a sure
            // crit it arms (Cold Blood) take effect now.
            if a.combo_points > 0 {
                *combo = (*combo + a.combo_points).min(self.combo_max);
            }
            if !a.next_crit_abilities.is_empty() {
                extra.sure_crit = Some(i);
            }
            if a.buff.is_none() {
                log(out, t, i + 1, "buff", 0.0);
            }
            return 0.0;
        }
        // An armed sure crit (Cold Blood) is used up by the next ability it names.
        let sure = extra.sure_crit.is_some_and(|k| {
            self.abilities[k]
                .1
                .next_crit_abilities
                .contains(&self.abilities[i].0)
        });
        if sure {
            extra.sure_crit = None;
        }
        let bonus = self.crit_bonus[i] + if sure { 100.0 } else { 0.0 };
        let o = if a.cannot_miss {
            if sure {
                if a.can_crit {
                    Outcome::Crit
                } else {
                    Outcome::Hit
                }
            } else {
                self.roll_sure(rng, a.can_crit)
            }
        } else if self.stats.melee.is_some() {
            self.roll_table(rng, false, a.off_hand, a.can_crit, bonus)
        } else {
            self.roll(rng, a.can_crit)
        };
        let tl = &mut out.tally[i + 1];
        let mut dmg = 0.0;
        match o {
            Outcome::Miss => tl.misses += 1.0,
            Outcome::Dodge => tl.dodges += 1.0,
            Outcome::Glance => tl.glances += 1.0,
            Outcome::Hit => tl.hits += 1.0,
            Outcome::Crit => tl.crits += 1.0,
        }
        if landed(o) {
            let armor = if a.armor_applies {
                self.hand_armor(a.off_hand, t)
            } else {
                1.0
            };
            if a.deals_direct_damage() {
                dmg = self.direct_damage(i, o, rng, rap, points, t) * self.fight.damage_factor(t);
            }
            if let Some(d) = &a.dot {
                // A table by combo points gives total damage, duration and attack power per
                // tick; talents lengthen the duration at the same damage per tick.
                let (total, duration, rap_per_tick) =
                    match d.by_points.get(points.max(1) as usize - 1) {
                        Some(p) if !d.by_points.is_empty() => {
                            (p.total_damage, p.duration, p.rap_per_tick)
                        }
                        _ => (
                            d.total_damage,
                            d.duration,
                            d.rap_total_coefficient
                                / (d.duration / d.tick_interval).round().max(1.0),
                        ),
                    };
                let base_ticks = (duration / d.tick_interval).round().max(1.0);
                let ticks = ((duration + self.duration_bonus[i]) / d.tick_interval)
                    .round()
                    .max(1.0) as u32;
                dots[i] = Some(DotState {
                    next_tick: t + d.tick_interval,
                    ticks_left: ticks,
                    tick_damage: total / base_ticks,
                    rap_per_tick,
                    modifier: self.damage_mult[i + 1] * armor,
                    can_crit: d.can_crit,
                    bleed: a.bleed,
                });
            }
            if let Some(db) = &a.target_debuff {
                extra.bleed_until = t + db.duration;
                extra.bleed_percent = db.bleed_damage_percent;
            }
            if self.energy_gain[i] > 0.0 {
                extra.energy_gain += self.energy_gain[i];
            }
            if let Some(w) = &a.ignores_stealth_for {
                extra.stealth_free = Some((i, t + w.seconds));
            }
        }
        if landed(o) {
            if a.finisher {
                *combo = 0;
                self.finisher_perks(points, rng, combo, extra);
            }
            if a.combo_points > 0 {
                *combo = (*combo + a.combo_points).min(self.combo_max);
            }
            // Points by chance on any landed hit (Initiative; Boot Knife on Shank,
            // which also makes the next finisher cheaper), then on a crit (Seal Fate).
            for c in &self.combo_on_hit[i] {
                if c.percent > 0.0 && rng.unit() * 100.0 < c.percent {
                    *combo = (*combo + c.points).min(self.combo_max);
                    if c.finisher_discount > 0.0 {
                        extra.finisher_discount = c.finisher_discount;
                    }
                }
            }
            let chance = self.combo_on_crit[i];
            if a.combo_points > 0
                && o == Outcome::Crit
                && chance > 0.0
                && rng.unit() * 100.0 < chance
            {
                *combo = (*combo + 1).min(self.combo_max);
            }
            if a.procs_weapon_proc {
                self.poison_proc(a.off_hand, t, rng, out, trigger_until, log);
            }
            if a.procs_enchants.unwrap_or(a.procs_weapon_proc) {
                self.hit_procs(
                    a.off_hand,
                    t,
                    rap,
                    rng,
                    out,
                    trigger_until,
                    log,
                    true,
                    false,
                );
            }
        }
        // Talent effects started by this ability's hit or crit.
        let name = &self.abilities[i].0;
        for (k, e) in self.triggered.iter().enumerate() {
            let fires = match e.trigger.on {
                TriggerEvent::Hit => landed(o),
                TriggerEvent::Crit => o == Outcome::Crit,
            };
            if fires
                && e.trigger.abilities.iter().any(|a| a == name)
                && (e.chance >= 1.0 || rng.unit() < e.chance)
            {
                let mut covered = out.trigger_time[k];
                out.refresh(
                    self.fight,
                    &mut covered,
                    &mut trigger_until[k],
                    t,
                    t + e.trigger.seconds,
                );
                out.trigger_time[k] = covered;
            }
        }
        out.tally[i + 1].damage += dmg;
        log(out, t, i + 1, outcome_name(o), dmg);
        if landed(o) && a.weapon_damage {
            self.extra_attack(a.off_hand, t, rap, rng, out, trigger_until, log);
        }

        // Adds in reach (counted when the cast started, as the rotation decided then):
        // each extra target rolls its own attack and damage, at full damage (the
        // boss's uptime factor does not apply to them). Their crits start no talent effects.
        if a.deals_direct_damage() && a.max_targets > 1 {
            let extra = (a.max_targets - 1).min(adds_in_reach);
            for _ in 0..extra {
                let o = if self.stats.melee.is_some() {
                    self.roll_table(rng, false, a.off_hand, a.can_crit, self.crit_bonus[i])
                } else {
                    self.roll(rng, a.can_crit)
                };
                if landed(o) {
                    let add = self.direct_damage(i, o, rng, rap, points, t);
                    out.tally[i + 1].add_damage += add;
                    out.add_to_adds(t, add);
                    log(out, t, i + 1, &format!("{} (add)", outcome_name(o)), add);
                }
            }
        }
        dmg
    }

    /// Whether rotation entry `i` may be used with the targets in reach at `t`.
    /// The time of the last tick of ability `i`'s damage over time.
    fn dot_end(&self, i: usize, d: &DotState) -> f64 {
        let step = self.abilities[i]
            .1
            .dot
            .as_ref()
            .map_or(0.0, |x| x.tick_interval);
        d.next_tick + step * (d.ticks_left.max(1) - 1) as f64
    }

    /// The rotation conditions of entry `i` that `targets_allow` and
    /// `max_energy_use` do not cover.
    #[allow(clippy::too_many_arguments)]
    fn gate_allows(
        &self,
        i: usize,
        t: f64,
        energy: f64,
        mana: f64,
        combo: u32,
        cd_ready: &[f64],
        buff_until: &[f64],
        dots: &[Option<DotState>],
    ) -> bool {
        let g = &self.gates[i];
        let up = |j: usize| buff_until[j] > t + EPS || dots[j].is_some();
        let ready = |j: usize| cd_ready[j] <= t + EPS;
        energy + EPS >= g.min_energy
            && combo >= g.min_combo
            && combo <= g.max_combo
            && (g.min_mana_percent <= 0.0
                || mana + EPS >= self.stats.mana * g.min_mana_percent / 100.0)
            && g.buff_up.is_none_or(up)
            && !g.buff_down.is_some_and(up)
            && g.ready.is_none_or(ready)
            && !g.not_ready.is_some_and(ready)
    }

    /// Whether ability `i` can reach the target at `t`: nothing while it is out of
    /// reach (pull delay, landing, fear); only ranged abilities while just ranged
    /// attacks are possible.
    fn reachable(&self, i: usize, t: f64) -> bool {
        match self.fight.access(t) {
            Access::All => true,
            Access::Ranged => self.ranged_ok[i],
            Access::None => false,
        }
    }

    fn targets_allow(&self, i: usize, t: f64) -> bool {
        let n = 1 + self.fight.extra_targets(t);
        let (low, high) = self.target_limits[i];
        n >= low && n <= high
    }

    /// One landed hit of ability `i` before the fight's damage factor: weapon,
    /// flat and attack-power damage, combo points, talents, armor and crit.
    fn direct_damage(
        &self,
        i: usize,
        o: Outcome,
        rng: &mut Rng,
        rap: f64,
        points: u32,
        t: f64,
    ) -> f64 {
        let a = &self.abilities[i].1;
        let armor = if a.armor_applies {
            self.hand_armor(a.off_hand, t)
        } else {
            1.0
        };
        let off = self
            .stats
            .melee
            .as_ref()
            .filter(|_| a.off_hand)
            .and_then(|m| {
                m.off_hand
                    .as_ref()
                    .map(|w| (w, m.off_hand_damage_multiplier))
            });
        let weapon = if a.weapon_damage {
            let hand = off.map_or(&self.stats.weapon, |(w, _)| w);
            let percent = match (hand.dagger, a.dagger_weapon_percent) {
                (true, Some(p)) => p,
                _ => a.weapon_percent,
            };
            let hit = match off {
                Some((w, share)) => {
                    let speed = if a.normalized_speed {
                        self.off_hand_norm_speed
                    } else {
                        w.speed
                    };
                    (w.min_damage
                        + rng.unit() * (w.max_damage - w.min_damage)
                        + rap / self.rap_divisor * speed)
                        * share
                }
                None => self.weapon_hit(rng, rap, a.normalized_speed),
            };
            hit * (percent / 100.0)
        } else {
            0.0
        };
        let combo_damage = a.combo_damage.map_or(0.0, |cd| {
            let (low, high) = cd.range(points);
            low + rng.unit() * (high - low) + cd.ap_per_point * points as f64 * rap
        });
        let crit = if o == Outcome::Crit {
            self.crit_mult[i + 1]
        } else {
            1.0
        };
        (weapon + a.flat_damage + a.rap_coefficient * rap + combo_damage)
            * self.damage_mult[i + 1]
            * armor
            * crit
    }
}

fn outcome_name(o: Outcome) -> &'static str {
    match o {
        Outcome::Dodge => "dodge",
        Outcome::Glance => "glance",
        Outcome::Miss => "miss",
        Outcome::Hit => "hit",
        Outcome::Crit => "crit",
    }
}
