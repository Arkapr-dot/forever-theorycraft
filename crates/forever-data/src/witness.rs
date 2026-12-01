//! Check supplied witnesses for this small declared rule vocabulary during pack review.
//! This is an offline consistency check. It never searches for an allocation or applies talent effects.
use crate::{diff::field, *};
use std::collections::{BTreeMap, BTreeSet};

struct Witness<'a> {
    records: BTreeMap<&'a str, &'a Record>,
    nodes: BTreeSet<&'a str>,
    ranks: BTreeMap<&'a str, Vec<(&'a Record, u64, u64)>>,
    budget: &'a Record,
}
struct Outcome {
    violations: BTreeMap<Case, BTreeSet<String>>,
    spend: BTreeMap<String, u64>,
    tiers: BTreeSet<String>,
}
impl Witness<'_> {
    fn evaluate(&self, a: &BTreeMap<String, u32>) -> Result<Outcome> {
        let mut out = Outcome {
            violations: BTreeMap::new(),
            spend: BTreeMap::new(),
            tiers: BTreeSet::new(),
        };
        let mut by_tier: BTreeMap<(&str, u64), u64> = BTreeMap::new();
        let count = |id: &str| u64::from(a.get(id).copied().unwrap_or(0));
        for (id, &selected) in a {
            if !self.nodes.contains(id.as_str()) {
                return Err(format!("node outside scope: {id}"));
            }
            if selected == 0 {
                continue;
            }
            let n = self.records[id.as_str()];
            let tree = n.val("tree").unwrap().as_str().unwrap();
            let tier = self.records[n.val("tier").unwrap().as_str().unwrap()];
            if count(id) > n.val("maxRank").unwrap().as_u64().unwrap() {
                out.violations
                    .entry(Case::OverRank)
                    .or_default()
                    .insert(field(id, "maxRank"));
            }
            let used = self.ranks[id.as_str()]
                .iter()
                .filter(|(_, r, _)| *r <= count(id))
                .map(|(_, _, cost)| *cost)
                .sum::<u64>();
            *out.spend.entry(tree.into()).or_default() += used;
            *by_tier
                .entry((tree, tier.val("index").unwrap().as_u64().unwrap()))
                .or_default() += used;
            for req in n.val("requiresRanks").unwrap().as_array().unwrap() {
                let rank = self.records[req.as_str().unwrap()];
                if count(rank.val("node").unwrap().as_str().unwrap())
                    < rank.val("rank").unwrap().as_u64().unwrap()
                {
                    out.violations
                        .entry(Case::MissingPrerequisite)
                        .or_default()
                        .insert(field(id, "requiresRanks"));
                }
            }
            for ex in n.val("excludes").unwrap().as_array().unwrap() {
                if count(ex.as_str().unwrap()) > 0 {
                    return Err(format!("allocation violates exclusion on {id}"));
                }
            }
        }
        if out.spend.values().sum::<u64>() > self.budget.val("points").unwrap().as_u64().unwrap() {
            out.violations
                .entry(Case::OverBudget)
                .or_default()
                .insert(field(&self.budget.id, "points"));
        }
        for (id, &selected) in a {
            if selected == 0 {
                continue;
            }
            let n = self.records[id.as_str()];
            let tree = n.val("tree").unwrap().as_str().unwrap();
            let tier = self.records[n.val("tier").unwrap().as_str().unwrap()];
            let lower = by_tier
                .iter()
                .filter(|((t, i), _)| {
                    *t == tree && *i < tier.val("index").unwrap().as_u64().unwrap()
                })
                .map(|(_, v)| v)
                .sum::<u64>();
            if lower < tier.val("pointsInTree").unwrap().as_u64().unwrap() {
                out.violations
                    .entry(Case::LockedTier)
                    .or_default()
                    .insert(field(&tier.id, "pointsInTree"));
                out.tiers.insert(id.clone());
            }
        }
        Ok(out)
    }
}
pub(crate) fn check(d: &Dataset, scope: &Scope, selected: &BTreeSet<String>) -> Vec<Gap> {
    let records: BTreeMap<_, _> = d.records.iter().map(|r| (r.id.as_str(), r)).collect();
    let mut validator = Witness {
        budget: records[scope.budget.as_str()],
        nodes: BTreeSet::new(),
        ranks: BTreeMap::new(),
        records,
    };
    for id in selected {
        let r = validator.records[id.as_str()];
        match r.kind {
            Kind::Node => {
                validator.nodes.insert(r.id.as_str());
            }
            Kind::TalentRank => validator
                .ranks
                .entry(r.val("node").unwrap().as_str().unwrap())
                .or_default()
                .push((
                    r,
                    r.val("rank").unwrap().as_u64().unwrap(),
                    r.val("cost").unwrap().as_u64().unwrap(),
                )),
            _ => (),
        }
    }
    let mut issues = Vec::new();
    for case in [
        Case::LegalHybrid,
        Case::OverBudget,
        Case::OverRank,
        Case::MissingPrerequisite,
        Case::LockedTier,
        Case::FixedTotalRespec,
    ] {
        let matching: Vec<_> = d.fixtures.iter().filter(|f| f.case == case).collect();
        let fail = |why: &str| Gap {
            field: format!("fixture/{case:?}"),
            status: "unsupported".into(),
            reason: why.into(),
        };
        if matching.is_empty() {
            issues.push(fail("Missing allocation witness."));
            continue;
        }
        for f in matching {
            let result = (|| -> Result<bool> {
                let o = validator.evaluate(&f.allocation)?;
                let justified = f.rules.iter().all(|rule| {
                    let parts: Vec<_> = rule.split('/').collect();
                    if let ["rec", id, k] = parts.as_slice()
                        && selected.contains(*id)
                        && let Some(claim) = validator.records[id].fields.get(*k)
                    {
                        return claim
                            .evidence()
                            .iter()
                            .any(|e| f.evidence.iter().any(|id| id == e));
                    }
                    false
                });
                if !justified {
                    return Ok(false);
                }
                let cites = |reason: Case| {
                    o.violations
                        .get(&reason)
                        .is_some_and(|fields| f.rules.iter().any(|v| fields.contains(v)))
                };
                Ok(match case {
                    Case::LegalHybrid => {
                        o.violations.is_empty()
                            && o.spend.values().filter(|v| **v > 0).count() >= 2
                            && f.rules.contains(&field(&scope.budget, "shared"))
                    }
                    Case::FixedTotalRespec => {
                        let Some(before) = &f.baseline else {
                            return Ok(false);
                        };
                        let b = validator.evaluate(before)?;
                        b.violations.is_empty()
                            && b.spend != o.spend
                            && b.spend.values().sum::<u64>() == o.spend.values().sum::<u64>()
                            && o.violations.len() == 1
                            && cites(Case::LockedTier)
                            && o.tiers
                                .iter()
                                .any(|id| before.get(id).copied().unwrap_or(0) > 0)
                    }
                    _ => o.violations.len() == 1 && cites(case),
                })
            })();
            if !matches!(result, Ok(true)) {
                issues.push(fail(&format!(
                    "Witness {} does not substantiate its expected outcome and rule citations.",
                    f.id
                )))
            }
        }
    }
    issues
}
