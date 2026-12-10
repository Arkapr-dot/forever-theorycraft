//! Evaluate one revision against the ordered, scoped claims in its selected pack.
mod catalog;
pub(crate) mod number;
mod rules;

use self::number::Number;
use crate::{
    Character,
    calculation::{Formula, INTELLECT_SPELL_CRIT, Quantity, Request},
    spell_crit::{self, Support},
    stat_inputs,
};
pub use catalog::{STATS, Stat};
use forever_data::{
    Record, ValidatedPack,
    composition::{Layer, Stacking, Step},
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Inventory {
    /// Attests completeness, including the case of explicitly empty entries.
    pub claim: String,
    pub entries: Vec<Modifier>,
}

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Kind {
    Flat,
    Percent,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Modifier {
    pub id: String,
    pub layer: Layer,
    pub kind: Kind,
    pub unit: String,
    pub value: Option<String>,
    pub claim: String,
}

#[derive(Clone, Debug, Serialize)]
#[serde(tag = "code", content = "detail", rename_all = "camelCase")]
pub enum Failure<'a> {
    Resolution(stat_inputs::Gap<'a>),
    MissingObservation,
    ConflictingObservations,
    InvalidSheet(String),
    UnknownComponentStatistic,
    WrongObservationUnit,
    WrongObservationGroup,
    MissingInventory,
    MissingClaim,
    MissingModifierValue(&'a str),
    WrongModifierUnit(&'a str),
    DuplicateContribution(&'a str),
    UnappliedModifier(&'a str),
    OverlappingStages,
    WrongBaseOrUnit(&'a str),
    InapplicableScope,
    UnsupportedModel,
    InvalidNumber,
    ArithmeticRange,
    NegativeBandedInput,
    UnknownDependency(String),
    WrongDependencyUnit(&'static str),
    DependencyCycle(Vec<&'static str>),
    Dependency {
        statistic: &'static str,
        cause: Box<Failure<'a>>,
    },
}
impl<'a> From<stat_inputs::Gap<'a>> for Failure<'a> {
    fn from(g: stat_inputs::Gap<'a>) -> Self {
        Self::Resolution(g)
    }
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Reading<'a> {
    pub label: &'a str,
    pub displayed: &'a str,
    pub displayed_unit: &'a str,
    pub value: Quantity,
    pub verification: Support,
}

#[derive(Clone, Debug, Serialize)]
#[serde(tag = "status", rename_all = "camelCase")]
pub enum Comparison<'a> {
    Match {
        observed: Reading<'a>,
        delta: Quantity,
    },
    Discrepancy {
        observed: Reading<'a>,
        delta: Quantity,
    },
    Unavailable {
        gap: Failure<'a>,
    },
}

#[derive(Clone, Debug, Serialize)]
#[serde(tag = "operation", rename_all = "camelCase")]
pub enum Operation<'a> {
    Observation {
        reading: Reading<'a>,
    },
    Base {
        record: &'a str,
    },
    Modifiers {
        stacking: Stacking,
        layers: Vec<Layer>,
        inputs: Vec<&'a Modifier>,
    },
    Dependency {
        statistic: &'static str,
        input: Quantity,
        step: Step,
    },
    IntellectConversion {
        input: Quantity,
        coefficient: Quantity,
    },
    Floor,
}
#[derive(Clone, Debug, Serialize)]
pub struct Trace<'a> {
    #[serde(flatten)]
    pub operation: Operation<'a>,
    pub after: Quantity,
}
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StatValue<'a> {
    pub basis: &'static str,
    pub value: Quantity,
    pub formula: Option<Formula<'a>>,
    pub rule: Option<&'a str>,
    pub rule_verification: Option<Support>,
    pub verification: Support,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub inventory_claim: Option<&'a str>,
    /// Field locators and their evidence IDs resolve in the response's pack.
    pub evidence: BTreeMap<String, Vec<&'a str>>,
    pub limitations: BTreeSet<&'a str>,
    pub trace: Vec<Trace<'a>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub comparison: Option<Comparison<'a>>,
    #[serde(skip)]
    pub(crate) number: Number,
    #[serde(skip)]
    effects: BTreeSet<&'a str>,
    #[serde(skip)]
    effect_claims: BTreeSet<&'a str>,
    #[serde(skip)]
    bases: BTreeSet<&'a str>,
}

impl<'a> StatValue<'a> {
    fn new(stat: Stat, number: Number, basis: &'static str, verification: Support) -> Self {
        Self {
            basis,
            value: number.quantity(stat.unit),
            formula: None,
            rule: None,
            rule_verification: None,
            verification,
            inventory_claim: None,
            evidence: BTreeMap::new(),
            limitations: BTreeSet::new(),
            trace: vec![],
            comparison: None,
            number,
            effects: BTreeSet::new(),
            effect_claims: BTreeSet::new(),
            bases: BTreeSet::new(),
        }
    }
    fn trace(&mut self, n: Number, op: Operation<'a>) {
        self.number = n;
        self.value = n.quantity(self.value.unit);
        self.trace.push(Trace {
            operation: op,
            after: self.value.clone(),
        });
    }
    fn cite(&mut self, rec: &'a Record, pack: &'a ValidatedPack) {
        for (field, claim) in &rec.fields {
            let ids = claim.evidence();
            let evidence = &pack.pack().data.evidence;
            for id in &ids {
                let idx = evidence
                    .binary_search_by_key(id, |e| e.id.as_str())
                    .expect("validated evidence");
                self.limitations
                    .extend(evidence[idx].limitations.iter().map(String::as_str));
            }
            self.evidence.insert(format!("{}/{}", rec.id, field), ids);
        }
        if let Some(s) = rules::text(rec, "limitations") {
            self.limitations.insert(s);
        }
    }
    fn apply_modifiers(
        &mut self,
        inventory: &'a Inventory,
        layers: &[Layer],
        stacking: Stacking,
        synthetic: bool,
        groups: &mut BTreeSet<(Layer, Kind)>,
    ) -> Result<(), Failure<'a>> {
        if inventory.claim.trim().is_empty() {
            return Err(Failure::MissingClaim);
        }
        self.inventory_claim = Some(&inventory.claim);
        self.verification = self.verification.max(if synthetic {
            Support::Synthetic
        } else {
            Support::Provisional
        });
        let kind = match stacking {
            Stacking::Flat => Kind::Flat,
            _ => Kind::Percent,
        };
        for layer in layers {
            if !groups.insert((*layer, kind)) {
                return Err(Failure::OverlappingStages);
            }
        }
        let mut inputs: Vec<_> = inventory
            .entries
            .iter()
            .filter(|m| layers.contains(&m.layer) && m.kind == kind)
            .collect();
        inputs.sort_by_key(|m| &m.id);
        let mut sum = Number::ZERO;
        let mut product = Number::ONE;
        for m in &inputs {
            let id = m.id.trim();
            if id.is_empty() || m.claim.trim().is_empty() {
                return Err(Failure::MissingClaim);
            }
            if !self.effects.insert(id) {
                return Err(Failure::DuplicateContribution(id));
            }
            let claim = m.claim.trim();
            if !self.effect_claims.insert(claim) {
                return Err(Failure::DuplicateContribution(claim));
            }
            let unit = if kind == Kind::Percent {
                "%"
            } else {
                self.value.unit
            };
            if m.unit != unit {
                return Err(Failure::WrongModifierUnit(id));
            }
            let n = decimal(
                m.value
                    .as_deref()
                    .ok_or(Failure::MissingModifierValue(id))?,
            )?;
            if stacking == Stacking::MultiplyPercent {
                product = exact(product.mul(exact(Number::ONE.add(exact(n.percent())?))?))?;
            } else {
                sum = exact(sum.add(n))?
            }
        }
        let after = exact(match stacking {
            Stacking::Flat => self.number.add(sum),
            Stacking::AddPercent => self
                .number
                .mul(exact(Number::ONE.add(exact(sum.percent())?))?),
            Stacking::MultiplyPercent => self.number.mul(product),
        })?;
        self.trace(
            after,
            Operation::Modifiers {
                stacking,
                layers: layers.to_vec(),
                inputs,
            },
        );
        Ok(())
    }

    fn include(&mut self, child: &StatValue<'a>) -> Result<(), Failure<'a>> {
        self.verification = self.verification.max(child.verification);
        self.limitations.extend(&child.limitations);
        for base in &child.bases {
            if !self.bases.insert(base) {
                return Err(Failure::DuplicateContribution(base));
            }
        }
        for claim in &child.effect_claims {
            if !self.effect_claims.insert(claim) {
                return Err(Failure::DuplicateContribution(claim));
            }
        }
        for id in &child.effects {
            if !self.effects.insert(id) {
                return Err(Failure::DuplicateContribution(id));
            }
        }
        Ok(())
    }
}

#[derive(Clone, Debug, Serialize)]
#[serde(tag = "status", rename_all = "camelCase")]
pub enum StatResult<'a> {
    Available(StatValue<'a>),
    Unavailable {
        gap: Failure<'a>,
        #[serde(skip_serializing_if = "Option::is_none")]
        observed: Option<Reading<'a>>,
    },
}
pub type Statistics<'a> = BTreeMap<&'a str, StatResult<'a>>;

pub(crate) fn handles(id: &str) -> bool {
    id == "characterStats" || catalog::find(id).is_some()
}

struct Evaluation<'a> {
    request: &'a Request,
    character: &'a Character,
    pack: &'a ValidatedPack,
    observed: bool,
    active: Vec<&'static str>,
    cache: BTreeMap<&'static str, Result<StatValue<'a>, Failure<'a>>>,
}

pub(crate) fn evaluate<'a>(
    id: &str,
    observed: bool,
    request: &'a Request,
    character: &'a Character,
    pack: &'a ValidatedPack,
) -> Statistics<'a> {
    let mut ctx = Evaluation {
        request,
        character,
        pack,
        observed,
        active: vec![],
        cache: BTreeMap::new(),
    };
    if let Some(stat) = catalog::find(id) {
        let _ = ctx.get(stat);
    } else {
        for stat in STATS {
            let _ = ctx.get(*stat);
        }
    }
    let mut results = Statistics::new();
    for (id, result) in std::mem::take(&mut ctx.cache) {
        let row = match result {
            Ok(value) => StatResult::Available(value),
            Err(gap) => {
                let observed = if !ctx.observed && ctx.character.validate_context().is_ok() {
                    catalog::find(id)
                        .and_then(|stat| ctx.reading(stat).ok())
                        .map(|(_, reading)| reading)
                } else {
                    None
                };
                StatResult::Unavailable { gap, observed }
            }
        };
        results.insert(id, row);
    }
    if id == "characterStats" && !observed {
        for key in request
            .components
            .keys()
            .filter(|key| catalog::find(key).is_none())
        {
            results.insert(
                key,
                StatResult::Unavailable {
                    gap: Failure::UnknownComponentStatistic,
                    observed: None,
                },
            );
        }
    }
    results
}

fn decimal(s: &str) -> Result<Number, Failure<'static>> {
    Number::decimal(s).ok_or(Failure::InvalidNumber)
}
fn exact(n: Option<Number>) -> Result<Number, Failure<'static>> {
    n.ok_or(Failure::ArithmeticRange)
}

