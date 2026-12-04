use forever_data::Build;
use forever_engine::spell_crit::{
    Evidence, Gap, Intellect, Points, Ratio, Rule, Scope, Support, calculate,
};
use forever_engine::{
    BuffState, CHARACTER_SCHEMA, Character, Observation, ObservationBasis, ObservationContext,
    StatGroup,
};

// Original fixture v1. Only the reference character's identity comes from the
// product decision. The build identifier, sheet reading, deltas and rate are synthetic.
fn build() -> Build {
    Build {
        product: "wowf".into(),
        version: "fixture-v03-00".into(),
        region: "unreported".into(),
        locale: "enUS".into(),
        hotfix: None,
    }
}

fn character() -> Character {
    Character {
        schema_version: CHARACTER_SCHEMA,
        name: "Gigglex Manaflex".into(),
        race: Some("Gnome".into()),
        class_name: Some("Mage".into()),
        level: Some(1),
        components: Default::default(),
        context: ObservationContext {
            region: None,
            locale: None,
            hotfix: None,
            game_build: Some("fixture-v03-00".into()),
            observed_on: None,
            buff_state: BuffState::Unknown,
            active_buffs: None,
            form: None,
            notes: None,
        },
        observations: vec![Observation {
            label: "Intellect".into(),
            group: StatGroup::Attributes,
            unit: "points".into(),
            value: Some("17.00".into()),
            basis: ObservationBasis::ObservedFinal,
        }],
    }
}

fn scope(build: &Build) -> Scope<'_> {
    Scope {
        build,
        race: "Gnome",
        class: "Mage",
        level: 1,
    }
}

fn evidence<'a>(scope: Scope<'a>, claim: &'a str) -> Evidence<'a> {
    Evidence {
        scope,
        claim,
        support: Support::Synthetic,
    }
}

fn ratio(numerator: u64, denominator: u32) -> Ratio {
    Ratio {
        numerator,
        denominator: denominator.try_into().unwrap(),
    }
}

