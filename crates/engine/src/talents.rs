//! Talent trees: checking a build and summing its effects, the same for every class.
//!
//! The tree and each talent's effects live in `data/<class>/talents.json`.
//! Effects are numbers per rank; the class rules and the simulation read the
//! totals from `TalentBonuses`.

use crate::data::{ClassData, Status, Tagged, Usage};
use crate::stats::Character;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// A class's talent trees, as `scripts/import_talents.py` writes them.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct TalentTree {
    pub source: String,
    pub build: String,
    #[serde(default)]
    pub note: String,
    pub talents: Vec<Talent>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Talent {
    pub id: String,
    pub name: String,
    pub tree: String,
    pub tier: u32,
    pub col: u32,
    /// Id of the talent this one needs.
    #[serde(default)]
    pub requires: Option<String>,
    /// Game icon file name, e.g. `ability_mount_whitedirewolf`; the web app shows it.
    #[serde(default)]
    pub icon: Option<String>,
    pub max_rank: u32,
    /// Tooltip per rank, keyed "1", "2", ...
    #[serde(default)]
    pub rank_texts: BTreeMap<String, String>,
    pub status: Status,
    #[serde(default)]
    pub evidence: String,
    /// What the talent changes in the simulation; none means no effect.
    #[serde(default)]
    pub effects: Option<Tagged<Vec<Effect>>>,
    /// Why a talent has no effect in the simulation.
    #[serde(default)]
    pub sim_note: Option<String>,
}

/// One change a talent makes, growing with its rank.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Effect {
    pub kind: EffectKind,
    /// Amount per rank (rank 3 gives 3x); or `by_rank` when not linear.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub per_rank: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub by_rank: Option<Vec<f64>>,
    /// Damage sources (auto attack or ability names) it applies to; none means all.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub abilities: Option<Vec<String>>,
    /// Applies only with a main-hand weapon of one of these kinds (`dagger`,
    /// `sword`, `fist_weapon`, ...); none means any weapon.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub main_hand: Option<Vec<String>>,
    /// Applies only against a boss of one of these creature types (case does not
    /// matter); none means any type. A boss with no creature type set counts as a match.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub creatures: Option<Vec<String>>,
    /// Applies only while the main hand holds a two-handed weapon.
    #[serde(default, skip_serializing_if = "is_false")]
    pub requires_two_handed: bool,
    /// A second number the effect needs, such as the energy a chance restores.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub magnitude: Option<f64>,
    /// Seconds between ticks of `bleed_on_crit_weapon_percent`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tick_seconds: Option<f64>,
    /// With `combo_point_chance_percent`: the next finisher costs this much less energy
    /// when the chance adds its points (Boot Knife).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next_finisher_discount: Option<f64>,
    /// Applies only while the hunter has a pet (Focused Fire).
    #[serde(default, skip_serializing_if = "is_false")]
    pub needs_pet: bool,
    /// How many stacks an effect holds (Vengeance, Unsealed Wrath).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_stacks: Option<u32>,
    /// Applies only while the warlock has one of these demons summoned (Master Demonologist).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub needs_demon: Option<Vec<String>>,
    /// Applies only while the warlock has sacrificed one of these demons (Demonic Sacrifice).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sacrificed_demon: Option<Vec<String>>,
    /// Applies only while the druid is in this form (`moonkin`, `cat`, `bear`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub form: Option<String>,
    /// With `cast_charges_granted`: the most charges stored.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_charges: Option<u32>,
    /// A chance in percent the effect needs besides its amount (Enrage: 30).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chance_percent: Option<f64>,
    /// The damage over time (an ability id) the target must carry (Bloodthrill: Rend).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target_dot: Option<String>,
    /// Applies only while a shield is equipped (Bastion).
    #[serde(default, skip_serializing_if = "is_false")]
    pub needs_shield: bool,
    /// Abilities whose damage over time must be running on the target (`damage_percent_while_dot`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dots: Option<Vec<String>>,
    /// Makes the effect temporary: it starts when an ability hits or crits.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub trigger: Option<Trigger>,
    /// The spell state a status effect is about (`clearcast`, `frozen`, ...).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub status: Option<String>,
    /// How long that state lasts, in seconds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub seconds: Option<f64>,
}

