//! Ordered operations in a build-scoped statFormula claim. Rates have units of
//! output per declared input unit. Percentage inputs use percentage points.
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeSet;

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Layer {
    Racial,
    Equipment,
    Talent,
    Buff,
    Debuff,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Stacking {
    Flat,
    AddPercent,
    MultiplyPercent,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "camelCase", deny_unknown_fields)]
pub enum Step {
    Modifiers {
        layers: Vec<Layer>,
        stacking: Stacking,
    },
    Scaled {
        stat: String,
        unit: String,
        rate: String,
    },
    Banded {
        stat: String,
        unit: String,
        threshold: String,
        below: String,
        above: String,
    },
    Floor {},
}

pub(crate) fn valid_steps(value: &Value) -> bool {
    use crate::validate::decimal;
    let Ok(steps) = Vec::<Step>::deserialize(value) else {
        return false;
    };
    steps.iter().all(|step| match step {
        Step::Modifiers { layers, .. } => {
            !layers.is_empty() && layers.iter().collect::<BTreeSet<_>>().len() == layers.len()
        }
        Step::Scaled { stat, unit, rate } => {
            !stat.trim().is_empty() && !unit.trim().is_empty() && decimal(rate)
        }
        Step::Banded {
            stat,
            unit,
            threshold,
            below,
            above,
        } => {
            !stat.trim().is_empty()
                && !unit.trim().is_empty()
                && !threshold.starts_with('-')
                && [threshold, below, above].iter().all(|s| decimal(s))
        }
        Step::Floor {} => true,
    })
}
