//! Ideas (optimizer phase B): a goal plus rules the build must keep, and what the idea
//! costs. A player states an idea ("a Holy priest", "a rogue without poisons", "a hunter
//! without a pet") and the search maximises total fight DPS inside it; the same search
//! without the rules shows the cost.
//!
//! Two kinds of rule. Identity rules say what the build is (`main_tree`, `dominant_school`,
//! `min_points_in_tree`, `focus`): other spells and talents stay allowed when they help.
//! Hard rules (`forbid`, `require`, `only_schools`, `max_points_in_tree`, gear caps) are
//! kept to the letter. Every rule is data in the `Goal`; a rule a build breaks is not
//! rejected but scored far below any build that keeps it, so the search can climb from a
//! start that breaks it, and the result lists every rule with whether it holds.

use crate::buffs::{BuffDb, apply_buffs};
use crate::cache::EvalCache;
use crate::data::ClassData;
use crate::gear_search::{Proficiency, drop_stand_in_gear, search_gear, worn_list};
use crate::goal::{Build, Goal, GoalResult, optimize_goal_with};
use crate::items::{Item, ItemDb, apply_gear};
use crate::stats::Character;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// More constraints than this skip the "what each rule costs" re-runs.
pub const MAX_COST_RUNS: usize = 8;
/// Score taken off a build per broken rule (and per unit of how far it is from holding).
pub(crate) const PENALTY: f64 = 1.0e6;
/// Percentage points above a rule's damage share that the search aims for.
const SHARE_MARGIN: f64 = 0.5;

/// A list of things, used for `forbid` and `require`.
#[derive(Debug, Clone, Default, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Rules {
    /// Rotation entries and weapon poisons, by ability id.
    #[serde(default)]
    pub abilities: Vec<String>,
    /// Talents by id.
    #[serde(default)]
    pub talents: Vec<String>,
    /// Whole talent trees, by name or id (`holy`, `Shadow Magic`). Required: at least one point.
    #[serde(default)]
    pub trees: Vec<String>,
    /// Damage schools: the build deals (forbid: never deals) damage of these schools.
    #[serde(default)]
    pub schools: Vec<String>,
    /// Damage kinds (`pet`, `trap`, `dot`, ...). `pet` also forbids having a pet.
    #[serde(default)]
    pub kinds: Vec<String>,
    /// Forbid only: gear slots left empty (`Main Hand`, `Trinket 1`).
    #[serde(default)]
    pub gear_slots: Vec<String>,
    /// Forbid only: items of a slot or type (`Two-Hand`, `Dagger`, `Plate`).
    #[serde(default)]
    pub item_types: Vec<String>,
}

/// The tree with the most talent points (strictly), with at least `min_points` of them.
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct MainTree {
    pub tree: String,
    #[serde(default)]
    pub min_points: u32,
}

/// The school with the most damage (not less than any other), at least `min_share_percent` of all.
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Dominant {
    pub school: String,
    #[serde(default)]
    pub min_share_percent: f64,
}

/// The damage of these schools and kinds (empty means any) is at least `min_share_percent` of all.
#[derive(Debug, Clone, Default, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Focus {
    #[serde(default)]
    pub schools: Vec<String>,
    #[serde(default)]
    pub kinds: Vec<String>,
    pub min_share_percent: f64,
}

/// One rule and whether the found build keeps it.
#[derive(Debug, Clone, Serialize)]
pub struct Check {
    pub constraint: String,
    pub ok: bool,
    pub detail: String,
    /// How far from holding, for the search's score.
    #[serde(skip)]
    pub shortfall: f64,
}

fn norm(s: &str) -> String {
    s.trim().to_lowercase().replace([' ', '-'], "_")
}

fn is_in(list: &[String], v: &str) -> bool {
    list.iter().any(|x| norm(x) == norm(v))
}

/// Damage per result row: its labels and the damage summed over the fights.
pub(crate) struct Rows<'a> {
    pub labels: &'a [(Option<String>, Option<String>)],
    pub damage: &'a [f64],
}

