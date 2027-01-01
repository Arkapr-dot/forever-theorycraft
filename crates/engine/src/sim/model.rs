//! The model a character is compiled into before its fights: abilities, multipliers, procs and gates.

use super::*;

/// Everything fixed for one character and data file.
/// Maelstrom Weapon: melee hits give stacks that speed up and strengthen Lightning Bolt.
#[derive(Debug, Clone)]
pub(super) struct MaelstromModel {
    pub(super) per_minute: f64,
    pub(super) damage_percent_per_stack: f64,
    /// Cast time and mana cost cut per stack, in percent.
    pub(super) cost_percent_per_stack: f64,
    pub(super) max_stacks: u32,
    pub(super) seconds: f64,
    /// The ability it empties.
    pub(super) spell: usize,
}

pub(crate) struct Model<'a> {
    pub(super) fight: &'a Fight,
    pub(super) stats: Stats,
    /// Stats against each add level the fight puts the character on: (level difference, stats).
    pub(super) add_stats: Vec<(u32, Stats)>,
    /// The add the character attacks right now: its `add_stats` index and armor; none on the boss.
    pub(super) on_add: Cell<Option<(usize, f64)>>,
    /// Crit chance in percent from on-use buffs running now.
    pub(super) use_crit_now: Cell<f64>,
    /// Melee crit from temporary talent effects running now (Elemental Devastation).
    pub(super) melee_crit_now: Cell<f64>,
    pub(super) auto: &'a AutoAttack,
    /// Abilities after talents (mana cost, cooldown).
    pub(super) abilities: Vec<(String, Ability)>,
    /// Per damage source (auto attack first, then the rotation): crit and talent multipliers.
    pub(super) crit_mult: Vec<f64>,
    /// Crit multiplier of damage over time ticks, per damage source.
    pub(super) dot_crit_mult: Vec<f64>,
    pub(super) damage_mult: Vec<f64>,
    /// Gear's damage bonus against the boss's creature type as a factor (1 without one).
    pub(super) gear_damage_factor: f64,
    /// Armor multipliers for the main hand and the off hand, whose weapon kind
    /// may give other talent bonuses (Hack and Slash), once every debuff is on.
    pub(super) armor_mult: [f64; 2],
    /// The same while the debuffs build up: until each step's time.
    pub(super) armor_ramp: Vec<(f64, [f64; 2])>,
    /// The armor constant at the character's level (0 against an unarmored target).
    pub(super) armor_k: f64,
    /// Share of armor each hand ignores, in percent.
    pub(super) armor_ignore: [f64; 2],
    /// Raid armor debuffs of the group the character's own armor debuff replaces:
    /// (when it lands, armor).
    pub(super) armor_group: Vec<(f64, f64)>,
    /// Crit bonus for the off hand over the main hand.
    pub(super) off_crit_delta: f64,
    pub(super) rap_divisor: f64,
    pub(super) gcd: f64,
    /// Global cooldown per rotation entry (talents shorten it for some abilities).
    pub(super) gcd_of: Vec<f64>,
    /// Entries with a buff, entries that cast themselves, and entries the rotation can pick
    /// (with whether they use the global cooldown): the fight loop looks only at these.
    pub(super) buffs: Vec<usize>,
    pub(super) autocast: Vec<usize>,
    pub(super) castable: Vec<(usize, bool)>,
    /// Per rotation entry: it needs another stance than the character's own, so each use
    /// changes stance and back, keeping at most `rage_retained` rage at each change.
    pub(super) dance: Vec<bool>,
    pub(super) rage_retained: f64,
    /// A shield is in the off hand.
    pub(super) shield: bool,
    /// Enrage: damage in percent, seconds, and chance per attack taken in percent.
    pub(super) damage_when_hit: Vec<(f64, f64, f64)>,
    /// Bloodthrill: the ability whose window opens, the chance in percent and the
    /// rotation index of the damage over time the target must carry.
    pub(super) window_chances: Vec<(usize, f64, Option<usize>)>,
    pub(super) mana_tick: f64,
    /// Mana per tick from spirit (paused within five seconds of spending
    /// mana) and from mp5 (always).
    pub(super) spirit_tick: f64,
    pub(super) mp5_tick: f64,
    pub(super) five_second_rule: f64,
    pub(super) regen_cap_percent: f64,
    pub(super) regen_while_casting_percent: f64,
    pub(super) triggered: Vec<TriggeredEffect>,
    pub(super) gaps: Vec<Gap>,
    /// Miss chance of spells (shocks) against the boss, in percent.
    pub(super) spell_miss: f64,
    /// Spell crit chance beyond the melee crit chance (gear), in percent.
    pub(super) spell_crit_bonus: f64,
    /// Chance in percent per ability that a cast casts a free second one for half damage.
    pub(super) overload: Vec<f64>,
    /// Chance in percent that a damage spell makes the next one free.
    pub(super) clearcast_percent: f64,
    pub(super) maelstrom: Option<MaelstromModel>,
    pub(super) rap_norm_speed: f64,
    /// Energy classes: maximum, gain per tick and seconds per tick (0 maximum for other classes).
    pub(super) energy_max: f64,
    pub(super) energy_per_tick: f64,
    pub(super) energy_tick: f64,
    /// Combo points: the most a target holds, and per ability the points a finisher waits for.
    pub(super) combo_max: u32,
    pub(super) min_combo: Vec<u32>,
    /// Target-count limits per rotation entry: (at least, at most).
    pub(super) target_limits: Vec<(u32, u32)>,
    pub(super) has_finisher: bool,
    /// Buff duration multiplier per ability (talents).
    pub(super) duration_mult: Vec<f64>,
    /// Index in `abilities` of the poison on each hand [main, off]: with two
    /// poisons in the rotation and two weapons, the first coats the main hand
    /// and the second the off hand; otherwise the first coats both.
    pub(super) poisons: [Option<usize>; 2],
    /// Chances on weapon hits from gear and buffs; each has a result row after the abilities.
    pub(super) procs: Vec<OnHitProc>,
    /// Attack power each proc's buff gives while it lasts (its Strength as attack power).
    pub(super) proc_attack_power: Vec<f64>,
    /// On-use buffs from gear and the attack power and crit chance each gives while it lasts.
    pub(super) uses: Vec<OnUse>,
    pub(super) use_attack_power: Vec<f64>,
    pub(super) use_crit: Vec<f64>,
    /// Flat seconds added to an ability's damage over time (talents).
    pub(super) duration_bonus: Vec<f64>,
    /// Energy a landed hit gives back, per ability (talents included).
    pub(super) energy_gain: Vec<f64>,
    pub(super) rage_gain: Vec<f64>,
    /// The fight starts out of combat and stealthed.
    pub(super) starts_stealthed: bool,
    /// Energy cost reduction of the first ability out of combat at full energy.
    pub(super) opener_discount: f64,
    /// Always-on poison bonuses from talents: chance in points, damage in percent.
    pub(super) poison_chance_bonus: f64,
    pub(super) poison_damage_bonus: f64,
    /// Normalized weapon speed of the off hand.
    pub(super) off_hand_norm_speed: f64,
    /// Per rotation entry: crit chance added by talents (points), the chance in
    /// percent that a crit or a landed hit adds a combo point, and the most
    /// energy it may be used at.
    pub(super) crit_bonus: Vec<f64>,
    /// Per ability: spell power added to the character's (a demon's spells use a share).
    pub(super) sp_adjust: Vec<f64>,
    /// Per ability: multiplier on its direct damage (Aftermath).
    pub(super) direct_bonus: Vec<f64>,
    /// Per ability: chance in percent that it spares the damage over time it consumes.
    pub(super) keep_dot: Vec<f64>,
    /// Per ability: (time in the fight from which it applies, damage in percent) while the
    /// target is low on health (Decimation).
    pub(super) execute_damage: Vec<Vec<(f64, f64)>>,
    /// Per ability: percent per damage over time on the target, which abilities count, the
    /// most in all (Soul Siphon).
    pub(super) per_dot: Vec<Option<(f64, Vec<usize>, f64)>>,
    /// Per ability: chance in percent that its ticks give a Shadow Trance, and the ability the
    /// trance makes instant.
    pub(super) trance_chance: Vec<f64>,
    pub(super) trance_ability: Option<usize>,
    pub(super) combo_on_crit: Vec<f64>,
    /// Per ability: the combo points a finisher must spend, and the points it gives back.
    pub(super) combo_refund: Vec<(u32, u32)>,
    /// Per ability: extra damage in percent of direct hits while the target bleeds (talents).
    pub(super) bleeding_percent: Vec<f64>,
    /// Energy a finisher with `energy_conversion` turns into damage; set before it resolves.
    pub(super) spare_energy: Cell<f64>,
    /// Per rotation entry: crit points after a kill and for how long (Remorseless Attacks).
    pub(super) kill_crit: Vec<(f64, f64)>,
    /// Per rotation entry: damage percent after a kill and for how long (Rapid Killing).
    pub(super) kill_damage: Vec<(f64, f64)>,
    /// Per rotation entry: chance in percent that an attack on a marked target enables it,
    /// and for how many seconds (Expose Prey).
    pub(super) enable: Vec<(f64, f64)>,
    /// Per rotation entry: share of a hit's damage that bleeds on (Lacerating Strikes).
    pub(super) hit_bleed: Vec<f64>,
    /// Rotation index of Hunter's Mark, the mark Expose Prey asks for.
    pub(super) mark_index: Option<usize>,
    /// When the fight kills an add the character attacks.
    pub(super) kills: Vec<f64>,
    pub(super) combo_on_hit: Vec<Vec<ComboChance>>,
    pub(super) max_energy_use: Vec<f64>,
    pub(super) gates: Vec<Gate>,
    /// Finishers: chance in percent to add a combo point; per point, chance and energy restored.
    pub(super) finisher_combo_percent: f64,
    pub(super) finisher_energy: Vec<(f64, f64)>,
    /// Rage classes: the pool's size (0 for others), rage per point of damage dealt,
    /// the multiplier on the off hand's rage, and rage from talents: a chance per
    /// landed weapon hit, and a steady amount every so many seconds in combat.
    pub(super) rage_max: f64,
    pub(super) rage_per_damage: f64,
    pub(super) off_hand_rage_mult: f64,
    pub(super) rage_on_hit: Vec<(f64, f64)>,
    /// Rage from a crit: chance and amount (Blood Frenzy), and the factor on the rage
    /// a crit's damage gives (2 for a bear: 100% more).
    pub(super) rage_on_crit: Vec<(f64, f64)>,
    pub(super) crit_rage_mult: f64,
    pub(super) rage_per_interval: Vec<(f64, f64)>,
    /// Flurry: the attack speed factor and the swings it lasts after a melee crit.
    pub(super) flurry: Option<(f64, u32)>,
    /// Deep Wounds: share of the weapon's average damage in percent, duration and tick.
    pub(super) bleed_on_crit: Option<(f64, f64, f64)>,
    /// All-damage multiplier of the buffs running now (Death Wish, Vengeance), set each step.
    pub(super) buff_damage: Cell<f64>,
    /// Multiplier of the buffs running now on weapon attacks, not spells, set each step.
    pub(super) physical_buff: Cell<f64>,
    /// Vengeance: damage percent per stack, most stacks and seconds they last.
    pub(super) vengeance: Option<(f64, u32, f64)>,
    /// Unsealed Wrath: most stored Seal copies and seconds they last.
    pub(super) unsealed: Option<(u32, f64)>,
    /// Spell hit from talents (Divine Precision), in points off the miss chance.
    pub(super) spell_hit: f64,
    /// Per ability: chance in percent and mana a landed Judgement returns (Sanctified Judgement).
    pub(super) judgement_mana: Vec<(f64, f64)>,
    /// Holy spell damage in percent while the target stands in Consecration.
    pub(super) ground_percent: f64,
    /// Spell damage the target's debuff adds now (Judgement of the Crusader), set each step.
    pub(super) spell_bonus: Cell<f64>,
    /// Multiplier on Holy spells from Consecrated Ground now, set each step.
    pub(super) ground_factor: Cell<f64>,
    /// Rage above the cost that an ability with `rage_damage` turns into damage now.
    pub(super) rage_bonus: Cell<f64>,
    /// Per rotation entry: when it becomes usable (`below_health_percent`), as time in the fight.
    pub(super) usable_from: Vec<f64>,
    /// Chance in percent that a landed melee hit gives an extra main-hand swing.
    /// Chance in percent of an extra attack after a landed hit, by hand [main, off].
    pub(super) hand_extra_attack: [f64; 2],
    /// Per rotation entry: usable while only ranged attacks are possible.
    pub(super) ranged_ok: Vec<bool>,
    /// A melee class's Shoot, when it has a ranged weapon and the fight has
    /// ranged-only windows; its result row comes after the procs.
    pub(super) shoot: Option<ShootModel>,
    /// A hunter's melee weaving, when the character sets it; its result row
    /// comes after Shoot.
    pub(super) weave: Option<WeaveModel>,
    /// A hunter's pet; its result row comes after the weave's.
    pub(super) pet: Option<PetModel>,
    /// The automatic attack (wand) runs; a caster that only casts leaves it off.
    pub(super) auto_on: bool,
    /// Spells: magic damage the target takes more, in percent (Curse of the Elements).
    pub(super) magic_taken: f64,
    /// Per ability: share of a crit's damage that burns on (Ignite), the base mana cost
    /// and the share of it a crit gives back, the chance to apply its vulnerability
    /// and the damage per effect on the target with the most effects counted.
    pub(super) crit_dot: Vec<f64>,
    pub(super) base_cost: Vec<f64>,
    /// Talent change of each ability's mana cost, in percent.
    pub(super) cost_talent: Vec<f64>,
    pub(super) mana_refund: Vec<f64>,
    /// Per ability: keeps the energy a finisher would turn into damage (Predatory Discipline).
    pub(super) keeps_energy: Vec<bool>,
    /// Per ability: multiplier on its damage over time (Genesis).
    pub(super) periodic_mult: Vec<f64>,
    /// Per ability: charges a cast stores (count, most, seconds) and the cast time change
    /// while a charge is stored (Eclipse).
    pub(super) charges_grant: Vec<(u32, u32, f64)>,
    pub(super) charged_cast: Vec<f64>,
    /// Nature's Grace: spell haste in percent and its seconds.
    pub(super) grace: Option<(f64, f64)>,
    /// Chance and rage at the pull (Furor).
    pub(super) rage_on_shift: Vec<(f64, f64)>,
    pub(super) vuln_chance: Vec<f64>,
    /// Per ability: growth of each tick over the one before, in percent.
    pub(super) tick_growth: Vec<f64>,
    /// Per ability: hit that belongs to it alone, the crit it gains late in the fight (from
    /// when, in seconds) and the damage it gains while some ability's damage over time runs.
    pub(super) hit_bonus: Vec<f64>,
    pub(super) late_crit: Vec<(f64, f64)>,
    pub(super) dot_bonus: Vec<Vec<(f64, Vec<usize>)>>,
    /// Miss that no hit removes, for spells with a hit of their own.
    pub(super) spell_miss_floor: f64,
    /// Mana per regeneration tick that one more full spirit adds (Spirit Tap, Dark Inspiration).
    pub(super) spirit_part: f64,
    pub(super) effect_damage: Vec<(f64, u32)>,
    /// Index of the passive damage over time that crits start (Ignite).
    pub(super) ignite: Option<usize>,
    /// Per ability: the chances a landed hit starts a spell state (Clearcasting, Fingers of Frost).
    pub(super) chances: Vec<SpellChances>,
    /// Per ability: cast time lost per Heating Up stack in percent and the most stacks; how long
    /// the stacks last.
    pub(super) heat: Vec<(f64, u32)>,
    pub(super) heat_max: u32,
    pub(super) heat_seconds: f64,
    /// Seconds Frozen (Frostbite) and Fingers of Frost last, and the spells it covers.
    pub(super) frozen_seconds: f64,
    pub(super) fof_seconds: f64,
    pub(super) fof_charges: u32,
    /// Winter's Chill: most stacks and seconds.
    pub(super) winters_chill_max: u32,
    pub(super) winters_chill_seconds: f64,
    /// Crit chance of all spells against a Frozen target (Shatter).
    pub(super) shatter: f64,
    /// Share of spell damage the target's resistance leaves.
    pub(super) resist_mult: f64,
    /// The ability whose stacks raise spell power (Arcane Blast).
    pub(super) stacking: Option<usize>,
}

