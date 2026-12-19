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
    /// Mana restored by an item used since the last check.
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
    /// The latest kill a use of a Remorseless Attacks ability has taken its crit from.
    pub(super) kill_used: Option<f64>,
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
    ) {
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
        let mut dmg = low + rng.unit() * (high - low);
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
                    trigger_until[k] = t;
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
            log(out, t, i + 1, "mark", 0.0);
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
            // Energy it gives on use (Thistle Tea).
            extra.energy_gain += self.energy_gain[i];
            extra.mana_gain += a.mana_gain;
            out.rage_gain += self.rage_gain[i];
            if a.buff.is_none() {
                let event = if a.enters_stealth {
                    "stealth"
                } else if a.mana_gain > 0.0 {
                    "mana"
                } else if self.energy_gain[i] > 0.0 {
                    "energy"
                } else if a.resets_cooldowns {
                    "reset"
                } else {
                    "buff"
                };
                log(out, t, i + 1, event, 0.0);
            }
            return 0.0;
        }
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
        // The newest kill still inside its window gives its crit to this one use.
        let (kill_points, kill_seconds) = self.kill_crit[i];
        let kill = self
            .kills
            .iter()
            .chain(out.kills.iter())
            .copied()
            .filter(|&k| {
                k <= t + EPS && t < k + kill_seconds - EPS && extra.kill_used.is_none_or(|u| k > u)
            })
            .fold(f64::NEG_INFINITY, f64::max);
        let kill_bonus = if kill_points > 0.0 && kill > f64::NEG_INFINITY {
            extra.kill_used = Some(kill);
            kill_points
        } else {
            0.0
        };
        let bonus = self.crit_bonus[i] + kill_bonus + if sure { 100.0 } else { 0.0 };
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
        } else if self.stats.melee.is_some() {
            self.roll_table(rng, false, a.off_hand, a.can_crit, bonus)
        } else {
            self.roll(rng, a.can_crit)
        };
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
        if landed(o) {
            let armor = if a.armor_applies {
                self.hand_armor(a.off_hand, t, debuff)
            } else {
                1.0
            };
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
                dmg = self.direct_damage(i, o, rng, rap, points, t, a.off_hand, debuff)
                    * self.damage_factor(t)
                    * poisoned
                    * bleeding
                    * self.spell_boosts(i, o, t, out, trigger_until);
                extra.energy_spent = a.energy_conversion > 0.0;
            }
            if let Some(d) = &a.dot {
                // A table by combo points gives total damage, duration and attack power per
                // tick; talents lengthen the duration at the same damage per tick.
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
                dots[self.dot_slot(i, t)] = Some(DotState {
                    next_tick: t + d.tick_interval,
                    ticks_left: ticks,
                    tick_damage: total / base_ticks,
                    rap_per_tick,
                    modifier: self.damage_mult[i + 1] * armor,
                    can_crit: d.can_crit,
                    bleed: a.bleed,
                    on_add: out.on_add,
                });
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
            if self.energy_gain[i] > 0.0 {
                extra.energy_gain += self.energy_gain[i];
            }
            if let Some(w) = &a.ignores_stealth_for {
                extra.stealth_free = Some((i, t + w.seconds));
            }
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
            };
            if fires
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
