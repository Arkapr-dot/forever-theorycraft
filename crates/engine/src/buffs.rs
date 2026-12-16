//! Raid buffs, boss debuffs and consumables (`data/buffs.json`).
//!
//! `apply_buffs` folds the buffs a character lists into its stat fields, the
//! target's armor and the weapons, as `items::apply_gear` does for gear.

use crate::data::{ClassData, Gap, OnHitProc, Status};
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
    // A poison takes its weapon's temporary enchant, so a stone has no room on that hand.
    let coats = data.coatings(c);
    let mut out = c.clone();
    out.buffs.clear();
    let mut summary = BuffSummary::default();
    let ranged = data.auto_attack.ranged;
    let mut groups: BTreeMap<&str, &str> = BTreeMap::new();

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

        for (k, &v) in &b.stats {
            match k.as_str() {
                "agility" => out.agility += v,
                "strength" => out.strength += v,
                "stamina" => out.stamina += v,
                "intellect" => out.intellect += v,
                "spirit" => out.spirit += v,
                "mp5" => out.mp5 += v,
                "crit_percent" => out.gear_crit_percent += v,
                "hit_percent" => out.gear_hit_percent += v,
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
        out.fight.target_armor = (out.fight.target_armor - b.armor_reduction).max(0.0);

        if b.weapon_damage != 0.0 {
            let (mut hit, mut coated) = (false, false);
            for (h, w) in [out.weapon.as_mut(), out.off_hand.as_mut()]
                .into_iter()
                .enumerate()
            {
                let Some(w) = w else { continue };
                if !b.weapon_kinds.iter().any(|k| k == w.kind_name()) {
                    continue;
                }
                if coats[h].is_some() {
                    coated = true;
                    continue;
                }
                w.min_damage += b.weapon_damage;
                w.max_damage += b.weapon_damage;
                hit = true;
            }
            if !hit {
                let why = if coated {
                    "the weapons carry poisons"
                } else {
                    "fits no equipped weapon"
                };
                summary.not_simulated.push(format!("{}: {why}", b.name));
            }
        }
        if let Some(p) = &b.on_hit {
            out.procs.push(p.clone());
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
    Ok((out, summary))
}
