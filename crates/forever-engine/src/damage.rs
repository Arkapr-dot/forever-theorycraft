//! Exact per-cast damage for one scoped direct effect.
use crate::{
    Character,
    calculation::{Formula, Quantity, Request},
    composition::{self, StatResult, StatValue, number::Number},
    spell_crit::Support,
    stat_inputs,
};
use forever_data::{Claim, Dataset, Kind, Record, ValidatedPack};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

pub const SPELL_DAMAGE: &str = "spellDamage";
const FORMULA: &str = "direct-spell-damage/v1";
const TARGET: &str = "unmitigatedSingleTarget";
const DAMAGE_UNIT: &str = "damagePerCast";
const COEFFICIENT_UNIT: &str = "damagePerCastPerSpellPowerPoint";
const COST_UNIT: &str = "manaPerCast";

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Cast {
    pub ability_rank: String,
    pub target: String,
    #[serde(default)]
    pub allow_provisional: bool,
}

#[derive(Debug, Serialize)]
#[serde(tag = "code", content = "detail", rename_all = "camelCase")]
pub enum Gap<'a> {
    MissingCast,
    UnexpectedCast,
    UnsupportedRank(&'a str),
    UnsupportedTarget(&'a str),
    UnsupportedScope,
    MissingEffect,
    MultipleEffects(Vec<&'a str>),
    UnsupportedEffect(&'a str),
    MissingFormula,
    UnsupportedSchool(&'a str),
    UnsupportedRounding(&'a str),
    InvalidQuantity(&'static str),
    SpellPower(composition::Failure<'a>),
    ArithmeticRange,
    ProvisionalRequiresOptIn,
    Resolution(stat_inputs::Gap<'a>),
}

impl<'a> From<stat_inputs::Gap<'a>> for Gap<'a> {
    fn from(gap: stat_inputs::Gap<'a>) -> Self {
        Self::Resolution(gap)
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ResultTrace<'a> {
    pub ability: &'a str,
    pub ability_name: &'a str,
    pub ability_rank: &'a str,
    pub rank: u64,
    pub effect: &'a str,
    pub school: &'a str,
    pub target: &'a str,
    pub scope: &'a str,
    pub rule: &'a str,
    pub formula: Formula<'a>,
    pub rule_verification: Support,
    pub verification: Support,
    pub base_damage: Quantity,
    pub coefficient: Quantity,
    pub spell_power_statistic: &'static str,
    pub spell_power: StatValue<'a>,
    pub spell_power_damage: Quantity,
    pub exact_damage: Quantity,
    pub rounding: &'a str,
    pub damage: Quantity,
    pub resource_cost: Quantity,
    pub evidence: BTreeMap<String, Vec<&'a str>>,
    pub limitations: BTreeSet<&'a str>,
}

fn record<'a>(data: &'a Dataset, id: &str) -> Option<&'a Record> {
    data.records
        .binary_search_by_key(&id, |row| row.id.as_str())
        .ok()
        .map(|index| &data.records[index])
}

fn text<'a>(row: &'a Record, field: &str) -> &'a str {
    row.fields[field]
        .value()
        .and_then(|value| value.as_str())
        .expect("validated known text")
}

fn join<'a>(data: &'a Dataset, row: &Record, field: &str) -> &'a Record {
    record(data, text(row, field)).expect("validated reference")
}

fn could_match(claim: &Claim, expected: &str) -> bool {
    match claim {
        Claim::Known { value, .. } => value.as_str() == Some(expected),
        Claim::Unknown { .. } => true,
        Claim::Conflicting { alternatives, .. } => alternatives
            .iter()
            .any(|alt| alt.value.as_str() == Some(expected)),
    }
}

fn nonnegative_decimal<'a>(
    row: &Record,
    field: &'static str,
    unit_field: &str,
    unit: &str,
) -> Result<Number, Gap<'a>> {
    if text(row, unit_field) != unit {
        return Err(stat_inputs::Gap::UnsupportedUnits.into());
    }
    Number::decimal(text(row, field))
        .filter(|value| !value.negative())
        .ok_or(Gap::InvalidQuantity(field))
}

