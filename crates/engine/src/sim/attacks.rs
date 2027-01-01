//! White swings, ranged shots, extra attacks and the damage of a direct attack.

use super::*;

impl<'a> Model<'a> {
    /// One auto attack swing with the main hand or the off hand.
    pub(super) fn swing(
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
        let o = self.roll_table(
            rng,
            true,
            off_hand,
            true,
            if off_hand { self.off_crit_delta } else { 0.0 },
        );
        let tl = &mut out.tally[0];
        tl.casts += 1.0;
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
        if landed(o) && !off_hand {
            out.mh_landed += 1;
        }
        let dmg = self.swing_damage(o, off_hand, t, rap, rng, out.debuff_armor(t));
        out.tally[0].credit(dmg, out.on_add);
        out.add(t, dmg);
        log(out, t, 0, outcome_name(o), dmg);
        if out.cleaving && self.fight.extra_targets(t) > 0 {
            self.cleave_swing(off_hand, t, rap, rng, out, log);
        }
        if landed(o) {
            out.rage_gain += self.rage_from_hit(dmg, off_hand, o == Outcome::Crit, rng);
        }
        if o == Outcome::Crit {
            self.on_melee_crit(t, rap, out);
        }
        if landed(o) {
            self.poison_proc(off_hand, t, rap, rng, out, trigger_until, log, extra_ok);
            self.hit_procs(
                off_hand,
                t,
                rap,
                rng,
                out,
                trigger_until,
                log,
                extra_ok,
                true,
                false,
                true,
            );
            if extra_ok {
                self.extra_attack(off_hand, t, rap, rng, out, trigger_until, log);
            }
        }
    }

    /// Rage a landed weapon hit of `damage` gives: the damage times the rage per damage
    /// (more from the off hand with its talent), and talent chances of extra rage.
    pub(super) fn rage_from_hit(
        &self,
        damage: f64,
        off_hand: bool,
        crit: bool,
        rng: &mut Rng,
    ) -> f64 {
        if self.rage_max <= 0.0 {
            return 0.0;
        }
        let hand = if off_hand {
            self.off_hand_rage_mult
        } else {
            1.0
        };
        let crit_mult = if crit { self.crit_rage_mult } else { 1.0 };
        damage * self.rage_per_damage * hand * crit_mult
            + self.rage_on_hit_chance(rng)
            + if crit {
                self.rage_on_crit_chance(rng)
            } else {
                0.0
            }
    }

    /// Extra rage from talent chances on a crit (Blood Frenzy, Bear Form).
    pub(super) fn rage_on_crit_chance(&self, rng: &mut Rng) -> f64 {
        let mut rage = 0.0;
        for &(chance, amount) in &self.rage_on_crit {
            if rng.unit() * 100.0 < chance {
                rage += amount;
            }
        }
        rage
    }

    /// Extra rage from talent chances (Unbridled Wrath) on a landed weapon hit or ability.
    pub(super) fn rage_on_hit_chance(&self, rng: &mut Rng) -> f64 {
        let mut rage = 0.0;
        for &(chance, amount) in &self.rage_on_hit {
            if rng.unit() * 100.0 < chance {
                rage += amount;
            }
        }
        rage
    }

    /// What a melee crit starts: Flurry's swings and the bleed (Deep Wounds), which
    /// deals a share of the main-hand weapon's average damage with attack power.
    pub(super) fn on_melee_crit(&self, t: f64, rap: f64, out: &mut RunOut) {
        // Vengeance: a stack, all of them lasting from this crit.
        if let Some((_, max, secs)) = self.vengeance {
            let n = if out.vengeance.1 > t + EPS {
                out.vengeance.0
            } else {
                0
            };
            out.vengeance = ((n + 1).min(max), t + secs);
        }
        if let Some((_, swings)) = self.flurry {
            out.flurry = swings;
        }
        if let Some((percent, seconds, tick)) = self.bleed_on_crit {
            let w = &self.stats.weapon;
            let average = (w.min_damage + w.max_damage) / 2.0 + rap / self.rap_divisor * w.speed;
            let ticks = (seconds / tick).round().max(1.0);
            out.bleeds[out.on_add as usize] = Some(ProcDot {
                on_add: out.on_add,
                next_tick: t + tick,
                ticks_left: ticks as u32,
                tick_damage: average * percent / 100.0 / ticks,
                interval: tick,
            });
            let row = self.abilities.len() + 1 + self.procs.len() + self.shoot.is_some() as usize;
            out.tally[row].casts += 1.0;
        }
    }