/// The pet's white attack: `(base DPS + pet attack power / 14) x swing x modifiers`.
pub(super) struct PetModel {
    pub(super) base_dps: f64,
    /// Share of the higher of the hunter's ranged and melee attack power the pet gets.
    pub(super) ap_inheritance: f64,
    /// The hunter's melee attack power before buffs (the pet takes the higher of it and ranged).
    pub(super) melee_attack_power: f64,
    pub(super) swing_seconds: f64,
    pub(super) outcomes: crate::melee::Outcomes,
    pub(super) glance_low: f64,
    pub(super) glance_high: f64,
    pub(super) crit_mult: f64,
    /// Happiness, family and talent damage modifiers, multiplied.
    pub(super) damage_mult: f64,
    /// Frenzy: chance (0 to 1) on a crit, attack speed in percent, seconds.
    pub(super) frenzy: Option<(f64, f64, f64)>,
    /// Autocast abilities in priority order, the Focus pool, its regeneration a second
    /// (talents included) and the table of a yellow attack.
    pub(super) abilities: Vec<PetAbility>,
    pub(super) focus_max: f64,
    pub(super) focus_regen: f64,
    pub(super) special: crate::melee::Outcomes,
}

/// Claw or Bite: a damage range for a Focus cost, with a cooldown (0 for none).
pub(super) struct PetAbility {
    pub(super) name: String,
    pub(super) min: f64,
    pub(super) max: f64,
    pub(super) focus: f64,
    pub(super) cooldown: f64,
}

/// Melee weaving: the trip through the dead zone and the melee swing.
pub(super) struct WeaveModel {
    pub(super) weapon: Weapon,
    pub(super) outcomes: crate::melee::Outcomes,
    pub(super) glance_low: f64,
    pub(super) glance_high: f64,
    pub(super) attack_power: f64,
    pub(super) crit_mult: f64,
    /// Seconds from an Auto Shot to the swing and from the swing to being back
    /// at range (each: half the reaction time plus one way through the dead zone).
    pub(super) out_seconds: f64,
    pub(super) back_seconds: f64,
    /// The character's stats with the melee table, for the special-attack table of a
    /// weaving ability.
    pub(super) table_stats: Stats,
    /// Way back through the dead zone: yards, base run speed in yards a second, extra run
    /// speed in percent and half the reaction time.
    pub(super) dead_zone: f64,
    pub(super) run_speed: f64,
    pub(super) movement_percent: f64,
    pub(super) half_reaction: f64,
}

