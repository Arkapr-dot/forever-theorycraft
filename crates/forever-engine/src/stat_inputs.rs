//! Resolve pack claims into inputs to the independent stat engine.
use crate::{
    Character,
    spell_crit::{self, Contribution, Evidence, Intellect, Ratio, Rule, Scope, Support},
};
use forever_data::{Build, Claim, Dataset, Kind, Origin, Record, ValidatedPack};

/// Borrow a saved snapshot and its identity. The caller supplies any separately
/// captured build context for this same revision. Legacy sheets only store a
/// version string, so the full context may be unavailable.
pub struct CharacterRevision<'a, 'build> {
    pub id: &'a str,
    pub document: &'a Character,
    pub observed_build: Option<&'build Build>,
}

#[derive(Debug, PartialEq)]
pub struct ResolvedSpellCrit<'a> {
    pub revision_id: &'a str,
    pub pack_digest: &'a str,
    /// Field claims link to provenance in the identified pack.
    pub rule: &'a Record,
    pub calculation: Contribution<'a>,
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(tag = "code", content = "detail", rename_all = "camelCase")]
pub enum Gap<'a> {
    MissingRevisionIdentity,
    MissingCharacterScope,
    MissingRule,
    UnknownClaim { rule: &'a str, field: &'a str },
    ConflictingClaim { rule: &'a str, field: &'a str },
    AmbiguousRules(Vec<&'a str>),
    IncompatibleBuild,
    MissingBuildContext,
    UnsupportedUnits,
    UnsupportedFormula,
    InvalidEvidence(&'a str),
    Calculation(spell_crit::Gap<'a>),
}

fn select_rule<'a>(
    records: &'a [Record],
    race: &str,
    class: &str,
    level: u32,
) -> Result<&'a Record, Gap<'a>> {
    let candidates: Vec<_> = records
        .iter()
        .filter(|rule| rule.kind == Kind::StatConversion)
        .filter(|rule| {
            [
                ("inputStat", "intellect"),
                ("outputStat", "spellCritChance"),
                ("race", race),
                ("class", class),
            ]
            .into_iter()
            .all(|(field, expected)| {
                rule.fields[field]
                    .value()
                    .is_none_or(|v| v.as_str() == Some(expected))
            }) && rule.fields["level"]
                .value()
                .is_none_or(|v| v.as_u64() == Some(u64::from(level)))
        })
        .collect();
    match candidates.as_slice() {
        [] => Err(Gap::MissingRule),
        [rule] => Ok(rule),
        _ => Err(Gap::AmbiguousRules(
            candidates.iter().map(|rule| rule.id.as_str()).collect(),
        )),
    }
}

pub(crate) fn check_build(
    character: &Character,
    observed: Option<&Build>,
    build: &Build,
) -> Result<(), Gap<'static>> {
    if character.context.game_build.as_deref().map(str::trim) != Some(build.version.as_str()) {
        return Err(Gap::IncompatibleBuild);
    }
    let observed_build = observed.ok_or(Gap::MissingBuildContext)?;
    // Field notes can spell out an unknown identity. Matching two such
    // annotations cannot establish a hotfix match.
    let has_hotfix_id = |build: &Build| {
        build.hotfix.as_deref().map(str::trim).is_some_and(|id| {
            !id.is_empty()
                && !id.eq_ignore_ascii_case("unknown")
                && !id.eq_ignore_ascii_case("unreported")
        })
    };
    if !has_hotfix_id(observed_build) || !has_hotfix_id(build) {
        return Err(Gap::MissingBuildContext);
    }
    if observed_build != build {
        return Err(Gap::IncompatibleBuild);
    }

    Ok(())
}

pub(crate) fn known_fields(rule: &Record) -> Result<(), Gap<'_>> {
    for (field, claim) in &rule.fields {
        match claim {
            Claim::Unknown { .. } => {
                return Err(Gap::UnknownClaim {
                    rule: &rule.id,
                    field,
                });
            }
            Claim::Conflicting { .. } => {
                return Err(Gap::ConflictingClaim {
                    rule: &rule.id,
                    field,
                });
            }
            Claim::Known { .. } => (),
        }
    }
    Ok(())
}