/// When a temporary effect starts and how long it lasts.
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Trigger {
    pub on: TriggerEvent,
    /// Abilities whose hits or crits start it.
    pub abilities: Vec<String>,
    pub seconds: f64,
    /// Starts only while the target has at most this share of its health left, in percent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub below_health_percent: Option<f64>,
    /// Chance per rank in percent that a hit or crit starts it; none means always.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chance_percent_per_rank: Option<f64>,
    /// The first use of a covered ability that hits ends it (Stormstrike's debuff).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub single_use: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum TriggerEvent {
    /// Any hit or crit, including applying a damage over time.
    Hit,
    Crit,
    /// A kill: a window in the fight ends with an add or the boss dying. The chance scales the
    /// effect (an expected value), not a roll.
    Kill,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum EffectKind {
    /// Damage dealt, in percent; separate talents multiply.
    DamagePercent,
    /// Crit chance in percent points, suppressed like crit from gear.
    CritPercent,
    /// Hit chance in percent points, suppressed like hit from gear.
    HitPercent,
    /// Total agility, in percent.
    AgilityPercent,
    /// Flat attack power.
    AttackPower,
    /// Attack power per point of intellect.
    AttackPowerPerIntellect,
    /// Attack power per character level (Predatory Strikes).
    AttackPowerPerLevel,
    /// Spell damage per point of intellect (Champion of the Light: 0.12 per rank).
    SpellDamagePerIntellect,
    /// Damage in percent per stack of a buff a non-periodic crit adds (`max_stacks`, `seconds`):
    /// Vengeance.
    DamagePerStackOnCritPercent,
    /// A melee hit stores a copy of the active Seal (`max_stacks`, `seconds`): Unsealed Wrath.
    StoredSealStacks,
    /// Chance in percent that a Judgement returns mana (Sanctified Judgement).
    JudgementManaChancePercent,
    /// Share in percent of the judged Seal's mana cost a Judgement returns.
    JudgementManaReturnPercent,
    /// Holy spell damage in percent while the target stands in Consecration.
    GroundSpellDamagePercent,
    /// Total strength, in percent (Heart of the Wild in Cat Form).
    StrengthPercent,
    /// Damage of direct hits against a target that bleeds from the character's own
    /// damage over time, in percent (Rend and Tear).
    BleedingDamagePercent,
    /// Crit damage bonus, in percent of the bonus (2x with +30% becomes 2.3x).
    CritDamagePercent,
    /// Mana cost, in percent (negative is cheaper).
    ManaCostPercent,
    /// Cooldown, in seconds (negative is shorter).
    CooldownSeconds,
    /// Cooldown, in percent (negative is shorter): Purifying Power.
    CooldownPercent,
    /// Share of spirit mana regeneration that continues within five
    /// seconds of spending mana, in percent; shares add up to a cap.
    RegenWhileCastingPercent,
    /// Damage of the off-hand weapon, in percent of its (halved) damage.
    OffHandDamagePercent,
    /// Energy cost, in points (negative is cheaper).
    EnergyCost,
    /// Maximum energy, in points.
    MaxEnergy,
    /// Duration of an ability's buff or damage over time, in percent.
    DurationPercent,
    /// Share of the target's armor attacks ignore, in percent.
    ArmorIgnorePercent,
    /// Energy a hit of an ability gives back, in points.
    EnergyGain,
    /// Rage an ability without an attack gives on use, in points.
    RageGain,
    /// Duration of an ability's damage over time or buff, in seconds.
    DurationSeconds,
    /// Damage of the character's weapon poisons, in percent; with a trigger, for a while.
    PoisonDamagePercent,
    /// Chance to apply poisons, in percentage points; with a trigger, for a while.
    PoisonChancePercent,
    /// Energy cost of the first ability out of combat at full energy, in points
    /// (more is cheaper): adds to the class's own opener discount.
    OpenerEnergyDiscount,
    /// Chance to be dodged, in percentage points (negative is less).
    DodgePercent,
    /// Chance in percent that a critical hit of a combo-point ability adds one more combo point.
    ComboPointOnCritPercent,
    /// Chance in percent that a landed hit of the listed abilities adds `magnitude`
    /// combo points (1 when not set), and maybe a finisher discount (`next_finisher_discount`).
    ComboPointChancePercent,
    /// Chance in percent that a finisher adds a combo point to the target after it.
    FinisherComboPointPercent,
    /// Chance in percent per combo point spent that a finisher restores
    /// `magnitude` energy.
    FinisherEnergyPercentPerPoint,
    /// Chance in percent that a landed melee hit gives an extra main-hand attack.
    ExtraAttackPercent,
    /// Combo points a finisher gives back when it spends at least `magnitude`
    /// of them (5 when not set): Improved Expose Armor.
    ComboRefund,
    /// Rage cost, in points (negative is cheaper).
    RageCost,
    /// Chance to hit with the off hand, in percentage points.
    OffHandHitPercent,
    /// Rage the off hand's attacks generate, in percent more.
    OffHandRagePercent,
    /// Chance in percent that a landed weapon hit generates `magnitude` more rage (1 when not set).
    RageOnHitChancePercent,
    /// Chance in percent that a crit generates `magnitude` more rage (Blood Frenzy in Bear Form).
    RageOnCritChancePercent,
    /// Rage per rank generated every `magnitude` seconds in combat (Anger Management).
    RagePerInterval,
    /// Melee attack speed in percent for the next `magnitude` swings after a melee crit (Flurry).
    SwingHasteOnCritPercent,
    /// A crit makes the target bleed for this share of the main-hand weapon's average
    /// damage over `magnitude` seconds, in `tick_seconds` steps (Deep Wounds).
    BleedOnCritWeaponPercent,
    /// Crit chance in points for the next use of the listed abilities after a kill,
    /// for `magnitude` seconds (Remorseless Attacks).
    KillCritPercent,
    /// Mana an ability that restores mana gives, in percent (Improved Life Tap).
    ManaGainPercent,
    /// Shadow damage the target takes from the character, in percent, for a while
    /// after the trigger (Improved Shadow Bolt).
    ShadowDamageTakenPercent,
    /// Shadow damage the character deals, in percent, for a while after the trigger
    /// (Shadow and Flame).
    ShadowDamagePercent,
    /// Fire damage the character deals, in percent, for a while after the trigger.
    FireDamagePercent,
    /// Damage of the direct part of an ability, in percent (Aftermath).
    DirectDamagePercent,
    /// Damage of an ability while the target has at most `magnitude` percent health left
    /// (Decimation).
    ExecuteDamagePercent,
    /// Damage of an ability per listed damage over time (`dots`) on the target, in percent;
    /// at most `magnitude` percent in all (Soul Siphon).
    DamagePerDotPercent,
    /// Chance in percent that a tick of the listed abilities gives a Shadow Trance: the next
    /// Shadow Bolt casts instantly (Nightfall).
    ShadowTranceChancePercent,
    /// Spell damage added, in percent of the character's level, to every spell (Demonic Knowledge).
    SpellDamagePerLevelPercent,
    /// Chance in percent that the ability does not end the damage over time it burns
    /// (Shadow and Flame on Conflagrate).
    KeepDotChancePercent,
    /// Maximum mana, in percent (Fel Vitality).
    MaxManaPercent,
    /// Cast time of the listed abilities, in percent, for a while after the trigger (Decimation).
    CastTimePercent,
    /// Damage in percent of the next use of the listed abilities after a kill, for
    /// `magnitude` seconds (Rapid Killing).
    KillDamagePercent,
    /// Chance in percent that a landed attack on a target with Hunter's Mark enables the
    /// listed ability (one with `needs_enable`) for `magnitude` seconds (Expose Prey).
    MarkedEnableChancePercent,
    /// Pet Focus regeneration, in percent (Bestial Discipline).
    PetFocusRegenPercent,
    /// A landed hit of the listed abilities leaves a bleed of this share of its damage,
    /// over the ability's own damage-over-time duration (Lacerating Strikes).
    BleedOnHitPercent,
    /// Attack power of an imbue's extra attacks, in percent (Elemental Weapons on
    /// Windfury Weapon).
    WeaponProcPowerPercent,
    /// Total stamina, in percent (Toughness).
    StaminaPercent,
    /// Maelstrom Weapon: procs per minute by rank; each landed melee hit rolls the weapon's
    /// speed share of it, and a proc adds a stack for the next Lightning Bolt.
    MaelstromWeapon,
    /// Damage in percent per Maelstrom Weapon stack on the Lightning Bolt it empties.
    MaelstromDamagePercent,
    /// Chance in percent that a cast of the listed spells casts a second one for half
    /// damage at no cost (Lightning Overload).
    LightningOverloadPercent,
    /// Chance in percent that a damage spell gives a free next damage spell (Elemental Focus).
    ClearcastingPercent,
    /// Frenzy: with the trigger's chance, a crit of the pet gives it `amount` percent
    /// attack speed for the trigger's seconds. Only the pet model reads it.
    PetFrenzy,
    /// Cast time, in seconds (negative is shorter).
    CastTimeSeconds,
    /// Chance in percent that a landed hit applies its ability's vulnerability debuff.
    DebuffChancePercent,
    /// A crit of the listed spells burns the target for this share of the crit's damage
    /// (Ignite); the burning is the passive ability of the talent.
    CritDotPercent,
    /// A crit gives back this share of the spell's base mana cost, in percent.
    CritManaRefundPercent,
    /// Damage in percent per effect of the caster on the target, up to `magnitude`
    /// effects (Fire Power).
    DamagePercentPerEffect,
    /// The listed finisher keeps the spare energy it turns into damage (Predatory
    /// Discipline); any amount above 0 switches it on.
    KeepsEnergy,
    /// Chance in percent that entering a form at the pull gives `magnitude` rage (Furor).
    RageOnShiftPercent,
    /// Damage over time in percent (Genesis); none listed means every damage over time.
    PeriodicDamagePercent,
    /// Total spirit, in percent, for the whole fight (Living Spirit).
    SpiritBasePercent,
    /// A crit of a direct spell gives this much spell haste in percent for `seconds`
    /// (Nature's Grace); it also shortens the global cooldown.
    SpellHasteOnCritPercent,
    /// Casting the listed spells stores this many charges (up to `max_charges`, for
    /// `seconds`) that the spells of `charged_cast_time_seconds` use up (Eclipse).
    CastChargesGranted,
    /// Cast time, in seconds, of the listed spells while a charge is stored; the cast
    /// uses one charge up (negative is shorter).
    ChargedCastTimeSeconds,
    /// Global cooldown of the listed abilities, in seconds (negative is shorter).
    GcdSeconds,
    /// The listed cast-time abilities no longer delay or restart the melee swing (Improved Slam).
    KeepsSwing,
    /// Rage kept when changing stance, in points.
    RageRetained,
    /// With `chance_percent`, a landed attack on the character gives this much damage in
    /// percent for `magnitude` seconds (Enrage). Needs the fight's `boss_attacks`.
    DamageWhenHitPercent,
    /// Chance in percent that a landed main-hand melee hit opens the window of the listed
    /// abilities (Overpower), while the target carries the `target_dot` of the character.
    WindowChancePercent,
    /// Each tick of a damage over time or channel deals this much more than the one before,
    /// in percent (Improved Mind Flay).
    TickGrowthPercent,
    /// Hit chance of the listed spells only, in percentage points (Shadow Focus).
    SpellHitPercent,
    /// Spell power per percent of spirit: the talent gives this share of total spirit (Spiritual Guidance).
    SpellPowerPerSpirit,
    /// Spirit in percent, for a while (Spirit Tap, Dark Inspiration); needs a trigger.
    SpiritPercent,
    /// Damage in percent while a damage over time of one of `dots` runs on the target (Power in Light).
    DamagePercentWhileDot,
    /// Crit chance in points in the last `magnitude` percent of the fight (Early Demise).
    LateCritPercent,
    /// Total intellect, in percent (Arcane Mind, Mental Strength).
    IntellectPercent,
    /// Chance in percent that a landed hit of the listed spells starts the `status`
    /// (Clearcasting, Missile Barrage, Frozen, Fingers of Frost, Winter's Chill, Heating Up).
    StatusChancePercent,
    /// A number of the `status` per rank: the spells Fingers of Frost covers.
    StatusAmount,
    /// Cast time of the listed spells shortens by this share per Heating Up stack; `magnitude`
    /// is the most stacks.
    CastTimeStacksPercent,
    /// Crit chance in percent points of all spells against a Frozen target (Shatter).
    FrozenCritPercent,
    /// Points of the target's spell resistance the caster's spells ignore (Arcane Subtlety).
    ResistancePenetration,
}

impl Effect {
    pub fn amount(&self, rank: u32) -> Result<f64, String> {
        match (&self.per_rank, &self.by_rank) {
            (Some(p), None) => Ok(p * rank as f64),
            (None, Some(v)) => v
                .get(rank as usize - 1)
                .copied()
                .ok_or_else(|| format!("effect has no value for rank {rank}")),
            _ => Err("a talent effect needs either per_rank or by_rank".into()),
        }
    }

    fn covers(&self, source: &str) -> bool {
        self.abilities
            .as_ref()
            .is_none_or(|a| a.iter().any(|x| x == source))
    }
}

/// Totals of a character's talent effects.
#[derive(Debug, Clone, Default)]
pub struct TalentBonuses {
    pub crit_percent: f64,
    pub hit_percent: f64,
    pub agility_percent: f64,
    pub attack_power: f64,
    pub attack_power_per_intellect: f64,
    pub spell_damage_per_intellect: f64,
    pub strength_percent: f64,
    pub intellect_percent: f64,
    pub stamina_percent: f64,
    /// Maelstrom Weapon: procs per minute and damage percent per stack.
    pub maelstrom: Option<(f64, f64)>,
    pub clearcasting_percent: f64,
    /// Vengeance: percent per stack, the stacks it holds and how long.
    pub stacking_damage: Option<(f64, u32, f64)>,
    /// Unsealed Wrath: the stacks it holds and how long.
    pub stored_seals: Option<(u32, f64)>,
    pub spirit_base_percent: f64,
    /// Rage at the pull: chance in percent and amount.
    pub rage_on_shift: Vec<(f64, f64)>,
    /// Nature's Grace: spell haste in percent and its seconds.
    pub spell_haste_on_crit: Option<(f64, f64)>,
    /// Spell power in percent of total spirit.
    pub spell_power_per_spirit: f64,
    /// Crit chance of all spells against a Frozen target, in percentage points.
    pub frozen_crit_percent: f64,
    /// Points of the target's spell resistance ignored.
    pub resistance_penetration: f64,
    /// Regeneration while casting that is always on, in percent.
    pub regen_while_casting_percent: f64,
    pub off_hand_damage_percent: f64,
    pub max_energy: f64,
    pub max_mana_percent: f64,
    /// Spell damage added to every spell, from talents.
    pub spell_damage: f64,
    /// Shadow Trance chance in percent and the abilities whose ticks can give it.
    pub shadow_trance: Vec<(f64, Vec<String>)>,
    pub armor_ignore_percent: f64,
    pub poison_chance_percent: f64,
    pub poison_damage_percent: f64,
    pub opener_energy_discount: f64,
    pub dodge_percent: f64,
    pub finisher_combo_percent: f64,
    pub extra_attack_percent: f64,
    pub off_hand_hit_percent: f64,
    pub off_hand_rage_percent: f64,
    /// Rage on a landed weapon hit: chance in percent and amount.
    pub rage_on_hit: Vec<(f64, f64)>,
    /// Rage on a crit: chance in percent and amount.
    pub rage_on_crit: Vec<(f64, f64)>,
    /// Rage generated at a steady pace in combat: amount and seconds between.
    pub rage_per_interval: Vec<(f64, f64)>,
    /// Flurry: haste in percent and the number of swings it lasts.
    pub swing_haste_on_crit: Option<(f64, u32)>,
    /// Deep Wounds: share of the weapon's average damage in percent, duration and tick.
    pub bleed_on_crit: Option<(f64, f64, f64)>,
    /// Rage kept when the stance changes, in points (Improved Tactical Mastery).
    pub rage_retained: f64,
    /// Enrage: damage in percent, seconds, and the chance per attack taken in percent.
    pub damage_when_hit: Vec<(f64, f64, f64)>,
    /// Chances in percent that a landed main-hand hit opens an ability's window: the
    /// ability, the chance and the damage over time the target must carry.
    pub window_chances: Vec<(String, f64, Option<String>)>,
    /// Weapon-kind effects (Hack and Slash) per hand, [main hand, off hand]: each
    /// hand gets the bonus of the weapon it holds. The main-hand values are also
    /// in the totals above, which abilities on the main hand use.
    pub hand_crit_percent: [f64; 2],
    pub hand_armor_ignore_percent: [f64; 2],
    pub hand_extra_attack_percent: [f64; 2],
    /// Finishers: chance per combo point in percent and the energy it restores.
    pub finisher_energy: Vec<(f64, f64)>,
    /// Temporary effects: the trigger, the amount and the chance (0 to 1).
    pub triggered: Vec<TriggeredEffect>,
    scoped: Vec<(Effect, f64)>,
}

/// A chance that a hit adds combo points.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ComboChance {
    pub percent: f64,
    pub points: u32,
    /// Energy the next finisher costs less when the chance comes up.
    pub finisher_discount: f64,
}

