//! Gear: items, item sets and enchants from `data/items.json`, and the rules
//! for wearing them. `apply_gear` turns a character's equipped item ids into
//! the gear bonuses the stats and the simulation read.

use crate::data::{ClassData, OnHitProc, Status};
use crate::stats::{Character, Weapon};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// The equipment slots a character fills, in sheet order.
pub const SLOTS: [&str; 18] = [
    "Head",
    "Neck",
    "Shoulder",
    "Back",
    "Chest",
    "Wrist",
    "Hands",
    "Waist",
    "Legs",
    "Feet",
    "Finger 1",
    "Finger 2",
    "Trinket 1",
    "Trinket 2",
    "Main Hand",
    "Off Hand",
    "Ranged",
    "Ammo",
];

/// The item database, in the format `scripts/import_items.py` writes. Fields the
/// engine does not read (sources, icons, quality) are ignored.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct ItemDb {
    #[serde(default)]
    pub items: Vec<Item>,
    #[serde(default)]
    pub sets: Vec<ItemSet>,
    #[serde(default)]
    pub enchants: Vec<Enchant>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Item {
    pub id: u32,
    pub name: String,
    /// Where the item goes: `Finger`, `One-Hand`, `Two-Hand`, `Ranged`, ...
    pub slot: String,
    /// 1 common, 2 uncommon, 3 rare, 4 epic.
    #[serde(default)]
    pub quality: u32,
    /// Armor or weapon type: `Leather`, `Dagger`, `Bow`, ...
    #[serde(default, rename = "type")]
    pub kind: Option<String>,
    #[serde(default)]
    pub required_level: u32,
    #[serde(default)]
    pub stats: BTreeMap<String, f64>,
    #[serde(default)]
    pub weapon: Option<ItemWeapon>,
    #[serde(default)]
    pub ammo_dps: Option<f64>,
    /// Classes that may use it; none means every class.
    #[serde(default)]
    pub classes: Option<Vec<String>>,
    #[serde(default)]
    pub unique: bool,
    #[serde(default)]
    pub unique_category: Option<String>,
    #[serde(default)]
    pub unique_count: Option<u32>,
    #[serde(default)]
    pub set_id: Option<u32>,
    /// Use, proc and equip lines the stats do not cover.
    #[serde(default)]
    pub effects: Vec<ItemEffect>,
    /// The simulated form of its chance-on-hit effect. On a weapon only hits
    /// with that weapon trigger it.
    #[serde(default, rename = "proc")]
    pub on_hit: Option<OnHitProc>,
    /// The simulated form of its on-use effect.
    #[serde(default, rename = "use")]
    pub on_use: Option<OnUse>,
}

/// An effect line of an item or set bonus, sorted by the importer.
#[derive(Debug, Clone, Deserialize)]
pub struct ItemEffect {
    pub text: String,
    /// `damage_proc`, `dot_proc`, `extra_attack`, `stat_proc`, `on_use`,
    /// `creature_attack_power`, `spell`, `utility` or `unknown`.
    pub kind: String,
    /// The proc, the use or a stat of the item covers it.
    #[serde(default)]
    pub simulated: bool,
}

impl ItemEffect {
    /// Whether leaving it out may change the damage: spell and utility effects do not.
    fn missing(&self) -> bool {
        !self.simulated && !matches!(self.kind.as_str(), "spell" | "utility")
    }
}

