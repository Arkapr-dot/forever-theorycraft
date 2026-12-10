use crate::{
    schema::{self, Form},
    *,
};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

pub(crate) fn require(ok: bool, why: impl Into<String>) -> Result<()> {
    if ok { Ok(()) } else { Err(why.into()) }
}
fn token(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 120
        && s.bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"._-".contains(&c))
}
fn nonempty(s: &str) -> bool {
    !s.trim().is_empty()
}
pub(crate) fn hex(s: &str, n: usize) -> bool {
    s.len() == n
        && s.bytes()
            .all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c))
}
fn keys<T: Ord>(v: &mut [T], what: &str) -> Result<()> {
    v.sort();
    require(
        !v.windows(2).any(|p| p[0] == p[1]),
        format!("duplicate {what}"),
    )
}
fn ids<'a>(items: impl Iterator<Item = &'a str>, what: &str) -> Result<BTreeSet<String>> {
    let mut result = BTreeSet::new();
    for id in items {
        require(
            token(id) && result.insert(id.into()),
            format!("duplicate or invalid {what} id: {id}"),
        )?
    }
    Ok(result)
}
fn date(s: &str) -> bool {
    let b = s.as_bytes();
    if b.len() != 10
        || b[4] != b'-'
        || b[7] != b'-'
        || !b
            .iter()
            .enumerate()
            .all(|(i, c)| i == 4 || i == 7 || c.is_ascii_digit())
    {
        return false;
    }
    let y = s[..4].parse::<u32>().unwrap_or(0);
    let m = s[5..7].parse::<u32>().unwrap_or(0);
    let d = s[8..].parse::<u32>().unwrap_or(0);
    let days = match m {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if y % 4 == 0 && (y % 100 != 0 || y % 400 == 0) => 29,
        2 => 28,
        _ => 0,
    };
    y > 0 && d > 0 && d <= days
}
fn build(b: &Build) -> Result<()> {
    require(
        matches!(b.product.as_str(), "wowf" | "synthetic")
            && token(&b.region)
            && token(&b.locale)
            && b.hotfix.as_deref().is_none_or(token),
        "invalid product, build context or hotfix",
    )?;
    let parts: Vec<_> = b.version.split('.').collect();
    require(
        parts.len() == 4
            && parts.iter().all(|p| {
                !p.is_empty() && p.bytes().all(|c| c.is_ascii_digit()) && p.parse::<u32>().is_ok()
            }),
        "expected an exact four-part build version",
    )
}
fn references(refs: &[String], known: &BTreeSet<String>, context: &str) -> Result<()> {
    for id in refs {
        require(known.contains(id), format!("unresolved {context}: {id}"))?
    }
    Ok(())
}
pub(crate) fn acyclic(edges: &BTreeMap<String, Vec<String>>, name: &str) -> Result<()> {
    // Kahn's algorithm bounds stack use even for deeply nested untrusted input.
    let mut remaining: BTreeMap<&str, usize> = BTreeMap::new();
    let mut children: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    for (node, parents) in edges {
        remaining.entry(node).or_default();
        for p in parents {
            remaining.entry(p).or_default();
            *remaining.entry(node).or_default() += 1;
            children.entry(p).or_default().push(node);
        }
    }
    let mut queue: Vec<_> = remaining
        .iter()
        .filter(|(_, count)| **count == 0)
        .map(|(id, _)| *id)
        .collect();
    let mut visited = 0;
    while let Some(node) = queue.pop() {
        visited += 1;
        for child in children.get(node).into_iter().flatten() {
            let n = remaining.get_mut(child).unwrap();
            *n -= 1;
            if *n == 0 {
                queue.push(child)
            }
        }
    }
    require(visited == remaining.len(), format!("cycle in {name}"))
}