#[derive(Debug, Clone)]
pub struct TriggeredEffect {
    /// The talent's name.
    pub name: String,
    pub kind: EffectKind,
    pub trigger: Trigger,
    pub amount: f64,
    pub chance: f64,
    /// The abilities it applies to (cast time effects); none means all.
    pub scope: Option<Vec<String>>,
    /// The sources the effect works on (none: all).
    pub applies_to: Option<Vec<String>>,
}

impl TriggeredEffect {
    pub fn covers(&self, source: &str) -> bool {
        self.applies_to
            .as_ref()
            .is_none_or(|a| a.iter().any(|x| x == source))
    }
}

impl TalentBonuses {
    fn sum(&self, kind: EffectKind, source: &str) -> f64 {
        self.scoped
            .iter()
            .filter(|(e, _)| e.kind == kind && e.covers(source))
            .map(|(_, v)| v)
            .sum()
    }

    /// Multiplier on damage from `source` (the auto attack or an ability).
    pub fn damage_multiplier(&self, source: &str) -> f64 {
        self.scoped
            .iter()
            .filter(|(e, _)| e.kind == EffectKind::DamagePercent && e.covers(source))
            .map(|(_, v)| 1.0 + v / 100.0)
            .product()
    }

    /// Extra damage in percent of `source`'s direct hits while the target bleeds.
    pub fn bleeding_damage_percent(&self, source: &str) -> f64 {
        self.sum(EffectKind::BleedingDamagePercent, source)
    }

