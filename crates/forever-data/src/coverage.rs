use crate::{
    diff::field,
    schema,
    validate::{acyclic, require},
    *,
};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

impl Record {
    pub(crate) fn val(&self, k: &str) -> Option<&Value> {
        self.fields.get(k)?.value()
    }
    fn text(&self, k: &str) -> Option<&str> {
        self.val(k)?.as_str()
    }
    fn num(&self, k: &str) -> Option<u64> {
        self.val(k)?.as_u64()
    }
    fn refs(&self, k: &str) -> Option<Vec<&str>> {
        Some(
            self.val(k)?
                .as_array()?
                .iter()
                .filter_map(Value::as_str)
                .collect(),
        )
    }
}
type Index<'a> = BTreeMap<&'a str, &'a Record>;
fn index(d: &Dataset) -> Index<'_> {
    d.records.iter().map(|r| (r.id.as_str(), r)).collect()
}
pub(crate) fn check_structure(d: &Dataset) -> Result<()> {
    let records = index(d);
    let mut identities = BTreeSet::new();
    let mut playable_scopes = BTreeSet::new();
    let mut base_stats = BTreeSet::new();
    let mut budgets = BTreeSet::new();
    let mut prereqs = BTreeMap::new();
    for r in &d.records {
        let identity = match r.kind {
            Kind::TalentRank => r.text("node").zip(r.num("rank")),
            Kind::AbilityRank => r.text("ability").zip(r.num("rank")),
            Kind::Effect => r.text("rank").zip(r.num("index")),
            Kind::Tier => r.text("tree").zip(r.num("index")),
            Kind::Level => r.num("level").map(|v| ("", v)),
            _ => None,
        };
        if let Some((parent, n)) = identity {
            require(
                identities.insert((r.kind, parent, n)),
                format!("duplicate logical identity {} ({parent}, {n})", r.id),
            )?
        }
        match r.kind {
            Kind::Playability => {
                if let (Some(race), Some(class), Some(level)) =
                    (r.text("race"), r.text("class"), r.text("level"))
                {
                    require(
                        playable_scopes.insert((race, class, level)),
                        "duplicate playable scope",
                    )?;
                }
            }
            Kind::BaseStat => {
                if let (Some(scope), Some(stat)) = (r.text("scope"), r.text("stat")) {
                    require(
                        base_stats.insert((scope, stat)),
                        "duplicate base stat for the same scope",
                    )?;
                }
            }
            Kind::Budget => {
                if let (Some(class), Some(level), Some(trees)) =
                    (r.text("class"), r.text("level"), r.refs("trees"))
                {
                    require(
                        budgets.insert((class, level, trees)),
                        "duplicate budget for the same scope",
                    )?;
                }
            }
            _ => (),
        }
        if r.kind == Kind::DisplayedRange
            && let (Some(lo), Some(hi)) = (r.num("minimum"), r.num("maximum"))
        {
            require(lo <= hi, "displayed range endpoints are reversed")?
        }
        if r.kind == Kind::Tree
            && let Some(nodes) = r.refs("nodes")
        {
            for id in &nodes {
                require(
                    records[id].text("tree").is_none_or(|t| t == r.id),
                    "tree membership disagrees with node",
                )?
            }
            for node in d
                .records
                .iter()
                .filter(|n| n.kind == Kind::Node && n.text("tree") == Some(&r.id))
            {
                require(
                    nodes.contains(&node.id.as_str()),
                    "tree inventory omits a declared node",
                )?
            }
        }
        if r.kind == Kind::TalentRank
            && let (Some(node), Some(rank)) = (r.text("node"), r.num("rank"))
        {
            require(
                records[node].num("maxRank").is_none_or(|cap| rank <= cap),
                "talent rank exceeds its node cap",
            )?
        }
        if r.kind == Kind::Node {
            if let (Some(tree), Some(tier)) = (r.text("tree"), r.text("tier")) {
                require(
                    records[tier].text("tree").is_none_or(|t| t == tree),
                    "node tier belongs to a different tree",
                )?
            }
            if let Some(req) = r.refs("requiresRanks") {
                prereqs.insert(
                    r.id.clone(),
                    req.into_iter()
                        .filter_map(|id| records[id].text("node").map(str::to_string))
                        .collect(),
                );
            }
            require(
                !r.refs("excludes")
                    .unwrap_or_default()
                    .contains(&r.id.as_str()),
                "node excludes itself",
            )?;
        }
    }
    acyclic(&prereqs, "talent prerequisites")
}
fn gap(field: impl Into<String>, status: &str, reason: impl Into<String>) -> Gap {
    Gap {
        field: field.into(),
        status: status.into(),
        reason: reason.into(),
    }
}
pub(crate) fn scoped_ids(d: &Dataset, s: &Scope) -> BTreeSet<String> {
    let records = index(d);
    let mut selected = BTreeSet::from([
        s.playability.clone(),
        s.budget.clone(),
        s.ability_rank.clone(),
    ]);
    selected.extend(s.trees.clone());
    let mut stack: Vec<_> = selected.iter().cloned().collect();
    while let Some(id) = stack.pop() {
        let r = records[id.as_str()];
        for &(key, form) in schema::fields(r.kind) {
            let refs = match form {
                schema::Form::Ref(_) => r.text(key).into_iter().collect(),
                schema::Form::Refs(_) => r.refs(key).unwrap_or_default(),
                _ => continue,
            };
            for dep in refs {
                if selected.insert(dep.into()) {
                    stack.push(dep.into())
                }
            }
        }
    }
    for r in &d.records {
        if (r.kind == Kind::TalentRank && r.text("node").is_some_and(|id| selected.contains(id)))
            || (r.kind == Kind::Effect && r.text("rank") == Some(&s.ability_rank))
        {
            selected.insert(r.id.clone());
        }
    }
    selected
}

