//! Gear search (optimizer phase C): the items and enchants that raise a goal's score most,
//! for the current talents and rotation. Slot by slot, every item the character can use is
//! screened on a few fights and the best few are measured on more; then item sets (enough
//! pieces for a bonus at once) and one-hander plus off-hand pairs, which no single swap
//! reaches. Items the goal's gear rules forbid are never tried.

use crate::buffs::BuffDb;
use crate::cache::{EvalCache, data_fingerprint};
use crate::data::ClassData;
use crate::goal::Goal;
use crate::idea::wear;
use crate::items::{Item, ItemDb, SLOTS, SetBonus, apply_gear, fits};
use crate::optimize::goal_runs;
use crate::sim::mean_sd;
use crate::stats::Character;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Fights per candidate in the screen, and for the `KEEP` best of the screen.
const SCREEN_FIGHTS: u64 = 10;
const FULL_FIGHTS: u64 = 120;
const KEEP: usize = 4;
/// Passes over all slots, at most.
const PASSES: usize = 4;

/// The armor and weapon types a class may use (`data/classes.json`).
#[derive(Debug, Clone, Default, Deserialize)]
pub struct Proficiency {
    /// Armor type to the level it is learned at.
    pub armor: BTreeMap<String, u32>,
    /// Weapon types: `Dagger`, `Two-Hand Sword`, `Thrown`, ...
    pub weapons: Vec<String>,
    /// The ranged weapons the class's shots need, when it has shots.
    #[serde(default)]
    pub ranged_weapons: Option<Vec<String>>,
    #[serde(default)]
    pub dual_wield_level: Option<u32>,
}

impl Proficiency {
    /// The proficiency of `class` in `data/classes.json`.
    pub fn from_classes_json(json: &str, class: &str) -> Result<Self, String> {
        #[derive(Deserialize)]
        struct Class {
            id: String,
            proficiency: Option<Proficiency>,
        }
        #[derive(Deserialize)]
        struct Classes {
            classes: Vec<Class>,
        }
        serde_json::from_str::<Classes>(json)
            .map_err(|e| format!("invalid classes: {e}"))?
            .classes
            .into_iter()
            .find(|c| c.id == class)
            .and_then(|c| c.proficiency)
            .ok_or_else(|| format!("no proficiency for {class}"))
    }

    /// Whether the class can use `item` in `slot` at `level`. The level, class list and
    /// unique rules of the item itself are `apply_gear`'s.
    pub fn allows(&self, slot: &str, item: &Item, level: u32) -> bool {
        let kind = match item.kind.as_deref() {
            _ if item.slot == "Thrown" => "Thrown".to_string(),
            Some(k @ ("Cloth" | "Leather" | "Mail" | "Plate" | "Shield")) => {
                return self.armor.get(k).is_some_and(|from| *from <= level);
            }
            Some(k @ ("Sword" | "Axe" | "Mace")) if item.slot == "Two-Hand" => {
                format!("Two-Hand {k}")
            }
            None | Some("Quest" | "Cosmetic" | "Arrow" | "Bullet") => String::new(),
            Some(k) => k.to_string(),
        };
        if !kind.is_empty() && !self.weapons.contains(&kind) {
            return false;
        }
        if slot == "Ranged"
            && !kind.is_empty()
            && self
                .ranged_weapons
                .as_ref()
                .is_some_and(|r| !r.contains(&kind))
        {
            return false;
        }
        slot != "Off Hand"
            || item.weapon.is_none()
            || self.dual_wield_level.is_some_and(|from| from <= level)
    }
}

/// One slot of the found gear.
#[derive(Debug, Clone, Serialize)]
pub struct GearPick {
    pub slot: String,
    pub item: u32,
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub enchant: Option<String>,
}

/// What the character wears, in sheet order, and its effects the simulation leaves out.
pub fn worn_list(data: &ClassData, c: &Character, db: &ItemDb) -> (Vec<GearPick>, Vec<String>) {
    let picks = SLOTS
        .iter()
        .filter_map(|s| {
            let item = db.item(*c.gear.get(*s)?)?;
            Some(GearPick {
                slot: s.to_string(),
                item: item.id,
                name: item.name.clone(),
                enchant: c.enchants.get(*s).cloned(),
            })
        })
        .collect();
    let missing = apply_gear(data, c, db).map_or(Vec::new(), |(_, s)| s.not_simulated);
    (picks, missing)
}