    /// Crit chance added to `source` only, in percentage points.
    pub fn crit_bonus_percent(&self, source: &str) -> f64 {
        self.sum(EffectKind::CritPercent, source)
    }

    /// Chance in percent that a crit of `source` adds a combo point.
    pub fn combo_on_crit_percent(&self, source: &str) -> f64 {
        self.sum(EffectKind::ComboPointOnCritPercent, source)
    }

    /// Chances that a landed hit of `source` adds combo points (Initiative, Boot Knife).
    pub fn combo_on_hit(&self, source: &str) -> Vec<ComboChance> {
        self.scoped
            .iter()
            .filter(|(e, _)| e.kind == EffectKind::ComboPointChancePercent && e.covers(source))
            .map(|(e, v)| ComboChance {
                percent: *v,
                points: e.magnitude.unwrap_or(1.0).max(0.0) as u32,
                finisher_discount: e.next_finisher_discount.unwrap_or(0.0),
            })
            .collect()
    }

    /// Combo points a finisher `source` gives back, and the points it must spend for them.
    pub fn combo_refund(&self, source: &str) -> (u32, u32) {
        let mut out = (5, 0);
        for (e, v) in &self.scoped {
            if e.kind == EffectKind::ComboRefund && e.covers(source) {
                out.0 = e.magnitude.unwrap_or(5.0).max(0.0) as u32;
                out.1 += v.max(0.0) as u32;
            }
        }
        out
    }

