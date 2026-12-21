//! Ability effects, damage over time, on-hit procs, poisons and finisher perks.

use super::*;

pub(super) struct DotState {
    pub(super) next_tick: f64,
    pub(super) ticks_left: u32,
    pub(super) tick_damage: f64,
    pub(super) rap_per_tick: f64,
    /// Talent damage multiplier and armor, fixed when the damage over time is applied.
    pub(super) modifier: f64,
    pub(super) can_crit: bool,
    /// A bleed takes extra damage while the target carries the caster's bleed debuff.
    pub(super) bleed: bool,
    /// Put on an add, not the boss: its ticks count as add damage wherever the character is.
    pub(super) on_add: bool,
    /// Spell power added to each tick, and whether the target's magic damage
    /// modifiers apply to it (a spell's damage over time, not Ignite).
    pub(super) sp_per_tick: f64,
    pub(super) spell: bool,
    /// Stacks of a stacking damage over time (Lacerate); 1 for the others.
    pub(super) stacks: u32,
    /// Each tick deals `growth` times the one before (1 for none); `scale` is the next tick's
    /// share (Improved Mind Flay).
    pub(super) growth: f64,
    pub(super) scale: f64,
    /// Seconds between its ticks (a channel after Missile Barrage ticks faster).
    pub(super) interval: f64,
}

/// A target marked by a stored-damage finisher (Death Mark).
pub(super) struct Mark {
    pub(super) until: f64,
    pub(super) source: usize,
    /// Share of the damage stored (0 to 1) and the multiplier on damage over time.
    pub(super) rate: f64,
    pub(super) dot_multiplier: f64,
    pub(super) cap: f64,
    pub(super) stored: f64,
    /// Put on an add, not the boss: the payout counts there.
    pub(super) on_add: bool,
}

/// Effects of abilities that outlast their use, besides buffs and damage over time.
#[derive(Default)]
pub(super) struct Extra {
    /// Energy given back by hits since the last check.
    pub(super) energy_gain: f64,
    /// Mana restored since the last check (item, Master of the Elements, Evocation).
    pub(super) mana_gain: f64,
    /// The bleed debuff on the target: until when and by how much in percent.
    pub(super) bleed_until: f64,
    pub(super) bleed_percent: f64,
    /// A sure-crit cooldown (Cold Blood) is waiting: the index of the ability that set it.
    pub(super) sure_crit: Option<usize>,
    /// A window without the stealth requirement (Ghostly Strike): the ability that
    /// opened it and when it ends.
    pub(super) stealth_free: Option<(usize, f64)>,
    /// Energy the next finisher costs less (Boot Knife).
    pub(super) finisher_discount: f64,
    /// A landed finisher turned all the energy left into damage: the pool is empty.
    pub(super) energy_spent: bool,
    /// Nature's Swiftness is armed.
    pub(super) swift: bool,
    /// Nature's Grace: spell haste lasts until this time.
    pub(super) grace_until: f64,
    /// Eclipse: charges stored and when they run out.
    pub(super) charges: (u32, f64),
    /// The latest kill a use of a Remorseless Attacks ability has taken its crit from.
    pub(super) kill_used: Option<f64>,
    /// A Shadow Trance (Nightfall) is waiting: the next Shadow Bolt casts instantly.
    pub(super) trance: bool,
    /// Amplify Curse: the ability that set it, until when.
    pub(super) amplify: Option<(usize, f64)>,
    /// Per rotation entry: until when an ability that needs a chance to be enabled
    /// (Mongoose Bite after Expose Prey) may be used.
    pub(super) enabled_until: Vec<f64>,
    /// The target's vulnerability to the caster's spells (Improved Scorch): the
    /// ability that applied it, its stacks and when it ends.
    pub(super) vulnerability: Option<(usize, u32, f64)>,
    /// A crit streak (Combustion) is running: its ability, hits so far, crits left.
    pub(super) streak: Option<(usize, u32, u32)>,
    /// Stacks of the passive burning (Ignite) on the target.
    pub(super) ignite_stacks: u32,
    /// Inner Focus is waiting: the ability that set it, spent by the next spell.
    pub(super) focus: Option<usize>,
    /// Clearcasting: the next damage spell costs no mana.
    pub(super) clearcast: bool,
    /// Missile Barrage: the next channel is half as long, costs nothing and ticks every 0.5 s.
    pub(super) barrage: bool,
    /// The channel being started is the fast one.
    pub(super) fast_channel: bool,
    /// Presence of Mind: the next spell with a cast time is instant.
    pub(super) pom: bool,
    /// The target is Frozen (Frostbite) until then.
    pub(super) frozen_until: f64,
    /// Fingers of Frost: spells left that count the target as Frozen, and until when.
    pub(super) fof: (u32, f64),
    /// Winter's Chill stacks on the target and until when.
    pub(super) winters_chill: (u32, f64),
    /// Heating Up stacks (Pyroblast cast time) and until when.
    pub(super) heating: (u32, f64),
    /// Arcane Blast stacks and until when.
    pub(super) blast: (u32, f64),
}

/// Chances in percent that a landed hit of one spell starts a spell state.
#[derive(Default, Clone)]
pub(super) struct SpellChances {
    pub(super) clearcast: f64,
    pub(super) barrage: f64,
    pub(super) frozen: f64,
    pub(super) fof: f64,
    pub(super) winters_chill: f64,
    /// Winter's Chill from a spell that used up a Fingers of Frost charge (Ice Lance).
    pub(super) winters_chill_fof: f64,
    /// Heating Up: a stack per crit, and a stack per landed hit.
    pub(super) heat_crit: f64,
    pub(super) heat_hit: f64,
}

impl Extra {
    /// The count of spell state `name` at `t` for rotation conditions: 1 or 0, or the stacks.
    pub(super) fn status(&self, name: &str, t: f64) -> u32 {
        let stacks = |s: (u32, f64)| if s.1 > t + EPS { s.0 } else { 0 };
        match name {
            "clearcast" => u32::from(self.clearcast),
            "missile_barrage" => u32::from(self.barrage),
            "presence_of_mind" => u32::from(self.pom),
            "frozen" => u32::from(self.frozen_until > t + EPS || stacks(self.fof) > 0),
            "winters_chill" => stacks(self.winters_chill),
            "heating_up" => stacks(self.heating),
            "arcane_blast" => stacks(self.blast),
            _ => 0,
        }
    }
}

/// Damage over time from a proc (Bloodrazor's bleed): a new proc replaces it.
#[derive(Clone)]
pub(super) struct ProcDot {
    pub(super) next_tick: f64,
    pub(super) ticks_left: u32,
    pub(super) tick_damage: f64,
    pub(super) interval: f64,
    /// Put on an add, not the boss.
    pub(super) on_add: bool,
}

/// Seconds between ticks of an item's damage over time when the text gives only
/// the total: 3, the most common Classic period, fitted to the duration.
const PROC_DOT_PERIOD: f64 = 3.0;

/// A stacking poison on the target: its ability, stacks, expiry and next tick.
pub(super) struct PoisonDot {
    pub(super) source: usize,
    pub(super) stacks: u32,
    pub(super) until: f64,
    pub(super) next_tick: f64,
    /// On an add, not the boss: the target of the latest stack.
    pub(super) on_add: bool,
}

impl<'a> Model<'a> {
    /// Whether on-use buff `u` runs `x` seconds after the pull: it is used at
    /// the pull and again each time its cooldown is ready.
    pub(super) fn use_active(&self, u: usize, x: f64) -> bool {
        let d = &self.uses[u];
        x >= -EPS && x.max(0.0) % d.cooldown < d.duration - EPS
    }

    /// The next start or end of on-use buff `u` after `x` seconds from the pull.
    pub(super) fn use_edge(&self, u: usize, x: f64) -> f64 {
        let d = &self.uses[u];
        if x < 0.0 {
            return 0.0;
        }
        let start = (x / d.cooldown).floor() * d.cooldown;
        if x < start + d.duration - EPS {
            start + d.duration
        } else {
            start + d.cooldown
        }
    }

