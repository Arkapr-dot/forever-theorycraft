//! The melee attack table against a boss from behind, shared by melee classes.
//!
//! An auto attack rolls once: miss, dodge, glancing blow, crit or hit, in that
//! order. A special attack rolls miss and dodge, then crit on a landed hit
//! (cmangos `MeleeSpellHitResult`, then `RollSpellCritOutcome`). A boss cannot
//! parry or block an attack from behind.
//! Every number comes from the class data (`data/<class>/class.json`).

use crate::data::{ClassData, Usage};
use crate::stats::{Character, Stats, Weapon};
use serde::Serialize;

/// Melee table values that depend on the target and the weapons.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct MeleeStats {
    /// The off-hand weapon when dual wielding.
    pub off_hand: Option<Weapon>,
    /// Seconds between off-hand swings before temporary haste.
    pub off_hand_interval: f64,
    /// Share of normal damage the off hand deals (before talents), 0 to 1.
    pub off_hand_damage_multiplier: f64,
    /// Chance the boss dodges, in percent.
    pub dodge_percent: f64,
    /// Chance an auto attack glances, in percent.
    pub glance_percent: f64,
    /// A glancing blow deals a random share of normal damage between these (0 to 1).
    pub glance_low: f64,
    pub glance_high: f64,
    /// Miss chance of auto attacks after hit: special-attack miss plus the dual-wield penalty.
    pub auto_miss_percent: f64,
    /// Attack power scales with this weapon speed for abilities with `normalized_speed`.
    pub normalized_speed: f64,
}

/// Shares of one attack roll in percent; they add up to 100.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Outcomes {
    pub miss: f64,
    pub dodge: f64,
    pub glance: f64,
    pub crit: f64,
    pub hit: f64,
}

impl Stats {
    /// The attack table for auto attacks (`auto`) or special attacks. For auto
    /// attacks, later outcomes shrink first when the earlier ones leave less than 100%.
    pub fn outcomes(&self, auto: bool) -> Option<Outcomes> {
        self.outcomes_with_crit(auto, 0.0)
    }

    /// `outcomes` with `crit_bonus` percentage points of extra crit chance (a talent
    /// or a sure-crit cooldown for one ability).
    pub fn outcomes_with_crit(&self, auto: bool, crit_bonus: f64) -> Option<Outcomes> {
        let crit_percent = self.crit_percent + crit_bonus;
        let m = self.melee.as_ref()?;
        let mut left = 100.0_f64;
        let take = |left: &mut f64, chance: f64| {
            let share = chance.clamp(0.0, *left);
            *left -= share;
            share
        };
        let miss = take(
            &mut left,
            if auto {
                m.auto_miss_percent
            } else {
                self.miss_percent
            },
        );
        let dodge = take(&mut left, m.dodge_percent);
        let glance = take(&mut left, if auto { m.glance_percent } else { 0.0 });
        // Auto attacks roll everything once. A special attack rolls miss and dodge
        // first and crits only on an attack that landed.
        let crit_chance = if auto {
            crit_percent
        } else {
            left * crit_percent / 100.0
        };
        let crit = take(&mut left, crit_chance);
        Some(Outcomes {
            miss,
            dodge,
            glance,
            crit,
            hit: left,
        })
    }
}

/// Table values from skill, defense and hit; see `melee_table`.
pub struct MeleeTable {
    pub miss_percent: f64,
    pub auto_miss_percent: f64,
    pub hit_cap_percent: f64,
    pub dodge_percent: f64,
    pub glance_percent: f64,
    pub glance_low: f64,
    pub glance_high: f64,
}

/// Derives the melee table against the character's target. Defense is 5 per
/// target level and weapon skill closes the gap, as for the hunter's ranged
/// table; `hit_percent` is hit from gear, racials and talents.
pub fn melee_table(
    data: &ClassData,
    c: &Character,
    hit_percent: f64,
    dual_wield: bool,
    used: &mut Usage,
) -> Result<MeleeTable, String> {
    let mut v = |name: &str| data.value(used, name);
    let defense = (c.level + c.target_level_diff) as f64 * 5.0;
    let gap = defense - c.weapon_skill;

    let suppression_gap = v("hit_suppression_gap")?;
    let per_point = if gap <= suppression_gap {
        v("miss_per_skill_gap_near")?
    } else {
        v("miss_per_skill_gap_far")?
    };
    let base_miss = (v("base_miss_percent")? + gap * per_point).max(0.0);
    let suppression = ((gap - suppression_gap) * v("hit_suppression_per_skill")?).max(0.0);
    let hit_cap_percent = base_miss + suppression;
    let effective_hit = (hit_percent - suppression).max(0.0);
    let miss_percent = (base_miss - effective_hit).max(0.0);
    let dw_miss = if dual_wield {
        v("dual_wield_miss_percent")?
    } else {
        0.0
    };
    let auto_miss_percent = (base_miss + dw_miss - effective_hit).max(0.0);

    let dodge_per_skill = if gap > 0.0 {
        v("dodge_per_skill_gap")?
    } else {
        v("dodge_per_skill_surplus")?
    };
    let dodge_percent = (v("dodge_base_percent")? + gap * dodge_per_skill).max(0.0);

    // Only skill up to the level's cap counts for the glancing chance.
    let capped = c.weapon_skill.min(c.level as f64 * 5.0);
    let glance_percent = (v("glance_base_percent")?
        + (defense - capped) * v("glance_per_skill_gap")?)
    .clamp(0.0, 100.0);
    let (glance_low, glance_high) = if gap < 0.0 {
        (1.0, 1.0)
    } else {
        let high = (v("glance_high_base")? - v("glance_high_per_skill")? * gap)
            .clamp(v("glance_high_min")?, v("glance_high_max")?);
        let low = (v("glance_low_base")? - v("glance_low_per_skill")? * gap)
            .clamp(v("glance_low_min")?, v("glance_low_max")?.min(high));
        (low, high)
    };
    Ok(MeleeTable {
        miss_percent,
        auto_miss_percent,
        hit_cap_percent,
        dodge_percent,
        glance_percent,
        glance_low,
        glance_high,
    })
}
