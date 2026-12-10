use forever_data::{Claim, Dataset, ValidatedPack, decode, generate, load_validated};
use forever_engine::{
    Character,
    calculation::{Request, calculate},
};
use serde_json::{Value, json};
use std::process::Command;

const DIR: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../examples");
const RULE: &str = "fixture-ember-damage";
const EFFECT: &str = "fixture-ember-direct";

fn fixture() -> (Request, Character, ValidatedPack) {
    let request = decode(include_bytes!(
        "../../../examples/spell-damage/request.json"
    ))
    .unwrap();
    let profile: Value = decode(include_bytes!(
        "../../../examples/stat-composition/profile.json"
    ))
    .unwrap();
    let character = serde_json::from_value(profile["document"].clone()).unwrap();
    let pack = load_validated(include_bytes!("../../../examples/spell-damage/pack.json")).unwrap();
    (request, character, pack)
}

fn result(request: &Request, character: &Character, pack: &ValidatedPack) -> Value {
    serde_json::to_value(calculate(request, "fixture-revision-2", character, pack)).unwrap()
}

fn quantity(numerator: &str, denominator: &str, unit: &str) -> Value {
    json!({ "numerator": numerator, "denominator": denominator, "unit": unit })
}

fn edit_pack(
    request: &mut Request,
    pack: &ValidatedPack,
    edit: impl FnOnce(&mut Dataset),
) -> ValidatedPack {
    let mut data = pack.pack().data.clone();
    edit(&mut data);
    let revised = generate(data).unwrap();
    request.pack_digest = revised.manifest.digest.clone();
    revised.try_into().unwrap()
}

fn claim<'a>(data: &'a mut Dataset, id: &str, field: &str) -> &'a mut Claim {
    data.records
        .iter_mut()
        .find(|row| row.id == id)
        .unwrap()
        .fields
        .get_mut(field)
        .unwrap()
}

fn set(data: &mut Dataset, id: &str, field: &str, value: Value) {
    *claim(data, id, field) = Claim::Known {
        value,
        evidence: vec!["damage-example".into()],
    };
}

#[test]
fn cli_matches_hand_calculation_and_preserves_units() {
    let output = Command::new(env!("CARGO_BIN_EXE_forever-calc"))
        .args([
            format!("{DIR}/spell-damage/request.json"),
            format!("{DIR}/stat-composition/profile.json"),
            format!("{DIR}/spell-damage/pack.json"),
        ])
        .output()
        .unwrap();
    assert!(output.status.success());
    let cast: Value = decode(&output.stdout).unwrap();
    assert_eq!(cast["status"], "damage");
    assert_eq!(cast["abilityRank"], "fixture-ember-rank-1");
    assert_eq!(cast["rank"], 1);
    assert_eq!(cast["school"], "fire");
    assert_eq!(cast["verification"], "synthetic");
    assert_eq!(
        cast["formula"],
        json!({"id": "direct-spell-damage", "version": "v1"})
    );

    // General = 1 + 3. Fire adds 2 once. 11.5 + (6 × 2/5) = 13.9.
    assert_eq!(cast["spellPower"]["value"], quantity("6", "1", "points"));
    assert_eq!(cast["spellPowerStatistic"], "fireSpellPower");
    assert_eq!(cast["spellPower"]["basis"], "derived");
    assert_eq!(
        cast["coefficient"],
        quantity("2", "5", "damagePerCastPerSpellPowerPoint")
    );
    assert_eq!(cast["baseDamage"], quantity("23", "2", "damagePerCast"));
    assert_eq!(
        cast["spellPowerDamage"],
        quantity("12", "5", "damagePerCast")
    );
    assert_eq!(cast["exactDamage"], quantity("139", "10", "damagePerCast"));
    assert_eq!(cast["damage"], quantity("13", "1", "damagePerCast"));
    assert_eq!(cast["rounding"], "floorFinal");
    assert_eq!(cast["resourceCost"], quantity("3", "1", "manaPerCast"));
    assert_eq!(
        cast["evidence"]["fixture-ember-damage/coefficient"],
        json!(["damage-example"])
    );

    let (request, character, pack) = fixture();
    assert_eq!(cast, result(&request, &character, &pack));
}

#[test]
fn observed_school_power_matches_composition_and_has_the_expected_slope() {
    let (mut request, mut character, pack) = fixture();
    request.basis = Some("observedFinal".into());
    let cast = result(&request, &character, &pack);
    assert_eq!(cast["spellPower"]["basis"], "observed");
    assert_eq!(cast["exactDamage"], quantity("139", "10", "damagePerCast"));

    // Lowering school power by 2.5 lowers damage by exactly 1 and leaves mana cost independent.
    let fire = character
        .observations
        .iter()
        .position(|row| row.label == "Fire spell power")
        .unwrap();
    character.observations[fire].value = Some("3.5".into());
    let unrounded = edit_pack(&mut request, &pack, |data| {
        set(data, RULE, "rounding", json!("none"))
    });
    let cast = result(&request, &character, &unrounded);
    assert_eq!(cast["exactDamage"], quantity("129", "10", "damagePerCast"));
    assert_eq!(cast["damage"], cast["exactDamage"]);
    assert_eq!(cast["resourceCost"], quantity("3", "1", "manaPerCast"));

    character.observations[fire].value = Some("6.5".into());
    request.pack_digest = pack.pack().manifest.digest.clone();
    let cast = result(&request, &character, &pack);
    // 11.5 + 2.6 = 14.1. Flooring the two inputs separately would give 13.
    assert_eq!(cast["exactDamage"], quantity("141", "10", "damagePerCast"));
    assert_eq!(cast["damage"], quantity("14", "1", "damagePerCast"));

    character.observations[fire].value = Some("0".into());
    let cast = result(&request, &character, &pack);
    assert_eq!(cast["exactDamage"], cast["baseDamage"]);

    character
        .observations
        .retain(|row| row.label != "Fire spell power");
    let cast = result(&request, &character, &pack);
    assert_eq!(
        cast["gaps"][0]["detail"]["detail"]["code"],
        "missingObservation"
    );
}