/// A character without gear items may carry gear as plain numbers (the example files do).
/// They stand in for the items the search is about to choose, so they are taken out. Without
/// a race the attributes are sheet totals and stay.
pub fn drop_stand_in_gear(c: &mut Character) {
    if !c.gear.is_empty() {
        return;
    }
    c.gear_attack_power = 0.0;
    c.gear_crit_percent = 0.0;
    c.gear_haste_percent = 0.0;
    c.gear_hit_percent = 0.0;
    c.gear_spell_power = 0.0;
    c.gear_school_spell_power.clear();
    c.gear_spell_crit_percent = 0.0;
    c.gear_dodge_reduction_percent = 0.0;
    c.gear_damage_percent = 0.0;
    c.gear_energy_cost.clear();
    c.mp5 = 0.0;
    c.ammo_dps = 0.0;
    c.weapon = None;
    c.off_hand = None;
    c.ranged_weapon = None;
    if c.race.is_some() {
        c.agility = 0.0;
        c.strength = 0.0;
        c.intellect = 0.0;
        c.spirit = 0.0;
        c.stamina = 0.0;
    }
}

fn enchant_fits(slots: &[String], item: &Item) -> bool {
    slots
        .iter()
        .any(|s| *s == item.slot || Some(s.as_str()) == item.kind.as_deref())
}

/// `c` with `item` in `slot`. The slot's enchant stays when it fits; a two-hander empties
/// the off hand. `None` when the off hand is blocked by a two-hander.
fn equip(c: &Character, db: &ItemDb, slot: &str, item: &Item) -> Option<Character> {
    let two_hander = c
        .gear
        .get("Main Hand")
        .and_then(|id| db.item(*id))
        .is_some_and(|i| i.slot == "Two-Hand");
    if slot == "Off Hand" && two_hander {
        return None;
    }
    let mut out = c.clone();
    out.gear.insert(slot.to_string(), item.id);
    if item.slot == "Two-Hand" {
        out.gear.remove("Off Hand");
        out.enchants.remove("Off Hand");
    }
    let keeps = out.enchants.get(slot).is_some_and(|name| {
        db.enchants
            .iter()
            .any(|e| &e.name == name && enchant_fits(&e.slots, item))
    });
    if !keeps {
        out.enchants.remove(slot);
    }
    Some(out)
}

/// Stats that never change damage in the simulation.
fn no_damage(stat: &str) -> bool {
    stat.ends_with("_resistance")
        || matches!(
            stat,
            "armor"
                | "stamina"
                | "healing"
                | "defense"
                | "dodge_percent"
                | "parry_percent"
                | "block_percent"
                | "block_value"
        )
}

/// Whether `b` is at least as good as `a` in the same slot, whatever a stat is worth.
fn beats(b: &Item, a: &Item) -> bool {
    let weapon = match (&a.weapon, &b.weapon) {
        (None, None) => true,
        (Some(x), Some(y)) => {
            a.kind == b.kind
                && x.speed == y.speed
                && y.min_damage >= x.min_damage
                && y.max_damage >= x.max_damage
        }
        _ => false,
    };
    let value = |i: &Item, k: &str| i.stats.get(k).copied().unwrap_or(0.0);
    weapon
        && a.slot == b.slot
        && b.ammo_dps.unwrap_or(0.0) >= a.ammo_dps.unwrap_or(0.0)
        && a.stats
            .keys()
            .chain(b.stats.keys())
            .filter(|k| !no_damage(k))
            .all(|k| value(b, k) >= value(a, k))
}

/// The items worth trying: those no other item beats (two others for a slot that comes
/// twice, since the better one may be unique). An item with a proc or a use always stays.
fn undominated<'a>(slot: &str, items: &[&'a Item]) -> Vec<&'a Item> {
    let twice = slot.starts_with("Finger")
        || slot.starts_with("Trinket")
        || matches!(slot, "Main Hand" | "Off Hand");
    let need = if twice { 2 } else { 1 };
    items
        .iter()
        .enumerate()
        .filter(|(i, a)| {
            a.on_hit.is_some()
                || a.on_use.is_some()
                || items
                    .iter()
                    .enumerate()
                    // Of two equal items the first stays.
                    .filter(|(j, b)| i != j && beats(b, a) && (!beats(a, b) || j < i))
                    .take(need)
                    .count()
                    < need
        })
        .map(|(_, a)| *a)
        .collect()
}

