//! Game data files: every number carries a status and, when known, a source.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// How far a game number can be trusted.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    /// Checked in WoW Forever (tooltip, combat log or test).
    Verified,
    /// Taken from a linked public source, not yet checked in game.
    Sourced,
    /// Sources disagree; needs a check in game.
    Conflict,
    /// A guess, to be replaced once found or measured.
    Placeholder,
}

/// One game number with its status.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Tagged<T> {
    pub value: T,
    pub status: Status,
    #[serde(default)]
    pub source: String,
    #[serde(default)]
    pub note: String,
}

/// One class's game rules, loaded from `data/<class>/class.json`.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ClassData {
    pub class: String,
    pub game_build: String,
    pub auto_attack: AutoAttack,
    /// A melee class's attack with its ranged weapon, used only while just
    /// ranged attacks are possible (Onyxia in the air).
    #[serde(default)]
    pub shoot: Option<Shoot>,
    /// Numbers the class rules read by name; see `ClassData::value`.
    pub values: BTreeMap<String, Tagged<f64>>,
    #[serde(default)]
    pub abilities: BTreeMap<String, Tagged<Ability>>,
    /// School and kind of the result rows the engine makes itself (the pet, Deep Wounds), by name.
    #[serde(default)]
    pub damage_sources: BTreeMap<String, SourceLabel>,
    /// Base attributes per playable race, from `scripts/import_base_stats.py`.
    #[serde(default)]
    pub races: BTreeMap<String, RaceData>,
    /// Talent trees from `data/<class>/talents.json`, attached by the caller.
    #[serde(default)]
    pub talents: Option<crate::talents::TalentTree>,
}

/// Base stats of one race for this class, without gear or talents.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct RaceData {
    #[serde(default)]
    pub racials: Racials,
    pub status: Status,
    #[serde(default)]
    pub source: String,
    #[serde(default)]
    pub note: String,
    /// Index 0 is level 1: strength, agility, stamina, intellect, spirit, base health, base mana.
    pub levels: Vec<[f64; 7]>,
}

/// Passive racial bonuses that change stats.
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(deny_unknown_fields, default)]
pub struct Racials {
    pub crit_percent: f64,
    pub hit_percent: f64,
    pub haste_percent: f64,
    pub spirit_percent: f64,
}

/// The school and kind of a damage source in results: `damage_school` is physical, holy,
/// fire, frost, shadow, nature or arcane; `damage_kind` is direct, dot, bleed, channel,
/// auto_attack, weapon_proc, item_proc, pet, totem, trap or other. Labels only: no rule reads them.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct SourceLabel {
    pub damage_school: String,
    pub damage_kind: String,
}

/// The white-damage attack that runs on its own timer (Auto Shot, melee swings).
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct AutoAttack {
    pub name: String,
    /// Game icon name, for display.
    #[serde(default)]
    pub icon: Option<String>,
    #[serde(default)]
    pub ranged: bool,
    /// Adds ammo damage per second times weapon speed.
    #[serde(default)]
    pub uses_ammo: bool,
    /// Swings a second weapon in the off hand (a second timer, extra miss on
    /// auto attacks, reduced damage).
    #[serde(default)]
    pub dual_wield: bool,
    /// What the damage is, for results by school and by kind (see `SourceLabel`).
    #[serde(default)]
    pub damage_school: Option<String>,
    #[serde(default)]
    pub damage_kind: Option<String>,
}

/// Shoot (Bow, Gun, Crossbow) or Throw for a melee class: an automatic ranged
/// attack on the ranged weapon's own timer, with ranged attack power from
/// the class values `shoot_rap_per_level`, `shoot_rap_per_agility` and
/// `shoot_rap_offset`.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Shoot {
    pub name: String,
    /// Game icon name, for display.
    #[serde(default)]
    pub icon: Option<String>,
    /// What the damage is, for results by school and by kind (see `SourceLabel`).
    #[serde(default)]
    pub damage_school: Option<String>,
    #[serde(default)]
    pub damage_kind: Option<String>,
}