impl Rows<'_> {
    fn total(&self) -> f64 {
        self.damage.iter().sum()
    }
    fn sum(&self, f: impl Fn(Option<&str>, Option<&str>) -> bool) -> f64 {
        self.labels
            .iter()
            .zip(self.damage)
            .filter(|((s, k), _)| f(s.as_deref(), k.as_deref()))
            .map(|(_, d)| d)
            .sum()
    }
    fn school(&self, school: &str) -> f64 {
        self.sum(|s, _| s.is_some_and(|s| norm(s) == norm(school)))
    }
    fn kind(&self, kind: &str) -> f64 {
        self.sum(|_, k| k.is_some_and(|k| norm(k) == norm(kind)))
    }
}

fn check(constraint: String, ok: bool, detail: String, shortfall: f64) -> Check {
    Check {
        constraint,
        ok,
        detail,
        shortfall: if ok { 0.0 } else { shortfall },
    }
}

/// Talent points per tree (normalised tree name).
fn tree_points(data: &ClassData, c: &Character) -> BTreeMap<String, u32> {
    let mut out = BTreeMap::new();
    if let Some(t) = &data.talents {
        for tl in &t.talents {
            *out.entry(norm(&tl.tree)).or_insert(0) += c.talents.get(&tl.id).copied().unwrap_or(0);
        }
    }
    out
}

fn in_rotation(c: &Character, id: &str) -> bool {
    c.rotation.iter().any(|r| r == id) || c.weapon_poisons.iter().flatten().any(|r| r == id)
}

impl Goal {
    /// Whether the goal has rules a build can break.
    pub(crate) fn has_rules(&self) -> bool {
        let k = &self.constraints;
        self.focus.is_some()
            || k.forbid != Rules::default()
            || k.require != Rules::default()
            || !k.only_schools.is_empty()
            || !k.max_points_in_tree.is_empty()
            || !k.min_points_in_tree.is_empty()
            || k.main_tree.is_some()
            || k.dominant_school.is_some()
    }

    /// The same goal with `SHARE_MARGIN` more damage share asked for.
    pub(crate) fn with_share_margin(&self) -> Goal {
        let mut g = self.clone();
        let shares = [
            g.constraints
                .dominant_school
                .as_mut()
                .map(|d| &mut d.min_share_percent),
            g.focus.as_mut().map(|f| &mut f.min_share_percent),
        ];
        for s in shares.into_iter().flatten() {
            if *s > 0.0 && *s + SHARE_MARGIN < 100.0 {
                *s += SHARE_MARGIN;
            }
        }
        g
    }

    /// The same goal without any rule (the objective, the class and `exclude` stay).
    pub fn without_rules(&self) -> Goal {
        let mut g = self.clone();
        g.focus = None;
        g.constraints.forbid = Rules::default();
        g.constraints.require = Rules::default();
        g.constraints.only_schools.clear();
        g.constraints.max_points_in_tree.clear();
        g.constraints.min_points_in_tree.clear();
        g.constraints.main_tree = None;
        g.constraints.dominant_school = None;
        g.constraints.max_item_quality = None;
        g
    }