fn scope_gaps(d: &Dataset, s: &Scope, ids: &BTreeSet<String>) -> Vec<Gap> {
    let r = index(d);
    let mut out = Vec::new();
    let mut check = |ok: bool, reason: &str| {
        if !ok {
            out.push(gap("meta/scope", "unsupported", reason))
        }
    };
    let playable = r[s.playability.as_str()];
    let budget = r[s.budget.as_str()];
    let rank = r[s.ability_rank.as_str()];
    check(
        playable.val("allowed") == Some(&Value::Bool(true)),
        "The race, class and level are not verified playable together.",
    );
    check(
        budget.val("shared") == Some(&Value::Bool(true))
            && budget.text("class") == playable.text("class")
            && budget.text("level") == playable.text("level"),
        "The shared budget must cover this class and level.",
    );
    let declared: Vec<_> = s.trees.iter().map(String::as_str).collect();
    check(
        budget.refs("trees").as_deref() == Some(&declared[..]),
        "Budget trees must match the declared scope.",
    );
    check(
        rank.text("ability")
            .is_some_and(|a| r[a].text("class") == playable.text("class")),
        "Ability rank must belong to this class.",
    );
    check(
        d.records.iter().any(|e| {
            e.kind == Kind::Effect
                && e.text("rank") == Some(&s.ability_rank)
                && matches!(e.text("kind"), Some("directDamage" | "directHealing"))
        }),
        "Missing a ranked ability with a direct effect.",
    );
    for id in ids {
        let rec = r[id.as_str()];
        match rec.kind {
            Kind::Tree => {
                check(
                    s.trees.contains(id) && rec.text("class") == playable.text("class"),
                    "Cross-tree dependency extends outside the declared class or tree scope.",
                );
                check(
                    rec.refs("nodes").is_some_and(|nodes| !nodes.is_empty()),
                    "Missing tree node inventory.",
                );
            }
            Kind::Tier => check(
                rec.text("counting") == Some("lowerTiersInTree"),
                "Tier point-counting semantics are unavailable or unsupported.",
            ),
            Kind::Node => {
                let count = d
                    .records
                    .iter()
                    .filter(|v| v.kind == Kind::TalentRank && v.text("node") == Some(id))
                    .count();
                check(
                    rec.num("maxRank") == Some(count as u64),
                    "Rank inventory and cap disagree or a rank cost is missing.",
                );
            }
            _ => (),
        }
    }
    out
}

pub fn inspect(pack: &Pack) -> Inspection {
    let d = &pack.data;
    let ev: BTreeMap<_, _> = d.evidence.iter().map(|e| (e.id.as_str(), e)).collect();
    let disputed: BTreeSet<_> = d
        .evidence
        .iter()
        .flat_map(|e| e.conflicts.iter().map(String::as_str))
        .collect();
    let mut gaps = Vec::new();
    let mut coverage = BTreeMap::new();
    let mut blocking = BTreeSet::new();
    for r in &d.records {
        *coverage.entry(r.kind).or_default() += 1;
        for (k, c) in &r.fields {
            let issue = match c {
                Claim::Unknown { reason, .. } => Some(("unknown", reason.as_str())),
                Claim::Conflicting { reason, .. } => Some(("conflicting", reason.as_str())),
                Claim::Known { evidence, .. }
                    if evidence.iter().any(|id| {
                        disputed.contains(id.as_str()) || !ev[id.as_str()].conflicts.is_empty()
                    }) =>
                {
                    Some(("conflicting", "A supporting observation is disputed."))
                }
                Claim::Known { evidence, .. }
                    if !evidence.iter().any(|id| match ev[id.as_str()].origin {
                        Origin::OfficiallyDocumented { .. } | Origin::LiveGameVerified { .. } => {
                            true
                        }
                        Origin::ClientDerived { .. } => !schema::server_rule(r.kind, k),
                        _ => false,
                    }) =>
                {
                    Some((
                        "unverified",
                        "No applicable primary evidence for this field.",
                    ))
                }
                _ => None,
            };
            if let Some((status, reason)) = issue {
                gaps.push(gap(field(&r.id, k), status, reason));
                // Talent legality needs a ranked direct effect, not its damage formula or row index.
                if r.kind != Kind::Effect || matches!(k.as_str(), "kind" | "rank") {
                    blocking.insert(r.id.clone());
                }
            }
        }
    }
    let mut ready = false;
    if let Some(s) = &d.scope {
        let selected = scoped_ids(d, s);
        let mut issues = scope_gaps(d, s, &selected);
        if d.build.hotfix.is_none() {
            gaps.push(gap(
                "meta/scope",
                "unknown",
                "Talent scope has no identified hotfix snapshot.",
            ))
        }
        if selected.is_disjoint(&blocking) && issues.is_empty() {
            issues.extend(crate::witness::check(d, s, &selected));
        }
        ready = selected.is_disjoint(&blocking) && issues.is_empty() && d.build.product == "wowf";
        gaps.extend(issues);
    } else {
        gaps.push(gap(
            "meta/scope",
            "unavailable",
            "No complete hybrid talent scope or allocation rules are declared.",
        ))
    }
    if d.build.product == "synthetic" {
        gaps.push(gap(
            "meta/build",
            "synthetic",
            "Invented test input has no live-game coverage.",
        ))
    }
    gaps.sort();
    gaps.dedup();
    Inspection {
        manifest: pack.manifest.clone(),
        scope: d.scope.clone(),
        observed_scope: d.observed_scope.clone(),
        records: d.records.clone(),
        sources: d.sources.clone(),
        evidence: d.evidence.clone(),
        coverage,
        gaps,
        talent_ready: ready,
        limitations: d.limitations.clone(),
    }
}
