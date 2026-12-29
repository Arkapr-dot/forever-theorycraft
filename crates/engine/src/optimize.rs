//! Rotation search (M11, first part): the best order, entries and conditions of
//! the rotation for one character, gear and fight, found by simulating.
//!
//! A greedy coordinate search. Every candidate runs the same fights (the same
//! seeds), so the paired differences hold little noise. Each step screens every
//! candidate of a pass on the first few fights, runs the most promising on all
//! search fights, and keeps the best of them when it beats the current best by
//! more than two standard errors and 0.1%. An entry the rotation never uses is
//! removed: taking it out changes no fight. When the found rotation does worse
//! than the start on the character's own fights, the start is kept.

use crate::cache::{EvalCache, data_fingerprint, eval_key};
use crate::data::{Ability, ClassData, Gap};
use crate::sim::{Model, mean_sd};
use crate::stats::{Character, RotationCondition};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};

/// Fights per candidate during the search.
pub const SEARCH_FIGHTS: u64 = 400;
/// Fights each candidate runs first; only the most promising run all `SEARCH_FIGHTS`.
pub const SCREEN_FIGHTS: u64 = 40;
/// Candidates per step that run all the search fights.
const FINALISTS: usize = 4;
/// The same for a rough search, one of many inside a talent search.
const ROUGH_FIGHTS: u64 = 100;
const ROUGH_SCREEN: u64 = 10;
/// Most fights one search simulates, the start's not counted.
pub const MAX_SEARCH_FIGHTS: u64 = 80_000;
/// Rounds of all passes, at most.
const ROUNDS: usize = 3;
/// The search fights start this far from the character's seed, so the final
/// comparison runs on fights the search did not tune for.
pub(crate) const SEARCH_SEED_OFFSET: u64 = 1_000_003;

#[derive(Debug, Clone, Serialize)]
pub struct RotationStep {
    /// What changed, in words.
    pub change: String,
    /// Mean total DPS over the search fights after this change.
    pub dps: f64,
}

/// One ability's net change from the starting to the found rotation.
#[derive(Debug, Clone, Serialize)]
pub struct RotationChange {
    /// What is different now, in words, for example "Serpent sting: refresh with 3 s left".
    pub change: String,
    /// The search gains of every step that changed this ability, added up
    /// (search fights; the steps build on each other, so this is a share, not a test of its own).
    pub gain: f64,
}

#[derive(Debug, Clone, Serialize)]
pub struct RotationResult {
    pub rotation: Vec<String>,
    pub rotation_conditions: BTreeMap<String, RotationCondition>,
    /// The chosen rank per ability (learn level); a missing ability uses its highest rank.
    pub ability_ranks: BTreeMap<String, u32>,
    /// Mean total DPS of the starting and the found rotation, over the
    /// character's own fights (`iterations` from its seed).
    pub dps_before: f64,
    pub dps_after: f64,
    /// Mean total DPS of the start over the search fights; `steps` continue from it.
    pub search_start_dps: f64,
    /// The kept changes in the order the search found them; a later step can
    /// undo or overwrite an earlier one.
    pub steps: Vec<RotationStep>,
    /// The net difference per ability, in the order of the found rotation, removed abilities last.
    pub changes: Vec<RotationChange>,
    /// Candidates simulated (screened).
    pub evaluations: usize,
    /// Fights the search simulated, the start's and the final comparison's not counted.
    pub search_fights: u64,
    pub iterations: u32,
    pub gaps: Vec<Gap>,
}

pub fn optimize_rotation(data: &ClassData, c: &Character) -> Result<RotationResult, String> {
    optimize_rotation_with_progress(data, c, &mut |_, _| {})
}

/// `optimize_rotation`, reporting `(fights done, total)` to `report` as it goes.
/// The total assumes the whole candidate budget; a search that stops early jumps to the end.
pub fn optimize_rotation_with_progress(
    data: &ClassData,
    c: &Character,
    report: &mut dyn FnMut(u64, u64),
) -> Result<RotationResult, String> {
    let mut cache = crate::cache::global()
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    optimize_rotation_cached(data, c, report, &mut cache)
}

