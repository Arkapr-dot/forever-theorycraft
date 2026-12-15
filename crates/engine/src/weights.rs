//! Stat weights (M5): DPS gained per point of each stat.

use crate::classes::rules_for;
use crate::data::{ClassData, Gap};
use crate::sim::{Model, Progress, mean_sd};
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
    /// Value of one point relative to one point of the class's first stat (agility for hunters).
    pub relative_to_agility: f64,
}

#[derive(Debug, Clone, Serialize)]
pub struct WeightsResult {
    pub base_dps: f64,
    pub iterations: u32,
    pub weights: Vec<StatWeight>,
    pub gaps: Vec<Gap>,
}

/// Runs the base character and one changed copy per stat with the same seeds,
/// so random noise mostly cancels out in the paired differences.
pub fn stat_weights(data: &ClassData, c: &Character) -> Result<WeightsResult, String> {
    stat_weights_with_progress(data, c, &mut |_, _| {})
}

/// `stat_weights`, reporting `(fights done, total)` to `report` as it goes.
pub fn stat_weights_with_progress(
    data: &ClassData,
    c: &Character,
    report: &mut dyn FnMut(u64, u64),
) -> Result<WeightsResult, String> {
    let stats = rules_for(&c.class)?.weight_stats();
    let total = c.fight.iterations as u64 * (stats.len() as u64 + 1);
    let mut progress = Progress::new(total, report);
    let base_model = Model::new(data, c)?;
    let base: Vec<f64> = dps_per_run(&base_model, c, &mut progress);
    let (base_dps, _) = mean_sd(&base);
    let gaps = base_model.gaps().to_vec();

    let mut weights = Vec::new();
    for &(stat, step, apply) in stats {
        let mut changed = c.clone();
        apply(&mut changed, step);
        let runs = dps_per_run(&Model::new(data, &changed)?, &changed, &mut progress);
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
        gaps,
    })
}

fn dps_per_run(model: &Model, c: &Character, progress: &mut Progress) -> Vec<f64> {
    model
        .run_all(progress)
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