impl WeaveModel {
    /// Seconds to run back with `extra` percent more run speed.
    pub(super) fn back_with(&self, extra: f64) -> f64 {
        self.dead_zone / (self.run_speed * (1.0 + (self.movement_percent + extra) / 100.0))
            + self.half_reaction
    }
}

/// Shoot for a melee class: the ranged weapon on its own timer.
pub(super) struct ShootModel {
    pub(super) name: String,
    pub(super) weapon: Weapon,
    pub(super) ammo_dps: f64,
    pub(super) attack_power: f64,
    pub(super) crit_mult: f64,
    /// Miss chance from the ranged weapon's own skill.
    pub(super) miss_percent: f64,
    /// Crit Shoot does not get (a melee weapon stone).
    pub(super) melee_only_crit_percent: f64,
}

impl<'a> Model<'a> {
    pub(crate) fn new(data: &'a ClassData, c: &'a Character) -> Result<Self, String> {
        let f = &c.fight;
        if f.uptime
            .iter()
            .any(|w| !(w.damage_factor.is_finite() && w.damage_factor >= 0.0))
        {
            return Err("uptime damage factors must be 0 or more".into());
        }
        if f.uptime
            .windows(2)
            .any(|p| p[1].until_seconds < p[0].until_seconds)
        {
            return Err("uptime windows must be in time order".into());
        }
        // Upper limits keep a shared build file from running a browser tab for hours.
        if !(f.duration_seconds > 0.0 && f.duration_seconds <= 3600.0) {
            return Err("fight duration must be above 0 and at most 3600 seconds".into());
        }
        if f.targets
            .windows(2)
            .any(|p| p[1].until_seconds < p[0].until_seconds)
        {
            return Err("target windows must be in time order".into());
        }
        if !(0.0..=100.0).contains(&f.precast_percent) {
            return Err("precast_percent must be between 0 and 100".into());
        }
        if !(0.0..=2.0).contains(&f.reaction_seconds) {
            return Err("reaction_seconds must be between 0 and 2".into());
        }
        if !(1..=100_000).contains(&f.iterations) {
            return Err("iterations must be between 1 and 100000".into());
        }
        let stats = derive_stats(data, c)?;
        let mut add_stats: Vec<(u32, Stats)> = Vec::new();
        for a in f.uptime.iter().filter_map(|w| w.add.as_ref()) {
            if !(a.armor.is_finite() && a.armor >= 0.0) {
                return Err("an add's armor must be 0 or more".into());
            }
            if !add_stats.iter().any(|(d, _)| *d == a.level_diff) {
                let mut on_add = c.clone();
                on_add.target_level_diff = a.level_diff;
                add_stats.push((a.level_diff, derive_stats(data, &on_add)?));
            }
        }
        let mut used = Usage::default();
        used.add(&stats.gaps);
        let talents = talent_bonuses(data, c, &mut used)?;

        // Weapon poisons join the abilities after the rotation (older files list them in it).
        let coats = data.coatings(c);
        let mut names: Vec<String> = c.rotation.clone();
        if c.weapon_poisons.iter().any(Option::is_some) {
            if let Some(p) = c.rotation.iter().find(|id| data.is_weapon_proc(id)) {
                return Err(format!(
                    "{p} is a weapon poison: put it on a weapon (weapon_poisons), not in the rotation"
                ));
            }
            for p in coats.iter().flatten() {
                if !data.is_weapon_proc(p) {
                    return Err(format!("{p} is not a weapon poison of this class"));
                }
                if !names.contains(p) {
                    names.push(p.clone());
                }
            }
        }
        if let Some(d) = &c.demon {
            if !["imp", "succubus", "voidwalker", "felhunter"].contains(&d.as_str()) {
                return Err(format!("unknown demon: {d}"));
            }
            // The demon's spells cast themselves: they join the abilities, not the rotation.
            for (id, t) in &data.abilities {
                if t.value.autocast
                    && t.value.demon.as_deref() == Some(d.as_str())
                    && !names.contains(id)
                {
                    names.push(id.clone());
                }
            }
        }
        if c.demon.is_some()
            && c.demon_sacrificed.is_some()
            && c.talents.get("demonic_pact").copied().unwrap_or(0) == 0
        {
            return Err("summoning a demon cancels Demonic Sacrifice without Demonic Pact".into());
        }
        if let Some(d) = &c.demon_sacrificed {
            if !["imp", "succubus"].contains(&d.as_str()) {
                return Err(format!("a {d} cannot be sacrificed here: imp or succubus"));
            }
        }
        if c.gear_damage_percent > 0.0 {
            used.note(
                "set bonus: damage against a creature type",
                Status::Placeholder,
                "assumed to multiply all of the character's own damage, not item procs; not checked in game",
            );
        }
        // Passive effects (Ignite) join the abilities once their talent is taken.
        for (id, tagged) in &data.abilities {
            let a = &tagged.value;
            if a.passive
                && !names.contains(id)
                && a.talent
                    .as_ref()
                    .is_some_and(|t| c.talents.get(t).copied().unwrap_or(0) > 0)
            {
                names.push(id.clone());
            }
        }
        let mut abilities = Vec::new();
        let mut base_cost = Vec::new();
        let mut cost_talent = Vec::new();
        for name in &names {
            let tagged = data
                .abilities
                .get(name)
                .ok_or_else(|| format!("unknown ability in rotation: {name}"))?;
            if let Some(t) = &tagged.value.talent {
                if c.talents.get(t).copied().unwrap_or(0) == 0 {
                    continue; // talent not taken: the rotation skips the ability
                }
            }
            if !data.fits_form(c, &tagged.value) {
                continue; // another form's ability: the druid stays in its form
            }
            if !tagged.value.learned_at(c.level) {
                continue; // not learned yet: a leveling character skips it
            }
            let kinds = &tagged.value.requires_creature;
            if !kinds.is_empty() && !kinds.iter().any(|k| c.fight.is_creature(k)) {
                return Err(format!(
                    "{name} only hits {}: set the boss's creature type",
                    kinds.join(" or ")
                ));
            }
            let chosen = c.ability_ranks.get(name).copied();
            if let Some(r) = chosen {
                if !tagged.value.has_rank(r) || r > c.level {
                    return Err(format!(
                        "{name} has no rank learned at level {r} for a level {} character",
                        c.level
                    ));
                }
                // A lower rank keeps the attack power share of the top rank: not checked yet.
                let top = tagged.value.at_level(c.level);
                if top
                    .dot
                    .as_ref()
                    .is_some_and(|d| d.rap_total_coefficient > 0.0)
                    && tagged
                        .value
                        .ranks
                        .iter()
                        .any(|x| x.level > r && x.level <= c.level)
                {
                    used.note(
                        &format!("ability:{name}: attack power share of a lower rank"),
                        Status::Placeholder,
                        "assumed the same as the highest rank; not checked in game",
                    );
                }
            }
            let mut a = used
                .read(&format!("ability:{name}"), tagged)
                .at_rank(c.level, chosen);
            if a.mana_cost_base_percent > 0.0 {
                // A share of the base mana (race and level, before intellect).
                let base = c
                    .race
                    .as_ref()
                    .and_then(|r| data.races.get(r))
                    .and_then(|r| r.levels.get((c.level as usize).wrapping_sub(1)))
                    .map_or(stats.mana, |row| row[6]);
                a.mana_cost = a.mana_cost_base_percent / 100.0 * base;
            }
            base_cost.push(a.mana_cost);
            cost_talent.push(talents.mana_cost_percent(name));
            a.mana_cost = (a.mana_cost * (1.0 + talents.mana_cost_percent(name) / 100.0)).max(0.0);
            a.cast_time = (a.cast_time + talents.cast_time_seconds(name)).max(0.0);
            a.energy_cost = (a.energy_cost
                + talents.energy_cost(name)
                + c.gear_energy_cost.get(name).copied().unwrap_or(0.0))
            .max(0.0);
            a.rage_cost = (a.rage_cost + talents.rage_cost(name)).max(0.0);
            a.mana_gain *= 1.0 + talents.mana_gain_percent(name) / 100.0;
            a.cooldown = ((a.cooldown + talents.cooldown_seconds(name))
                * (1.0 + talents.cooldown_percent(name) / 100.0))
                .max(0.0);
            if talents.keeps_swing(name) {
                a.blocks_auto_shot = false;
                a.resets_auto_shot = false;
            }
            if a.cooldown_is_weapon_speed {
                a.cooldown = stats.attack_interval;
            }
            let imbue_boost = 1.0 + talents.weapon_proc_power_percent(name) / 100.0;
            if let Some(p) = a.weapon_proc.as_mut() {
                p.extra_attack_power *= imbue_boost;
                p.min_damage *= imbue_boost;
                p.max_damage *= imbue_boost;
            }
            if a.weapon_proc.is_none()
                && !a.passive
                && a.cooldown <= 0.0
                && !a.on_gcd
                && a.cast_time <= 0.0
                && !a.next_swing
            {
                return Err(format!(
                    "{name} needs a cooldown, a cast time or the global cooldown"
                ));
            }
            if let Some(d) = &a.dot {
                let shortest = if d.by_points.is_empty() {
                    d.duration
                } else {
                    d.by_points
                        .iter()
                        .map(|p| p.duration)
                        .fold(f64::INFINITY, f64::min)
                };
                if d.tick_interval <= 0.0 || shortest < d.tick_interval {
                    return Err(format!("{name} has an invalid damage-over-time"));
                }
            }
            abilities.push((name.clone(), a));
        }

        let armored = f.target_armor > 0.0
            || f.armor_ramp.iter().any(|s| s.armor > 0.0)
            || (!add_stats.is_empty()
                && f.uptime
                    .iter()
                    .any(|w| w.add.as_ref().is_some_and(|a| a.armor > 0.0)));
        // A caster's data has no armor values: nothing it casts meets armor.
        let armor_k = if armored && data.values.contains_key("armor_constant_base") {
            data.value(&mut used, "armor_constant_base")?
                + data.value(&mut used, "armor_constant_per_level")? * c.level as f64
        } else {
            0.0
        };
        let armor_ignore = [
            talents.armor_ignore_percent,
            talents.armor_ignore_percent - talents.hand_armor_ignore_percent[0]
                + talents.hand_armor_ignore_percent[1],
        ];
        let hands = |target_armor: f64| armor_factors(target_armor, armor_k, armor_ignore);
        // The raid debuffs the character's own armor debuff does not stack with.
        let armor_group = abilities
            .iter()
            .find_map(|(_, a)| a.armor_debuff.as_ref()?.exclusive.as_ref())
            .map(|g| {
                f.armor_groups
                    .iter()
                    .filter(|s| &s.group == g)
                    .map(|s| (s.at_seconds, s.armor))
                    .collect()
            })
            .unwrap_or_default();
        let armor_mult = hands(f.target_armor);
        let armor_ramp = f
            .armor_ramp
            .iter()
            .map(|s| (s.until_seconds, hands(s.armor)))
            .collect();
        let off_crit_delta = talents.hand_crit_percent[1] - talents.hand_crit_percent[0];
        let base_crit = data.value(&mut used, "crit_damage_multiplier")?;
        let sources: Vec<&str> = std::iter::once(data.auto_attack.name.as_str())
            .chain(abilities.iter().map(|(n, _)| n.as_str()))
            .collect();
        let damage_mult = sources
            .iter()
            .map(|s| talents.damage_multiplier(s) * (1.0 + c.gear_damage_percent / 100.0))
            .collect();
        // A druid's spells crit for less than its melee attacks.
        let spell_crit = if data.values.contains_key("spell_crit_damage_multiplier") {
            data.value(&mut used, "spell_crit_damage_multiplier")?
        } else {
            base_crit
        };
        let crit_mult: Vec<f64> = sources
            .iter()
            .enumerate()
            .map(|(k, s)| {
                // Judgement of Command rolls the melee table, so it crits for the melee multiplier.
                let base = if k > 0
                    && !abilities[k - 1].1.melee_table
                    && (abilities[k - 1].1.spell
                        || abilities[k - 1].1.melee_spell
                        || abilities[k - 1].1.school.is_some())
                {
                    spell_crit
                } else {
                    base_crit
                };
                base + talents.crit_damage_percent(s) / 100.0 * (base - 1.0)
            })
            .collect();
        // Periodic ticks of spells crit for their own multiplier when the data has one.
        let dot_crit_mult = match data.values.contains_key("dot_crit_damage_multiplier") {
            true => {
                let base = data.value(&mut used, "dot_crit_damage_multiplier")?;
                sources
                    .iter()
                    .map(|s| base + talents.crit_damage_percent(s) / 100.0 * (base - 1.0))
                    .collect()
            }
            false => crit_mult.clone(),
        };
        let spell_crit_bonus = (c.gear_spell_crit_percent
            - data
                .values
                .get("crit_gear_suppression_per_level")
                .map_or(0.0, |v| v.value)
                * c.target_level_diff as f64)
            .max(0.0);
        let overload = abilities
            .iter()
            .map(|(n, _)| talents.overload_percent(n))
            .collect();
        let maelstrom = match talents.maelstrom {
            Some((per_minute, damage_percent_per_stack)) => abilities
                .iter()
                .position(|(n, _)| n == "lightning_bolt")
                .map(|spell| -> Result<MaelstromModel, String> {
                    Ok(MaelstromModel {
                        per_minute,
                        damage_percent_per_stack,
                        cost_percent_per_stack: data
                            .value(&mut used, "maelstrom_cost_percent_per_stack")?,
                        max_stacks: data.value(&mut used, "maelstrom_max_stacks")? as u32,
                        seconds: data.value(&mut used, "maelstrom_seconds")?,
                        spell,
                    })
                })
                .transpose()?,
            None => None,
        };
        // Spell miss chance against the target's level, lowered by hit (the same hit as melee).
        let spell_miss = if abilities.iter().any(|(_, a)| a.melee_spell) {
            let row = c.target_level_diff.min(3);
            let base = data.value(&mut used, &format!("spell_miss_percent_diff_{row}"))?;
            // The floor no hit removes, as for the other casters.
            let floor = data.value(&mut used, "spell_miss_floor_percent")?.min(base);
            (base - stats.hit_percent - talents.spell_hit_percent("")).max(floor)
        } else {
            0.0
        };
        // Casters have no attack power values: nothing reads them.
        let rap_divisor = if data.values.contains_key("rap_damage_divisor") {
            data.value(&mut used, "rap_damage_divisor")?
        } else {
            1.0
        };
        let gcd = if abilities.iter().any(|(_, a)| a.on_gcd) {
            // A form can have its own global cooldown (Dire Bear Form: `bear_gcd_seconds`).
            let form = c.form.as_ref().map(|f| format!("{f}_gcd_seconds"));
            match form.filter(|k| data.values.contains_key(k)) {
                Some(k) => data.value(&mut used, &k)?,
                None => data.value(&mut used, "gcd_seconds")?,
            }
        } else {
            0.0
        };
        let ids = |keep: fn(&Ability) -> bool| -> Vec<usize> {
            (0..abilities.len())
                .filter(|&i| keep(&abilities[i].1))
                .collect()
        };
        let buffs = ids(|a| a.buff.is_some());
        let autocast = ids(|a| a.autocast);
        let castable = ids(|a| !a.passive && !a.weave && !a.autocast && a.weapon_proc.is_none())
            .into_iter()
            .map(|i| (i, abilities[i].1.on_gcd))
            .collect();
        let gcd_of: Vec<f64> = abilities
            .iter()
            .map(|(n, _)| (gcd + talents.gcd_seconds(n)).max(0.0))
            .collect();
        let home_stance = c.stance.as_deref().unwrap_or("berserker");
        let dance: Vec<bool> = abilities
            .iter()
            .map(|(_, a)| !a.stances.is_empty() && !a.stances.iter().any(|s| s == home_stance))
            .collect();
        let rage_retained = if data.values.contains_key("stance_rage_retained") {
            data.value(&mut used, "stance_rage_retained")? + talents.rage_retained
        } else {
            0.0
        };
        let window_chances = talents
            .window_chances
            .iter()
            .filter_map(|(name, chance, dot)| {
                let at = abilities.iter().position(|(n, _)| n == name)?;
                // A damage over time the rotation does not cast is never on the target.
                let dot = match dot {
                    Some(d) => Some(abilities.iter().position(|(n, _)| n == d)?),
                    None => None,
                };
                Some((at, *chance, dot))
            })
            .collect();
        // Classes without mana (energy classes) leave the mana values out.
        let (mana_tick, spirit_tick, five_second_rule, regen_cap_percent) =
            if data.values.contains_key("mana_tick_seconds") {
                let mana_tick = data.value(&mut used, "mana_tick_seconds")?;
                if !(mana_tick > 0.0) {
                    return Err("mana_tick_seconds must be above 0".into());
                }
                // Classic: spirit gives base + per_spirit x spirit mana every 2 s.
                let base = data.value(&mut used, "spirit_regen_base")?;
                let per = data.value(&mut used, "spirit_regen_per_spirit")?;
                // Below the threshold the game uses spirit x rate and no base (AskMrRobot).
                let low = spirit_regen_low(data, &mut used, stats.spirit)?;
                let spirit_tick = low.map_or(base + per * stats.spirit, |rate| rate * stats.spirit)
                    * mana_tick
                    / 2.0;
                (
                    mana_tick,
                    spirit_tick,
                    data.value(&mut used, "five_second_rule_seconds")?,
                    data.value(&mut used, "regen_while_casting_cap_percent")?,
                )
            } else {
                (f64::INFINITY, 0.0, 0.0, 0.0)
            };
        let (energy_max, energy_per_tick, energy_tick) = stats
            .energy
            .as_ref()
            .map_or((0.0, 0.0, f64::INFINITY), |e| {
                (e.max, e.per_tick, e.tick_seconds)
            });
        if energy_max > 0.0 && !(energy_tick > 0.0) {
            return Err("energy_tick_seconds must be above 0".into());
        }
        if energy_max > 0.0
            && c.fight
                .energy_tick_phase
                .is_some_and(|p| !(p > 0.0 && p <= energy_tick))
        {
            return Err("energy_tick_phase must be above 0 and at most the energy tick".into());
        }
        let combo_max = if data.values.contains_key("combo_points_max") {
            data.value(&mut used, "combo_points_max")? as u32
        } else {
            0
        };
        let min_combo = abilities
            .iter()
            .map(|(n, _)| {
                c.rotation_conditions
                    .get(n)
                    .and_then(|k| k.min_combo_points)
                    .or_else(|| c.min_combo_points.get(n).copied())
                    .unwrap_or(5)
                    .clamp(1, combo_max.max(1))
            })
            .collect();
        let target_limits = abilities
            .iter()
            .map(|(n, _)| {
                c.rotation_conditions.get(n).map_or((1, u32::MAX), |k| {
                    (
                        k.min_targets.unwrap_or(1),
                        k.max_targets.unwrap_or(u32::MAX),
                    )
                })
            })
            .collect();
        let has_finisher = abilities.iter().any(|(_, a)| a.finisher);
        let duration_mult = abilities
            .iter()
            .map(|(n, _)| 1.0 + talents.duration_percent(n) / 100.0)
            .collect();
        let coat = |h: usize| {
            coats[h]
                .as_ref()
                .and_then(|p| abilities.iter().position(|(n, _)| n == p))
        };
        let dual =
            c.off_hand.is_some() || stats.melee.as_ref().is_some_and(|m| m.off_hand.is_some());
        let poisons = if dual {
            [coat(0), coat(1)]
        } else {
            [coat(0); 2]
        };
        // A ranged class has only its ranged weapon's procs.
        // A proc with a creature type and no attack power for it (Demonslaying) fires
        // only against that creature type.
        let procs: Vec<OnHitProc> = c
            .procs
            .iter()
            .filter(|p| stats.melee.is_some() || p.ranged_only || p.auto_shot)
            .filter(|p| {
                p.creature_attack_power > 0.0
                    || p.creature.as_deref().is_none_or(|k| c.fight.is_creature(k))
            })
            .cloned()
            .collect();
        // A Strength buff counts as the attack power the same Strength gives on
        // the character sheet (talents and raid buffs that scale Strength included).
        let strength_ap = |strength: f64| -> Result<f64, String> {
            if strength > 0.0 {
                let mut more = c.clone();
                more.strength += strength;
                Ok(derive_stats(data, &more)?.attack_power - stats.attack_power)
            } else {
                Ok(0.0)
            }
        };
        let mut proc_attack_power = Vec::with_capacity(procs.len());
        for p in &procs {
            let creature = if p
                .creature
                .as_deref()
                .is_some_and(|k| c.fight.is_creature(k))
            {
                p.creature_attack_power
            } else {
                0.0
            };
            proc_attack_power.push(p.attack_power + creature + strength_ap(p.strength)?);
        }
        let uses = c.uses.clone();
        // Agility and crit chance count as the sheet counts them (talents and caps included).
        let mut use_attack_power = Vec::with_capacity(uses.len());
        let mut use_crit = Vec::with_capacity(uses.len());
        for u in &uses {
            let mut more = c.clone();
            more.strength += u.strength;
            more.agility += u.agility;
            more.gear_crit_percent += u.crit_percent;
            let s = derive_stats(data, &more)?;
            use_attack_power.push(u.attack_power + s.attack_power - stats.attack_power);
            use_crit.push(s.crit_percent - stats.crit_percent);
        }
        if let Some((n, _)) = abilities.iter().find(|(_, a)| {
            a.dot
                .as_ref()
                .is_some_and(|d| !d.by_points.is_empty() && (d.by_points.len() as u32) < combo_max)
        }) {
            return Err(format!(
                "{n} needs a damage-over-time entry per combo point"
            ));
        }
        let duration_bonus = abilities
            .iter()
            .map(|(n, _)| talents.duration_seconds(n))
            .collect();
        let energy_gain = abilities
            .iter()
            .map(|(n, a)| a.energy_gain + talents.energy_gain(n))
            .collect();
        let rage_gain = abilities
            .iter()
            .map(|(n, a)| a.rage_gain + talents.rage_gain(n))
            .collect();
        let starts_stealthed = data
            .values
            .contains_key("starts_stealthed")
            .then(|| data.value(&mut used, "starts_stealthed"))
            .transpose()?
            .is_some_and(|v| v >= 0.5);
        let opener_discount =
            if starts_stealthed && data.values.contains_key("poised_energy_discount") {
                data.value(&mut used, "poised_energy_discount")? + talents.opener_energy_discount
            } else {
                0.0
            };
        let off_hand_dagger = stats
            .melee
            .as_ref()
            .and_then(|m| m.off_hand.as_ref())
            .is_some_and(|w| w.dagger);
        let rap_norm = if data.values.contains_key("rap_normalized_speed") {
            data.value(&mut used, "rap_normalized_speed")?
        } else {
            1.0
        };
        let off_hand_norm_speed =
            if off_hand_dagger && data.values.contains_key("rap_normalized_speed_dagger") {
                data.value(&mut used, "rap_normalized_speed_dagger")?
            } else {
                rap_norm
            };
        let crit_bonus = abilities
            .iter()
            .map(|(n, a)| {
                talents.crit_bonus_percent(n) + if a.off_hand { off_crit_delta } else { 0.0 }
            })
            .collect();
        // A demon's spells use a share of the warlock's spell damage (placeholder, Classic).
        let demon_share = if abilities.iter().any(|(_, a)| a.autocast) {
            data.value(&mut used, "demon_spell_power_percent")? / 100.0
        } else {
            1.0
        };
        let sp_adjust: Vec<f64> = abilities
            .iter()
            .map(|(_, a)| {
                // A spell of two schools (Frostfire Bolt) takes the higher one (an assumption).
                // A shaman's spells name only their damage school.
                let school = [
                    a.school.as_ref().or(a.damage_school.as_ref()),
                    a.also_school.as_ref(),
                ]
                .into_iter()
                .flatten()
                .filter_map(|s| c.gear_school_spell_power.get(s).copied())
                .fold(0.0, f64::max);
                // A demon's spells use a share of the warlock's gear spell power; the
                // talents' spell damage (Demonic Knowledge) is whole.
                if a.autocast {
                    school * demon_share
                        - (stats.spell_power - talents.spell_damage) * (1.0 - demon_share)
                } else {
                    school
                }
            })
            .collect();
        let direct_bonus = abilities
            .iter()
            .map(|(n, _)| 1.0 + talents.direct_damage_percent(n) / 100.0)
            .collect();
        let keep_dot = abilities
            .iter()
            .map(|(n, _)| talents.keep_dot_chance(n))
            .collect();
        let execute_damage = abilities
            .iter()
            .map(|(n, _)| {
                talents
                    .execute_damage(n)
                    .into_iter()
                    .map(|(share, pct)| (f.duration_seconds * (1.0 - share / 100.0), pct))
                    .collect()
            })
            .collect();
        let index = |name: &String| abilities.iter().position(|(n, _)| n == name);
        let per_dot = abilities
            .iter()
            .map(|(n, _)| {
                talents.per_dot_damage(n).map(|(pct, dots, cap)| {
                    (pct, dots.iter().filter_map(&index).collect::<Vec<_>>(), cap)
                })
            })
            .collect();
        let trance_chance: Vec<f64> = abilities
            .iter()
            .map(|(n, _)| {
                talents
                    .shadow_trance
                    .iter()
                    .filter(|(_, list)| list.contains(n))
                    .map(|(p, _)| p)
                    .sum()
            })
            .collect();
        let trance_ability = if trance_chance.iter().any(|&p| p > 0.0) {
            abilities.iter().position(|(n, _)| n == "shadow_bolt")
        } else {
            None
        };
        let combo_on_crit = abilities
            .iter()
            .map(|(n, a)| {
                if a.combo_points > 0 {
                    talents.combo_on_crit_percent(n)
                } else {
                    0.0
                }
            })
            .collect();
        let combo_refund = abilities
            .iter()
            .map(|(n, a)| {
                if a.finisher {
                    talents.combo_refund(n)
                } else {
                    (5, 0)
                }
            })
            .collect();
        let kill_crit = abilities
            .iter()
            .map(|(n, _)| talents.kill_crit(n))
            .collect();
        let kill_damage = abilities
            .iter()
            .map(|(n, _)| talents.kill_damage(n))
            .collect();
        let enable = abilities
            .iter()
            .map(|(n, _)| talents.marked_enable(n))
            .collect();
        let hit_bleed = abilities
            .iter()
            .map(|(n, _)| talents.bleed_on_hit_percent(n))
            .collect();
        let mark_index = abilities.iter().position(|(n, _)| n == "hunters_mark");
        let combo_on_hit = abilities
            .iter()
            .map(|(n, _)| talents.combo_on_hit(n))
            .collect();
        let bleeding_percent = abilities
            .iter()
            .map(|(n, _)| talents.bleeding_damage_percent(n))
            .collect();
        let max_energy_use = abilities
            .iter()
            .map(|(n, _)| {
                c.rotation_conditions
                    .get(n)
                    .and_then(|k| k.max_energy)
                    .unwrap_or(f64::INFINITY)
            })
            .collect();
        let index_of =
            |entry: &str, field: &str, id: &Option<String>| -> Result<Option<usize>, String> {
                match id {
                    None => Ok(None),
                    Some(id) => abilities
                        .iter()
                        .position(|(n, _)| n == id)
                        .map(Some)
                        .ok_or_else(|| {
                            format!(
                                "rotation condition {field} of {entry}: {id} is not in the rotation"
                            )
                        }),
                }
            };
        let mut gates = abilities
            .iter()
            .map(|(n, _)| {
                let Some(k) = c.rotation_conditions.get(n) else {
                    return Ok(Gate {
                        max_combo: u32::MAX,
                        max_mana_percent: f64::INFINITY,
                        ..Gate::default()
                    });
                };
                Ok(Gate {
                    min_energy: k.min_energy.unwrap_or(0.0),
                    min_rage: k.min_rage.unwrap_or(0.0),
                    min_combo: k.min_combo_points.unwrap_or(0),
                    max_combo: k.max_combo_points.unwrap_or(u32::MAX),
                    min_mana_percent: k.min_mana_percent.unwrap_or(0.0),
                    max_mana_percent: k.max_mana_percent.unwrap_or(f64::INFINITY),
                    refresh_below: k.refresh_below.unwrap_or(0.0).max(0.0),
                    min_charges: k.min_charges.unwrap_or(0),
                    buff_up: index_of(n, "buff_up", &k.buff_up)?,
                    buff_down: index_of(n, "buff_down", &k.buff_down)?,
                    ready: index_of(n, "ready", &k.ready)?,
                    not_ready: index_of(n, "not_ready", &k.not_ready)?,
                    status: k
                        .status
                        .as_deref()
                        .map(|x| parse_status(n, x))
                        .transpose()?,
                    status_down: k
                        .status_down
                        .as_deref()
                        .map(|x| parse_status(n, x))
                        .transpose()?,
                })
            })
            .collect::<Result<Vec<_>, String>>()?;
        // A Judgement waits for its Seal, which must be in the rotation too.
        for (i, (n, a)) in abilities.iter().enumerate() {
            if let Some(seal) = &a.requires_seal {
                let j = abilities
                    .iter()
                    .position(|(m, _)| m == seal)
                    .ok_or_else(|| format!("{n} needs {seal} in the rotation"))?;
                if gates[i].buff_up.is_none() {
                    gates[i].buff_up = Some(j);
                }
            }
        }
        // Sanctified Judgement: a share of the judged Seal's cost, by chance.
        let judgement_mana: Vec<(f64, f64)> = abilities
            .iter()
            .map(|(n, a)| {
                let seal_cost = a
                    .requires_seal
                    .as_ref()
                    .and_then(|s| abilities.iter().find(|(m, _)| m == s))
                    .map_or(0.0, |(_, s)| s.mana_cost);
                let (chance, share) = talents.judgement_mana(n);
                (chance, share / 100.0 * seal_cost)
            })
            .collect();
        // An energy user (a druid in Cat Form) has no rage.
        let rage_max = if data.values.contains_key("rage_max") && energy_max <= 0.0 {
            data.value(&mut used, "rage_max")?
        } else {
            0.0
        };
        // Classic: rage = damage x 7.5 / c, with c = 0.0091107836 L^2 + 3.225598133 L + 4.2652911.
        let rage_per_damage = if rage_max > 0.0 {
            let l = c.level as f64;
            data.value(&mut used, "rage_from_damage_dealt")?
                / (data.value(&mut used, "rage_conversion_per_level_squared")? * l * l
                    + data.value(&mut used, "rage_conversion_per_level")? * l
                    + data.value(&mut used, "rage_conversion_base")?)
        } else {
            0.0
        };
        let crit_rage_mult = if rage_max > 0.0 && data.values.contains_key("bear_crit_rage_percent")
        {
            1.0 + data.value(&mut used, "bear_crit_rage_percent")? / 100.0
        } else {
            1.0
        };
        let usable_from = abilities
            .iter()
            .map(|(_, a)| {
                a.below_health_percent.map_or(f64::NEG_INFINITY, |p| {
                    f.duration_seconds * (1.0 - p / 100.0)
                })
            })
            .collect();
        let stats_melee_norm = stats.melee.as_ref().map(|m| m.normalized_speed);
        let ranged_ok = abilities
            .iter()
            .map(|(_, a)| a.ranged.unwrap_or(data.auto_attack.ranged))
            .collect();
        let shoot = match (&data.shoot, &c.ranged_weapon) {
            (Some(sh), Some(w))
                if !data.auto_attack.ranged
                    && f.uptime.iter().any(|x| x.access() == Access::Ranged) =>
            {
                let attack_power = data.value(&mut used, "shoot_rap_per_level")? * c.level as f64
                    + data.value(&mut used, "shoot_rap_per_agility")? * stats.agility
                    + data.value(&mut used, "shoot_rap_offset")?
                    + c.gear_attack_power
                    - c.melee_only_attack_power
                    + c.ranged_only_attack_power;
                // The melee table's special-attack miss, from the ranged weapon's skill.
                let skill = c.ranged_weapon_skill.unwrap_or(c.weapon_skill);
                let miss_percent = if skill == c.weapon_skill {
                    stats.miss_percent
                } else {
                    melee_table(data, c, skill, stats.hit_percent, false, &mut used)?.miss_percent
                };
                Some(ShootModel {
                    miss_percent,
                    name: sh.name.clone(),
                    weapon: w.clone(),
                    // Thrown weapons need no ammo.
                    ammo_dps: if w.kind == "thrown" { 0.0 } else { c.ammo_dps },
                    attack_power: attack_power.max(0.0),
                    crit_mult: base_crit,
                    melee_only_crit_percent: c.melee_only_crit_percent,
                })
            }
            _ => None,
        };
        let weave = match &c.weave {
            Some(_) if !data.auto_attack.ranged => {
                return Err("melee weaving is for ranged classes".into());
            }
            Some(w) => {
                let skill = c.weapon_skill;
                let table = melee_table(data, c, skill, stats.hit_percent, false, &mut used)?;
                let mut v = |name: &str| data.value(&mut used, name);
                let attack_power = v("map_per_level")? * c.level as f64
                    + v("map_per_strength")? * stats.strength
                    + v("map_per_agility")? * stats.agility
                    + v("map_offset")?
                    + c.gear_attack_power;
                let run_speed = v("weave_run_speed_yards")?;
                let dead_zone = v("weave_dead_zone_yards")?;
                let half_reaction = v("weave_reaction_seconds")? / 2.0;
                let speed = run_speed * (1.0 + w.movement_speed_percent / 100.0);
                let leg = dead_zone / speed + half_reaction;
                let ws = with_melee_table(&stats, &table);
                Some(WeaveModel {
                    table_stats: ws.clone(),
                    dead_zone,
                    run_speed,
                    movement_percent: w.movement_speed_percent,
                    half_reaction,
                    weapon: w.weapon.clone(),
                    outcomes: ws.outcomes(true).expect("melee table set above"),
                    glance_low: table.glance_low,
                    glance_high: table.glance_high,
                    attack_power: attack_power.max(0.0),
                    crit_mult: base_crit,
                    out_seconds: leg,
                    back_seconds: leg,
                })
            }
            None => None,
        };
        if weave.is_none()
            && let Some((name, _)) = abilities.iter().find(|(_, a)| a.weave)
        {
            return Err(format!("{name} is a melee ability: set a melee weave"));
        }
        let pet = match &c.pet {
            None => None,
            Some(p) => {
                if c.talents.get("lone_wolf").is_some_and(|&r| r > 0) {
                    return Err("Lone Wolf needs a hunter without a pet".into());
                }
                if !data.auto_attack.ranged {
                    return Err("pets are for hunters".into());
                }
                let table =
                    melee_table(data, c, c.weapon_skill, stats.hit_percent, false, &mut used)?;
                let mut v = |name: &str| data.value(&mut used, name);
                let family = format!("pet_family_damage_{}", p.family);
                let happiness = format!("pet_happiness_{}", p.happiness);
                if !data.values.contains_key(&family) {
                    return Err(format!("unknown pet family: {}", p.family));
                }
                if !data.values.contains_key(&happiness) {
                    return Err(format!("unknown pet happiness: {}", p.happiness));
                }
                let base_dps = pet_base_dps(c.level, &mut v)?;
                let melee_attack_power = (v("map_per_level")? * c.level as f64
                    + v("map_per_strength")? * stats.strength
                    + v("map_per_agility")? * stats.agility
                    + v("map_offset")?
                    + c.gear_attack_power)
                    .max(0.0);
                let ws = with_melee_table(&stats, &table);
                // Ferocity and the other pet crit effects add to the hunter's crit.
                let outcomes = ws
                    .outcomes_with_crit(true, false, talents.crit_bonus_percent("pet"))
                    .expect("melee table set above");
                let special = ws
                    .outcomes_with_crit(false, false, talents.crit_bonus_percent("pet"))
                    .expect("melee table set above");
                let mut pet_abilities: Vec<PetAbility> = Vec::new();
                for id in &p.abilities {
                    if pet_abilities.iter().any(|a| a.name == format!("Pet {id}")) {
                        return Err(format!("the pet's {id} is listed twice"));
                    }
                    let (min, max, focus) = match id.as_str() {
                        "claw" | "bite" => (
                            v(&format!("pet_{id}_min"))?,
                            v(&format!("pet_{id}_max"))?,
                            v(&format!("pet_{id}_focus"))?,
                        ),
                        _ => return Err(format!("unknown pet ability: {id}")),
                    };
                    pet_abilities.push(PetAbility {
                        name: format!("Pet {id}"),
                        min,
                        max,
                        focus,
                        cooldown: if id == "bite" {
                            v("pet_bite_cooldown")?
                        } else {
                            0.0
                        },
                    });
                }
                let focus_max = v("pet_focus_max")?;
                let focus_regen =
                    v("pet_focus_regen")? * (1.0 + talents.pet_focus_regen_percent() / 100.0);
                Some(PetModel {
                    base_dps,
                    ap_inheritance: v("pet_ap_inheritance")?,
                    melee_attack_power,
                    swing_seconds: match p.swing_seconds {
                        Some(x) if x > 0.0 => x,
                        Some(_) => return Err("the pet's swing time must be above 0".into()),
                        None => v("pet_swing_seconds")?,
                    },
                    outcomes,
                    glance_low: table.glance_low,
                    glance_high: table.glance_high,
                    crit_mult: v("pet_crit_damage_multiplier")?,
                    damage_mult: v(&happiness)? * v(&family)? * talents.damage_multiplier("pet"),
                    frenzy: talents
                        .triggered
                        .iter()
                        .find(|e| e.kind == EffectKind::PetFrenzy)
                        .map(|e| (e.chance, e.amount, e.trigger.seconds)),
                    abilities: pet_abilities,
                    focus_max,
                    focus_regen,
                    special,
                })
            }
        };
        let crit_dot = abilities
            .iter()
            .map(|(n, _)| talents.crit_dot_percent(n))
            .collect();
        let mana_refund = abilities
            .iter()
            .map(|(n, _)| talents.crit_mana_refund_percent(n))
            .collect();
        let vuln_chance = abilities
            .iter()
            .map(|(n, _)| talents.debuff_chance_percent(n))
            .collect();
        let keeps_energy = abilities
            .iter()
            .map(|(n, _)| talents.keeps_energy(n))
            .collect();
        let periodic_mult = abilities
            .iter()
            .map(|(n, _)| 1.0 + talents.periodic_damage_percent(n) / 100.0)
            .collect();
        let charges_grant = abilities
            .iter()
            .map(|(n, _)| talents.charges_granted(n))
            .collect();
        let charged_cast = abilities
            .iter()
            .map(|(n, _)| talents.charged_cast_seconds(n))
            .collect();
        let hit_bonus = abilities
            .iter()
            .map(|(n, _)| talents.spell_hit_percent(n))
            .collect();
        let late_crit = abilities
            .iter()
            .map(|(n, _)| {
                let (v, p) = talents.late_crit(n);
                (v, f.duration_seconds * (1.0 - p / 100.0))
            })
            .collect();
        let dot_bonus = abilities
            .iter()
            .map(|(n, _)| {
                talents
                    .damage_while_dot(n)
                    .into_iter()
                    .map(|(v, names)| {
                        let idx = names
                            .iter()
                            .filter_map(|x| abilities.iter().position(|(m, _)| m == x))
                            .collect();
                        (v, idx)
                    })
                    .collect()
            })
            .collect();
        let spirit_part = if data.values.contains_key("spirit_regen_per_spirit") {
            let per = match spirit_regen_low(data, &mut used, stats.spirit)? {
                Some(rate) => rate,
                None => data.value(&mut used, "spirit_regen_per_spirit")?,
            };
            per * stats.spirit * mana_tick / 2.0
        } else {
            0.0
        };
        let tick_growth = abilities
            .iter()
            .map(|(n, _)| talents.tick_growth_percent(n))
            .collect();
        let effect_damage = abilities
            .iter()
            .map(|(n, _)| talents.damage_per_effect(n))
            .collect();
        let ignite = abilities
            .iter()
            .position(|(_, a)| a.passive && a.dot.is_some());
        let chances = abilities
            .iter()
            .map(|(n, _)| SpellChances {
                clearcast: talents.status_chance_percent("clearcast", n),
                barrage: talents.status_chance_percent("missile_barrage", n),
                frozen: talents.status_chance_percent("frozen", n),
                fof: talents.status_chance_percent("fingers_of_frost", n),
                winters_chill: talents.status_chance_percent("winters_chill", n),
                winters_chill_fof: talents.status_chance_percent("winters_chill_fof", n),
                heat_crit: talents.status_chance_percent("heating_up", n),
                heat_hit: talents.status_chance_percent("heating_up_hit", n),
            })
            .collect();
        let heat: Vec<(f64, u32)> = abilities
            .iter()
            .map(|(n, _)| talents.cast_time_stacks(n))
            .collect();
        let heat_max = heat.iter().map(|h| h.1).max().unwrap_or(0);
        // Resistance: the Classic average, 0.75 x resistance / (5 x caster level), after the
        // points the caster ignores (Arcane Subtlety).
        let resist = (c.target_spell_resistance - talents.resistance_penetration).max(0.0);
        let resist_mult = 1.0 - 0.75 * resist / (5.0 * c.level as f64);
        let stacking = abilities.iter().position(|(_, a)| a.stacking.is_some());
        Ok(Self {
            fight: f,
            stats,
            add_stats,
            on_add: Cell::new(None),
            use_crit_now: Cell::new(0.0),
            melee_crit_now: Cell::new(0.0),
            auto: &data.auto_attack,
            abilities,
            crit_mult,
            dot_crit_mult,
            damage_mult,
            gear_damage_factor: 1.0 + c.gear_damage_percent / 100.0,
            armor_mult,
            armor_ramp,
            armor_k,
            armor_ignore,
            armor_group,
            off_crit_delta,
            rap_divisor,
            gcd,
            mana_tick,
            spirit_tick,
            mp5_tick: if mana_tick.is_finite() {
                c.mp5 * mana_tick / 5.0
            } else {
                0.0
            },
            five_second_rule,
            regen_cap_percent,
            regen_while_casting_percent: talents.regen_while_casting_percent,
            spell_miss,
            spell_crit_bonus,
            overload,
            clearcast_percent: talents.clearcasting_percent,
            maelstrom,
            triggered: talents
                .triggered
                .iter()
                .filter(|e| e.kind != EffectKind::PetFrenzy)
                .cloned()
                .collect(),
            rap_norm_speed: stats_melee_norm.unwrap_or(rap_norm),
            energy_max,
            energy_per_tick,
            energy_tick,
            combo_max,
            min_combo,
            target_limits,
            has_finisher,
            duration_mult,
            poisons,
            duration_bonus,
            energy_gain,
            rage_gain,
            starts_stealthed,
            opener_discount,
            poison_chance_bonus: talents.poison_chance_percent,
            poison_damage_bonus: talents.poison_damage_percent,
            off_hand_norm_speed,
            crit_bonus,
            sp_adjust,
            direct_bonus,
            keep_dot,
            execute_damage,
            per_dot,
            trance_chance,
            trance_ability,
            combo_on_crit,
            combo_refund,
            bleeding_percent,
            spare_energy: Cell::new(0.0),
            kill_crit,
            kill_damage,
            enable,
            hit_bleed,
            mark_index,
            kills: f.kill_times(),
            combo_on_hit,
            max_energy_use,
            gates,
            finisher_combo_percent: talents.finisher_combo_percent,
            finisher_energy: talents.finisher_energy.clone(),
            hand_extra_attack: talents.hand_extra_attack_percent,
            gcd_of,
            buffs,
            autocast,
            castable,
            dance,
            rage_retained,
            shield: c.shield,
            damage_when_hit: talents.damage_when_hit.clone(),
            window_chances,
            rage_max,
            rage_per_damage,
            off_hand_rage_mult: 1.0 + talents.off_hand_rage_percent / 100.0,
            rage_on_hit: talents.rage_on_hit.clone(),
            rage_on_crit: talents.rage_on_crit.clone(),
            crit_rage_mult,
            rage_per_interval: talents.rage_per_interval.clone(),
            flurry: talents
                .swing_haste_on_crit
                .map(|(p, swings)| (1.0 + p / 100.0, swings)),
            bleed_on_crit: talents.bleed_on_crit,
            buff_damage: Cell::new(1.0),
            physical_buff: Cell::new(1.0),
            vengeance: talents.stacking_damage,
            unsealed: talents.stored_seals,
            spell_hit: talents.spell_hit_percent(""),
            judgement_mana,
            ground_percent: talents.ground_spell_damage_percent(),
            spell_bonus: Cell::new(0.0),
            ground_factor: Cell::new(1.0),
            rage_bonus: Cell::new(0.0),
            usable_from,
            ranged_ok,
            auto_on: c.form.as_deref() != Some("moonkin")
                && !(data.values.contains_key("auto_attack_enabled")
                    && data.value(&mut used, "auto_attack_enabled")? < 0.5),
            magic_taken: c.target_magic_damage_percent,
            crit_dot,
            mana_refund,
            keeps_energy,
            periodic_mult,
            charges_grant,
            charged_cast,
            grace: talents.spell_haste_on_crit,
            rage_on_shift: talents.rage_on_shift.clone(),
            vuln_chance,
            tick_growth,
            hit_bonus,
            late_crit,
            dot_bonus,
            spell_miss_floor: data
                .values
                .get("spell_min_miss_percent")
                .map_or(0.0, |v| v.value),
            spirit_part,
            effect_damage,
            ignite,
            chances,
            heat,
            heat_max,
            heat_seconds: talents.status_seconds("heating_up"),
            frozen_seconds: talents.status_seconds("frozen"),
            fof_seconds: talents.status_seconds("fingers_of_frost"),
            fof_charges: talents.status_amount("fingers_of_frost") as u32,
            winters_chill_max: talents.status_magnitude("winters_chill").max(1.0) as u32,
            winters_chill_seconds: talents.status_seconds("winters_chill"),
            shatter: talents.frozen_crit_percent,
            resist_mult,
            stacking,
            base_cost,
            cost_talent,
            gaps: {
                let mut g = used.into_gaps();
                if let Some(sh) = &shoot {
                    g.push(Gap {
                        name: format!("ability:{}", sh.name),
                        status: Status::Placeholder,
                        source: "Classic: one shot per ranged weapon speed, miss and crit \
                                 only, no poisons, only the ranged weapon's procs (Forever not checked)"
                            .into(),
                    });
                }
                if pet.is_some() {
                    g.push(Gap {
                        name: "ability:Pet".into(),
                        status: Status::Placeholder,
                        source: "the pet's white attack, and Claw and Bite when set (rank 8 \
                                 assumed; each is tried at the pet's attack times, not on its own \
                                 clock), no family ability, no pet strength or agility, the \
                                 hunter's crit and hit as the pet's, a Classic melee table \
                                 (Forever not checked)"
                            .into(),
                    });
                }
                if weave.is_some() {
                    g.push(Gap {
                        name: "ability:Melee weave".into(),
                        status: Status::Placeholder,
                        source: "one white swing per trip when the swing is ready on arrival, \
                                 melee attack table and attack power as Classic, melee crit \
                                 as ranged crit, no melee haste (Forever not checked)"
                            .into(),
                    });
                }
                for u in &c.uses {
                    if u.status != Status::Verified {
                        g.push(Gap {
                            name: format!("use:{}", u.name),
                            status: u.status,
                            source: format!("{} (used at the pull and on cooldown)", u.source),
                        });
                    }
                }
                for p in &procs {
                    if p.status != Status::Verified {
                        g.push(Gap {
                            name: format!("proc:{}", p.name),
                            status: p.status,
                            source: p.source.clone(),
                        });
                    }
                }
                g
            },
            procs,
            proc_attack_power,
            uses,
            use_attack_power,
            use_crit,
            shoot,
            weave,
            pet,
        })
    }

