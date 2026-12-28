//! One fight: the event loop over swings, energy and mana ticks, the rotation and the timeline.

use super::*;

#[derive(Default, Clone)]
pub(super) struct Tally {
    pub(super) damage: f64,
    pub(super) add_damage: f64,
    pub(super) casts: f64,
    pub(super) hits: f64,
    pub(super) crits: f64,
    pub(super) misses: f64,
    pub(super) ticks: f64,
    pub(super) dodges: f64,
    pub(super) glances: f64,
}

impl Tally {
    /// Counts damage dealt to the main target: an add's (`on_add`) or the boss's.
    pub(super) fn credit(&mut self, damage: f64, on_add: bool) {
        if on_add {
            self.add_damage += damage;
        } else {
            self.damage += damage;
        }
    }
}

pub(crate) struct RunOut {
    /// The next damage spell is free (Elemental Focus).
    pub(super) clearcast: bool,
    /// Water Shield globes left.
    pub(super) water_charges: u32,
    /// Maelstrom Weapon stacks and when they run out.
    pub(super) maelstrom_stacks: u32,
    pub(super) maelstrom_until: f64,
    pub(crate) total: f64,
    /// Damage to adds.
    pub(crate) adds: f64,
    /// The main target is an add (`Model::aim`): its damage counts in `adds`.
    pub(super) on_add: bool,
    /// A buff that makes melee attacks strike one more target is running.
    pub(super) cleaving: bool,
    pub(super) tally: Vec<Tally>,
    pub(super) log: Vec<LogEntry>,
    /// Whether this run keeps its log (the first fight only).
    pub(super) record: bool,
    pub(super) mana: Vec<ManaPoint>,
    /// Damage per timeline bucket.
    pub(super) timeline: Vec<f64>,
    /// Seconds each ability's buff and each talent effect was active.
    pub(super) buff_time: Vec<f64>,
    pub(super) trigger_time: Vec<f64>,
    pub(super) end: f64,
    /// The active mark that stores damage dealt to the target.
    pub(super) mark: Option<Mark>,
    /// The stacking poison (Deadly Poison) on the boss, then on an add.
    pub(super) poison_dots: [Option<PoisonDot>; 2],
    /// When each proc's buff runs out.
    pub(super) proc_until: Vec<f64>,
    /// Each proc's damage over time on the target, if running.
    /// (On the boss, then on an add.)
    pub(super) proc_dots: Vec<Option<ProcDot>>,
    /// Energy restored by procs, not yet added.
    pub(super) energy_gain: f64,
    /// Rage from hits, not yet added.
    pub(super) rage_gain: f64,
    /// Swings left that Flurry speeds up.
    pub(super) flurry: u32,
    /// Attacks the target dodged, and landed main-hand melee hits, so far.
    pub(super) dodged: u32,
    pub(super) mh_landed: u32,
    /// When the windows of `dodge` and `avoided` last opened (see `Ability::window`).
    pub(super) window_open: [f64; 2],
    /// Enrage: when it ends and its damage in percent.
    pub(super) enrage: (f64, f64),
    /// The bleed a crit started (Deep Wounds) on the boss and on an add, if running.
    pub(super) bleeds: [Option<ProcDot>; 2],
    /// The character's own armor debuff on the target (Expose Armor): until, armor.
    pub(super) armor_debuff: (f64, f64),
    /// Adds the character killed with damage (their health is known), by time.
    pub(super) kills: Vec<f64>,
    /// The Seal that is up: its ability and when it ends.
    pub(super) seal: Option<(usize, f64)>,
    /// Stored copies of a Seal (Unsealed Wrath): the Seal's ability, stacks, when they end.
    pub(super) stored_seal: Option<(usize, u32, f64)>,
    /// The Holy damage the target takes more (Judgement of the Crusader): until, amount.
    pub(super) holy_taken: (f64, f64),
    /// Vengeance stacks and when they end.
    pub(super) vengeance: (u32, f64),
    /// The target stands in Consecration until then.
    pub(super) ground_until: f64,
    /// The add being attacked: the end of its run, health left, adds left after it.
    pub(super) add_hp: Option<AddHp>,
}

/// An add's health while the character attacks it (`AddTarget::health`).
#[derive(Clone, Copy)]
pub(super) struct AddHp {
    pub(super) run_end: f64,
    pub(super) health: f64,
    pub(super) left: f64,
    pub(super) spare: u32,
}

impl RunOut {
    /// Adds damage dealt to the target at time `t`: it is also stored by an active mark.
    pub(super) fn add(&mut self, t: f64, damage: f64) {
        self.store(t, damage, false, self.on_add);
        self.add_raw(t, damage);
    }

    /// Adds damage over time dealt at time `t`.
    /// A damage-over-time tick, counted on the target it was put on (`on_add`).
    pub(super) fn add_dot(&mut self, t: f64, damage: f64, on_add: bool) {
        self.store(t, damage, true, on_add);
        self.add_to(t, damage, on_add);
    }

    /// A mark stores only damage to the target it is on (`on_add`).
    pub(super) fn store(&mut self, t: f64, damage: f64, dot: bool, on_add: bool) {
        if let Some(m) = &mut self.mark {
            if t < m.until - EPS && m.on_add == on_add {
                m.stored += damage * m.rate * if dot { m.dot_multiplier } else { 1.0 };
            }
        }
    }

    /// Adds damage to the main target at time `t` to the total (or to the adds,
    /// when the main target is an add) and to its timeline bucket.
    pub(super) fn add_raw(&mut self, t: f64, damage: f64) {
        self.add_to(t, damage, self.on_add);
    }

    fn add_to(&mut self, t: f64, damage: f64, on_add: bool) {
        if on_add {
            self.adds += damage;
            self.hurt_add(t, damage);
        } else {
            self.total += damage;
        }
        self.bucket(t, damage);
    }

    /// Damage to the add being attacked: it dies at 0 health (a kill at `t`), then the
    /// next add of the run steps in, and when none is left the damage kills nothing.
    fn hurt_add(&mut self, t: f64, damage: f64) {
        let Some(mut hp) = self.add_hp else { return };
        hp.left -= damage;
        while hp.left <= 0.0 {
            self.kills.push(t);
            if hp.spare > 0 {
                hp.spare -= 1;
                hp.left += hp.health;
            } else {
                hp.left = f64::INFINITY;
            }
        }
        self.add_hp = Some(hp);
    }

    /// Adds damage at time `t` to its timeline bucket, which shows all damage.
    fn bucket(&mut self, t: f64, damage: f64) {
        let last = self.timeline.len().saturating_sub(1);
        if let Some(b) = self
            .timeline
            .get_mut(((t / TIMELINE_SECONDS) as usize).min(last))
        {
            *b += damage;
        }
    }

    /// Starts or refreshes an effect at `t` that lasts until `new_until`, replacing
    /// what was left of the old one, and counts its time inside the fight.
    /// Only time the target can be hit counts (`Fight::hittable_seconds`).
    pub(super) fn refresh(
        &self,
        fight: &Fight,
        covered: &mut f64,
        until: &mut f64,
        t: f64,
        new_until: f64,
    ) {
        let start = t.max(0.0);
        *covered -= fight.hittable_seconds(start, until.min(self.end));
        *covered += fight.hittable_seconds(start, new_until.min(self.end));
        *until = new_until;
    }

    /// Armor the character's own debuff takes off the target at `t`.
    pub(super) fn debuff_armor(&self, t: f64) -> f64 {
        if self.armor_debuff.0 > t + EPS {
            self.armor_debuff.1
        } else {
            0.0
        }
    }

    /// Damage to an extra target that is an add: in the timeline but not in `total`.
    pub(super) fn add_to_adds(&mut self, t: f64, damage: f64) {
        self.adds += damage;
        self.bucket(t, damage);
    }