/// `optimize_rotation_with_progress` with an explicit cache of simulated fights.
/// The result is the same with any cache, an empty or a disabled one included.
pub fn optimize_rotation_cached(
    data: &ClassData,
    c: &Character,
    report: &mut dyn FnMut(u64, u64),
    cache: &mut EvalCache,
) -> Result<RotationResult, String> {
    optimize_rotation_for(data, c, report, cache, None, false)
}

/// The rotation search for a goal's objective (the damage its schools and kinds count)
/// instead of total DPS; `None` is the plain search.
pub fn optimize_rotation_for(
    data: &ClassData,
    c: &Character,
    report: &mut dyn FnMut(u64, u64),
    cache: &mut EvalCache,
    goal: Option<&crate::goal::Goal>,
    rough: bool,
) -> Result<RotationResult, String> {
    let (search, screen, full) = if rough {
        (ROUGH_FIGHTS, ROUGH_SCREEN as usize, ROUGH_FIGHTS)
    } else {
        let screen = SCREEN_FIGHTS.min(SEARCH_FIGHTS) as usize;
        (SEARCH_FIGHTS, screen, c.fight.iterations as u64)
    };
    let total = MAX_SEARCH_FIGHTS + search + 2 * full;
    let mut s = Search {
        data,
        data_fp: data_fingerprint(data),
        cache,
        done: 0,
        total,
        report,
        evaluations: 0,
        fights: 0,
        goal,
    };
    let start = c.clone();
    let mut best = start.clone();
    let mut best_runs = s
        .score(&best, 0..search, true)?
        .ok_or("the rotation cannot run")?;
    s.fights = 0;
    let search_start_dps = mean_sd(&best_runs).0;
    let mut steps = Vec::new();
    let mut gains: BTreeMap<String, f64> = BTreeMap::new();
    let mut moved = BTreeSet::new();

    for _ in 0..ROUNDS {
        let mut improved = false;
        for pass in [
            // Ranks first: a spell too dear at its highest rank is never used and would be removed.
            Pass::Ranks,
            Pass::Remove,
            Pass::Add,
            Pass::Order,
            Pass::Conditions,
            Pass::AddHeld,
            Pass::AddTwo,
        ] {
            while let Some(step) = s.step(&best, &best_runs, pass, screen)? {
                let Step {
                    cand,
                    id,
                    change,
                    runs,
                    unused,
                } = step;
                let dps = mean_sd(&runs).0;
                let gain = dps - mean_sd(&best_runs).0;
                *gains.entry(id.clone()).or_default() += gain;
                // A place change, also when an entry comes back after it was removed.
                if matches!(pass, Pass::Order)
                    || matches!(pass, Pass::Add) && start.rotation.contains(&id)
                {
                    moved.insert(id);
                }
                steps.push(RotationStep {
                    change: if unused {
                        format!("{change} (never used)")
                    } else {
                        format!("{change} ({gain:+.1} DPS)")
                    },
                    dps,
                });
                best = cand;
                best_runs = runs;
                improved = true;
            }
        }
        if !improved || s.fights >= MAX_SEARCH_FIGHTS {
            break;
        }
    }

    s.done = total - 2 * full;
    let before = s
        .score(&start, 0..full, false)?
        .ok_or("the rotation cannot run")?;
    let mut after = s
        .score(&best, 0..full, false)?
        .ok_or("the rotation cannot run")?;
    let mut changes = net_changes(data, &start, &best, &gains, &moved);
    // The search fights can favour a change by chance: keep the start when the found
    // rotation does worse on fights the search never saw.
    if mean_sd(&after).0 < mean_sd(&before).0 {
        best = start;
        after = before.clone();
        steps.clear();
        changes.clear();
    }
    let gaps = Model::new(data, &best)?.gaps().to_vec();
    Ok(RotationResult {
        rotation: best.rotation,
        rotation_conditions: best.rotation_conditions,
        ability_ranks: best.ability_ranks,
        dps_before: mean_sd(&before).0,
        dps_after: mean_sd(&after).0,
        search_start_dps,
        steps,
        changes,
        evaluations: s.evaluations,
        search_fights: s.fights,
        iterations: c.fight.iterations,
        gaps,
    })
}

