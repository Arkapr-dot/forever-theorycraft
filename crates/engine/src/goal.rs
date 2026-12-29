//! Fantasy goal search (phase A): the player names a goal, for example "the most Holy
//! damage", and the program looks for the talents and the rotation that reach it.
//!
//! A goal is data: the damage of some schools and kinds (from the result's
//! `by_school` / `by_kind` labels), plus a few constraints. The search alternates a
//! talent hill-climb (move one point to another talent, keep what raises the objective,
//! the same fights for every candidate) with the existing rotation search, which counts
//! the same objective. Gear is taken as given.

use crate::cache::{EvalCache, data_fingerprint};
use crate::data::{ClassData, Gap, Usage};
use crate::idea::{Check, Dominant, Focus, MainTree, Rules};
use crate::optimize::{goal_checks, goal_runs, optimize_rotation_for};
use crate::sim::{DamageGroup, mean_sd, simulate};
use crate::stats::{Character, RotationCondition};
use crate::talents::{Talent, talent_bonuses};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Fights per candidate in the talent climb (the same seeds for every candidate).
pub const CLIMB_FIGHTS: u64 = 60;
/// Fights per candidate in the screen before it, and how many of the best go on.
const SCREEN_FIGHTS: u64 = 10;
const SCREEN_KEEP: usize = 8;
/// The same for each point of a build made from nothing.
const FILL_KEEP: usize = 4;
/// Most candidate builds the talent climb simulates from one start.
pub const MAX_CLIMB_EVALUATIONS: usize = 1500;
/// Rounds of talent climb then rotation search, at most.
const ROUNDS: usize = 4;
/// Turns of rotation search and talent climb per start, at most.
const TURNS: usize = 3;
/// The gain that makes another round worth it.
const MIN_GAIN: f64 = 0.002;

/// What the damage counts: the sources whose school is in `schools` and whose kind is in
/// `kinds`. An empty list means any; both empty is all damage.
#[derive(Debug, Clone, Default, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Objective {
    #[serde(default)]
    pub schools: Vec<String>,
    #[serde(default)]
    pub kinds: Vec<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Constraints {
    /// The character's class, when the goal is for one class only.
    #[serde(default)]
    pub class: Option<String>,
    /// Kinds that never count (`pet`, `trap`, ...), whatever the objective says.
    #[serde(default)]
    pub exclude: Vec<String>,
    /// Hard rules (see `idea.rs`): what the build never has, and what it always has.
    #[serde(default)]
    pub forbid: Rules,
    #[serde(default)]
    pub require: Rules,
    /// Every damage-dealing source is of these schools.
    #[serde(default)]
    pub only_schools: Vec<String>,
    #[serde(default)]
    pub max_points_in_tree: BTreeMap<String, u32>,
    #[serde(default)]
    pub min_points_in_tree: BTreeMap<String, u32>,
    /// Gear: no item above this quality (1 common, 2 uncommon, 3 rare, 4 epic).
    #[serde(default)]
    pub max_item_quality: Option<u32>,
    /// Identity rules: the idea is a tree and a school, other spells stay allowed.
    #[serde(default)]
    pub main_tree: Option<MainTree>,
    #[serde(default)]
    pub dominant_school: Option<Dominant>,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Goal {
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub objective: Objective,
    #[serde(default)]
    pub constraints: Constraints,
    /// An identity as a damage share: the school and kinds named must reach this share.
    #[serde(default)]
    pub focus: Option<Focus>,
}

impl Goal {
    /// Whether a source with these labels counts toward the objective.
    pub fn counts(&self, school: Option<&str>, kind: Option<&str>) -> bool {
        let any = |list: &[String], v: Option<&str>| {
            list.is_empty() || v.is_some_and(|v| list.iter().any(|x| x == v))
        };
        any(&self.objective.schools, school)
            && any(&self.objective.kinds, kind)
            && !kind.is_some_and(|k| self.constraints.exclude.iter().any(|x| x == k))
    }

    /// Part of the cache key: results for one goal never answer another's.
    pub(crate) fn fingerprint(&self) -> u64 {
        let json = serde_json::to_string(&(&self.objective, &self.constraints, &self.focus))
            .unwrap_or_default();
        json.bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| {
            (h ^ b as u64).wrapping_mul(0x0000_0100_0000_01b3)
        }) | 1
    }

    /// The presets of `data/goals.json`, by id.
    pub fn presets_from_json(json: &str) -> Result<BTreeMap<String, Goal>, String> {
        serde_json::from_str(json).map_err(|e| format!("invalid goals: {e}"))
    }
}