    /// Speed factor for the next swing's timer: Flurry while it has swings left, which
    /// each timer set uses up.
    pub(super) fn flurry_factor(&self, out: &mut RunOut) -> f64 {
        match self.flurry {
            Some((factor, _)) if out.flurry > 0 => {
                out.flurry -= 1;
                factor
            }
            _ => 1.0,
        }
    }

    /// Damage of a swing that rolled `o`, against the target `on_add` points at.
    fn swing_damage(
        &self,
        o: Outcome,
        off_hand: bool,
        t: f64,
        rap: f64,
        rng: &mut Rng,
        debuff: f64,
    ) -> f64 {
        if !landed(o) {
            return 0.0;
        }
        let m = self
            .stats
            .melee
            .as_ref()
            .expect("melee swing needs melee stats");
        let w = if off_hand {
            m.off_hand.as_ref().unwrap_or(&self.stats.weapon)
        } else {
            &self.stats.weapon
        };
        let st = self.st();
        let table = st
            .melee
            .as_ref()
            .unwrap_or(m)
            .hand(off_hand, st.miss_percent);
        let base = w.min_damage
            + rng.unit() * (w.max_damage - w.min_damage)
            + rap / self.rap_divisor * w.speed;
        let shape = match o {
            Outcome::Crit => self.crit_mult[0],
            Outcome::Glance => {
                table.glance_low + rng.unit() * (table.glance_high - table.glance_low)
            }
            _ => 1.0,
        };
        let hand = if off_hand {
            m.off_hand_damage_multiplier
        } else {
            1.0
        };
        base * hand
            * self.damage_mult[0]
            * self.hand_armor(off_hand, t, debuff)
            * shape
            * self.damage_factor(t)
            * self.physical_buff.get()
    }

    /// Blade Flurry: the swing strikes one more target in reach, rolled on its own
    /// and at full damage (the window's damage factor does not apply, as for an
    /// ability's extra targets). On an add with the boss in reach the boss is that target.
    /// It starts no poisons or procs.
    fn cleave_swing(
        &self,
        off_hand: bool,
        t: f64,
        rap: f64,
        rng: &mut Rng,
        out: &mut RunOut,
        log: &impl Fn(&mut RunOut, f64, usize, &str, f64),
    ) {
        let on = self.on_add.get();
        let boss = on.is_some() && self.fight.add_at(t).is_some_and(|x| x.boss_in_reach);
        if boss {
            self.on_add.set(None);
        }
        let o = self.roll_table(
            rng,
            true,
            off_hand,
            true,
            if off_hand { self.off_crit_delta } else { 0.0 },
        );
        let debuff = if boss { out.debuff_armor(t) } else { 0.0 };
        let dmg = self.swing_damage(o, off_hand, t, rap, rng, debuff) / self.fight.damage_factor(t);
        if landed(o) {
            if boss {
                out.tally[0].damage += dmg;
                out.add_to_boss(t, dmg);
            } else {
                out.tally[0].add_damage += dmg;
                out.add_to_adds(t, dmg);
            }
            log(
                out,
                t,
                0,
                &format!(
                    "{} ({})",
                    outcome_name(o),
                    if boss { "boss" } else { "add" }
                ),
                dmg,
            );
        }
        self.on_add.set(on);
    }

    /// The unhasted speed of the main hand or the off hand weapon.
    pub(super) fn hand_speed(&self, off_hand: bool) -> f64 {
        let off = self.stats.melee.as_ref().and_then(|m| m.off_hand.as_ref());
        match off {
            Some(w) if off_hand => w.speed,
            _ => self.stats.weapon.speed,
        }
    }

