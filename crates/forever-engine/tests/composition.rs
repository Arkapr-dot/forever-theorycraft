use forever_data::{
    Alternative, Claim, Dataset, Origin, Record, ValidatedPack, decode, generate, load_validated,
};
use forever_engine::{Character, calculation::calculate};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{path::Path, process::Command};

const DIR: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../examples/stat-composition"
);
const PACK: &[u8] = include_bytes!("../../../examples/stat-composition/pack.json");
const REQUEST: &[u8] = include_bytes!("../../../examples/stat-composition/request.json");
const PROFILE: &[u8] = include_bytes!("../../../examples/stat-composition/profile.json");

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Profile {
    revision_id: String,
    document: Character,
}

struct Example {
    request: Value,
    profile: Profile,
    pack: ValidatedPack,
}
impl Example {
    fn new() -> Self {
        Self {
            request: decode(REQUEST).unwrap(),
            profile: decode(PROFILE).unwrap(),
            pack: load_validated(PACK).unwrap(),
        }
    }
    fn stats(&self) -> Value {
        let request = serde_json::from_value(self.request.clone()).unwrap();
        let response = calculate(
            &request,
            &self.profile.revision_id,
            &self.profile.document,
            &self.pack,
        );
        let wire = serde_json::to_value(response).unwrap();
        assert_eq!(wire["status"], "statistics");
        wire["statistics"].clone()
    }
    fn edit(&mut self, f: impl FnOnce(&mut Dataset)) {
        let mut d = self.pack.pack().data.clone();
        f(&mut d);
        self.pack = generate(d).unwrap().try_into().unwrap();
        self.request["packDigest"] = json!(self.pack.pack().manifest.digest);
    }
}
fn rec<'a>(data: &'a mut Dataset, id: &str) -> &'a mut Record {
    data.records.iter_mut().find(|r| r.id == id).unwrap()
}
fn field<'a>(d: &'a mut Dataset, id: &str, key: &str) -> &'a mut Value {
    match rec(d, id).fields.get_mut(key).unwrap() {
        Claim::Known { value, .. } => value,
        _ => panic!("expected known field"),
    }
}
fn quantity(row: &Value, n: &str, d: &str, unit: &str) {
    assert_eq!(
        row["value"],
        json!({"numerator":n,"denominator":d,"unit":unit})
    );
}
fn gap<'a>(row: &'a Value, code: &str) -> &'a Value {
    assert_eq!(row["status"], "unavailable");
    assert!(row.get("value").is_none());
    assert_eq!(row["gap"]["code"], code);
    &row["gap"]["detail"]
}

#[test]
fn full_sheet_matches_hand_computed_totals_including_independent_regen_and_schools() {
    let stats = Example::new().stats();
    assert_eq!(stats.as_object().unwrap().len(), 30);
    for (id, n, d, unit) in [
        ("strength", "10", "1", "points"),
        ("agility", "10", "1", "points"),
        ("stamina", "12", "1", "points"),
        ("intellect", "16", "1", "points"),
        ("spirit", "10", "1", "points"),
        ("maximumHealth", "53", "1", "points"),
        ("maximumMana", "76", "1", "points"),
        ("spiritManaRegen", "3", "2", "manaPerSecond"),
        ("independentManaRegen", "1", "2", "manaPerSecond"),
        ("manaRegen", "2", "1", "manaPerSecond"),
        ("manaRegenWhileCasting", "7", "8", "manaPerSecond"),
        ("intellectSpellCritContribution", "40", "1", "basisPoints"),
        ("spellCritChance", "145", "1", "basisPoints"),
        ("spellHitBonus", "25", "1", "basisPoints"),
        ("spellPower", "4", "1", "points"),
        ("fireSpellPower", "6", "1", "points"),
        ("dodge", "325", "2", "basisPoints"),
        ("armor", "30", "1", "points"),
    ] {
        quantity(&stats[id], n, d, unit);
        assert_eq!(stats[id]["verification"], "synthetic")
    }
    for school in ["arcane", "fire", "frost", "holy", "nature", "shadow"] {
        quantity(
            &stats[format!("{school}SpellPower")],
            if school == "fire" { "6" } else { "4" },
            "1",
            "points",
        );
        if school != "holy" {
            quantity(
                &stats[format!("{school}Resistance")],
                if school == "arcane" { "3" } else { "0" },
                "1",
                "points",
            )
        }
    }
    for id in ["healthRegen", "spellHitChance"] {
        gap(&stats[id], "unsupportedModel");
    }
    assert_eq!(stats["healthRegen"]["observed"]["displayed"], "0.33");
    assert_eq!(stats["intellect"]["basis"], "composed");
    assert_eq!(stats["maximumMana"]["basis"], "derived");
    assert_eq!(
        stats["maximumMana"]["formula"],
        json!({"id":"stat-composition","version":"v1"})
    );
    let comparison = &stats["intellect"]["comparison"];
    assert_eq!(comparison["status"], "discrepancy");
    assert_eq!(comparison["observed"]["displayed"], "17.00");
    assert_eq!(comparison["delta"]["numerator"], "-1");
    assert_eq!(stats["dodge"]["comparison"]["status"], "match");
    assert_eq!(
        stats["dodge"]["comparison"]["observed"]["displayedUnit"],
        "%"
    );
    assert_eq!(
        stats["intellect"]["evidence"]["model-intellect/steps"],
        json!(["example"])
    );
    assert_eq!(
        stats["intellectSpellCritContribution"]["evidence"]["gnome-mage-1-crit/coefficient"],
        json!(["coefficient"])
    );
}