/// A kept change: the new best, the ability it changes, the change in words and its search fights.
struct Step {
    cand: Character,
    id: String,
    change: String,
    runs: Vec<f64>,
    unused: bool,
}

struct Search<'a, 'r> {
    data: &'a ClassData,
    data_fp: u64,
    cache: &'r mut EvalCache,
    done: u64,
    total: u64,
    report: &'r mut dyn FnMut(u64, u64),
    evaluations: usize,
    fights: u64,
    goal: Option<&'r crate::goal::Goal>,
}

/// Per-fight objective (total DPS without a goal) of the fights in `range`, from the cache
/// or simulated; `None` when the character cannot be simulated. `search` fights start
/// `SEARCH_SEED_OFFSET` after the character's seed.
pub(crate) fn goal_runs(
    data: &ClassData,
    data_fp: u64,
    cache: &mut EvalCache,
    c: &Character,
    goal: Option<&crate::goal::Goal>,
    range: std::ops::Range<u64>,
    search: bool,
) -> Option<Vec<f64>> {
    let fp = data_fp ^ goal.map_or(0, |g| g.fingerprint());
    let key = eval_key(fp, c, search, range.clone());
    if let Some(runs) = cache.get(key) {
        return Some(runs);
    }
    // The search aims a little above the damage shares a goal asks for: a build right on the
    // line can miss it on other fights.
    let strict = goal.filter(|_| search).map(|g| g.with_share_margin());
    let (mut runs, checks) = fight_runs(data, c, strict.as_ref().or(goal), range, search)?;
    // A build that breaks a rule scores far below any build that keeps it, by how far it is.
    let broken: f64 = checks
        .iter()
        .filter(|k| !k.ok)
        .map(|k| 1.0 + k.shortfall)
        .sum();
    runs.iter_mut()
        .for_each(|x| *x -= crate::idea::PENALTY * broken);
    cache.insert(key, runs.clone());
    Some(runs)
}

/// The rules of `goal` on the fights `0..iterations` of `c`, as the result reports them.
pub(crate) fn goal_checks(
    data: &ClassData,
    c: &Character,
    goal: &crate::goal::Goal,
) -> Option<Vec<crate::idea::Check>> {
    Some(fight_runs(data, c, Some(goal), 0..c.fight.iterations as u64, false)?.1)
}

/// The per-fight objective and the goal's rules checked on the damage of all those fights.
fn fight_runs(
    data: &ClassData,
    c: &Character,
    goal: Option<&crate::goal::Goal>,
    range: std::ops::Range<u64>,
    search: bool,
) -> Option<(Vec<f64>, Vec<crate::idea::Check>)> {
    let model = Model::new(data, c).ok()?;
    let first = if search {
        c.fight.seed.wrapping_add(SEARCH_SEED_OFFSET)
    } else {
        c.fight.seed
    };
    let mask = goal.map(|g| crate::sim::goal_mask(&model, data, g));
    let labels = crate::sim::row_labels(&model, data);
    let mut rows = vec![0.0; labels.len()];
    let runs: Vec<f64> = range
        .map(|i| {
            let r = model.run(first.wrapping_add(i), false);
            crate::sim::add_row_damage(&model, &r, &mut rows);
            match &mask {
                Some(m) => crate::sim::goal_dps(&model, &r, m),
                None => c.fight.goal_dps(&r),
            }
        })
        .collect();
    let checks = match goal {
        Some(g) if g.has_rules() => g.checks(
            data,
            c,
            &crate::idea::Rows {
                labels: &labels,
                damage: &rows,
            },
        ),
        _ => Vec::new(),
    };
    Some((runs, checks))
}

