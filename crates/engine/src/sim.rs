//! Event-driven combat simulation, the same for every class.

use crate::data::{Ability, AutoAttack, ClassData, Gap, Usage};
use crate::stats::{Character, Stats, derive_stats};
use crate::talents::{TriggerEvent, TriggeredEffect, talent_bonuses};
use serde::{Deserialize, Serialize};

const EPS: f64 = 1e-9;
const LOG_LIMIT: usize = 300;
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
}

/// From the previous window's end (or 0) until `until_seconds`, damage is
/// multiplied by `damage_factor` (0 means no damage, 2 a target taking double
/// damage). After the last window the factor is 1.
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct UptimeWindow {
    pub until_seconds: f64,
    pub damage_factor: f64,
}

impl Default for Fight {
    fn default() -> Self {
        Self {
            duration_seconds: 180.0,
            target_armor: 0.0,
            iterations: 1000,
            seed: 1,
            uptime: Vec::new(),
        }
    }
}

impl Fight {
    /// Damage factor at time `t`.
    pub fn damage_factor(&self, t: f64) -> f64 {
        self.uptime
            .iter()
            .find(|w| t < w.until_seconds - EPS)
            .map_or(1.0, |w| w.damage_factor)
    }

    /// Time-weighted mean damage factor over the fight; above 1 when the target takes extra damage.
    pub fn mean_damage_factor(&self) -> f64 {
        let end = self.duration_seconds;
        let mut start = 0.0;
        let mut sum = 0.0;
        for w in &self.uptime {
            let stop = w.until_seconds.min(end);
            if stop > start {
                sum += (stop - start) * w.damage_factor;
                start = stop;
            }
        }
        sum += (end - start).max(0.0);
        if end > 0.0 { sum / end } else { 1.0 }
    }
}

/// Averaged results of all simulated fights.
#[derive(Debug, Clone, Serialize)]
pub struct SimResult {
    pub iterations: u32,
    pub duration_seconds: f64,
    pub dps_mean: f64,
    pub dps_std_dev: f64,
    /// Time-weighted share of normal damage the fight allows, in percent.
    pub uptime_percent: f64,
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
}

/// Per-fight averages for one damage source.
#[derive(Debug, Clone, Default, Serialize)]
pub struct SourceResult {
    pub name: String,
    pub damage: f64,
    pub dps: f64,
    pub share_percent: f64,
    pub casts: f64,
    pub hits: f64,
    pub crits: f64,
    pub misses: f64,
    pub ticks: f64,
}

#[derive(Debug, Clone, Serialize)]
pub struct LogEntry {
    pub time: f64,
    pub source: String,
    pub event: String,
    pub damage: f64,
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
            s.casts += t.casts / n;
            s.hits += t.hits / n;
            s.crits += t.crits / n;
            s.misses += t.misses / n;
            s.ticks += t.ticks / n;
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
    let total: f64 = sources.iter().map(|s| s.damage).sum();
    for s in &mut sources {
        s.dps = s.damage / d;
        s.share_percent = if total > 0.0 {
            100.0 * s.damage / total
        } else {
            0.0
        };
    }

