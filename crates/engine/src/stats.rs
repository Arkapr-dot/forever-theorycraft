//! Characters and derived stats, shared by every class.

use crate::classes::rules_for;
use crate::data::{ClassData, Gap, Racials, Usage};
use crate::sim::Fight;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// A character: class, race and level, plus bonuses from gear.
///
/// With a `race`, base attributes, health and mana come from the class data
/// and the attribute fields (`agility`, ...) count only gear and buffs. Without
/// a race (older files) they are sheet totals and `mana` is the maximum mana.
/// The `gear_*` fields are bonuses from gear and buffs only. A class reads
/// only the fields it uses.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Character {
    /// The web app's saved build format; the engine ignores it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version: Option<u32>,
    /// Class id, matching `data/<class>/class.json`. Older files have none and are hunters.
    #[serde(default = "default_class")]
    pub class: String,
    #[serde(default)]
    pub name: String,
    /// A free-text talent specialization note from the web app; the engine ignores it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub spec_note: Option<String>,
    /// A shapeshifter's form for the whole fight (a druid: `bear`; none is Cat Form).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub form: Option<String>,
    /// Race id from `data/races.json`, e.g. `night_elf`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub race: Option<String>,
    /// Raid boss id from `data/raids.json`. A label only: the fight's numbers
    /// (armor, duration, uptime) carry the boss into the simulation.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub boss: Option<String>,
    pub level: u32,
    #[serde(default)]
    pub agility: f64,
    #[serde(default)]
    pub strength: f64,
    #[serde(default)]
    pub intellect: f64,
    #[serde(default)]
    pub spirit: f64,
    #[serde(default)]
    pub stamina: f64,
    #[serde(default, alias = "gear_ranged_attack_power")]
    pub gear_attack_power: f64,
    #[serde(default)]
    pub gear_crit_percent: f64,
    /// Attack speed from gear, in percent; it multiplies with other haste.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub gear_haste_percent: f64,
    #[serde(default)]
    pub gear_hit_percent: f64,
    /// Spell damage from gear and buffs.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub gear_spell_power: f64,
    /// Spell damage from gear and buffs for the spells of one school.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub gear_school_spell_power: BTreeMap<String, f64>,
    /// Magic damage the target takes more from every spell, in percent (Curse of the Elements);
    /// `apply_buffs` fills it.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub target_magic_damage_percent: f64,
    /// The target's resistance to the caster's spells, in points (Classic scale: 5 per level of
    /// the target above the caster); 0 where the log shows no resists.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub target_spell_resistance: f64,
    /// Lowers the target's dodge (and parry) chance, from gear: Forever's
    /// "Reduces chance to be Dodged or Parried".
    #[serde(default)]
    pub gear_dodge_reduction_percent: f64,
    /// Spell crit from gear, for a class whose spell crit is apart from its melee crit (a paladin).
    #[serde(default, skip_serializing_if = "is_zero")]
    pub gear_spell_crit_percent: f64,
    /// Damage bonus from gear against the boss's creature type (an Undead Slayer set), in percent.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub gear_damage_percent: f64,
    /// Energy cost change per ability id from gear (a set bonus: -5 on Eviscerate).
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub gear_energy_cost: std::collections::BTreeMap<String, f64>,
    /// Weapon skill; 300 is the cap for a level 60 character.
    #[serde(default = "default_skill")]
    pub weapon_skill: f64,
    /// The off hand's weapon skill when it differs from the main hand's (another
    /// weapon type, or gear that raises one type only); empty means `weapon_skill`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub off_hand_weapon_skill: Option<f64>,
    /// A melee class's skill with its ranged weapon, for Shoot; empty means `weapon_skill`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ranged_weapon_skill: Option<f64>,
    /// The equipped weapon; without one the class's default weapon is used.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub weapon: Option<Weapon>,
    /// The main-hand weapon is two-handed (set by `apply_gear` from the item's slot).
    #[serde(default, skip_serializing_if = "is_false")]
    pub two_handed: bool,
    /// The off-hand weapon of a dual-wielding class; without one the class's default is used.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub off_hand: Option<Weapon>,
    /// The warrior's own stance (`battle`, `berserker`, `defensive`); none means Berserker.
    /// Abilities that need another stance change it and back, and lose rage.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stance: Option<String>,
    /// A shield in the off hand (gear sets it): Bastion and the shield abilities need it.
    #[serde(default, skip_serializing_if = "is_false")]
    pub shield: bool,
    /// A melee class's ranged weapon, for Shoot while only ranged attacks are possible.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ranged_weapon: Option<Weapon>,
    /// The warlock's summoned demon (`imp`, `succubus`, `voidwalker`, `felhunter`), if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub demon: Option<String>,
    /// The demon the warlock sacrificed (Demonic Sacrifice: `imp`, `succubus`), if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub demon_sacrificed: Option<String>,
    /// A hunter's pet, none unless set (see `Pet`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pet: Option<Pet>,
    /// Melee weaving for a hunter, off unless set (see `Weave`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub weave: Option<Weave>,
    /// For a melee class: attack power from buffs that only melee attacks get
    /// (Battle Shout; inside `gear_attack_power`), and ranged attack power
    /// from gear and buffs that only Shoot gets.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub melee_only_attack_power: f64,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub ranged_only_attack_power: f64,
    /// Crit from a weapon stone that only melee weapons get (inside `gear_crit_percent`).
    #[serde(default, skip_serializing_if = "is_zero")]
    pub melee_only_crit_percent: f64,
    #[serde(default)]
    pub ammo_dps: f64,
    #[serde(default)]
    pub quiver_haste_percent: f64,
    #[serde(default)]
    pub target_level_diff: u32,
    #[serde(default)]
    pub mana: f64,
    #[serde(default)]
    pub mp5: f64,
    /// Talent id to rank, e.g. `{"lone_wolf": 1}`.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub talents: std::collections::BTreeMap<String, u32>,
    /// Ability names in priority order.
    #[serde(default)]
    pub rotation: Vec<String>,
    /// Poisons put on the weapons before the fight: [main hand, off hand]. Older
    /// files list them in `rotation` instead (see `ClassData::coatings`).
    #[serde(default, skip_serializing_if = "no_coatings")]
    pub weapon_poisons: [Option<String>; 2],
    /// A lower rank to use, by ability: the level the rank is learned at. Not listed
    /// means the highest rank trained at the character's level.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub ability_ranks: std::collections::BTreeMap<String, u32>,
    /// Combo points a finisher waits for before it is used (5 when not listed).
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub min_combo_points: std::collections::BTreeMap<String, u32>,
    /// When a rotation entry may be used, by the number of targets in reach.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub rotation_conditions: std::collections::BTreeMap<String, RotationCondition>,
    #[serde(default)]
    pub fight: Fight,
    /// Equipped item ids by slot (`items::SLOTS`); `items::apply_gear` turns them into gear bonuses.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub gear: std::collections::BTreeMap<String, u32>,
    /// Enchant names by slot.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub enchants: std::collections::BTreeMap<String, String>,
    /// Raid buffs, boss debuffs and consumables by id (`data/buffs.json`);
    /// `buffs::apply_buffs` folds them into the fields above.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub buffs: Vec<String>,
    /// Percent added to every attribute after all flat bonuses (Blessing of Kings: 10).
    #[serde(default, skip_serializing_if = "is_zero")]
    pub stat_percent: f64,
    /// Chances on weapon hits from gear and buffs; `apply_gear` and `apply_buffs` fill it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub procs: Vec<crate::data::OnHitProc>,
    /// On-use buffs from gear (trinkets), used on cooldown from the pull; `apply_gear` fills it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub uses: Vec<crate::items::OnUse>,
}