/// An ability. Times are seconds; damage is before modifiers.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Ability {
    /// Usable from range (a spell, a shot). Unset: as the class's auto attack.
    #[serde(default)]
    pub ranged: Option<bool>,
    /// What the damage is, for results by school and by kind (see `SourceLabel`).
    #[serde(default)]
    pub damage_school: Option<String>,
    #[serde(default)]
    pub damage_kind: Option<String>,
    #[serde(default)]
    pub cast_time: f64,
    #[serde(default)]
    pub cooldown: f64,
    #[serde(default)]
    pub mana_cost: f64,
    /// Mana cost as a share of the character's base mana (Shifting Power, shapeshifting);
    /// replaces `mana_cost` when above 0.
    #[serde(default)]
    pub mana_cost_base_percent: f64,
    /// Energy spent when used (energy classes).
    #[serde(default)]
    pub energy_cost: f64,
    /// Rage spent when used (rage classes); an ability with `rage_damage` spends all rage.
    #[serde(default)]
    pub rage_cost: f64,
    /// Heroic Strike: used on the next main-hand swing instead of that swing, with the
    /// special-attack table; rage is spent only when the swing lands, and that swing
    /// gives rage like a white hit.
    #[serde(default)]
    pub next_swing: bool,
    /// Execute: damage per point of rage above the cost (all rage is spent).
    #[serde(default)]
    pub rage_damage: f64,
    /// Usable only while the target has at most this share of its health left, in
    /// percent. With no health model, the last such share of the fight's duration.
    #[serde(default)]
    pub below_health_percent: Option<f64>,
    /// Strikes with both weapons and each hand rolls its own attack table (Whirlwind).
    #[serde(default)]
    pub hands_roll_apart: bool,
    /// Combo points a hit awards (builders).
    #[serde(default)]
    pub combo_points: u32,
    /// Targets one use hits, the main target included (Multi-Shot: 3). Extra
    /// targets are only there while the fight has adds in reach.
    #[serde(default = "one")]
    pub max_targets: u32,
    /// Spends all combo points; needs `min_combo_points` of them (default 5).
    #[serde(default)]
    pub finisher: bool,
    /// Rage an ability without an attack gives on use (Bloodrage, Charge).
    #[serde(default)]
    pub rage_gain: f64,
    /// Stances the ability can be used in (`battle`, `berserker`, `defensive`); none means
    /// any. Out of the character's own stance, the simulation changes stance for the use
    /// and back, and the rage kept at each change is capped (Tactical Mastery).
    #[serde(default)]
    pub stances: Vec<String>,
    /// Usable only in a window opened by an event: `dodge` (the target dodged an attack,
    /// Overpower) or `avoided` (the character blocked, dodged or parried, Revenge).
    #[serde(default)]
    pub window: Option<String>,
    /// How long that window stays open, in seconds.
    #[serde(default)]
    pub window_seconds: f64,
    /// Usable only at the start of the fight, before combat begins (Charge).
    #[serde(default)]
    pub opener_only: bool,
    /// Needs a shield in the off hand (Shield Slam).
    #[serde(default)]
    pub requires_shield: bool,
    /// More weapon damage against some creature types (Spearing Strike).
    #[serde(default)]
    pub creature_bonus: Option<CreatureBonus>,
    /// Energy a landed hit gives back; with no attack to roll, energy it gives on use.
    #[serde(default)]
    pub energy_gain: f64,
    /// Mana it restores when used, with no attack to roll (a mana potion or rune, Life
    /// Tap). It is used only when the whole amount fits in the mana pool.
    #[serde(default)]
    pub mana_gain: f64,
    /// Usable only while this ability's damage over time is on the target (Conflagrate).
    #[serde(default)]
    pub requires_dot: Option<String>,
    /// A landed hit ends the damage over time it requires.
    #[serde(default)]
    pub consumes_dot: bool,
    /// Extra damage while the target carries a damage over time of this ability (Incinerate).
    #[serde(default)]
    pub bonus_vs_dot: Option<DotBonus>,
    /// A spell with a hit of its own that is not recast over its damage over time but waits
    /// for it to end (Immolate).
    #[serde(default)]
    pub waits_for_dot: bool,
    /// While channeling, these damage over time effects on the target tick twice as fast:
    /// the extra ticks land when the channel ends (Wrack).
    #[serde(default)]
    pub accelerates_dots: Vec<String>,
    /// Using it strengthens the next use of the listed abilities (Amplify Curse).
    #[serde(default)]
    pub amplify: Option<Amplify>,
    /// A summoned demon's spell, cast by itself back to back whenever it can, with no mana
    /// or global cooldown of the character. Only with the demon in `demon`.
    #[serde(default)]
    pub autocast: bool,
    /// The demon whose ability this is.
    #[serde(default)]
    pub demon: Option<String>,
    /// Strikes with the off-hand weapon, for the off hand's share of damage.
    #[serde(default)]
    pub off_hand: bool,
    /// Never misses or gets dodged; it can still crit.
    #[serde(default)]
    pub cannot_miss: bool,
    /// A spell (a shock) cast by a melee class: it rolls the spell hit table (the class
    /// values `spell_miss_percent_diff_*`, lowered by hit) and the spell crit multiplier
    /// (`spell_crit_damage_multiplier`), cannot be dodged, and starts no melee effects
    /// (Flurry, weapon procs).
    #[serde(default)]
    pub melee_spell: bool,
    /// Rolls the melee table but cannot be dodged (Overpower).
    #[serde(default)]
    pub cannot_dodge: bool,
    /// Usable only while the character is stealthed: at the start of a fight
    /// that begins in stealth (`starts_stealthed`), until the first ability or swing.
    #[serde(default)]
    pub requires_stealth: bool,
    /// Using it while stealthed keeps stealth (and out of combat): it does not
    /// touch the target (Premeditation, Slice and Dice, Cold Blood).
    #[serde(default)]
    pub keeps_stealth: bool,
    /// Needs a dagger in the main hand.
    #[serde(default)]
    pub requires_dagger: bool,
    /// A landed hit opens a window in which the next use of one of the named
    /// abilities does not need stealth (Ghostly Strike); that use closes it.
    #[serde(default)]
    pub ignores_stealth_for: Option<StealthWindow>,
    /// Using it makes the next use of one of these abilities a sure crit
    /// (Cold Blood); it spends nothing but is held back until a finisher is ready.
    #[serde(default)]
    pub next_crit_abilities: Vec<String>,
    /// Usable only with `min_combo_points` on the target, like a finisher, but spends none.
    #[serde(default)]
    pub needs_combo_points: bool,
    /// Strikes with both weapons (Mutilate): the main hand rolls the attack table and a
    /// landed main hand brings an off-hand strike that rolls its own crit. Needs an
    /// off-hand weapon, and a dagger in it too with `requires_dagger`.
    #[serde(default)]
    pub both_hands: bool,
    /// Extra damage in percent while the target carries a poison (a Deadly Poison stack).
    #[serde(default)]
    pub poisoned_damage_percent: f64,
    /// Puts the character back into stealth mid-fight (Vanish): swings stop and the
    /// stealth openers can be used again.
    #[serde(default)]
    pub enters_stealth: bool,
    /// Finishes the cooldowns of the class's other abilities (Preparation).
    #[serde(default)]
    pub resets_cooldowns: bool,
    /// A landed hit lowers the target's armor per combo point (Expose Armor).
    #[serde(default)]
    pub armor_debuff: Option<ArmorDebuff>,
    /// Its damage over time is a bleed: it ignores armor and a `target_debuff` raises it.
    #[serde(default)]
    pub bleed: bool,
    /// A landed hit puts this debuff on the target.
    #[serde(default)]
    pub target_debuff: Option<TargetDebuff>,
    /// Marks the target and pays back part of the damage dealt in the meantime.
    #[serde(default)]
    pub stored_damage: Option<StoredDamage>,
    /// Damage that grows with the combo points spent.
    #[serde(default)]
    pub combo_damage: Option<ComboDamage>,
    /// A finisher that turns all the energy left after its cost into this much damage
    /// per point (Ferocious Bite); a landed hit empties the pool.
    #[serde(default)]
    pub energy_conversion: f64,
    #[serde(default = "yes")]
    pub on_gcd: bool,
    /// Adds a weapon damage roll, ammo and attack power, like Auto Shot.
    #[serde(default)]
    pub weapon_damage: bool,
    /// Scales attack power with the normalized weapon speed, not the real one.
    #[serde(default)]
    pub normalized_speed: bool,
    /// Share of the weapon damage the ability deals, in percent (100 when not set).
    #[serde(default = "hundred")]
    pub weapon_percent: f64,
    /// `weapon_percent` with a dagger in the main hand, when it differs.
    #[serde(default)]
    pub dagger_weapon_percent: Option<f64>,
    /// A landed weapon-damage hit can start the character's weapon poison.
    #[serde(default)]
    pub procs_weapon_proc: bool,
    /// A landed hit can fire the weapon enchant and other on-hit procs (Crusader);
    /// missing means the same as `procs_weapon_proc`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub procs_enchants: Option<bool>,
    /// A weapon enchant or poison that fires on weapon hits; such an entry is
    /// always active and never cast, so the rotation skips it.
    #[serde(default)]
    pub weapon_proc: Option<WeaponProc>,
    #[serde(default)]
    pub flat_damage: f64,
    #[serde(default)]
    pub rap_coefficient: f64,
    /// A spell, not a weapon attack (Judgement, Consecration): it rolls the ranged table
    /// (miss and crit, no dodge), crits with spell crit chance and the spell crit
    /// multiplier, and its damage is Holy.
    #[serde(default)]
    pub spell: bool,
    /// With `spell`: rolls the melee table (it can be dodged, melee hit and crit chance)
    /// instead of the ranged one, and is a melee hit for weapon enchants, but starts no
    /// Seal (Judgement of Command, Forever hotfix 13 Nov 2026).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub melee_table: bool,
    /// Holy damage added to a hit as a range; it ignores armor. Holy Strike adds it to
    /// its weapon damage, a Judgement is only this.
    #[serde(default)]
    pub holy_damage: Option<[f64; 2]>,
    /// Share of the character's spell damage added to the Holy damage.
    #[serde(default)]
    pub spell_power_coefficient: f64,
    /// A Seal: only one is up at a time (casting one ends the other), and while it
    /// lasts `seal_hit` can fire on melee hits.
    #[serde(default)]
    pub seal: bool,
    /// The Holy damage a Seal adds to melee hits while it lasts; it counts as the Seal's
    /// own damage.
    #[serde(default)]
    pub seal_hit: Option<SealHit>,
    /// Usable only while this Seal (a rotation ability) is up: a Judgement of it.
    #[serde(default)]
    pub requires_seal: Option<String>,
    /// Abilities of the same group leave one thing standing (a shaman's Fire totem): none is
    /// used while another's damage over time runs.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dot_group: Option<String>,
    /// Used only while the damage over time of an ability of this group runs (Fire Nova).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub requires_dot_group: Option<String>,
    /// A landed hit makes the target take this much more Holy damage for
    /// `holy_damage_taken_seconds`, counted as spell damage of the caster (Judgement of the
    /// Crusader); melee hits refresh it.
    #[serde(default)]
    pub holy_damage_taken: f64,
    #[serde(default)]
    pub holy_damage_taken_seconds: f64,
    /// Hits only a boss of one of these creature types (Exorcism: Undead, Demon); a rotation
    /// with it needs the fight's `creature_type` to be one of them.
    #[serde(default)]
    pub requires_creature: Vec<String>,
    /// A ground effect (Consecration): while its damage over time runs the target stands
    /// in it, which Consecrated Ground reads.
    #[serde(default)]
    pub ground_effect: bool,
    /// A hunter's melee ability (Raptor Strike): used on a weaving trip in place of the
    /// white swing, with the special-attack table and the melee weapon, never from the
    /// rotation's shot order.
    #[serde(default)]
    pub weave: bool,
    /// Usable only while a talent chance has enabled it (Mongoose Bite after Expose Prey).
    #[serde(default)]
    pub needs_enable: bool,
    /// Extra run speed in percent for the way back after it is used (Strider Kick).
    #[serde(default)]
    pub weave_speed_percent: f64,
    /// A spell: its school (`fire`, `frost`, ...). A spell rolls the spell table (hit,
    /// then crit), deals `min_damage` to `max_damage` plus spell power times
    /// `sp_coefficient`, takes the target's magic damage debuffs and ignores armor.
    #[serde(default)]
    pub school: Option<String>,
    #[serde(default)]
    pub min_damage: f64,
    #[serde(default)]
    pub max_damage: f64,
    /// Share of spell power added to the hit, 1.0 = all of it.
    #[serde(default)]
    pub sp_coefficient: f64,
    /// Never cast: an effect the engine runs by itself (Ignite). It joins the
    /// abilities when its talent is taken and has its own result row.
    #[serde(default)]
    pub passive: bool,
    /// A landed hit may put a damage taken debuff of its school on the target (Improved Scorch).
    #[serde(default)]
    pub vulnerability: Option<Vulnerability>,
    /// Using it starts a streak of crit chance for one school (Combustion).
    #[serde(default)]
    pub crit_streak: Option<CritStreak>,
    /// Arms the next Nature spell with a cast time to be instant (Nature's Swiftness).
    #[serde(default)]
    pub next_nature_instant: bool,
    /// Finishing it gives mana as extra spirit regeneration (Evocation).
    #[serde(default)]
    pub regen_burst: Option<RegenBurst>,
    #[serde(default)]
    pub armor_applies: bool,
    #[serde(default)]
    pub can_crit: bool,
    /// Casting this stops Auto Shot (false in Forever).
    #[serde(default)]
    pub blocks_auto_shot: bool,
    #[serde(default)]
    pub resets_auto_shot: bool,
    /// Abilities with the same group name share one cooldown.
    #[serde(default)]
    pub cooldown_group: Option<String>,
    #[serde(default)]
    pub dot: Option<Dot>,
    #[serde(default)]
    pub buff: Option<Buff>,
    /// Usable only with at least one rank of this talent; without it the rotation skips it.
    #[serde(default)]
    pub talent: Option<String>,
    /// Higher ranks the character trains by level; the highest rank at or below the level wins.
    #[serde(default)]
    pub ranks: Vec<AbilityRank>,
    /// Game icon name, for display.
    #[serde(default)]
    pub icon: Option<String>,
    /// A channel: its `dot` is the channel (a tick per `tick_interval`, ticks that crit) and the
    /// caster is busy for its duration; the mana is paid and the hit rolled when it starts
    /// (Arcane Missiles).
    #[serde(default)]
    pub channel: bool,
    /// Each use adds a stack that raises the caster's spell power and this spell's cost (Arcane Blast).
    #[serde(default)]
    pub stacking: Option<SpellStacks>,
    /// Spell power added to the hit, in percent of the maximum mana (Arcane Wrath).
    #[serde(default)]
    pub max_mana_sp_percent: f64,
    /// Extra damage in percent of a hit against a Frozen target (Ice Lance: 300).
    #[serde(default)]
    pub frozen_damage_percent: f64,
    /// A Chill effect: it can freeze the target and grant Fingers of Frost (Frostbolt).
    #[serde(default)]
    pub chill: bool,
    /// Makes the next spell with a cast time instant (Presence of Mind).
    #[serde(default)]
    pub instant_next: bool,
    /// A second school it counts as (Frostfire Bolt is Fire and Frost).
    #[serde(default)]
    pub also_school: Option<String>,
    /// Uses up Winter's Chill stacks: damage in percent and spell power share per stack (Cone of Cold).
    #[serde(default)]
    pub winters_chill_percent: f64,
    #[serde(default)]
    pub winters_chill_sp: f64,
    /// The cooldown is the weapon's attack interval, haste included (the wand).
    #[serde(default)]
    pub cooldown_is_weapon_speed: bool,
    /// With `resets_cooldowns`: only the cooldowns of spells of this school (Cold Snap).
    #[serde(default)]
    pub reset_school: Option<String>,
}