    /// An extra main-hand attack from a proc (Windfury Totem) with its bonus
    /// attack power in `rap`: rolled like an ability, so it cannot glance.
    pub(super) fn proc_attack(
        &self,
        row: usize,
        t: f64,
        rap: f64,
        rng: &mut Rng,
        out: &mut RunOut,
        trigger_until: &[f64],
        log: &impl Fn(&mut RunOut, f64, usize, &str, f64),
    ) {
        let o = self.roll_table(rng, false, false, true, 0.0);
        let tl = &mut out.tally[row];
        tl.casts += 1.0;
        match o {
            Outcome::Miss => tl.misses += 1.0,
            Outcome::Dodge => tl.dodges += 1.0,
            Outcome::Glance => tl.glances += 1.0,
            Outcome::Hit => tl.hits += 1.0,
            Outcome::Crit => tl.crits += 1.0,
        }
        let mut dmg = 0.0;
        if landed(o) {
            let w = &self.stats.weapon;
            let base = w.min_damage
                + rng.unit() * (w.max_damage - w.min_damage)
                + rap / self.rap_divisor * w.speed;
            let shape = if o == Outcome::Crit {
                self.crit_mult[0]
            } else {
                1.0
            };
            dmg = base
                * self.damage_mult[0]
                * self.hand_armor(false, t, out.debuff_armor(t))
                * shape
                * self.damage_factor(t);
        }
        out.tally[row].credit(dmg, out.on_add);
        out.add(t, dmg);
        log(out, t, row, outcome_name(o), dmg);
        // Forever: a crit of an extra attack starts Flurry too (assumed; it uses no swing of it).
        if o == Outcome::Crit {
            self.on_melee_crit(t, rap, out);
        }
        if landed(o) {
            self.poison_proc(false, t, rap, rng, out, trigger_until, log, false);
            self.hit_procs(
                false,
                t,
                rap,
                rng,
                out,
                trigger_until,
                log,
                false,
                true,
                false,
                true,
            );
        }
    }