struct Climb<'a> {
    data: &'a ClassData,
    fp: u64,
    cache: &'a mut EvalCache,
    goal: &'a Goal,
    db: &'a ItemDb,
    buffs: Option<&'a BuffDb>,
    /// Per slot of `SLOTS`, the items that may go there, and those of them worth trying alone.
    usable: Vec<Vec<&'a Item>>,
    pool: Vec<Vec<&'a Item>>,
    evaluations: usize,
}

impl Climb<'_> {
    /// The score per fight; `None` for gear that cannot be worn.
    fn runs(&mut self, c: &Character, fights: u64) -> Option<Vec<f64>> {
        let worn = wear(self.data, c, Some(self.db), self.buffs).ok()?;
        self.evaluations += 1;
        goal_runs(
            self.data,
            self.fp,
            self.cache,
            &worn,
            Some(self.goal),
            0..fights,
            true,
        )
    }

    /// The candidates that can be worn, the best on the screening fights first.
    fn screen(&mut self, cands: Vec<Character>) -> Vec<Character> {
        let mut scored: Vec<(f64, Character)> = cands
            .into_iter()
            .filter_map(|c| {
                let mean = mean_sd(&self.runs(&c, SCREEN_FIGHTS)?).0;
                Some((mean, c))
            })
            .collect();
        scored.sort_by(|a, b| b.0.total_cmp(&a.0));
        scored.into_iter().map(|(_, c)| c).collect()
    }

    /// Replaces `cur` by the best candidate when it gains more than one standard error of
    /// the paired fights.
    fn take_best(
        &mut self,
        cur: &mut Character,
        cur_runs: &mut Vec<f64>,
        cands: Vec<Character>,
    ) -> bool {
        let mut best: Option<(f64, Character, Vec<f64>)> = None;
        for cand in self.screen(cands).into_iter().take(KEEP) {
            let Some(runs) = self.runs(&cand, FULL_FIGHTS) else {
                continue;
            };
            let diffs: Vec<f64> = runs
                .iter()
                .zip(cur_runs.iter())
                .map(|(a, b)| a - b)
                .collect();
            let (gain, sd) = mean_sd(&diffs);
            if gain > 0.0
                && gain > sd / (diffs.len() as f64).sqrt()
                && best.as_ref().is_none_or(|b| gain > b.0)
            {
                best = Some((gain, cand, runs));
            }
        }
        let Some((_, c, runs)) = best else {
            return false;
        };
        *cur = c;
        *cur_runs = runs;
        true
    }

    fn slot_swaps(&self, c: &Character, i: usize) -> Vec<Character> {
        self.pool[i]
            .iter()
            .filter(|item| c.gear.get(SLOTS[i]) != Some(&item.id))
            .filter_map(|item| equip(c, self.db, SLOTS[i], item))
            .collect()
    }

    fn enchant_swaps(&self, c: &Character, slot: &str) -> Vec<Character> {
        let Some(item) = c.gear.get(slot).and_then(|id| self.db.item(*id)) else {
            return Vec::new();
        };
        self.db
            .enchants
            .iter()
            .filter(|e| enchant_fits(&e.slots, item) && c.enchants.get(slot) != Some(&e.name))
            .map(|e| {
                let mut out = c.clone();
                out.enchants.insert(slot.to_string(), e.name.clone());
                out
            })
            .collect()
    }

    /// From a two-hander: the best few one-handers, each with the best few off-hand items.
    fn pairs(&mut self, c: &Character) -> Vec<Character> {
        let main = SLOTS.iter().position(|s| *s == "Main Hand").unwrap();
        let off = SLOTS.iter().position(|s| *s == "Off Hand").unwrap();
        let worn = c.gear.get("Main Hand").and_then(|id| self.db.item(*id));
        if worn.is_none_or(|i| i.slot != "Two-Hand") {
            return Vec::new();
        }
        let mains: Vec<Character> = self.pool[main]
            .iter()
            .filter(|i| i.slot != "Two-Hand")
            .filter_map(|i| equip(c, self.db, "Main Hand", i))
            .collect();
        let mains = self.screen(mains);
        let mut out = Vec::new();
        for m in mains.into_iter().take(3) {
            let offs = self.slot_swaps(&m, off);
            out.extend(self.screen(offs).into_iter().take(3));
        }
        out
    }

    /// For every set and every bonus of it: the pieces that cost least on their own, worn
    /// together.
    fn sets(&mut self, c: &Character) -> Vec<Character> {
        let mut out = Vec::new();
        let simulated = |b: &SetBonus| b.on_hit.is_some() || b.stats.keys().any(|k| !no_damage(k));
        for set in &self.db.sets {
            if !set.bonuses.iter().any(simulated) {
                continue;
            }
            let mut pieces: Vec<(f64, usize, &Item)> = Vec::new();
            for i in 0..SLOTS.len() {
                for item in self.usable[i].clone() {
                    if !set.items.contains(&item.id) {
                        continue;
                    }
                    let score = equip(c, self.db, SLOTS[i], item)
                        .and_then(|x| self.runs(&x, SCREEN_FIGHTS))
                        .map(|r| mean_sd(&r).0);
                    if let Some(s) = score {
                        pieces.push((s, i, item));
                    }
                }
            }
            pieces.sort_by(|a, b| b.0.total_cmp(&a.0));
            for bonus in set.bonuses.iter().filter(|b| simulated(b)) {
                let mut cand = c.clone();
                let mut used: Vec<(usize, u32)> = Vec::new();
                for (_, i, item) in &pieces {
                    if used.len() as u32 >= bonus.pieces {
                        break;
                    }
                    if used.iter().any(|(s, id)| s == i || *id == item.id) {
                        continue;
                    }
                    if let Some(x) = equip(&cand, self.db, SLOTS[*i], item) {
                        cand = x;
                        used.push((*i, item.id));
                    }
                }
                if used.len() as u32 >= bonus.pieces && cand.gear != c.gear {
                    out.push(cand);
                }
            }
        }
        out
    }
}