/// Stacks of a self buff: each use adds one up to `max_stacks`, the first one starts the clock
/// and later ones do not renew it.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct SpellStacks {
    pub max_stacks: u32,
    pub duration: f64,
    /// Spell power per stack, in percent of the caster's intellect.
    pub intellect_percent_per_stack: f64,
    /// Mana cost of this spell per stack, in percent.
    pub cost_percent_per_stack: f64,
}

/// A debuff that raises the damage the target takes from the caster's spells of `school`,
/// per stack, until `duration` after the last application. The chance comes from talents.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Vulnerability {
    pub school: String,
    pub percent_per_stack: f64,
    pub max_stacks: u32,
    pub duration: f64,
    /// A side effect of a damage spell (Shadow Weaving): the spell is cast whatever the
    /// stacks, and the stacks come from every spell that carries this school's debuff.
    #[serde(default)]
    pub incidental: bool,
}

/// Each landed hit of a `school` spell adds `percent_per_hit` crit chance for that school,
/// until `crits` crits have landed.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct CritStreak {
    pub school: String,
    pub percent_per_hit: f64,
    pub crits: u32,
}

/// Spirit mana regeneration, always active and raised by `percent`, for `seconds` (the cast
/// time), paid when the cast ends.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct RegenBurst {
    pub seconds: f64,
    pub percent: f64,
}