pub(crate) fn rule_support<'a>(build: &Build, rule: &'a Record) -> Result<Support, Gap<'a>> {
    match (
        build.product.as_str(),
        rule.fields["verification"].value().and_then(|v| v.as_str()),
    ) {
        ("synthetic", Some("synthetic")) => Ok(Support::Synthetic),
        ("wowf", Some("provisional")) => Ok(Support::Provisional),
        ("wowf", Some("verified")) => Ok(Support::VerifiedInputs),
        _ => Err(Gap::InvalidEvidence(&rule.id)),
    }
}

pub(crate) fn check_evidence<'a>(
    data: &'a Dataset,
    rule: &'a Record,
    support: Support,
) -> Result<(), Gap<'a>> {
    for claim in rule.fields.values() {
        check_claim_evidence(data, claim, support)?;
    }
    Ok(())
}

pub(crate) fn check_claim_evidence<'a>(
    data: &'a Dataset,
    claim: &'a Claim,
    support: Support,
) -> Result<(), Gap<'a>> {
    for id in claim.evidence() {
        let evidence = &data.evidence[data
            .evidence
            .binary_search_by_key(&id, |e| e.id.as_str())
            .expect("validated evidence reference")];
        if !evidence.conflicts.is_empty()
            || support == Support::VerifiedInputs
                && !matches!(
                    evidence.origin,
                    Origin::LiveGameVerified { .. } | Origin::OfficiallyDocumented { .. }
                )
        {
            return Err(Gap::InvalidEvidence(id));
        }
    }
    Ok(())
}

pub(crate) fn spell_crit_rule<'a>(
    character: &'a Character,
    observed: Option<&Build>,
    pack: &'a ValidatedPack,
) -> Result<(&'a Record, Rule<'a>), Gap<'a>> {
    let (Some(race), Some(class), Some(level)) = (
        character.race.as_deref(),
        character.class_name.as_deref(),
        character.level,
    ) else {
        return Err(Gap::MissingCharacterScope);
    };
    let pack = pack.pack();
    let rule = select_rule(&pack.data.records, race, class, level)?;
    let build = &pack.manifest.build;
    check_build(character, observed, build)?;
    known_fields(rule)?;
    let value = |field: &str| rule.fields[field].value().expect("known rule fields");
    if value("inputUnit") != "points" || value("outputUnit") != "basisPoints" {
        return Err(Gap::UnsupportedUnits);
    }
    if value("formulaVersion") != spell_crit::FORMULA {
        return Err(Gap::UnsupportedFormula);
    }
    let support = rule_support(build, rule)?;
    check_evidence(&pack.data, rule, support)?;
    let coefficient = value("coefficient");
    let scope = Scope {
        build,
        race,
        class,
        level,
    };
    Ok((
        rule,
        Rule {
            basis_points_per_intellect: Some(Ratio {
                numerator: coefficient["numerator"]
                    .as_u64()
                    .expect("validated numerator"),
                denominator: coefficient["denominator"]
                    .as_u64()
                    .and_then(|n| u32::try_from(n).ok())
                    .and_then(std::num::NonZeroU32::new)
                    .expect("validated denominator"),
            }),
            evidence: Evidence {
                claim: &rule.id,
                scope,
                support,
            },
        },
    ))
}

pub fn resolve_spell_crit<'a>(
    revision: CharacterRevision<'a, '_>,
    pack: &'a ValidatedPack,
) -> Result<ResolvedSpellCrit<'a>, Gap<'a>> {
    if revision.id.trim().is_empty() {
        return Err(Gap::MissingRevisionIdentity);
    }
    let (rule, qualified) = spell_crit_rule(revision.document, revision.observed_build, pack)?;
    let calculation = spell_crit::calculate(
        revision.document,
        Intellect::ObservedFinal(Evidence {
            claim: revision.id,
            scope: qualified.evidence.scope,
            support: if qualified.evidence.scope.build.product == "synthetic" {
                Support::Synthetic
            } else {
                Support::Provisional
            },
        }),
        qualified,
    )
    .map_err(Gap::Calculation)?;
    Ok(ResolvedSpellCrit {
        revision_id: revision.id,
        pack_digest: &pack.pack().manifest.digest,
        rule,
        calculation,
    })
}