    /// Every rule with the goal that has all the others: the unit of "what a rule costs".
    pub fn rules_without_each(&self) -> Vec<(String, Goal)> {
        let mut out: Vec<(String, Goal)> = Vec::new();
        let k = &self.constraints;
        macro_rules! each {
            ($list:ident . $field:ident, $label:expr) => {
                for (i, v) in k.$list.$field.iter().enumerate() {
                    let mut g = self.clone();
                    g.constraints.$list.$field.remove(i);
                    out.push((format!($label, v), g));
                }
            };
        }
        each!(forbid.abilities, "forbid ability {}");
        each!(forbid.talents, "forbid talent {}");
        each!(forbid.trees, "forbid tree {}");
        each!(forbid.schools, "forbid school {}");
        each!(forbid.kinds, "forbid kind {}");
        each!(forbid.gear_slots, "forbid gear slot {}");
        each!(forbid.item_types, "forbid items of type {}");
        each!(require.abilities, "require ability {}");
        each!(require.talents, "require talent {}");
        each!(require.trees, "require tree {}");
        each!(require.schools, "require school {}");
        each!(require.kinds, "require kind {}");
        if !k.only_schools.is_empty() {
            let mut g = self.clone();
            g.constraints.only_schools.clear();
            out.push((format!("only schools {}", k.only_schools.join(", ")), g));
        }
        for t in k.max_points_in_tree.keys() {
            let mut g = self.clone();
            g.constraints.max_points_in_tree.remove(t);
            out.push((format!("max points in {t}"), g));
        }
        for t in k.min_points_in_tree.keys() {
            let mut g = self.clone();
            g.constraints.min_points_in_tree.remove(t);
            out.push((format!("min points in {t}"), g));
        }
        if let Some(m) = &k.main_tree {
            let mut g = self.clone();
            g.constraints.main_tree = None;
            out.push((format!("main tree {}", m.tree), g));
        }
        if let Some(d) = &k.dominant_school {
            let mut g = self.clone();
            g.constraints.dominant_school = None;
            out.push((format!("dominant school {}", d.school), g));
        }
        if let Some(q) = k.max_item_quality {
            let mut g = self.clone();
            g.constraints.max_item_quality = None;
            out.push((format!("items of quality {q} at most"), g));
        }
        if let Some(f) = &self.focus {
            let mut g = self.clone();
            g.focus = None;
            out.push((format!("focus on {} damage", focus_words(f)), g));
        }
        out
    }