impl Search<'_, '_> {
    /// Total DPS per fight for the fights in `range`, or `None` when the
    /// candidate is not a valid rotation.
    fn score(
        &mut self,
        c: &Character,
        range: std::ops::Range<u64>,
        search: bool,
    ) -> Result<Option<Vec<f64>>, String> {
        let n = range.end - range.start;
        if search {
            self.fights += n;
        }
        let runs = goal_runs(
            self.data,
            self.data_fp,
            self.cache,
            c,
            self.goal,
            range,
            search,
        );
        self.done += n;
        (self.report)(self.done.min(self.total), self.total);
        Ok(runs)
    }

    /// The best change of one pass on `best`, or `None` when no candidate beats it
    /// (or the fight budget is spent). Every candidate runs the first `screen`
    /// search fights; the `FINALISTS` best of them run the rest.
    fn step(
        &mut self,
        best: &Character,
        best_runs: &[f64],
        pass: Pass,
        screen: usize,
    ) -> Result<Option<Step>, String> {
        let all = best_runs.len() as u64;
        let head_dps = mean_sd(&best_runs[..screen]).0;
        // (screen gain, candidate, id, change, runs so far)
        let mut screened = Vec::new();
        for (cand, id, change) in candidates(self.data, best, pass) {
            if self.fights >= MAX_SEARCH_FIGHTS {
                break;
            }
            self.evaluations += 1;
            let Some(mut runs) = self.score(&cand, 0..screen as u64, true)? else {
                continue;
            };
            // Removing an entry the rotation never used gives the very same fights.
            if matches!(pass, Pass::Remove)
                && cand.rotation.len() < best.rotation.len()
                && runs[..] == best_runs[..screen]
            {
                if let Some(rest) = self.score(&cand, screen as u64..all, true)? {
                    runs.extend(rest);
                    if runs == best_runs {
                        return Ok(Some(Step {
                            cand,
                            id,
                            change,
                            runs,
                            unused: true,
                        }));
                    }
                }
            }
            let gain = mean_sd(&runs[..screen]).0 - head_dps;
            if gain > 0.0 {
                screened.push((gain, cand, id, change, runs));
            }
        }
        // The most promising first; ties keep the candidate order.
        screened.sort_by(|a, b| b.0.total_cmp(&a.0));
        let mut found: Option<Step> = None;
        for (_, cand, id, change, mut runs) in screened.into_iter().take(FINALISTS) {
            if runs.len() < all as usize {
                let Some(rest) = self.score(&cand, screen as u64..all, true)? else {
                    continue;
                };
                runs.extend(rest);
            }
            let top = found
                .as_ref()
                .map_or(f64::NEG_INFINITY, |f| mean_sd(&f.runs).0);
            if better(&runs, best_runs) && mean_sd(&runs).0 > top {
                found = Some(Step {
                    cand,
                    id,
                    change,
                    runs,
                    unused: false,
                });
            }
        }
        Ok(found)
    }
}

/// Paired comparison on the same fights: more than two standard errors and 0.1% better.
fn better(cand: &[f64], best: &[f64]) -> bool {
    let diffs: Vec<f64> = cand.iter().zip(best).map(|(a, b)| a - b).collect();
    let (m, sd) = mean_sd(&diffs);
    let se = sd / (diffs.len() as f64).sqrt();
    let base = mean_sd(best).0;
    m > 2.0 * se && m > 0.001 * base.abs()
}

#[derive(Clone, Copy)]
enum Pass {
    Remove,
    Add,
    /// An ability at any place, used only with 40%+ mana: one that would drain the mana may
    /// only pay off held back. The conditions pass then finds the best limit.
    AddHeld,
    /// Two abilities at once, each at its usual place: a costly spell and the potion that
    /// pays for it are worth nothing alone.
    AddTwo,
    Order,
    /// A lower rank (less mana), or back to the highest.
    Ranks,
    Conditions,
}