fn is_zero(x: &f64) -> bool {
    *x == 0.0
}

/// Limits on a rotation entry: used only with at least `min_targets` and at
/// most `max_targets` targets in reach (the boss counts as one), and only
/// while every other condition set here holds.
#[derive(Debug, Clone, Default, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields, default)]
pub struct RotationCondition {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub min_targets: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max_targets: Option<u32>,
    /// Used only while energy is at most this (for cooldowns best spent when low).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max_energy: Option<f64>,
    /// Waits until energy is at least this (pooling).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub min_energy: Option<f64>,
    /// Waits until rage is at least this (a rage dump such as Heroic Strike keeps a reserve).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub min_rage: Option<f64>,
    /// Combo points on the target: at least / at most. For a finisher,
    /// `min_combo_points` replaces `Character::min_combo_points`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub min_combo_points: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max_combo_points: Option<u32>,
    /// Mana is at least / at most this share of the maximum, in percent.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub min_mana_percent: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max_mana_percent: Option<f64>,
    /// The ability's own buff or damage over time may be recast once at most
    /// this many seconds are left (re-applying overwrites it).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub refresh_below: Option<f64>,
    /// At least this many Eclipse charges are stored (a cast-time charge from Wrath).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub min_charges: Option<u32>,
    /// A rotation ability whose buff or damage over time must be up / down.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub buff_up: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub buff_down: Option<String>,
    /// A rotation ability whose cooldown must be ready / not ready.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ready: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub not_ready: Option<String>,
    /// A spell state that must hold / must not hold, optionally with a count: `clearcast`,
    /// `missile_barrage`, `presence_of_mind`, `frozen`, `heating_up` (stacks), `winters_chill`
    /// (stacks), `arcane_blast` (stacks) as `name` or `name:count` (at least `count`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub status: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub status_down: Option<String>,
}

