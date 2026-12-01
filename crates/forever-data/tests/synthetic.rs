//! Every character, rule and allocation in this file is an invented test case.
use forever_data::*;
use serde_json::{Value, json};
use std::collections::BTreeMap;

fn known(value: Value) -> Claim {
    Claim::Known {
        value,
        evidence: vec!["fixture-spec".into()],
    }
}
fn record(id: &str, kind: Kind, fields: Value) -> Record {
    Record {
        id: id.into(),
        kind,
        external: vec![],
        fields: fields
            .as_object()
            .unwrap()
            .iter()
            .map(|(k, v)| (k.clone(), known(v.clone())))
            .collect(),
    }
}
fn fixture() -> Dataset {
    let b = Build {
        product: "synthetic".into(),
        version: "0.0.0.1".into(),
        region: "lab".into(),
        locale: "und".into(),
        hotfix: Some("test".into()),
    };
    let scope = Scope {
        playability: "scope".into(),
        ability_rank: "rank".into(),
        budget: "budget".into(),
        trees: vec!["alpha".into(), "beta".into()],
    };
    let evidence = Evidence {
        id: "fixture-spec".into(),
        source: "test-author".into(),
        build: Some(b.clone()),
        locator: "tests/synthetic.rs".into(),
        method: "Author-defined test expectations".into(),
        method_version: "1".into(),
        verified_on: "2026-12-01".into(),
        conditions: "Synthetic test only".into(),
        limitations: vec!["No game evidence".into()],
        related: vec![],
        conflicts: vec![],
        tests: vec!["six_witnesses".into()],
        origin: Origin::OfficiallyDocumented {
            section: "Invented specification for this test product".into(),
        },
    };
    let mut records = vec![
        record("race", Kind::Race, json!({"name":"Example race"})),
        record("class", Kind::Class, json!({"name":"Example class"})),
        record("level", Kind::Level, json!({"level":9})),
        record(
            "scope",
            Kind::Playability,
            json!({"race":"race","class":"class","level":"level","allowed":true}),
        ),
        record(
            "ability",
            Kind::Ability,
            json!({"class":"class","name":"Example ability"}),
        ),
        record(
            "rank",
            Kind::AbilityRank,
            json!({"ability":"ability","rank":1}),
        ),
        record(
            "effect",
            Kind::Effect,
            json!({"rank":"rank","index":0,"kind":"directDamage","value":"0","unit":"fixture units"}),
        ),
        record(
            "alpha",
            Kind::Tree,
            json!({"class":"class","name":"Alpha","nodes":["alpha-base","alpha-upper"]}),
        ),
        record(
            "beta",
            Kind::Tree,
            json!({"class":"class","name":"Beta","nodes":["beta-base"]}),
        ),
        record(
            "budget",
            Kind::Budget,
            json!({"class":"class","level":"level","trees":["alpha","beta"],"points":5,"shared":true}),
        ),
    ];
    for (id, tree, index, points) in [
        ("alpha-low", "alpha", 0, 0),
        ("alpha-high", "alpha", 1, 2),
        ("beta-low", "beta", 0, 0),
    ] {
        records.push(record(
            id,
            Kind::Tier,
            json!({"tree":tree,"index":index,"pointsInTree":points,"counting":"lowerTiersInTree"}),
        ));
    }
    for (id, tree, tier, cap, requires) in [
        ("alpha-base", "alpha", "alpha-low", 3, vec![]),
        (
            "alpha-upper",
            "alpha",
            "alpha-high",
            1,
            vec!["beta-base-r1"],
        ),
        ("beta-base", "beta", "beta-low", 3, vec![]),
    ] {
        records.push(record(id,Kind::Node,json!({"name":id,"tree":tree,"tier":tier,"maxRank":cap,"requiresRanks":requires,"excludes":[]})));
        for rank in 1..=cap {
            records.push(record(
                &format!("{id}-r{rank}"),
                Kind::TalentRank,
                json!({"node":id,"rank":rank,"cost":1}),
            ))
        }
    }
    Dataset {
        schema: SCHEMA,
        pack_version: "test-1".into(),
        build: b,
        scope: Some(scope),
        observed_scope: None,
        sources: vec![Source {
            id: "test-author".into(),
            location: "tests/synthetic.rs".into(),
            revision: "original-1".into(),
            family: "test".into(),
            parents: vec![],
            rights: Rights {
                usage: Usage::Distributable,
                basis: "Original synthetic test inputs".into(),
                attribution: "Forever Theorycraft test authors".into(),
            },
        }],
        evidence: vec![evidence],
        records,
        dependencies: vec![],
        fixtures: decode(include_bytes!("fixtures/synthetic-witnesses.json")).unwrap(),
        limitations: vec!["Synthetic values only".into()],
    }
}
fn set(d: &mut Dataset, id: &str, key: &str, v: Claim) {
    d.records
        .iter_mut()
        .find(|r| r.id == id)
        .unwrap()
        .fields
        .insert(key.into(), v);
}
fn unresolved() -> Claim {
    Claim::Unknown {
        reason: "No qualifying observation".into(),
        evidence: vec![],
    }
}
fn has(d: &Dataset, field: &str, status: &str) -> bool {
    inspect(&generate(d.clone()).unwrap())
        .gaps
        .iter()
        .any(|g| g.field == field && g.status == status)
}