fn name(id: &str) -> String {
    let s = id.replace('_', " ");
    let mut ch = s.chars();
    ch.next()
        .map(|f| f.to_uppercase().collect::<String>() + ch.as_str())
        .unwrap_or_default()
}

fn ability<'a>(data: &'a ClassData, id: &str) -> Option<&'a Ability> {
    data.abilities.get(id).map(|a| &a.value)
}

/// An ability the search may add: learned at this level, the talent is there, and it is not
/// a weapon proc.
fn usable(data: &ClassData, c: &Character, id: &str) -> bool {
    ability(data, id).is_some_and(|a| {
        a.weapon_proc.is_none()
            && a.learned_at(c.level)
            && data.fits_form(c, a)
            && a.talent
                .as_ref()
                .is_none_or(|t| c.talents.get(t).copied().unwrap_or(0) > 0)
    })
}

/// The ranks of `a` trained at `level`: (learn level, words), lowest first.
fn trained_ranks(a: &Ability, level: u32) -> Vec<(u32, String)> {
    let mut r: Vec<(u32, String)> = a
        .ranks
        .iter()
        .filter(|r| r.level <= level)
        .map(|r| {
            let words = r.rank.map_or(format!("the level {} rank", r.level), |n| {
                format!("rank {n}")
            });
            (r.level, words)
        })
        .collect();
    r.sort_by_key(|x| x.0);
    r
}

/// The rank `c` uses for `id` in words, `None` for the highest.
fn rank_words(data: &ClassData, c: &Character, id: &str) -> Option<String> {
    let chosen = *c.ability_ranks.get(id)?;
    let a = ability(data, id)?;
    trained_ranks(a, c.level)
        .into_iter()
        .find(|(l, _)| *l == chosen)
        .map(|(_, w)| w)
}

fn lasts(a: &Ability) -> bool {
    a.buff.is_some() || a.dot.is_some()
}

fn uses_points(a: &Ability) -> bool {
    a.finisher || a.needs_combo_points
}

/// Where an added ability goes: openers first, then cooldowns (and abilities that
/// let an opener be used without stealth), then finishers, then the rest, and always before a weapon proc at the end.
fn insert_at(data: &ClassData, rotation: &[String], a: &Ability) -> usize {
    let rank = |x: &Ability| {
        if x.requires_stealth {
            0
        } else if x.weapon_proc.is_some() {
            4
        } else if uses_points(x) {
            2
        } else if x.ignores_stealth_for.is_some()
            || (x.cooldown > 0.0 && !x.deals_direct_damage() && x.dot.is_none())
        {
            1
        } else {
            3
        }
    };
    let r = rank(a);
    rotation
        .iter()
        .position(|id| ability(data, id).is_some_and(|x| rank(x) > r))
        .unwrap_or(rotation.len())
}

/// Puts `id` into the rotation at `at` (`None`: its usual place), together with an ability it
/// cannot be used without: the Seal of a Judgement, the damage over time Conflagrate burns.
fn add_ability(data: &ClassData, c: &mut Character, id: &str, at: Option<usize>) {
    let Some(a) = ability(data, id) else { return };
    let at = at.unwrap_or_else(|| insert_at(data, &c.rotation, a));
    c.rotation.insert(at, id.to_string());
    for need in [&a.requires_seal, &a.requires_dot].into_iter().flatten() {
        if !c.rotation.contains(need)
            && usable(data, c, need)
            && let Some(n) = ability(data, need)
        {
            let at = insert_at(data, &c.rotation, n).min(at);
            c.rotation.insert(at, need.clone());
        }
    }
}