fn default_class() -> String {
    "hunter".into()
}

fn default_skill() -> f64 {
    300.0
}

/// A hunter's pet: its family sets the damage modifier, and it attacks with its
/// white attack and the Claw and Bite it is set to autocast (family abilities are not simulated).
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Pet {
    /// Family id in lower case with underscores, e.g. `cat` or `wind_serpent`.
    pub family: String,
    /// Seconds between white attacks; the class data's default when not set.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub swing_seconds: Option<f64>,
    /// `happy` (the default), `content` or `unhappy`.
    #[serde(default = "happy", skip_serializing_if = "is_happy")]
    pub happiness: String,
    /// Abilities the pet casts on autocast, in priority order (`claw`, `bite`); none by default.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub abilities: Vec<String>,
}

fn happy() -> String {
    "happy".into()
}

fn is_happy(s: &String) -> bool {
    s == "happy"
}

/// A hunter's melee weaving: after an Auto Shot the hunter runs through the
/// dead zone, swings the melee weapon once if its swing is ready on arrival,
/// and runs back (Forever hunter wiki, Melee Weaving).
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Weave {
    /// The melee weapon.
    pub weapon: Weapon,
    /// Extra run speed in percent (Strider Kick gives 30 for 3 s; it is not simulated).
    #[serde(default, skip_serializing_if = "is_zero")]
    pub movement_speed_percent: f64,
}

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Weapon {
    pub min_damage: f64,
    pub max_damage: f64,
    /// Seconds between attacks before haste.
    pub speed: f64,
    /// A dagger: some abilities hit harder and scale attack power with a shorter normalized speed.
    #[serde(default, skip_serializing_if = "is_false")]
    pub dagger: bool,
    /// Weapon kind in lower case (`sword`, `fist_weapon`, ...); empty when unknown.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub kind: String,
}

impl Weapon {
    /// The weapon's kind: `kind`, or `dagger` for a dagger without one, else empty.
    pub fn kind_name(&self) -> &str {
        if !self.kind.is_empty() {
            &self.kind
        } else if self.dagger {
            "dagger"
        } else {
            ""
        }
    }
}

fn is_false(b: &bool) -> bool {
    !*b
}

fn no_coatings(c: &[Option<String>; 2]) -> bool {
    c.iter().all(Option::is_none)
}

impl Character {
    /// Whether the main hand holds a two-handed weapon; the class's stand-in weapon
    /// (no weapon chosen) counts as one.
    pub fn holds_two_hander(&self) -> bool {
        self.two_handed || self.weapon.is_none()
    }