    /// Every rule with whether the build keeps it: the talents and the rotation of `c`,
    /// and the damage in `rows`. Gear rules are checked by `gear_checks`.
    pub(crate) fn checks(&self, data: &ClassData, c: &Character, rows: &Rows) -> Vec<Check> {
        let k = &self.constraints;
        let total = rows.total().max(f64::MIN_POSITIVE);
        let points = tree_points(data, c);
        let pts = |tree: &str| points.get(&norm(tree)).copied().unwrap_or(0);
        let rank = |id: &str| c.talents.get(id).copied().unwrap_or(0);
        let mut out = Vec::new();
        let mut push = |name: String, ok: bool, detail: String, shortfall: f64| {
            out.push(check(name, ok, detail, shortfall));
        };
        for a in &k.forbid.abilities {
            let used = in_rotation(c, a);
            push(format!("forbid ability {a}"), !used, used_words(used), 1.0);
        }
        for t in &k.forbid.talents {
            let r = rank(t);
            push(
                format!("forbid talent {t}"),
                r == 0,
                format!("{r} points"),
                r as f64 / 5.0,
            );
        }
        for t in &k.forbid.trees {
            let p = pts(t);
            push(
                format!("forbid tree {t}"),
                p == 0,
                format!("{p} points"),
                p as f64 / 10.0,
            );
        }
        for s in &k.forbid.schools {
            let d = rows.school(s);
            push(
                format!("forbid school {s}"),
                d == 0.0,
                format!("{:.1}% of the damage", 100.0 * d / total),
                d / total,
            );
        }
        for kd in &k.forbid.kinds {
            let d = rows.kind(kd);
            let pet = norm(kd) == "pet" && c.pet.is_some();
            push(
                format!("forbid kind {kd}"),
                d == 0.0 && !pet,
                format!("{:.1}% of the damage", 100.0 * d / total),
                d / total + pet as u8 as f64,
            );
        }
        for a in &k.require.abilities {
            let used = in_rotation(c, a);
            push(format!("require ability {a}"), used, used_words(used), 1.0);
        }
        for t in &k.require.talents {
            let r = rank(t);
            push(
                format!("require talent {t}"),
                r > 0,
                format!("{r} points"),
                1.0,
            );
        }
        for t in &k.require.trees {
            let p = pts(t);
            push(
                format!("require tree {t}"),
                p > 0,
                format!("{p} points"),
                1.0,
            );
        }
        for s in &k.require.schools {
            let d = rows.school(s);
            push(
                format!("require school {s}"),
                d > 0.0,
                format!("{:.1}% of the damage", 100.0 * d / total),
                1.0,
            );
        }
        for kd in &k.require.kinds {
            let d = rows.kind(kd);
            push(
                format!("require kind {kd}"),
                d > 0.0,
                format!("{:.1}% of the damage", 100.0 * d / total),
                1.0,
            );
        }
        if !k.only_schools.is_empty() {
            let outside = rows.sum(|s, _| s.is_some_and(|s| !is_in(&k.only_schools, s)));
            push(
                format!("only schools {}", k.only_schools.join(", ")),
                outside == 0.0,
                format!("{:.1}% of the damage outside", 100.0 * outside / total),
                outside / total,
            );
        }
        for (t, max) in &k.max_points_in_tree {
            let p = pts(t);
            push(
                format!("max points in {t}"),
                p <= *max,
                format!("{p} points, at most {max}"),
                p.saturating_sub(*max) as f64 / 10.0,
            );
        }
        for (t, min) in &k.min_points_in_tree {
            let p = pts(t);
            push(
                format!("min points in {t}"),
                p >= *min,
                format!("{p} points, at least {min}"),
                min.saturating_sub(p) as f64 / 10.0,
            );
        }
        if let Some(m) = &k.main_tree {
            let p = pts(&m.tree);
            let other = points
                .iter()
                .filter(|(t, _)| **t != norm(&m.tree))
                .map(|(_, v)| *v)
                .max()
                .unwrap_or(0);
            let ok = p > other && p >= m.min_points;
            push(
                format!("main tree {} (at least {} points)", m.tree, m.min_points),
                ok,
                format!("{p} points, the next tree {other}"),
                ((other + 1).saturating_sub(p)).max(m.min_points.saturating_sub(p)) as f64 / 10.0,
            );
        }
        if let Some(d) = &k.dominant_school {
            let own = rows.school(&d.school);
            let other = rows
                .labels
                .iter()
                .filter_map(|(s, _)| s.as_deref())
                .filter(|s| norm(s) != norm(&d.school))
                .map(|s| rows.school(s))
                .fold(0.0, f64::max);
            let share = 100.0 * own / total;
            let ok = own > 0.0 && own >= other && share >= d.min_share_percent;
            push(
                format!(
                    "dominant school {} (at least {}%)",
                    d.school, d.min_share_percent
                ),
                ok,
                format!(
                    "{share:.1}% of the damage, the next school {:.1}%",
                    100.0 * other / total
                ),
                (other - own).max(0.0) / total + (d.min_share_percent - share).max(0.0) / 100.0,
            );
        }
        if let Some(f) = &self.focus {
            let any =
                |l: &[String], v: Option<&str>| l.is_empty() || v.is_some_and(|v| is_in(l, v));
            let share = 100.0 * rows.sum(|s, kd| any(&f.schools, s) && any(&f.kinds, kd)) / total;
            push(
                format!(
                    "focus on {} damage (at least {}%)",
                    focus_words(f),
                    f.min_share_percent
                ),
                share >= f.min_share_percent,
                format!("{share:.1}% of the damage"),
                (f.min_share_percent - share) / 100.0,
            );
        }
        out
    }

    /// The start for a search: what the hard rules forbid is taken out (a forbidden
    /// ability, a poison of a forbidden school, the pet) and what they require is added to
    /// the rotation; a talent build that breaks a talent rule starts empty.
    pub(crate) fn sanitize(&self, data: &ClassData, c: &Character) -> Result<Character, String> {
        let k = &self.constraints;
        let mut out = c.clone();
        let banned = |id: &str| {
            is_in(&k.forbid.abilities, id)
                || data.abilities.get(id).is_some_and(|a| {
                    a.value
                        .damage_school
                        .as_deref()
                        .is_some_and(|s| is_in(&k.forbid.schools, s))
                        || a.value
                            .damage_kind
                            .as_deref()
                            .is_some_and(|s| is_in(&k.forbid.kinds, s))
                })
        };
        out.rotation.retain(|id| !banned(id));
        out.rotation_conditions.retain(|id, _| !banned(id));
        for p in out.weapon_poisons.iter_mut() {
            if p.as_deref().is_some_and(banned) {
                *p = None;
            }
        }
        if is_in(&k.forbid.kinds, "pet") {
            out.pet = None;
        }
        for a in &k.require.abilities {
            if !data.abilities.contains_key(a) {
                return Err(format!("require ability {a}: no such ability"));
            }
            if !out.rotation.contains(a) {
                out.rotation.push(a.clone());
            }
        }
        let points = tree_points(data, &out);
        let pts = |t: &str| points.get(&norm(t)).copied().unwrap_or(0);
        let breaks_talents = k.forbid.talents.iter().any(|t| out.talents.contains_key(t))
            || k.forbid.trees.iter().any(|t| pts(t) > 0)
            || k.max_points_in_tree.iter().any(|(t, m)| pts(t) > *m);
        if breaks_talents {
            out.talents.clear();
        }
        Ok(out)
    }