    pub(crate) fn gaps(&self) -> &[Gap] {
        &self.gaps
    }

    /// Result row of the melee weave and of the pet (after the abilities, procs and Shoot).
    pub(super) fn weave_row(&self) -> usize {
        self.abilities.len()
            + 1
            + self.procs.len()
            + self.shoot.is_some() as usize
            + self.bleed_on_crit.is_some() as usize
    }

    pub(super) fn pet_row(&self) -> usize {
        self.weave_row() + self.weave.is_some() as usize
    }

    /// Result rows from the pet's row on: the pet, then its autocast abilities.
    pub(super) fn pet_rows(&self) -> usize {
        self.pet.as_ref().map_or(0, |p| 1 + p.abilities.len())
    }

    pub(super) fn source_names(&self) -> Vec<String> {
        std::iter::once(self.auto.name.clone())
            .chain(self.abilities.iter().map(|(n, _)| n.clone()))
            .chain(self.procs.iter().map(|p| p.name.clone()))
            .chain(self.shoot.iter().map(|sh| sh.name.clone()))
            .chain(self.bleed_on_crit.map(|_| BLEED_ON_CRIT_NAME.to_string()))
            .chain(self.weave.iter().map(|_| "Melee weave".to_string()))
            .chain(self.pet.iter().map(|_| "Pet".to_string()))
            .chain(
                self.pet
                    .iter()
                    .flat_map(|p| p.abilities.iter().map(|a| a.name.clone())),
            )
            .collect()
    }

