//! Intellect's isolated contribution to spell critical chance. One basis point is
//! 0.01 percentage points. The caller supplies the scoped coefficient.
use crate::{Character, StatGroup};
use forever_data::{Build, compatibility};
use std::num::NonZeroU32;

pub const FORMULA: &str = "intellect-spell-crit/v1";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Scope<'a> {
    pub build: &'a Build,
    pub race: &'a str,
    pub class: &'a str,
    pub level: u32,
}

/// Ordered by the label a derived result must carry if any input has this status.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Support {
    VerifiedInputs,
    Provisional,
    Synthetic,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Evidence<'a> {
    /// Immutable, field-specific claim or fixture locator, including its revision.
    pub claim: &'a str,
    pub scope: Scope<'a>,
    pub support: Support,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Points<'a> {
    pub value: Option<i32>,
    pub evidence: Evidence<'a>,
    /// Canonical identities for the applied base or modifier instances in this
    /// net total. Two sources can describe the same instance.
    pub applications: &'a [&'a str],
}

/// Components start with the class/level base and give each remaining layer's
/// disjoint net change in Intellect points. A zero needs its own evidence.
#[derive(Clone)]
pub enum Intellect<'a> {
    ObservedFinal(Evidence<'a>),
    FlatComponents {
        base: Points<'a>,
        racial: Points<'a>,
        gear: Points<'a>,
        talents: Points<'a>,
        buffs: Points<'a>,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ratio {
    pub numerator: u64,
    pub denominator: NonZeroU32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rule<'a> {
    pub basis_points_per_intellect: Option<Ratio>,
    pub evidence: Evidence<'a>,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Contribution<'a> {
    pub formula_version: &'static str,
    pub intellect_terms: Vec<(&'static str, Points<'a>)>,
    pub intellect_points: u32,
    pub rule: Rule<'a>,
    pub spell_crit_basis_points: Ratio,
    pub support: Support,
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(tag = "code", content = "detail", rename_all = "camelCase")]
pub enum Gap<'a> {
    InvalidSheet(String),
    ScopeMismatch,
    Missing(&'static str),
    UnsupportedSheetUnitOrPrecision,
    MissingClaim(&'static str),
    MissingApplication(&'static str),
    MismatchedClaim(&'a str),
    DuplicateContribution(&'a str),
    IntellectOutOfRange,
    ContributionOutOfRange,
}

pub(crate) fn observed_intellect(character: &Character) -> Option<&crate::Observation> {
    character.observations.iter().find(|row| {
        row.group == StatGroup::Attributes && row.label.trim().eq_ignore_ascii_case("Intellect")
    })
}

pub(crate) fn sheet_intellect(character: &Character) -> Result<i32, Gap<'static>> {
    let row = observed_intellect(character).ok_or(Gap::Missing("observed Intellect"))?;
    let value = row
        .value
        .as_deref()
        .ok_or(Gap::Missing("observed Intellect"))?;
    let (whole, fraction) = value.split_once('.').unwrap_or((value, ""));
    if row.unit != "points" || !fraction.bytes().all(|digit| digit == b'0') {
        return Err(Gap::UnsupportedSheetUnitOrPrecision);
    }
    whole.parse().map_err(|_| Gap::IntellectOutOfRange)
}

pub(crate) fn scale_intellect(intellect: u32, rate: Ratio) -> Result<Ratio, Gap<'static>> {
    Ok(Ratio {
        numerator: u64::from(intellect)
            .checked_mul(rate.numerator)
            .ok_or(Gap::ContributionOutOfRange)?,
        denominator: rate.denominator,
    })
}

/// Calculates only the linear Intellect term. A source resolver must qualify
/// the rule (including its applicability and units) before supplying it here.
pub fn calculate<'a>(
    character: &Character,
    intellect: Intellect<'a>,
    rule: Rule<'a>,
) -> Result<Contribution<'a>, Gap<'a>> {
    character.validate().map_err(Gap::InvalidSheet)?;
    let scope = rule.evidence.scope;
    let observed_build = character.context.game_build.as_deref();
    let synthetic_match = scope.build.product == "synthetic"
        && rule.evidence.support == Support::Synthetic
        && observed_build.map(str::trim) == Some(scope.build.version.as_str());
    if (!synthetic_match && compatibility(scope.build, observed_build) != "buildMatches")
        || scope.race.trim().is_empty()
        || character.race.as_deref() != Some(scope.race)
        || scope.class.trim().is_empty()
        || character.class_name.as_deref() != Some(scope.class)
        || character.level != Some(scope.level)
    {
        return Err(Gap::ScopeMismatch);
    }
    if rule.evidence.claim.trim().is_empty() {
        return Err(Gap::MissingClaim("coefficient"));
    }
    let rate = rule
        .basis_points_per_intellect
        .ok_or(Gap::Missing("coefficient"))?;
    let mut support = rule.evidence.support;
    let terms = match intellect {
        Intellect::ObservedFinal(evidence) => {
            // A schema-1 manual sheet carries no independently attested capture.
            support = support.max(Support::Provisional);
            vec![(
                "observed final",
                Points {
                    value: Some(sheet_intellect(character)?),
                    evidence,
                    applications: &[],
                },
            )]
        }
        Intellect::FlatComponents {
            base,
            racial,
            gear,
            talents,
            buffs,
        } => vec![
            ("base", base),
            ("racial", racial),
            ("gear", gear),
            ("talents", talents),
            ("buffs", buffs),
        ],
    };
    let mut total = 0_i64;
    let mut claims = std::collections::BTreeSet::new();
    let mut applications = std::collections::BTreeSet::new();
    for &(layer, term) in &terms {
        let evidence = term.evidence;
        if evidence.claim.trim().is_empty() {
            return Err(Gap::MissingClaim(layer));
        }
        if evidence.scope != scope {
            return Err(Gap::MismatchedClaim(evidence.claim));
        }
        if !claims.insert(evidence.claim.trim()) {
            return Err(Gap::DuplicateContribution(evidence.claim));
        }
        let value = term.value.ok_or(Gap::Missing(layer))?;
        if layer != "observed final" && value != 0 && term.applications.is_empty() {
            return Err(Gap::MissingApplication(layer));
        }
        for &id in term.applications {
            if id.trim().is_empty() {
                return Err(Gap::MissingApplication(layer));
            }
            if !applications.insert(id.trim()) {
                return Err(Gap::DuplicateContribution(id));
            }
        }
        if layer == "base" && value < 0 {
            return Err(Gap::IntellectOutOfRange);
        }
        total += i64::from(value);
        support = support.max(evidence.support);
    }
    let intellect_points = u32::try_from(total).map_err(|_| Gap::IntellectOutOfRange)?;
    let spell_crit_basis_points = scale_intellect(intellect_points, rate)?;
    Ok(Contribution {
        formula_version: FORMULA,
        intellect_terms: terms,
        intellect_points,
        rule,
        spell_crit_basis_points,
        support,
    })
}
