//! Raid buffs, boss debuffs and consumables (`data/buffs.json`).
//!
//! `apply_buffs` folds the buffs a character lists into its stat fields, the
//! target's armor and the weapons, as `items::apply_gear` does for gear.

use crate::data::{ClassData, Gap, OnHitProc, Status};
use crate::sim::{ArmorStep, GroupArmor};
use crate::stats::Character;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct BuffDb {
    pub buffs: Vec<BuffDef>,
}

impl BuffDb {
    pub fn from_json(text: &str) -> Result<Self, String> {
        serde_json::from_str(text).map_err(|e| format!("invalid buff database: {e}"))
    }
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct BuffDef {
    pub id: String,
    pub name: String,
    /// `raid`, `debuff` or `consumable`.
    pub group: String,
    /// Who it helps: `melee`, `ranged`, `caster`.
    #[serde(rename = "for", default)]
    pub roles: Vec<String>,
    #[serde(default)]
    pub stats: BTreeMap<String, f64>,
    /// The talent that gives the same buff (Trueshot Aura): a character with the
    /// talent already has it, so the raid buff is not added again.
    #[serde(default)]
    pub talent: Option<String>,
    /// Percent added to every attribute (Blessing of Kings).
    #[serde(default)]
    pub stat_percent: f64,
    /// Armor taken off the target.
    #[serde(default)]
    pub armor_reduction: f64,
    /// When the armor reduction lands; without it, from the pull.
    #[serde(default)]
    pub ramp: Option<Ramp>,
    /// Damage added to each hit of a weapon whose kind is in `weapon_kinds`.
    #[serde(default)]
    pub weapon_damage: f64,
    #[serde(default)]
    pub weapon_kinds: Vec<String>,
    /// What it does that the engine does not simulate yet.
    #[serde(default)]
    pub effect: Option<String>,
    /// Buffs sharing a group do not stack.
    /// A chance on weapon hits it gives (Windfury Totem).
    #[serde(default, rename = "proc")]
    pub on_hit: Option<OnHitProc>,
    /// A talent id: the proc's chance is per rank of it, and the buff has no proc without it.
    #[serde(default)]
    pub proc_talent: Option<String>,
    #[serde(default)]
    pub exclusive: Option<String>,
    /// The web app preset that turns it on (`raid` or `consumables`).
    #[serde(default)]
    pub preset: Option<String>,
    pub status: Status,
    pub source: String,
    #[serde(default)]
    pub note: Option<String>,
}

/// When a debuff lands after the pull: an equal share of its armor reduction at
/// each of `seconds` (Sunder Armor's five stacks), with its own status.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Ramp {
    pub seconds: Vec<f64>,
    pub status: Status,
    pub source: String,
}

/// What `apply_buffs` did: the buffs on, effects not simulated, stats no class
/// reads yet and the non-verified values used.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct BuffSummary {
    pub applied: Vec<String>,
    pub not_simulated: Vec<String>,
    pub other: BTreeMap<String, f64>,
    pub gaps: Vec<Gap>,
}