fn rule(scope: Scope<'_>) -> Rule<'_> {
    Rule {
        basis_points_per_intellect: Some(ratio(3, 1)),
        evidence: evidence(scope, "fixture-v1/rate"),
    }
}

fn components(scope: Scope<'_>) -> Intellect<'_> {
    let points = |claim, value, applications: &'static [&'static str]| Points {
        value: Some(value),
        evidence: evidence(scope, claim),
        applications,
    };
    Intellect::FlatComponents {
        base: points("fixture-v1/base", 12, &["class-base"]),
        racial: points("fixture-v1/racial", 1, &["passive-A"]),
        gear: points("fixture-v1/gear", 5, &["slot-A", "slot-B"]),
        talents: points("fixture-v1/talents", 0, &[]),
        buffs: points("fixture-v1/buffs", -1, &["aura-A"]),
    }
}

#[test]
fn hand_calculation_and_trace() {
    let build = build();
    let scope = scope(&build);
    let sheet = character();
    let observed = || Intellect::ObservedFinal(evidence(scope, "fixture-v1/sheet:Intellect"));
    let result = calculate(&sheet, observed(), rule(scope)).unwrap();
    assert_eq!(result.spell_crit_basis_points, ratio(51, 1));
    assert_eq!(result.formula_version, "intellect-spell-crit/v1");
    assert_eq!(result.intellect_points, 17);
    assert_eq!(result.rule, rule(scope));
    assert_eq!(result.support, Support::Synthetic);
    assert_eq!(
        result.intellect_terms,
        [(
            "observed final",
            Points {
                value: Some(17),
                evidence: evidence(scope, "fixture-v1/sheet:Intellect"),
                applications: &[],
            }
        )]
    );
    assert_eq!(result, calculate(&sheet, observed(), rule(scope)).unwrap());
    let (basis, term) = result.intellect_terms[0];
    let rate = result.rule.basis_points_per_intellect.unwrap();
    println!(
        "{} · {:?} · {} · {} / {} / level {}",
        result.formula_version,
        result.support,
        scope.build.version,
        scope.race,
        scope.class,
        scope.level
    );
    println!(
        "{basis} [{}] × rate [{}]",
        term.evidence.claim, result.rule.evidence.claim
    );
    println!(
        "{} Intellect × {}/{} basis points per Intellect = {}/{} basis points",
        result.intellect_points,
        rate.numerator,
        rate.denominator,
        result.spell_crit_basis_points.numerator,
        result.spell_crit_basis_points.denominator
    );
}

#[test]
fn either_basis_counts_each_contribution_once() {
    let build = build();
    let scope = scope(&build);
    let mut sheet = character();
    // A conflicting manual reading is still stored. Component mode must ignore it.
    sheet.observations[0].value = Some("99".into());
    let result = calculate(&sheet, components(scope), rule(scope)).unwrap();
    assert_eq!(result.spell_crit_basis_points, ratio(51, 1)); // (12 + 1 + 5 + 0 - 1) × 3
    let terms: Vec<_> = result
        .intellect_terms
        .iter()
        .map(|(layer, term)| (*layer, term.value))
        .collect();
    assert_eq!(
        terms,
        [
            ("base", Some(12)),
            ("racial", Some(1)),
            ("gear", Some(5)),
            ("talents", Some(0)),
            ("buffs", Some(-1))
        ]
    );

    let mut duplicated = components(scope);
    if let Intellect::FlatComponents { racial, gear, .. } = &mut duplicated {
        gear.evidence = racial.evidence;
    }
    assert_eq!(
        calculate(&sheet, duplicated, rule(scope)),
        Err(Gap::DuplicateContribution("fixture-v1/racial"))
    );
}

#[test]
fn overlapping_effects_from_different_sources_and_unidentified_effects_are_gaps() {
    let build = build();
    let scope = scope(&build);
    for (ids, expected) in [
        (
            &["slot-B", "aura-A"][..],
            Gap::DuplicateContribution("slot-B"),
        ),
        (&[][..], Gap::MissingApplication("buffs")),
    ] {
        let mut input = components(scope);
        if let Intellect::FlatComponents { buffs, .. } = &mut input {
            buffs.applications = ids;
        }
        assert_eq!(calculate(&character(), input, rule(scope)), Err(expected));
    }
}

#[test]
fn absent_values_never_become_zero() {
    let build = build();
    let scope = scope(&build);
    let observed = || Intellect::ObservedFinal(evidence(scope, "fixture-v1/sheet:Intellect"));
    let mut sheet = character();
    sheet.observations[0].value = Some("0.00".into());
    assert_eq!(
        calculate(&sheet, observed(), rule(scope))
            .unwrap()
            .spell_crit_basis_points,
        ratio(0, 1)
    );
    sheet.observations[0].value = None;
    assert_eq!(
        calculate(&sheet, observed(), rule(scope)),
        Err(Gap::Missing("observed Intellect"))
    );
    sheet.observations.clear();
    assert_eq!(
        calculate(&sheet, observed(), rule(scope)),
        Err(Gap::Missing("observed Intellect"))
    );
    let mut incomplete = components(scope);
    if let Intellect::FlatComponents { talents, .. } = &mut incomplete {
        talents.value = None;
    }
    assert_eq!(
        calculate(&sheet, incomplete, rule(scope)),
        Err(Gap::Missing("talents"))
    );
    let mut no_rule = rule(scope);
    no_rule.basis_points_per_intellect = None;
    assert_eq!(
        calculate(&sheet, components(scope), no_rule),
        Err(Gap::Missing("coefficient"))
    );
}

#[test]
fn fractional_coefficient_stays_exact_and_overflow_returns_a_gap() {
    let build = build();
    let scope = scope(&build);
    let mut conversion = rule(scope);
    conversion.basis_points_per_intellect = Some(ratio(3, 2));
    let result = calculate(&character(), components(scope), conversion).unwrap();
    assert_eq!(result.spell_crit_basis_points, ratio(51, 2));
    conversion.basis_points_per_intellect = Some(ratio(u64::MAX, 1));
    assert_eq!(
        calculate(&character(), components(scope), conversion),
        Err(Gap::ContributionOutOfRange)
    );
}

#[test]
fn incompatible_scopes_and_unattributed_claims_are_gaps() {
    let build = build();
    let scope = scope(&build);
    let mut sheet = character();
    let changed = Build {
        hotfix: Some("fixture-hotfix".into()),
        ..build.clone()
    };
    let other = Scope {
        build: &changed,
        ..scope
    };
    assert_eq!(
        calculate(&sheet, components(other), rule(scope)),
        Err(Gap::MismatchedClaim("fixture-v1/base"))
    );
    for different in [
        Scope { level: 2, ..scope },
        Scope {
            class: "unknown",
            ..scope
        },
        Scope {
            race: "unknown",
            ..scope
        },
    ] {
        assert_eq!(
            calculate(&sheet, components(different), rule(different)),
            Err(Gap::ScopeMismatch)
        );
    }
    assert_eq!(
        calculate(
            &sheet,
            Intellect::ObservedFinal(evidence(scope, "")),
            rule(scope)
        ),
        Err(Gap::MissingClaim("observed final"))
    );
    for version in [None, Some("different-build".into())] {
        sheet.context.game_build = version;
        assert_eq!(
            calculate(&sheet, components(scope), rule(scope)),
            Err(Gap::ScopeMismatch)
        );
    }
}

#[test]
fn fractional_points_wrong_units_and_negative_totals_are_gaps() {
    let build = build();
    let scope = scope(&build);
    let mut sheet = character();
    let observed = || Intellect::ObservedFinal(evidence(scope, "fixture-v1/sheet:Intellect"));
    sheet.observations[0].unit = "%".into();
    assert_eq!(
        calculate(&sheet, observed(), rule(scope)),
        Err(Gap::UnsupportedSheetUnitOrPrecision)
    );
    sheet.observations[0].unit = "points".into();
    sheet.observations[0].value = Some("17.01".into());
    assert_eq!(
        calculate(&sheet, observed(), rule(scope)),
        Err(Gap::UnsupportedSheetUnitOrPrecision)
    );
    sheet.observations[0].value = Some("-1".into());
    assert_eq!(
        calculate(&sheet, observed(), rule(scope)),
        Err(Gap::IntellectOutOfRange)
    );
}

#[test]
fn evidence_labels_propagate_without_upgrading_manual_readings() {
    let build = build();
    let scope = scope(&build);
    let sheet = character();
    // Simulate resolver labels solely to test propagation. No game claim is registered.
    let mut resolved = components(scope);
    if let Intellect::FlatComponents {
        base,
        racial,
        gear,
        talents,
        buffs,
    } = &mut resolved
    {
        for term in [base, racial, gear, talents, buffs] {
            term.evidence.support = Support::VerifiedInputs;
        }
    }
    let mut conversion = rule(scope);
    for status in [
        Support::VerifiedInputs,
        Support::Provisional,
        Support::Synthetic,
    ] {
        conversion.evidence.support = status;
        assert_eq!(
            calculate(&sheet, resolved.clone(), conversion)
                .unwrap()
                .support,
            status
        );
    }
    conversion.evidence.support = Support::VerifiedInputs;
    let sheet_claim = Evidence {
        support: Support::VerifiedInputs,
        ..evidence(scope, "fixture-v1/sheet:Intellect")
    };
    assert_eq!(
        calculate(&sheet, Intellect::ObservedFinal(sheet_claim), conversion)
            .unwrap()
            .support,
        Support::Provisional
    );
    assert_eq!(
        calculate(&sheet, components(scope), conversion)
            .unwrap()
            .support,
        Support::Synthetic
    );
}