    let first = model.run(model.fight.seed, true);
    Ok(SimResult {
        iterations: model.fight.iterations,
        duration_seconds: d,
        dps_mean,
        dps_std_dev,
        uptime_percent: 100.0 * model.fight.mean_damage_factor(),
        dps_timeline,
        apm: sources.iter().skip(1).map(|s| s.casts).sum::<f64>() / (d / 60.0),
        stats: model.stats.clone(),
        sources,
        gaps: model.gaps.clone(),
        log: first.log,
        mana: first.mana,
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
}

#[derive(Default, Clone)]
struct Tally {
    damage: f64,
    casts: f64,
    hits: f64,
    crits: f64,
    misses: f64,
    ticks: f64,
}

struct DotState {
    next_tick: f64,
    ticks_left: u32,
    tick_damage: f64,
    rap_per_tick: f64,
    /// Talent damage multiplier and armor, fixed when the damage over time is applied.
    modifier: f64,
    can_crit: bool,
}

pub(crate) struct RunOut {
    pub(crate) total: f64,
    tally: Vec<Tally>,
    log: Vec<LogEntry>,
    mana: Vec<ManaPoint>,
    /// Damage per timeline bucket.
    timeline: Vec<f64>,
}

impl RunOut {
    /// Adds damage dealt at time `t` to the total and to its timeline bucket.
    fn add(&mut self, t: f64, damage: f64) {
        self.total += damage;
        let last = self.timeline.len().saturating_sub(1);
        if let Some(b) = self
            .timeline
            .get_mut(((t / TIMELINE_SECONDS) as usize).min(last))
        {
            *b += damage;
        }
    }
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
    armor_mult: f64,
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
        if f.iterations == 0 {
            return Err("iterations must be at least 1".into());
        }
        let stats = derive_stats(data, c)?;
        let mut used = Usage::default();
        used.add(&stats.gaps);
        let talents = talent_bonuses(data, c, &mut used)?;

        let mut abilities = Vec::new();
        for name in &c.rotation {
            let tagged = data
                .abilities
                .get(name)
                .ok_or_else(|| format!("unknown ability in rotation: {name}"))?;
            if let Some(t) = &tagged.value.talent {
                if c.talents.get(t).copied().unwrap_or(0) == 0 {
                    continue; // talent not taken: the rotation skips the ability
                }
            }
            let mut a = used.read(&format!("ability:{name}"), tagged).clone();
            a.flat_damage = a.flat_damage_at(c.level);
            a.mana_cost = (a.mana_cost * (1.0 + talents.mana_cost_percent(name) / 100.0)).max(0.0);
            a.cooldown = (a.cooldown + talents.cooldown_seconds(name)).max(0.0);
            if a.cooldown <= 0.0 && !a.on_gcd && a.cast_time <= 0.0 {
                return Err(format!(
                    "{name} needs a cooldown, a cast time or the global cooldown"
                ));
            }
            if let Some(d) = &a.dot {
                if d.tick_interval <= 0.0 || d.duration < d.tick_interval {
                    return Err(format!("{name} has an invalid damage-over-time"));
                }
            }
            abilities.push((name.clone(), a));
        }

        let armor_mult = if f.target_armor > 0.0 {
            let k = data.value(&mut used, "armor_constant_base")?
                + data.value(&mut used, "armor_constant_per_level")? * c.level as f64;
            1.0 - (f.target_armor / (f.target_armor + k)).clamp(0.0, 0.75)
        } else {
            1.0
        };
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
        let mana_tick = data.value(&mut used, "mana_tick_seconds")?;
        if !(mana_tick > 0.0) {
            return Err("mana_tick_seconds must be above 0".into());
        }
        // Classic: spirit gives base + per_spirit x spirit mana every 2 s.
        let spirit_tick = (data.value(&mut used, "spirit_regen_base")?
            + data.value(&mut used, "spirit_regen_per_spirit")? * stats.spirit)
            * mana_tick
            / 2.0;
        let five_second_rule = data.value(&mut used, "five_second_rule_seconds")?;
        let regen_cap_percent = data.value(&mut used, "regen_while_casting_cap_percent")?;
        Ok(Self {
            fight: f,
            stats,
            auto: &data.auto_attack,
            abilities,
            crit_mult,
            damage_mult,
            armor_mult,
            rap_divisor,
            gcd,
            mana_tick,
            spirit_tick,
            mp5_tick: c.mp5 * mana_tick / 5.0,
            five_second_rule,
            regen_cap_percent,
            regen_while_casting_percent: talents.regen_while_casting_percent,
            triggered: talents.triggered.clone(),
            rap_norm_speed: data.value(&mut used, "rap_normalized_speed")?,
            gaps: used.into_gaps(),
        })
    }

    pub(crate) fn gaps(&self) -> &[Gap] {
        &self.gaps
    }

    fn source_names(&self) -> Vec<String> {
        std::iter::once(self.auto.name.clone())
            .chain(self.abilities.iter().map(|(n, _)| n.clone()))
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

    fn roll(&self, rng: &mut Rng, can_crit: bool) -> Outcome {
        let u = rng.unit() * 100.0;
        if u < self.stats.miss_percent {
            Outcome::Miss
        } else if can_crit && u < self.stats.miss_percent + self.stats.crit_percent {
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

    pub(crate) fn run(&self, seed: u64, record: bool) -> RunOut {
        let n = self.abilities.len();
        let end = self.fight.duration_seconds;
        let mut rng = Rng(seed);
        let mut out = RunOut {
            total: 0.0,
            tally: vec![Tally::default(); n + 1],
            log: Vec::new(),
            mana: Vec::new(),
            timeline: vec![0.0; (end / TIMELINE_SECONDS).ceil().max(1.0) as usize],
        };
        let mut t = 0.0;
        let mut next_auto = 0.0;
        let mut casting: Option<(f64, usize)> = None;
        let mut gcd_ready = 0.0;
        let mut cd_ready = vec![0.0; n];
        let mut buff_until = vec![f64::NEG_INFINITY; n];
        let mut dots: Vec<Option<DotState>> = (0..n).map(|_| None).collect();
        let mut mana = self.stats.mana;
        let mut last_mana_use = f64::NEG_INFINITY;
        let mut trigger_until = vec![f64::NEG_INFINITY; self.triggered.len()];
        let mut next_mana_tick = self.mana_tick;
        let mut next_sample = 0.0;

        let log = |out: &mut RunOut, t: f64, src: usize, event: &str, damage: f64| {
            if record && out.log.len() < LOG_LIMIT {
                let source = if src == 0 {
                    self.auto.name.clone()
                } else {
                    self.abilities[src - 1].0.clone()
                };
                out.log.push(LogEntry {
                    time: t,
                    source,
                    event: event.into(),
                    damage,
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

        loop {
            if record {
                sample(&mut out, &mut next_sample, t - EPS, mana);
            }
            let rap = self.stats.attack_power
                + (0..n)
                    .filter(|&i| buff_until[i] > t + EPS)
                    .filter_map(|i| self.abilities[i].1.buff.as_ref())
                    .map(|b| b.rap_bonus)
                    .sum::<f64>();
            let haste: f64 = (0..n)
                .filter(|&i| buff_until[i] > t + EPS)
                .filter_map(|i| self.abilities[i].1.buff.as_ref())
                .map(|b| 1.0 + b.haste_percent / 100.0)
                .product();
            let interval = self.stats.attack_interval / haste;

            // Finish a cast.
            if let Some((cast_end, i)) = casting {
                if cast_end <= t + EPS {
                    casting = None;
                    // Mana is taken when the cast finishes (checked when it starts),
                    // which is also when the five-second rule starts.
                    let cost = self.abilities[i].1.mana_cost;
                    mana -= cost;
                    if cost > 0.0 {
                        last_mana_use = t;
                    }
                    let dealt = self.resolve(
                        i,
                        t,
                        rap,
                        &mut rng,
                        &mut out,
                        &mut dots,
                        &mut buff_until,
                        &mut trigger_until,
                        &log,
                    );
                    out.add(t, dealt);
                    if self.abilities[i].1.resets_auto_shot {
                        next_auto = t + interval;
                    }
                }
            }

            // The auto attack fires during casts unless the cast blocks it.
            let blocked = casting.is_some_and(|(_, i)| self.abilities[i].1.blocks_auto_shot);
            if !blocked && next_auto <= t + EPS {
                let o = self.roll(&mut rng, true);
                let tl = &mut out.tally[0];
                tl.casts += 1.0;
                let dmg = match o {
                    Outcome::Miss => {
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
                            * self.armor_mult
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
                        out.add(t, dmg);
                        log(&mut out, t, i + 1, "tick", dmg);
                    }
                }
            }

            // Mana regeneration.
            if next_mana_tick <= t + EPS {
                let share = if t < last_mana_use + self.five_second_rule - EPS {
                    let active: f64 = self
                        .triggered
                        .iter()
                        .zip(&trigger_until)
                        .filter(|(_, until)| **until > t + EPS)
                        .map(|(e, _)| e.amount)
                        .sum();
                    (self.regen_while_casting_percent + active).min(self.regen_cap_percent) / 100.0
                } else {
                    1.0
                };
                mana = (mana + self.mp5_tick + self.spirit_tick * share).min(self.stats.mana);
                next_mana_tick += self.mana_tick;
            }

            // Rotation: first usable ability in priority order.
            while casting.is_none() {
                let pick = (0..n).find(|&i| {
                    let a = &self.abilities[i].1;
                    cd_ready[i] <= t + EPS
                        && mana + EPS >= a.mana_cost
                        && !(a.on_gcd && gcd_ready > t + EPS)
                        && !(a.buff.is_some() && buff_until[i] > t + EPS)
                        && !(a.dot.is_some() && dots[i].is_some())
                });
                let Some(i) = pick else { break };
                let a = &self.abilities[i].1;
                if a.cast_time <= 0.0 {
                    mana -= a.mana_cost;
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
                        &log,
                    );
                    out.add(t, dealt);
                }
            }

            // Advance to the next event.
            let mut next = f64::INFINITY;
            if let Some((e, _)) = casting {
                next = next.min(e);
            }
            // Auto Shot keeps its own clock unless the current cast blocks it.
            if !casting.is_some_and(|(_, i)| self.abilities[i].1.blocks_auto_shot) {
                next = next.min(next_auto);
            }
            let later = |x: f64| if x > t + EPS { x } else { f64::INFINITY };
            next = next.min(later(gcd_ready)).min(next_mana_tick);
            for i in 0..n {
                next = next.min(later(cd_ready[i])).min(later(buff_until[i]));
                if let Some(d) = &dots[i] {
                    next = next.min(d.next_tick);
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
        log: &impl Fn(&mut RunOut, f64, usize, &str, f64),
    ) -> f64 {
        let a = &self.abilities[i].1;
        if let Some(b) = &a.buff {
            buff_until[i] = t + b.duration;
        }
        if !a.deals_direct_damage() && a.dot.is_none() {
            log(out, t, i + 1, "buff", 0.0);
            return 0.0;
        }
        let o = self.roll(rng, a.can_crit);
        let tl = &mut out.tally[i + 1];
        let mut dmg = 0.0;
        match o {
            Outcome::Miss => tl.misses += 1.0,
            Outcome::Hit => tl.hits += 1.0,
            Outcome::Crit => tl.crits += 1.0,
        }
        if o != Outcome::Miss {
            let armor = if a.armor_applies {
                self.armor_mult
            } else {
                1.0
            };
            if a.deals_direct_damage() {
                let weapon = if a.weapon_damage {
                    self.weapon_hit(rng, rap, a.normalized_speed)
                } else {
                    0.0
                };
                let crit = if o == Outcome::Crit {
                    self.crit_mult[i + 1]
                } else {
                    1.0
                };
                dmg = (weapon + a.flat_damage + a.rap_coefficient * rap)
                    * self.damage_mult[i + 1]
                    * armor
                    * crit
                    * self.fight.damage_factor(t);
            }
            if let Some(d) = &a.dot {
                let ticks = (d.duration / d.tick_interval).round().max(1.0) as u32;
                dots[i] = Some(DotState {
                    next_tick: t + d.tick_interval,
                    ticks_left: ticks,
                    tick_damage: d.total_damage / ticks as f64,
                    rap_per_tick: d.rap_total_coefficient / ticks as f64,
                    modifier: self.damage_mult[i + 1] * armor,
                    can_crit: d.can_crit,
                });
            }
        }
        // Talent effects started by this ability's hit or crit.
        let name = &self.abilities[i].0;
        for (k, e) in self.triggered.iter().enumerate() {
            let fires = match e.trigger.on {
                TriggerEvent::Hit => o != Outcome::Miss,
                TriggerEvent::Crit => o == Outcome::Crit,
            };
            if fires
                && e.trigger.abilities.iter().any(|a| a == name)
                && (e.chance >= 1.0 || rng.unit() < e.chance)
            {
                trigger_until[k] = t + e.trigger.seconds;
            }
        }
        out.tally[i + 1].damage += dmg;
        log(out, t, i + 1, outcome_name(o), dmg);
        dmg
    }
}

fn outcome_name(o: Outcome) -> &'static str {
    match o {
        Outcome::Miss => "miss",
        Outcome::Hit => "hit",
        Outcome::Crit => "crit",
    }
}