#[test]
fn six_witnesses() {
    let d = fixture();
    let p = generate(d.clone()).unwrap();
    let i = inspect(&p);
    assert!(!i.talent_ready);
    assert_eq!(i.gaps.len(), 1, "{:?}", i.gaps);
    assert_eq!(i.gaps[0].status, "synthetic");
    for idx in 0..6 {
        let mut broken = d.clone();
        broken.fixtures[idx].allocation = BTreeMap::new();
        assert!(
            inspect(&generate(broken).unwrap())
                .gaps
                .iter()
                .any(|g| g.field.starts_with("fixture/"))
        );
    }
    let mut missing = d.clone();
    missing.fixtures.clear();
    assert_eq!(
        inspect(&generate(missing).unwrap())
            .gaps
            .iter()
            .filter(|g| g.field.starts_with("fixture/"))
            .count(),
        6
    );
    let mut wrong_citation = d.clone();
    wrong_citation.fixtures[1].rules = vec!["rec/budget/shared".into()];
    assert!(has(&wrong_citation, "fixture/OverBudget", "unsupported"));
    let mut unknown = d;
    set(&mut unknown, "alpha-upper", "requiresRanks", unresolved());
    assert!(has(&unknown, "rec/alpha-upper/requiresRanks", "unknown"));
}
#[test]
fn canonical_generation_aliases_and_manifest() {
    let mut original = fixture();
    original.records[0].external.push(ExternalKey {
        source: "test-author".into(),
        table: "races".into(),
        key: "1".into(),
    });
    let expected = generate(original.clone()).unwrap();
    set(
        &mut original,
        "scope",
        "race",
        known(json!("@test-author/races/1")),
    );
    original.records.reverse();
    original.fixtures.reverse();
    original.scope.as_mut().unwrap().trees.reverse();
    let result = ingest(&bytes(&original).unwrap()).unwrap();
    assert_eq!(bytes(&result).unwrap(), bytes(&expected).unwrap());
    assert_eq!(load(&bytes(&result).unwrap()).unwrap(), expected);
    let mut altered = result;
    altered.manifest.records += 1;
    assert!(load(&bytes(&altered).unwrap()).is_err());
    let mut altered = expected;
    altered.data.limitations.push("uncited edit".into());
    assert!(load(&bytes(&altered).unwrap()).is_err());
}
#[test]
fn invalid_schema_duplicates_and_references() {
    assert!(decode::<Value>(br#"{"a":{"b":1,"b":2}}"#).is_err());
    assert!(decode::<Value>(b"1.01").is_err());
    let mut d = fixture();
    d.schema += 1;
    assert!(generate(d).is_err());
    let mut d = fixture();
    d.records[0].fields.remove("name");
    assert!(generate(d).is_err());
    let mut d = fixture();
    d.records.push(d.records[0].clone());
    assert!(generate(d).is_err());
    for id in ["race", "missing", "@test-author/missing/key"] {
        let mut d = fixture();
        set(&mut d, "scope", "class", known(json!(id)));
        assert!(generate(d).is_err());
    }
    let mut d = fixture();
    let key = ExternalKey {
        source: "test-author".into(),
        table: "ids".into(),
        key: "x".into(),
    };
    d.records[0].external.push(key.clone());
    d.records[1].external.push(key);
    assert!(generate(d).is_err());
    let mut d = fixture();
    set(
        &mut d,
        "alpha-base",
        "requiresRanks",
        known(json!(["alpha-upper-r1"])),
    );
    set(
        &mut d,
        "alpha-upper",
        "requiresRanks",
        known(json!(["alpha-base-r1"])),
    );
    assert!(generate(d).is_err());
    let mut d = fixture();
    set(&mut d, "alpha", "nodes", known(json!(["alpha-base"])));
    assert!(generate(d).is_err());
    let mut d = fixture();
    set(&mut d, "alpha-base-r1", "node", known(json!("beta-base")));
    assert!(generate(d).is_err());
}
#[test]
fn provenance_classes_conflicts_lineage_and_rights() {
    let mut d = fixture();
    let e = d.evidence[0].clone();
    for origin in [
        Origin::ClientDerived {
            table: "layout".into(),
            layout: "v1".into(),
            row: "1".into(),
            field: "mask".into(),
            unit: "bits".into(),
            reader: "test".into(),
            content_sha256: "11".repeat(32),
        },
        Origin::LiveGameVerified {
            observed_on: "2026-11-30".into(),
            capture: "synthetic control".into(),
            outcome: "observed zero".into(),
        },
        Origin::Estimated {
            assumption: "bounded".into(),
            bounds: "0..1".into(),
            expires: "next snapshot".into(),
        },
        Origin::ExternalImplementation {
            path: "test/port".into(),
        },
        Origin::Unknown {
            missing: "uncaptured".into(),
        },
    ] {
        d.evidence.push(Evidence {
            id: origin.label().into(),
            origin,
            ..e.clone()
        });
    }
    let mut child = d.sources[0].clone();
    child.id = "port".into();
    child.parents.push("test-author".into());
    d.sources.push(child);
    d.evidence
        .iter_mut()
        .find(|e| e.id == "externalImplementation")
        .unwrap()
        .source = "port".into();
    set(
        &mut d,
        "scope",
        "allowed",
        Claim::Known {
            value: json!(false),
            evidence: vec!["clientDerived".into(), "externalImplementation".into()],
        },
    );
    assert!(has(&d, "rec/scope/allowed", "unverified"));
    set(
        &mut d,
        "scope",
        "allowed",
        Claim::Known {
            value: json!(false),
            evidence: vec!["liveGameVerified".into()],
        },
    );
    assert!(!has(&d, "rec/scope/allowed", "unknown"));
    assert!(has(&d, "meta/scope", "unsupported"));
    set(&mut d, "effect", "value", unresolved());
    assert!(has(&d, "rec/effect/value", "unknown"));
    set(&mut d, "effect", "value", known(json!("0")));
    assert!(!has(&d, "rec/effect/value", "unknown"));
    d.evidence.push(Evidence {
        id: "dispute".into(),
        origin: Origin::ConflictingEvidence {
            discriminating_check: "Repeat with matching conditions".into(),
        },
        conflicts: vec!["liveGameVerified".into(), "externalImplementation".into()],
        ..e
    });
    set(
        &mut d,
        "effect",
        "value",
        Claim::Conflicting {
            reason: "Two reports disagree".into(),
            alternatives: vec![
                Alternative {
                    value: json!("0"),
                    evidence: vec!["liveGameVerified".into()],
                },
                Alternative {
                    value: json!("1"),
                    evidence: vec!["externalImplementation".into()],
                },
            ],
        },
    );
    assert!(has(&d, "rec/effect/value", "conflicting"));
    assert!(has(&d, "rec/scope/allowed", "conflicting"));
    let mut cycle = d.clone();
    cycle.sources[0].parents = vec!["port".into()];
    assert!(generate(cycle).is_err());
    for usage in [Usage::LocalOnly, Usage::ReferenceOnly] {
        let mut restricted = d.clone();
        restricted.sources[0].rights.usage = usage;
        assert!(generate(restricted).is_err());
    }
    let mut wrong = d.clone();
    wrong.evidence[0].build.as_mut().unwrap().hotfix = None;
    assert!(generate(wrong).is_err());
    let mut impossible = d;
    impossible.evidence[0].verified_on = "2026-02-31".into();
    assert!(generate(impossible).is_err());
}
#[test]
fn semantic_patch_reports_transitive_consumers_and_old_edges() {
    let mut d = fixture();
    let cost = "rec/alpha-base-r1/cost";
    let dependent = "rec/alpha-high/pointsInTree";
    d.dependencies.push(Dependency {
        input: cost.into(),
        consumer: dependent.into(),
    });
    let old = generate(d.clone()).unwrap();
    set(&mut d, "alpha-base-r1", "cost", known(json!(2)));
    d.dependencies.clear();
    d.pack_version = "test-2".into();
    d.records
        .push(record("unused", Kind::Race, json!({"name":"Unused"})));
    let new = generate(d.clone()).unwrap();
    let diff = compare(&old, &new).unwrap();
    assert!(diff.records.modified.contains(&"alpha-base-r1".into()));
    assert_eq!(diff.records.added, ["unused"]);
    assert!(diff.invalidated.contains(&"fixture/two-trees".into()));
    assert!(diff.added.iter().any(|k| k == "rec/unused"));
    assert!(diff.modified.iter().any(|k| k == cost));
    for field in [dependent, "fixture/move-one-point"] {
        assert!(diff.invalidated.iter().any(|k| k == field));
    }
    assert!(!diff.invalidated.iter().any(|k| k == "rec/race/name"));
    assert!(
        compare(&new, &old)
            .unwrap()
            .removed
            .contains(&"rec/unused".into())
    );
    d.evidence[0].method_version = "2".into();
    let provenance = compare(&new, &generate(d).unwrap()).unwrap();
    assert_eq!(provenance.modified, ["ev/fixture-spec"]);
    assert!(
        provenance
            .invalidated
            .iter()
            .any(|k| k == "rec/budget/points")
    );
}

#[test]
fn one_logical_scope_and_record_kind_changes() {
    for original in ["scope", "budget"] {
        let mut d = fixture();
        let mut other = d.records.iter().find(|r| r.id == original).unwrap().clone();
        other.id = "renamed".into();
        d.records.push(other);
        assert!(generate(d).is_err());
    }
    let mut d = fixture();
    d.records
        .push(record("unused", Kind::Race, json!({"name":"Example"})));
    let old = generate(d.clone()).unwrap();
    *d.records.last_mut().unwrap() = record("unused", Kind::Level, json!({"level":11}));
    let patch = compare(&old, &generate(d).unwrap()).unwrap();
    assert_eq!(patch.records.modified, ["unused"]);
    assert!(patch.records.added.is_empty() && patch.records.removed.is_empty());
}