pub(crate) fn calculate<'a>(
    request: &'a Request,
    observed: bool,
    character: &'a Character,
    pack: &'a ValidatedPack,
) -> Result<ResultTrace<'a>, Gap<'a>> {
    let cast = request.cast.as_ref().ok_or(Gap::MissingCast)?;
    if cast.target != TARGET {
        return Err(Gap::UnsupportedTarget(&cast.target));
    }
    let data = &pack.pack().data;
    stat_inputs::check_build(character, request.observed_build.as_ref(), &data.build)?;

    let rank = record(data, &cast.ability_rank)
        .filter(|row| row.kind == Kind::AbilityRank)
        .ok_or(Gap::UnsupportedRank(&cast.ability_rank))?;
    stat_inputs::known_fields(rank)?;
    let ability = join(data, rank, "ability");
    stat_inputs::known_fields(ability)?;

    let effects: Vec<_> = data
        .records
        .iter()
        .filter(|row| row.kind == Kind::Effect && could_match(&row.fields["rank"], &rank.id))
        .collect();
    let effect = match effects.as_slice() {
        [] => return Err(Gap::MissingEffect),
        [effect] => *effect,
        _ => {
            return Err(Gap::MultipleEffects(
                effects.iter().map(|r| r.id.as_str()).collect(),
            ));
        }
    };
    // Report the kind first when a pack identifies a periodic or other unsupported effect.
    if let Some(kind) = effect.fields["kind"].value().and_then(|v| v.as_str())
        && kind != "directDamage"
    {
        return Err(Gap::UnsupportedEffect(&effect.id));
    }
    stat_inputs::known_fields(effect)?;

    let formulas: Vec<_> = data
        .records
        .iter()
        .filter(|row| {
            row.kind == Kind::DamageFormula
                && could_match(&row.fields["effect"], &effect.id)
                && could_match(&row.fields["target"], &cast.target)
        })
        .collect();
    let rule = match formulas.as_slice() {
        [] => return Err(Gap::MissingFormula),
        [rule] => *rule,
        _ => {
            return Err(stat_inputs::Gap::AmbiguousRules(
                formulas.iter().map(|r| r.id.as_str()).collect(),
            )
            .into());
        }
    };
    stat_inputs::known_fields(rule)?;
    let scope = join(data, rule, "scope");
    stat_inputs::known_fields(scope)?;
    let race = join(data, scope, "race");
    let class = join(data, scope, "class");
    let level = join(data, scope, "level");
    let records = [rank, ability, effect, rule, scope, race, class, level];
    let rule_verification = stat_inputs::rule_support(&data.build, rule)?;
    for row in [race, class, level] {
        stat_inputs::known_fields(row)?;
    }
    for row in records {
        stat_inputs::check_evidence(data, row, rule_verification)?;
    }
    if scope.fields["allowed"].value().and_then(|v| v.as_bool()) != Some(true)
        || text(ability, "class") != class.id
        || character.race.as_deref() != Some(text(race, "name"))
        || character.class_name.as_deref() != Some(text(class, "name"))
        || character.level.map(u64::from) != level.fields["level"].value().and_then(|v| v.as_u64())
    {
        return Err(Gap::UnsupportedScope);
    }
    if text(rule, "formulaVersion") != FORMULA {
        return Err(stat_inputs::Gap::UnsupportedFormula.into());
    }

    let school = text(rule, "school");
    let stat = composition::STATS
        .iter()
        .find(|stat| stat.id.strip_suffix("SpellPower") == Some(school))
        .ok_or(Gap::UnsupportedSchool(school))?;
    let rounding = text(rule, "rounding");
    if !matches!(rounding, "none" | "floorFinal") {
        return Err(Gap::UnsupportedRounding(rounding));
    }
    let base = nonnegative_decimal(effect, "value", "unit", DAMAGE_UNIT)?;
    let cost = nonnegative_decimal(rule, "resourceCost", "resourceUnit", COST_UNIT)?;
    if text(rule, "coefficientUnit") != COEFFICIENT_UNIT || stat.unit != "points" {
        return Err(stat_inputs::Gap::UnsupportedUnits.into());
    }
    let ratio = rule.fields["coefficient"]
        .value()
        .expect("known coefficient");
    let coefficient = Number::ratio(
        ratio["numerator"]
            .as_u64()
            .expect("validated numerator")
            .into(),
        ratio["denominator"]
            .as_u64()
            .expect("validated denominator")
            .into(),
    )
    .expect("validated ratio");

    let mut statistics = composition::evaluate(stat.id, observed, request, character, pack);
    let spell_power = match statistics.remove(stat.id).expect("requested statistic") {
        StatResult::Available(value) => value,
        StatResult::Unavailable { gap, .. } => return Err(Gap::SpellPower(gap)),
    };
    let verification = rule_verification.max(spell_power.verification);
    if verification == Support::Provisional && !cast.allow_provisional {
        return Err(Gap::ProvisionalRequiresOptIn);
    }
    let scaled = spell_power
        .number
        .mul(coefficient)
        .ok_or(Gap::ArithmeticRange)?;
    let exact = base.add(scaled).ok_or(Gap::ArithmeticRange)?;
    if exact.negative() {
        return Err(Gap::InvalidQuantity("damage"));
    }
    let rounded = if rounding == "floorFinal" {
        exact.floor()
    } else {
        exact
    };

    let mut evidence = BTreeMap::new();
    let mut limitations: BTreeSet<_> = data.limitations.iter().map(String::as_str).collect();
    limitations.insert(text(rule, "limitations"));
    limitations.extend(spell_power.limitations.iter().copied());
    for row in records {
        for (field, claim) in &row.fields {
            let ids = claim.evidence();
            for id in &ids {
                let index = data
                    .evidence
                    .binary_search_by_key(id, |e| e.id.as_str())
                    .expect("validated evidence");
                limitations.extend(data.evidence[index].limitations.iter().map(String::as_str));
            }
            evidence.insert(format!("{}/{field}", row.id), ids);
        }
    }
    Ok(ResultTrace {
        ability: &ability.id,
        ability_name: text(ability, "name"),
        ability_rank: &rank.id,
        rank: rank.fields["rank"]
            .value()
            .and_then(|v| v.as_u64())
            .expect("validated rank"),
        effect: &effect.id,
        school,
        target: text(rule, "target"),
        scope: &scope.id,
        rule: &rule.id,
        formula: Formula::versioned(FORMULA),
        rule_verification,
        verification,
        base_damage: base.quantity(DAMAGE_UNIT),
        coefficient: coefficient.quantity(COEFFICIENT_UNIT),
        spell_power_statistic: stat.id,
        spell_power,
        spell_power_damage: scaled.quantity(DAMAGE_UNIT),
        exact_damage: exact.quantity(DAMAGE_UNIT),
        rounding,
        damage: rounded.quantity(DAMAGE_UNIT),
        resource_cost: cost.quantity(COST_UNIT),
        evidence,
        limitations,
    })
}
