//! Versioned, headless calculation contract shared by local callers.
use crate::Character;
use crate::spell_crit::{Support, observed_intellect};
use crate::stat_inputs::{self, CharacterRevision, ResolvedSpellCrit};
use forever_data::{Build, ValidatedPack};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

pub const SCHEMA_VERSION: u16 = 1;
pub const INTELLECT_SPELL_CRIT: &str = "intellectSpellCritContribution";

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Request {
    pub schema_version: u16,
    #[serde(default)]
    pub character_revision_id: String,
    #[serde(default)]
    pub pack_digest: String,
    /// Full context observed for this revision, independently of the selected pack.
    pub observed_build: Option<Build>,
    pub statistic: Option<String>,
    pub basis: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cast: Option<crate::damage::Cast>,
    /// Complete, revision-specific modifier inventories by statistic.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub components: BTreeMap<String, crate::composition::Inventory>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Response<'a> {
    pub schema_version: u16,
    pub request: Option<&'a Request>,
    #[serde(flatten)]
    pub outcome: Outcome<'a>,
}

#[derive(Debug, Serialize)]
#[serde(tag = "status", rename_all = "camelCase")]
pub enum Outcome<'a> {
    Calculated(Metric<'a>),
    Damage(Box<crate::damage::ResultTrace<'a>>),
    Statistics {
        statistics: crate::composition::Statistics<'a>,
        limitations: Vec<Limitation<'a>>,
    },
    Unavailable {
        gaps: Vec<Gap<'a>>,
        limitations: Vec<Limitation<'a>>,
    },
}

#[derive(Debug, Serialize)]
#[serde(tag = "code", content = "detail", rename_all = "camelCase")]
pub enum Gap<'a> {
    UnsupportedVersion,
    MissingStatistic,
    UnsupportedStatistic,
    MissingBasis,
    UnsupportedBasis,
    Damage(crate::damage::Gap<'a>),
    MissingRevisionIdentity,
    RevisionMismatch {
        loaded: &'a str,
    },
    MissingPackDigest,
    PackDigestMismatch {
        loaded: &'a str,
    },
    Resolution(stat_inputs::Gap<'a>),
    InvalidInput {
        input: &'static str,
        message: String,
    },
}

impl<'a> Response<'a> {
    pub fn unavailable(request: Option<&'a Request>, gap: Gap<'a>) -> Self {
        Self {
            schema_version: SCHEMA_VERSION,
            request,
            outcome: Outcome::Unavailable {
                gaps: vec![gap],
                limitations: vec![],
            },
        }
    }
}

/// Decimal integer strings preserve the engine's full u64 range in JSON clients.
#[derive(Clone, Debug, Serialize)]
pub struct Quantity {
    pub numerator: String,
    pub denominator: String,
    pub unit: &'static str,
}

impl Quantity {
    fn new(numerator: impl Into<i128>, denominator: u32, unit: &'static str) -> Self {
        Self {
            numerator: numerator.into().to_string(),
            denominator: denominator.to_string(),
            unit,
        }
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct Formula<'a> {
    pub id: &'a str,
    pub version: &'a str,
}

impl<'a> Formula<'a> {
    pub(crate) fn versioned(name: &'a str) -> Self {
        let (id, version) = name.rsplit_once('/').expect("qualified versioned formula");
        Self { id, version }
    }
}

#[derive(Debug, Serialize)]
pub struct Input<'a> {
    pub name: &'static str,
    pub value: Quantity,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub contributions: Vec<Contribution<'a>>,
}

#[derive(Debug, Serialize)]
pub struct Contribution<'a> {
    pub layer: &'static str,
    pub value: Quantity,
    pub displayed: Option<&'a str>,
    pub claim: &'a str,
    pub verification: Support,
    pub applications: &'a [&'a str],
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RuleEvidence<'a> {
    pub rule_id: &'a str,
    pub verification: Support,
    /// Identifiers resolve in the response's exact pack.
    pub field_evidence: BTreeMap<&'a str, Vec<&'a str>>,
}

#[derive(Debug, Serialize)]
pub struct Limitation<'a> {
    pub code: &'static str,
    pub source: &'a str,
    pub message: &'a str,
}

fn pack_limitations(pack: &ValidatedPack) -> Vec<Limitation<'_>> {
    let pack = pack.pack();
    pack.data
        .limitations
        .iter()
        .map(|message| Limitation {
            code: "pack",
            source: &pack.manifest.digest,
            message,
        })
        .collect()
}

#[derive(Debug, Serialize)]
pub struct Metric<'a> {
    pub value: Quantity,
    pub formula: Formula<'a>,
    pub inputs: Vec<Input<'a>>,
    pub verification: Support,
    pub evidence: RuleEvidence<'a>,
    pub limitations: Vec<Limitation<'a>>,
}