    /// Crit points the next use of `source` gets after a kill, and for how many seconds.
    pub fn kill_crit(&self, source: &str) -> (f64, f64) {
        let mut out = (0.0, 0.0);
        for (e, v) in &self.scoped {
            if e.kind == EffectKind::KillCritPercent && e.covers(source) {
                out.0 += v;
                out.1 = e.magnitude.unwrap_or(0.0);
            }
        }
        out
    }

    /// Extra damage in percent of `source`'s direct part.
    pub fn direct_damage_percent(&self, source: &str) -> f64 {
        self.sum(EffectKind::DirectDamagePercent, source)
    }

    /// Damage in percent of `source` against a target at or below the given share of its
    /// health: (threshold, percent) pairs.
    pub fn execute_damage(&self, source: &str) -> Vec<(f64, f64)> {
        self.scoped
            .iter()
            .filter(|(e, _)| e.kind == EffectKind::ExecuteDamagePercent && e.covers(source))
            .map(|(e, v)| (e.magnitude.unwrap_or(0.0), *v))
            .collect()
    }

    /// Damage in percent of `source` per damage over time on the target, the dots counted
    /// and the most in all.
    pub fn per_dot_damage(&self, source: &str) -> Option<(f64, Vec<String>, f64)> {
        self.scoped
            .iter()
            .find(|(e, _)| e.kind == EffectKind::DamagePerDotPercent && e.covers(source))
            .map(|(e, v)| {
                (
                    *v,
                    e.dots.clone().unwrap_or_default(),
                    e.magnitude.unwrap_or(f64::INFINITY),
                )
            })
    }

    /// Chance in percent that `source` keeps the damage over time it consumes.
    pub fn keep_dot_chance(&self, source: &str) -> f64 {
        self.sum(EffectKind::KeepDotChancePercent, source)
    }

    /// Damage percent the next use of `source` gets after a kill, and for how many seconds.
    pub fn kill_damage(&self, source: &str) -> (f64, f64) {
        let mut out = (0.0, 0.0);
        for (e, v) in &self.scoped {
            if e.kind == EffectKind::KillDamagePercent && e.covers(source) {
                out.0 += v;
                out.1 = e.magnitude.unwrap_or(0.0);
            }
        }
        out
    }

    /// Chance in percent that a landed attack on a marked target enables `source`, and the
    /// seconds it stays enabled.
    pub fn marked_enable(&self, source: &str) -> (f64, f64) {
        let mut out = (0.0, 0.0);
        for (e, v) in &self.scoped {
            if e.kind == EffectKind::MarkedEnableChancePercent && e.covers(source) {
                out.0 += v;
                out.1 = e.magnitude.unwrap_or(0.0);
            }
        }
        out
    }

    /// Pet Focus regeneration change, in percent.
    pub fn pet_focus_regen_percent(&self) -> f64 {
        self.sum(EffectKind::PetFocusRegenPercent, "pet")
    }

    /// Share in percent of a hit of `source` that it leaves as a bleed.
    pub fn bleed_on_hit_percent(&self, source: &str) -> f64 {
        self.sum(EffectKind::BleedOnHitPercent, source)
    }

    pub fn crit_damage_percent(&self, source: &str) -> f64 {
        self.sum(EffectKind::CritDamagePercent, source)
    }

    /// Cast time change of `source`, in seconds.
    /// Change in percent of the mana `source` restores.
    pub fn mana_gain_percent(&self, source: &str) -> f64 {
        self.sum(EffectKind::ManaGainPercent, source)
    }

    pub fn mana_cost_percent(&self, source: &str) -> f64 {
        self.sum(EffectKind::ManaCostPercent, source)
    }

    /// More extra-attack power of the weapon imbue `source`, in percent.
    pub fn weapon_proc_power_percent(&self, source: &str) -> f64 {
        self.sum(EffectKind::WeaponProcPowerPercent, source)
    }

    pub fn cast_time_seconds(&self, source: &str) -> f64 {
        self.sum(EffectKind::CastTimeSeconds, source)
    }

    /// Chance in percent that a cast of `source` casts a free second one for half damage.
    pub fn overload_percent(&self, source: &str) -> f64 {
        self.sum(EffectKind::LightningOverloadPercent, source)
    }

    /// Chance in percent and share in percent of the judged Seal's cost a Judgement
    /// `source` returns as mana.
    pub fn judgement_mana(&self, source: &str) -> (f64, f64) {
        (
            self.sum(EffectKind::JudgementManaChancePercent, source),
            self.sum(EffectKind::JudgementManaReturnPercent, source),
        )
    }

    /// Holy spell damage in percent against a target in Consecration.
    pub fn ground_spell_damage_percent(&self) -> f64 {
        self.sum(EffectKind::GroundSpellDamagePercent, "")
    }

    pub fn cooldown_percent(&self, source: &str) -> f64 {
        self.sum(EffectKind::CooldownPercent, source)
    }

    pub fn cooldown_seconds(&self, source: &str) -> f64 {
        self.sum(EffectKind::CooldownSeconds, source)
    }

    /// Energy cost change of `source`, in points.
    pub fn energy_cost(&self, source: &str) -> f64 {
        self.sum(EffectKind::EnergyCost, source)
    }

    /// Rage cost change of `source`, in points.
    pub fn rage_cost(&self, source: &str) -> f64 {
        self.sum(EffectKind::RageCost, source)
    }

    /// Energy a hit of `source` gives back, in points.
    pub fn energy_gain(&self, source: &str) -> f64 {
        self.sum(EffectKind::EnergyGain, source)
    }

    /// Rage `source` gives on use, in points.
    pub fn rage_gain(&self, source: &str) -> f64 {
        self.sum(EffectKind::RageGain, source)
    }

    /// Duration change of `source`, in seconds.
    pub fn duration_seconds(&self, source: &str) -> f64 {
        self.sum(EffectKind::DurationSeconds, source)
    }

    /// Global cooldown change of `source`, in seconds.
    pub fn gcd_seconds(&self, source: &str) -> f64 {
        self.sum(EffectKind::GcdSeconds, source)
    }

    /// Whether `source` keeps the melee swing running while it is cast.
    pub fn keeps_swing(&self, source: &str) -> bool {
        self.sum(EffectKind::KeepsSwing, source) > 0.0
    }