    /// `(school, kind)` of each result row, in the order of `source_names`.
    pub(super) fn source_labels(&self, data: &ClassData) -> Vec<(Option<String>, Option<String>)> {
        let own = |name: &str| {
            let l = data.damage_sources.get(name);
            (
                l.map(|l| l.damage_school.clone()),
                l.map(|l| l.damage_kind.clone()),
            )
        };
        std::iter::once((
            self.auto.damage_school.clone(),
            self.auto.damage_kind.clone(),
        ))
        .chain(
            self.abilities
                .iter()
                .map(|(_, a)| (a.damage_school.clone(), a.damage_kind.clone())),
        )
        .chain(
            self.procs
                .iter()
                .map(|p| (p.damage_school.clone(), p.damage_kind.clone())),
        )
        .chain(self.shoot.iter().map(|_| {
            let sh = data.shoot.as_ref();
            (
                sh.and_then(|s| s.damage_school.clone()),
                sh.and_then(|s| s.damage_kind.clone()),
            )
        }))
        .chain(self.bleed_on_crit.map(|_| own(BLEED_ON_CRIT_NAME)))
        .chain(self.weave.iter().map(|_| own("Melee weave")))
        .chain(self.pet.iter().map(|_| own("Pet")))
        .chain(
            self.pet
                .iter()
                .flat_map(|p| p.abilities.iter().map(|a| own(&a.name))),
        )
        .collect()
    }