fn provenance(d: &mut Dataset) -> Result<()> {
    let sources = ids(d.sources.iter().map(|s| s.id.as_str()), "source")?;
    let evidence = ids(d.evidence.iter().map(|e| e.id.as_str()), "evidence")?;
    let mut ancestry = BTreeMap::new();
    for s in &mut d.sources {
        require(
            nonempty(&s.location)
                && nonempty(&s.revision)
                && token(&s.family)
                && nonempty(&s.rights.basis)
                && nonempty(&s.rights.attribution),
            format!("incomplete source {}", s.id),
        )?;
        require(
            s.rights.usage == Usage::Distributable,
            format!(
                "source {} lacks redistribution clearance for these fields",
                s.id
            ),
        )?;
        keys(&mut s.parents, "source parent")?;
        references(&s.parents, &sources, "source parent")?;
        ancestry.insert(s.id.clone(), s.parents.clone());
    }
    acyclic(&ancestry, "source lineage")?;
    for e in &mut d.evidence {
        require(
            sources.contains(&e.source)
                && [&e.locator, &e.method, &e.method_version, &e.conditions]
                    .iter()
                    .all(|s| nonempty(s))
                && date(&e.verified_on),
            format!("incomplete evidence {}", e.id),
        )?;
        if let Some(b) = &e.build {
            build(b)?
        }
        for v in [&mut e.related, &mut e.conflicts] {
            keys(v, "evidence link")?;
            references(v, &evidence, "evidence")?;
            require(!v.contains(&e.id), "self-referential evidence")?
        }
        keys(&mut e.tests, "evidence test")?;
        keys(&mut e.limitations, "limitation")?;
        let details = serde_json::to_value(&e.origin).map_err(|e| e.to_string())?;
        require(
            details
                .as_object()
                .unwrap()
                .values()
                .all(|v| v.as_str().is_some_and(nonempty)),
            "missing evidence method detail",
        )?;
        match &e.origin {
            Origin::ClientDerived { content_sha256, .. } => require(
                e.build.is_some() && hex(content_sha256, 64),
                "client evidence requires build and content digest",
            )?,
            Origin::LiveGameVerified { observed_on, .. } => require(
                e.build.is_some() && date(observed_on) && observed_on <= &e.verified_on,
                "live evidence requires a build and applicable observation date",
            )?,
            Origin::ConflictingEvidence { .. } => require(
                e.conflicts.len() >= 2,
                "conflict requires two evidence references",
            )?,
            _ => (),
        }
    }
    Ok(())
}

type Kinds = BTreeMap<String, Kind>;
fn resolve(
    v: &mut String,
    k: Kind,
    records: &Kinds,
    aliases: &BTreeMap<String, String>,
) -> Result<()> {
    if v.starts_with('@') {
        *v = aliases
            .get(v)
            .ok_or_else(|| format!("unmapped external key {v}"))?
            .clone()
    }
    require(
        records.get(v) == Some(&k),
        format!("missing or wrong-kind {k:?} reference {v}"),
    )
}
pub(crate) fn decimal(s: &str) -> bool {
    let s = s.strip_prefix(['+', '-']).unwrap_or(s);
    let mut p = s.split('.');
    let a = p.next().unwrap_or("");
    let b = p.next();
    !a.is_empty()
        && a.bytes().all(|c| c.is_ascii_digit())
        && b.is_none_or(|x| !x.is_empty() && x.bytes().all(|c| c.is_ascii_digit()))
        && p.next().is_none()
}
fn value(
    v: &mut Value,
    form: Form,
    records: &Kinds,
    aliases: &BTreeMap<String, String>,
) -> Result<()> {
    use Form::*;
    let ok = match form {
        Ref(k) => {
            let Value::String(s) = v else {
                return Err("expected reference".into());
            };
            resolve(s, k, records, aliases)?;
            true
        }
        Refs(k) => {
            let mut refs: Vec<String> =
                serde_json::from_value(v.clone()).map_err(|_| "expected list of references")?;
            for s in &mut refs {
                resolve(s, k, records, aliases)?
            }
            keys(&mut refs, "record reference")?;
            *v = refs.into();
            true
        }
        Text => v.as_str().is_some_and(nonempty),
        Flag => v.is_boolean(),
        Count | Positive => v
            .as_u64()
            .is_some_and(|n| n <= u32::MAX as u64 && (!matches!(form, Positive) || n > 0)),
        Ratio => {
            v.as_object().is_some_and(|object| object.len() == 2)
                && v["numerator"].as_u64().is_some()
                && v["denominator"]
                    .as_u64()
                    .is_some_and(|n| n > 0 && u32::try_from(n).is_ok())
        }
        Steps => composition::valid_steps(v),
        Verification => matches!(v.as_str(), Some("verified" | "provisional" | "synthetic")),
        Decimal => v.as_str().is_some_and(decimal),
        Hash32 => v.as_str().is_some_and(|s| hex(s, 32)),
        DirectKind => matches!(
            v.as_str(),
            Some("directDamage" | "directHealing" | "periodic" | "absorb" | "other")
        ),
    };
    require(ok, "wrong field type, range or unit representation")
}
fn support(ids: &mut [String], ev: &BTreeMap<String, &Evidence>, b: &Build) -> Result<()> {
    keys(ids, "supporting evidence")?;
    require(!ids.is_empty(), "known value requires evidence")?;
    for id in ids {
        let e = ev.get(id).ok_or_else(|| format!("missing evidence {id}"))?;
        require(
            e.build.as_ref() == Some(b)
                && !matches!(
                    e.origin,
                    Origin::Unknown { .. } | Origin::ConflictingEvidence { .. }
                ),
            format!("inapplicable supporting evidence {id}"),
        )?;
    }
    Ok(())
}

