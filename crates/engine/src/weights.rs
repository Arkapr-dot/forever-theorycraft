//! Stat weights (M5): DPS gained per point of each stat.

use crate::data::HunterData;
use crate::sim::{Model, mean_sd};
use crate::stats::Character;
use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
pub struct StatWeight {
    pub stat: String,
    /// Size of the step used to measure the weight.
    pub step: f64,
    pub dps_per_point: f64,
    /// Half-width of the 95% confidence interval of `dps_per_point`.
    pub ci95: f64,
    /// Value of one point relative to one point of agility.
    pub relative_to_agility: f64,
}

#[derive(Debug, Clone, Serialize)]
pub struct WeightsResult {
    pub base_dps: f64,
    pub iterations: u32,
    pub weights: Vec<StatWeight>,
    pub placeholders: Vec<String>,
}

type Apply = fn(&mut Character, f64);

const STATS: [(&str, f64, Apply); 4] = [
    ("agility", 20.0, |c, d| c.agility += d),
    ("ranged_attack_power", 40.0, |c, d| {
        c.gear_ranged_attack_power += d
    }),
    ("crit_percent", 1.0, |c, d| c.gear_crit_percent += d),
    ("hit_percent", 1.0, |c, d| c.gear_hit_percent += d),
];

/// Runs the base character and one changed copy per stat with the same seeds,
/// so random noise mostly cancels out in the paired differences.
pub fn stat_weights(data: &HunterData, c: &Character) -> Result<WeightsResult, String> {
    let base_model = Model::new(data, c)?;
    let base: Vec<f64> = dps_per_run(&base_model, c);
    let (base_dps, _) = mean_sd(&base);
    let placeholders = base_model.placeholders().to_vec();

    let mut weights = Vec::new();
    for (stat, step, apply) in STATS {
        let mut changed = c.clone();
        apply(&mut changed, step);
        let runs = dps_per_run(&Model::new(data, &changed)?, &changed);
        let diffs: Vec<f64> = runs
            .iter()
            .zip(&base)
            .map(|(a, b)| (a - b) / step)
            .collect();
        let (mean, sd) = mean_sd(&diffs);
        weights.push(StatWeight {
            stat: stat.into(),
            step,
            dps_per_point: mean,
            ci95: 1.96 * sd / (diffs.len() as f64).sqrt(),
            relative_to_agility: 0.0,
        });
    }
    let agi = weights[0].dps_per_point;
    for w in &mut weights {
        w.relative_to_agility = if agi.abs() > f64::EPSILON {
            w.dps_per_point / agi
        } else {
            0.0
        };
    }
    Ok(WeightsResult {
        base_dps,
        iterations: c.fight.iterations,
        weights,
        placeholders,
    })
}

fn dps_per_run(model: &Model, c: &Character) -> Vec<f64> {
    model
        .run_all()
        .iter()
        .map(|r| r.total / c.fight.duration_seconds)
        .collect()
}

/// Weights as CSV with a header row.
pub fn weights_csv(w: &WeightsResult) -> String {
    let mut s = String::from("stat,step,dps_per_point,ci95,relative_to_agility\n");
    for x in &w.weights {
        s += &format!(
            "{},{},{:.6},{:.6},{:.6}\n",
            x.stat, x.step, x.dps_per_point, x.ci95, x.relative_to_agility
        );
    }
    s
}