/// Extra share of the weapon damage against bosses of these creature types.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct CreatureBonus {
    pub creatures: Vec<String>,
    pub weapon_percent: f64,
}

/// Extra damage in percent while the target carries a damage over time.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct DotBonus {
    pub ability: String,
    pub percent: f64,
}

/// A buff that the next use of the listed abilities within `seconds` consumes, raising
/// their damage by `percent`.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Amplify {
    pub abilities: Vec<String>,
    pub percent: f64,
    pub seconds: f64,
}

/// A time window in which stealth abilities can be used without stealth.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct StealthWindow {
    pub abilities: Vec<String>,
    pub seconds: f64,
}

/// An armor reduction a finisher puts on the target, per combo point spent.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ArmorDebuff {
    pub armor_per_point: f64,
    pub duration: f64,
    /// Raid debuffs of this `exclusive` group (Sunder Armor's `major_armor`) do not
    /// stack with it: the larger reduction counts.
    #[serde(default)]
    pub exclusive: Option<String>,
}

/// A trained rank of an ability: from `level` on, its values replace the base ones.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct AbilityRank {
    pub level: u32,
    /// The rank's number in the spellbook, for display.
    #[serde(default)]
    pub rank: Option<u32>,
    /// Replaces the ability's mana cost.
    #[serde(default)]
    pub mana_cost: Option<f64>,
    /// Replaces the ability's cast time.
    #[serde(default)]
    pub cast_time: Option<f64>,
    /// Replaces the mana the ability restores (Life Tap).
    #[serde(default)]
    pub mana_gain: Option<f64>,
    /// Replaces the damage over time's share of spell power over its whole duration.
    #[serde(default)]
    pub dot_sp_total_coefficient: Option<f64>,
    /// Replaces the damage over time's duration.
    #[serde(default)]
    pub dot_duration: Option<f64>,
    #[serde(default)]
    pub flat_damage: f64,
    /// Replaces the ability's combo damage.
    #[serde(default)]
    pub combo_damage: Option<ComboDamage>,
    /// Replaces the ability's buff haste.
    #[serde(default)]
    pub haste_percent: Option<f64>,
    /// Replaces the weapon proc's (or the Seal's hit) damage range.
    #[serde(default)]
    pub proc_damage: Option<[f64; 2]>,
    /// Replaces the weapon proc's extra attack power per extra attack.
    #[serde(default)]
    pub proc_attack_power: Option<f64>,
    /// Replaces the attack power an imbue gives while it is on (Rockbiter Weapon).
    #[serde(default)]
    pub imbue_attack_power: Option<f64>,
    /// Replaces the ability's Holy damage range.
    #[serde(default)]
    pub holy_damage: Option<[f64; 2]>,
    /// Replaces the share of weapon damage the ability deals, in percent (Holy Strike).
    #[serde(default)]
    pub weapon_percent: Option<f64>,
    /// Replaces the Holy damage the target takes (Judgement of the Crusader).
    #[serde(default)]
    pub holy_damage_taken: Option<f64>,
    /// Replaces the buff's attack power (Seal of the Crusader).
    #[serde(default)]
    pub rap_bonus: Option<f64>,
    /// Replaces the energy a hit gives back.
    #[serde(default)]
    pub energy_gain: Option<f64>,
    /// Replaces the damage per extra point of rage.
    #[serde(default)]
    pub rage_damage: Option<f64>,
    /// Replaces the rage an ability gives on use.
    #[serde(default)]
    pub rage_gain: Option<f64>,
    /// Replaces the damage per point of spare energy.
    #[serde(default)]
    pub energy_conversion: Option<f64>,
    /// Replaces the damage over time's total damage.
    #[serde(default)]
    pub dot_total_damage: Option<f64>,
    /// Replaces the damage over time's table by combo points.
    #[serde(default)]
    pub dot_by_points: Option<Vec<DotPoints>>,
    /// Replaces the stored-damage cap: `[one point, per extra point]`.
    #[serde(default)]
    pub stored_cap: Option<[f64; 2]>,
    /// Replaces the armor debuff's reduction per combo point.
    #[serde(default)]
    pub armor_per_point: Option<f64>,
    /// Replace a spell's damage range and spell power share.
    #[serde(default)]
    pub min_damage: Option<f64>,
    #[serde(default)]
    pub max_damage: Option<f64>,
    #[serde(default)]
    pub sp_coefficient: Option<f64>,
}