pub(crate) fn normalize(d: &mut Dataset) -> Result<()> {
    require(
        d.schema == SCHEMA && token(&d.pack_version),
        "unsupported schema or invalid pack version",
    )?;
    build(&d.build)?;
    require(
        !d.records.is_empty() && !d.sources.is_empty() && !d.evidence.is_empty(),
        "pack must contain records, sources and evidence",
    )?;
    d.sources.sort_by(|a, b| a.id.cmp(&b.id));
    d.evidence.sort_by(|a, b| a.id.cmp(&b.id));
    d.records.sort_by(|a, b| a.id.cmp(&b.id));
    d.fixtures.sort_by(|a, b| a.id.cmp(&b.id));
    keys(&mut d.dependencies, "dependency")?;
    keys(&mut d.limitations, "pack limitation")?;
    provenance(d)?;
    ids(d.records.iter().map(|r| r.id.as_str()), "record")?;
    ids(d.fixtures.iter().map(|f| f.id.as_str()), "fixture")?;
    let ev: BTreeMap<_, _> = d.evidence.iter().map(|e| (e.id.clone(), e)).collect();
    let sources: BTreeSet<_> = d.sources.iter().map(|s| s.id.as_str()).collect();
    let kinds: Kinds = d.records.iter().map(|r| (r.id.clone(), r.kind)).collect();
    let mut aliases = BTreeMap::new();
    for r in &mut d.records {
        keys(&mut r.external, "external key")?;
        for key in &r.external {
            require(
                sources.contains(key.source.as_str())
                    && token(&key.table)
                    && !key.key.is_empty()
                    && key.key.len() <= 160
                    && key.key.bytes().all(|c| c.is_ascii_graphic() && c != b'/')
                    && aliases.insert(key.alias(), r.id.clone()).is_none(),
                format!("invalid or ambiguous external mapping {}", key.alias()),
            )?
        }
    }
    for r in &mut d.records {
        let spec = schema::fields(r.kind);
        require(
            r.fields
                .keys()
                .all(|field| spec.iter().any(|(name, _)| name == field)),
            format!(
                "{} requires exactly the schema fields; encode missing values as unknown",
                r.id
            ),
        )?;
        for &(name, form) in spec {
            let Some(claim) = r.fields.get_mut(name) else {
                if schema::optional(r.kind, name) {
                    continue;
                }
                return Err(format!("{}.{} missing", r.id, name));
            };
            let check = |v: &mut Value| {
                value(v, form, &kinds, &aliases).map_err(|e| format!("{}.{}: {e}", r.id, name))
            };
            match claim {
                Claim::Known { value, evidence } => {
                    check(value)?;
                    support(evidence, &ev, &d.build)?
                }
                Claim::Unknown { reason, evidence } => {
                    require(nonempty(reason), "unknown needs a reason")?;
                    keys(evidence, "evidence")?;
                    for id in evidence {
                        require(ev.contains_key(id), format!("missing evidence {id}"))?
                    }
                }
                Claim::Conflicting {
                    reason,
                    alternatives,
                } => {
                    require(
                        nonempty(reason) && alternatives.len() >= 2,
                        "conflict requires rival observations",
                    )?;
                    let mut values = BTreeSet::new();
                    let mut refs = BTreeSet::new();
                    for a in alternatives.iter_mut() {
                        check(&mut a.value)?;
                        support(&mut a.evidence, &ev, &d.build)?;
                        require(
                            values.insert(a.value.to_string()),
                            "identical conflict alternatives",
                        )?;
                        for id in &a.evidence {
                            require(
                                refs.insert(id.clone()),
                                "one observation supports both conflict alternatives",
                            )?
                        }
                    }
                    alternatives.sort_by_cached_key(|a| a.value.to_string());
                }
            }
        }
    }
    if let Some(s) = &mut d.observed_scope {
        resolve(&mut s.playability, Kind::Playability, &kinds, &aliases)?;
        resolve(&mut s.ability_rank, Kind::AbilityRank, &kinds, &aliases)?;
    }
    if let Some(s) = &mut d.scope {
        resolve(&mut s.playability, Kind::Playability, &kinds, &aliases)?;
        resolve(&mut s.ability_rank, Kind::AbilityRank, &kinds, &aliases)?;
        resolve(&mut s.budget, Kind::Budget, &kinds, &aliases)?;
        for t in &mut s.trees {
            resolve(t, Kind::Tree, &kinds, &aliases)?
        }
        keys(&mut s.trees, "scope tree")?;
        require(
            s.trees.len() >= 2,
            "hybrid scope requires at least two trees",
        )?;
    }
    for f in &mut d.fixtures {
        require(
            (f.case == Case::FixedTotalRespec) == f.baseline.is_some(),
            "only the fixed-total witness requires a baseline",
        )?;
        require(d.scope.is_some(), "fixture has no declared scope")?;
        support(&mut f.evidence, &ev, &d.build)?;
        keys(&mut f.rules, "fixture rule")?;
        require(
            !f.rules.is_empty(),
            "fixture requires specific rule references",
        )?;
        for id in f
            .allocation
            .keys()
            .chain(f.baseline.iter().flat_map(|b| b.keys()))
        {
            require(
                kinds.get(id) == Some(&Kind::Node),
                format!("fixture references missing node {id}"),
            )?;
        }
    }
    crate::coverage::check_structure(d)?;
    crate::diff::validate_edges(d)
}