    pub fn from_json(text: &str) -> Result<Self, String> {
        serde_json::from_str(text).map_err(|e| format!("invalid character: {e}"))
    }
}

/// Derived combat stats. Percentages are 0 to 100.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Stats {
    pub strength: f64,
    pub agility: f64,
    pub stamina: f64,
    pub intellect: f64,
    pub spirit: f64,
    /// Maximum health; 0 when unknown (character without a race).
    pub health: f64,
    pub mana: f64,
    /// The weapon and ammo the fight uses: equipped, or the class default.
    pub weapon: Weapon,
    pub ammo_dps: f64,
    pub attack_power: f64,
    /// Spell damage added to spells; 0 for classes that do not cast.
    pub spell_power: f64,
    /// Crit chance against the chosen target, after level suppression.
    pub crit_percent: f64,
    /// Miss chance against the chosen target, after hit.
    pub miss_percent: f64,
    /// Hit needed to reach 0% miss against the chosen target.
    pub hit_cap_percent: f64,
    /// Hit from gear, race and talents, as the character sheet shows it.
    pub hit_percent: f64,
    /// Crit chance before level suppression, as the character sheet shows it.
    pub sheet_crit_percent: f64,
    /// Spell crit chance (after level suppression) of a class that also fights in melee (a
    /// paladin); 0 for the others.
    pub spell_crit_percent: f64,
    /// Seconds between auto attacks after haste from gear.
    pub attack_interval: f64,
    /// Haste from gear and race as a multiplier (1.15 for 15%); it speeds casts and the
    /// global cooldown as well as swings.
    pub haste: f64,
    /// Melee attack table and off hand, for melee classes.
    pub melee: Option<crate::melee::MeleeStats>,
    /// Energy pool and regeneration, for energy classes.
    pub energy: Option<EnergyStats>,
    /// Non-verified values this result used.
    pub gaps: Vec<Gap>,
}

/// Energy: a full pool that refills in fixed ticks (no five-second rule).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct EnergyStats {
    pub max: f64,
    pub per_tick: f64,
    pub tick_seconds: f64,
}

/// Attributes after race, level, gear and racials.
pub struct Attributes {
    pub strength: f64,
    pub agility: f64,
    pub stamina: f64,
    pub intellect: f64,
    pub spirit: f64,
    pub health: f64,
    pub mana: f64,
    pub racials: Racials,
}

/// 1 point each for the first 20, then `per_point` each (Classic health and mana).
pub(crate) fn pool(points: f64, per_point: f64) -> f64 {
    points.min(20.0).max(0.0) + (points - 20.0).max(0.0) * per_point
}

/// The class's base mana at the character's level, before intellect: the character's race,
/// else the first race in the data (no race, as in tests).
pub fn base_mana(data: &ClassData, c: &Character) -> f64 {
    let race = c
        .race
        .as_ref()
        .and_then(|r| data.races.get(r))
        .or_else(|| data.races.values().next());
    race.and_then(|r| r.levels.get((c.level as usize).wrapping_sub(1)))
        .map_or(0.0, |row| row[6])
}

/// Reads base attributes for the character's race and level and adds gear and racials.
pub fn attributes(data: &ClassData, c: &Character, used: &mut Usage) -> Result<Attributes, String> {
    // Blessing of Kings and the like: a share of every attribute, after all flat bonuses.
    let m = 1.0 + c.stat_percent / 100.0;
    let Some(race) = &c.race else {
        return Ok(Attributes {
            strength: c.strength * m,
            agility: c.agility * m,
            stamina: c.stamina * m,
            intellect: c.intellect * m,
            spirit: c.spirit * m,
            health: 0.0,
            mana: c.mana,
            racials: Racials::default(),
        });
    };
    let r = data.races.get(race).ok_or_else(|| {
        format!(
            "no base stats for {race} {}s yet; check them in game",
            data.class
        )
    })?;
    let row = r
        .levels
        .get((c.level as usize).wrapping_sub(1))
        .ok_or_else(|| format!("level must be 1 to {}", r.levels.len()))?;
    used.note(&format!("race:{race}"), r.status, &r.source);
    let [st, ag, sta, int, spi, base_health, base_mana] = *row;
    let stamina = (sta + c.stamina) * m;
    let intellect = (int + c.intellect) * m;
    Ok(Attributes {
        strength: (st + c.strength) * m,
        agility: (ag + c.agility) * m,
        stamina,
        intellect,
        spirit: (spi + c.spirit) * (1.0 + r.racials.spirit_percent / 100.0) * m,
        health: base_health + pool(stamina, data.value(used, "health_per_stamina")?),
        mana: base_mana + pool(intellect, data.value(used, "mana_per_intellect")?),
        racials: r.racials.clone(),
    })
}