fn spell_crit_metric<'a>(
    resolved: ResolvedSpellCrit<'a>,
    character: &'a Character,
    pack: &'a ValidatedPack,
) -> Metric<'a> {
    let result = resolved.calculation;
    let rate = result
        .rule
        .basis_points_per_intellect
        .expect("calculated coefficient");
    let displayed = observed_intellect(character).and_then(|row| row.value.as_deref());
    let contributions = result
        .intellect_terms
        .into_iter()
        .map(|(layer, term)| Contribution {
            layer,
            value: Quantity::new(term.value.expect("calculated input"), 1, "points"),
            displayed,
            claim: term.evidence.claim,
            verification: term.evidence.support,
            applications: term.applications,
        })
        .collect();
    let field_evidence: BTreeMap<_, _> = resolved
        .rule
        .fields
        .iter()
        .map(|(field, claim)| (field.as_str(), claim.evidence()))
        .collect();
    let cited: BTreeSet<_> = field_evidence.values().flatten().copied().collect();
    let data = &pack.pack().data;
    let mut limitations = pack_limitations(pack);
    limitations.push(Limitation {
        code: "isolatedContribution",
        source: result.formula_version,
        message: "The result covers only the Intellect contribution to spell critical chance.",
    });
    limitations.push(Limitation {
        code: "observedFinal",
        source: resolved.revision_id,
        message: "The schema-1 final sheet reading has no independent capture attestation.",
    });
    if let Some(text) = resolved.rule.fields["limitations"]
        .value()
        .and_then(|value| value.as_str())
    {
        limitations.push(Limitation {
            code: "rule",
            source: &resolved.rule.id,
            message: text,
        });
    }
    for evidence in data
        .evidence
        .iter()
        .filter(|e| cited.contains(e.id.as_str()))
    {
        limitations.extend(evidence.limitations.iter().map(|message| Limitation {
            code: "evidence",
            source: &evidence.id,
            message,
        }));
    }
    Metric {
        value: Quantity::new(
            result.spell_crit_basis_points.numerator,
            result.spell_crit_basis_points.denominator.get(),
            "basisPoints",
        ),
        formula: Formula::versioned(result.formula_version),
        inputs: vec![
            Input {
                name: "intellect",
                value: Quantity::new(result.intellect_points, 1, "points"),
                contributions,
            },
            Input {
                name: "coefficient",
                value: Quantity::new(
                    rate.numerator,
                    rate.denominator.get(),
                    "basisPointsPerIntellectPoint",
                ),
                contributions: vec![],
            },
        ],
        verification: result.support,
        evidence: RuleEvidence {
            rule_id: &resolved.rule.id,
            verification: result.rule.evidence.support,
            field_evidence,
        },
        limitations,
    }
}

/// Use the identity of the loaded revision independently of the request. The
/// caller can serialize the response while the request, revision and pack live.
pub fn calculate<'a>(
    request: &'a Request,
    loaded_revision_id: &'a str,
    character: &'a Character,
    pack: &'a ValidatedPack,
) -> Response<'a> {
    let unavailable = |gap| Response::unavailable(Some(request), gap);
    if request.schema_version != SCHEMA_VERSION {
        return unavailable(Gap::UnsupportedVersion);
    }
    if request.character_revision_id.trim().is_empty() || loaded_revision_id.trim().is_empty() {
        return unavailable(Gap::MissingRevisionIdentity);
    }
    if request.character_revision_id != loaded_revision_id {
        return unavailable(Gap::RevisionMismatch {
            loaded: loaded_revision_id,
        });
    }
    let digest = &pack.pack().manifest.digest;
    if request.pack_digest.trim().is_empty() {
        return unavailable(Gap::MissingPackDigest);
    }
    if request.pack_digest != *digest {
        return unavailable(Gap::PackDigestMismatch { loaded: digest });
    }
    let Some(id) = request
        .statistic
        .as_deref()
        .filter(|s| !s.trim().is_empty())
    else {
        return unavailable(Gap::MissingStatistic);
    };
    if id != crate::damage::SPELL_DAMAGE && !crate::composition::handles(id) {
        return unavailable(Gap::UnsupportedStatistic);
    }
    let observed = match request.basis.as_deref().filter(|s| !s.trim().is_empty()) {
        Some("observedFinal") => true,
        Some("calculatedComponents") => false,
        None => return unavailable(Gap::MissingBasis),
        Some(_) => return unavailable(Gap::UnsupportedBasis),
    };
    let outcome = if id == crate::damage::SPELL_DAMAGE {
        match crate::damage::calculate(request, observed, character, pack) {
            Ok(trace) => Outcome::Damage(Box::new(trace)),
            Err(gap) => Outcome::Unavailable {
                gaps: vec![Gap::Damage(gap)],
                limitations: pack_limitations(pack),
            },
        }
    } else if request.cast.is_some() {
        return unavailable(Gap::Damage(crate::damage::Gap::UnexpectedCast));
    } else if id == INTELLECT_SPELL_CRIT && observed {
        let revision = CharacterRevision {
            id: loaded_revision_id,
            document: character,
            observed_build: request.observed_build.as_ref(),
        };
        match stat_inputs::resolve_spell_crit(revision, pack) {
            Ok(resolved) => Outcome::Calculated(spell_crit_metric(resolved, character, pack)),
            Err(gap) => Outcome::Unavailable {
                gaps: vec![Gap::Resolution(gap)],
                limitations: pack_limitations(pack),
            },
        }
    } else {
        Outcome::Statistics {
            statistics: crate::composition::evaluate(id, observed, request, character, pack),
            limitations: pack_limitations(pack),
        }
    };
    Response {
        schema_version: SCHEMA_VERSION,
        request: Some(request),
        outcome,
    }
}