#[test]
fn observed_mode_ignores_every_modifier_and_uses_only_unambiguous_readings() {
    let mut e = Example::new();
    e.request["basis"] = json!("observedFinal");
    e.request["components"]["intellect"]["entries"][0]["value"] = json!("999");
    let mut ambiguous = e
        .profile
        .document
        .observations
        .iter()
        .find(|r| r.label == "Spell critical strike")
        .unwrap()
        .clone();
    ambiguous.label = "Critical strike".into();
    e.profile
        .document
        .observations
        .retain(|r| r.label != "Spell critical strike");
    e.profile.document.observations.push(ambiguous);
    let s = e.stats();
    quantity(&s["intellect"], "17", "1", "points");
    quantity(
        &s["intellectSpellCritContribution"],
        "85",
        "2",
        "basisPoints",
    );
    quantity(&s["healthRegen"], "33", "100", "healthPerSecond");
    assert_eq!(s["intellect"]["basis"], "observed");
    assert_eq!(s["intellect"]["trace"].as_array().unwrap().len(), 1);
    gap(&s["spellCritChance"], "missingObservation");
    // Strict hotfix checks still govern formulas. Reading back a sheet requires no formula.
    e.request["observedBuild"]["hotfix"] = Value::Null;
    let s = e.stats();
    quantity(&s["intellect"], "17", "1", "points");
    assert_eq!(
        gap(&s["intellectSpellCritContribution"], "resolution")["code"],
        "missingBuildContext"
    );
}

#[test]
fn percentages_order_rounding_and_talent_inputs_are_explicit() {
    let mut e = Example::new();
    let trace = e.stats()["intellect"]["trace"].clone();
    assert_eq!(
        trace
            .as_array()
            .unwrap()
            .iter()
            .map(|t| t["after"]["numerator"].as_str().unwrap())
            .collect::<Vec<_>>(),
        ["10", "13", "78", "15", "16"]
    );
    assert_eq!(trace[2]["after"]["denominator"], "5");
    e.edit(|d| {
        field(d, "model-intellect", "steps")
            .as_array_mut()
            .unwrap()
            .swap(1, 2)
    });
    quantity(&e.stats()["intellect"], "83", "5", "points");
    let mut e = Example::new();
    let entries = e.request["components"]["intellect"]["entries"]
        .as_array_mut()
        .unwrap();
    let mut second = entries[1].clone();
    second["id"] = json!("separate-effect");
    second["claim"] = json!("second-claim");
    second["value"] = json!("10");
    entries.push(second);
    quantity(&e.stats()["intellect"], "17", "1", "points");
    e.edit(|d| field(d, "model-intellect", "steps")[1]["stacking"] = json!("multiplyPercent"));
    quantity(&e.stats()["intellect"], "18", "1", "points");
    let mut talent = e.request["components"]["strength"]["entries"][0].clone();
    talent["layer"] = json!("talent");
    talent["id"] = json!("fixture-only-talent");
    talent["claim"] = json!("fixture-only-talent-rank");
    e.request["components"]["strength"]["entries"]
        .as_array_mut()
        .unwrap()
        .push(talent);
    quantity(&e.stats()["strength"], "11", "1", "points");
}