    /// Damage to the boss as an extra target, while the main target is an add.
    pub(super) fn add_to_boss(&mut self, t: f64, damage: f64) {
        self.total += damage;
        self.bucket(t, damage);
    }
}

impl<'a> Model<'a> {
    /// Cast time of ability `i` at `t` with buffs and Maelstrom Weapon stacks, and the buff
    /// of an instant next cast (Nature's Swiftness) it uses up.
    pub(super) fn cast_time_now(
        &self,
        i: usize,
        t: f64,
        out: &RunOut,
        buff_until: &[f64],
    ) -> (f64, Option<usize>) {
        let a = &self.abilities[i];
        let name = &a.0;
        let live = |j: usize| buff_until[j] > t + EPS;
        if a.1.cast_time <= 0.0 {
            return (0.0, None);
        }
        for (j, (_, b)) in self.abilities.iter().enumerate() {
            if let Some(buff) = &b.buff
                && live(j)
                && buff.instant_for.contains(name)
            {
                return (0.0, Some(j));
            }
        }
        let less: f64 = self
            .abilities
            .iter()
            .enumerate()
            .filter(|(j, _)| live(*j))
            .filter_map(|(_, (_, b))| b.buff.as_ref())
            .filter(|b| b.cast_less_for.contains(name))
            .map(|b| b.cast_less)
            .sum();
        let mut ct = (a.1.cast_time - less).max(0.0);
        if let Some(m) = &self.maelstrom
            && m.spell == i
        {
            ct *= (1.0 - m.cost_percent_per_stack * self.stacks_at(out, t) as f64 / 100.0).max(0.0);
        }
        (ct, None)
    }

    /// Maelstrom Weapon stacks that still count at `t`.
    pub(super) fn stacks_at(&self, out: &RunOut, t: f64) -> u32 {
        if out.maelstrom_until > t + EPS {
            out.maelstrom_stacks
        } else {
            0
        }
    }

    /// Mana ability `i` costs now: nothing while a damage spell is free (Elemental Focus),
    /// less per Maelstrom Weapon stack on Lightning Bolt.
    pub(super) fn mana_now(
        &self,
        i: usize,
        out: &RunOut,
        t: f64,
        buff_until: &[f64],
        extra: &Extra,
    ) -> f64 {
        let a = &self.abilities[i].1;
        if a.uses_clearcast() && out.clearcast {
            return 0.0;
        }
        let base = self.mana_cost(i, t, buff_until, extra);
        match &self.maelstrom {
            Some(m) if m.spell == i => {
                let cut = m.cost_percent_per_stack * self.stacks_at(out, t) as f64;
                base * (1.0 - cut / 100.0).max(0.0)
            }
            _ => base,
        }
    }

    pub(crate) fn run_all(&self, progress: &mut Progress) -> Vec<RunOut> {
        (0..self.fight.iterations as u64)
            .map(|i| {
                let out = self.run(self.fight.seed.wrapping_add(i), false);
                progress.fight();
                out
            })
            .collect()
    }