/// Adds the character's buffs to its fields. The returned character has no
/// `buffs` left, so it goes straight to `derive_stats` and `simulate`.
pub fn apply_buffs(
    data: &ClassData,
    c: &Character,
    db: &BuffDb,
) -> Result<(Character, BuffSummary), String> {
    // A weapon has one temporary enchant: a poison, or the first stone listed.
    let coats = data.coatings(c);
    let mut taken = [coats[0].is_some(), coats[1].is_some()];
    let mut out = c.clone();
    out.buffs.clear();
    let mut summary = BuffSummary::default();
    let ranged = data.auto_attack.ranged;
    // Only a class with spell values casts: others keep spell damage among the unused stats.
    let casts = data.values.contains_key("base_spell_crit_percent");
    let mut groups: BTreeMap<&str, &str> = BTreeMap::new();
    // Armor reductions with the time each lands.
    let mut reductions: Vec<(f64, f64)> = Vec::new();
    let mut groups_armor: Vec<GroupArmor> = Vec::new();

    for id in &c.buffs {
        let b = db
            .buffs
            .iter()
            .find(|b| &b.id == id)
            .ok_or_else(|| format!("unknown buff `{id}`"))?;
        if summary.applied.contains(&b.name) {
            continue;
        }
        if let Some(t) = &b.talent
            && c.talents.get(t).copied().unwrap_or(0) > 0
        {
            summary.not_simulated.push(format!(
                "{}: your talent already gives it, so the raid buff is not added again",
                b.name
            ));
            continue;
        }
        if let Some(g) = &b.exclusive
            && let Some(other) = groups.insert(g, &b.name)
        {
            return Err(format!("{} and {other} do not stack", b.name));
        }
        summary.applied.push(b.name.clone());

        // A stone goes on each equipped weapon of its kinds with no poison or stone yet;
        // with no such weapon it does nothing.
        let mut fits = [false; 2];
        let weapon_bound = b.weapon_damage != 0.0 || !b.weapon_kinds.is_empty();
        if weapon_bound {
            let mut coated = false;
            for (h, w) in [out.weapon.as_ref(), out.off_hand.as_ref()]
                .into_iter()
                .enumerate()
            {
                let Some(w) = w else { continue };
                if !b.weapon_kinds.iter().any(|k| k == w.kind_name()) {
                    continue;
                }
                if taken[h] {
                    coated = true;
                } else {
                    fits[h] = true;
                    taken[h] = true;
                }
            }
            if fits == [false; 2] {
                let why = if coated {
                    "the weapons carry poisons or another stone"
                } else {
                    "fits no equipped weapon"
                };
                summary.not_simulated.push(format!("{}: {why}", b.name));
            }
        }
        let stats_on = !weapon_bound || fits != [false; 2];

        for (k, &v) in b.stats.iter().filter(|_| stats_on) {
            match k.as_str() {
                "agility" => out.agility += v,
                "strength" => out.strength += v,
                "stamina" => out.stamina += v,
                "intellect" => out.intellect += v,
                "spirit" => out.spirit += v,
                "mp5" => out.mp5 += v,
                s if s.ends_with("_spell_damage") && (casts || data.reads_spell_damage()) => {
                    crate::items::add_school_spell_damage(&mut out, data, s, v)
                }
                "spell_damage" if data.reads_spell_damage() => out.gear_spell_power += v,
                "spell_crit_percent" if data.reads_spell_damage() => {
                    out.gear_spell_crit_percent += v
                }
                "crit_percent" => {
                    out.gear_crit_percent += v;
                    if weapon_bound {
                        out.melee_only_crit_percent += v;
                    }
                }
                "hit_percent" => out.gear_hit_percent += v,
                "spell_damage" if casts => out.gear_spell_power += v,
                "spell_crit_percent" if casts => out.gear_crit_percent += v,
                "magic_damage_taken_percent" => out.target_magic_damage_percent += v,
                "melee_attack_power" if !ranged => {
                    out.gear_attack_power += v;
                    out.melee_only_attack_power += v;
                }
                "ranged_attack_power" if ranged => out.gear_attack_power += v,
                "ranged_attack_power" => out.ranged_only_attack_power += v,
                "melee_attack_power" => {}
                _ => *summary.other.entry(k.clone()).or_default() += v,
            }
        }
        out.stat_percent += b.stat_percent;
        if b.armor_reduction != 0.0 {
            let first = reductions.len();
            match &b.ramp {
                None => reductions.push((0.0, b.armor_reduction)),
                Some(r) => {
                    if r.seconds.is_empty() || r.seconds.iter().any(|&t| !(t >= 0.0)) {
                        return Err(format!("{} has invalid debuff timings", b.name));
                    }
                    let share = b.armor_reduction / r.seconds.len() as f64;
                    reductions.extend(r.seconds.iter().map(|&t| (t, share)));
                    if r.status != Status::Verified {
                        summary.gaps.push(Gap {
                            name: format!("Debuff timing: {}", b.name),
                            status: r.status,
                            source: r.source.clone(),
                        });
                    }
                }
            }
            if let Some(g) = &b.exclusive {
                groups_armor.extend(reductions[first..].iter().map(|&(at, armor)| GroupArmor {
                    group: g.clone(),
                    at_seconds: at,
                    armor,
                }));
            }
        }

        if b.weapon_damage != 0.0 {
            for (h, w) in [out.weapon.as_mut(), out.off_hand.as_mut()]
                .into_iter()
                .enumerate()
            {
                if let Some(w) = w.filter(|_| fits[h]) {
                    w.min_damage += b.weapon_damage;
                    w.max_damage += b.weapon_damage;
                }
            }
        }
        if let Some(p) = &b.on_hit {
            let mut p = p.clone();
            if let Some(t) = &b.proc_talent {
                p.chance_percent *= c.talents.get(t).copied().unwrap_or(0) as f64;
            }
            if p.chance_percent > 0.0 || b.proc_talent.is_none() {
                out.procs.push(p);
            }
        }
        if let Some(e) = &b.effect {
            summary.not_simulated.push(format!("{}: {e}", b.name));
        }
        if b.status != Status::Verified {
            summary.gaps.push(Gap {
                name: format!("Buff: {}", b.name),
                status: b.status,
                source: b.source.clone(),
            });
        }
    }
    let (base, ramp) = armor_ramp(c.fight.target_armor, reductions);
    out.fight.target_armor = base;
    out.fight.armor_ramp = ramp;
    out.fight.armor_groups = groups_armor;
    Ok((out, summary))
}

/// The target's armor once every reduction is on (never below 0), and its armor
/// before each later reduction lands.
fn armor_ramp(armor: f64, mut reductions: Vec<(f64, f64)>) -> (f64, Vec<ArmorStep>) {
    reductions.sort_by(|a, b| a.0.total_cmp(&b.0));
    let left = |by: f64| {
        let off: f64 = reductions.iter().filter(|r| r.0 <= by).map(|r| r.1).sum();
        (armor - off).max(0.0)
    };
    let last = left(f64::INFINITY);
    let mut steps: Vec<ArmorStep> = Vec::new();
    let mut from = 0.0;
    for &(at, _) in &reductions {
        if at > from {
            let before = left(from);
            if before > last {
                steps.push(ArmorStep {
                    until_seconds: at,
                    armor: before,
                });
            }
            from = at;
        }
    }
    (last, steps)
}