    /// Chances on a landed weapon hit from gear and buffs: damage (physical
    /// damage meets armor), damage over time, a buff, energy, or extra
    /// main-hand attacks (not from an extra attack). A `ranged` hit triggers
    /// only the ranged weapon's procs, a melee hit only the others.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn hit_procs(
        &self,
        off_hand: bool,
        t: f64,
        rap: f64,
        rng: &mut Rng,
        out: &mut RunOut,
        trigger_until: &[f64],
        log: &impl Fn(&mut RunOut, f64, usize, &str, f64),
        extra_ok: bool,
        white: bool,
        ranged: bool,
        seal: bool,
    ) {
        if !ranged && seal {
            self.seal_hit(off_hand, t, rap, rng, out, log);
        }
        let row0 = self.abilities.len() + 1;
        // A melee class shoots with its own ranged weapon; a ranged class's weapon is its main one.
        let speed = match &self.shoot {
            Some(sh) if ranged => sh.weapon.speed,
            _ => self.hand_speed(off_hand),
        };
        // Maelstrom Weapon: a landed melee hit may add a stack for Lightning Bolt.
        if let Some(m) = &self.maelstrom
            && !ranged
            && rng.unit() * 100.0 < m.per_minute * speed / 60.0 * 100.0
        {
            out.maelstrom_stacks = if out.maelstrom_until > t + EPS {
                (out.maelstrom_stacks + 1).min(m.max_stacks)
            } else {
                1
            };
            out.maelstrom_until = t + m.seconds;
        }
        for (k, p) in self.procs.iter().enumerate() {
            if p.auto_shot
                || (p.main_hand_only && off_hand)
                || (p.off_hand_only && !off_hand)
                || p.ranged_only != ranged
                || (p.swings_only && !white)
                || ((p.extra_attack_power.is_some() || p.extra_attacks > 0) && !extra_ok)
            {
                continue;
            }
            let chance = match p.procs_per_minute {
                Some(ppm) => ppm * speed / 60.0 * 100.0,
                None if p.normalized => {
                    // cmangos Unit::GetWeaponProcChance: 1.8 x speed main hand, 1.6 x off hand.
                    let per_second = if off_hand { 1.6 } else { 1.8 };
                    per_second * speed
                }
                None => p.chance_percent,
            };
            if rng.unit() * 100.0 >= chance {
                continue;
            }
            if p.extra_attacks > 0 {
                // cmangos: extra attacks are main-hand white swings (AttackerStateUpdate),
                // so they can glance; they cannot proc more extra attacks.
                let tl = &mut out.tally[row0 + k];
                tl.casts += 1.0;
                tl.hits += 1.0;
                log(out, t, row0 + k, "proc", 0.0);
                for _ in 0..p.extra_attacks {
                    self.swing(false, t, rap, rng, out, trigger_until, log, false);
                }
                continue;
            }
            if p.strength > 0.0 || p.energy > 0.0 || p.attack_power > 0.0 || p.haste_percent > 0.0 {
                // A buff or energy, no damage of its own.
                if p.duration > 0.0 {
                    out.proc_until[k] = t + p.duration;
                }
                out.energy_gain += p.energy;
                let tl = &mut out.tally[row0 + k];
                tl.casts += 1.0;
                tl.hits += 1.0;
                log(out, t, row0 + k, "proc", 0.0);
                continue;
            }
            if let Some(bonus) = p.extra_attack_power {
                self.proc_attack(row0 + k, t, rap + bonus, rng, out, trigger_until, log);
                continue;
            }
            if p.dot_damage > 0.0 {
                let ticks = (p.dot_seconds / PROC_DOT_PERIOD).round().max(1.0);
                let interval = p.dot_seconds / ticks;
                // The boss and an add each carry their own.
                let slot = k + if out.on_add { self.procs.len() } else { 0 };
                out.proc_dots[slot] = Some(ProcDot {
                    next_tick: t + interval,
                    ticks_left: ticks as u32,
                    tick_damage: p.dot_damage / ticks,
                    interval,
                    on_add: out.on_add,
                });
                if p.max_damage <= 0.0 {
                    let tl = &mut out.tally[row0 + k];
                    tl.casts += 1.0;
                    tl.hits += 1.0;
                    log(out, t, row0 + k, "proc", 0.0);
                    continue;
                }
            }
            let mut dmg = p.min_damage + rng.unit() * (p.max_damage - p.min_damage);
            let physical = p.school.as_deref() == Some("physical");
            let crit = rng.unit() * 100.0 < self.crit();
            if crit {
                // cmangos: a melee-class proc crits like a melee hit; a magic one by 1.5
                // (its spell miss, resist and spell crit chance are not simulated yet).
                dmg *= if physical {
                    self.crit_mult[0]
                } else {
                    p.crit_multiplier
                };
            }
            // Buffs such as Death Wish raise physical damage only.
            dmg *= if physical {
                self.damage_factor(t)
            } else {
                self.fight.damage_factor(t)
            };
            if physical {
                dmg *= self.hand_armor(off_hand, t, out.debuff_armor(t));
            }
            let tl = &mut out.tally[row0 + k];
            tl.casts += 1.0;
            if crit {
                tl.crits += 1.0;
            } else {
                tl.hits += 1.0;
            }
            tl.credit(dmg, out.on_add);
            out.add(t, dmg);
            log(out, t, row0 + k, if crit { "crit" } else { "hit" }, dmg);
        }
    }

    /// A landed melee hit may fire the Holy damage of the Seal that is up (its `seal_hit`):
    /// a chance per hit (or per minute, times the weapon's speed), then a range, an
    /// interpolation by weapon speed or a share of weapon damage, plus spell damage; it
    /// crits with spell crit, ignores armor and counts as the Seal's own damage.
    fn seal_hit(
        &self,
        off_hand: bool,
        t: f64,
        rap: f64,
        rng: &mut Rng,
        out: &mut RunOut,
        log: &impl Fn(&mut RunOut, f64, usize, &str, f64),
    ) {
        // A melee hit keeps the target's Judgement of the Crusader running.
        if out.holy_taken.0 > t + EPS {
            if let Some(i) = self
                .abilities
                .iter()
                .position(|(_, a)| a.holy_damage_taken > 0.0)
            {
                out.holy_taken.0 = t + self.abilities[i].1.holy_damage_taken_seconds;
            }
        }
        let Some((i, until)) = out.seal else { return };
        if until <= t + EPS {
            return;
        }
        // Unsealed Wrath: copies of another Seal stored earlier fire now, one roll each,
        // and this Seal's copy is stored in their place.
        if let Some((max, secs)) = self.unsealed {
            match out.stored_seal {
                Some((j, n, end)) if j == i && end > t + EPS => {
                    out.stored_seal = Some((j, (n + 1).min(max), t + secs));
                }
                Some((j, n, end)) => {
                    if end > t + EPS {
                        for _ in 0..n {
                            self.seal_proc(j, off_hand, t, rap, rng, out, log);
                        }
                    }
                    out.stored_seal = Some((i, 1, t + secs));
                }
                None => out.stored_seal = Some((i, 1, t + secs)),
            }
        }
        self.seal_proc(i, off_hand, t, rap, rng, out, log);
    }

    /// One roll of Seal `i`'s hit: a chance per hit (or per minute, times the weapon's
    /// speed), then a range, an interpolation by weapon speed or a share of weapon damage,
    /// plus spell damage; it crits with spell crit and Consecrated Ground and Vengeance count.
    #[allow(clippy::too_many_arguments)]
    fn seal_proc(
        &self,
        i: usize,
        off_hand: bool,
        t: f64,
        rap: f64,
        rng: &mut Rng,
        out: &mut RunOut,
        log: &impl Fn(&mut RunOut, f64, usize, &str, f64),
    ) {
        let Some(h) = &self.abilities[i].1.seal_hit else {
            return;
        };
        let speed = self.hand_speed(off_hand);
        let chance = match h.procs_per_minute {
            Some(ppm) => ppm * speed / 60.0 * 100.0,
            None => h.chance_percent,
        };
        if rng.unit() * 100.0 >= chance {
            return;
        }
        let mut dmg = match h.speed_range {
            Some([lo, hi]) => {
                h.min_damage
                    + (h.max_damage - h.min_damage) * ((speed - lo) / (hi - lo)).clamp(0.0, 1.0)
            }
            None => h.min_damage + rng.unit() * (h.max_damage - h.min_damage),
        };
        if h.weapon_percent > 0.0 {
            dmg += self.weapon_hit(rng, rap, false) * h.weapon_percent / 100.0;
        }
        dmg += h.spell_power_coefficient * self.spell_damage_now();
        let crit = rng.unit() * 100.0 < self.st().spell_crit_percent;
        if crit {
            dmg *= self.crit_mult[i + 1];
        }
        dmg *= self.damage_mult[i + 1] * self.damage_factor(t) * self.ground_factor.get();
        let tl = &mut out.tally[i + 1];
        if crit {
            tl.crits += 1.0;
        } else {
            tl.hits += 1.0;
        }
        tl.credit(dmg, out.on_add);
        out.add(t, dmg);
        log(out, t, i + 1, if crit { "crit" } else { "hit" }, dmg);
        if crit {
            self.on_melee_crit(t, rap, out);
        }
    }

    /// Spell damage now: the character's plus the target's Holy vulnerability.
    pub(super) fn spell_damage_now(&self) -> f64 {
        self.stats.spell_power + self.spell_bonus.get()
    }

    /// A landed Auto Shot may start a buff of the hunter's (Deadly Aspects' haste): each
    /// proc flagged `auto_shot` rolls its chance and runs for its duration.
    pub(super) fn auto_shot_procs(
        &self,
        t: f64,
        rng: &mut Rng,
        out: &mut RunOut,
        log: &impl Fn(&mut RunOut, f64, usize, &str, f64),
    ) {
        let row0 = self.abilities.len() + 1;
        for (k, p) in self.procs.iter().enumerate().filter(|(_, p)| p.auto_shot) {
            if rng.unit() * 100.0 < p.chance_percent {
                out.proc_until[k] = t + p.duration;
                let tl = &mut out.tally[row0 + k];
                tl.casts += 1.0;
                tl.hits += 1.0;
                log(out, t, row0 + k, "proc", 0.0);
            }
        }
    }

    /// A finisher that spent `points` combo points may add a combo point to the
    /// target (Ruthlessness) and restore energy (Relentless Strikes).
    pub(super) fn finisher_perks(
        &self,
        i: usize,
        points: u32,
        rng: &mut Rng,
        combo: &mut u32,
        extra: &mut Extra,
    ) {
        let (at, refund) = self.combo_refund[i];
        if refund > 0 && points >= at {
            *combo = (*combo + refund).min(self.combo_max);
        }
        if self.finisher_combo_percent > 0.0 && rng.unit() * 100.0 < self.finisher_combo_percent {
            *combo = (*combo + 1).min(self.combo_max);
        }
        for &(per_point, energy) in &self.finisher_energy {
            if rng.unit() * 100.0 < per_point * points as f64 {
                extra.energy_gain += energy;
            }
        }
    }

    /// A weapon hit may start the character's poison: a chance to proc, a
    /// chance the target resists it, then nature damage that ignores armor.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn poison_proc(
        &self,
        off_hand: bool,
        t: f64,
        rap: f64,
        rng: &mut Rng,
        out: &mut RunOut,
        trigger_until: &[f64],
        log: &impl Fn(&mut RunOut, f64, usize, &str, f64),
        extra_ok: bool,
    ) {
        let Some(i) = self.poisons[off_hand as usize] else {
            return;
        };
        let Some(p) = &self.abilities[i].1.weapon_proc else {
            return;
        };
        // Temporary talent bonuses (Venom) that are running at `t`.
        let active = |kind: EffectKind| -> f64 {
            self.triggered
                .iter()
                .zip(trigger_until)
                .filter(|(e, until)| e.kind == kind && **until > t + EPS)
                .map(|(e, _)| e.amount)
                .sum()
        };
        let chance = match p.procs_per_minute {
            Some(ppm) => ppm * self.hand_speed(off_hand) / 60.0 * 100.0,
            None => p.chance_percent,
        } + self.poison_chance_bonus
            + active(EffectKind::PoisonChancePercent);
        if rng.unit() * 100.0 >= chance {
            return;
        }
        if p.extra_attacks > 0 {
            // An imbue that gives attacks (Windfury Weapon): main-hand attacks with more
            // attack power, none from an extra attack, nothing to resist.
            if !extra_ok {
                return;
            }
            log(out, t, i + 1, "proc", 0.0);
            for _ in 0..p.extra_attacks {
                self.proc_attack(
                    i + 1,
                    t,
                    rap + p.extra_attack_power,
                    rng,
                    out,
                    trigger_until,
                    log,
                );
            }
            return;
        }
        let imbue = p.speed_scaled.is_some() || p.procs_per_minute.is_some();
        if !imbue && rng.unit() * 100.0 < p.resist_percent.max(self.st().miss_percent) {
            out.tally[i + 1].misses += 1.0;
            log(out, t, i + 1, "resist", 0.0);
            return;
        }
        if let Some(sd) = &p.stack_dot {
            // A new stack refreshes the duration; the ticks keep their rhythm.
            // The boss and an add each carry their own stack.
            let slot = out.on_add as usize;
            match &mut out.poison_dots[slot] {
                Some(d) if d.source == i => {
                    d.stacks = (d.stacks + 1).min(sd.max_stacks);
                    d.until = t + sd.duration;
                }
                _ => {
                    out.poison_dots[slot] = Some(PoisonDot {
                        source: i,
                        stacks: 1,
                        until: t + sd.duration,
                        next_tick: t + sd.tick_interval,
                        on_add: out.on_add,
                    })
                }
            }
            out.tally[i + 1].hits += 1.0;
            log(out, t, i + 1, "apply", 0.0);
            return;
        }
        // Flametongue: the damage range is spread over weapon speeds (the hitting weapon's).
        let (low, high) = match p.speed_scaled {
            Some([slow, shigh]) => {
                let at = ((self.hand_speed(off_hand) - slow) / (shigh - slow)).clamp(0.0, 1.0);
                let mid = p.min_damage + (p.max_damage - p.min_damage) * at;
                (mid, mid)
            }
            None => (p.min_damage, p.max_damage),
        };
        let mut dmg = low + rng.unit() * (high - low) + p.ap_coefficient * rap;
        let crit = rng.unit() * 100.0 < self.crit();
        if crit {
            dmg *= p.crit_multiplier;
        }
        dmg *= self.damage_mult[i + 1]
            * (1.0 + (self.poison_damage_bonus + active(EffectKind::PoisonDamagePercent)) / 100.0)
            * self.damage_factor(t);
        let tl = &mut out.tally[i + 1];
        if crit {
            tl.crits += 1.0;
        } else {
            tl.hits += 1.0;
        }
        tl.credit(dmg, out.on_add);
        out.add(t, dmg);
        log(out, t, i + 1, if crit { "crit" } else { "hit" }, dmg);
    }

    /// Damage multiplier of the target and the caster's buffs on a spell of ability `i` at
    /// `t`: magic damage taken (Curse of the Elements), the school's vulnerability (Improved
    /// Scorch), and talents that count effects on the target.
    pub(super) fn spell_multiplier(
        &self,
        i: usize,
        t: f64,
        extra: &Extra,
        dots: &[Option<DotState>],
        buff_until: &[f64],
    ) -> f64 {
        let school = self.abilities[i].1.school.as_deref();
        let vulnerable = |src: usize, stacks: u32, until: f64| {
            let v = self.abilities[src].1.vulnerability.as_ref();
            v.filter(|v| until > t + EPS && Some(v.school.as_str()) == school)
                .map_or(0.0, |v| v.percent_per_stack * stacks as f64)
        };
        let vuln = extra
            .vulnerability
            .map_or(0.0, |(src, stacks, until)| vulnerable(src, stacks, until));
        let (per_effect, cap) = self.effect_damage[i];
        let effects = if per_effect > 0.0 {
            let own = (0..self.abilities.len())
                .filter(|&j| dots[j].is_some() && self.abilities[j].1.school.as_deref() == school)
                .count() as u32;
            let debuff = u32::from(vuln > 0.0);
            per_effect * (own + debuff).min(cap) as f64
        } else {
            0.0
        };
        // Power in Light: more damage while one of the named damage over time runs.
        let with_dot: f64 = self.dot_bonus[i]
            .iter()
            .filter(|(_, names)| names.iter().any(|&j| dots[self.dot_slot(j, t)].is_some()))
            .map(|(v, _)| v)
            .sum();
        // A buff for one school (Ice Barrier) counts for a spell that is of that school.
        let school_buff: f64 = (0..self.abilities.len())
            .filter(|&j| buff_until[j] > t + EPS)
            .filter_map(|j| self.abilities[j].1.buff.as_ref())
            .filter(|b| {
                b.school
                    .as_deref()
                    .is_some_and(|s| self.abilities[i].1.in_school(s))
            })
            .map(|b| 1.0 + b.damage_percent / 100.0)
            .product();
        (1.0 + self.magic_taken / 100.0)
            * (1.0 + vuln / 100.0)
            * (1.0 + effects / 100.0)
            * school_buff
            * self.resist_mult
            * (1.0 + with_dot / 100.0)
    }

    /// Spell power the caster has on top of gear now: Arcane Blast stacks.
    pub(super) fn spell_power_bonus(&self, t: f64, extra: &Extra) -> f64 {
        match self.stacking {
            Some(k) if extra.blast.1 > t + EPS => {
                let s = self.abilities[k].1.stacking.as_ref().expect("stacking");
                s.intellect_percent_per_stack / 100.0 * extra.blast.0 as f64 * self.stats.intellect
            }
            _ => 0.0,
        }
    }

    /// Cast time of ability `i` at `t`: Presence of Mind makes a cast instant, Heating Up
    /// shortens Pyroblast per stack.
    pub(super) fn cast_time(&self, i: usize, t: f64, extra: &Extra) -> f64 {
        let a = &self.abilities[i].1;
        if a.cast_time <= 0.0 {
            return 0.0;
        }
        if extra.pom && a.school.is_some() {
            return 0.0;
        }
        // Nature's Swiftness: the next Nature spell is instant.
        if extra.swift && a.school.as_deref() == Some("nature") {
            return 0.0;
        }
        let (per_stack, _) = self.heat[i];
        let stacks = if extra.heating.1 > t + EPS {
            extra.heating.0
        } else {
            0
        };
        // Eclipse: a stored charge shortens the cast.
        let charged =
            if self.charged_cast[i] != 0.0 && extra.charges.0 > 0 && extra.charges.1 > t + EPS {
                self.charged_cast[i]
            } else {
                0.0
            };
        (a.cast_time * (1.0 - per_stack / 100.0 * stacks as f64) + charged).max(0.0)
    }

    /// What starting a cast of ability `i` uses up: Presence of Mind on a spell with a cast time
    /// and the Heating Up stacks of the cast.
    pub(super) fn start_cast(&self, i: usize, t: f64, extra: &mut Extra) {
        let a = &self.abilities[i].1;
        if a.cast_time > 0.0 && a.school.as_deref() == Some("nature") {
            extra.swift = false;
        }
        if self.charged_cast[i] != 0.0 && extra.charges.0 > 0 && extra.charges.1 > t + EPS {
            extra.charges.0 -= 1;
        }
        if a.cast_time > 0.0 && a.school.is_some() {
            extra.pom = false;
        }
        if self.heat[i].0 > 0.0 {
            extra.heating = (0, 0.0);
        }
    }

    /// What paying for ability `i` uses up: Missile Barrage on the channel (it then runs fast),
    /// Clearcasting on another damage spell.
    pub(super) fn spend_free(&self, i: usize, extra: &mut Extra) {
        let a = &self.abilities[i].1;
        if a.channel && extra.barrage {
            extra.barrage = false;
            extra.fast_channel = true;
        } else if extra.clearcast && a.school.is_some() && a.rolls_attack() {
            extra.clearcast = false;
        }
    }

    /// Mana ability `i` costs at `t`: spells cost more under Arcane Power.
    pub(super) fn mana_cost(&self, i: usize, t: f64, buff_until: &[f64], extra: &Extra) -> f64 {
        let a = &self.abilities[i].1;
        if a.school.is_none() {
            return a.mana_cost;
        }
        // Clearcasting makes a damage spell free, Missile Barrage the channel.
        if (extra.clearcast && a.rolls_attack()) || (extra.barrage && a.channel) {
            return 0.0;
        }
        let stacked = match (&a.stacking, extra.blast) {
            (Some(s), (n, until)) if until > t + EPS => s.cost_percent_per_stack * n as f64,
            _ => 0.0,
        };
        // Cost percentages add up: Arcane Power +30% and Frost Channeling -15% make +15%
        // (the Classic rule for spell cost modifiers; placeholder in Forever).
        let buffs: f64 = (0..self.abilities.len())
            .filter(|&j| buff_until[j] > t + EPS)
            .filter_map(|j| self.abilities[j].1.buff.as_ref())
            .map(|b| b.mana_cost_percent)
            .sum();
        (self.base_cost[i] * (1.0 + (self.cost_talent[i] + buffs + stacked) / 100.0)).max(0.0)
    }

    /// The spell table: a hit roll, then a crit roll on a spell that landed. Crit chance
    /// adds the talents of this spell and a running crit streak of its school.
    pub(super) fn roll_spell(
        &self,
        rng: &mut Rng,
        i: usize,
        t: f64,
        extra: &Extra,
        frozen: bool,
    ) -> Outcome {
        let a = &self.abilities[i].1;
        let streak = extra.streak.map_or(0.0, |(src, hits, _)| {
            self.abilities[src]
                .1
                .crit_streak
                .as_ref()
                .filter(|s| Some(s.school.as_str()) == a.school.as_deref())
                .map_or(0.0, |s| s.percent_per_hit * hits as f64)
        });
        // Inner Focus: more crit on the direct hit roll (a spell's ticks are periodic and get none).
        let focus = extra
            .focus
            .and_then(|src| self.abilities[src].1.buff.as_ref())
            .map_or(0.0, |b| b.next_spell_crit_percent);
        let (late, from) = self.late_crit[i];
        let late = if t + EPS >= from { late } else { 0.0 };
        let crit = if a.can_crit {
            self.st().crit_percent
                + self.crit_bonus[i]
                + streak
                + focus
                + late
                + if frozen { self.shatter } else { 0.0 }
        } else {
            0.0
        };
        // Hit that belongs to this spell only (Shadow Focus): the miss floor still holds.
        let miss = if self.hit_bonus[i] > 0.0 {
            let s = self.st();
            (s.hit_cap_percent + self.spell_miss_floor - s.hit_percent - self.hit_bonus[i])
                .max(self.spell_miss_floor)
        } else {
            self.st().miss_percent
        };
        self.roll_with_miss(rng, miss, crit)
    }

    /// One landed spell hit: damage roll plus spell power times the ability's share, then
    /// talents, the target's multipliers and the crit.
    pub(super) fn spell_damage(
        &self,
        i: usize,
        o: Outcome,
        rng: &mut Rng,
        mult: f64,
        sp_bonus: f64,
        coefficient_bonus: f64,
    ) -> f64 {
        let a = &self.abilities[i].1;
        let crit = if o == Outcome::Crit {
            self.crit_mult[i + 1]
        } else {
            1.0
        };
        // Spell power: gear, Arcane Blast stacks, and a share of the maximum mana (Arcane Wrath).
        let sp =
            self.stats.spell_power + sp_bonus + a.max_mana_sp_percent / 100.0 * self.stats.mana;
        (a.min_damage
            + rng.unit() * (a.max_damage - a.min_damage)
            + (a.sp_coefficient + coefficient_bonus) * sp)
            * self.damage_mult[i + 1]
            * mult
            * crit
    }

    /// The spell states a landed hit of spell `i` can start: Clearcasting, Missile Barrage, a
    /// Chill's Frozen target and Fingers of Frost, Winter's Chill and Heating Up. A chance of
    /// 0 rolls nothing.
    fn spell_states(
        &self,
        i: usize,
        o: Outcome,
        t: f64,
        rng: &mut Rng,
        extra: &mut Extra,
        fof_used: bool,
    ) {
        let a = &self.abilities[i].1;
        let c = &self.chances[i];
        let mut roll =
            |chance: f64| chance > 0.0 && (chance >= 100.0 || rng.unit() * 100.0 < chance);
        if roll(c.clearcast) {
            extra.clearcast = true;
        }
        if roll(c.barrage) {
            extra.barrage = true;
        }
        if a.chill {
            if roll(c.frozen) {
                extra.frozen_until = t + self.frozen_seconds;
            }
            if roll(c.fof) {
                extra.fof = (self.fof_charges, t + self.fof_seconds);
            }
        }
        if roll(c.winters_chill) || (fof_used && roll(c.winters_chill_fof)) {
            let n = if extra.winters_chill.1 > t + EPS {
                extra.winters_chill.0
            } else {
                0
            };
            extra.winters_chill = (
                (n + 1).min(self.winters_chill_max),
                t + self.winters_chill_seconds,
            );
        }
        let mut stacks = 0;
        if o == Outcome::Crit && c.heat_crit > 0.0 {
            stacks += 1;
        }
        if c.heat_hit > 0.0 {
            stacks += 1;
        }
        if stacks > 0 {
            let n = if extra.heating.1 > t + EPS {
                extra.heating.0
            } else {
                0
            };
            extra.heating = ((n + stacks).min(self.heat_max), t + self.heat_seconds);
        }
    }

    /// What a landed spell hit sets going: the school's vulnerability, a crit streak, Ignite
    /// and the mana a crit gives back (Master of the Elements).
    #[allow(clippy::too_many_arguments)]
    fn spell_effects(
        &self,
        i: usize,
        o: Outcome,
        t: f64,
        dmg: f64,
        rng: &mut Rng,
        out: &mut RunOut,
        dots: &mut [Option<DotState>],
        extra: &mut Extra,
        fof_used: bool,
        log: &impl Fn(&mut RunOut, f64, usize, &str, f64),
    ) {
        let a = &self.abilities[i].1;
        self.spell_states(i, o, t, rng, extra, fof_used);
        if let Some(v) = &a.vulnerability {
            let chance = self.vuln_chance[i];
            if chance > 0.0 && (chance >= 100.0 || rng.unit() * 100.0 < chance) {
                let stacks = match extra.vulnerability {
                    Some((src, s, until))
                        if until > t + EPS
                            && self.abilities[src]
                                .1
                                .vulnerability
                                .as_ref()
                                .is_some_and(|w| w.school == v.school) =>
                    {
                        (s + 1).min(v.max_stacks)
                    }
                    _ => 1,
                };
                extra.vulnerability = Some((i, stacks, t + v.duration));
                log(out, t, i + 1, "debuff", 0.0);
            }
        }
        let crit = o == Outcome::Crit;
        if crit {
            if let Some((_, secs)) = self.grace {
                extra.grace_until = t + secs;
            }
        }
        if let Some((src, hits, left)) = extra.streak {
            let school = self.abilities[src]
                .1
                .crit_streak
                .as_ref()
                .map(|s| s.school.as_str());
            if school == a.school.as_deref() {
                let left = left.saturating_sub(u32::from(crit));
                extra.streak = (left > 0).then_some((src, hits + 1, left));
            }
        }
        if !crit {
            return;
        }
        extra.mana_gain += self.mana_refund[i] / 100.0 * self.base_cost[i];
        let (Some(g), true) = (self.ignite, self.crit_dot[i] > 0.0) else {
            return;
        };
        // Ignite: a share of the crit's damage burns on, a stack per crit up to the maximum.
        let d = self.abilities[g].1.dot.as_ref().expect("a passive burning");
        let ticks = (d.duration / d.tick_interval).round().max(1.0);
        let factor = self.damage_factor(t);
        let per_tick = if factor > 0.0 {
            dmg / factor * self.crit_dot[i] / 100.0 / ticks
        } else {
            0.0
        };
        match &mut dots[self.dot_slot(g, t)] {
            Some(x) => {
                if extra.ignite_stacks < d.max_stacks.max(1) {
                    x.tick_damage += per_tick;
                    extra.ignite_stacks += 1;
                }
                x.ticks_left = ticks as u32;
            }
            slot => {
                *slot = Some(DotState {
                    next_tick: t + d.tick_interval,
                    ticks_left: ticks as u32,
                    tick_damage: per_tick,
                    rap_per_tick: 0.0,
                    modifier: 1.0,
                    can_crit: false,
                    bleed: false,
                    sp_per_tick: 0.0,
                    spell: false,
                    stacks: 1,
                    growth: 1.0,
                    scale: 1.0,
                    interval: d.tick_interval,
                    on_add: out.on_add,
                });
                extra.ignite_stacks = 1;
            }
        }
        log(out, t, g + 1, "apply", 0.0);
    }

    /// Expose Prey: a landed attack on a target with Hunter's Mark may enable an ability
    /// (Mongoose Bite) for a while. Rolls nothing without the talent or without the mark.
    pub(super) fn expose_prey(&self, t: f64, rng: &mut Rng, extra: &mut Extra, buff_until: &[f64]) {
        if !self.mark_index.is_some_and(|m| buff_until[m] > t + EPS) {
            return;
        }
        extra
            .enabled_until
            .resize(self.enable.len(), f64::NEG_INFINITY);
        for (i, &(chance, seconds)) in self.enable.iter().enumerate() {
            if chance > 0.0 && rng.unit() * 100.0 < chance {
                extra.enabled_until[i] = t + seconds;
            }
        }
    }

    /// Damage multiplier of ability `i` from temporary talent effects running at `t`
    /// (Stormstrike's debuff, which a landed hit ends) and from Maelstrom Weapon stacks.
    /// Stacks are emptied by the Lightning Bolt that lands.
    pub(super) fn spell_boosts(
        &self,
        i: usize,
        o: Outcome,
        t: f64,
        out: &mut RunOut,
        trigger_until: &mut [f64],
    ) -> f64 {
        let name = &self.abilities[i].0;
        let mut factor = 1.0;
        for (k, e) in self.triggered.iter().enumerate() {
            if e.kind == EffectKind::DamagePercent
                && e.applies_to.is_some()
                && e.covers(name)
                && trigger_until[k] > t + EPS
            {
                factor *= 1.0 + e.amount / 100.0;
                if e.trigger.single_use && landed(o) {
                    let mut covered = out.trigger_time[k];
                    out.refresh(self.fight, &mut covered, &mut trigger_until[k], t, t);
                    out.trigger_time[k] = covered;
                }
            }
        }
        if let Some(m) = &self.maelstrom
            && m.spell == i
        {
            let stacks = self.stacks_at(out, t);
            factor *= 1.0 + m.damage_percent_per_stack * stacks as f64 / 100.0;
            if landed(o) {
                out.maelstrom_stacks = 0;
            }
        }
        factor
    }

    /// Applies ability `i` at time `t`; returns its direct damage.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn resolve(
        &self,
        i: usize,
        t: f64,
        rap: f64,
        rng: &mut Rng,
        out: &mut RunOut,
        dots: &mut [Option<DotState>],
        buff_until: &mut [f64],
        trigger_until: &mut [f64],
        combo: &mut u32,
        extra: &mut Extra,
        adds_in_reach: u32,
        log: &impl Fn(&mut RunOut, f64, usize, &str, f64),
    ) -> f64 {
        let a = &self.abilities[i].1;
        // A finisher spends every combo point; its effect scales with the points it had.
        let points = *combo;
        // A finisher that rolls an attack (direct damage or a bleed) keeps its points if
        // it misses or is dodged; one that rolls none spends them now.
        if a.finisher && !a.rolls_attack() {
            *combo = 0;
            self.finisher_perks(i, points, rng, combo, extra);
        }
        if let Some(b) = &a.buff {
            let until = t
                + (b.duration + b.duration_per_combo_point * points as f64) * self.duration_mult[i];
            let mut covered = out.buff_time[i];
            out.refresh(self.fight, &mut covered, &mut buff_until[i], t, until);
            out.buff_time[i] = covered;
            if a.seal {
                // Only one Seal is up: a new one ends the one before.
                for j in 0..self.abilities.len() {
                    if j != i && self.abilities[j].1.seal && buff_until[j] > t + EPS {
                        let mut covered = out.buff_time[j];
                        out.refresh(self.fight, &mut covered, &mut buff_until[j], t, t);
                        out.buff_time[j] = covered;
                    }
                }
                out.seal = Some((i, until));
            }
            if b.next_spell {
                extra.focus = Some(i);
            }
            if b.charges > 0 {
                out.water_charges = b.charges;
            }
            if out.record && out.log.len() < LOG_LIMIT {
                out.log.push(LogEntry {
                    time: t,
                    source: self.abilities[i].0.clone(),
                    event: "buff".into(),
                    damage: 0.0,
                    until: Some(until.min(out.end)),
                });
            }
        }
        if let Some(sd) = &a.stored_damage {
            // Marks the target: part of the damage dealt in the next seconds is paid back.
            let n = points.max(1) as f64;
            let cap = (sd.cap_one_point
                + sd.cap_per_extra_point * (n - 1.0)
                + sd.cap_ap_per_point * n * rap)
                * if sd.cap_crit_scaling {
                    1.0 + self.crit() / 100.0
                } else {
                    1.0
                };
            out.mark = Some(Mark {
                until: t + sd.duration,
                source: i,
                rate: sd.percent_per_point / 100.0 * n * self.damage_mult[i + 1]
                    / self.gear_damage_factor,
                dot_multiplier: sd.dot_multiplier,
                cap,
                stored: 0.0,
                on_add: out.on_add,
            });
            log(
                out,
                t,
                i + 1,
                if out.on_add { "mark on add" } else { "mark" },
                0.0,
            );
            return 0.0;
        }
        if !a.rolls_attack() {
            // No attack to roll: combo points it grants (Premeditation) and a sure
            // crit it arms (Cold Blood) take effect now.
            if a.combo_points > 0 {
                *combo = (*combo + a.combo_points).min(self.combo_max);
            }
            if !a.next_crit_abilities.is_empty() {
                extra.sure_crit = Some(i);
            }
            if let Some(cs) = &a.crit_streak {
                extra.streak = Some((i, 0, cs.crits));
            }
            if a.instant_next {
                extra.pom = true;
            }
            extra.mana_gain += a.mana_restore;
            if a.next_nature_instant {
                extra.swift = true;
            }
            if let Some(r) = &a.regen_burst {
                // Spirit regeneration per second, active and raised by `percent` for `seconds`.
                extra.mana_gain +=
                    self.spirit_tick / self.mana_tick * r.seconds * (1.0 + r.percent / 100.0);
            }
            // Energy it gives on use (Thistle Tea).
            extra.energy_gain += self.energy_gain[i];
            extra.mana_gain += a.mana_gain;
            if let Some(m) = &a.amplify {
                extra.amplify = Some((i, t + m.seconds));
            }
            out.rage_gain += self.rage_gain[i];
            if a.buff.is_none() {
                let event = if a.enters_stealth {
                    "stealth"
                } else if a.mana_gain > 0.0 {
                    "mana"
                } else if self.energy_gain[i] > 0.0 {
                    "energy"
                } else if a.mana_restore > 0.0 || a.regen_burst.is_some() {
                    "mana"
                } else if a.resets_cooldowns {
                    "reset"
                } else {
                    "buff"
                };
                log(out, t, i + 1, event, 0.0);
            }
            return 0.0;
        }
        // Rage an attack gives when used (Spearing Strike), whether or not it hits.
        out.rage_gain += self.rage_gain[i];
        // An armed sure crit (Cold Blood) is used up by the next ability it names.
        let sure = extra.sure_crit.is_some_and(|k| {
            self.abilities[k]
                .1
                .next_crit_abilities
                .contains(&self.abilities[i].0)
        });
        if sure {
            extra.sure_crit = None;
        }
        // The newest kill still inside its window gives its crit and damage to this one use.
        let (kill_points, kill_seconds) = self.kill_crit[i];
        let (kill_percent, kill_damage_seconds) = self.kill_damage[i];
        let window = kill_seconds.max(kill_damage_seconds);
        let kill = self
            .kills
            .iter()
            .chain(out.kills.iter())
            .copied()
            .filter(|&k| {
                k <= t + EPS && t < k + window - EPS && extra.kill_used.is_none_or(|u| k > u)
            })
            .fold(f64::NEG_INFINITY, f64::max);
        let after_kill = |points: f64, seconds: f64| {
            points > 0.0 && kill > f64::NEG_INFINITY && t < kill + seconds - EPS
        };
        let kill_bonus = if after_kill(kill_points, kill_seconds) {
            kill_points
        } else {
            0.0
        };
        let kill_mult = if after_kill(kill_percent, kill_damage_seconds) {
            1.0 + kill_percent / 100.0
        } else {
            1.0
        };
        if kill_bonus > 0.0 || kill_mult > 1.0 {
            extra.kill_used = Some(kill);
        }
        let bonus = self.crit_bonus[i] + kill_bonus + if sure { 100.0 } else { 0.0 };
        // A spell meets a Frozen target (Frostbite) or uses up a Fingers of Frost charge.
        let mut fof_used = false;
        let frozen = a.school.is_some() && a.rolls_attack() && {
            let by_target = extra.frozen_until > t + EPS;
            if !by_target && extra.fof.0 > 0 && extra.fof.1 > t + EPS {
                extra.fof.0 -= 1;
                fof_used = true;
            }
            by_target || fof_used
        };
        let o = if a.cannot_miss {
            if sure {
                if a.can_crit {
                    Outcome::Crit
                } else {
                    Outcome::Hit
                }
            } else {
                self.roll_sure(rng, a.can_crit)
            }
        } else if a.melee_spell {
            let crit = if a.can_crit {
                self.crit() + self.spell_crit_bonus + bonus
            } else {
                0.0
            };
            self.roll_with_miss(rng, self.spell_miss, crit)
        } else if a.spell && a.melee_table {
            self.roll_table_dodging(rng, false, false, a.can_crit, bonus, true)
        } else if a.spell {
            self.roll_holy(rng, a.can_crit, bonus)
        } else if a.school.is_some() {
            self.roll_spell(rng, i, t, extra, frozen)
        } else if self.stats.melee.is_some() {
            self.roll_table_dodging(rng, false, a.off_hand, a.can_crit, bonus, !a.cannot_dodge)
        } else {
            self.roll(rng, a.can_crit)
        };
        // The next spell spends Inner Focus.
        if a.school.is_some() {
            if let Some(src) = extra.focus.take() {
                let mut covered = out.buff_time[src];
                out.refresh(self.fight, &mut covered, &mut buff_until[src], t, t);
                out.buff_time[src] = covered;
            }
        }
        let debuff = out.debuff_armor(t);
        // Extra damage against a poisoned target (Mutilate): a Deadly Poison stack is on it.
        let poisoned = if a.poisoned_damage_percent > 0.0
            && out.poison_dots[out.on_add as usize]
                .as_ref()
                .is_some_and(|d| d.until > t + EPS)
        {
            1.0 + a.poisoned_damage_percent / 100.0
        } else {
            1.0
        };
        let tl = &mut out.tally[i + 1];
        let mut dmg = 0.0;
        match o {
            Outcome::Miss => tl.misses += 1.0,
            Outcome::Dodge => tl.dodges += 1.0,
            Outcome::Glance => tl.glances += 1.0,
            Outcome::Hit => tl.hits += 1.0,
            Outcome::Crit => tl.crits += 1.0,
        }
        if o == Outcome::Dodge {
            out.dodged += 1;
        }
        if landed(o)
            && self.stats.melee.is_some()
            && a.deals_direct_damage()
            && !a.off_hand
            && a.window.is_none()
        {
            out.mh_landed += 1;
        }
        if landed(o) {
            let armor = if a.armor_applies {
                self.hand_armor(a.off_hand, t, debuff)
            } else {
                1.0
            };
            let spell_mult = if a.school.is_some() {
                self.spell_multiplier(i, t, extra, dots, buff_until)
            } else {
                1.0
            };
            let sp_bonus = self.spell_power_bonus(t, extra) + self.sp_adjust[i];
            if a.deals_direct_damage() {
                // Rend and Tear: the character's own bleed is running on the target.
                let bleeding = if self.bleeding_percent[i] > 0.0
                    && dots[self.dot_slot(0, t)..][..self.abilities.len()]
                        .iter()
                        .flatten()
                        .any(|d| d.bleed)
                {
                    1.0 + self.bleeding_percent[i] / 100.0
                } else {
                    1.0
                };
                // A stacking bleed (Lacerate) hits once per stack already on the target.
                let stacked = if a.dot.as_ref().is_some_and(|d| d.stacking) {
                    dots[self.dot_slot(i, t)].as_ref().map_or(0, |d| d.stacks) as f64
                } else {
                    1.0
                };
                // Winter's Chill raises the damage and the spell power share of the Cone of Cold.
                let chill = if a.winters_chill_percent > 0.0 && extra.winters_chill.1 > t + EPS {
                    extra.winters_chill.0 as f64
                } else {
                    0.0
                };
                let frozen_mult = if frozen {
                    1.0 + a.frozen_damage_percent / 100.0
                } else {
                    1.0
                };
                dmg = if a.school.is_some() {
                    self.spell_damage(
                        i,
                        o,
                        rng,
                        spell_mult * frozen_mult * (1.0 + a.winters_chill_percent / 100.0 * chill),
                        sp_bonus,
                        a.winters_chill_sp * chill,
                    )
                } else {
                    self.direct_damage(i, o, rng, rap, points, t, a.off_hand, debuff)
                } * self.damage_factor(t)
                    * self.taken_factor(i, t, trigger_until)
                    * self.spell_direct_factor(i, t, dots)
                    * poisoned
                    * bleeding
                    * stacked
                    * kill_mult
                    * self.spell_boosts(i, o, t, out, trigger_until);
                extra.energy_spent = a.energy_conversion > 0.0 && !self.keeps_energy[i];
            }
            if a.consumes_dot {
                // Conflagrate ends the Immolate it burns, unless Shadow and Flame spares it.
                let spared = rng.unit() * 100.0 < self.keep_dot[i];
                if let Some(j) = a
                    .requires_dot
                    .as_ref()
                    .and_then(|r| self.abilities.iter().position(|(n, _)| n == r))
                {
                    if !spared {
                        dots[self.dot_slot(j, t)] = None;
                    }
                }
            }
            if let Some(d) = &a.dot {
                // A table by combo points gives total damage, duration and attack power per
                // tick; talents lengthen the duration at the same damage per tick.
                let ticks_total = (d.duration / d.tick_interval).round().max(1.0);
                let (total, duration, rap_per_tick) =
                    match d.by_points.get(points.max(1) as usize - 1) {
                        Some(p) if !d.by_points.is_empty() => {
                            (p.total_damage, p.duration, p.rap_per_tick)
                        }
                        _ => (
                            d.total_damage,
                            d.duration,
                            d.rap_total_coefficient
                                / (d.duration / d.tick_interval).round().max(1.0),
                        ),
                    };
                let base_ticks = (duration / d.tick_interval).round().max(1.0);
                let ticks = ((duration + self.duration_bonus[i]) / d.tick_interval)
                    .round()
                    .max(1.0) as u32;
                let stacks = if d.stacking {
                    let held = dots[self.dot_slot(i, t)].as_ref().map_or(0, |x| x.stacks);
                    (held + 1).min(d.max_stacks.max(1))
                } else {
                    1
                };
                // Amplify Curse: the next use of the listed abilities within its time is stronger.
                let amplified =
                    match extra.amplify {
                        Some((src, until))
                            if until > t + EPS
                                && self.abilities[src].1.amplify.as_ref().is_some_and(|m| {
                                    m.abilities.contains(&self.abilities[i].0)
                                }) =>
                        {
                            extra.amplify = None;
                            1.0 + self.abilities[src]
                                .1
                                .amplify
                                .as_ref()
                                .map_or(0.0, |m| m.percent)
                                / 100.0
                        }
                        _ => 1.0,
                    };
                // Consecrated Ground: a ground effect's ticks count (the target stands in it).
                let ground = if a.ground_effect {
                    1.0 + self.ground_percent / 100.0
                } else {
                    1.0
                };
                let interval = if a.channel && extra.fast_channel {
                    d.tick_interval / 2.0
                } else {
                    d.tick_interval
                };
                dots[self.dot_slot(i, t)] = Some(DotState {
                    interval,
                    next_tick: t + interval,
                    ticks_left: ticks,
                    tick_damage: total / base_ticks * ground,
                    rap_per_tick,
                    stacks,
                    modifier: self.damage_mult[i + 1] * armor * self.periodic_mult[i] * amplified,
                    can_crit: d.can_crit,
                    bleed: a.bleed,
                    on_add: out.on_add,
                    sp_per_tick: d.sp_total_coefficient
                        * (self.stats.spell_power + sp_bonus + self.spell_bonus.get())
                        / ticks_total
                        * ground,
                    spell: a.school.is_some(),
                    growth: 1.0 + self.tick_growth[i] / 100.0,
                    scale: 1.0,
                });
                // Wrack: the listed damage over time effects tick twice as fast meanwhile; the
                // extra ticks are dealt when it starts (a simplification).
                for name in &a.accelerates_dots {
                    let Some(j) = self.abilities.iter().position(|(n, _)| n == name) else {
                        continue;
                    };
                    let slot = self.dot_slot(j, t);
                    let interval = self.abilities[j]
                        .1
                        .dot
                        .as_ref()
                        .map_or(f64::INFINITY, |x| x.tick_interval);
                    let Some(ds) = dots[slot].as_mut() else {
                        continue;
                    };
                    let n = ((duration / interval).floor() as u32).min(ds.ticks_left);
                    for _ in 0..n {
                        let mut tick = (ds.tick_damage + ds.sp_per_tick)
                            * ds.stacks as f64
                            * ds.scale
                            * ds.modifier
                            * self.damage_factor(t)
                            * self.taken_factor(j, t, trigger_until);
                        if ds.can_crit
                            && rng.unit() * 100.0
                                < self.st_for(ds.on_add, t).crit_percent
                                    + self.use_crit_now.get()
                                    + self.crit_bonus[j]
                        {
                            tick *= self.dot_crit_mult[j + 1];
                            out.tally[j + 1].crits += 1.0;
                        }
                        self.maybe_trance(j, rng, extra);
                        out.tally[j + 1].credit(tick, ds.on_add);
                        out.tally[j + 1].ticks += 1.0;
                        out.add_dot(t, tick, ds.on_add);
                        log(out, t, j + 1, "tick", tick);
                    }
                    ds.ticks_left -= n;
                    if ds.ticks_left == 0 {
                        dots[slot] = None;
                    }
                }
            }
            if let Some(d) = &a.armor_debuff {
                // A weaker exposure does not replace a stronger one still running (assumed).
                let armor = d.armor_per_point * points as f64;
                if out.debuff_armor(t) <= armor {
                    let until = t + d.duration;
                    let mut covered = out.buff_time[i];
                    out.refresh(self.fight, &mut covered, &mut buff_until[i], t, until);
                    out.buff_time[i] = covered;
                    out.armor_debuff = (until, armor);
                    log(out, t, i + 1, "debuff", 0.0);
                }
            }
            if let Some(db) = &a.target_debuff {
                extra.bleed_until = t + db.duration;
                extra.bleed_percent = db.bleed_damage_percent;
            }
            if a.holy_damage_taken > 0.0 {
                out.holy_taken = (t + a.holy_damage_taken_seconds, a.holy_damage_taken);
            }
            if a.ground_effect {
                if let Some(d) = &a.dot {
                    out.ground_until = t + d.duration;
                }
            }
            // Sanctified Judgement: mana back by chance.
            let (chance, mana) = self.judgement_mana[i];
            if chance > 0.0 && rng.unit() * 100.0 < chance {
                extra.mana_gain += mana;
            }
            if self.energy_gain[i] > 0.0 {
                extra.energy_gain += self.energy_gain[i];
            }
            if let Some(w) = &a.ignores_stealth_for {
                extra.stealth_free = Some((i, t + w.seconds));
            }
            if a.school.is_some() {
                self.spell_effects(i, o, t, dmg, rng, out, dots, extra, fof_used, log);
            }
            if a.winters_chill_percent > 0.0 {
                extra.winters_chill = (0, 0.0);
            }
        }
        // Arcane Blast: a stack per cast, after its own damage; the first one starts the clock.
        if let Some(st) = &a.stacking {
            extra.blast = if extra.blast.1 > t + EPS {
                ((extra.blast.0 + 1).min(st.max_stacks), extra.blast.1)
            } else {
                (1, t + st.duration)
            };
        }
        // Both weapons (Mutilate): a landed main hand brings the off hand, which rolls
        // its own crit; a sure crit makes both crit.
        let mut off_crit = false;
        // Whirlwind: the off hand rolls its own table, whatever the main hand did.
        let off_struck = a.hands_roll_apart
            && self
                .stats
                .melee
                .as_ref()
                .is_some_and(|m| m.off_hand.is_some());
        if off_struck {
            let oo = self.roll_table(
                rng,
                false,
                true,
                a.can_crit,
                self.crit_bonus[i] + self.off_crit_delta,
            );
            let tl = &mut out.tally[i + 1];
            match oo {
                Outcome::Miss => tl.misses += 1.0,
                Outcome::Dodge => tl.dodges += 1.0,
                Outcome::Glance => tl.glances += 1.0,
                Outcome::Hit => tl.hits += 1.0,
                Outcome::Crit => tl.crits += 1.0,
            }
            let mut off_dmg = 0.0;
            if landed(oo) {
                off_dmg = self.direct_damage(i, oo, rng, rap, points, t, true, debuff)
                    * self.damage_factor(t);
                out.tally[i + 1].credit(off_dmg, out.on_add);
                out.add(t, off_dmg);
            }
            off_crit = oo == Outcome::Crit;
            log(
                out,
                t,
                i + 1,
                &format!("{} (off hand)", outcome_name(oo)),
                off_dmg,
            );
        }
        if landed(o) && a.both_hands {
            off_crit = a.can_crit && rng.unit() * 100.0 < self.crit() + bonus + self.off_crit_delta;
            let oo = if off_crit {
                Outcome::Crit
            } else {
                Outcome::Hit
            };
            let off_dmg = self.direct_damage(i, oo, rng, rap, points, t, true, debuff)
                * self.damage_factor(t)
                * poisoned;
            let tl = &mut out.tally[i + 1];
            if off_crit {
                tl.crits += 1.0;
            } else {
                tl.hits += 1.0;
            }
            tl.credit(off_dmg, out.on_add);
            out.add(t, off_dmg);
            log(
                out,
                t,
                i + 1,
                &format!("{} (off hand)", outcome_name(oo)),
                off_dmg,
            );
        }
        let any_crit = o == Outcome::Crit || off_crit;
        // Water Shield: a critical spell restores mana, one globe at a time.
        if a.melee_spell && o == Outcome::Crit && out.water_charges > 0 {
            let percent: f64 = (0..self.abilities.len())
                .filter(|&j| buff_until[j] > t + EPS)
                .filter_map(|j| self.abilities[j].1.buff.as_ref())
                .map(|b| b.mana_on_spell_crit_percent)
                .sum();
            if percent > 0.0 {
                out.water_charges -= 1;
                extra.mana_gain += percent / 100.0 * self.stats.mana;
            }
        }
        if landed(o) {
            self.expose_prey(t, rng, extra, buff_until);
        }
        // Forever: melee abilities use up Flurry's swings. They do not trigger Unbridled Wrath
        // (combat log: about 10% of Bloodthirst and Execute hits, against 60% of white hits).
        if self.stats.melee.is_some()
            && a.deals_direct_damage()
            && !a.next_swing
            && !a.melee_spell
            && landed(o)
        {
            out.flurry = out.flurry.saturating_sub(1);
        }
        if any_crit && !a.melee_spell {
            self.on_melee_crit(t, rap, out);
            if self.rage_max > 0.0 {
                out.rage_gain += self.rage_on_crit_chance(rng);
            }
        }
        if landed(o) {
            if a.finisher {
                *combo = 0;
                self.finisher_perks(i, points, rng, combo, extra);
            }
            if a.combo_points > 0 {
                *combo = (*combo + a.combo_points).min(self.combo_max);
            }
            // Points by chance on any landed hit (Initiative; Boot Knife on Shank,
            // which also makes the next finisher cheaper), then on a crit (Seal Fate).
            for c in &self.combo_on_hit[i] {
                if c.percent > 0.0 && rng.unit() * 100.0 < c.percent {
                    *combo = (*combo + c.points).min(self.combo_max);
                    if c.finisher_discount > 0.0 {
                        extra.finisher_discount = c.finisher_discount;
                    }
                }
            }
            // One extra point however many hands crit (Seal Fate; assumed for Mutilate).
            let chance = self.combo_on_crit[i];
            if a.combo_points > 0 && any_crit && chance > 0.0 && rng.unit() * 100.0 < chance {
                *combo = (*combo + 1).min(self.combo_max);
            }
            let hands: &[bool] = if a.both_hands || off_struck {
                &[false, true]
            } else if a.off_hand {
                &[true]
            } else {
                &[false]
            };
            for &hand in hands {
                if a.procs_weapon_proc {
                    self.poison_proc(hand, t, rap, rng, out, trigger_until, log, true);
                }
                if a.procs_enchants.unwrap_or(a.procs_weapon_proc) {
                    self.hit_procs(
                        hand,
                        t,
                        rap,
                        rng,
                        out,
                        trigger_until,
                        log,
                        true,
                        false,
                        self.stats.melee.is_none(),
                        !a.melee_table,
                    );
                }
            }
        }
        // A damage spell may make the next one free (Elemental Focus), and Lightning
        // Overload may add a second hit of half damage that rolls on its own.
        if a.melee_spell {
            if a.uses_clearcast()
                && self.clearcast_percent > 0.0
                && rng.unit() * 100.0 < self.clearcast_percent
            {
                out.clearcast = true;
            }
            let chance = self.overload[i];
            if a.deals_direct_damage() && chance > 0.0 && rng.unit() * 100.0 < chance {
                let crit = if a.can_crit {
                    self.crit() + self.spell_crit_bonus + bonus
                } else {
                    0.0
                };
                let oo = self.roll_with_miss(rng, self.spell_miss, crit);
                let tl = &mut out.tally[i + 1];
                tl.casts += 1.0;
                let mut half = 0.0;
                match oo {
                    Outcome::Miss | Outcome::Dodge => tl.misses += 1.0,
                    Outcome::Crit => tl.crits += 1.0,
                    _ => tl.hits += 1.0,
                }
                if landed(oo) {
                    half = 0.5
                        * self.direct_damage(i, oo, rng, rap, points, t, false, debuff)
                        * self.damage_factor(t)
                        * self.spell_boosts(i, oo, t, out, trigger_until);
                    out.tally[i + 1].credit(half, out.on_add);
                    out.add(t, half);
                }
                log(out, t, i + 1, "overload", half);
            }
        }
        // Talent effects started by this ability's hit or crit.
        let name = &self.abilities[i].0;
        for (k, e) in self.triggered.iter().enumerate() {
            let fires = match e.trigger.on {
                TriggerEvent::Hit => landed(o),
                TriggerEvent::Crit => any_crit,
                TriggerEvent::Kill => false,
            };
            if fires
                && e.trigger
                    .below_health_percent
                    .is_none_or(|p| t + EPS >= self.fight.duration_seconds * (1.0 - p / 100.0))
                && e.trigger.abilities.iter().any(|a| a == name)
                && (e.chance >= 1.0 || rng.unit() < e.chance)
            {
                let mut covered = out.trigger_time[k];
                out.refresh(
                    self.fight,
                    &mut covered,
                    &mut trigger_until[k],
                    t,
                    t + e.trigger.seconds,
                );
                out.trigger_time[k] = covered;
            }
        }
        out.tally[i + 1].credit(dmg, out.on_add);
        log(out, t, i + 1, outcome_name(o), dmg);
        if landed(o) && a.weapon_damage {
            self.extra_attack(a.off_hand, t, rap, rng, out, trigger_until, log);
            if a.both_hands {
                self.extra_attack(true, t, rap, rng, out, trigger_until, log);
            }
        }

        // Adds in reach (counted when the cast started, as the rotation decided then):
        // each extra target rolls its own attack and damage, at full damage (the
        // boss's uptime factor does not apply to them). Their crits start no talent effects.
        // On an add with the boss in reach, the boss is the first extra target: it
        // rolls with the boss's level and armor and counts as boss damage.
        let max_targets = if out.cleaving && a.weapon_damage {
            a.max_targets.max(2)
        } else {
            a.max_targets
        };
        if a.deals_direct_damage() && max_targets > 1 {
            let extra = (max_targets - 1).min(adds_in_reach);
            let on = self.on_add.get();
            let boss_first = on.is_some() && self.fight.add_at(t).is_some_and(|x| x.boss_in_reach);
            for k in 0..extra {
                let boss = boss_first && k == 0;
                if boss {
                    self.on_add.set(None);
                }
                // Whirlwind strikes each extra target with both weapons.
                let hands: &[bool] = if off_struck {
                    &[a.off_hand, true]
                } else {
                    &[a.off_hand]
                };
                for (h, &hand) in hands.iter().enumerate() {
                    let o = if self.stats.melee.is_some() {
                        let bonus =
                            self.crit_bonus[i] + if h == 1 { self.off_crit_delta } else { 0.0 };
                        self.roll_table(rng, false, hand, a.can_crit, bonus)
                    } else {
                        self.roll(rng, a.can_crit)
                    };
                    if landed(o) && boss {
                        let debuff = out.debuff_armor(t);
                        let hit = self.direct_damage(i, o, rng, rap, points, t, hand, debuff)
                            * self.buff_damage.get();
                        out.tally[i + 1].damage += hit;
                        out.add_to_boss(t, hit);
                        log(out, t, i + 1, &format!("{} (boss)", outcome_name(o)), hit);
                    } else if landed(o) {
                        let add = self.direct_damage(i, o, rng, rap, points, t, hand, 0.0)
                            * self.buff_damage.get();
                        out.tally[i + 1].add_damage += add;
                        out.add_to_adds(t, add);
                        log(out, t, i + 1, &format!("{} (add)", outcome_name(o)), add);
                    }
                }
                self.on_add.set(on);
            }
        }
        dmg
    }

    /// Extra damage of the direct part of spell `i` at `t`: Aftermath, Decimation below its
    /// health share, Incinerate against Immolate, Soul Siphon per effect on the target.
    pub(super) fn spell_direct_factor(&self, i: usize, t: f64, dots: &[Option<DotState>]) -> f64 {
        let a = &self.abilities[i].1;
        let execute: f64 = self.execute_damage[i]
            .iter()
            .filter(|(from, _)| t + EPS >= *from)
            .map(|(_, pct)| 1.0 + pct / 100.0)
            .product();
        let vs_dot = a.bonus_vs_dot.as_ref().map_or(1.0, |b| {
            let up = self
                .abilities
                .iter()
                .position(|(n, _)| *n == b.ability)
                .is_some_and(|j| dots[self.dot_slot(j, t)].is_some());
            if up { 1.0 + b.percent / 100.0 } else { 1.0 }
        });
        self.direct_bonus[i] * execute * vs_dot * self.per_dot_factor(i, dots, t)
    }

    /// Soul Siphon: more damage per listed damage over time on the target, up to a cap.
    pub(super) fn per_dot_factor(&self, i: usize, dots: &[Option<DotState>], t: f64) -> f64 {
        match &self.per_dot[i] {
            Some((pct, list, cap)) => {
                let n = list
                    .iter()
                    .filter(|&&j| dots[self.dot_slot(j, t)].is_some())
                    .count() as f64;
                1.0 + (n * pct).min(*cap) / 100.0
            }
            None => 1.0,
        }
    }

    /// A tick of ability `i` may give a Shadow Trance (Nightfall).
    pub(super) fn maybe_trance(&self, i: usize, rng: &mut Rng, extra: &mut Extra) {
        let chance = self.trance_chance[i];
        if chance > 0.0 && rng.unit() * 100.0 < chance {
            extra.trance = true;
        }
    }

    /// Whether rotation entry `i` may be used with the targets in reach at `t`.
    /// The slot of ability `i`'s damage over time on the target at `t`: the boss and an
    /// add each carry their own.
    pub(super) fn dot_slot(&self, i: usize, t: f64) -> usize {
        i + if self.fight.add_at(t).is_some() {
            self.abilities.len()
        } else {
            0
        }
    }

    /// The time of the last tick of ability `i`'s damage over time.
    pub(super) fn dot_end(&self, i: usize, d: &DotState) -> f64 {
        let step = self.abilities[i]
            .1
            .dot
            .as_ref()
            .map_or(0.0, |x| x.tick_interval);
        d.next_tick + step * (d.ticks_left.max(1) - 1) as f64
    }
}
