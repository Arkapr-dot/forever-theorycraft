use crate::{
    schema::{self, Form},
    validate::{acyclic, require},
    *,
};
use serde::Serialize;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

pub(crate) fn field(id: &str, key: &str) -> String {
    format!("rec/{id}/{key}")
}
type Facts = BTreeMap<String, Value>;
type Edges = BTreeMap<String, Vec<String>>;

fn graph(d: &Dataset) -> Result<(Facts, Edges)> {
    let mut facts = Facts::new();
    let mut edges = Edges::new();
    fn put<T: Serialize>(map: &mut Facts, key: String, v: &T) -> Result<()> {
        map.insert(key, serde_json::to_value(v).map_err(|e| e.to_string())?);
        Ok(())
    }
    put(&mut facts, "meta/build".into(), &d.build)?;
    put(&mut facts, "meta/version".into(), &d.pack_version)?;
    put(&mut facts, "meta/scope".into(), &d.scope)?;
    put(&mut facts, "meta/limitations".into(), &d.limitations)?;
    put(&mut facts, "meta/observedScope".into(), &d.observed_scope)?;
    if let Some(s) = &d.observed_scope {
        edges.insert(
            "meta/observedScope".into(),
            vec![
                format!("rec/{}", s.playability),
                format!("rec/{}", s.ability_rank),
            ],
        );
    }
    for s in &d.sources {
        let key = format!("source/{}", s.id);
        put(&mut facts, key.clone(), s)?;
        edges.insert(
            key,
            s.parents.iter().map(|p| format!("source/{p}")).collect(),
        );
    }
    for e in &d.evidence {
        let key = format!("ev/{}", e.id);
        put(&mut facts, key.clone(), e)?;
        let uses = edges.entry(key).or_default();
        uses.push(format!("source/{}", e.source));
        uses.extend(
            e.related
                .iter()
                .chain(&e.conflicts)
                .map(|p| format!("ev/{p}")),
        );
    }
    for r in &d.records {
        let record = format!("rec/{}", r.id);
        put(&mut facts, record.clone(), &(&r.kind, &r.external))?;
        edges
            .entry(record.clone())
            .or_default()
            .extend(r.external.iter().map(|k| format!("source/{}", k.source)));
        for &(name, form) in schema::fields(r.kind) {
            let Some(claim) = r.fields.get(name) else {
                continue;
            };
            let key = field(&r.id, name);
            put(&mut facts, key.clone(), claim)?;
            let uses = edges.entry(key).or_default();
            uses.push(record.clone());
            uses.extend(claim.evidence().iter().map(|e| format!("ev/{e}")));
            if matches!(form, Form::Ref(_) | Form::Refs(_)) {
                let values = match claim {
                    Claim::Known { value, .. } => vec![value],
                    Claim::Conflicting { alternatives, .. } => {
                        alternatives.iter().map(|a| &a.value).collect()
                    }
                    _ => vec![],
                };
                for v in values {
                    if let Some(id) = v.as_str() {
                        uses.push(format!("rec/{id}"))
                    }
                    if let Some(arr) = v.as_array() {
                        uses.extend(
                            arr.iter()
                                .filter_map(Value::as_str)
                                .map(|id| format!("rec/{id}")),
                        )
                    }
                }
            }
        }
    }
    for f in &d.fixtures {
        let key = format!("fixture/{}", f.id);
        put(&mut facts, key.clone(), f)?;
        let uses = edges.entry(key).or_default();
        uses.extend(f.rules.iter().cloned());
        uses.extend(f.evidence.iter().map(|id| format!("ev/{id}")));
        uses.push("meta/scope".into());
    }
    if let Some(s) = &d.scope {
        let scope_inputs = edges.entry("meta/scope".into()).or_default();
        let scoped = crate::coverage::scoped_ids(d, s);
        for r in d.records.iter().filter(|r| scoped.contains(&r.id)) {
            scope_inputs.push(format!("rec/{}", r.id));
            for name in r.fields.keys() {
                if r.kind != Kind::Effect || matches!(name.as_str(), "rank" | "kind") {
                    scope_inputs.push(field(&r.id, name));
                }
            }
        }
    }
    for link in &d.dependencies {
        edges
            .entry(link.consumer.clone())
            .or_default()
            .push(link.input.clone());
    }
    Ok((facts, edges))
}
pub(crate) fn validate_edges(d: &Dataset) -> Result<()> {
    let (facts, edges) = graph(d)?;
    for (consumer, inputs) in edges {
        require(
            facts.contains_key(&consumer),
            format!("unknown dependency consumer {consumer}"),
        )?;
        for input in inputs {
            require(
                consumer != input && facts.contains_key(&input),
                format!("unresolved dependency {consumer} <- {input}"),
            )?
        }
    }
    let mut declared = BTreeMap::new();
    for l in &d.dependencies {
        declared
            .entry(l.consumer.clone())
            .or_insert_with(Vec::new)
            .push(l.input.clone())
    }
    acyclic(&declared, "declared field dependencies")
}
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RecordChanges {
    pub added: Vec<String>,
    pub modified: Vec<String>,
    pub removed: Vec<String>,
}
#[derive(Debug, Serialize)]
pub struct Diff {
    pub records: RecordChanges,
    pub added: Vec<String>,
    pub removed: Vec<String>,
    pub modified: Vec<String>,
    pub invalidated: Vec<String>,
}
pub fn compare(old: &Pack, new: &Pack) -> Result<Diff> {
    let (a, ea) = graph(&old.data)?;
    let (b, eb) = graph(&new.data)?;
    let mut reverse = Edges::new();
    // Keep old edges too, so deleting an input or dropping a dependency still invalidates its consumers.
    for (consumer, inputs) in ea.iter().chain(eb.iter()) {
        for input in inputs {
            reverse
                .entry(input.clone())
                .or_default()
                .push(consumer.clone())
        }
    }
    let added: Vec<_> = b.keys().filter(|k| !a.contains_key(*k)).cloned().collect();
    let removed: Vec<_> = a.keys().filter(|k| !b.contains_key(*k)).cloned().collect();
    let modified: Vec<_> = a
        .iter()
        .filter(|(k, v)| {
            b.get(*k)
                .is_some_and(|other| other != *v || ea.get(*k) != eb.get(*k))
        })
        .map(|(k, _)| k.clone())
        .collect();
    let mut queue: Vec<_> = added
        .iter()
        .chain(&removed)
        .chain(&modified)
        .cloned()
        .collect();
    if old.data.build != new.data.build {
        queue.extend(b.keys().cloned());
        queue.extend(a.keys().cloned())
    }
    let mut invalid = BTreeSet::new();
    while let Some(key) = queue.pop() {
        if invalid.insert(key.clone()) {
            queue.extend(reverse.get(&key).into_iter().flatten().cloned())
        }
    }
    let old_ids: BTreeSet<_> = old.data.records.iter().map(|r| r.id.as_str()).collect();
    let new_ids: BTreeSet<_> = new.data.records.iter().map(|r| r.id.as_str()).collect();
    let changed_ids: BTreeSet<_> = added
        .iter()
        .chain(&removed)
        .chain(&modified)
        .filter_map(|path| path.strip_prefix("rec/")?.split('/').next())
        .filter(|id| old_ids.contains(id) && new_ids.contains(id))
        .map(str::to_owned)
        .collect();
    let records = RecordChanges {
        added: new_ids
            .difference(&old_ids)
            .map(|id| id.to_string())
            .collect(),
        removed: old_ids
            .difference(&new_ids)
            .map(|id| id.to_string())
            .collect(),
        modified: changed_ids.into_iter().collect(),
    };
    Ok(Diff {
        records,
        added,
        removed,
        modified,
        invalidated: invalid.into_iter().collect(),
    })
}