#[test]
fn empty_inventory_missing_values_units_and_unhandled_inputs_are_distinct() {
    let mut e = Example::new();
    e.request["components"]["intellect"]["entries"] = json!([]);
    quantity(&e.stats()["intellect"], "10", "1", "points");
    e.request["components"]
        .as_object_mut()
        .unwrap()
        .remove("intellect");
    let s = e.stats();
    gap(&s["intellect"], "missingInventory");
    assert_eq!(
        gap(&s["maximumMana"], "dependency")["statistic"],
        "intellect"
    );
    quantity(&s["maximumHealth"], "53", "1", "points");
    for (key, value, reason) in [
        ("value", Value::Null, "missingModifierValue"),
        ("unit", json!("manaPerSecond"), "wrongModifierUnit"),
        ("claim", json!(""), "missingClaim"),
        ("kind", json!("percent"), "unappliedModifier"),
    ] {
        let mut e = Example::new();
        e.request["components"]["strength"]["entries"][0][key] = value;
        gap(&e.stats()["strength"], reason);
    }
    e.request["components"]["typo"] = json!({"entries":[],"claim":"field-note"});
    gap(&e.stats()["typo"], "unknownComponentStatistic");
}

#[test]
fn duplicates_are_refused_within_a_stage_across_stages_and_across_dependencies() {
    let mut e = Example::new();
    let entries = e.request["components"]["intellect"]["entries"]
        .as_array_mut()
        .unwrap();
    entries.push(entries[0].clone());
    gap(&e.stats()["intellect"], "duplicateContribution");
    let mut e = Example::new();
    e.request["components"]["intellect"]["entries"][1]["id"] = json!("ring-intellect");
    gap(&e.stats()["intellect"], "duplicateContribution");
    let mut e = Example::new();
    let entries = e.request["components"]["strength"]["entries"]
        .as_array_mut()
        .unwrap();
    let mut alias = entries[0].clone();
    alias["id"] = json!("second-name-for-same-effect");
    entries.push(alias);
    gap(&e.stats()["strength"], "duplicateContribution");
    let mut e = Example::new();
    e.request["components"]["fireSpellPower"]["entries"][0]["id"] = json!("staff-general");
    let s = e.stats();
    gap(&s["fireSpellPower"], "duplicateContribution");
    quantity(&s["frostSpellPower"], "4", "1", "points");
    let mut e = Example::new();
    e.edit(|d| {
        let s = field(d, "model-strength", "steps").as_array_mut().unwrap();
        s.push(s[0].clone());
    });
    gap(&e.stats()["strength"], "overlappingStages");
    let mut e = Example::new();
    e.edit(|d|field(d,"model-manaRegen","steps").as_array_mut().unwrap().push(json!({"op":"scaled","stat":"manaRegenWhileCasting","unit":"manaPerSecond","rate":"1"})));
    gap(&e.stats()["manaRegen"], "duplicateContribution");
}

#[test]
fn banded_model_is_continuous_at_threshold_and_handles_exact_fractions() {
    for (base, n, d) in [
        ("8", "46", "1"),
        ("9", "47", "1"),
        ("10", "50", "1"),
        ("9.25", "191", "4"),
    ] {
        let mut e = Example::new();
        e.edit(|ds| *field(ds, "base-stamina", "value") = json!(base));
        quantity(&e.stats()["maximumHealth"], n, d, "points");
    }
}