/// A debuff a hit puts on the target.
#[derive(Debug, Clone, Copy, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct TargetDebuff {
    pub duration: f64,
    /// Extra damage in percent the target takes from the caster's bleeds.
    #[serde(default)]
    pub bleed_damage_percent: f64,
}

/// A finisher that stores part of the damage dealt over `duration` seconds and
/// deals it when the time is up, up to a cap.
#[derive(Debug, Clone, Copy, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct StoredDamage {
    pub duration: f64,
    /// Share stored per combo point spent, in percent.
    pub percent_per_point: f64,
    /// Multiplier on the share stored from damage over time.
    pub dot_multiplier: f64,
    /// Cap with one combo point, and added per extra point.
    pub cap_one_point: f64,
    pub cap_per_extra_point: f64,
    /// Attack power added to the cap per combo point spent.
    pub cap_ap_per_point: f64,
    /// The cap grows by the character's crit chance (cap x (1 + crit)).
    #[serde(default)]
    pub cap_crit_scaling: bool,
}

/// Damage over time at one combo point count.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct DotPoints {
    pub total_damage: f64,
    pub duration: f64,
    /// Attack power added per tick, as a share of attack power.
    #[serde(default)]
    pub rap_per_tick: f64,
}

/// Finisher damage: a range for one combo point that grows by `per_point` for
/// each further point, plus attack power per point spent.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ComboDamage {
    pub min_one_point: f64,
    pub max_one_point: f64,
    pub per_extra_point: f64,
    #[serde(default)]
    pub ap_per_point: f64,
}

impl ComboDamage {
    /// Damage range with `points` combo points (at least 1), without attack power.
    pub fn range(&self, points: u32) -> (f64, f64) {
        let extra = self.per_extra_point * points.saturating_sub(1) as f64;
        (self.min_one_point + extra, self.max_one_point + extra)
    }
}

/// Holy damage a Seal adds to a landed melee hit (a white swing, or an ability that can
/// trigger weapon procs), while the Seal lasts.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct SealHit {
    /// Chance per hit in percent, or `procs_per_minute` times the weapon's speed / 60.
    #[serde(default)]
    pub chance_percent: f64,
    #[serde(default)]
    pub procs_per_minute: Option<f64>,
    #[serde(default)]
    pub min_damage: f64,
    #[serde(default)]
    pub max_damage: f64,
    /// The damage is `min_damage` at the first weapon speed and `max_damage` at the
    /// second, linear between ("slower weapons cause more Holy damage": Seal of
    /// Righteousness), instead of a random roll in the range.
    #[serde(default)]
    pub speed_range: Option<[f64; 2]>,
    /// Adds this share of the weapon's normal damage (with attack power), in percent
    /// (Seal of Command).
    #[serde(default)]
    pub weapon_percent: f64,
    /// Adds this share of the character's spell damage.
    #[serde(default)]
    pub spell_power_coefficient: f64,
}

/// A poison or enchant that fires on weapon hits, dealing a nature damage range
/// that ignores armor.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct WeaponProc {
    pub chance_percent: f64,
    #[serde(default)]
    pub min_damage: f64,
    #[serde(default)]
    pub max_damage: f64,
    /// Least chance in percent that the target resists it; the character's special-attack
    /// miss chance (lowered by hit) counts too when it is higher.
    #[serde(default)]
    pub resist_percent: f64,
    /// Crit damage multiplier of the proc.
    pub crit_multiplier: f64,
    /// Attack power added to the damage as a share of attack power (Instant Poison).
    #[serde(default)]
    pub ap_coefficient: f64,
    /// A poison that stacks a damage over time instead of hitting (Deadly Poison).
    #[serde(default)]
    pub stack_dot: Option<StackDot>,
    /// An imbue that gives main-hand attacks instead of damage (Windfury Weapon): each
    /// one rolls like an ability with `extra_attack_power` more attack power, it is not
    /// resisted, and extra attacks cannot trigger it.
    #[serde(default)]
    pub extra_attacks: u32,
    #[serde(default)]
    pub extra_attack_power: f64,
    /// An imbue that adds attack power while it is on a weapon (Rockbiter Weapon).
    #[serde(default)]
    pub attack_power: f64,
    /// Procs per minute instead of `chance_percent` (Frostbrand Weapon): the chance per
    /// hit is this times the hitting weapon's speed / 60.
    #[serde(default)]
    pub procs_per_minute: Option<f64>,
    /// Damage depends on the hitting weapon's speed: `min_damage` at `speed_low` rising to
    /// `max_damage` at `speed_high` (Flametongue Weapon); never resisted.
    #[serde(default)]
    pub speed_scaled: Option<[f64; 2]>,
}