    pub(crate) fn run(&self, seed: u64, record: bool) -> RunOut {
        let n = self.abilities.len();
        let end = self.fight.duration_seconds;
        let mut rng = Rng(seed);
        let mut out = RunOut {
            total: 0.0,
            adds: 0.0,
            on_add: false,
            cleaving: false,
            tally: vec![Tally::default(); self.pet_row() + self.pet_rows()],
            log: Vec::new(),
            record,
            mana: Vec::new(),
            timeline: vec![0.0; (end / TIMELINE_SECONDS).ceil().max(1.0) as usize],
            buff_time: vec![0.0; n],
            trigger_time: vec![0.0; self.triggered.len()],
            end,
            mark: None,
            poison_dots: [None, None],
            proc_until: vec![0.0; self.procs.len()],
            proc_dots: vec![None; 2 * self.procs.len()],
            energy_gain: 0.0,
            rage_gain: 0.0,
            flurry: 0,
            clearcast: false,
            water_charges: 0,
            maelstrom_stacks: 0,
            maelstrom_until: f64::NEG_INFINITY,
            dodged: 0,
            mh_landed: 0,
            window_open: [f64::NEG_INFINITY; 2],
            enrage: (f64::NEG_INFINITY, 0.0),
            bleeds: [None, None],
            armor_debuff: (f64::NEG_INFINITY, 0.0),
            kills: Vec::new(),
            seal: None,
            stored_seal: None,
            holy_taken: (f64::NEG_INFINITY, 0.0),
            vengeance: (0, f64::NEG_INFINITY),
            ground_until: f64::NEG_INFINITY,
            add_hp: None,
        };
        // The model is shared between fights: start each on the boss.
        self.aim(0.0, &mut out);
        let mut t = 0.0;
        // Auto attacks start at the pull: nothing can be hit before it.
        let pull = self.fight.pull_seconds();
        let mut next_auto = if self.auto_on { pull } else { f64::INFINITY };
        let mut casting: Option<(f64, usize)> = None;
        // Adds in reach when the current cast started.
        let mut cast_adds = 0;
        let mut gcd_ready = 0.0;
        let mut cd_ready = vec![0.0; n];
        // A demon's spell lands first when its cast has run from the pull.
        let mut pet_next: Vec<f64> = (0..n)
            .map(|i| pull + self.abilities[i].1.cast_time)
            .collect();
        let mut buff_until = vec![f64::NEG_INFINITY; n];
        // Damage over time per ability on the boss, then on an add (`Model::dot_slot`).
        let mut dots: Vec<Option<DotState>> = (0..2 * n).map(|_| None).collect();
        let mut mana = self.stats.mana;
        let mut last_mana_use = f64::NEG_INFINITY;
        let mut trigger_until = vec![f64::NEG_INFINITY; self.triggered.len()];
        let mut next_mana_tick = self.mana_tick;
        let mut next_sample = 0.0;
        // Melee: the off-hand swing timer, energy, and combo points on the target.
        let dual_wield = self
            .stats
            .melee
            .as_ref()
            .is_some_and(|m| m.off_hand.is_some());
        let mut next_off = pull;
        let mut next_shot = pull;
        // Melee weaving: when the melee swing is ready, the pending trip's swing
        // time, and when the hunter is back at range.
        let mut next_melee = pull;
        let mut weave_swing: Option<f64> = None;
        let mut weave_back = f64::NEG_INFINITY;
        // The pet's next white attack, and when Frenzy's attack speed runs out.
        let mut next_pet = pull;
        let mut frenzy_until = f64::NEG_INFINITY;
        // The pet's Focus, when it was last counted, and when each of its abilities is ready.
        let mut pet_focus = self.pet.as_ref().map_or(0.0, |p| p.focus_max);
        let mut pet_focus_at = pull;
        let mut pet_ready =
            vec![f64::NEG_INFINITY; self.pet.as_ref().map_or(0, |p| p.abilities.len())];
        let mut energy = self.energy_max;
        // Rage starts empty and does not regenerate; Heroic Strike waits for the next swing.
        let mut rage = 0.0_f64;
        // Furor: the shift into the form before the pull may give rage.
        {
            let mut shift = Rng(seed ^ SHIFT_SEED);
            for &(chance, amount) in &self.rage_on_shift {
                if chance >= 100.0 || shift.unit() * 100.0 < chance {
                    rage = (rage + amount).min(self.rage_max);
                }
            }
        }
        let mut queued: Option<usize> = None;
        let mut next_rage: Vec<f64> = self
            .rage_per_interval
            .iter()
            .map(|&(_, secs)| pull + secs)
            .collect();
        // The server ticks energy on its own clock, so the first tick comes at a
        // random point in the first interval. Its own generator keeps the combat
        // rolls the same.
        let mut next_energy_tick = self
            .fight
            .energy_tick_phase
            .unwrap_or_else(|| self.energy_tick * (1.0 - Rng(seed ^ ENERGY_PHASE_SEED).unit()));
        let mut combo: u32 = 0;
        let mut extra = Extra::default();
        // Out of combat until the first swing or ability; stealthed likewise when the fight starts so.
        let mut ooc = self.starts_stealthed;
        let mut stealthed = self.starts_stealthed;
        // A stealth opener the rotation can afford holds the first swings back until it has been used.
        let dagger = self.stats.weapon.dagger;
        let off_weapon = self.stats.melee.as_ref().and_then(|m| m.off_hand.as_ref());
        let mut defer_swings = stealthed
            && (0..n).any(|i| {
                let a = &self.abilities[i].1;
                a.requires_stealth
                    && (dagger || !a.requires_dagger)
                    && energy + EPS >= self.energy_cost(i, ooc, 0.0)
                    && self.targets_allow(i, 0.0)
            });
        // Swings wait at most a global cooldown per ability that keeps stealth, and one for
        // the opener, after the pull: a rotation condition may never let the opener go.
        let hold_span = self.gcd
            * (1.0
                + (0..n)
                    .filter(|&i| self.abilities[i].1.keeps_stealth)
                    .count() as f64);
        let mut hold_until = pull + hold_span;

        let log = |out: &mut RunOut, t: f64, src: usize, event: &str, damage: f64| {
            if record && out.log.len() < LOG_LIMIT {
                let source = if src == 0 {
                    self.auto.name.clone()
                } else if src <= n {
                    self.abilities[src - 1].0.clone()
                } else if src <= n + self.procs.len() {
                    self.procs[src - 1 - n].name.clone()
                } else if self.shoot.is_some() && src == n + 1 + self.procs.len() {
                    self.shoot
                        .as_ref()
                        .map_or_else(String::new, |sh| sh.name.clone())
                } else if self.bleed_on_crit.is_some()
                    && src == n + 1 + self.procs.len() + self.shoot.is_some() as usize
                {
                    BLEED_ON_CRIT_NAME.to_string()
                } else if self.weave.is_some() && src == self.weave_row() {
                    "Melee weave".to_string()
                } else if self.pet.is_some() && src == self.pet_row() {
                    "Pet".to_string()
                } else if let Some(a) = self
                    .pet
                    .as_ref()
                    .and_then(|p| p.abilities.get(src.wrapping_sub(self.pet_row() + 1)))
                {
                    a.name.clone()
                } else {
                    String::new()
                };
                out.log.push(LogEntry {
                    time: t,
                    source,
                    event: event.into(),
                    damage,
                    until: None,
                });
            }
        };

        // Mana sample at time s: the mana after every event up to and including s.
        let sample = |out: &mut RunOut, next_sample: &mut f64, until: f64, mana: f64| {
            while *next_sample < until {
                out.mana.push(ManaPoint {
                    time: *next_sample,
                    mana,
                });
                *next_sample += MANA_SAMPLE_SECONDS;
            }
        };

        // Precast: the first cast-time ability in the rotation, timed so that
        // `precast_percent` of it is cast before damage may start: the pull, or
        // the end of a no-damage opening (Onyxia's first seconds). Until it lands
        // the rotation waits. Its cooldown runs from the real start; the cost is
        // paid when it lands, as for any cast.
        if self.fight.precast_percent > 0.0 {
            let first = (0..n).find(|&i| {
                let a = &self.abilities[i].1;
                a.cast_time > 0.0
                    && !a.autocast
                    && a.weapon_proc.is_none()
                    && !a.passive
                    && mana + EPS >= self.mana_now(i, &out, 0.0, &buff_until, &extra)
                    && energy + EPS >= a.energy_cost
                    && self.targets_allow(i, 0.0)
            });
            if let Some(i) = first {
                let a = &self.abilities[i].1;
                let early = a.cast_time * self.fight.precast_percent / 100.0;
                let open = pull;
                casting = Some((open + a.cast_time - early, i));
                cast_adds = self.fight.extra_targets(0.0);
                for j in 0..n {
                    let b = &self.abilities[j].1;
                    if j == i
                        || (a.cooldown_group.is_some() && b.cooldown_group == a.cooldown_group)
                    {
                        cd_ready[j] = open + a.cooldown - early;
                    }
                }
                out.tally[i + 1].casts += 1.0;
                log(
                    &mut out,
                    (open - early).max(0.0),
                    i + 1,
                    "cast start (precast)",
                    0.0,
                );
            }
        }

        // When the ability the rotation picks first became usable (reaction time).
        let mut ready_since: Option<f64> = None;
        let reaction = self.fight.reaction_seconds;
        // The boss's attacks on the character (Enrage, Revenge), and the dodges and
        // main-hand hits already looked at for the Overpower windows.
        let mut next_attack = match self.fight.boss_attacks {
            Some(b) if b.interval_seconds > 0.0 => pull + b.interval_seconds,
            _ => f64::INFINITY,
        };
        let (mut seen_dodged, mut seen_mh) = (0, 0);
        loop {
            self.aim(t, &mut out);
            if record {
                sample(&mut out, &mut next_sample, t - EPS, mana);
            }
            let stacks = if out.vengeance.1 > t + EPS {
                out.vengeance.0
            } else {
                0
            };
            // The boss attacks: an avoided attack opens Revenge, a landed one may start Enrage.
            if let Some(b) = self.fight.boss_attacks {
                while next_attack <= t + EPS {
                    if rng.unit() * 100.0 < b.avoided_percent {
                        out.window_open[1] = next_attack;
                    } else {
                        for &(percent, seconds, chance) in &self.damage_when_hit {
                            if rng.unit() * 100.0 < chance {
                                out.enrage = (next_attack + seconds, percent);
                            }
                        }
                    }
                    next_attack += b.interval_seconds;
                }
            }
            let enrage = if out.enrage.0 > t + EPS {
                1.0 + out.enrage.1 / 100.0
            } else {
                1.0
            };
            self.buff_damage.set(
                (0..n)
                    .filter(|&i| buff_until[i] > t + EPS)
                    .filter_map(|i| self.abilities[i].1.buff.as_ref())
                    .filter(|b| b.school.is_none())
                    .map(|b| 1.0 + b.damage_percent / 100.0)
                    .product::<f64>()
                    * (1.0 + self.vengeance.map_or(0.0, |(p, _, _)| p) * stacks as f64 / 100.0)
                    * enrage,
            );
            self.physical_buff.set(
                (0..n)
                    .filter(|&i| buff_until[i] > t + EPS)
                    .filter_map(|i| self.abilities[i].1.buff.as_ref())
                    .map(|b| 1.0 + b.physical_damage_percent / 100.0)
                    .product(),
            );
            self.spell_bonus.set(if out.holy_taken.0 > t + EPS {
                out.holy_taken.1
            } else {
                0.0
            });
            self.ground_factor.set(if out.ground_until > t + EPS {
                1.0 + self.ground_percent / 100.0
            } else {
                1.0
            });
            let rap = self.stats.attack_power
                + (0..n)
                    .filter(|&i| buff_until[i] > t + EPS)
                    .filter_map(|i| self.abilities[i].1.buff.as_ref())
                    .map(|b| b.rap_bonus)
                    .sum::<f64>()
                + (0..self.procs.len())
                    .filter(|&k| out.proc_until[k] > t + EPS)
                    .map(|k| self.proc_attack_power[k])
                    .sum::<f64>()
                + (0..self.uses.len())
                    .filter(|&u| self.use_active(u, t - pull))
                    .map(|u| self.use_attack_power[u])
                    .sum::<f64>();
            self.use_crit_now.set(
                (0..self.uses.len())
                    .filter(|&u| self.use_active(u, t - pull))
                    .map(|u| self.use_crit[u])
                    .sum(),
            );
            self.melee_crit_now.set(
                self.triggered
                    .iter()
                    .zip(&trigger_until)
                    .filter(|(e, until)| {
                        e.kind == EffectKind::CritPercent
                            && e.applies_to.is_none()
                            && **until > t + EPS
                    })
                    .map(|(e, _)| e.amount)
                    .sum(),
            );
            let haste: f64 = (0..n)
                .filter(|&i| buff_until[i] > t + EPS)
                .filter_map(|i| self.abilities[i].1.buff.as_ref())
                .map(|b| 1.0 + b.haste_percent / 100.0)
                .chain(
                    (0..self.procs.len())
                        .filter(|&k| out.proc_until[k] > t + EPS)
                        .map(|k| 1.0 + self.procs[k].haste_percent / 100.0),
                )
                .chain(
                    (0..self.uses.len())
                        .filter(|&u| self.use_active(u, t - pull))
                        .map(|u| 1.0 + self.uses[u].haste_percent / 100.0),
                )
                .chain(std::iter::once(self.fight.haste_at(t)))
                .product();
            let interval = self.stats.attack_interval / haste;
            out.cleaving = (0..n).any(|i| {
                buff_until[i] > t + EPS
                    && self.abilities[i].1.buff.as_ref().is_some_and(|b| b.cleave)
            });

            // Finish a cast.
            if let Some((cast_end, i)) = casting {
                if self.abilities[i].1.channel {
                    // A channel did its work when it started; the caster is free at its end.
                    if cast_end <= t + EPS {
                        casting = None;
                    }
                } else if cast_end <= t + EPS && !self.reachable(i, t) {
                    // The target left reach (took off, feared, despawned): the cast
                    // fails, costs nothing and leaves the cooldown ready.
                    casting = None;
                    out.tally[i + 1].casts -= 1.0;
                    let group = self.abilities[i].1.cooldown_group.as_ref();
                    for j in 0..n {
                        if j == i
                            || (group.is_some()
                                && self.abilities[j].1.cooldown_group.as_ref() == group)
                        {
                            cd_ready[j] = cd_ready[j].min(t);
                        }
                    }
                    log(&mut out, t, i + 1, "cast failed", 0.0);
                } else if cast_end <= t + EPS {
                    casting = None;
                    // Mana is taken when the cast finishes (checked when it starts),
                    // which is also when the five-second rule starts.
                    let cost = self.mana_now(i, &out, t, &buff_until, &extra);
                    self.spend_free(i, &mut extra);
                    out.clearcast = out.clearcast && !self.abilities[i].1.uses_clearcast();
                    mana -= cost;
                    if cost > 0.0 {
                        last_mana_use = t;
                    }
                    energy -= self.abilities[i].1.energy_cost;
                    let dealt = self.resolve(
                        i,
                        t,
                        rap,
                        &mut rng,
                        &mut out,
                        &mut dots,
                        &mut buff_until,
                        &mut trigger_until,
                        &mut combo,
                        &mut extra,
                        cast_adds,
                        &log,
                    );
                    out.add(t, dealt);
                    energy = (energy + extra.energy_gain + out.energy_gain).min(self.energy_max);
                    extra.energy_gain = 0.0;
                    out.energy_gain = 0.0;
                    mana = (mana + extra.mana_gain).min(self.stats.mana);
                    extra.mana_gain = 0.0;
                    // Eclipse: a finished cast stores charges for the next casts.
                    let (grant, most, secs) = self.charges_grant[i];
                    if grant > 0 {
                        let held = if extra.charges.1 > t + EPS {
                            extra.charges.0
                        } else {
                            0
                        };
                        extra.charges = ((held + grant).min(most), t + secs);
                    }
                    if self.abilities[i].1.resets_auto_shot {
                        next_auto = t + interval;
                    }
                }
            }

            // The pet attacks while everything can be hit, on its own clock.
            if let Some(p) = &self.pet {
                if self.fight.access(t) != Access::All {
                    next_pet = next_pet.max(self.fight.first_time_with(t, |a| a == Access::All));
                }
                if next_pet <= t + EPS && self.fight.access(t) == Access::All {
                    let wrath: f64 = (0..n)
                        .filter(|&i| buff_until[i] > t + EPS)
                        .filter_map(|i| self.abilities[i].1.buff.as_ref())
                        .map(|b| b.pet_damage_percent)
                        .sum();
                    // Autocast: the first ability in order that is ready and affordable, at the
                    // pet's attack time, besides its white attack.
                    let mut crit = false;
                    if !p.abilities.is_empty() {
                        pet_focus =
                            (pet_focus + p.focus_regen * (t - pet_focus_at)).min(p.focus_max);
                        pet_focus_at = t;
                        if let Some(k) = (0..p.abilities.len()).find(|&k| {
                            pet_ready[k] <= t + EPS && pet_focus + EPS >= p.abilities[k].focus
                        }) {
                            pet_focus -= p.abilities[k].focus;
                            pet_ready[k] = t + p.abilities[k].cooldown;
                            crit |= self.pet_ability(p, k, t, wrath, &mut rng, &mut out, &log);
                        }
                    }
                    crit |= self.pet_swing(p, t, rap, wrath, &mut rng, &mut out, &log);
                    if let (true, Some((chance, _, seconds))) = (crit, p.frenzy)
                        && rng.unit() < chance
                    {
                        frenzy_until = t + seconds;
                    }
                    let speed = match p.frenzy {
                        Some((_, haste, _)) if frenzy_until > t + EPS => 1.0 + haste / 100.0,
                        _ => 1.0,
                    };
                    next_pet = t + p.swing_seconds / speed;
                }
            }

            // The auto attack fires during casts unless the cast blocks it.
            let blocked = casting.is_some_and(|(_, i)| self.abilities[i].1.blocks_auto_shot)
                || t < weave_back - EPS;
            // A cast that blocks the auto attack (Lightning Bolt) holds melee swings until it ends.
            let cast_blocks = casting.is_some_and(|(_, i)| self.abilities[i].1.blocks_auto_shot);
            // The melee swing of a weaving trip, when the hunter is in melee range.
            if let (Some(w), Some(at)) = (&self.weave, weave_swing)
                && at <= t + EPS
            {
                weave_swing = None;
                // A melee ability replaces the white swing: the first in the rotation that
                // is ready, affordable and (Mongoose Bite) enabled.
                let ability = (0..n).find(|&i| {
                    let a = &self.abilities[i].1;
                    a.weave
                        && cd_ready[i] <= t + EPS
                        && mana + EPS >= self.mana_cost(i, t, &buff_until, &extra)
                        && !(a.needs_enable
                            && extra
                                .enabled_until
                                .get(i)
                                .is_none_or(|&until| until <= t + EPS))
                });
                let landed = match ability {
                    Some(i) => {
                        let a = &self.abilities[i].1;
                        mana -= self.mana_cost(i, t, &buff_until, &extra);
                        last_mana_use = t;
                        cd_ready[i] = t + a.cooldown;
                        if let Some(g) = &a.cooldown_group {
                            for j in 0..n {
                                if self.abilities[j].1.cooldown_group.as_ref() == Some(g) {
                                    cd_ready[j] = t + a.cooldown;
                                }
                            }
                        }
                        if a.needs_enable {
                            extra.enabled_until[i] = f64::NEG_INFINITY;
                        }
                        if a.weave_speed_percent > 0.0 {
                            weave_back = t + w.back_with(a.weave_speed_percent);
                        }
                        self.weave_ability(i, w, t, &mut rng, &mut out, &mut dots, &log)
                    }
                    None => self.weave_swing(w, t, &mut rng, &mut out, &log),
                };
                if landed {
                    self.expose_prey(t, &mut rng, &mut extra, &buff_until);
                }
                next_melee = t + w.weapon.speed;
                // A melee swing resets the ranged swing timer (fh-wiki: Melee Weaving).
                next_auto = (t + interval).max(weave_back);
            }
            let access = self.fight.access(t);
            // Out of reach, the attack timers wait for the next time they may attack.
            let ranged_auto = self.stats.melee.is_none();
            let may_attack = |a: Access| a == Access::All || (ranged_auto && a == Access::Ranged);
            if !may_attack(access) {
                let resume = self.fight.first_time_with(t, may_attack);
                next_auto = next_auto.max(resume);
                next_off = next_off.max(resume);
            }
            if let Some(sh) = &self.shoot
                && access == Access::Ranged
                && next_shot <= t + EPS
            {
                self.shoot(sh, t, rap, &mut rng, &mut out, &trigger_until, &log);
                next_shot = t + sh.weapon.speed;
            }
            if self.stats.melee.is_some() {
                // A cast that holds the swing back (Slam) delays it until the cast ends.
                let swing_held = casting.is_some_and(|(_, i)| self.abilities[i].1.blocks_auto_shot);
                if next_auto <= t + EPS && !defer_swings && !swing_held {
                    // A queued Heroic Strike takes the swing if there is rage for it.
                    let strike = queued
                        .take()
                        .filter(|&i| rage + EPS >= self.abilities[i].1.rage_cost);
                    if let Some(i) = strike {
                        out.tally[i + 1].casts += 1.0;
                        let missed = out.tally[i + 1].misses + out.tally[i + 1].dodges;
                        let dealt = self.resolve(
                            i,
                            t,
                            rap,
                            &mut rng,
                            &mut out,
                            &mut dots,
                            &mut buff_until,
                            &mut trigger_until,
                            &mut combo,
                            &mut extra,
                            self.fight.extra_targets(t),
                            &log,
                        );
                        out.add(t, dealt);
                        // Rage is spent only when the swing connects; it gives none itself
                        // (rage comes from white damage only, assumed), only Unbridled Wrath's chance.
                        if out.tally[i + 1].misses + out.tally[i + 1].dodges == missed {
                            rage -= self.abilities[i].1.rage_cost;
                            // Unbridled Wrath triggers on a landed Heroic Strike (combat log: 63%).
                            out.rage_gain += self.rage_on_hit_chance(&mut rng);
                        }
                    } else {
                        self.swing(
                            false,
                            t,
                            rap,
                            &mut rng,
                            &mut out,
                            &trigger_until,
                            &log,
                            true,
                        );
                    }
                    next_auto = t + interval / self.flurry_factor(&mut out);
                    ooc = false;
                    stealthed = false;
                }
                if dual_wield && next_off <= t + EPS && !defer_swings && !cast_blocks {
                    self.swing(true, t, rap, &mut rng, &mut out, &trigger_until, &log, true);
                    let off_interval = self
                        .stats
                        .melee
                        .as_ref()
                        .map_or(0.0, |m| m.off_hand_interval);
                    next_off = t + off_interval / haste / self.flurry_factor(&mut out);
                }
                energy = (energy + out.energy_gain).min(self.energy_max);
                out.energy_gain = 0.0;
                rage = (rage + out.rage_gain).min(self.rage_max);
                out.rage_gain = 0.0;
            } else if !blocked && next_auto <= t + EPS {
                let o = self.roll(&mut rng, true);
                let debuff = out.debuff_armor(t);
                let tl = &mut out.tally[0];
                tl.casts += 1.0;
                let dmg = match o {
                    Outcome::Miss | Outcome::Dodge | Outcome::Glance => {
                        tl.misses += 1.0;
                        0.0
                    }
                    Outcome::Hit | Outcome::Crit => {
                        let crit = if o == Outcome::Crit {
                            tl.crits += 1.0;
                            self.crit_mult[0]
                        } else {
                            tl.hits += 1.0;
                            1.0
                        };
                        self.weapon_hit(&mut rng, rap, false)
                            * self.damage_mult[0]
                            * self.hand_armor(false, t, debuff)
                            * crit
                            * self.damage_factor(t)
                    }
                };
                out.tally[0].credit(dmg, out.on_add);
                out.add(t, dmg);
                log(&mut out, t, 0, outcome_name(o), dmg);
                if dmg > 0.0 {
                    self.expose_prey(t, &mut rng, &mut extra, &buff_until);
                    self.auto_shot_procs(t, &mut rng, &mut out, &log);
                    // Auto Shot triggers the ranged weapon's procs.
                    self.hit_procs(
                        false,
                        t,
                        rap,
                        &mut rng,
                        &mut out,
                        &trigger_until,
                        &log,
                        false,
                        true,
                        true,
                        true,
                    );
                }
                next_auto = t + interval;
                // Weave when the swing will be ready on arrival: not during a cast,
                // and only when everything can be hit.
                if let Some(w) = &self.weave
                    && casting.is_none()
                    && access == Access::All
                    && weave_swing.is_none()
                    && next_melee <= t + w.out_seconds + EPS
                {
                    weave_swing = Some(t + w.out_seconds);
                    weave_back = t + w.out_seconds + w.back_seconds;
                }
            }

            // Damage over time and a mark on an add end with the add.
            if !self.fight.add_up(t) {
                dots[n..].iter_mut().for_each(|d| *d = None);
                let p = self.procs.len();
                out.proc_dots[p..].iter_mut().for_each(|d| *d = None);
                out.poison_dots[1] = None;
                out.bleeds[1] = None;
                // The mark on an add ends unpaid (the owner's rule: a wasted cast, so the
                // rotation search counts it as one); the log shows what was lost.
                if out.mark.as_ref().is_some_and(|m| m.on_add) {
                    let m = out.mark.take().expect("checked above");
                    log(&mut out, t, m.source + 1, "marked target died", m.stored);
                }
            }

            // Damage over time ticks.
            for k in 0..2 * n {
                let i = k % n;
                let spell_mult = if dots[k]
                    .as_ref()
                    .is_some_and(|d| d.spell && d.next_tick <= t + EPS)
                {
                    self.spell_multiplier(i, t, &extra, &dots, &buff_until)
                        * self.taken_factor(i, t, &trigger_until)
                        * self.per_dot_factor(i, &dots, t)
                } else {
                    1.0
                };
                if let Some(d) = &mut dots[k] {
                    if d.next_tick <= t + EPS {
                        let mut dmg = (d.tick_damage + d.sp_per_tick + d.rap_per_tick * rap)
                            * d.stacks as f64
                            * d.scale
                            * d.modifier
                            * spell_mult
                            * self.damage_factor(t);
                        if d.bleed && extra.bleed_until > t + EPS {
                            dmg *= 1.0 + extra.bleed_percent / 100.0;
                        }
                        if d.can_crit
                            && rng.unit() * 100.0
                                < (self.st_for(d.on_add, t).crit_percent
                                    + self.use_crit_now.get()
                                    + if d.spell {
                                        self.crit_bonus[i]
                                    } else if self.abilities[i].1.melee_spell {
                                        self.spell_crit_bonus
                                    } else {
                                        0.0
                                    })
                        {
                            dmg *= self.dot_crit_mult[i + 1];
                            out.tally[i + 1].crits += 1.0;
                        }
                        let on_add = d.on_add;
                        d.scale *= d.growth;
                        d.ticks_left -= 1;
                        d.next_tick += d.interval;
                        if d.ticks_left == 0 {
                            dots[k] = None;
                        }
                        out.tally[i + 1].credit(dmg, on_add);
                        out.tally[i + 1].ticks += 1.0;
                        out.add_dot(t, dmg, on_add);
                        log(&mut out, t, i + 1, "tick", dmg);
                        self.maybe_trance(i, &mut rng, &mut extra);
                    }
                }
            }

            // A summoned demon's spells cast themselves, back to back.
            for i in 0..n {
                let a = &self.abilities[i].1;
                if a.autocast && pet_next[i] <= t + EPS && t + EPS >= pull && self.reachable(i, t) {
                    out.tally[i + 1].casts += 1.0;
                    let dealt = self.resolve(
                        i,
                        t,
                        rap,
                        &mut rng,
                        &mut out,
                        &mut dots,
                        &mut buff_until,
                        &mut trigger_until,
                        &mut combo,
                        &mut extra,
                        self.fight.extra_targets(t),
                        &log,
                    );
                    out.add(t, dealt);
                    pet_next[i] = t + a.cast_time.max(a.cooldown).max(EPS);
                }
            }

            // Damage over time from procs: magic or bleeding, never a crit.
            let row0 = n + 1;
            for s in 0..2 * self.procs.len() {
                let k = s % self.procs.len();
                if let Some(d) = out.proc_dots[s].as_mut().filter(|d| d.next_tick <= t + EPS) {
                    let dmg = d.tick_damage * self.damage_factor(t);
                    let on_add = d.on_add;
                    d.ticks_left -= 1;
                    d.next_tick += d.interval;
                    if d.ticks_left == 0 {
                        out.proc_dots[s] = None;
                    }
                    out.tally[row0 + k].credit(dmg, on_add);
                    out.tally[row0 + k].ticks += 1.0;
                    out.add_dot(t, dmg, on_add);
                    log(&mut out, t, row0 + k, "tick", dmg);
                }
            }

            // The stacking poison ticks on its rhythm, and once more when it expires.
            for s in 0..2 {
                let Some(d) = out.poison_dots[s]
                    .as_mut()
                    .filter(|d| d.next_tick <= t + EPS)
                else {
                    continue;
                };
                let i = d.source;
                let on_add = d.on_add;
                let p = self.abilities[i].1.weapon_proc.as_ref().expect("a poison");
                let sd = p.stack_dot.as_ref().expect("a stacking poison");
                // Temporary poison damage bonuses (Venom) running at the tick.
                let venom: f64 = self
                    .triggered
                    .iter()
                    .zip(&trigger_until)
                    .filter(|(e, until)| {
                        e.kind == EffectKind::PoisonDamagePercent && **until > t + EPS
                    })
                    .map(|(e, _)| e.amount)
                    .sum();
                let per_stack = sd.total_damage / (sd.duration / sd.tick_interval).round().max(1.0)
                    + sd.ap_per_tick * rap;
                let mut dmg = per_stack
                    * d.stacks as f64
                    * self.damage_mult[i + 1]
                    * (1.0 + (self.poison_damage_bonus + venom) / 100.0)
                    * self.damage_factor(t);
                let crit = rng.unit() * 100.0
                    < (self.st_for(on_add, t).crit_percent + self.use_crit_now.get());
                if crit {
                    dmg *= p.crit_multiplier;
                }
                if d.next_tick >= d.until - EPS {
                    out.poison_dots[s] = None;
                } else {
                    d.next_tick = (d.next_tick + sd.tick_interval).min(d.until);
                }
                let tl = &mut out.tally[i + 1];
                tl.ticks += 1.0;
                if crit {
                    tl.crits += 1.0;
                }
                tl.credit(dmg, on_add);
                out.add_dot(t, dmg, on_add);
                log(&mut out, t, i + 1, "tick", dmg);
            }

            // Deep Wounds: the bleed a crit started, never a crit itself, ignoring armor.
            for s in 0..2 {
                let Some(d) = out.bleeds[s].as_mut().filter(|d| d.next_tick <= t + EPS) else {
                    continue;
                };
                let dmg = d.tick_damage * self.damage_mult[0] * self.damage_factor(t);
                let on_add = d.on_add;
                d.ticks_left -= 1;
                d.next_tick += d.interval;
                if d.ticks_left == 0 {
                    out.bleeds[s] = None;
                }
                let row = n + 1 + self.procs.len() + self.shoot.is_some() as usize;
                out.tally[row].credit(dmg, on_add);
                out.tally[row].ticks += 1.0;
                out.add_dot(t, dmg, on_add);
                log(&mut out, t, row, "tick", dmg);
            }

            // A mark pays out the damage it stored, up to its cap.
            if out.mark.as_ref().is_some_and(|m| m.until <= t + EPS) {
                let m = out.mark.take().expect("checked above");
                // The stored damage already carries the gear's damage bonus (an Undead Slayer
                // set), so the mark's rate and its payout take it out of the mark's multiplier.
                let dmg =
                    m.stored.min(m.cap) * self.damage_mult[m.source + 1] / self.gear_damage_factor;
                let tl = &mut out.tally[m.source + 1];
                tl.hits += 1.0;
                tl.credit(dmg, m.on_add);
                out.add_to(t, dmg, m.on_add);
                log(&mut out, t, m.source + 1, "payout", dmg);
            }

            // Mana regeneration.
            if next_mana_tick <= t + EPS {
                // A running temporary effect counts fully; one a kill starts counts by its
                // chance (an expected value, not a roll).
                let weight = |e: &crate::talents::TriggeredEffect, until: f64| {
                    if e.trigger.on == crate::talents::TriggerEvent::Kill {
                        let on = self
                            .kills
                            .iter()
                            .chain(out.kills.iter())
                            .any(|&k| k <= t + EPS && t < k + e.trigger.seconds - EPS);
                        if on { e.chance } else { 0.0 }
                    } else if until > t + EPS {
                        1.0
                    } else {
                        0.0
                    }
                };
                let spirit_more: f64 = self
                    .triggered
                    .iter()
                    .zip(&trigger_until)
                    .filter(|(e, _)| e.kind == EffectKind::SpiritPercent)
                    .map(|(e, u)| e.amount * weight(e, *u))
                    .sum();
                let share = if t < last_mana_use + self.five_second_rule - EPS {
                    let active: f64 = self
                        .triggered
                        .iter()
                        .zip(&trigger_until)
                        .filter(|(e, _)| e.kind == EffectKind::RegenWhileCastingPercent)
                        .map(|(e, u)| e.amount * weight(e, *u))
                        .sum();
                    let buffed: f64 = (0..n)
                        .filter(|&i| buff_until[i] > t + EPS)
                        .filter_map(|i| self.abilities[i].1.buff.as_ref())
                        .map(|b| b.regen_while_casting_percent)
                        .sum();
                    (self.regen_while_casting_percent + active + buffed).min(self.regen_cap_percent)
                        / 100.0
                } else {
                    1.0
                };
                // A regeneration window multiplies spirit regeneration only, as Innervate (cmangos).
                let spirit_tick = self.spirit_tick + self.spirit_part * spirit_more / 100.0;
                mana = (mana + self.mp5_tick + spirit_tick * share * self.fight.mana_regen_at(t))
                    .min(self.stats.mana);
                next_mana_tick += self.mana_tick;
            }

            // Rage a talent generates at a steady pace while in combat (Anger Management).
            for (k, &(amount, secs)) in self.rage_per_interval.iter().enumerate() {
                if next_rage[k] <= t + EPS {
                    rage = (rage + amount).min(self.rage_max);
                    next_rage[k] += secs;
                }
            }

            // Energy regeneration: a fixed gain every tick, no five-second rule.
            if next_energy_tick <= t + EPS {
                let regen = 1.0
                    + (0..n)
                        .filter(|&i| buff_until[i] > t + EPS)
                        .filter_map(|i| self.abilities[i].1.buff.as_ref())
                        .map(|b| b.energy_regen_percent)
                        .sum::<f64>()
                        / 100.0;
                energy = (energy + self.energy_per_tick * regen).min(self.energy_max);
                next_energy_tick += self.energy_tick;
            }

            // A dodge opens the Overpower window; Bloodthrill opens it on main-hand hits
            // against a target that carries its damage over time (Rend).
            if out.dodged > seen_dodged {
                out.window_open[0] = t;
            }
            seen_dodged = out.dodged;
            for _ in seen_mh..out.mh_landed {
                for &(at, chance, dot) in &self.window_chances {
                    let carries = dot.is_none_or(|d| dots[self.dot_slot(d, t)].is_some());
                    if carries && rng.unit() * 100.0 < chance {
                        let avoided = self.abilities[at].1.window.as_deref() == Some("avoided");
                        out.window_open[usize::from(avoided)] = t;
                    }
                }
            }
            seen_mh = out.mh_landed;

            // Rotation: first usable ability in priority order.
            while casting.is_none() && t >= weave_back - EPS {
                // A landed Ghostly Strike lets its named abilities skip the stealth requirement.
                let stealth_free = |i: usize, t: f64| {
                    extra.stealth_free.is_some_and(|(src, until)| {
                        until > t + EPS
                            && self.abilities[src]
                                .1
                                .ignores_stealth_for
                                .as_ref()
                                .is_some_and(|w| w.abilities.contains(&self.abilities[i].0))
                    })
                };
                let pick = (0..n).find(|&i| {
                    let a = &self.abilities[i].1;
                    cd_ready[i] <= t + EPS
                        && mana + EPS >= self.mana_now(i, &out, t, &buff_until, &extra)
                        && (if self.dance[i] {
                            rage.min(self.rage_retained)
                        } else {
                            rage
                        }) + EPS
                            >= a.rage_cost
                        && !(a.opener_only && t > pull + EPS)
                        && !(a.requires_shield && !self.shield)
                        && a.window.as_deref().is_none_or(|w| {
                            out.window_open[usize::from(w == "avoided")] + a.window_seconds + EPS
                                >= t
                        })
                        && t + EPS >= self.usable_from[i]
                        && !(a.next_swing && queued.is_some())
                        && !a.passive
                        && !a.weave
                        && !(a.crit_streak.is_some() && extra.streak.is_some())
                        && !(a.instant_next && extra.pom)
                        && energy + EPS
                            >= self.energy_cost(
                                i,
                                ooc && energy + EPS >= self.energy_max,
                                extra.finisher_discount,
                            )
                        && a.weapon_proc.is_none()
                        && !a.autocast
                        && a.dot_group.as_ref().is_none_or(|g| {
                            !(0..n).any(|j| {
                                j != i
                                    && self.abilities[j].1.dot_group.as_ref() == Some(g)
                                    && dots[self.dot_slot(j, t)].is_some()
                            })
                        })
                        && a.requires_dot_group.as_ref().is_none_or(|g| {
                            (0..n).any(|j| {
                                self.abilities[j].1.dot_group.as_ref() == Some(g)
                                    && dots[self.dot_slot(j, t)].is_some()
                            })
                        })
                        && !a.requires_dot.as_ref().is_some_and(|r| {
                            !self
                                .abilities
                                .iter()
                                .position(|(n, _)| n == r)
                                .is_some_and(|j| dots[self.dot_slot(j, t)].is_some())
                        })
                        && !(a.amplify.is_some()
                            && extra.amplify.is_some_and(|(_, until)| until > t + EPS))
                        && !(a.requires_stealth && !stealthed && !stealth_free(i, t))
                        // Stealthed at the pull with an opener in the rotation: it opens the
                        // fight, whatever its place; nothing that would break stealth goes first.
                        && !(defer_swings && stealthed && !a.requires_stealth && !a.keeps_stealth)
                        // A potion or rune waits until its whole amount fits.
                        && !(a.mana_gain > 0.0 && mana + a.mana_gain > self.stats.mana + EPS)
                        && !(a.requires_dagger && !dagger)
                        // Both weapons (Mutilate): an off hand, a dagger too when daggers are needed.
                        && !(a.both_hands
                            && !off_weapon.is_some_and(|w| w.dagger || !a.requires_dagger))
                        // Stealth again (Vanish) only out of stealth.
                        && !(a.enters_stealth && stealthed)
                        // Preparation waits until another ability has at least a minute
                        // of its cooldown left (assumed; rotation conditions can narrow it).
                        && !(a.resets_cooldowns
                            && !(0..n).any(|j| {
                                j != i
                                    && match &a.reset_school {
                                        // A school's spells are worth a reset with a few seconds left.
                                        Some(s) => {
                                            self.abilities[j].1.in_school(s)
                                                && cd_ready[j] > t + COLD_SNAP_WAIT
                                        }
                                        None => cd_ready[j] > t + PREPARATION_WAIT,
                                    }
                            }))
                        && !((a.finisher || a.needs_combo_points) && combo < self.min_combo[i])
                        && energy <= self.max_energy_use[i] + EPS
                        && !(!a.next_crit_abilities.is_empty() && extra.sure_crit.is_some())
                        && self.targets_allow(i, t)
                        // A builder at the combo point cap would waste points: wait for the finisher.
                        && !(a.combo_points > 0 && self.has_finisher && combo >= self.combo_max)
                        && !(a.on_gcd && gcd_ready > t + EPS)
                        && self.gate_allows(i, t, energy, rage, mana, combo, &cd_ready, &buff_until, &dots, &extra)
                        && !((a.buff.is_some() || a.armor_debuff.is_some())
                            && buff_until[i] - self.gates[i].refresh_below > t + EPS)
                        // A spell with a hit of its own (Fireball) is recast over its damage over time.
                        && !(a.dot.is_some()
                            && !(a.school.is_some() && a.deals_direct_damage() && !a.waits_for_dot)
                            // A stacking bleed (Lacerate) is used again to add a stack.
                            && !a.dot.as_ref().is_some_and(|d| d.stacking)
                            && dots[self.dot_slot(i, t)].as_ref().is_some_and(|d| {
                                self.gates[i].refresh_below <= 0.0
                                    || self.dot_end(i, d) - self.gates[i].refresh_below > t + EPS
                            }))
                        // A vulnerability at its full stacks is not renewed until it runs low.
                        && !(a.vulnerability.as_ref().is_some_and(|v| {
                            !v.incidental
                                && extra.vulnerability.is_some_and(|(src, stacks, until)| {
                                src == i
                                    && stacks >= v.max_stacks
                                    && until - self.gates[i].refresh_below > t + EPS
                            })
                        }))
                        && self.reachable(i, t)
                });
                let Some(i) = pick else {
                    ready_since = None;
                    break;
                };
                // The press comes `reaction` seconds after something became usable.
                if reaction > 0.0 {
                    let since = *ready_since.get_or_insert(t);
                    if t + EPS < since + reaction {
                        break;
                    }
                    ready_since = None;
                }
                let a = &self.abilities[i].1;
                let (ct, instant_buff) = self.cast_time_now(i, t, &out, &buff_until);
                if let Some(j) = instant_buff {
                    let mut covered = out.buff_time[j];
                    out.refresh(self.fight, &mut covered, &mut buff_until[j], t, t);
                    out.buff_time[j] = covered;
                }
                let free_cd = (0..n).any(|j| {
                    buff_until[j] > t + EPS
                        && self.abilities[j]
                            .1
                            .buff
                            .as_ref()
                            .is_some_and(|b| b.no_cooldown_for.contains(&self.abilities[i].0))
                });
                if a.next_swing {
                    // Used on the next main-hand swing; rage is spent when it lands.
                    queued = Some(i);
                    continue;
                }
                if a.requires_stealth && !stealthed {
                    extra.stealth_free = None; // the window is used up by this cast
                }
                if let Some(w) = &a.window {
                    out.window_open[usize::from(w == "avoided")] = f64::NEG_INFINITY;
                }
                if self.dance[i] {
                    // Changing stance keeps only so much rage.
                    rage = rage.min(self.rage_retained);
                }
                if a.rage_damage > 0.0 {
                    // Execute turns the rage above its cost into damage and spends it all.
                    self.rage_bonus
                        .set((rage - a.rage_cost).max(0.0) * a.rage_damage);
                    rage = 0.0;
                } else {
                    rage -= a.rage_cost;
                }
                // A Shadow Trance makes the next Shadow Bolt instant; Decimation shortens casts.
                let trance_used =
                    extra.trance && self.trance_ability == Some(i) && a.cast_time > 0.0;
                if trance_used {
                    extra.trance = false;
                }
                let cast_time = if trance_used {
                    0.0
                } else if a.school.is_none() {
                    ct
                } else {
                    self.cast_time(i, t, &extra) * self.cast_factor(i, t, &trigger_until)
                };
                self.start_cast(i, t, &mut extra);
                if cast_time <= 0.0 {
                    let cost = self.mana_now(i, &out, t, &buff_until, &extra);
                    mana -= cost;
                    self.spend_free(i, &mut extra);
                    out.clearcast = out.clearcast && !a.uses_clearcast();
                    energy -= self.energy_cost(
                        i,
                        ooc && energy + EPS >= self.energy_max,
                        extra.finisher_discount,
                    );
                    if a.finisher {
                        extra.finisher_discount = 0.0;
                    }
                    if cost > 0.0 {
                        last_mana_use = t;
                    }
                }
                let cooldown = if free_cd { 0.0 } else { a.cooldown };
                cd_ready[i] = t + cooldown;
                if let Some(g) = &a.cooldown_group {
                    for j in 0..n {
                        if self.abilities[j].1.cooldown_group.as_ref() == Some(g) {
                            cd_ready[j] = t + cooldown;
                        }
                    }
                }
                // Gear and racial haste, and the fight window's raid haste, speed casts and the
                // global cooldown. Attack speed buffs of the class (Slice and Dice, Rapid Fire),
                // procs and on-use effects speed swings only: no source shows them on casts.
                // Floored so a -100% haste input cannot divide by zero.
                let spell_haste = (self.stats.haste * self.fight.haste_at(t)).max(0.1);
                // Nature's Grace speeds casts and shortens the global cooldown.
                let (grace, gcd_cut) = match self.grace {
                    Some((p, _)) if extra.grace_until > t + EPS => {
                        (1.0 + p / 100.0, 1.0 - p / 100.0)
                    }
                    _ => (1.0, 1.0),
                };
                if a.on_gcd {
                    gcd_ready = t + self.gcd_of[i] * gcd_cut / spell_haste;
                }
                out.tally[i + 1].casts += 1.0;
                if cast_time > 0.0 {
                    // Haste speeds casts (a boss buff on the raid included); channels, which
                    // take the `else` branch below, keep their length.
                    casting = Some((t + cast_time / (spell_haste * grace), i));
                    cast_adds = self.fight.extra_targets(t);
                    log(&mut out, t, i + 1, "cast start", 0.0);
                } else {
                    self.spare_energy.set(energy.max(0.0));
                    let dealt = self.resolve(
                        i,
                        t,
                        rap,
                        &mut rng,
                        &mut out,
                        &mut dots,
                        &mut buff_until,
                        &mut trigger_until,
                        &mut combo,
                        &mut extra,
                        self.fight.extra_targets(t),
                        &log,
                    );
                    out.add(t, dealt);
                    if a.channel {
                        // The caster is busy until the last tick (half as long after Missile Barrage).
                        let seconds = a.dot.as_ref().map_or(0.0, |d| d.duration)
                            * if extra.fast_channel { 0.5 } else { 1.0 };
                        extra.fast_channel = false;
                        casting = Some((t + seconds, i));
                        cast_adds = self.fight.extra_targets(t);
                    }
                    if extra.energy_spent {
                        energy = 0.0;
                        extra.energy_spent = false;
                    }
                    energy = (energy + extra.energy_gain + out.energy_gain).min(self.energy_max);
                    extra.energy_gain = 0.0;
                    out.energy_gain = 0.0;
                    mana = (mana + extra.mana_gain).min(self.stats.mana);
                    extra.mana_gain = 0.0;
                    rage = (rage + out.rage_gain).min(self.rage_max);
                    out.rage_gain = 0.0;
                    if self.dance[i] {
                        rage = rage.min(self.rage_retained);
                    }
                }
                if !a.keeps_stealth {
                    ooc = false;
                    stealthed = false;
                }
                if a.resets_cooldowns {
                    for (j, ready) in cd_ready.iter_mut().enumerate() {
                        if j != i
                            && a.reset_school
                                .as_ref()
                                .is_none_or(|s| self.abilities[j].1.in_school(s))
                        {
                            *ready = ready.min(t);
                        }
                    }
                }
                // Back in stealth mid-fight (Vanish): swings stop until an opener is used,
                // at most a global cooldown per ability that keeps stealth and one more.
                if a.enters_stealth {
                    stealthed = true;
                    defer_swings = true;
                    hold_until = t + hold_span;
                }
            }
            // The opener has had its chance once the target can be hit, unless an ability that
            // keeps stealth (Premeditation) was used first: swings then wait while it is still possible.
            let opener_possible = stealthed
                && (0..n).any(|i| {
                    let a = &self.abilities[i].1;
                    a.requires_stealth && (dagger || !a.requires_dagger) && self.targets_allow(i, t)
                });
            if defer_swings && t + EPS >= pull && (!opener_possible || t + EPS >= hold_until) {
                defer_swings = false;
                // Swings held past their time start now, not back in time.
                next_auto = next_auto.max(t);
                next_off = next_off.max(t);
            }

            // Advance to the next event.
            let mut next = f64::INFINITY;
            if let Some((e, _)) = casting {
                next = next.min(e);
            }
            // Auto Shot keeps its own clock unless the current cast blocks it.
            // A held-back swing waits for the opener, at most until `hold_until`.
            if defer_swings && hold_until > t + EPS {
                next = next.min(hold_until);
            }
            let held = |x: f64| {
                if defer_swings && x <= t + EPS {
                    f64::INFINITY
                } else {
                    x
                }
            };
            if !casting.is_some_and(|(_, i)| self.abilities[i].1.blocks_auto_shot) {
                next = next.min(held(next_auto));
            }
            if dual_wield && !(self.stats.melee.is_some() && cast_blocks) {
                next = next.min(held(next_off));
            }
            next = next.min(next_energy_tick).min(self.fight.next_edge(t));
            if self.shoot.is_some() && access == Access::Ranged {
                next = next.min(next_shot.max(t + EPS));
            }
            if self.pet.is_some() {
                next = next.min(next_pet.max(t + EPS));
            }
            if let Some(at) = weave_swing.filter(|&at| at > t + EPS) {
                next = next.min(at);
            }
            if weave_back > t + EPS {
                next = next.min(weave_back);
            }
            if let Some(m) = &out.mark {
                next = next.min(m.until);
            }
            for d in out.poison_dots.iter().flatten() {
                next = next.min(d.next_tick);
            }
            for d in out
                .proc_dots
                .iter()
                .flatten()
                .chain(out.bleeds.iter().flatten())
            {
                next = next.min(d.next_tick);
            }
            for &x in &next_rage {
                next = next.min(x);
            }
            next = next.min(next_attack);
            let later = |x: f64| if x > t + EPS { x } else { f64::INFINITY };
            next = next
                .min(later(gcd_ready))
                .min(later(pull))
                .min(next_mana_tick);
            // An on-use buff starts or ends: attack power and haste change.
            for u in 0..self.uses.len() {
                next = next.min(later(self.use_edge(u, t - pull) + pull));
            }
            if let Some(s) = ready_since {
                next = next.min(later(s + reaction));
            }
            for i in 0..n {
                if self.abilities[i].1.autocast {
                    next = next.min(later(pet_next[i]));
                }
                next = next
                    .min(later(cd_ready[i]))
                    .min(later(buff_until[i]))
                    .min(later(self.usable_from[i]));
                let rb = self.gates[i].refresh_below;
                if rb > 0.0 {
                    next = next.min(later(buff_until[i] - rb));
                }
                for d in [&dots[i], &dots[i + n]].into_iter().flatten() {
                    next = next.min(d.next_tick);
                    if rb > 0.0 {
                        next = next.min(later(self.dot_end(i, d) - rb));
                    }
                }
            }
            if let Some((src, _, until)) = extra.vulnerability {
                next = next.min(later(until - self.gates[src].refresh_below));
            }
            if next > end + EPS {
                if record {
                    sample(&mut out, &mut next_sample, end + EPS, mana);
                }
                break;
            }
            t = next;
        }
        out
    }
}