#[test]
fn conflicting_claims_and_ambiguous_models_do_not_poison_other_stats() {
    let mut e = Example::new();
    e.edit(|d| {
        rec(d, "base-intellect").fields.insert(
            "value".into(),
            Claim::Conflicting {
                reason: "Fixture disagreement".into(),
                alternatives: vec![
                    Alternative {
                        value: json!("10"),
                        evidence: vec!["example".into()],
                    },
                    Alternative {
                        value: json!("11"),
                        evidence: vec!["coefficient".into()],
                    },
                ],
            },
        );
    });
    let s = e.stats();
    assert_eq!(
        gap(&s["intellect"], "resolution")["code"],
        "conflictingClaim"
    );
    gap(&s["spellCritChance"], "dependency");
    quantity(&s["armor"], "30", "1", "points");
    let mut e = Example::new();
    e.edit(|d| {
        let mut dup = rec(d, "model-armor").clone();
        dup.id = "rival-armor".into();
        d.records.push(dup)
    });
    assert_eq!(
        gap(&e.stats()["armor"], "resolution")["code"],
        "ambiguousRules"
    );
    let mut e = Example::new();
    e.edit(|d| {
        rec(d, "model-armor").fields.insert(
            "steps".into(),
            Claim::Unknown {
                reason: "Order unresolved".into(),
                evidence: vec![],
            },
        );
    });
    assert_eq!(
        gap(&e.stats()["armor"], "resolution")["code"],
        "unknownClaim"
    );
}

#[test]
fn cycles_and_dimension_errors_only_block_affected_nodes() {
    let mut e = Example::new();
    e.edit(|d| {
        field(d, "model-agility", "steps")
            .as_array_mut()
            .unwrap()
            .push(json!({"op":"scaled","stat":"armor","unit":"points","rate":"1"}))
    });
    let s = e.stats();
    let cause = gap(&s["agility"], "dependency");
    assert_eq!(
        cause["cause"]["detail"]["cause"],
        json!({"code":"dependencyCycle","detail":["agility","armor","agility"]})
    );
    gap(&s["dodge"], "dependency");
    quantity(&s["intellect"], "16", "1", "points");
    let mut e = Example::new();
    e.edit(|d| field(d, "model-armor", "steps")[0]["unit"] = json!("basisPoints"));
    gap(&e.stats()["armor"], "wrongDependencyUnit");
    e.edit(|d| field(d, "model-armor", "steps")[0]["stat"] = json!("unknown"));
    gap(&e.stats()["armor"], "unknownDependency");
}

#[test]
fn invalid_or_repeated_observations_only_affect_the_relevant_reading_or_comparison() {
    let mut e = Example::new();
    e.request["basis"] = json!("observedFinal");
    let row = e
        .profile
        .document
        .observations
        .iter()
        .find(|r| r.label == "Intellect")
        .unwrap()
        .clone();
    e.profile.document.observations.push(row);
    let s = e.stats();
    gap(&s["intellect"], "conflictingObservations");
    quantity(&s["strength"], "10", "1", "points");
    e.request["basis"] = json!("calculatedComponents");
    let s = e.stats();
    quantity(&s["intellect"], "16", "1", "points");
    assert_eq!(
        s["intellect"]["comparison"]["gap"]["code"],
        "conflictingObservations"
    );
}

#[test]
fn verified_rule_cannot_upgrade_manual_inventories_or_dependents() {
    let mut e = Example::new();
    e.edit(|d| {
        d.build.product = "wowf".into();
        for e in &mut d.evidence {
            e.build = Some(d.build.clone());
            e.origin = Origin::OfficiallyDocumented {
                section: "Test classification only".into(),
            };
        }
        for r in &mut d.records {
            if let Some(Claim::Known { value, .. }) = r.fields.get_mut("verification") {
                *value = json!("verified");
            }
        }
    });
    e.request["observedBuild"]["product"] = json!("wowf");
    let s = e.stats();
    for id in ["intellect", "maximumMana", "spellCritChance"] {
        assert_eq!(s[id]["ruleVerification"], "verifiedInputs");
        assert_eq!(s[id]["verification"], "provisional");
    }
    e.edit(|d| {
        d.evidence
            .iter_mut()
            .find(|e| e.id == "example")
            .unwrap()
            .origin = Origin::ExternalImplementation {
            path: "test-only".into(),
        }
    });
    assert_eq!(
        gap(&e.stats()["intellect"], "resolution")["code"],
        "invalidEvidence"
    );
}