/// A class's stand-in weapon for the level, from the data values `<prefix>_speed`,
/// `_dps_base`, `_dps_per_level` and `_spread`. `dagger` follows `<prefix>_dagger` (1 = dagger).
fn default_weapon(
    data: &ClassData,
    level: u32,
    prefix: &str,
    used: &mut Usage,
) -> Result<Weapon, String> {
    let level = level as f64;
    let speed = data.value(used, &format!("{prefix}_speed"))?;
    let average = (data.value(used, &format!("{prefix}_dps_base"))?
        + data.value(used, &format!("{prefix}_dps_per_level"))? * level)
        * speed;
    let spread = data.value(used, &format!("{prefix}_spread"))?;
    let dagger = data.values.contains_key(&format!("{prefix}_dagger"))
        && data.value(used, &format!("{prefix}_dagger"))? >= 0.5;
    Ok(Weapon {
        min_damage: average * (1.0 - spread),
        max_damage: average * (1.0 + spread),
        speed,
        dagger,
        kind: String::new(),
    })
}

/// The off-hand weapon: equipped, or the class's stand-in (`default_offhand_*`).
pub fn off_hand_weapon(
    data: &ClassData,
    c: &Character,
    used: &mut Usage,
) -> Result<Weapon, String> {
    match &c.off_hand {
        Some(w) => Ok(w.clone()),
        None => default_weapon(data, c.level, "default_offhand", used),
    }
}

/// The equipped weapon and ammo, or the class's default ones for the level.
pub fn weapon(data: &ClassData, c: &Character, used: &mut Usage) -> Result<(Weapon, f64), String> {
    if let Some(w) = &c.weapon {
        return Ok((w.clone(), c.ammo_dps));
    }
    let level = c.level as f64;
    let w = default_weapon(data, c.level, "default_weapon", used)?;
    let ammo = if data.auto_attack.uses_ammo {
        data.value(used, "default_ammo_dps_per_level")? * level
    } else {
        0.0
    };
    Ok((w, ammo))
}

/// Derives stats with the rules of the character's class.
pub fn derive_stats(data: &ClassData, c: &Character) -> Result<Stats, String> {
    if data.class != c.class {
        return Err(format!(
            "character is a {} but the data file is for {}",
            c.class, data.class
        ));
    }
    if c.level == 0 {
        return Err("level must be at least 1".into());
    }
    if !c.gear.is_empty() || !c.enchants.is_empty() {
        return Err("gear needs the item database: apply it with items::apply_gear first".into());
    }
    for w in c.weapon.iter().chain(&c.off_hand).chain(&c.ranged_weapon) {
        if w.speed <= 0.0 {
            return Err("weapon speed must be above 0".into());
        }
        if w.min_damage > w.max_damage {
            return Err("weapon minimum damage is above its maximum".into());
        }
    }
    let mut used = Usage::default();
    let rules = rules_for(&c.class)?;
    let mut s = rules.derive_stats(data, c, &mut used)?;
    // The sheet shows crit against a target of the character's own level.
    let mut same_level = c.clone();
    same_level.target_level_diff = 0;
    s.sheet_crit_percent = rules
        .derive_stats(data, &same_level, &mut Usage::default())?
        .crit_percent;
    s.gaps = used.into_gaps();
    Ok(s)
}
