//! Whether an ability can be used now: energy cost, gates, reach and targets.

use super::*;

/// Per rotation entry: the conditions of `RotationCondition` beyond target count
/// and maximum energy, with ability ids turned into rotation indexes.
#[derive(Debug, Clone, Default)]
pub(super) struct Gate {
    pub(super) min_energy: f64,
    pub(super) min_rage: f64,
    pub(super) min_combo: u32,
    pub(super) max_combo: u32,
    pub(super) min_mana_percent: f64,
    pub(super) max_mana_percent: f64,
    pub(super) refresh_below: f64,
    pub(super) min_charges: u32,
    pub(super) buff_up: Option<usize>,
    pub(super) buff_down: Option<usize>,
    pub(super) ready: Option<usize>,
    pub(super) not_ready: Option<usize>,
    /// A spell state with the count it needs (`name` or `name:count`), and one that must not hold.
    pub(super) status: Option<(String, u32)>,
    pub(super) status_down: Option<(String, u32)>,
}

/// Reads `name` or `name:count` of a rotation condition's spell state.
pub(super) fn parse_status(entry: &str, text: &str) -> Result<(String, u32), String> {
    let (name, count) = text.split_once(':').unwrap_or((text, "1"));
    let known = [
        "clearcast",
        "missile_barrage",
        "presence_of_mind",
        "frozen",
        "winters_chill",
        "heating_up",
        "arcane_blast",
    ];
    if !known.contains(&name) {
        return Err(format!(
            "rotation condition of {entry}: unknown status {name}"
        ));
    }
    let count = count
        .parse::<u32>()
        .map_err(|_| format!("rotation condition of {entry}: bad status count in {text}"))?;
    Ok((name.to_string(), count))
}

impl<'a> Model<'a> {
    /// Energy ability `i` costs; `discounted` while the opener discount (Poised) applies,
    /// less `finisher_discount` for a finisher (Boot Knife).
    pub(super) fn energy_cost(&self, i: usize, discounted: bool, finisher_discount: f64) -> f64 {
        let a = &self.abilities[i].1;
        let mut cost = a.energy_cost;
        if discounted && cost > 0.0 {
            cost -= self.opener_discount;
        }
        if a.finisher {
            cost -= finisher_discount;
        }
        cost.max(0.0)
    }

    /// The rotation conditions of entry `i` that `targets_allow` and
    /// `max_energy_use` do not cover.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn gate_allows(
        &self,
        i: usize,
        t: f64,
        energy: f64,
        rage: f64,
        mana: f64,
        combo: u32,
        cd_ready: &[f64],
        buff_until: &[f64],
        dots: &[Option<DotState>],
        extra: &Extra,
    ) -> bool {
        let g = &self.gates[i];
        let up = |j: usize| buff_until[j] > t + EPS || dots[self.dot_slot(j, t)].is_some();
        let ready = |j: usize| cd_ready[j] <= t + EPS;
        energy + EPS >= g.min_energy
            && rage + EPS >= g.min_rage
            && combo >= g.min_combo
            && combo <= g.max_combo
            && (if extra.charges.1 > t + EPS {
                extra.charges.0
            } else {
                0
            }) >= g.min_charges
            && (g.min_mana_percent <= 0.0
                || mana + EPS >= self.stats.mana * g.min_mana_percent / 100.0)
            && (g.max_mana_percent.is_infinite()
                || mana <= self.stats.mana * g.max_mana_percent / 100.0 + EPS)
            && g.buff_up.is_none_or(up)
            && !g.buff_down.is_some_and(up)
            && g.ready.is_none_or(ready)
            && !g.not_ready.is_some_and(ready)
            && g.status
                .as_ref()
                .is_none_or(|(n, k)| extra.status(n, t) >= *k)
            && !g
                .status_down
                .as_ref()
                .is_some_and(|(n, k)| extra.status(n, t) >= *k)
    }

    /// Whether ability `i` can reach the target at `t`: nothing while it is out of
    /// reach (pull delay, landing, fear); only ranged abilities while just ranged
    /// attacks are possible.
    pub(super) fn reachable(&self, i: usize, t: f64) -> bool {
        match self.fight.access(t) {
            Access::All => true,
            Access::Ranged => self.ranged_ok[i],
            Access::None => false,
        }
    }

    pub(super) fn targets_allow(&self, i: usize, t: f64) -> bool {
        let n = 1 + self.fight.extra_targets(t);
        let (low, high) = self.target_limits[i];
        n >= low && n <= high
    }
}