#[test]
fn mismatched_build_scope_version_and_absent_models_are_explicit() {
    let mut e = Example::new();
    e.request["observedBuild"]["hotfix"] = json!("different");
    assert_eq!(
        gap(&e.stats()["maximumHealth"], "resolution")["code"],
        "incompatibleBuild"
    );
    let mut e = Example::new();
    e.profile.document.level = Some(2);
    assert_eq!(
        gap(&e.stats()["maximumMana"], "resolution")["code"],
        "missingRule"
    );
    let mut e = Example::new();
    e.edit(|d| *field(d, "model-strength", "formulaVersion") = json!("stat-composition/v2"));
    assert_eq!(
        gap(&e.stats()["strength"], "resolution")["code"],
        "unsupportedFormula"
    );
    e.edit(|d| *field(d, "model-strength", "base") = json!("base-armor"));
    gap(&e.stats()["strength"], "wrongBaseOrUnit");
    let mut e = Example::new();
    e.pack = load_validated(include_bytes!(
        "../../../examples/stat-calculation/pack.json"
    ))
    .unwrap();
    e.request["packDigest"] = json!(e.pack.pack().manifest.digest);
    assert_eq!(
        gap(&e.stats()["strength"], "resolution")["code"],
        "missingRule"
    );
}

#[test]
fn invalid_pack_steps_are_rejected_and_arithmetic_range_is_local() {
    for invalid in [
        json!({"op":"floorLater"}),
        json!({"op":"floor","assume":"default"}),
        json!({"op":"scaled","stat":"intellect","unit":"points","rate":"1e-3"}),
        json!({"op":"modifiers","stacking":"flat","layers":["buff","buff"]}),
    ] {
        let e = Example::new();
        let mut d = e.pack.pack().data.clone();
        *field(&mut d, "model-strength", "steps") = json!([invalid]);
        assert!(generate(d).is_err(), "unexpectedly accepted step {invalid}");
    }
    let mut e = Example::new();
    e.edit(|d| *field(d, "base-strength", "value") = json!("9007199254740993.125"));
    quantity(&e.stats()["strength"], "72057594037927953", "8", "points");
    e.edit(|d| *field(d, "base-strength", "value") = json!(i128::MAX.to_string()));
    let s = e.stats();
    gap(&s["strength"], "arithmeticRange");
    quantity(&s["spirit"], "10", "1", "points");
}

#[test]
fn cli_replays_the_complete_shared_response_byte_for_byte() {
    let run = || {
        Command::new(env!("CARGO_BIN_EXE_forever-calc"))
            .current_dir(Path::new(DIR))
            .args(["request.json", "profile.json", "pack.json"])
            .output()
            .unwrap()
    };
    let a = run();
    let b = run();
    assert!(a.status.success());
    assert!(a.stderr.is_empty());
    assert_eq!(a.stdout, b.stdout);
    let wire: Value = decode(&a.stdout).unwrap();
    assert_eq!(wire["statistics"], Example::new().stats());
}

#[test]
fn single_stat_cli_returns_its_dependency_closure_and_uses_gap_exit_status() {
    let dir = Path::new(DIR);
    let path = std::env::temp_dir().join(format!(
        "forever-composition-scalar-{}.json",
        std::process::id()
    ));
    let mut request: Value = decode(REQUEST).unwrap();
    let mut run = |id: &str| {
        request["statistic"] = json!(id);
        std::fs::write(&path, serde_json::to_vec(&request).unwrap()).unwrap();
        Command::new(env!("CARGO_BIN_EXE_forever-calc"))
            .arg(&path)
            .arg(dir.join("profile.json"))
            .arg(dir.join("pack.json"))
            .output()
            .unwrap()
    };
    let valid = run("maximumMana");
    let missing = run("healthRegen");
    std::fs::remove_file(path).unwrap();
    assert!(valid.status.success());
    let valid: Value = decode(&valid.stdout).unwrap();
    let stats = valid["statistics"].as_object().unwrap();
    assert_eq!(stats.len(), 2);
    quantity(&stats["intellect"], "16", "1", "points");
    quantity(&stats["maximumMana"], "76", "1", "points");
    assert_eq!(missing.status.code(), Some(2));
    let missing: Value = decode(&missing.stdout).unwrap();
    gap(&missing["statistics"]["healthRegen"], "unsupportedModel");
}
