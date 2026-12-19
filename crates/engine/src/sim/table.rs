//! Random rolls: the attack table, weapon damage rolls and the armor a hand hits through.

use super::*;

/// SplitMix64: small, fast and identical on every platform.
pub(super) struct Rng(pub(super) u64);

impl Rng {
    pub(super) fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// Uniform in [0, 1).
    pub(super) fn unit(&mut self) -> f64 {
        (self.next_u64() >> 11) as f64 / (1u64 << 53) as f64
    }
}

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Outcome {
    Miss,
    Hit,
    Crit,
    /// Melee only: the boss dodged.
    Dodge,
    /// Melee auto attacks only: a hit for reduced damage.
    Glance,
}

/// The attack connected (not a miss or a dodge).
pub(super) fn landed(o: Outcome) -> bool {
    !matches!(o, Outcome::Miss | Outcome::Dodge)
}

pub(super) fn outcome_name(o: Outcome) -> &'static str {
    match o {
        Outcome::Dodge => "dodge",
        Outcome::Glance => "glance",
        Outcome::Miss => "miss",
        Outcome::Hit => "hit",
        Outcome::Crit => "crit",
    }
}

impl<'a> Model<'a> {
    /// The stats the attack table uses: against the add attacked now, else the boss.
    pub(super) fn st(&self) -> &Stats {
        self.on_add
            .get()
            .map_or(&self.stats, |(i, _)| &self.add_stats[i].1)
    }

    /// The crit chance against the target attacked now, with on-use buffs running.
    pub(super) fn crit(&self) -> f64 {
        self.st().crit_percent + self.use_crit_now.get()
    }

    /// The stats against the target a damage over time is on (`on_add`) at `t`.
    pub(super) fn st_for(&self, on_add: bool, t: f64) -> &Stats {
        match self.fight.window(t).and_then(|w| w.add.as_ref()) {
            Some(a) if on_add => {
                let i = self
                    .add_stats
                    .iter()
                    .position(|(d, _)| *d == a.level_diff)
                    .expect("stats for every add level");
                &self.add_stats[i].1
            }
            _ => &self.stats,
        }
    }

    /// Points the character at time `t` at the add of the window (with `adds:
    /// focus`), or at the boss; damage is counted for that target.
    pub(super) fn aim(&self, t: f64, out: &mut RunOut) {
        let on = self.fight.add_at(t).map(|a| {
            let i = self
                .add_stats
                .iter()
                .position(|(d, _)| *d == a.level_diff)
                .expect("stats for every add level");
            (i, a.armor)
        });
        self.on_add.set(on);
        out.on_add = on.is_some();
        // A new run of an add with health starts with every add of it alive.
        let run = self.fight.add_run(t).filter(|(a, _)| a.health.is_some());
        match run {
            Some((a, end)) if out.add_hp.is_none_or(|h| h.run_end != end) => {
                let health = a.health.unwrap_or(f64::INFINITY);
                out.add_hp = Some(AddHp {
                    run_end: end,
                    health,
                    left: health,
                    spare: a.others,
                });
            }
            Some(_) => {}
            None => out.add_hp = None,
        }
    }

    /// A ranged attack: a hit roll, then a crit roll on a shot that landed (the
    /// Forever hunter wiki's two-roll system; cmangos). Drawn once: the part of
    /// the roll past the miss chance is scaled to the landed shots.
    pub(super) fn roll(&self, rng: &mut Rng, can_crit: bool) -> Outcome {
        let crit = if can_crit { self.crit() } else { 0.0 };
        self.roll_with_miss(rng, self.st().miss_percent, crit)
    }

    /// A spell (Judgement): the ranged table's miss, then spell crit, plus `crit_bonus`
    /// points; no dodge. Forever: Judgement "uses your ranged hit chance".
    pub(super) fn roll_holy(&self, rng: &mut Rng, can_crit: bool, crit_bonus: f64) -> Outcome {
        let crit = if can_crit {
            self.st().spell_crit_percent + crit_bonus
        } else {
            0.0
        };
        self.roll_with_miss(
            rng,
            (self.st().miss_percent - self.spell_hit).max(0.0),
            crit,
        )
    }

    /// `roll` with another miss and crit chance (Shoot: its ranged weapon skill,
    /// and no crit from a melee weapon stone).
    pub(super) fn roll_with_miss(&self, rng: &mut Rng, miss: f64, crit: f64) -> Outcome {
        let u = rng.unit() * 100.0;
        if u < miss {
            Outcome::Miss
        } else if crit > 0.0 && u < miss + (100.0 - miss) * crit / 100.0 {
            Outcome::Crit
        } else {
            Outcome::Hit
        }
    }