/// An on-use buff (Earthstrike, Diamond Flask): used at the pull and again
/// whenever its cooldown is ready.
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct OnUse {
    /// The item's name; `apply_gear` fills it.
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub attack_power: f64,
    #[serde(default)]
    pub strength: f64,
    #[serde(default)]
    pub agility: f64,
    /// Crit chance in percent, melee and ranged.
    #[serde(default)]
    pub crit_percent: f64,
    #[serde(default)]
    pub haste_percent: f64,
    pub duration: f64,
    pub cooldown: f64,
    pub status: Status,
    pub source: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ItemWeapon {
    /// A few site pages give only the speed; such a weapon cannot be simulated.
    #[serde(default)]
    pub min_damage: f64,
    #[serde(default)]
    pub max_damage: f64,
    pub speed: f64,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ItemSet {
    pub id: u32,
    pub name: String,
    #[serde(default)]
    pub items: Vec<u32>,
    #[serde(default)]
    pub bonuses: Vec<SetBonus>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct SetBonus {
    pub pieces: u32,
    #[serde(default)]
    pub stats: BTreeMap<String, f64>,
    #[serde(default)]
    pub effects: Vec<ItemEffect>,
    /// The bonus's chance on hit, when the engine simulates it.
    #[serde(default, rename = "proc")]
    pub on_hit: Option<OnHitProc>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Enchant {
    pub name: String,
    /// Item slots or types it fits: `Wrist`, `Two-Hand`, `Shield`, `Ranged`, ...
    #[serde(default)]
    pub slots: Vec<String>,
    #[serde(default)]
    pub stats: BTreeMap<String, f64>,
    #[serde(default)]
    pub effect: Option<String>,
    /// The enchant's chance on hit, when the engine simulates it; only hits
    /// with the enchanted weapon trigger it.
    #[serde(default, rename = "proc")]
    pub on_hit: Option<OnHitProc>,
}

impl ItemDb {
    pub fn from_json(text: &str) -> Result<Self, String> {
        serde_json::from_str(text).map_err(|e| format!("invalid item database: {e}"))
    }

    pub fn item(&self, id: u32) -> Option<&Item> {
        self.items.iter().find(|i| i.id == id)
    }
}

/// What the gear adds beyond the character's numbers: the sets it completes,
/// effects the engine does not simulate yet, and stats no class reads yet.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct GearSummary {
    pub active_sets: Vec<ActiveSet>,
    pub not_simulated: Vec<String>,
    pub other: BTreeMap<String, f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ActiveSet {
    pub name: String,
    /// Pieces worn.
    pub pieces: u32,
    /// Bonuses that apply.
    pub bonuses: usize,
}

/// Whether an item of `item_slot` goes in the character slot `slot`.
pub fn fits(slot: &str, item_slot: &str) -> bool {
    match item_slot {
        "Finger" => matches!(slot, "Finger 1" | "Finger 2"),
        "Trinket" => matches!(slot, "Trinket 1" | "Trinket 2"),
        "Two-Hand" | "Main Hand" => slot == "Main Hand",
        "One-Hand" => matches!(slot, "Main Hand" | "Off Hand"),
        "Off Hand" | "Held In Off-hand" => slot == "Off Hand",
        "Ranged" | "Thrown" | "Relic" => slot == "Ranged",
        other => slot == other,
    }
}

/// The weapon-skill name of a weapon: `dagger`, `two_handed_sword`, `fist_weapon`, ...
fn skill_name(item: &Item) -> Option<String> {
    let kind = item.kind.as_deref()?.to_lowercase().replace(' ', "_");
    let two_handed = item.slot == "Two-Hand" && matches!(kind.as_str(), "sword" | "axe" | "mace");
    Some(if two_handed {
        format!("two_handed_{kind}")
    } else {
        kind
    })
}

fn weapon_of(item: &Item, bonus: f64) -> Option<Weapon> {
    item.weapon.as_ref().map(|w| Weapon {
        min_damage: w.min_damage + bonus,
        max_damage: w.max_damage + bonus,
        speed: w.speed,
        dagger: item.kind.as_deref() == Some("Dagger"),
        // Two-handed swords, axes and maces are their own kinds (Two-Handed Weapon
        // Specialization, Weaponmaster).
        kind: skill_name(item).unwrap_or_default(),
    })
}

/// Adds the equipped items, their set bonuses and enchants to the character's
/// gear fields. The returned character has no `gear` or `enchants` left, so
/// it goes straight to `derive_stats` and `simulate`. An empty weapon or ammo
/// slot keeps the class's stand-in.
pub fn apply_gear(
    data: &ClassData,
    c: &Character,
    db: &ItemDb,
) -> Result<(Character, GearSummary), String> {
    let mut out = c.clone();
    out.gear.clear();
    out.enchants.clear();
    let mut summary = GearSummary::default();
    let mut stats: BTreeMap<String, f64> = BTreeMap::new();
    let mut add = |from: &BTreeMap<String, f64>| {
        for (k, v) in from {
            stack(&mut stats, k, *v);
        }
    };

    let mut worn: BTreeMap<&str, &Item> = BTreeMap::new();
    for (slot, id) in &c.gear {
        let slot = SLOTS
            .iter()
            .find(|s| **s == slot.as_str())
            .ok_or_else(|| format!("unknown gear slot `{slot}`"))?;
        let item = db
            .item(*id)
            .ok_or_else(|| format!("{slot}: item {id} is not in the item database"))?;
        if !fits(slot, &item.slot) {
            return Err(format!(
                "{slot}: {} goes in the {} slot",
                item.name, item.slot
            ));
        }
        if item.weapon.as_ref().is_some_and(|w| w.max_damage <= 0.0) {
            return Err(format!(
                "{slot}: {} has no weapon damage in the item database",
                item.name
            ));
        }
        if item.required_level > c.level {
            return Err(format!(
                "{slot}: {} needs level {}",
                item.name, item.required_level
            ));
        }
        if let Some(classes) = &item.classes
            && !classes.iter().any(|k| k.eq_ignore_ascii_case(&c.class))
        {
            return Err(format!(
                "{slot}: {} is for {} only",
                item.name,
                classes.join(", ")
            ));
        }
        add(&item.stats);
        if let Some(p) = &item.on_hit {
            let mut p = p.clone();
            // A weapon's chance on hit comes from hits with that weapon only.
            if item.weapon.is_some() && *slot == "Ranged" {
                p.ranged_only = true;
            } else if item.weapon.is_some() && *slot == "Off Hand" {
                p.off_hand_only = true;
                p.name.push_str("_off_hand");
            } else if item.weapon.is_some() && *slot == "Main Hand" {
                p.main_hand_only = true;
            }
            out.procs.push(p);
        }
        if let Some(u) = &item.on_use {
            out.uses.push(OnUse {
                name: item.name.clone(),
                ..u.clone()
            });
        }
        for e in item.effects.iter().filter(|e| e.missing()) {
            summary
                .not_simulated
                .push(format!("{}: {}", item.name, e.text));
        }
        worn.insert(slot, item);
    }

    if worn.get("Main Hand").is_some_and(|i| i.slot == "Two-Hand") && worn.contains_key("Off Hand")
    {
        return Err("Off Hand: a two-handed weapon is equipped".into());
    }
    let mut count: BTreeMap<u32, u32> = BTreeMap::new();
    let mut categories: BTreeMap<&str, (u32, u32)> = BTreeMap::new();
    for item in worn.values() {
        *count.entry(item.id).or_default() += 1;
        if let (Some(cat), Some(n)) = (&item.unique_category, item.unique_count) {
            let e = categories.entry(cat.as_str()).or_insert((0, n));
            e.0 += 1;
        }
    }
    for item in worn.values() {
        if item.unique && count[&item.id] > 1 {
            return Err(format!("{} is unique: equip it once", item.name));
        }
    }
    for (cat, (n, max)) in categories {
        if n > max {
            return Err(format!("only {max} item(s) of \"{cat}\" can be equipped"));
        }
    }

    for set in &db.sets {
        let pieces = set.items.iter().filter(|id| count.contains_key(id)).count() as u32;
        if pieces == 0 {
            continue;
        }
        let active: Vec<&SetBonus> = set.bonuses.iter().filter(|b| b.pieces <= pieces).collect();
        for b in &active {
            add(&b.stats);
            // Forever (hotfix 17 Dec 2026): a set bonus's attack power against a creature type
            // is also ranged attack power. Single items are not named by the hotfix.
            if !data.auto_attack.ranged {
                for (k, v) in &b.stats {
                    if let Some(t) = k.strip_prefix("attack_power_vs_")
                        && c.fight.is_creature(t)
                    {
                        out.ranged_only_attack_power += v;
                    }
                }
            }
            // Two sets with the same bonus (the two Darkmantle sets) give one aura.
            if let Some(p) = b
                .on_hit
                .as_ref()
                .filter(|p| !out.procs.iter().any(|q| q.name == p.name))
            {
                out.procs.push(p.clone());
            }
            for e in b.effects.iter().filter(|e| e.missing()) {
                summary
                    .not_simulated
                    .push(format!("{} ({}): {}", set.name, b.pieces, e.text));
            }
        }
        if !active.is_empty() {
            summary.active_sets.push(ActiveSet {
                name: set.name.clone(),
                pieces,
                bonuses: active.len(),
            });
        }
    }

    let mut weapon_bonus: BTreeMap<&str, f64> = BTreeMap::new();
    // "+N Weapon Damage" on an item: added to every weapon, like an enchant on each.
    if let Some(v) = stats.remove("weapon_damage") {
        for slot in ["Main Hand", "Off Hand", "Ranged"] {
            weapon_bonus.insert(slot, v);
        }
    }
    for (slot, name) in &c.enchants {
        let item = worn
            .get(slot.as_str())
            .ok_or_else(|| format!("{slot}: an enchant needs an item in the slot"))?;
        let e = db
            .enchants
            .iter()
            .find(|e| &e.name == name)
            .ok_or_else(|| format!("{slot}: no enchant named {name}"))?;
        let fits = e
            .slots
            .iter()
            .any(|s| *s == item.slot || Some(s.as_str()) == item.kind.as_deref());
        if !fits {
            return Err(format!("{slot}: {name} does not fit {}", item.name));
        }
        for (k, v) in &e.stats {
            if k == "weapon_damage" {
                *weapon_bonus.entry(slot.as_str()).or_default() += v;
            } else if let Some(kind) = k.strip_prefix("weapon_damage_vs_") {
                // Beastslaying: flat damage on every melee and ranged hit against that creature type.
                if c.fight.is_creature(kind) {
                    for s in ["Main Hand", "Off Hand", "Ranged"] {
                        *weapon_bonus.entry(s).or_default() += v;
                    }
                }
            } else {
                stack(&mut stats, k, *v);
            }
        }
        match (&e.on_hit, slot.as_str()) {
            (Some(p), "Main Hand" | "Off Hand") => {
                let mut p = p.clone();
                if slot == "Off Hand" {
                    p.off_hand_only = true;
                    p.name.push_str("_off_hand");
                } else {
                    p.main_hand_only = true;
                }
                out.procs.push(p);
            }
            _ => {
                if let Some(effect) = &e.effect {
                    summary.not_simulated.push(format!("{name}: {effect}"));
                }
            }
        }
    }

    // The weapon the auto attack swings, the off hand and the ammo.
    let ranged = data.auto_attack.ranged;
    let main_slot = if ranged { "Ranged" } else { "Main Hand" };
    let main = worn.get(main_slot).copied();
    if let Some(w) =
        main.and_then(|i| weapon_of(i, weapon_bonus.get(main_slot).copied().unwrap_or(0.0)))
    {
        out.weapon = Some(w);
        out.two_handed = main.is_some_and(|i| i.slot == "Two-Hand");
        if data.auto_attack.uses_ammo && !worn.contains_key("Ammo") && c.ammo_dps == 0.0 {
            // No ammo picked: keep the stand-in ammo the class uses without gear.
            if let Some(v) = data.values.get("default_ammo_dps_per_level") {
                out.ammo_dps = v.value * c.level as f64;
            }
        }
    }
    if data.auto_attack.dual_wield
        && let Some(w) = worn
            .get("Off Hand")
            .and_then(|i| weapon_of(i, weapon_bonus.get("Off Hand").copied().unwrap_or(0.0)))
    {
        out.off_hand = Some(w);
    }
    out.shield = worn
        .get("Off Hand")
        .is_some_and(|i| i.kind.as_deref() == Some("Shield"));
    // A melee class keeps its ranged weapon for Shoot.
    if !ranged
        && let Some(w) = worn
            .get("Ranged")
            .and_then(|i| weapon_of(i, weapon_bonus.get("Ranged").copied().unwrap_or(0.0)))
    {
        out.ranged_weapon = Some(w);
    }
    if let Some(a) = worn.get("Ammo") {
        out.ammo_dps = a.ammo_dps.unwrap_or(0.0);
    }
    // Gear weapon skill raises the hand whose weapon is of that type.
    let skill_key = |i: &Item| skill_name(i).map(|s| format!("skill_{s}"));
    let skill = main.and_then(skill_key);
    let off_skill = if data.auto_attack.dual_wield {
        worn.get("Off Hand").and_then(|i| skill_key(i))
    } else {
        None
    };
    // A melee class's ranged weapon, for Shoot.
    let shoot_skill = if ranged {
        None
    } else {
        worn.get("Ranged").and_then(|i| skill_key(i))
    };
    let mut off_skill_gain = 0.0;
    let mut main_skill_gain = 0.0;
    let mut shoot_skill_gain = 0.0;

    let spells = data.reads_spell_damage();
    let casts = data.values.contains_key("base_spell_crit_percent");
    for (k, v) in stats {
        match k.as_str() {
            "agility" => out.agility += v,
            "strength" => out.strength += v,
            "stamina" => out.stamina += v,
            "intellect" => out.intellect += v,
            "spirit" => out.spirit += v,
            "mp5" => out.mp5 += v,
            s if s.ends_with("_spell_damage") && (spells || casts) => {
                add_school_spell_damage(&mut out, data, s, v)
            }
            "spell_damage" if spells => out.gear_spell_power += v,
            // Spell damage against one creature type counts only against that boss.
            s if s.starts_with("spell_damage_vs_") && (spells || casts) => {
                if c.fight.is_creature(&s["spell_damage_vs_".len()..]) {
                    out.gear_spell_power += v;
                }
            }
            "spell_crit_percent" if spells => out.gear_spell_crit_percent += v,
            "attack_power" => out.gear_attack_power += v,
            "ranged_attack_power" if ranged => out.gear_attack_power += v,
            "ranged_attack_power" => out.ranged_only_attack_power += v,
            "crit_percent" => out.gear_crit_percent += v,
            // Spell stats reach only a class that casts; others keep them among the unused stats.
            "spell_crit_percent" if casts => out.gear_crit_percent += v,
            "spell_damage" if casts => out.gear_spell_power += v,
            // Melee only: a ranged class's attacks do not get it.
            "melee_crit_percent" if !ranged => out.gear_crit_percent += v,
            "haste_percent" => out.gear_haste_percent = haste_sum(out.gear_haste_percent, v),
            // Attack power against one creature type counts only against that boss.
            s if s.starts_with("attack_power_vs_") => {
                if c.fight.is_creature(&s["attack_power_vs_".len()..]) {
                    out.gear_attack_power += v;
                }
            }
            // Damage against one creature type counts only against that boss.
            s if s.starts_with("damage_percent_vs_") => {
                if c.fight.is_creature(&s["damage_percent_vs_".len()..]) {
                    out.gear_damage_percent += v;
                }
            }
            s if s.starts_with("energy_cost_") => {
                *out.gear_energy_cost
                    .entry(s["energy_cost_".len()..].to_string())
                    .or_default() += v;
            }
            "hit_percent" => out.gear_hit_percent += v,
            "dodge_reduction_percent" => out.gear_dodge_reduction_percent += v,
            s if [&skill, &off_skill, &shoot_skill]
                .iter()
                .any(|k| k.as_deref() == Some(s)) =>
            {
                if Some(s) == skill.as_deref() {
                    main_skill_gain += v;
                }
                if Some(s) == off_skill.as_deref() {
                    off_skill_gain += v;
                }
                if Some(s) == shoot_skill.as_deref() {
                    shoot_skill_gain += v;
                }
            }
            _ => *summary.other.entry(k).or_default() += v,
        }
    }
    let worn_off_hand = data.auto_attack.dual_wield && worn.contains_key("Off Hand");
    if worn_off_hand && (main_skill_gain != off_skill_gain || c.off_hand_weapon_skill.is_some()) {
        let off_base = c.off_hand_weapon_skill.unwrap_or(c.weapon_skill);
        out.off_hand_weapon_skill = Some(off_base + off_skill_gain);
    }
    if out.ranged_weapon.is_some() && worn.contains_key("Ranged") && !ranged {
        let base = c.ranged_weapon_skill.unwrap_or(c.weapon_skill);
        out.ranged_weapon_skill = Some(base + shoot_skill_gain);
    }
    out.weapon_skill += main_skill_gain;
    Ok((out, summary))
}

/// Adds a gear stat; attack speed from each source multiplies (cmangos `ApplyPercentModFloatVar`).
fn stack(stats: &mut BTreeMap<String, f64>, k: &str, v: f64) {
    let e = stats.entry(k.to_string()).or_default();
    *e = if k == "haste_percent" {
        haste_sum(*e, v)
    } else {
        *e + v
    };
}

/// Two attack speed bonuses in percent, combined: 1% and 1% give 2.01%.
fn haste_sum(a: f64, b: f64) -> f64 {
    ((1.0 + a / 100.0) * (1.0 + b / 100.0) - 1.0) * 100.0
}

/// `<school>_spell_damage`: spell damage for the spells of one school. All of a paladin's spells
/// are Holy and its strikes read the one number, so its Holy damage joins the general one.
pub(crate) fn add_school_spell_damage(out: &mut Character, data: &ClassData, stat: &str, v: f64) {
    let school = stat.trim_end_matches("_spell_damage");
    if data.class == "paladin" && school == "holy" {
        out.gear_spell_power += v;
    } else {
        *out.gear_school_spell_power
            .entry(school.to_string())
            .or_default() += v;
    }
}