/// The build the search found.
#[derive(Debug, Clone, Serialize)]
pub struct Build {
    pub talents: BTreeMap<String, u32>,
    pub rotation: Vec<String>,
    pub rotation_conditions: BTreeMap<String, RotationCondition>,
    pub ability_ranks: BTreeMap<String, u32>,
}

#[derive(Debug, Clone, Serialize)]
pub struct GoalResult {
    pub goal: Goal,
    pub build: Build,
    /// Mean objective (damage per second of what the goal counts) of the start and the
    /// found build, over the character's own fights.
    pub objective_before: f64,
    pub objective_after: f64,
    /// Mean total DPS of the same fights.
    pub dps_before: f64,
    pub dps_after: f64,
    /// Damage of the found build by school.
    pub by_school: Vec<DamageGroup>,
    /// The talent moves kept, in order, as "Talent A -> Talent B".
    pub talent_moves: Vec<String>,
    /// Candidate builds and rotations the search simulated.
    pub evaluations: usize,
    pub seconds: f64,
    pub iterations: u32,
    /// Values the found build depends on that are not verified.
    pub not_verified: Vec<Gap>,
    /// Every rule of the goal with whether the found build keeps it.
    pub constraints_ok: Vec<Check>,
    /// Items the gear rules took off the character before the search.
    pub gear_removed: Vec<String>,
    /// The found gear and its effects the simulation leaves out (ideas with a gear search).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub gear: Vec<crate::gear_search::GearPick>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub gear_not_simulated: Vec<String>,
    /// The found build as a character to open: gear and buffs listed, not applied (ideas only).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub character: Option<Character>,
}

/// Whether the talents are a legal build (point total, tiers, prerequisites).
pub fn talents_legal(data: &ClassData, c: &Character) -> bool {
    talent_bonuses(data, c, &mut Usage::default()).is_ok()
}

/// A talent that teaches an ability is worth nothing until the ability is in the rotation.
fn add_new_abilities(data: &ClassData, before: &Character, after: &mut Character) {
    let new: Vec<String> = after
        .talents
        .keys()
        .filter(|t| !before.talents.contains_key(*t))
        .cloned()
        .collect();
    for t in new {
        crate::optimize::add_taught(data, after, &t);
    }
}

/// A build one point away from `c`: `from` loses a point (or none, to add one) and `to`
/// gains one. Only legal builds are returned.
fn one_point(
    data: &ClassData,
    c: &Character,
    from: Option<&Talent>,
    to: &Talent,
) -> Option<(Character, String)> {
    let mut cand = c.clone();
    let mut label = format!("-> {}", to.name);
    if let Some(f) = from {
        let r = cand.talents.get_mut(&f.id)?;
        *r -= 1;
        if *r == 0 {
            cand.talents.remove(&f.id);
        }
        label = format!("{} {label}", f.name);
    }
    *cand.talents.entry(to.id.clone()).or_insert(0) += 1;
    if !talents_legal(data, &cand) {
        return None;
    }
    add_new_abilities(data, c, &mut cand);
    Some((cand, label))
}

fn points_left(data: &ClassData, c: &Character) -> bool {
    let spent: u32 = c.talents.values().sum();
    spent < crate::talents::talent_points(data, c.level, &mut Usage::default()).unwrap_or(0)
}