    /// Damage multiplier at `t`: the fight's uptime windows and the buffs running now.
    /// Damage the target takes from ability `i` beyond the character's own bonuses, from
    /// a debuff the character put on it (Improved Shadow Bolt) running at `t`.
    pub(super) fn taken_factor(&self, i: usize, t: f64, trigger_until: &[f64]) -> f64 {
        let kinds: [EffectKind; 2] = match self.abilities[i].1.school.as_deref() {
            Some("shadow") => [
                EffectKind::ShadowDamageTakenPercent,
                EffectKind::ShadowDamagePercent,
            ],
            Some("fire") => [EffectKind::FireDamagePercent; 2],
            _ => return 1.0,
        };
        self.triggered
            .iter()
            .zip(trigger_until)
            .filter(|(e, until)| {
                // "You deal": a demon's spells only get the debuff on the target.
                let own = e.kind != EffectKind::ShadowDamageTakenPercent;
                kinds.contains(&e.kind)
                    && **until > t + EPS
                    && !(own && self.abilities[i].1.autocast)
            })
            .map(|(e, _)| 1.0 + e.amount / 100.0)
            .product()
    }

    /// Cast time multiplier of ability `i` at `t` from a temporary effect (Decimation).
    pub(super) fn cast_factor(&self, i: usize, t: f64, trigger_until: &[f64]) -> f64 {
        let name = &self.abilities[i].0;
        self.triggered
            .iter()
            .zip(trigger_until)
            .filter(|(e, until)| {
                e.kind == EffectKind::CastTimePercent
                    && **until > t + EPS
                    && e.scope.as_ref().is_none_or(|s| s.contains(name))
            })
            .map(|(e, _)| 1.0 + e.amount / 100.0)
            .product()
    }