    /// Cast time change of `source`, in seconds.

    /// Chance in percent that a landed hit of `source` applies its vulnerability.
    pub fn debuff_chance_percent(&self, source: &str) -> f64 {
        self.sum(EffectKind::DebuffChancePercent, source)
    }

    /// Hit chance added to `source` only, in percentage points.
    pub fn spell_hit_percent(&self, source: &str) -> f64 {
        self.sum(EffectKind::SpellHitPercent, source)
    }

    /// Damage of `source` in percent while a damage over time of one of the named abilities
    /// runs on the target: pairs of the amount and the abilities.
    pub fn damage_while_dot(&self, source: &str) -> Vec<(f64, Vec<String>)> {
        self.scoped
            .iter()
            .filter(|(e, _)| e.kind == EffectKind::DamagePercentWhileDot && e.covers(source))
            .map(|(e, v)| (*v, e.dots.clone().unwrap_or_default()))
            .collect()
    }

    /// Crit points of `source` in the last part of the fight, and that part in percent.
    pub fn late_crit(&self, source: &str) -> (f64, f64) {
        let mut out = (0.0, 0.0);
        for (e, v) in &self.scoped {
            if e.kind == EffectKind::LateCritPercent && e.covers(source) {
                out.0 += v;
                out.1 = e.magnitude.unwrap_or(0.0);
            }
        }
        out
    }

    /// Growth of each tick over the one before, in percent.
    pub fn tick_growth_percent(&self, source: &str) -> f64 {
        self.sum(EffectKind::TickGrowthPercent, source)
    }

    /// Share of a crit's damage that burns on, in percent (Ignite).
    pub fn crit_dot_percent(&self, source: &str) -> f64 {
        self.sum(EffectKind::CritDotPercent, source)
    }

    /// Share of the base mana cost a crit of `source` gives back, in percent.
    pub fn crit_mana_refund_percent(&self, source: &str) -> f64 {
        self.sum(EffectKind::CritManaRefundPercent, source)
    }

    /// Damage of `source` per effect on the target in percent, and the most effects counted.
    pub fn damage_per_effect(&self, source: &str) -> (f64, u32) {
        let mut out = (0.0, 0);
        for (e, v) in &self.scoped {
            if e.kind == EffectKind::DamagePercentPerEffect && e.covers(source) {
                out.0 += v;
                out.1 = out.1.max(e.magnitude.unwrap_or(1.0).max(0.0) as u32);
            }
        }
        out
    }

    /// Whether the finisher `source` keeps the energy it would turn into damage.
    pub fn keeps_energy(&self, source: &str) -> bool {
        self.sum(EffectKind::KeepsEnergy, source) > 0.0
    }

    /// Change of the damage over time of `source`, in percent.
    pub fn periodic_damage_percent(&self, source: &str) -> f64 {
        self.sum(EffectKind::PeriodicDamagePercent, source)
    }

    /// Charges a cast of `source` stores, the most stored and their seconds.
    pub fn charges_granted(&self, source: &str) -> (u32, u32, f64) {
        let mut out = (0, 0, 0.0);
        for (e, v) in &self.scoped {
            if e.kind == EffectKind::CastChargesGranted && e.covers(source) {
                out.0 += v.max(0.0) as u32;
                out.1 = out.1.max(e.max_charges.unwrap_or(1));
                out.2 = e.seconds.unwrap_or(0.0);
            }
        }
        out
    }

    /// Chance in percent that a landed hit of `source` starts spell state `status`.
    pub fn status_chance_percent(&self, status: &str, source: &str) -> f64 {
        self.status_effects(EffectKind::StatusChancePercent, status, source)
            .map(|(_, v)| v)
            .sum()
    }

    /// The amount of spell state `status` the talents give (Fingers of Frost's spells).
    pub fn status_amount(&self, status: &str) -> f64 {
        self.status_effects(EffectKind::StatusAmount, status, "")
            .map(|(_, v)| v)
            .sum()
    }

    /// How long spell state `status` lasts, in seconds (0 when no talent starts it).
    pub fn status_seconds(&self, status: &str) -> f64 {
        self.scoped
            .iter()
            .filter(|(e, _)| e.status.as_deref() == Some(status))
            .filter_map(|(e, _)| e.seconds)
            .fold(0.0, f64::max)
    }

    /// The `magnitude` of the effects of spell state `status` (its most stacks).
    pub fn status_magnitude(&self, status: &str) -> f64 {
        self.scoped
            .iter()
            .filter(|(e, _)| e.status.as_deref() == Some(status))
            .filter_map(|(e, _)| e.magnitude)
            .fold(0.0, f64::max)
    }

    /// Cast time share per stack of the Heating Up kind that `source` loses, in percent,
    /// and the most stacks.
    pub fn cast_time_stacks(&self, source: &str) -> (f64, u32) {
        let mut out = (0.0, 0);
        for (e, v) in &self.scoped {
            if e.kind == EffectKind::CastTimeStacksPercent && e.covers(source) {
                out.0 += v;
                out.1 = out.1.max(e.magnitude.unwrap_or(1.0).max(0.0) as u32);
            }
        }
        out
    }

    /// Cast time change of `source` while a charge is stored, in seconds.
    pub fn charged_cast_seconds(&self, source: &str) -> f64 {
        self.sum(EffectKind::ChargedCastTimeSeconds, source)
    }

    fn status_effects<'a>(
        &'a self,
        kind: EffectKind,
        status: &'a str,
        source: &'a str,
    ) -> impl Iterator<Item = &'a (Effect, f64)> + 'a {
        self.scoped.iter().filter(move |(e, _)| {
            e.kind == kind
                && e.status.as_deref() == Some(status)
                && (source.is_empty() || e.covers(source))
        })
    }

    /// Duration change of `source`, in percent.
    pub fn duration_percent(&self, source: &str) -> f64 {
        self.sum(EffectKind::DurationPercent, source)
    }
}

/// Talent points available at `level`.
pub fn talent_points(data: &ClassData, level: u32, used: &mut Usage) -> Result<u32, String> {
    let first = data.value(used, "talent_points_first_level")?;
    Ok((level as f64 - first + 1.0).max(0.0) as u32)
}