#[test]
fn rejects_unsupported_casts_and_units() {
    let (mut request, mut character, pack) = fixture();
    request.cast.as_mut().unwrap().ability_rank = "fixture-ember-rank-2".into();
    assert_eq!(
        result(&request, &character, &pack)["gaps"][0]["detail"]["code"],
        "unsupportedRank"
    );
    request.cast.as_mut().unwrap().ability_rank = "fixture-ember-rank-1".into();
    request.cast.as_mut().unwrap().target = "otherTarget".into();
    assert_eq!(
        result(&request, &character, &pack)["gaps"][0]["detail"]["code"],
        "unsupportedTarget"
    );
    request.cast.as_mut().unwrap().target = "unmitigatedSingleTarget".into();
    character.level = Some(2);
    assert_eq!(
        result(&request, &character, &pack)["gaps"][0]["detail"]["code"],
        "unsupportedScope"
    );
    character.level = Some(1);

    let periodic = edit_pack(&mut request, &pack, |data| {
        set(data, EFFECT, "kind", json!("periodic"))
    });
    assert_eq!(
        result(&request, &character, &periodic)["gaps"][0]["detail"]["code"],
        "unsupportedEffect"
    );
    let multiple = edit_pack(&mut request, &pack, |data| {
        let mut extra = data
            .records
            .iter()
            .find(|row| row.id == EFFECT)
            .unwrap()
            .clone();
        extra.id = "second-effect".into();
        data.records.push(extra);
        set(data, "second-effect", "index", json!(1));
    });
    assert_eq!(
        result(&request, &character, &multiple)["gaps"][0]["detail"]["code"],
        "multipleEffects"
    );
    let unit = edit_pack(&mut request, &pack, |data| {
        set(data, RULE, "coefficientUnit", json!("percent"))
    });
    assert_eq!(
        result(&request, &character, &unit)["gaps"][0]["detail"]["detail"]["code"],
        "unsupportedUnits"
    );
}

#[test]
fn unresolved_claims_remain_gaps() {
    let (mut request, character, pack) = fixture();
    let missing = edit_pack(&mut request, &pack, |data| {
        *claim(data, EFFECT, "value") = Claim::Unknown {
            reason: "No fixed base damage claim".into(),
            evidence: vec![],
        };
    });
    assert_eq!(
        result(&request, &character, &missing)["gaps"][0]["detail"]["detail"],
        json!({"code": "unknownClaim", "detail": {"rule": EFFECT, "field": "value"}})
    );
    let conflict = edit_pack(&mut request, &pack, |data| {
        *claim(data, RULE, "coefficient") = serde_json::from_value(json!({
            "state": "conflicting",
            "reason": "Two synthetic alternatives",
            "alternatives": [
                {"value": {"numerator": 2, "denominator": 5}, "evidence": ["damage-example"]},
                {"value": {"numerator": 3, "denominator": 5}, "evidence": ["example"]}
            ]
        }))
        .unwrap();
    });
    assert_eq!(
        result(&request, &character, &conflict)["gaps"][0]["detail"]["detail"],
        json!({"code": "conflictingClaim", "detail": {"rule": RULE, "field": "coefficient"}})
    );
}

#[test]
fn provisional_results_require_opt_in_and_cannot_claim_verification() {
    let (mut request, character, pack) = fixture();
    request.basis = Some("observedFinal".into());
    // Exercise classification using estimates in a test-only wowf pack.
    let provisional = edit_pack(&mut request, &pack, |data| {
        data.build.product = "wowf".into();
        for evidence in &mut data.evidence {
            evidence.build = Some(data.build.clone());
        }
        set(data, RULE, "verification", json!("provisional"));
    });
    request.observed_build = Some(provisional.pack().manifest.build.clone());
    assert_eq!(
        result(&request, &character, &provisional)["gaps"][0]["detail"]["code"],
        "provisionalRequiresOptIn"
    );
    request.cast.as_mut().unwrap().allow_provisional = true;
    assert_eq!(
        result(&request, &character, &provisional)["verification"],
        "provisional"
    );

    let claimed_verified = edit_pack(&mut request, &provisional, |data| {
        set(data, RULE, "verification", json!("verified"))
    });
    assert_eq!(
        result(&request, &character, &claimed_verified)["gaps"][0]["detail"]["detail"]["code"],
        "invalidEvidence"
    );
}