/// A damage over time that each application stacks and refreshes; the ticks
/// keep their rhythm through refreshes and one last tick lands when it expires.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct StackDot {
    /// Damage of one stack over `duration`.
    pub total_damage: f64,
    pub duration: f64,
    pub tick_interval: f64,
    pub max_stacks: u32,
    /// Attack power added to each tick of one stack, as a share of attack power.
    #[serde(default)]
    pub ap_per_tick: f64,
}

/// A chance on a landed weapon hit, from an item or a buff: damage that
/// ignores armor (Darkmoon Card: Maelstrom) or an extra main-hand attack with
/// bonus attack power (Windfury Totem).
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct OnHitProc {
    /// Name of the damage source in results.
    pub name: String,
    /// What the damage is, for results by school and by kind (see `SourceLabel`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub damage_school: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub damage_kind: Option<String>,
    #[serde(default)]
    pub chance_percent: f64,
    /// Procs per minute instead of a fixed chance: the chance per hit is this
    /// times the hitting weapon's speed / 60 (Classic enchants and set bonuses).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub procs_per_minute: Option<f64>,
    #[serde(default)]
    pub min_damage: f64,
    #[serde(default)]
    pub max_damage: f64,
    #[serde(default = "one_and_a_half")]
    pub crit_multiplier: f64,
    /// An extra main-hand attack with this much bonus attack power instead of damage.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub extra_attack_power: Option<f64>,
    /// Only hits with the main hand can trigger it.
    #[serde(default)]
    pub main_hand_only: bool,
    /// Only hits with the off hand can trigger it (an enchant on the off-hand weapon).
    #[serde(default, skip_serializing_if = "is_false")]
    pub off_hand_only: bool,
    /// Only a hunter's Auto Shot triggers it (Deadly Aspects), no swing or ability.
    #[serde(default, skip_serializing_if = "is_false")]
    pub auto_shot: bool,
    /// Only ranged attacks can trigger it (a proc on the ranged weapon): a melee
    /// class's Shoot, a ranged class's Auto Shot.
    #[serde(default, skip_serializing_if = "is_false")]
    pub ranged_only: bool,
    /// Only white swings trigger it, not abilities.
    #[serde(default, skip_serializing_if = "is_false")]
    pub swings_only: bool,
    /// Strength for `duration` seconds instead of damage (Crusader's Holy Strength);
    /// a new proc refreshes it.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub strength: f64,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub duration: f64,
    /// Energy restored instead of damage.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub energy: f64,
    /// The Classic default chance instead of a fixed one: 1.8 x the hitting
    /// weapon's speed in percent in the main hand, 1.6 x in the off hand.
    #[serde(default, skip_serializing_if = "is_false")]
    pub normalized: bool,
    /// Damage school; physical damage is reduced by armor. None means magic.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub school: Option<String>,
    /// Damage over time: the total over `dot_seconds`; a new proc replaces it.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub dot_damage: f64,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub dot_seconds: f64,
    /// Extra main-hand attacks (Hand of Justice, Thrash Blade); they cannot trigger more.
    #[serde(default, skip_serializing_if = "is_zero_u32")]
    pub extra_attacks: u32,
    /// Attack power and attack speed for `duration` seconds.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub attack_power: f64,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub haste_percent: f64,
    /// More attack power while the boss is this creature type (Quel'Serrar against dragonkin).
    /// Without `creature_attack_power`, the proc fires only against this creature type.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub creature: Option<String>,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub creature_attack_power: f64,
    pub status: Status,
    pub source: String,
}

fn one_and_a_half() -> f64 {
    1.5
}

fn is_false(b: &bool) -> bool {
    !*b
}

fn is_zero(x: &f64) -> bool {
    *x == 0.0
}

fn is_zero_u32(x: &u32) -> bool {
    *x == 0
}

impl Ability {
    fn rank_at(&self, level: u32) -> Option<&AbilityRank> {
        self.ranks
            .iter()
            .filter(|r| r.level <= level)
            .max_by_key(|r| r.level)
    }

    /// Whether a rank is learned at `level` (a chosen rank must be one).
    pub fn has_rank(&self, level: u32) -> bool {
        self.ranks.iter().any(|r| r.level == level)
    }

    /// Bonus damage at `level`: the highest trained rank, else the base value.
    pub fn flat_damage_at(&self, level: u32) -> f64 {
        self.rank_at(level)
            .map_or(self.flat_damage, |r| r.flat_damage)
    }

    /// Whether a character of `level` has a rank of it; a talent teaches its first rank.
    pub fn learned_at(&self, level: u32) -> bool {
        self.talent.is_some()
            || self.ranks.is_empty()
            || self.ranks.iter().any(|r| r.level <= level)
    }

    /// This ability with the values of its highest trained rank at `level`.
    pub fn at_level(&self, level: u32) -> Ability {
        self.at_rank(level, None)
    }