/// Adds the abilities `talent` teaches to the rotation.
pub(crate) fn add_taught(data: &ClassData, c: &mut Character, talent: &str) {
    for (id, a) in &data.abilities {
        if a.value.talent.as_deref() == Some(talent)
            && !a.value.passive
            && !c.rotation.contains(id)
            && usable(data, c, id)
            // Not without the Seal it judges, which can be another talent's.
            && [&a.value.requires_seal, &a.value.requires_dot]
                .into_iter()
                .flatten()
                .all(|need| usable(data, c, need))
        {
            add_ability(data, c, id, None);
        }
    }
}

/// The candidates of a pass on `c`, each with the ability it changes and its description.
fn candidates(data: &ClassData, c: &Character, pass: Pass) -> Vec<(Character, String, String)> {
    let mut all = Vec::new();
    let rot = &c.rotation;
    match pass {
        Pass::Remove => {
            for (i, id) in rot.iter().enumerate() {
                let Some(a) = ability(data, id) else { continue };
                if a.weapon_proc.is_some() {
                    continue;
                }
                // A spell that drains the mana may do better held back than removed: try that first.
                let now = c.rotation_conditions.get(id).cloned().unwrap_or_default();
                if a.mana_cost > 0.0 && now.min_mana_percent.is_none() {
                    for m in [20.0, 40.0, 60.0] {
                        let mut n = c.clone();
                        let mut k = now.clone();
                        k.min_mana_percent = Some(m);
                        n.rotation_conditions.insert(id.clone(), k);
                        all.push((n, id.clone(), format!("{}: only with {m}%+ mana", name(id))));
                    }
                }
                {
                    let mut n = c.clone();
                    n.rotation.remove(i);
                    n.rotation_conditions.remove(id);
                    drop_links(&mut n, id);
                    all.push((n, id.clone(), format!("{}: removed", name(id))));
                }
            }
        }
        Pass::Add => {
            for (id, a) in &data.abilities {
                if rot.contains(id) || !usable(data, c, id) {
                    continue;
                }
                // The usual place first, then every other place.
                let usual = insert_at(data, rot, &a.value);
                let places = std::iter::once(usual).chain((0..=rot.len()).filter(|&p| p != usual));
                for at in places {
                    let mut n = c.clone();
                    add_ability(data, &mut n, id, Some(at));
                    all.push((
                        n,
                        id.clone(),
                        format!("{}: added at place {}", name(id), at + 1),
                    ));
                }
            }
        }
        Pass::AddHeld => {
            for (id, a) in &data.abilities {
                if a.value.mana_cost <= 0.0 || rot.contains(id) || !usable(data, c, id) {
                    continue;
                }
                for at in 0..=rot.len() {
                    let mut n = c.clone();
                    add_ability(data, &mut n, id, Some(at));
                    let k = n.rotation_conditions.entry(id.clone()).or_default();
                    k.min_mana_percent = Some(40.0);
                    let text = format!("added at place {}, only with 40%+ mana", at + 1);
                    all.push((n, id.clone(), format!("{}: {text}", name(id))));
                }
            }
        }
        Pass::AddTwo => {
            let new: Vec<&String> = data
                .abilities
                .keys()
                .filter(|id| !rot.contains(id) && usable(data, c, id))
                .collect();
            for (i, a) in new.iter().enumerate() {
                for b in &new[i + 1..] {
                    let mut n = c.clone();
                    add_ability(data, &mut n, a, None);
                    if n.rotation.contains(b) {
                        continue; // brought along by the first
                    }
                    add_ability(data, &mut n, b, None);
                    all.push((
                        n,
                        (*a).clone(),
                        format!("{}: added with {}", name(a), name(b)),
                    ));
                }
            }
        }
        Pass::Order => {
            // Each entry to every other place; moving `i` just below its neighbour
            // is the same as moving the neighbour up, so it is left out.
            let moves = |id: &String| ability(data, id).is_some_and(|a| a.weapon_proc.is_none());
            for i in 0..rot.len() {
                if !moves(&rot[i]) {
                    continue;
                }
                for j in 0..rot.len() {
                    if j == i || j == i + 1 && moves(&rot[j]) {
                        continue;
                    }
                    let mut n = c.clone();
                    let id = n.rotation.remove(i);
                    n.rotation.insert(j, id);
                    let way = if j < i { "above" } else { "below" };
                    all.push((
                        n,
                        rot[i].clone(),
                        format!("{}: moved {way} {}", name(&rot[i]), name(&rot[j])),
                    ));
                }
            }
        }
        Pass::Ranks => {
            for id in rot {
                let Some(a) = ability(data, id) else { continue };
                let ranks = trained_ranks(a, c.level);
                if a.weapon_proc.is_some() || ranks.len() < 2 {
                    continue;
                }
                let top = ranks.last().map(|r| r.0);
                let now = c.ability_ranks.get(id).copied().or(top);
                for (level, words) in &ranks {
                    if Some(*level) == now {
                        continue;
                    }
                    let mut n = c.clone();
                    if Some(*level) == top {
                        n.ability_ranks.remove(id);
                    } else {
                        n.ability_ranks.insert(id.clone(), *level);
                    }
                    all.push((n, id.clone(), format!("{}: {words}", name(id))));
                }
            }
        }
        Pass::Conditions => {
            for id in rot {
                let Some(a) = ability(data, id) else { continue };
                if a.weapon_proc.is_some() {
                    continue;
                }
                let now = c.rotation_conditions.get(id).cloned().unwrap_or_default();
                let mut set = |f: &dyn Fn(&mut RotationCondition), text: String| {
                    let mut k = now.clone();
                    f(&mut k);
                    if k != now {
                        let mut n = c.clone();
                        n.rotation_conditions.insert(id.clone(), k);
                        all.push((n, id.clone(), format!("{}: {text}", name(id))));
                    }
                };
                if uses_points(a) {
                    for p in 1..=5u32 {
                        set(
                            &|k| k.min_combo_points = Some(p),
                            format!("use at {p}+ combo points"),
                        );
                    }
                }
                if lasts(a) {
                    for s in [1.0, 2.0, 3.0] {
                        set(
                            &|k| k.refresh_below = Some(s),
                            format!("refresh with {s} s left"),
                        );
                    }
                }
                if uses_points(a) {
                    for other in rot {
                        if other != id && ability(data, other).is_some_and(lasts) {
                            let o = other.clone();
                            set(
                                &move |k| k.buff_up = Some(o.clone()),
                                format!("only while {} is up", name(other)),
                            );
                        }
                    }
                }
                if a.mana_cost > 0.0 {
                    for m in [20.0, 40.0, 60.0] {
                        set(
                            &|k| k.min_mana_percent = Some(m),
                            format!("only with {m}%+ mana"),
                        );
                    }
                }
                // Evocation gives the most when little mana is left.
                if a.regen_burst.is_some() {
                    for m in [10.0, 20.0, 40.0] {
                        set(
                            &|k| k.max_mana_percent = Some(m),
                            format!("use at {m}% mana or less"),
                        );
                    }
                }
                if a.energy_cost > 0.0 {
                    for e in [40.0, 60.0, 80.0] {
                        set(&|k| k.min_energy = Some(e), format!("wait for {e} energy"));
                    }
                }
                let boosts = a
                    .buff
                    .as_ref()
                    .is_some_and(|b| b.energy_regen_percent > 0.0 || b.haste_percent > 0.0);
                if boosts && a.cooldown > 0.0 {
                    for e in [30.0, 50.0] {
                        set(
                            &|k| k.max_energy = Some(e),
                            format!("use at {e} energy or less"),
                        );
                    }
                }
                if a.max_targets > 1 && c.fight.targets.iter().any(|w| w.extra_targets > 0) {
                    set(&|k| k.min_targets = Some(2), "only with 2+ targets".into());
                }
                if now != RotationCondition::default() {
                    let mut n = c.clone();
                    n.rotation_conditions.remove(id);
                    all.push((n, id.clone(), format!("{}: no conditions", name(id))));
                }
            }
        }
    }
    all
}

