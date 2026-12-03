use forever_data::{
    Build, Claim, Dataset, Kind, Record, ValidatedPack, bytes, generate, load_validated,
};
use forever_engine::{
    Character,
    spell_crit::{self, Support},
    stat_inputs::{CharacterRevision, Gap, ResolvedSpellCrit, resolve_spell_crit},
};
use serde_json::json;

// The CLI example and resolver tests use the same original synthetic records.
fn dataset() -> Dataset {
    forever_data::load(include_bytes!(
        "../../../examples/stat-calculation/pack.json"
    ))
    .unwrap()
    .data
}

fn sheet() -> Character {
    #[derive(serde::Deserialize)]
    struct Profile {
        document: Character,
    }

    forever_data::decode::<Profile>(include_bytes!(
        "../../../examples/stat-calculation/profile.json"
    ))
    .unwrap()
    .document
}

fn validated(data: Dataset) -> ValidatedPack {
    load_validated(&bytes(&generate(data).unwrap()).unwrap()).unwrap()
}

fn resolve<'a>(
    sheet: &'a Character,
    pack: &'a ValidatedPack,
    build: Option<&Build>,
) -> Result<ResolvedSpellCrit<'a>, Gap<'a>> {
    // The returned scope is drawn from the pack, so it never borrows the
    // caller's observed build. This helper uses the public revision input.
    resolve_spell_crit(
        CharacterRevision {
            id: "fixture-revision-1",
            document: sheet,
            observed_build: build,
        },
        pack,
    )
}

fn set_field(rule: &mut Record, field: &str, value: serde_json::Value) {
    let Claim::Known { value: current, .. } = rule.fields.get_mut(field).unwrap() else {
        panic!("expected known fixture claim");
    };
    *current = value;
}

#[test]
fn exact_trace_is_deterministic_and_does_not_add_the_aura_again() {
    let data = dataset();
    let mut reordered = data.clone();
    reordered.evidence.reverse();
    let pack = validated(data);
    let same_pack = validated(reordered);
    let sheet = sheet();
    let build = Some(&pack.pack().manifest.build);
    let result = resolve(&sheet, &pack, build).unwrap();
    assert_eq!(result, resolve(&sheet, &same_pack, build).unwrap());
    assert_eq!(result.revision_id, "fixture-revision-1");
    assert_eq!(result.pack_digest, pack.pack().manifest.digest);
    assert_eq!(result.rule.id, "gnome-mage-1-crit");
    assert_eq!(result.calculation.intellect_points, 17);
    assert_eq!(result.calculation.spell_crit_basis_points.numerator, 85);
    assert_eq!(
        result.calculation.spell_crit_basis_points.denominator.get(),
        2
    );
    assert_eq!(result.calculation.support, Support::Synthetic);
    assert_eq!(result.calculation.intellect_terms.len(), 1);
    assert!(
        result.calculation.intellect_terms[0]
            .1
            .applications
            .is_empty()
    );
}

#[test]
fn missing_intellect_and_wrong_sheet_units_are_gaps() {
    let pack = validated(dataset());
    let build = Some(&pack.pack().manifest.build);
    let mut sheet = sheet();
    sheet.observations[0].unit = "%".into();
    assert_eq!(
        resolve(&sheet, &pack, build),
        Err(Gap::Calculation(
            spell_crit::Gap::UnsupportedSheetUnitOrPrecision
        ))
    );
    sheet.observations.remove(0);
    assert_eq!(
        resolve(&sheet, &pack, build),
        Err(Gap::Calculation(spell_crit::Gap::Missing(
            "observed Intellect"
        )))
    );
}

#[test]
fn build_version_and_hotfix_must_match() {
    let pack = validated(dataset());
    let sheet = sheet();
    assert_eq!(resolve(&sheet, &pack, None), Err(Gap::MissingBuildContext));
    let mut build = pack.pack().manifest.build.clone();
    build.hotfix = None;
    assert_eq!(
        resolve(&sheet, &pack, Some(&build)),
        Err(Gap::MissingBuildContext)
    );
    build.hotfix = Some("fixture-b".into());
    assert_eq!(
        resolve(&sheet, &pack, Some(&build)),
        Err(Gap::IncompatibleBuild)
    );
    let mut sheet = sheet;
    sheet.context.game_build = Some("0.0.0.43".into());
    assert_eq!(
        resolve(&sheet, &pack, Some(&pack.pack().manifest.build)),
        Err(Gap::IncompatibleBuild)
    );
}

#[test]
fn invalid_units_and_formula_are_rejected() {
    for (field, value, gap) in [
        ("inputUnit", "%", Gap::UnsupportedUnits),
        ("outputUnit", "percentagePoints", Gap::UnsupportedUnits),
        (
            "formulaVersion",
            "intellect-spell-crit/v2",
            Gap::UnsupportedFormula,
        ),
    ] {
        let mut data = dataset();
        set_field(&mut data.records[0], field, json!(value));
        let pack = validated(data);
        assert_eq!(
            resolve(&sheet(), &pack, Some(&pack.pack().manifest.build)),
            Err(gap)
        );
    }
}