    /// This ability at a chosen rank, given by the level it is learned at (a lower
    /// rank to save mana); `None` or a rank above `level` gives the highest trained one.
    pub fn at_rank(&self, level: u32, chosen: Option<u32>) -> Ability {
        let level = chosen.map_or(level, |r| r.min(level));
        let mut a = self.clone();
        a.flat_damage = self.flat_damage_at(level);
        if let Some(r) = self.rank_at(level) {
            if let Some(m) = r.mana_cost {
                a.mana_cost = m;
            }
            if let Some(g) = r.mana_gain {
                a.mana_gain = g;
            }
            if let Some(c) = r.cast_time {
                a.cast_time = c;
            }
            if r.combo_damage.is_some() {
                a.combo_damage = r.combo_damage;
            }
            if let Some(g) = r.energy_gain {
                a.energy_gain = g;
            }
            if let Some(d) = r.rage_damage {
                a.rage_damage = d;
            }
            if let Some(g) = r.rage_gain {
                a.rage_gain = g;
            }
            if let Some(c) = r.energy_conversion {
                a.energy_conversion = c;
            }
            if let Some(x) = r.min_damage {
                a.min_damage = x;
            }
            if let Some(x) = r.max_damage {
                a.max_damage = x;
            }
            if let Some(x) = r.sp_coefficient {
                a.sp_coefficient = x;
            }
            if let Some(d) = a.dot.as_mut() {
                if let Some(t) = r.dot_total_damage {
                    d.total_damage = t;
                }
                if let Some(c) = r.dot_sp_total_coefficient {
                    d.sp_total_coefficient = c;
                }
                if let Some(x) = r.dot_duration {
                    d.duration = x;
                }
                if let Some(v) = &r.dot_by_points {
                    d.by_points = v.clone();
                }
            }
            if let (Some([one, extra]), Some(sd)) = (r.stored_cap, a.stored_damage.as_mut()) {
                sd.cap_one_point = one;
                sd.cap_per_extra_point = extra;
            }
            if let (Some(p), Some(d)) = (r.armor_per_point, a.armor_debuff.as_mut()) {
                d.armor_per_point = p;
            }
            if let (Some(h), Some(b)) = (r.haste_percent, a.buff.as_mut()) {
                b.haste_percent = h;
            }
            if let (Some(t), Some(sd)) = (
                r.dot_total_damage,
                a.weapon_proc.as_mut().and_then(|p| p.stack_dot.as_mut()),
            ) {
                sd.total_damage = t;
            }
            if let (Some([lo, hi]), Some(p)) = (r.proc_damage, a.weapon_proc.as_mut()) {
                p.min_damage = lo;
                p.max_damage = hi;
            }
            if let (Some(ap), Some(p)) = (r.proc_attack_power, a.weapon_proc.as_mut()) {
                p.extra_attack_power = ap;
            }
            if let (Some(ap), Some(p)) = (r.imbue_attack_power, a.weapon_proc.as_mut()) {
                p.attack_power = ap;
            }
            if let (Some([lo, hi]), Some(p)) = (r.proc_damage, a.seal_hit.as_mut()) {
                p.min_damage = lo;
                p.max_damage = hi;
            }
            if r.holy_damage.is_some() {
                a.holy_damage = r.holy_damage;
            }
            if let Some(w) = r.weapon_percent {
                a.weapon_percent = w;
            }
            if let Some(h) = r.holy_damage_taken {
                a.holy_damage_taken = h;
            }
            if let (Some(x), Some(b)) = (r.rap_bonus, a.buff.as_mut()) {
                b.rap_bonus = x;
            }
        }
        a
    }
}

fn yes() -> bool {
    true
}