    /// Why `item` in `slot` breaks a gear rule, if it does.
    pub(crate) fn item_breaks(&self, slot: &str, item: &Item) -> Option<String> {
        let k = &self.constraints;
        if is_in(&k.forbid.gear_slots, slot) {
            return Some(format!("{slot} must stay empty"));
        }
        let kind = item.kind.as_deref().unwrap_or("");
        if is_in(&k.forbid.item_types, &item.slot) || is_in(&k.forbid.item_types, kind) {
            return Some(format!(
                "{} items are forbidden",
                if kind.is_empty() { &item.slot } else { kind }
            ));
        }
        if let Some(max) = k.max_item_quality
            && item.quality > max
        {
            return Some(format!("quality {} is above {max}", item.quality));
        }
        None
    }

    /// The character without the items that break a gear rule, and what was taken off.
    pub fn filter_gear(&self, c: &Character, db: &ItemDb) -> (Character, Vec<String>) {
        let mut out = c.clone();
        let mut removed = Vec::new();
        for (slot, id) in &c.gear {
            let Some(item) = db.item(*id) else { continue };
            if let Some(why) = self.item_breaks(slot, item) {
                out.gear.remove(slot);
                out.enchants.remove(slot);
                removed.push(format!("{slot}: {} ({why})", item.name));
            }
        }
        (out, removed)
    }

    /// The gear rules, checked on the gear that is worn.
    pub(crate) fn gear_checks(&self, c: &Character, db: &ItemDb) -> Vec<Check> {
        let k = &self.constraints;
        let bad: Vec<String> = c
            .gear
            .iter()
            .filter_map(|(slot, id)| {
                let item = db.item(*id)?;
                self.item_breaks(slot, item)
                    .map(|w| format!("{slot}: {} ({w})", item.name))
            })
            .collect();
        let mut names = Vec::new();
        names.extend(
            k.forbid
                .gear_slots
                .iter()
                .map(|s| format!("forbid gear slot {s}")),
        );
        names.extend(
            k.forbid
                .item_types
                .iter()
                .map(|s| format!("forbid items of type {s}")),
        );
        names.extend(
            k.max_item_quality
                .map(|q| format!("items of quality {q} at most")),
        );
        names
            .into_iter()
            .map(|n| check(n, bad.is_empty(), bad.join("; "), 1.0))
            .collect()
    }
}

fn used_words(used: bool) -> String {
    if used {
        "in the rotation"
    } else {
        "not in the rotation"
    }
    .to_string()
}

fn focus_words(f: &Focus) -> String {
    let mut w: Vec<&str> = f
        .schools
        .iter()
        .chain(&f.kinds)
        .map(String::as_str)
        .collect();
    if w.is_empty() {
        w.push("all");
    }
    w.join("/")
}

/// Gear and buffs applied to a character as the CLI does, when it has any.
pub fn wear(
    data: &ClassData,
    c: &Character,
    items: Option<&ItemDb>,
    buffs: Option<&BuffDb>,
) -> Result<Character, String> {
    let mut out = c.clone();
    if !out.gear.is_empty() || !out.enchants.is_empty() {
        let db = items.ok_or("the character wears gear and no item database is given")?;
        out = apply_gear(data, &out, db)?.0;
    }
    if !out.buffs.is_empty() {
        let db = buffs.ok_or("the character has buffs and no buff database is given")?;
        out = apply_buffs(data, &out, db)?.0;
    }
    Ok(out)
}