#[test]
fn overlapping_rules_are_ambiguous_even_with_identical_rates() {
    let mut data = dataset();
    let mut second = data.records[0].clone();
    second.id = "another-rule".into();
    data.records.push(second);
    let pack = validated(data);
    assert_eq!(
        resolve(&sheet(), &pack, Some(&pack.pack().manifest.build)),
        Err(Gap::AmbiguousRules(vec![
            "another-rule",
            "gnome-mage-1-crit"
        ]))
    );
}

#[test]
fn conflicting_rate_and_unknown_scope_block_calculation() {
    let mut data = dataset();
    data.records[0].fields.insert(
        "coefficient".into(),
        serde_json::from_value(json!({
            "state": "conflicting", "reason": "Two fixture rates", "alternatives": [
                {"value": {"numerator": 5, "denominator": 2}, "evidence": ["coefficient"]},
                {"value": {"numerator": 3, "denominator": 2}, "evidence": ["inputUnit"]}
            ]
        }))
        .unwrap(),
    );
    let pack = validated(data.clone());
    assert_eq!(
        resolve(&sheet(), &pack, Some(&pack.pack().manifest.build)),
        Err(Gap::ConflictingClaim {
            rule: "gnome-mage-1-crit",
            field: "coefficient"
        })
    );
    set_field(&mut data.records[0], "race", json!("Human"));
    let pack = validated(data);
    assert_eq!(
        resolve(&sheet(), &pack, Some(&pack.pack().manifest.build)),
        Err(Gap::MissingRule)
    );

    let mut data = dataset();
    data.records[0].fields.insert(
        "race".into(),
        Claim::Unknown {
            reason: "Scope has no fixture evidence".into(),
            evidence: vec![],
        },
    );
    let pack = validated(data);
    assert_eq!(
        resolve(&sheet(), &pack, Some(&pack.pack().manifest.build)),
        Err(Gap::UnknownClaim {
            rule: "gnome-mage-1-crit",
            field: "race"
        })
    );
}

#[test]
fn provisional_rules_propagate_and_verified_requires_qualified_evidence() {
    let mut data = dataset();
    // Exercise classification with a mock wowf identity, never a shipped rule.
    data.build.product = "wowf".into();
    for evidence in &mut data.evidence {
        evidence.build = Some(data.build.clone());
    }
    set_field(&mut data.records[0], "verification", json!("provisional"));
    let pack = validated(data.clone());
    let sheet = sheet();
    let result = resolve(&sheet, &pack, Some(&pack.pack().manifest.build)).unwrap();
    assert_eq!(result.calculation.support, Support::Provisional);

    set_field(&mut data.records[0], "verification", json!("verified"));
    let pack = validated(data.clone());
    assert!(matches!(
        resolve(&sheet, &pack, Some(&pack.pack().manifest.build)),
        Err(Gap::InvalidEvidence(_))
    ));

    for evidence in &mut data.evidence {
        evidence.origin = forever_data::Origin::OfficiallyDocumented {
            section: "Mock verified evidence".into(),
        };
    }
    let pack = validated(data);
    let result = resolve(&sheet, &pack, Some(&pack.pack().manifest.build)).unwrap();
    assert_eq!(
        result.calculation.rule.evidence.support,
        Support::VerifiedInputs
    );
    assert_eq!(result.calculation.support, Support::Provisional);
}

#[test]
fn rejects_malformed_coefficients_and_tampered_packs() {
    let mut data = dataset();
    let mut tampered = generate(data.clone()).unwrap();
    set_field(
        &mut tampered.data.records[0],
        "coefficient",
        json!({"numerator": 9, "denominator": 2}),
    );
    assert!(ValidatedPack::try_from(tampered).is_err());
    set_field(
        &mut data.records[0],
        "coefficient",
        json!({"numerator": 5, "denominator": 0}),
    );
    assert!(generate(data).is_err());
}

#[test]
fn bundled_v02_packs_and_schema_one_sheets_need_no_migration() {
    for original in [
        include_bytes!("../../../data/packs/wowf-us-71139.json").as_slice(),
        include_bytes!("../../../data/packs/wowf-warlock-71139.json").as_slice(),
    ] {
        let pack = load_validated(original).unwrap();
        assert_eq!(bytes(pack.pack()).unwrap(), original);
        assert!(
            !pack
                .pack()
                .data
                .records
                .iter()
                .any(|r| r.kind == Kind::StatConversion)
        );
        assert_eq!(resolve(&sheet(), &pack, None), Err(Gap::MissingRule));
    }
}