fn hundred() -> f64 {
    100.0
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Dot {
    pub total_damage: f64,
    pub duration: f64,
    pub tick_interval: f64,
    /// Share of ranged attack power added over the whole duration.
    #[serde(default)]
    pub rap_total_coefficient: f64,
    /// Share of spell power added over the whole duration.
    #[serde(default)]
    pub sp_total_coefficient: f64,
    /// Most stacks a repeated application builds (Ignite); each adds its own damage.
    #[serde(default)]
    pub max_stacks: u32,
    /// Each use adds a stack (up to `max_stacks`) to the same damage over time, which
    /// multiplies its ticks and refreshes its duration; the use's direct hit deals its
    /// damage once per stack already on the target (Lacerate).
    #[serde(default)]
    pub stacking: bool,
    #[serde(default)]
    pub can_crit: bool,
    /// Total damage, duration and attack power per tick by combo points spent
    /// (index 0 is one point); replaces `total_damage` and `duration` for finishers.
    #[serde(default)]
    pub by_points: Vec<DotPoints>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Buff {
    pub duration: f64,
    #[serde(default)]
    pub haste_percent: f64,
    #[serde(default)]
    pub rap_bonus: f64,
    /// Seconds added per combo point spent (finishers).
    #[serde(default)]
    pub duration_per_combo_point: f64,
    /// Energy regeneration rate while it lasts, in percent (Adrenaline Rush: 100).
    #[serde(default)]
    pub energy_regen_percent: f64,
    /// All damage dealt, in percent, while it lasts (Death Wish).
    #[serde(default)]
    pub damage_percent: f64,
    /// Damage of white swings and weapon strikes (not spells), in percent, while it lasts
    /// (Seal of the Crusader: less damage with each attack).
    #[serde(default)]
    pub physical_damage_percent: f64,
    /// Melee swings and weapon attacks strike one more target in reach (Blade Flurry).
    #[serde(default)]
    pub cleave: bool,
    /// Cast time of the abilities in `cast_less_for` is this many seconds shorter while it lasts
    /// (Lightning Mastery).
    #[serde(default)]
    pub cast_less: f64,
    #[serde(default)]
    pub cast_less_for: Vec<String>,
    /// These abilities have no cooldown while it lasts (Lightning Mastery: Chain Lightning).
    #[serde(default)]
    pub no_cooldown_for: Vec<String>,
    /// The next cast of one of these is instant, and ends the buff (Nature's Swiftness).
    #[serde(default)]
    pub instant_for: Vec<String>,
    /// A critical spell restores this share of maximum mana, expending one of `charges`
    /// (Water Shield; the hits it also answers to are not simulated).
    #[serde(default)]
    pub mana_on_spell_crit_percent: f64,
    #[serde(default)]
    pub charges: u32,
    /// Damage the hunter's pet deals more while it lasts, in percent (Bestial Wrath: 50).
    #[serde(default)]
    pub pet_damage_percent: f64,
    /// Spell mana cost while it lasts, in percent (Arcane Power).
    #[serde(default)]
    pub mana_cost_percent: f64,
    /// Ends with the next spell the character casts (Inner Focus).
    #[serde(default)]
    pub next_spell: bool,
    /// Crit chance in points the next spell gets, if it has a direct hit (Inner Focus).
    #[serde(default)]
    pub next_spell_crit_percent: f64,
    /// Share of spirit regeneration that continues while casting (Mage Armor), in percent.
    #[serde(default)]
    pub regen_while_casting_percent: f64,
    /// Limits `damage_percent` to spells of this school (Ice Barrier: Frost).
    #[serde(default)]
    pub school: Option<String>,
}

impl Ability {
    /// Whether the ability counts as a spell of `school` (Frostfire Bolt is two).
    pub fn in_school(&self, school: &str) -> bool {
        self.school.as_deref() == Some(school) || self.also_school.as_deref() == Some(school)
    }

    /// Rolls the attack table though it deals no damage (Expose Armor).
    pub fn rolls_attack(&self) -> bool {
        self.deals_direct_damage()
            || self.dot.is_some()
            || self.armor_debuff.is_some()
            || self.holy_damage_taken > 0.0
    }

    /// Elemental Focus starts and uses on damage spells with a direct hit: the dot-only
    /// Searing and Magma Totems neither start nor use it.
    pub fn uses_clearcast(&self) -> bool {
        self.melee_spell && self.deals_direct_damage()
    }

    pub fn deals_direct_damage(&self) -> bool {
        self.weapon_damage
            || self.flat_damage > 0.0
            || self.rap_coefficient > 0.0
            || self.holy_damage.is_some()
            || self.max_damage > 0.0
            || self.combo_damage.is_some()
    }
}

impl ClassData {
    /// Whether a druid can use `a` in the form it stays in: spells with a mana cost need
    /// Moonkin Form (Forever lists the few that Cat and Bear Form may cast, and no damage
    /// spell of ours is among them). Energy and rage keep the other abilities to their form.
    /// Always true for other classes.
    pub fn fits_form(&self, c: &crate::stats::Character, a: &Ability) -> bool {
        self.class != "druid" || a.mana_cost == 0.0 || c.form.as_deref() == Some("moonkin")
    }

    /// Whether the class has spell abilities that scale with spell damage and spell crit
    /// (a paladin's Judgement): gear and buffs then fill `gear_spell_power` and
    /// `gear_spell_crit_percent`.
    pub fn reads_spell_damage(&self) -> bool {
        self.abilities
            .values()
            .any(|a| a.value.spell || a.value.seal || a.value.melee_spell)
    }

    /// The poisons on [main hand, off hand]: `weapon_poisons`, or for older files the
    /// weapon procs in the rotation: the first on the main hand, the second (else the
    /// first) on the off hand.
    pub fn coatings(&self, c: &crate::stats::Character) -> [Option<String>; 2] {
        if c.weapon_poisons.iter().any(Option::is_some) {
            return c.weapon_poisons.clone();
        }
        let p: Vec<&String> = c
            .rotation
            .iter()
            .filter(|id| self.is_weapon_proc(id))
            .collect();
        [
            p.first().map(|s| s.to_string()),
            p.get(1).or(p.first()).map(|s| s.to_string()),
        ]
    }

    /// Whether `id` is a poison or other coating of the weapons, not a rotation ability.
    pub fn is_weapon_proc(&self, id: &str) -> bool {
        self.abilities
            .get(id)
            .is_some_and(|a| a.value.weapon_proc.is_some())
    }

    pub fn from_json(text: &str) -> Result<Self, String> {
        serde_json::from_str(text).map_err(|e| format!("invalid class data: {e}"))
    }

    /// Attaches the class's talent trees (`talents.json`).
    pub fn with_talents_json(mut self, text: &str) -> Result<Self, String> {
        self.talents =
            Some(serde_json::from_str(text).map_err(|e| format!("invalid talent data: {e}"))?);
        Ok(self)
    }

    /// Reads a named value and records it in `used` unless it is verified.
    pub fn value(&self, used: &mut Usage, name: &str) -> Result<f64, String> {
        let tagged = self
            .values
            .get(name)
            .ok_or_else(|| format!("{} data is missing the value `{name}`", self.class))?;
        Ok(*used.read(name, tagged))
    }
}

/// One non-verified value a result depends on.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Gap {
    pub name: String,
    pub status: Status,
    pub source: String,
}

/// Reads tagged values and remembers which non-verified ones a result used.
#[derive(Debug, Default)]
pub struct Usage {
    gaps: Vec<Gap>,
}

impl Usage {
    pub fn read<'a, T>(&mut self, name: &str, tagged: &'a Tagged<T>) -> &'a T {
        if tagged.status != Status::Verified && !self.gaps.iter().any(|g| g.name == name) {
            self.gaps.push(Gap {
                name: name.to_string(),
                status: tagged.status,
                source: tagged.source.clone(),
            });
        }
        &tagged.value
    }

    /// Records a non-verified fact that is not a single tagged value, such as a race's base stats.
    pub fn note(&mut self, name: &str, status: Status, source: &str) {
        if status != Status::Verified && !self.gaps.iter().any(|g| g.name == name) {
            self.gaps.push(Gap {
                name: name.to_string(),
                status,
                source: source.to_string(),
            });
        }
    }

    pub fn add(&mut self, gaps: &[Gap]) {
        for g in gaps {
            if !self.gaps.iter().any(|x| x.name == g.name) {
                self.gaps.push(g.clone());
            }
        }
    }

    pub fn into_gaps(self) -> Vec<Gap> {
        self.gaps
    }
}

fn one() -> u32 {
    1
}