/// A build that has one more rank of `to` and what it needs to be legal: the talents it
/// requires (to the rank the rules want) and points in the lower tiers of its tree, bought
/// with the points left over and then taken from other talents, the highest tier first.
/// `None` when no legal build can be made.
fn target_move(data: &ClassData, c: &Character, to: &Talent) -> Option<(Character, String)> {
    let tree = &data.talents.as_ref()?.talents;
    let find = |id: &str| tree.iter().find(|t| t.id == id);
    let used = &mut Usage::default();
    let full = data.value(used, "talent_prerequisite_full_rank").ok()? >= 0.5;
    let per_tier = data.value(used, "talent_points_per_tier").ok()?;
    let mut want = c.talents.clone();
    let rank = |w: &BTreeMap<String, u32>, id: &str| w.get(id).copied().unwrap_or(0);
    *want.entry(to.id.clone()).or_insert(0) += 1;
    // The chain: the talent and everything it requires.
    let mut chain = vec![to];
    while let Some(req) = chain.last().and_then(|t| t.requires.as_deref()) {
        let r = find(req)?;
        let need = if full { r.max_rank } else { 1 };
        let have = want.entry(r.id.clone()).or_insert(0);
        *have = (*have).max(need);
        chain.push(r);
    }
    chain.sort_by_key(|t| t.tier);
    let mut locked: Vec<&str> = chain.iter().map(|t| t.id.as_str()).collect();
    // Points below each chain talent's tier, lowest tier first.
    for t in &chain {
        loop {
            let below: u32 = tree
                .iter()
                .filter(|x| x.tree == t.tree && x.tier < t.tier)
                .map(|x| rank(&want, &x.id))
                .sum();
            if below as f64 >= per_tier * t.tier as f64 {
                break;
            }
            let filler = tree
                .iter()
                .filter(|x| x.tree == t.tree && x.tier < t.tier && x.requires.is_none())
                .filter(|x| rank(&want, &x.id) < x.max_rank)
                // A talent that does nothing for damage only when no other is left.
                .min_by_key(|x| (x.effects.is_none(), x.tier))?;
            *want.entry(filler.id.clone()).or_insert(0) += 1;
            locked.push(&filler.id);
        }
    }
    // Pay for the added points.
    let available = crate::talents::talent_points(data, c.level, used).ok()?;
    let mut excess = want.values().sum::<u32>().saturating_sub(available);
    while excess > 0 {
        let victim = tree
            .iter()
            .filter(|x| !locked.contains(&x.id.as_str()) && rank(&want, &x.id) > 0)
            .max_by_key(|x| x.tier)?;
        *want.get_mut(&victim.id)? -= 1;
        excess -= 1;
    }
    want.retain(|_, r| *r > 0);
    let mut cand = c.clone();
    cand.talents = want;
    if cand.talents == c.talents || !talents_legal(data, &cand) {
        return None;
    }
    add_new_abilities(data, c, &mut cand);
    Some((cand, format!("target {}", to.name)))
}

/// Every legal build one point away: a point moves from one talent to another, or
/// (with points left over) is added to one. A talent no one-point move reaches (it needs
/// others first) gets a `target_move`. Talents without effects are not targets.
pub fn talent_moves(data: &ClassData, c: &Character) -> Vec<(Character, String)> {
    let Some(tree) = &data.talents else {
        return Vec::new();
    };
    let rank = |id: &str| c.talents.get(id).copied().unwrap_or(0);
    let room = points_left(data, c);
    let mut out = Vec::new();
    for to in &tree.talents {
        if to.effects.is_none() || rank(&to.id) >= to.max_rank {
            continue;
        }
        let before = out.len();
        if room {
            out.extend(one_point(data, c, None, to));
        }
        for from in &tree.talents {
            if from.id != to.id && rank(&from.id) > 0 {
                out.extend(one_point(data, c, Some(from), to));
            }
        }
        if out.len() == before {
            out.extend(target_move(data, c, to));
        }
    }
    out
}

struct Ctx<'a> {
    data: &'a ClassData,
    fp: u64,
    cache: &'a mut EvalCache,
    goal: &'a Goal,
    evaluations: usize,
}