impl<'a> Evaluation<'a> {
    fn reading(&self, stat: Stat) -> Result<(Number, Reading<'a>), Failure<'a>> {
        let mut rows = self
            .character
            .observations
            .iter()
            .filter(|row| row.label.trim().eq_ignore_ascii_case(stat.label));
        let row = rows.next().ok_or(Failure::MissingObservation)?;
        if rows.next().is_some() {
            return Err(Failure::ConflictingObservations);
        }
        if row.group != stat.group {
            return Err(Failure::WrongObservationGroup);
        }
        let displayed = row.value.as_deref().ok_or(Failure::MissingObservation)?;
        let mut number = decimal(displayed)?;
        if row.unit == "%" && stat.unit == "basisPoints" {
            number = exact(number.mul(Number::HUNDRED))?;
        } else if row.unit != stat.unit {
            return Err(Failure::WrongObservationUnit);
        }
        // A manual reading is synthetic only when identified as such for this revision.
        let verification = if self
            .request
            .observed_build
            .as_ref()
            .is_some_and(|b| b.product == "synthetic")
        {
            Support::Synthetic
        } else {
            Support::Provisional
        };
        Ok((
            number,
            Reading {
                label: &row.label,
                displayed,
                displayed_unit: &row.unit,
                value: number.quantity(stat.unit),
                verification,
            },
        ))
    }

    fn get(&mut self, stat: Stat) -> Result<StatValue<'a>, Failure<'a>> {
        if let Some(v) = self.cache.get(stat.id) {
            return v.clone();
        }
        if let Some(pos) = self.active.iter().position(|&id| id == stat.id) {
            let mut path = self.active[pos..].to_vec();
            path.push(stat.id);
            return Err(Failure::DependencyCycle(path));
        }
        self.active.push(stat.id);
        let value = self.compute(stat);
        self.active.pop();
        self.cache.insert(stat.id, value.clone());
        value
    }

    fn dependency(&mut self, id: &str, unit: &str) -> Result<(Stat, StatValue<'a>), Failure<'a>> {
        let stat = catalog::find(id).ok_or_else(|| Failure::UnknownDependency(id.into()))?;
        if stat.unit != unit {
            return Err(Failure::WrongDependencyUnit(stat.id));
        }
        let value = self.get(stat).map_err(|cause| Failure::Dependency {
            statistic: stat.id,
            cause: Box::new(cause),
        })?;
        Ok((stat, value))
    }

    fn compute(&mut self, stat: Stat) -> Result<StatValue<'a>, Failure<'a>> {
        self.character
            .validate_context()
            .map_err(Failure::InvalidSheet)?;
        if self.observed && stat.id != INTELLECT_SPELL_CRIT {
            let (n, reading) = self.reading(stat)?;
            let mut v = StatValue::new(stat, n, "observed", reading.verification);
            v.limitations
                .insert("Manual sheet reading without independent capture attestation.");
            v.trace(n, Operation::Observation { reading });
            return Ok(v);
        }
        stat_inputs::check_build(
            self.character,
            self.request.observed_build.as_ref(),
            &self.pack.pack().manifest.build,
        )?;
        let mut value = if stat.id == INTELLECT_SPELL_CRIT {
            self.intellect_crit(stat)?
        } else {
            self.compose(stat)?
        };
        if !self.observed {
            value.comparison = Some(match self.reading(stat) {
                Ok((n, observed)) => match value.number.sub(n) {
                    Some(d) if d == Number::ZERO => Comparison::Match {
                        observed,
                        delta: d.quantity(stat.unit),
                    },
                    Some(d) => Comparison::Discrepancy {
                        observed,
                        delta: d.quantity(stat.unit),
                    },
                    None => Comparison::Unavailable {
                        gap: Failure::ArithmeticRange,
                    },
                },
                Err(gap) => Comparison::Unavailable { gap },
            });
        }
        Ok(value)
    }

    fn intellect_crit(&mut self, stat: Stat) -> Result<StatValue<'a>, Failure<'a>> {
        if !self.observed
            && let Some(entry) = self
                .request
                .components
                .get(stat.id)
                .and_then(|inv| inv.entries.first())
        {
            return Err(Failure::UnappliedModifier(&entry.id));
        }
        let (record, rule) = stat_inputs::spell_crit_rule(
            self.character,
            self.request.observed_build.as_ref(),
            self.pack,
        )?;
        let (_, input) = self.dependency("intellect", "points")?;
        let points = if self.observed {
            u32::try_from(
                spell_crit::sheet_intellect(self.character)
                    .map_err(stat_inputs::Gap::Calculation)?,
            )
            .ok()
        } else {
            input.number.points()
        }
        .ok_or(stat_inputs::Gap::Calculation(
            spell_crit::Gap::IntellectOutOfRange,
        ))?;
        let rate = rule
            .basis_points_per_intellect
            .expect("qualified conversion");
        let result =
            spell_crit::scale_intellect(points, rate).map_err(stat_inputs::Gap::Calculation)?;
        let n = exact(Number::ratio(
            result.numerator.into(),
            result.denominator.get().into(),
        ))?;
        let mut v = StatValue::new(stat, n, "derived", rule.evidence.support);
        v.include(&input)?;
        v.formula = Some(Formula::versioned(spell_crit::FORMULA));
        v.rule = Some(&record.id);
        v.rule_verification = Some(rule.evidence.support);
        v.cite(record, self.pack);
        let coefficient = exact(Number::ratio(
            rate.numerator.into(),
            rate.denominator.get().into(),
        ))?
        .quantity("basisPointsPerIntellectPoint");
        v.trace(
            n,
            Operation::IntellectConversion {
                input: input.value,
                coefficient,
            },
        );
        Ok(v)
    }

    fn compose(&mut self, stat: Stat) -> Result<StatValue<'a>, Failure<'a>> {
        if matches!(stat.id, "spellHitChance" | "healthRegen") {
            return Err(Failure::UnsupportedModel);
        }
        let rule = rules::select(&self.pack.pack().data, self.character, stat)?;
        let [model, base, ..] = rule.records;
        let start = decimal(rules::text(base, "value").expect("known decimal"))?;
        let mut v = StatValue::new(stat, start, "composed", rule.support);
        v.formula = rules::text(model, "formulaVersion").map(Formula::versioned);
        v.rule = Some(&model.id);
        v.rule_verification = Some(rule.support);
        for record in rule.records {
            v.cite(record, self.pack)
        }
        v.bases.insert(&base.id);
        v.trace(start, Operation::Base { record: &base.id });
        let inventory = self.request.components.get(stat.id);
        let mut groups = BTreeSet::new();
        let mut dependencies = BTreeSet::new();
        for step in rule.steps {
            match &step {
                Step::Floor {} => v.trace(v.number.floor(), Operation::Floor),
                Step::Modifiers { layers, stacking } => {
                    v.apply_modifiers(
                        inventory.ok_or(Failure::MissingInventory)?,
                        layers,
                        *stacking,
                        self.pack.pack().manifest.build.product == "synthetic",
                        &mut groups,
                    )?;
                }
                Step::Scaled { stat, unit, .. } | Step::Banded { stat, unit, .. } => {
                    let (dep, child) = self.dependency(stat, unit)?;
                    if !dependencies.insert(dep.id) {
                        return Err(Failure::DuplicateContribution(dep.id));
                    }
                    v.include(&child)?;
                    let x = child.number;
                    let term = match &step {
                        Step::Scaled { rate, .. } => exact(x.mul(decimal(rate)?))?,
                        Step::Banded {
                            threshold,
                            below,
                            above,
                            ..
                        } => {
                            if x.negative() {
                                return Err(Failure::NegativeBandedInput);
                            }
                            let k = decimal(threshold)?;
                            let excess = exact(x.sub(k))?;
                            if excess.negative() {
                                exact(x.mul(decimal(below)?))?
                            } else {
                                exact(
                                    exact(k.mul(decimal(below)?))?
                                        .add(exact(excess.mul(decimal(above)?))?),
                                )?
                            }
                        }
                        _ => unreachable!(),
                    };
                    let after = exact(v.number.add(term))?;
                    v.basis = "derived";
                    v.trace(
                        after,
                        Operation::Dependency {
                            statistic: dep.id,
                            input: child.value,
                            step,
                        },
                    );
                }
            }
        }
        if let Some(unused) = inventory.and_then(|l| {
            l.entries
                .iter()
                .find(|m| !groups.contains(&(m.layer, m.kind)))
        }) {
            return Err(Failure::UnappliedModifier(&unused.id));
        }
        Ok(v)
    }
}