    /// Weapon roll, ammo and attack power for one weapon attack.
    pub(super) fn weapon_hit(&self, rng: &mut Rng, rap: f64, normalized: bool) -> f64 {
        let rap_speed = if normalized {
            self.rap_norm_speed
        } else {
            self.stats.weapon.speed
        };
        let w = &self.stats.weapon;
        w.min_damage
            + rng.unit() * (w.max_damage - w.min_damage)
            + if self.auto.uses_ammo {
                self.stats.ammo_dps * w.speed
            } else {
                0.0
            }
            + rap / self.rap_divisor * rap_speed
    }

    /// An attack that cannot miss or be dodged: a crit roll at the character's crit chance.
    pub(super) fn roll_sure(&self, rng: &mut Rng, can_crit: bool) -> Outcome {
        if can_crit && rng.unit() * 100.0 < self.crit() {
            Outcome::Crit
        } else {
            Outcome::Hit
        }
    }

    /// The melee attack table (see `crate::melee`), drawn once: miss, dodge,
    /// glancing blow (auto attacks), crit, else hit, with a special attack's crit
    /// counted on landed hits only. An attack that cannot crit hits instead.
    pub(super) fn roll_table(
        &self,
        rng: &mut Rng,
        auto: bool,
        off_hand: bool,
        can_crit: bool,
        crit_bonus: f64,
    ) -> Outcome {
        self.roll_table_dodging(rng, auto, off_hand, can_crit, crit_bonus, true)
    }

    /// `roll_table`; an attack that cannot be dodged skips the dodge share.
    pub(super) fn roll_table_dodging(
        &self,
        rng: &mut Rng,
        auto: bool,
        off_hand: bool,
        can_crit: bool,
        crit_bonus: f64,
        can_dodge: bool,
    ) -> Outcome {
        let Some(o) = self.st().outcomes_dodging(
            auto,
            off_hand,
            crit_bonus + self.use_crit_now.get() + self.melee_crit_now.get(),
            can_dodge,
        ) else {
            return Outcome::Hit;
        };
        let u = rng.unit() * 100.0;
        let mut edge = o.miss;
        if u < edge {
            return Outcome::Miss;
        }
        edge += o.dodge;
        if u < edge {
            return Outcome::Dodge;
        }
        edge += o.glance;
        if u < edge {
            return Outcome::Glance;
        }
        edge += o.crit;
        if can_crit && u < edge {
            Outcome::Crit
        } else {
            Outcome::Hit
        }
    }

    /// Armor multiplier for a hit at time `t` with the main hand or the off hand,
    /// with `debuff` armor taken off by the character's own debuff (Expose Armor):
    /// it replaces the raid debuffs of its group when it is larger.
    pub(super) fn hand_armor(&self, off_hand: bool, t: f64, debuff: f64) -> f64 {
        // An add has its own armor; the debuffs are on the boss.
        if let Some((_, armor)) = self.on_add.get() {
            return armor_factors(armor, self.armor_k, self.armor_ignore)[usize::from(off_hand)];
        }
        if debuff > 0.0 && self.armor_k > 0.0 {
            let base = self
                .fight
                .armor_ramp
                .iter()
                .find(|s| t < s.until_seconds - EPS)
                .map_or(self.fight.target_armor, |s| s.armor);
            let group: f64 = self
                .armor_group
                .iter()
                .filter(|(at, _)| *at < t + EPS)
                .map(|(_, a)| a)
                .sum();
            let armor = (base - (debuff - group).max(0.0)).max(0.0);
            return armor_factors(armor, self.armor_k, self.armor_ignore)[usize::from(off_hand)];
        }
        let m = self
            .armor_ramp
            .iter()
            .find(|(until, _)| t < *until - EPS)
            .map_or(&self.armor_mult, |(_, m)| m);
        m[usize::from(off_hand)]
    }
}

/// Damage multipliers of the main hand and the off hand against `armor`, with the
/// armor constant `k` and each hand's share of armor ignored.
pub(super) fn armor_factors(armor: f64, k: f64, ignore: [f64; 2]) -> [f64; 2] {
    ignore.map(|ignore_percent| {
        if armor > 0.0 {
            let armor = armor * (1.0 - ignore_percent / 100.0);
            1.0 - (armor / (armor + k)).clamp(0.0, 0.75)
        } else {
            1.0
        }
    })
}