    /// One Shot with a melee class's ranged weapon: a miss or crit roll (no
    /// dodge or glancing blow), weapon and ammo damage plus ranged attack power
    /// at the weapon's speed, after armor. It starts no poisons, only the ranged
    /// weapon's procs.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn shoot(
        &self,
        sh: &ShootModel,
        t: f64,
        rap: f64,
        rng: &mut Rng,
        out: &mut RunOut,
        trigger_until: &[f64],
        log: &impl Fn(&mut RunOut, f64, usize, &str, f64),
    ) {
        let row = self.abilities.len() + 1 + self.procs.len();
        let crit = (self.crit() - sh.melee_only_crit_percent).max(0.0);
        let o = self.roll_with_miss(rng, sh.miss_percent, crit);
        let tl = &mut out.tally[row];
        tl.casts += 1.0;
        let mut dmg = 0.0;
        match o {
            Outcome::Crit => tl.crits += 1.0,
            Outcome::Hit => tl.hits += 1.0,
            _ => tl.misses += 1.0,
        }
        if landed(o) {
            let w = &sh.weapon;
            let base = w.min_damage
                + rng.unit() * (w.max_damage - w.min_damage)
                + sh.ammo_dps * w.speed
                + sh.attack_power / self.rap_divisor * w.speed;
            let shape = if o == Outcome::Crit {
                sh.crit_mult
            } else {
                1.0
            };
            dmg = base
                * self.damage_mult[0]
                * self.hand_armor(false, t, out.debuff_armor(t))
                * shape
                * self.damage_factor(t);
        }
        out.tally[row].credit(dmg, out.on_add);
        out.add(t, dmg);
        log(out, t, row, outcome_name(o), dmg);
        if landed(o) {
            self.hit_procs(
                false,
                t,
                rap,
                rng,
                out,
                trigger_until,
                log,
                false,
                true,
                true,
                true,
            );
        }
    }

    /// The melee swing of a weaving trip: a white swing on the melee table (miss,
    /// dodge, glancing blow, crit, hit), weapon damage plus melee attack power at
    /// the weapon's speed, after armor.
    pub(super) fn weave_swing(
        &self,
        w: &WeaveModel,
        t: f64,
        rng: &mut Rng,
        out: &mut RunOut,
        log: &impl Fn(&mut RunOut, f64, usize, &str, f64),
    ) -> bool {
        let row = self.weave_row();
        let o = &w.outcomes;
        let u = rng.unit() * 100.0;
        let outcome = if u < o.miss {
            Outcome::Miss
        } else if u < o.miss + o.dodge {
            Outcome::Dodge
        } else if u < o.miss + o.dodge + o.glance {
            Outcome::Glance
        } else if u < o.miss + o.dodge + o.glance + o.crit {
            Outcome::Crit
        } else {
            Outcome::Hit
        };
        let tl = &mut out.tally[row];
        tl.casts += 1.0;
        match outcome {
            Outcome::Miss => tl.misses += 1.0,
            Outcome::Dodge => tl.dodges += 1.0,
            Outcome::Glance => tl.glances += 1.0,
            Outcome::Crit => tl.crits += 1.0,
            Outcome::Hit => tl.hits += 1.0,
        }
        let mut dmg = 0.0;
        if landed(outcome) {
            let wp = &w.weapon;
            let base = wp.min_damage
                + rng.unit() * (wp.max_damage - wp.min_damage)
                + w.attack_power / self.rap_divisor * wp.speed;
            let shape = match outcome {
                Outcome::Crit => w.crit_mult,
                Outcome::Glance => w.glance_low + rng.unit() * (w.glance_high - w.glance_low),
                _ => 1.0,
            };
            dmg = base
                * self.damage_mult[0]
                * self.hand_armor(false, t, out.debuff_armor(t))
                * shape
                * self.fight.damage_factor(t);
        }
        out.tally[row].credit(dmg, out.on_add);
        out.add(t, dmg);
        log(out, t, row, outcome_name(outcome), dmg);
        landed(outcome)
    }

    /// A weaving ability (Raptor Strike, Mongoose Bite, Strider Kick) used in place of the
    /// white swing: the special-attack table, weapon damage plus attack power at the
    /// weapon's speed (a share of it for `weapon_percent`) plus the rank's flat damage,
    /// after armor. A landed Mongoose Bite with Lacerating Strikes leaves a bleed of a share
    /// of its damage. Returns whether it landed.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn weave_ability(
        &self,
        i: usize,
        w: &WeaveModel,
        t: f64,
        rng: &mut Rng,
        out: &mut RunOut,
        dots: &mut [Option<DotState>],
        log: &impl Fn(&mut RunOut, f64, usize, &str, f64),
    ) -> bool {
        let a = &self.abilities[i].1;
        let o = w
            .table_stats
            .outcomes_with_crit(false, false, self.crit_bonus[i])
            .expect("melee table set for the weave");
        let u = rng.unit() * 100.0;
        let outcome = if u < o.miss {
            Outcome::Miss
        } else if u < o.miss + o.dodge {
            Outcome::Dodge
        } else if u < o.miss + o.dodge + o.crit {
            Outcome::Crit
        } else {
            Outcome::Hit
        };
        let tl = &mut out.tally[i + 1];
        tl.casts += 1.0;
        match outcome {
            Outcome::Miss => tl.misses += 1.0,
            Outcome::Dodge => tl.dodges += 1.0,
            Outcome::Crit => tl.crits += 1.0,
            _ => tl.hits += 1.0,
        }
        let mut dmg = 0.0;
        if landed(outcome) {
            let wp = &w.weapon;
            let weapon = wp.min_damage
                + rng.unit() * (wp.max_damage - wp.min_damage)
                + w.attack_power / self.rap_divisor * wp.speed;
            let armor = if a.armor_applies {
                self.hand_armor(false, t, out.debuff_armor(t))
            } else {
                1.0
            };
            let crit = if outcome == Outcome::Crit {
                self.crit_mult[i + 1]
            } else {
                1.0
            };
            dmg = (weapon * a.weapon_percent / 100.0 + a.flat_damage)
                * self.damage_mult[i + 1]
                * armor
                * crit
                * self.fight.damage_factor(t);
            // Lacerating Strikes: a share of the damage again as a bleed that ignores armor.
            if let (percent, Some(d)) = (self.hit_bleed[i], &a.dot)
                && percent > 0.0
            {
                let ticks = (d.duration / d.tick_interval).round().max(1.0);
                dots[self.dot_slot(i, t)] = Some(DotState {
                    next_tick: t + d.tick_interval,
                    ticks_left: ticks as u32,
                    tick_damage: dmg * percent
                        / 100.0
                        / ticks
                        / self.fight.damage_factor(t).max(EPS),
                    rap_per_tick: 0.0,
                    modifier: 1.0,
                    can_crit: false,
                    bleed: true,
                    on_add: out.on_add,
                    sp_per_tick: 0.0,
                    spell: false,
                    stacks: 1,
                    growth: 1.0,
                    scale: 1.0,
                    interval: d.tick_interval,
                });
            }
        }
        out.tally[i + 1].credit(dmg, out.on_add);
        out.add(t, dmg);
        log(out, t, i + 1, outcome_name(outcome), dmg);
        landed(outcome)
    }

    /// One white attack of the hunter's pet: `(base DPS + pet attack power / 14) x swing time`
    /// times the pet's damage modifiers (happiness, family, talents, Bestial Wrath), on the
    /// melee table, after armor. Returns whether it crit (Frenzy).
    pub(super) fn pet_swing(
        &self,
        p: &PetModel,
        t: f64,
        rap: f64,
        wrath_percent: f64,
        rng: &mut Rng,
        out: &mut RunOut,
        log: &impl Fn(&mut RunOut, f64, usize, &str, f64),
    ) -> bool {
        let row = self.pet_row();
        let o = &p.outcomes;
        let u = rng.unit() * 100.0;
        let outcome = if u < o.miss {
            Outcome::Miss
        } else if u < o.miss + o.dodge {
            Outcome::Dodge
        } else if u < o.miss + o.dodge + o.glance {
            Outcome::Glance
        } else if u < o.miss + o.dodge + o.glance + o.crit {
            Outcome::Crit
        } else {
            Outcome::Hit
        };
        let tl = &mut out.tally[row];
        tl.casts += 1.0;
        match outcome {
            Outcome::Miss => tl.misses += 1.0,
            Outcome::Dodge => tl.dodges += 1.0,
            Outcome::Glance => tl.glances += 1.0,
            Outcome::Crit => tl.crits += 1.0,
            Outcome::Hit => tl.hits += 1.0,
        }
        let mut dmg = 0.0;
        if landed(outcome) {
            // The pet takes a share of the higher attack power; the swing's damage is
            // normalized around its speed, so a faster pet hits for less.
            let pet_ap = p.ap_inheritance * rap.max(p.melee_attack_power);
            let base = (p.base_dps + pet_ap / self.rap_divisor) * p.swing_seconds;
            let shape = match outcome {
                Outcome::Crit => p.crit_mult,
                Outcome::Glance => p.glance_low + rng.unit() * (p.glance_high - p.glance_low),
                _ => 1.0,
            };
            dmg = base
                * p.damage_mult
                * (1.0 + wrath_percent / 100.0)
                * self.hand_armor(false, t, out.debuff_armor(t))
                * shape
                * self.fight.damage_factor(t);
        }
        out.tally[row].credit(dmg, out.on_add);
        out.add(t, dmg);
        log(out, t, row, outcome_name(outcome), dmg);
        outcome == Outcome::Crit
    }

    /// One use of the pet's autocast ability `k` (Claw, Bite): a damage roll in its range
    /// times the pet's damage modifiers, on the yellow table (no glancing blow), after armor.
    /// Returns whether it crit (Frenzy).
    pub(super) fn pet_ability(
        &self,
        p: &PetModel,
        k: usize,
        t: f64,
        wrath_percent: f64,
        rng: &mut Rng,
        out: &mut RunOut,
        log: &impl Fn(&mut RunOut, f64, usize, &str, f64),
    ) -> bool {
        let row = self.pet_row() + 1 + k;
        let a = &p.abilities[k];
        let o = &p.special;
        let u = rng.unit() * 100.0;
        let outcome = if u < o.miss {
            Outcome::Miss
        } else if u < o.miss + o.dodge {
            Outcome::Dodge
        } else if u < o.miss + o.dodge + o.crit {
            Outcome::Crit
        } else {
            Outcome::Hit
        };
        let tl = &mut out.tally[row];
        tl.casts += 1.0;
        match outcome {
            Outcome::Miss => tl.misses += 1.0,
            Outcome::Dodge => tl.dodges += 1.0,
            Outcome::Crit => tl.crits += 1.0,
            _ => tl.hits += 1.0,
        }
        let mut dmg = 0.0;
        if landed(outcome) {
            let crit = if outcome == Outcome::Crit {
                p.crit_mult
            } else {
                1.0
            };
            dmg = (a.min + rng.unit() * (a.max - a.min))
                * p.damage_mult
                * (1.0 + wrath_percent / 100.0)
                * self.hand_armor(false, t, out.debuff_armor(t))
                * crit
                * self.fight.damage_factor(t);
        }
        out.tally[row].credit(dmg, out.on_add);
        out.add(t, dmg);
        log(out, t, row, outcome_name(outcome), dmg);
        outcome == Outcome::Crit
    }

    /// A landed melee hit may give one extra main-hand swing (Hack and Slash), by the
    /// chance of the hand that hit; it cannot chain.
    pub(super) fn extra_attack(
        &self,
        off_hand: bool,
        t: f64,
        rap: f64,
        rng: &mut Rng,
        out: &mut RunOut,
        trigger_until: &[f64],
        log: &impl Fn(&mut RunOut, f64, usize, &str, f64),
    ) {
        let chance = self.hand_extra_attack[off_hand as usize];
        if chance > 0.0 && rng.unit() * 100.0 < chance {
            self.swing(false, t, rap, rng, out, trigger_until, log, false);
        }
    }

    /// One landed hit of ability `i` with the main hand or the off hand, before the
    /// fight's damage factor: weapon, flat and attack-power damage, combo points,
    /// talents, armor (less `debuff` armor) and crit.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn direct_damage(
        &self,
        i: usize,
        o: Outcome,
        rng: &mut Rng,
        rap: f64,
        points: u32,
        t: f64,
        off_hand: bool,
        debuff: f64,
    ) -> f64 {
        let a = &self.abilities[i].1;
        let armor = if a.armor_applies {
            self.hand_armor(off_hand, t, debuff)
        } else {
            1.0
        };
        let off = self
            .stats
            .melee
            .as_ref()
            .filter(|_| off_hand)
            .and_then(|m| {
                m.off_hand
                    .as_ref()
                    .map(|w| (w, m.off_hand_damage_multiplier))
            });
        let weapon = if a.weapon_damage {
            let hand = off.map_or(&self.stats.weapon, |(w, _)| w);
            let percent = match (hand.dagger, a.dagger_weapon_percent) {
                (true, Some(p)) => p,
                _ => a.weapon_percent,
            };
            let hit = match off {
                Some((w, share)) => {
                    let speed = if a.normalized_speed {
                        self.off_hand_norm_speed
                    } else {
                        w.speed
                    };
                    (w.min_damage
                        + rng.unit() * (w.max_damage - w.min_damage)
                        + rap / self.rap_divisor * speed)
                        * share
                }
                None => self.weapon_hit(rng, rap, a.normalized_speed),
            };
            let bonus = a
                .creature_bonus
                .as_ref()
                .filter(|b| b.creatures.iter().any(|k| self.fight.is_creature(k)))
                .map_or(0.0, |b| b.weapon_percent);
            hit * ((percent + bonus) / 100.0)
        } else {
            0.0
        };
        let combo_damage = a.combo_damage.map_or(0.0, |cd| {
            let (low, high) = cd.range(points);
            low + rng.unit() * (high - low) + cd.ap_per_point * points as f64 * rap
        });
        let crit = if o == Outcome::Crit {
            self.crit_mult[i + 1]
        } else {
            1.0
        };
        let rage_bonus = if a.rage_damage > 0.0 {
            self.rage_bonus.get()
        } else {
            0.0
        };
        let energy = a.energy_conversion * self.spare_energy.get();
        let physical =
            weapon + a.flat_damage + a.rap_coefficient * rap + combo_damage + rage_bonus + energy;
        // Holy damage ignores armor: a range and a share of spell damage.
        if a.holy_damage.is_none() && a.spell_power_coefficient == 0.0 {
            return physical * self.damage_mult[i + 1] * armor * crit * self.physical_buff.get();
        }
        let holy = a
            .holy_damage
            .map_or(0.0, |[lo, hi]| lo + rng.unit() * (hi - lo))
            + a.spell_power_coefficient * (self.spell_damage_now() + self.sp_adjust[i]);
        // Consecrated Ground raises Holy spells, not a weapon strike's Holy part.
        let holy = if a.spell {
            holy * self.ground_factor.get()
        } else {
            holy
        };
        let weapon_strike = if a.spell {
            1.0
        } else {
            self.physical_buff.get()
        };
        (physical * armor + holy) * self.damage_mult[i + 1] * crit * weapon_strike
    }
}
