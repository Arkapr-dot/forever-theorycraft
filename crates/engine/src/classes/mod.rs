//! Class rules: the few formulas that differ between classes.
//!
//! Numbers stay in `data/<class>/class.json`; a rules module only says how to
//! combine them. Add a class by adding its data folder and one module here.

mod druid;
mod hunter;
mod mage;
mod paladin;
mod priest;
mod rogue;
mod shaman;
mod warlock;
mod warrior;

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

    /// Stats measured by stat weights: name, step size and how to apply it.
    /// The first entry is the reference stat the others are compared with.
    fn weight_stats(&self) -> &'static [(&'static str, f64, Apply)];
}

/// Rules for a class id, or an error naming the classes that have rules.
pub fn rules_for(class: &str) -> Result<&'static dyn ClassRules, String> {
    match class {
        "druid" => Ok(&druid::Druid),
        "hunter" => Ok(&hunter::Hunter),
        "mage" => Ok(&mage::Mage),
        "paladin" => Ok(&paladin::Paladin),
        "priest" => Ok(&priest::Priest),
        "rogue" => Ok(&rogue::Rogue),
        "shaman" => Ok(&shaman::Shaman),
        "warlock" => Ok(&warlock::Warlock),
        "warrior" => Ok(&warrior::Warrior),
        other => Err(format!(
            "no simulation rules for class `{other}` yet; available: druid, hunter, mage, paladin, priest, rogue, shaman, warlock, warrior"
        )),
    }
}