/// Each changed ability once, as it differs between `start` and `best`.
fn net_changes(
    data: &ClassData,
    start: &Character,
    best: &Character,
    gains: &BTreeMap<String, f64>,
    moved: &BTreeSet<String>,
) -> Vec<RotationChange> {
    let removed = start
        .rotation
        .iter()
        .filter(|id| !best.rotation.contains(id));
    let mut out = Vec::new();
    for id in best.rotation.iter().chain(removed) {
        let was = start.rotation.iter().position(|x| x == id);
        let now = best.rotation.iter().position(|x| x == id);
        let mut parts = Vec::new();
        let ranks = (rank_words(data, start, id), rank_words(data, best, id));
        match (was, now) {
            (None, Some(b)) => parts.push(format!("added at place {}", b + 1)),
            (Some(_), None) => parts.push("removed".to_string()),
            (Some(a), Some(b)) if a != b && moved.contains(id) => {
                parts.push(format!("moved to place {} (was {})", b + 1, a + 1))
            }
            _ => {}
        }
        if now.is_some() && ranks.0 != ranks.1 {
            let top = "the highest rank".to_string();
            parts.push(format!(
                "{} (was {})",
                ranks.1.unwrap_or(top.clone()),
                ranks.0.unwrap_or(top)
            ));
        }
        if now.is_some() {
            let old = condition_words(start.rotation_conditions.get(id));
            let new = condition_words(best.rotation_conditions.get(id));
            if old != new {
                parts.push(match (old.is_empty(), new.is_empty()) {
                    (_, true) => format!("no conditions (was {})", old.join(", ")),
                    (true, false) => new.join(", "),
                    _ => format!("{} (was {})", new.join(", "), old.join(", ")),
                });
            }
        }
        if !parts.is_empty() {
            out.push(RotationChange {
                change: format!("{}: {}", name(id), parts.join("; ")),
                gain: gains.get(id).copied().unwrap_or(0.0),
            });
        }
    }
    out
}