impl Ctx<'_> {
    fn runs(&mut self, c: &Character) -> Option<Vec<f64>> {
        self.evaluations += 1;
        self.fights(c, CLIMB_FIGHTS)
    }

    fn fights(&mut self, c: &Character, fights: u64) -> Option<Vec<f64>> {
        goal_runs(
            self.data,
            self.fp,
            self.cache,
            c,
            Some(self.goal),
            0..fights,
            true,
        )
    }

    /// Builds that fill a whole talent at once, with the points `c` misses least. One point
    /// is often worth less than the noise of the fights; the whole talent is not.
    fn whole_talent_moves(&mut self, c: &Character) -> Vec<(Character, String)> {
        let data = self.data;
        let Some(tree) = &data.talents else {
            return Vec::new();
        };
        let rank = |c: &Character, id: &str| c.talents.get(id).copied().unwrap_or(0);
        let mut from: Vec<(f64, &Talent)> = Vec::new();
        for t in tree.talents.iter().filter(|t| rank(c, &t.id) > 0) {
            let mut less = c.clone();
            less.talents.insert(t.id.clone(), rank(c, &t.id) - 1);
            less.talents.retain(|_, r| *r > 0);
            // A build that is not legal without the point: taken last.
            let left = self
                .fights(&less, SCREEN_FIGHTS)
                .map_or(f64::NEG_INFINITY, |r| mean_sd(&r).0);
            from.push((left, t));
        }
        from.sort_by(|a, b| b.0.total_cmp(&a.0));
        let mut out = Vec::new();
        for to in tree.talents.iter().filter(|t| t.effects.is_some()) {
            let mut cand = c.clone();
            while rank(&cand, &to.id) < to.max_rank {
                let next = one_point(data, &cand, None, to)
                    .filter(|_| points_left(data, &cand))
                    .or_else(|| {
                        from.iter()
                            .filter(|(_, f)| f.id != to.id && rank(&cand, &f.id) > 0)
                            .find_map(|(_, f)| one_point(data, &cand, Some(f), to))
                    })
                    .or_else(|| target_move(data, &cand, to));
                let Some((n, _)) = next else { break };
                cand = n;
            }
            if rank(&cand, &to.id) > rank(c, &to.id) + 1 {
                out.push((cand, format!("fill {}", to.name)));
            }
        }
        out
    }

    /// The best of `moves` that beats the build of `cur_runs` by more than two standard
    /// errors of the paired fights (and 0.1%).
    fn best_move(
        &mut self,
        cur_runs: &[f64],
        moves: Vec<(Character, String)>,
    ) -> Option<(Character, String, Vec<f64>)> {
        let mean = mean_sd(cur_runs).0;
        let mut best: Option<(f64, Character, String, Vec<f64>)> = None;
        for (cand, label) in self.screen(moves) {
            let Some(runs) = self.runs(&cand) else {
                continue;
            };
            let diffs: Vec<f64> = runs.iter().zip(cur_runs).map(|(a, b)| a - b).collect();
            let (gain, sd) = mean_sd(&diffs);
            let se = sd / (diffs.len() as f64).sqrt();
            if gain > 2.0 * se
                && gain > 0.001 * mean.abs()
                && best.as_ref().is_none_or(|b| gain > b.0)
            {
                best = Some((gain, cand, label, runs));
            }
        }
        best.map(|(_, cand, label, runs)| (cand, label, runs))
    }

    /// The moves worth measuring: the best on a few fights.
    fn screen(&mut self, moves: Vec<(Character, String)>) -> Vec<(Character, String)> {
        if moves.len() <= SCREEN_KEEP {
            return moves;
        }
        let mut scored: Vec<_> = moves
            .into_iter()
            .filter_map(|m| Some((mean_sd(&self.fights(&m.0, SCREEN_FIGHTS)?).0, m)))
            .collect();
        scored.sort_by(|a, b| b.0.total_cmp(&a.0));
        scored.truncate(SCREEN_KEEP);
        scored.into_iter().map(|(_, m)| m).collect()
    }

    /// Spends every point of an empty build, one at a time, on the legal talent that
    /// raises the objective most (a tie goes to the lower tier, so gates open). While a
    /// legal talent of `tree` is left, only those are bought.
    fn fill(&mut self, c: &Character, tree: &str) -> Option<Character> {
        let talents = &self.data.talents.as_ref()?.talents;
        let mut cur = Character {
            talents: BTreeMap::new(),
            ..c.clone()
        };
        let mut cur_mean = mean_sd(&self.runs(&cur)?).0;
        while points_left(self.data, &cur) {
            let rank = |c: &Character, id: &str| c.talents.get(id).copied().unwrap_or(0);
            let adds: Vec<(&Talent, Character)> = talents
                .iter()
                .filter(|t| rank(&cur, &t.id) < t.max_rank)
                .filter_map(|t| one_point(self.data, &cur, None, t).map(|(c, _)| (t, c)))
                .collect();
            let in_tree: Vec<_> = adds.iter().filter(|(t, _)| t.tree == tree).collect();
            let pool: Vec<_> = if in_tree.is_empty() {
                adds.iter().collect()
            } else {
                in_tree
            };
            // A tie goes to the lower tier, also in the screen.
            let mut screened: Vec<(f64, &&(&Talent, Character))> = pool
                .iter()
                .filter_map(|p| Some((mean_sd(&self.fights(&p.1, SCREEN_FIGHTS)?).0, p)))
                .collect();
            screened.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.0.tier.cmp(&b.1.0.tier)));
            let mut best: Option<(f64, u32, &Character)> = None;
            for (_, (t, cand)) in screened.into_iter().take(FILL_KEEP) {
                let Some(runs) = self.runs(cand) else {
                    continue;
                };
                let mean = mean_sd(&runs).0;
                if best.is_none_or(|b| mean > b.0 || (mean == b.0 && t.tier < b.1)) {
                    best = Some((mean, t.tier, cand));
                }
            }
            let (mean, _, next) = best?;
            cur = next.clone();
            cur_mean = mean;
        }
        let _ = cur_mean;
        Some(cur)
    }

    /// Moves one point at a time (or fills a whole talent when no single point helps)
    /// while a move raises the objective, the best move first.
    fn climb(
        &mut self,
        start: Character,
        moves: &mut Vec<String>,
    ) -> Option<(Character, Vec<f64>)> {
        let mut cur = start;
        let mut cur_runs = self.runs(&cur)?;
        let first = self.evaluations;
        while self.evaluations - first < MAX_CLIMB_EVALUATIONS {
            let mut best = self.best_move(&cur_runs, talent_moves(self.data, &cur));
            if best.is_none() {
                let whole = self.whole_talent_moves(&cur);
                best = self.best_move(&cur_runs, whole);
            }
            let Some((cand, label, runs)) = best else {
                break;
            };
            moves.push(label);
            cur = cand;
            cur_runs = runs;
        }
        Some((cur, cur_runs))
    }
}