    pub(super) fn damage_factor(&self, t: f64) -> f64 {
        self.fight.damage_factor(t) * self.buff_damage.get()
    }
}

/// Mana per spirit of the low-spirit rule (spirit / 2 below 50 spirit), when the data has it
/// and `spirit` is under its threshold.
fn spirit_regen_low(
    data: &ClassData,
    used: &mut Usage,
    spirit: f64,
) -> Result<Option<f64>, String> {
    if !data.values.contains_key("spirit_regen_low_below") {
        return Ok(None);
    }
    if spirit < data.value(used, "spirit_regen_low_below")? {
        return Ok(Some(data.value(used, "spirit_regen_low_per_spirit")?));
    }
    Ok(None)
}

/// `stats` with a melee table, to roll a white attack the hunter itself does not make.
fn with_melee_table(stats: &Stats, table: &crate::melee::MeleeTable) -> Stats {
    let mut ws = stats.clone();
    ws.melee = Some(crate::melee::MeleeStats {
        off_hand: None,
        off_hand_table: None,
        off_hand_interval: 0.0,
        off_hand_damage_multiplier: 0.0,
        dodge_percent: table.dodge_percent,
        glance_percent: table.glance_percent,
        glance_low: table.glance_low,
        glance_high: table.glance_high,
        auto_miss_percent: table.auto_miss_percent,
        normalized_speed: 0.0,
    });
    ws.miss_percent = table.miss_percent;
    ws
}

/// Pet base auto attack DPS at `level`: the wiki's table at levels 20 to 60, in
/// between a straight line (the table is not linear, so those levels are placeholders).
fn pet_base_dps(
    level: u32,
    v: &mut impl FnMut(&str) -> Result<f64, String>,
) -> Result<f64, String> {
    if !(20..=60).contains(&level) {
        return Err("pets are simulated from level 20 to 60".into());
    }
    let low = level / 10 * 10;
    let a = v(&format!("pet_base_dps_{low}"))?;
    if level == low {
        return Ok(a);
    }
    let b = v(&format!("pet_base_dps_{}", low + 10))?;
    Ok(a + (b - a) * (level - low) as f64 / 10.0)
}