/// Checks the character's talents and sums their effects.
pub fn talent_bonuses(
    data: &ClassData,
    c: &Character,
    used: &mut Usage,
) -> Result<TalentBonuses, String> {
    let mut out = TalentBonuses::default();
    let picked: Vec<(&String, u32)> = c
        .talents
        .iter()
        .filter(|(_, r)| **r > 0)
        .map(|(k, r)| (k, *r))
        .collect();
    if picked.is_empty() {
        return Ok(out);
    }
    let tree = data
        .talents
        .as_ref()
        .ok_or_else(|| format!("no talent data for {}s is loaded", data.class))?;
    let find = |id: &str| tree.talents.iter().find(|t| t.id == id);

    let mut spent = 0;
    for (id, rank) in &picked {
        let t = find(id).ok_or_else(|| format!("unknown talent: {id}"))?;
        if *rank > t.max_rank {
            return Err(format!("{} has {} ranks, not {rank}", t.name, t.max_rank));
        }
        spent += rank;
    }
    let available = talent_points(data, c.level, used)?;
    if spent > available {
        return Err(format!(
            "{spent} talent points spent but a level {} character has {available}",
            c.level
        ));
    }

    let per_tier = data.value(used, "talent_points_per_tier")?;
    let full_rank = data.value(used, "talent_prerequisite_full_rank")? >= 0.5;
    let rank_of = |id: &str| c.talents.get(id).copied().unwrap_or(0);
    for (id, rank) in &picked {
        let t = find(id).expect("checked above");
        let below: u32 = tree
            .talents
            .iter()
            .filter(|x| x.tree == t.tree && x.tier < t.tier)
            .map(|x| rank_of(&x.id))
            .sum();
        let needed = per_tier * t.tier as f64;
        if (below as f64) < needed {
            return Err(format!(
                "{} needs {needed} points in {} first ({below} spent)",
                t.name, t.tree
            ));
        }
        if let Some(req) = &t.requires {
            let r = find(req).ok_or_else(|| format!("unknown talent: {req}"))?;
            let have = rank_of(req);
            if have == 0 || (full_rank && have < r.max_rank) {
                return Err(format!("{} needs {} first", t.name, r.name));
            }
        }
        let Some(effects) = &t.effects else { continue };
        for e in used.read(&format!("talent:{id}"), effects) {
            if e.needs_pet && c.pet.is_none() {
                continue;
            }
            if let Some(kinds) = &e.needs_demon {
                if !c.demon.as_ref().is_some_and(|d| kinds.contains(d)) {
                    continue;
                }
            }
            if let Some(kinds) = &e.sacrificed_demon {
                if !c
                    .demon_sacrificed
                    .as_ref()
                    .is_some_and(|d| kinds.contains(d))
                {
                    continue;
                }
            }
            if e.needs_shield && !c.shield {
                continue;
            }
            if let (Some(kinds), Some(boss)) = (&e.creatures, &c.fight.creature_type) {
                if !kinds.iter().any(|k| k.eq_ignore_ascii_case(boss)) {
                    continue;
                }
            }
            if e.requires_two_handed && !c.holds_two_hander() {
                continue;
            }
            if let Some(kinds) = &e.main_hand {
                let holds = |w: &Option<crate::stats::Weapon>| {
                    w.as_ref()
                        .is_some_and(|w| kinds.iter().any(|k| k == w.kind_name()))
                };
                let v = e.amount(*rank)?;
                for (h, on) in [(0, holds(&c.weapon)), (1, holds(&c.off_hand))] {
                    if on {
                        match e.kind {
                            EffectKind::CritPercent => out.hand_crit_percent[h] += v,
                            EffectKind::ArmorIgnorePercent => out.hand_armor_ignore_percent[h] += v,
                            EffectKind::ExtraAttackPercent => out.hand_extra_attack_percent[h] += v,
                            _ => {}
                        }
                    }
                }
                if !holds(&c.weapon) {
                    continue;
                }
            }
            if let Some(form) = &e.form {
                if c.form.as_deref().unwrap_or("cat") != form {
                    continue;
                }
            }
            let v = e.amount(*rank)?;
            if let Some(trigger) = &e.trigger {
                if !matches!(
                    e.kind,
                    EffectKind::PetFrenzy
                        | EffectKind::RegenWhileCastingPercent
                        | EffectKind::PoisonDamagePercent
                        | EffectKind::PoisonChancePercent
                        | EffectKind::ShadowDamageTakenPercent
                        | EffectKind::ShadowDamagePercent
                        | EffectKind::FireDamagePercent
                        | EffectKind::CastTimePercent
                        | EffectKind::SpiritPercent
                        | EffectKind::DamagePercent
                        | EffectKind::CritPercent
                ) {
                    return Err(format!(
                        "{}: only regeneration, poison, damage, crit and damage-taken effects can have a trigger",
                        t.name
                    ));
                }
                let chance = trigger
                    .chance_percent_per_rank
                    .map_or(1.0, |c| (c * *rank as f64 / 100.0).clamp(0.0, 1.0));
                out.triggered.push(TriggeredEffect {
                    name: t.name.clone(),
                    kind: e.kind,
                    trigger: trigger.clone(),
                    amount: v,
                    chance,
                    applies_to: e.abilities.clone(),
                    scope: e.abilities.clone(),
                });
                continue;
            }
            match e.kind {
                EffectKind::RegenWhileCastingPercent => out.regen_while_casting_percent += v,
                EffectKind::CritPercent if e.abilities.is_none() => out.crit_percent += v,
                EffectKind::HitPercent => out.hit_percent += v,
                EffectKind::AgilityPercent => out.agility_percent += v,
                EffectKind::AttackPower => out.attack_power += v,
                EffectKind::AttackPowerPerIntellect => out.attack_power_per_intellect += v,
                EffectKind::SpellDamagePerIntellect => out.spell_damage_per_intellect += v,
                EffectKind::AttackPowerPerLevel => out.attack_power += v * c.level as f64,
                EffectKind::StrengthPercent => out.strength_percent += v,
                EffectKind::IntellectPercent => out.intellect_percent += v,
                EffectKind::StaminaPercent => out.stamina_percent += v,
                EffectKind::ClearcastingPercent => out.clearcasting_percent += v,
                EffectKind::MaelstromWeapon => {
                    out.maelstrom = Some((v, out.maelstrom.map_or(0.0, |m| m.1)))
                }
                EffectKind::MaelstromDamagePercent => {
                    out.maelstrom = Some((out.maelstrom.map_or(0.0, |m| m.0), v))
                }
                EffectKind::DamagePerStackOnCritPercent => {
                    let (n, secs) = e.max_stacks.zip(e.seconds).ok_or_else(|| {
                        format!("{}: the effect needs max_stacks and seconds", t.name)
                    })?;
                    out.stacking_damage = Some((v, n, secs));
                }
                EffectKind::StoredSealStacks => {
                    let (n, secs) = e.max_stacks.zip(e.seconds).ok_or_else(|| {
                        format!("{}: the effect needs max_stacks and seconds", t.name)
                    })?;
                    out.stored_seals = Some((n, secs));
                }
                EffectKind::SpiritBasePercent => out.spirit_base_percent += v,
                EffectKind::RageOnShiftPercent => {
                    out.rage_on_shift.push((v, e.magnitude.unwrap_or(0.0)))
                }
                EffectKind::SpellHasteOnCritPercent => {
                    let secs = e
                        .seconds
                        .filter(|s| *s > 0.0)
                        .ok_or_else(|| format!("{}: the effect needs seconds", t.name))?;
                    out.spell_haste_on_crit = Some((v, secs));
                }
                EffectKind::SpellPowerPerSpirit => out.spell_power_per_spirit += v,
                EffectKind::FrozenCritPercent => out.frozen_crit_percent += v,
                EffectKind::ResistancePenetration => out.resistance_penetration += v,
                EffectKind::OffHandDamagePercent => out.off_hand_damage_percent += v,
                EffectKind::MaxEnergy => out.max_energy += v,
                EffectKind::MaxManaPercent => out.max_mana_percent += v,
                EffectKind::SpellDamagePerLevelPercent => {
                    out.spell_damage += v / 100.0 * c.level as f64
                }
                EffectKind::ShadowTranceChancePercent => out
                    .shadow_trance
                    .push((v, e.abilities.clone().unwrap_or_default())),
                EffectKind::ArmorIgnorePercent => out.armor_ignore_percent += v,
                EffectKind::PoisonChancePercent => out.poison_chance_percent += v,
                EffectKind::PoisonDamagePercent => out.poison_damage_percent += v,
                EffectKind::OpenerEnergyDiscount => out.opener_energy_discount += v,
                EffectKind::DodgePercent => out.dodge_percent += v,
                EffectKind::FinisherComboPointPercent => out.finisher_combo_percent += v,
                EffectKind::ExtraAttackPercent => out.extra_attack_percent += v,
                EffectKind::OffHandHitPercent => out.off_hand_hit_percent += v,
                EffectKind::OffHandRagePercent => out.off_hand_rage_percent += v,
                EffectKind::RageRetained => out.rage_retained += v,
                EffectKind::DamageWhenHitPercent => {
                    let (secs, chance) = e.magnitude.zip(e.chance_percent).ok_or_else(|| {
                        format!(
                            "{}: the effect needs a magnitude and chance_percent",
                            t.name
                        )
                    })?;
                    out.damage_when_hit.push((v, secs, chance));
                }
                EffectKind::WindowChancePercent => {
                    for a in e.abilities.iter().flatten() {
                        out.window_chances
                            .push((a.clone(), v, e.target_dot.clone()));
                    }
                }
                EffectKind::RageOnHitChancePercent => {
                    out.rage_on_hit.push((v, e.magnitude.unwrap_or(1.0)))
                }
                EffectKind::RageOnCritChancePercent => {
                    out.rage_on_crit.push((v, e.magnitude.unwrap_or(1.0)))
                }
                EffectKind::RagePerInterval => {
                    let secs = e
                        .magnitude
                        .filter(|s| *s > 0.0)
                        .ok_or_else(|| format!("{}: the effect needs a magnitude", t.name))?;
                    out.rage_per_interval.push((v, secs));
                }
                EffectKind::SwingHasteOnCritPercent => {
                    let swings = e
                        .magnitude
                        .ok_or_else(|| format!("{}: the effect needs a magnitude", t.name))?;
                    out.swing_haste_on_crit = Some((v, swings.max(0.0) as u32));
                }
                EffectKind::BleedOnCritWeaponPercent => {
                    let (secs, tick) = e.magnitude.zip(e.tick_seconds).ok_or_else(|| {
                        format!("{}: the effect needs a magnitude and tick_seconds", t.name)
                    })?;
                    if !(tick > 0.0 && secs >= tick) {
                        return Err(format!("{}: invalid bleed duration or tick", t.name));
                    }
                    out.bleed_on_crit = Some((v, secs, tick));
                }
                EffectKind::FinisherEnergyPercentPerPoint => {
                    let energy = e
                        .magnitude
                        .ok_or_else(|| format!("{}: the effect needs a magnitude", t.name))?;
                    out.finisher_energy.push((v, energy));
                }
                _ => out.scoped.push((e.clone(), v)),
            }
        }
    }
    Ok(out)
}

/// The talents `c` took that have no effect in the simulation, as "Name: why".
pub fn not_simulated(data: &crate::data::ClassData, c: &crate::stats::Character) -> Vec<String> {
    let Some(tree) = &data.talents else {
        return Vec::new();
    };
    tree.talents
        .iter()
        .filter(|t| t.effects.is_none() && c.talents.get(&t.id).copied().unwrap_or(0) > 0)
        // A talent that is an ability (Lacerate, Insect Swarm) is simulated as one.
        .filter(|t| {
            !data
                .abilities
                .values()
                .any(|a| a.value.talent.as_deref() == Some(t.id.as_str()))
        })
        .map(|t| {
            let why = t
                .sim_note
                .as_deref()
                .unwrap_or("no effect in the simulation");
            format!("{}: {}", t.name, why.trim_start_matches("Not simulated: "))
        })
        .collect()
}

fn is_false(b: &bool) -> bool {
    !*b
}