fn seconds_since(start: &Option<std::time::Instant>) -> f64 {
    start.map_or(0.0, |s| s.elapsed().as_secs_f64())
}

/// Finds the talents and rotation for `goal`, starting from `c` (gear already applied).
pub fn optimize_goal(
    data: &ClassData,
    c: &Character,
    goal: &Goal,
    cache: &mut EvalCache,
) -> Result<GoalResult, String> {
    optimize_goal_with(data, c, goal, &mut |_| {}, cache)
}

/// `optimize_goal` with the rough share done, 0 to 1, for a progress bar.
pub(crate) fn optimize_goal_with(
    data: &ClassData,
    c: &Character,
    goal: &Goal,
    progress: &mut dyn FnMut(f64),
    cache: &mut EvalCache,
) -> Result<GoalResult, String> {
    if let Some(class) = &goal.constraints.class
        && class != &c.class
    {
        return Err(format!(
            "the goal is for {class}s, the character is a {}",
            c.class
        ));
    }
    let start = goal.sanitize(data, c)?;
    let c = &start;
    // `Instant::now` is unavailable in the browser; the time reads 0 there.
    let clock = (!cfg!(target_arch = "wasm32")).then(std::time::Instant::now);
    let fp = data_fingerprint(data);
    let full = c.fight.iterations as u64;
    let mut ctx = Ctx {
        data,
        fp,
        cache,
        goal,
        evaluations: 0,
    };
    let mut rotation_evals = 0usize;
    let mut moves_kept: Vec<String> = Vec::new();
    let apply_rotation = |cur: &mut Character,
                          ctx: &mut Ctx,
                          rotation_evals: &mut usize,
                          rough: bool,
                          retry: bool|
     -> Result<(), String> {
        let search = |c: &Character, cache: &mut EvalCache| {
            optimize_rotation_for(data, c, &mut |_, _| {}, cache, Some(goal), rough)
        };
        let mut rot = search(cur, ctx.cache)?;
        *rotation_evals += rot.evaluations;
        // An entry the old talents had no use for is hard to win back one at a time: the
        // starting rotation gets a second chance with the new talents.
        if retry && cur.rotation != c.rotation {
            let again = Character {
                rotation: c.rotation.clone(),
                rotation_conditions: c.rotation_conditions.clone(),
                ability_ranks: c.ability_ranks.clone(),
                ..cur.clone()
            };
            if let Ok(r) = search(&again, ctx.cache) {
                *rotation_evals += r.evaluations;
                if r.dps_after > rot.dps_after {
                    rot = r;
                }
            }
        }
        cur.rotation = rot.rotation;
        cur.rotation_conditions = rot.rotation_conditions;
        cur.ability_ranks = rot.ability_ranks;
        Ok(())
    };
    let trees: std::collections::BTreeSet<&str> = data
        .talents
        .iter()
        .flat_map(|t| t.talents.iter().map(|t| t.tree.as_str()))
        .collect();
    let mut cur = c.clone();
    // The rebuilds are judged with the rotation of the current build: tune it first.
    apply_rotation(&mut cur, &mut ctx, &mut rotation_evals, true, false)?;
    // Starts: the current build, and for every tree a build that buys that tree first
    // (one point moves rarely cross into another tree, so the climb alone cannot).
    let mut builds: Vec<(f64, Character, Vec<String>)> =
        vec![(f64::NEG_INFINITY, cur.clone(), Vec::new())];
    for t in &trees {
        if let Some(b) = ctx.fill(&cur, t) {
            builds.push((f64::NEG_INFINITY, b, vec![format!("rebuilt around {t}")]));
        }
    }
    // The first round improves every start with short rotation searches, the later ones only
    // the best with full searches, while that still finds something.
    for round in 0..ROUNDS {
        let top = builds[0].0;
        let n = builds.len() as f64;
        for (i, (mean, b, moves)) in builds.iter_mut().enumerate() {
            // Talents and rotation in turn, until neither changes the other.
            for turn in 0..TURNS {
                let mut next = b.clone();
                apply_rotation(
                    &mut next,
                    &mut ctx,
                    &mut rotation_evals,
                    round == 0,
                    turn == 0,
                )?;
                let mut more = Vec::new();
                let Some((next, runs)) = ctx.climb(next, &mut more) else {
                    break;
                };
                let found = mean_sd(&runs).0;
                if found <= *mean {
                    break;
                }
                let done = more.is_empty();
                (*mean, *b) = (found, next);
                moves.append(&mut more);
                if done {
                    break;
                }
            }
            progress((round as f64 + (i + 1) as f64 / n) / (ROUNDS + 1) as f64);
        }
        builds.sort_by(|a, b| b.0.total_cmp(&a.0));
        builds.truncate(1);
        if round > 0 && builds[0].0 <= top + MIN_GAIN * top.abs() {
            break;
        }
    }
    let (_, best, moves) = builds.swap_remove(0);
    cur = best;
    if cur.talents != c.talents {
        moves_kept = moves;
    }
    apply_rotation(&mut cur, &mut ctx, &mut rotation_evals, false, true)?;
    let evaluations = ctx.evaluations + rotation_evals;
    let cache = ctx.cache;

    let before = goal_runs(data, fp, cache, c, Some(goal), 0..full, false)
        .ok_or("the character cannot be simulated")?;
    let after = goal_runs(data, fp, cache, &cur, Some(goal), 0..full, false)
        .ok_or("the found build cannot be simulated")?;
    // The search fights can favour a build by chance: keep the start when the found
    // build does worse on fights the search never saw.
    if mean_sd(&after).0 < mean_sd(&before).0 {
        cur = c.clone();
        moves_kept.clear();
    }
    // The numbers reported count the objective alone; the rules only steer the search.
    let plain = goal.without_rules();
    let before = goal_runs(data, fp, cache, c, Some(&plain), 0..full, false)
        .ok_or("the character cannot be simulated")?;
    let after = goal_runs(data, fp, cache, &cur, Some(&plain), 0..full, false)
        .ok_or("the found build cannot be simulated")?;
    let constraints_ok =
        goal_checks(data, &cur, goal).ok_or("the found build cannot be simulated")?;
    let sim_before = simulate(data, c)?;
    let sim_after = simulate(data, &cur)?;
    let total = |r: &crate::sim::SimResult| match cur.fight.goal {
        crate::Goal::AllTargets => r.total_dps_mean,
        crate::Goal::Boss => r.dps_mean,
    };
    Ok(GoalResult {
        goal: goal.clone(),
        build: Build {
            talents: cur.talents.clone(),
            rotation: cur.rotation.clone(),
            rotation_conditions: cur.rotation_conditions.clone(),
            ability_ranks: cur.ability_ranks.clone(),
        },
        objective_before: mean_sd(&before).0,
        objective_after: mean_sd(&after).0,
        dps_before: total(&sim_before),
        dps_after: total(&sim_after),
        by_school: sim_after.by_school,
        talent_moves: moves_kept,
        evaluations,
        seconds: seconds_since(&clock),
        iterations: c.fight.iterations,
        not_verified: sim_after.gaps,
        constraints_ok,
        gear_removed: Vec::new(),
        gear: Vec::new(),
        gear_not_simulated: Vec::new(),
        character: None,
    })
}