/// What dropping one rule gives.
#[derive(Debug, Clone, Serialize)]
pub struct RuleCost {
    pub constraint: String,
    /// Total DPS of the best build without this rule (all the other rules kept).
    pub dps_without: f64,
    /// Total DPS the rule costs: `dps_without` minus the idea's DPS.
    pub cost_dps: f64,
    pub cost_percent: f64,
}

#[derive(Debug, Clone, Serialize)]
pub struct IdeaResult {
    pub idea: Goal,
    /// The best build inside the idea.
    pub with_idea: GoalResult,
    /// The best build of the same class, starting gear, seed and iterations with no rules.
    pub unconstrained: GoalResult,
    /// Total DPS of the unconstrained build minus the idea's, and in percent of the former.
    pub cost_dps: f64,
    pub cost_percent: f64,
    /// Each rule dropped alone, the dearest first.
    pub rule_costs: Vec<RuleCost>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rule_costs_skipped: Option<String>,
    pub seconds: f64,
}

/// What a search may change besides talents and rotation.
#[derive(Debug, Clone, Default)]
pub struct IdeaOptions {
    /// Also choose the items and enchants, from the whole item database, among what this
    /// proficiency lets the class use. `None` takes the worn gear as given.
    pub gear: Option<Proficiency>,
    /// Also search with each rule dropped alone, for what each costs: one more search per rule.
    pub rule_costs: bool,
}

/// Rounds of talents and rotation, then gear, at most.
const GEAR_ROUNDS: usize = 2;

fn adopt(c: &mut Character, b: &Build) {
    c.talents = b.talents.clone();
    c.rotation = b.rotation.clone();
    c.rotation_conditions = b.rotation_conditions.clone();
    c.ability_ranks = b.ability_ranks.clone();
}

/// The databases and options every search of one idea shares.
struct Run<'a> {
    data: &'a ClassData,
    raw: &'a Character,
    items: Option<&'a ItemDb>,
    buffs: Option<&'a BuffDb>,
    options: &'a IdeaOptions,
    report: &'a mut dyn FnMut(u64, u64),
    /// Steps done and to do, for `report`.
    done: u64,
    total: u64,
}

impl Run<'_> {
    /// Steps `report` counts per search.
    fn steps(options: &IdeaOptions) -> u64 {
        if options.gear.is_some() {
            2 * GEAR_ROUNDS as u64 + 1
        } else {
            1
        }
    }

    fn step(&mut self) {
        self.done += 1;
        self.part(0.0);
    }

    /// Reports the steps done plus a share of the one running, in hundredths of a step.
    fn part(&mut self, share: f64) {
        let done = (100.0 * (self.done as f64 + share)) as u64;
        (self.report)(done.min(100 * self.total), 100 * self.total);
    }

    fn search(&mut self, goal: &Goal, cache: &mut EvalCache) -> Result<GoalResult, String> {
        let end = self.done + Self::steps(self.options);
        let (mut raw, removed) = match self.items {
            Some(db) => goal.filter_gear(self.raw, db),
            None => (self.raw.clone(), Vec::new()),
        };
        let gear = self.options.gear.as_ref().zip(self.items);
        if gear.is_some() {
            drop_stand_in_gear(&mut raw);
        }
        raw = goal.sanitize(self.data, &raw)?;
        let worn = wear(self.data, &raw, self.items, self.buffs)?;
        let mut r = optimize_goal_with(self.data, &worn, goal, &mut |x| self.part(x), cache)?;
        adopt(&mut raw, &r.build);
        self.step();
        if let Some((can, db)) = gear {
            for _ in 0..GEAR_ROUNDS {
                let (found, n) = search_gear(self.data, &raw, db, self.buffs, can, goal, cache)?;
                self.step();
                r.evaluations += n;
                if found.gear == raw.gear && found.enchants == raw.enchants {
                    break;
                }
                raw = found;
                let worn = wear(self.data, &raw, self.items, self.buffs)?;
                let mut next =
                    optimize_goal_with(self.data, &worn, goal, &mut |x| self.part(x), cache)?;
                adopt(&mut raw, &next.build);
                self.step();
                // The report compares with the character the player started from.
                next.objective_before = r.objective_before;
                next.dps_before = r.dps_before;
                next.evaluations += r.evaluations;
                next.seconds += r.seconds;
                r.talent_moves.append(&mut next.talent_moves);
                next.talent_moves = r.talent_moves;
                r = next;
            }
            (r.gear, r.gear_not_simulated) = worn_list(self.data, &raw, db);
        }
        self.done = end;
        if let Some(db) = self.items {
            r.constraints_ok.extend(goal.gear_checks(&raw, db));
        }
        r.gear_removed = removed;
        r.character = Some(raw);
        if let Some(bad) = r.constraints_ok.iter().find(|c| !c.ok) {
            return Err(format!(
                "no build keeps every rule: {} ({})",
                bad.constraint, bad.detail
            ));
        }
        Ok(r)
    }
}