/// A condition in words, one part per field set.
fn condition_words(k: Option<&RotationCondition>) -> Vec<String> {
    let Some(k) = k else { return Vec::new() };
    let mut w = Vec::new();
    if let Some(n) = k.min_targets {
        w.push(format!("only with {n}+ targets"));
    }
    if let Some(n) = k.max_targets {
        w.push(format!("only with at most {n} targets"));
    }
    if let Some(e) = k.min_energy {
        w.push(format!("wait for {e} energy"));
    }
    if let Some(e) = k.max_energy {
        w.push(format!("use at {e} energy or less"));
    }
    if let Some(p) = k.min_combo_points {
        w.push(format!("use at {p}+ combo points"));
    }
    if let Some(p) = k.max_combo_points {
        w.push(format!("use at {p} combo points or less"));
    }
    if let Some(m) = k.min_mana_percent {
        w.push(format!("only with {m}%+ mana"));
    }
    if let Some(s) = k.refresh_below {
        w.push(format!("refresh with {s} s left"));
    }
    for (f, text) in [
        (&k.buff_up, "is up"),
        (&k.buff_down, "is down"),
        (&k.ready, "is ready"),
        (&k.not_ready, "is on cooldown"),
    ] {
        if let Some(o) = f {
            w.push(format!("only while {} {text}", name(o)));
        }
    }
    w
}

/// Clears conditions that name a removed ability.
fn drop_links(c: &mut Character, id: &str) {
    for k in c.rotation_conditions.values_mut() {
        for f in [
            &mut k.buff_up,
            &mut k.buff_down,
            &mut k.ready,
            &mut k.not_ready,
        ] {
            if f.as_deref() == Some(id) {
                *f = None;
            }
        }
    }
    c.rotation_conditions
        .retain(|_, k| *k != RotationCondition::default());
    c.ability_ranks.remove(id);
}
