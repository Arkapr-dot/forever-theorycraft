//! Exact per-cast damage for one scoped direct effect.
mod range;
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
const FIXED_FORMULA: &str = "direct-spell-damage/v1";
const RANGE_FORMULA: &str = "direct-spell-damage/v2";
const TIME_UNIT: &str = "secondsPerCast";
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

#[derive(Clone, Debug, Serialize)]
#[serde(tag = "code", content = "detail", rename_all = "camelCase")]
pub enum Gap<'a> {
    MissingCast,
    UnexpectedCast,
    UnsupportedRank(&'a str),
    UnsupportedTarget(&'a str),
    UnsupportedScope,
    InvalidCharacter(String),
    MissingEffect,
    MultipleEffects(Vec<&'a str>),
    UnsupportedEffect(&'a str),
    MissingFormula,
    UnsupportedSchool(&'a str),
    UnsupportedRounding(&'a str),
    UnsupportedDistribution(&'a str),
    MissingField {
        record: &'a str,
        field: &'static str,
    },
    ReversedDamageRange,
    NonintegerUniformBounds,
    ZeroManaCost,
    InstantCast,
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
    #[serde(skip_serializing_if = "Option::is_none")]
    pub school: Option<&'a str>,
    pub target: &'a str,
    pub scope: &'a str,
    pub rule: &'a str,
    pub formula: Formula<'a>,
    pub rule_verification: Support,
    pub verification: Support,
    #[serde(flatten, skip_serializing_if = "Option::is_none")]
    pub scaling: Option<ScalingTrace<'a>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rounding: Option<&'a str>,
    #[serde(flatten)]
    pub damage: DamageTrace<'a>,
    pub evidence: BTreeMap<String, Vec<&'a str>>,
    pub limitations: BTreeSet<&'a str>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ScalingTrace<'a> {
    pub coefficient: Quantity,
    pub spell_power_statistic: &'static str,
    pub spell_power: StatValue<'a>,
    pub spell_power_damage: Quantity,
}

#[derive(Debug, Serialize)]
#[serde(untagged, rename_all_fields = "camelCase")]
pub enum DamageTrace<'a> {
    Fixed {
        base_damage: Quantity,
        exact_damage: Quantity,
        damage: Quantity,
        resource_cost: Quantity,
    },
    Range {
        #[serde(skip_serializing_if = "Option::is_none")]
        distribution: Option<&'a str>,
        metrics: BTreeMap<&'static str, Metric<'a>>,
    },
}

#[derive(Debug, Serialize)]
#[serde(tag = "status", rename_all = "camelCase")]
pub enum Metric<'a> {
    Available(Quantity),
    Unavailable { gap: Gap<'a> },
}

impl ResultTrace<'_> {
    pub fn has_gaps(&self) -> bool {
        matches!(
            &self.damage,
            DamageTrace::Range { metrics, .. }
                if metrics.values().any(|metric| matches!(metric, Metric::Unavailable { .. }))
        )
    }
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

struct Claims<'a> {
    data: &'a Dataset,
    support: Support,
}

fn known_claim<'a>(row: &'a Record, field: &'static str) -> Result<&'a Claim, Gap<'a>> {
    let claim = row.fields.get(field).ok_or(Gap::MissingField {
        record: &row.id,
        field,
    })?;
    match claim {
        Claim::Known { .. } => Ok(claim),
        Claim::Unknown { .. } => Err(stat_inputs::Gap::UnknownClaim {
            rule: &row.id,
            field,
        }
        .into()),
        Claim::Conflicting { .. } => Err(stat_inputs::Gap::ConflictingClaim {
            rule: &row.id,
            field,
        }
        .into()),
    }
}

impl<'a> Claims<'a> {
    fn known(&self, row: &'a Record, field: &'static str) -> Result<&'a Claim, Gap<'a>> {
        let claim = known_claim(row, field)?;
        stat_inputs::check_claim_evidence(self.data, claim, self.support)?;
        Ok(claim)
    }

    fn text(&self, row: &'a Record, field: &'static str) -> Result<&'a str, Gap<'a>> {
        self.known(row, field)?;
        Ok(text(row, field))
    }

    fn unit(&self, row: &'a Record, field: &'static str, expected: &str) -> Result<(), Gap<'a>> {
        if self.text(row, field)? != expected {
            return Err(stat_inputs::Gap::UnsupportedUnits.into());
        }
        Ok(())
    }

    fn decimal(&self, row: &'a Record, field: &'static str) -> Result<Number, Gap<'a>> {
        Number::decimal(self.text(row, field)?)
            .filter(|value| !value.negative())
            .ok_or(Gap::InvalidQuantity(field))
    }
}

fn rounding<'a>(claims: &Claims<'a>, rule: &'a Record) -> Result<&'a str, Gap<'a>> {
    let model = claims.text(rule, "rounding")?;
    if !matches!(model, "none" | "floorFinal") {
        return Err(Gap::UnsupportedRounding(model));
    }
    Ok(model)
}

fn scaled_damage<'a>(
    claims: &Claims<'a>,
    rule: &'a Record,
    request: &'a Request,
    observed: bool,
    character: &'a Character,
    pack: &'a ValidatedPack,
) -> Result<(ScalingTrace<'a>, Number), Gap<'a>> {
    let school = claims.text(rule, "school")?;
    let stat = composition::STATS
        .iter()
        .find(|stat| stat.id.strip_suffix("SpellPower") == Some(school))
        .ok_or(Gap::UnsupportedSchool(school))?;
    claims.unit(rule, "coefficientUnit", COEFFICIENT_UNIT)?;
    if stat.unit != "points" {
        return Err(stat_inputs::Gap::UnsupportedUnits.into());
    }
    let ratio = claims
        .known(rule, "coefficient")?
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
    let verification = claims.support.max(spell_power.verification);
    if verification == Support::Provisional
        && !request.cast.as_ref().expect("cast").allow_provisional
    {
        return Err(Gap::ProvisionalRequiresOptIn);
    }
    let scaled = spell_power
        .number
        .mul(coefficient)
        .ok_or(Gap::ArithmeticRange)?;
    Ok((
        ScalingTrace {
            coefficient: coefficient.quantity(COEFFICIENT_UNIT),
            spell_power_statistic: stat.id,
            spell_power,
            spell_power_damage: scaled.quantity(DAMAGE_UNIT),
        },
        scaled,
    ))
}

fn add_damage<'a>(base: Number, bonus: Number) -> Result<Number, Gap<'a>> {
    let exact = base.add(bonus).ok_or(Gap::ArithmeticRange)?;
    if exact.negative() {
        return Err(Gap::InvalidQuantity("damage"));
    }
    Ok(exact)
}

fn round(exact: Number, model: &str) -> Number {
    if model == "floorFinal" {
        exact.floor()
    } else {
        exact
    }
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
    known_claim(rule, "verification")?;
    let rule_verification = stat_inputs::rule_support(&data.build, rule)?;
    let claims = Claims {
        data,
        support: rule_verification,
    };
    let formula = claims.text(rule, "formulaVersion")?;
    let fixed = match formula {
        FIXED_FORMULA => true,
        RANGE_FORMULA => false,
        _ => return Err(stat_inputs::Gap::UnsupportedFormula.into()),
    };
    if fixed {
        stat_inputs::known_fields(effect)?;
        stat_inputs::known_fields(rule)?;
    } else {
        character
            .validate_context()
            .map_err(Gap::InvalidCharacter)?;
        if rule_verification == Support::Provisional && !cast.allow_provisional {
            return Err(Gap::ProvisionalRequiresOptIn);
        }
        for field in ["effect", "scope", "target", "verification", "limitations"] {
            claims.known(rule, field)?;
        }
        for field in ["rank", "index", "kind"] {
            claims.known(effect, field)?;
        }
    }

    let scope = join(data, rule, "scope");
    stat_inputs::known_fields(scope)?;
    let race = join(data, scope, "race");
    let class = join(data, scope, "class");
    let level = join(data, scope, "level");
    let records = [rank, ability, effect, rule, scope, race, class, level];
    for row in [race, class, level] {
        stat_inputs::known_fields(row)?;
    }
    for row in [rank, ability, scope, race, class, level] {
        stat_inputs::check_evidence(data, row, rule_verification)?;
    }
    if fixed {
        for row in [effect, rule] {
            stat_inputs::check_evidence(data, row, rule_verification)?;
        }
    }
    if scope.fields["allowed"].value().and_then(|v| v.as_bool()) != Some(true)
        || text(ability, "class") != class.id
        || character.race.as_deref() != Some(text(race, "name"))
        || character.class_name.as_deref() != Some(text(class, "name"))
        || character.level.map(u64::from) != level.fields["level"].value().and_then(|v| v.as_u64())
    {
        return Err(Gap::UnsupportedScope);
    }
    let rounding = rounding(&claims, rule);
    let scaling = scaled_damage(&claims, rule, request, observed, character, pack);
    let cost = claims
        .unit(rule, "resourceUnit", COST_UNIT)
        .and_then(|()| claims.decimal(rule, "resourceCost"));
    let damage = if fixed {
        claims.unit(effect, "unit", DAMAGE_UNIT)?;
        let base = claims.decimal(effect, "value")?;
        let model = rounding.clone()?;
        let (_, bonus) = scaling.as_ref().map_err(Clone::clone)?;
        let exact = add_damage(base, *bonus)?;
        DamageTrace::Fixed {
            base_damage: base.quantity(DAMAGE_UNIT),
            exact_damage: exact.quantity(DAMAGE_UNIT),
            damage: round(exact, model).quantity(DAMAGE_UNIT),
            resource_cost: cost?.quantity(COST_UNIT),
        }
    } else {
        range::calculate(&claims, rule, effect, &rounding, &scaling, cost)
    };
    let scaling = scaling.ok().map(|(trace, _)| trace);
    let verification = scaling.as_ref().map_or(rule_verification, |trace| {
        rule_verification.max(trace.spell_power.verification)
    });

    let mut evidence = BTreeMap::new();
    let mut limitations: BTreeSet<_> = data.limitations.iter().map(String::as_str).collect();
    limitations.insert(text(rule, "limitations"));
    if let Some(trace) = &scaling {
        limitations.extend(trace.spell_power.limitations.iter().copied());
    }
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
        school: claims.text(rule, "school").ok(),
        target: text(rule, "target"),
        scope: &scope.id,
        rule: &rule.id,
        formula: Formula::versioned(formula),
        rule_verification,
        verification,
        scaling,
        rounding: rounding.ok(),
        damage,
        evidence,
        limitations,
    })
}
