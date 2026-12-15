//! Class rules: the few formulas that differ between classes.
//!
//! Numbers stay in `data/<class>/class.json`; a rules module only says how to
//! combine them. Add a class by adding its data folder and one module here.

mod hunter;

use crate::data::{ClassData, Usage};
use crate::stats::{Character, Stats};

/// Changes a character by `step` points of one stat, for stat weights.
pub type Apply = fn(&mut Character, f64);

pub trait ClassRules: Sync {
    /// Derives combat stats; `gaps` in the result is filled by the caller.
    fn derive_stats(
        &self,
        data: &ClassData,
        c: &Character,
        used: &mut Usage,
    ) -> Result<Stats, String>;

    /// Multiplier on all damage the character deals (talents such as Lone Wolf).
    fn damage_multiplier(&self, data: &ClassData, used: &mut Usage) -> Result<f64, String>;

    /// Stats measured by stat weights: name, step size and how to apply it.
    /// The first entry is the reference stat the others are compared with.
    fn weight_stats(&self) -> &'static [(&'static str, f64, Apply)];
}

/// Rules for a class id, or an error naming the classes that have rules.
pub fn rules_for(class: &str) -> Result<&'static dyn ClassRules, String> {
    match class {
        "hunter" => Ok(&hunter::Hunter),
        other => Err(format!(
            "no simulation rules for class `{other}` yet; available: hunter"
        )),
    }
}