/// Searches the best build inside the idea `goal`, the best build without its rules, and
/// what each rule costs. `raw` is the character with its `gear`, `enchants` and `buffs`
/// not yet applied (gear rules take items off before they are). `report` gets the steps
/// done and their total.
///
/// A build that keeps every rule also fits any looser set of rules, so a looser search never
/// reports less than a stricter one found: its result is the better of the two.
#[allow(clippy::too_many_arguments)]
pub fn optimize_idea(
    data: &ClassData,
    raw: &Character,
    items: Option<&ItemDb>,
    buffs: Option<&BuffDb>,
    goal: &Goal,
    options: &IdeaOptions,
    report: &mut dyn FnMut(u64, u64),
    cache: &mut EvalCache,
) -> Result<IdeaResult, String> {
    let clock = (!cfg!(target_arch = "wasm32")).then(std::time::Instant::now);
    let mut each = goal.rules_without_each();
    let skipped = (each.len() > MAX_COST_RUNS).then(|| {
        format!(
            "{} rules; the per-rule cost runs only up to {MAX_COST_RUNS}",
            each.len()
        )
    });
    // One rule alone costs what the whole idea costs.
    if !options.rule_costs || skipped.is_some() || each.len() == 1 {
        each.clear();
    }
    let mut run = Run {
        data,
        raw,
        items,
        buffs,
        options,
        report,
        done: 0,
        total: Run::steps(options) * (2 + each.len() as u64),
    };
    let with_idea = run.search(goal, cache)?;
    let free = goal.without_rules();
    let mut unconstrained = run.search(&free, cache)?;
    let mut rule_costs = Vec::new();
    let mut keep_better = |r: &GoalResult| {
        if r.objective_after > unconstrained.objective_after {
            unconstrained = GoalResult {
                goal: free.clone(),
                constraints_ok: Vec::new(),
                gear_removed: Vec::new(),
                ..r.clone()
            };
        }
    };
    keep_better(&with_idea);
    for (name, g) in each {
        let r = run.search(&g, cache)?;
        keep_better(&r);
        let dps = if r.objective_after > with_idea.objective_after {
            r.dps_after
        } else {
            with_idea.dps_after
        };
        let cost = dps - with_idea.dps_after;
        rule_costs.push(RuleCost {
            constraint: name,
            dps_without: dps,
            cost_dps: cost,
            cost_percent: if dps > 0.0 { 100.0 * cost / dps } else { 0.0 },
        });
    }
    rule_costs.sort_by(|a, b| b.cost_dps.total_cmp(&a.cost_dps));
    let cost_dps = unconstrained.dps_after - with_idea.dps_after;
    Ok(IdeaResult {
        idea: goal.clone(),
        cost_dps,
        cost_percent: if unconstrained.dps_after > 0.0 {
            100.0 * cost_dps / unconstrained.dps_after
        } else {
            0.0
        },
        with_idea,
        unconstrained,
        rule_costs,
        rule_costs_skipped: skipped,
        seconds: clock.map_or(0.0, |s| s.elapsed().as_secs_f64()),
    })
}