/// The gear and enchants found for `c` (gear and buffs not applied), and how many
/// candidates were simulated.
pub fn search_gear(
    data: &ClassData,
    c: &Character,
    db: &ItemDb,
    buffs: Option<&BuffDb>,
    can: &Proficiency,
    goal: &Goal,
    cache: &mut EvalCache,
) -> Result<(Character, usize), String> {
    let usable: Vec<Vec<&Item>> = SLOTS
        .iter()
        .map(|slot| {
            db.items
                .iter()
                .filter(|i| {
                    fits(slot, &i.slot)
                        && i.required_level <= c.level
                        && can.allows(slot, i, c.level)
                        && goal.item_breaks(slot, i).is_none()
                })
                .collect()
        })
        .collect();
    let pool = SLOTS
        .iter()
        .zip(&usable)
        .map(|(slot, items)| undominated(slot, items))
        .collect();
    let mut s = Climb {
        data,
        fp: data_fingerprint(data),
        cache,
        goal,
        db,
        buffs,
        usable,
        pool,
        evaluations: 0,
    };
    let mut cur = c.clone();
    let mut runs = s
        .runs(&cur, FULL_FIGHTS)
        .ok_or("the character cannot be simulated")?;
    for _ in 0..PASSES {
        let mut changed = false;
        for (i, slot) in SLOTS.iter().enumerate() {
            let swaps = s.slot_swaps(&cur, i);
            changed |= s.take_best(&mut cur, &mut runs, swaps);
            if *slot == "Main Hand" {
                let pairs = s.pairs(&cur);
                changed |= s.take_best(&mut cur, &mut runs, pairs);
            }
            let enchants = s.enchant_swaps(&cur, slot);
            changed |= s.take_best(&mut cur, &mut runs, enchants);
        }
        let sets = s.sets(&cur);
        changed |= s.take_best(&mut cur, &mut runs, sets);
        if !changed {
            break;
        }
    }
    Ok((cur, s.evaluations))
}
