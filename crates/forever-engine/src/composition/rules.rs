use super::{Failure, catalog::Stat};
use crate::{Character, spell_crit::Support, stat_inputs};
use forever_data::{Dataset, Kind, Record, composition::Step};
use serde::Deserialize;

pub(super) fn text<'a>(record: &'a Record, field: &str) -> Option<&'a str> {
    record.fields.get(field)?.value()?.as_str()
}

pub(super) struct Rule<'a> {
    pub records: [&'a Record; 6],
    pub steps: Vec<Step>,
    pub support: Support,
}

pub(super) fn select<'a>(
    data: &'a Dataset,
    character: &Character,
    stat: Stat,
) -> Result<Rule<'a>, Failure<'a>> {
    let (Some(race), Some(class), Some(level)) = (
        character.race.as_deref(),
        character.class_name.as_deref(),
        character.level,
    ) else {
        return Err(stat_inputs::Gap::MissingCharacterScope.into());
    };
    let reference = |r: Option<&Record>, field: &str| {
        let id = text(r?, field)?;
        data.records
            .binary_search_by(|rec| rec.id.as_str().cmp(id))
            .ok()
            .map(|i| &data.records[i])
    };
    let mut candidates = Vec::new();
    for rule in data.records.iter().filter(|r| r.kind == Kind::StatFormula) {
        if text(rule, "stat").is_some_and(|id| id != stat.id) {
            continue;
        }
        let base = reference(Some(rule), "base");
        // An unresolved selector can only target a statistic matching its known base.
        if text(rule, "stat").is_none()
            && base
                .and_then(|r| text(r, "stat"))
                .is_some_and(|s| s != stat.id)
        {
            continue;
        }
        let scope = reference(base, "scope");
        let race_rec = reference(scope, "race");
        let class_rec = reference(scope, "class");
        let level_rec = reference(scope, "level");
        if race_rec
            .and_then(|r| text(r, "name"))
            .is_some_and(|s| s != race)
            || class_rec
                .and_then(|r| text(r, "name"))
                .is_some_and(|s| s != class)
            || level_rec
                .and_then(|r| r.fields["level"].value()?.as_u64())
                .is_some_and(|s| s != u64::from(level))
        {
            continue;
        }
        candidates.push([Some(rule), base, scope, race_rec, class_rec, level_rec]);
    }
    let records = match candidates.as_slice() {
        [] => return Err(stat_inputs::Gap::MissingRule.into()),
        [one] => *one,
        _ => {
            return Err(stat_inputs::Gap::AmbiguousRules(
                candidates
                    .iter()
                    .filter_map(|row| row[0].map(|r| r.id.as_str()))
                    .collect(),
            )
            .into());
        }
    };
    for record in records.into_iter().flatten() {
        stat_inputs::known_fields(record)?;
    }
    let [
        Some(rule),
        Some(base),
        Some(scope),
        Some(race),
        Some(class),
        Some(level),
    ] = records
    else {
        return Err(stat_inputs::Gap::MissingCharacterScope.into());
    };
    if scope.fields["allowed"].value().and_then(|v| v.as_bool()) != Some(true) {
        return Err(Failure::InapplicableScope);
    }
    if text(base, "stat") != Some(stat.id) || text(base, "unit") != Some(stat.unit) {
        return Err(Failure::WrongBaseOrUnit(&base.id));
    }
    if text(rule, "formulaVersion") != Some("stat-composition/v1") {
        return Err(stat_inputs::Gap::UnsupportedFormula.into());
    }
    let support = stat_inputs::rule_support(&data.build, rule)?;
    let records = [rule, base, scope, race, class, level];
    for record in records {
        stat_inputs::check_evidence(data, record, support)?
    }
    let steps = Vec::<Step>::deserialize(rule.fields["steps"].value().expect("known fields"))
        .expect("validated steps");
    Ok(Rule {
        records,
        steps,
        support,
    })
}
