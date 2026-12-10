use forever_data::{Claim, Dataset, ValidatedPack, compare, decode, generate, load_validated};
use forever_engine::{
    Character,
    calculation::{Request, calculate},
};
use serde_json::{Value, json};
use std::process::Command;

const EXAMPLES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../examples");
const RULE: &str = "fixture-ember-rank-1-damage";

fn fixture() -> (Request, Character, ValidatedPack) {
    let request = decode(include_bytes!(
        "../../../examples/spell-range/ember-rank-1.json"
    ))
    .unwrap();
    let profile: Value = decode(include_bytes!(
        "../../../examples/stat-composition/profile.json"
    ))
    .unwrap();
    let character = serde_json::from_value(profile["document"].clone()).unwrap();
    let pack = load_validated(include_bytes!("../../../examples/spell-range/pack.json")).unwrap();
    (request, character, pack)
}

fn metrics(request: &Request, character: &Character, pack: &ValidatedPack) -> Value {
    let result = calculate(request, "fixture-revision-2", character, pack);
    let response = serde_json::to_value(result).unwrap();
    assert_eq!(response["status"], "damage");
    response["metrics"].clone()
}

fn quantity(numerator: &str, denominator: &str, unit: &str) -> Value {
    json!({ "status": "available", "numerator": numerator, "denominator": denominator, "unit": unit })
}

fn edited(
    request: &mut Request,
    pack: &ValidatedPack,
    edit: impl FnOnce(&mut std::collections::BTreeMap<String, Claim>),
) -> ValidatedPack {
    let mut data: Dataset = pack.pack().data.clone();
    edit(
        &mut data
            .records
            .iter_mut()
            .find(|row| row.id == RULE)
            .unwrap()
            .fields,
    );
    let revised = generate(data).unwrap();
    request.pack_digest = revised.manifest.digest.clone();
    revised.try_into().unwrap()
}

fn known(value: Value) -> Claim {
    Claim::Known {
        value,
        evidence: vec!["damage-example".into()],
    }
}

fn unknown() -> Claim {
    Claim::Unknown {
        reason: "Synthetic evidence gap".into(),
        evidence: vec![],
    }
}

fn cli(file: &str, status: i32) -> Value {
    let output = Command::new(env!("CARGO_BIN_EXE_forever-calc"))
        .args([
            format!("{EXAMPLES}/spell-range/{file}"),
            format!("{EXAMPLES}/stat-composition/profile.json"),
            format!("{EXAMPLES}/spell-range/pack.json"),
        ])
        .output()
        .unwrap();
    assert_eq!(
        output.status.code(),
        Some(status),
        "{}",
        String::from_utf8_lossy(&output.stdout)
    );
    serde_json::from_slice(&output.stdout).unwrap()
}

#[test]
fn cli_replays_multiple_ranks_and_schools_with_exact_units() {
    let ember_one = cli("ember-rank-1.json", 0);
    assert_eq!(ember_one["rank"], 1);
    assert_eq!(ember_one["school"], "fire");
    assert_eq!(ember_one["distribution"], "uniformInteger");
    assert_eq!(
        ember_one["formula"],
        json!({"id": "direct-spell-damage", "version": "v2"})
    );
    assert_eq!(ember_one["verification"], "synthetic");
    assert_eq!(
        ember_one["evidence"][format!("{RULE}/castTime")],
        json!(["damage-example"])
    );

    // Base rolls 9, 10, 11, 12 shift by 6 × 2/5, then floor to 11, 12, 13, 14.
    // The mean is 50/4, with units of damage per cast. Mana and seconds cancel casts.
    let m = &ember_one["metrics"];
    assert_eq!(m["minimumDamage"], quantity("11", "1", "damagePerCast"));
    assert_eq!(m["maximumDamage"], quantity("14", "1", "damagePerCast"));
    assert_eq!(m["expectedDamage"], quantity("25", "2", "damagePerCast"));
    assert_eq!(m["resourceCost"], quantity("3", "1", "manaPerCast"));
    assert_eq!(m["castTime"], quantity("3", "2", "secondsPerCast"));
    assert_eq!(m["damagePerMana"], quantity("25", "6", "damagePerMana"));
    assert_eq!(
        m["damagePerCastTime"],
        quantity("25", "3", "damagePerCastSecond")
    );

    let ember_two = cli("ember-rank-2.json", 0);
    assert_eq!(ember_two["ability"], ember_one["ability"]);
    assert_eq!(ember_two["rank"], 2);
    // Mean base 16 plus 6 × 3/8 is 73/4. The observed school total already includes general power.
    let m = &ember_two["metrics"];
    assert_eq!(m["minimumDamage"], quantity("65", "4", "damagePerCast"));
    assert_eq!(m["maximumDamage"], quantity("81", "4", "damagePerCast"));
    assert_eq!(m["expectedDamage"], quantity("73", "4", "damagePerCast"));
    assert_eq!(m["damagePerMana"], quantity("73", "20", "damagePerMana"));
    assert_eq!(
        m["damagePerCastTime"],
        quantity("73", "9", "damagePerCastSecond")
    );

    let flurry = cli("flurry-rank-1.json", 2);
    assert_eq!(flurry["school"], "frost");
    assert_eq!(flurry["spellPowerStatistic"], "frostSpellPower");
    let m = &flurry["metrics"];
    assert_eq!(m["minimumDamage"], quantity("6", "1", "damagePerCast"));
    assert_eq!(m["maximumDamage"], quantity("8", "1", "damagePerCast"));
    assert_eq!(m["expectedDamage"], quantity("7", "1", "damagePerCast"));
    assert_eq!(m["resourceCost"], quantity("0", "1", "manaPerCast"));
    assert_eq!(m["castTime"], quantity("0", "1", "secondsPerCast"));
    assert_eq!(m["damagePerMana"]["gap"]["code"], "zeroManaCost");
    assert_eq!(m["damagePerCastTime"]["gap"]["code"], "instantCast");
    assert!(m["damagePerCastTime"].get("numerator").is_none());
}

#[test]
fn missing_denominators_leave_damage_and_independent_efficiency_available() {
    let (mut request, character, pack) = fixture();
    let no_time = edited(&mut request, &pack, |fields| {
        fields.remove("castTime");
    });
    let m = metrics(&request, &character, &no_time);
    assert_eq!(
        m["castTime"]["gap"],
        json!({
            "code": "missingField", "detail": {"record": RULE, "field": "castTime"}
        })
    );
    assert_eq!(m["damagePerCastTime"]["gap"], m["castTime"]["gap"]);
    assert_eq!(m["damagePerMana"], quantity("25", "6", "damagePerMana"));

    // Optional schema claims still participate in canonical semantic comparison.
    let diff = serde_json::to_string(&compare(pack.pack(), no_time.pack()).unwrap()).unwrap();
    assert!(diff.contains(&format!("{RULE}/castTime")));

    let no_mana = edited(&mut request, &pack, |fields| {
        fields.insert("resourceCost".into(), unknown());
    });
    let m = metrics(&request, &character, &no_mana);
    assert_eq!(m["resourceCost"]["gap"]["detail"]["code"], "unknownClaim");
    assert_eq!(m["damagePerMana"]["gap"], m["resourceCost"]["gap"]);
    assert_eq!(
        m["damagePerCastTime"],
        quantity("25", "3", "damagePerCastSecond")
    );
    assert_eq!(m["expectedDamage"], quantity("25", "2", "damagePerCast"));
}

#[test]
fn unavailable_distribution_only_blocks_expectation_and_its_ratios() {
    let (mut request, character, pack) = fixture();
    for (model, expected) in [
        (unknown(), "resolution"),
        (known(json!("normal")), "unsupportedDistribution"),
    ] {
        let revised = edited(&mut request, &pack, |fields| {
            fields.insert("distribution".into(), model);
        });
        let m = metrics(&request, &character, &revised);
        assert_eq!(m["minimumDamage"], quantity("11", "1", "damagePerCast"));
        assert_eq!(m["maximumDamage"], quantity("14", "1", "damagePerCast"));
        assert_eq!(m["expectedDamage"]["gap"]["code"], expected);
        assert_eq!(m["damagePerMana"]["gap"], m["expectedDamage"]["gap"]);
    }

    let fractional = edited(&mut request, &pack, |fields| {
        fields.insert("baseMinimum".into(), known(json!("9.5")));
    });
    let m = metrics(&request, &character, &fractional);
    assert_eq!(
        m["expectedDamage"]["gap"]["code"],
        "nonintegerUniformBounds"
    );
}

#[test]
fn invalid_or_missing_damage_inputs_preserve_cost_and_cast_time() {
    let (mut request, mut character, pack) = fixture();
    let reversed = edited(&mut request, &pack, |fields| {
        fields.insert("baseMinimum".into(), known(json!("13")));
    });
    let m = metrics(&request, &character, &reversed);
    assert_eq!(m["minimumDamage"]["gap"]["code"], "reversedDamageRange");
    assert_eq!(m["maximumDamage"]["gap"]["code"], "reversedDamageRange");
    assert_eq!(m["resourceCost"], quantity("3", "1", "manaPerCast"));

    request.basis = Some("observedFinal".into());
    request.pack_digest = pack.pack().manifest.digest.clone();
    character
        .observations
        .retain(|row| row.label != "Fire spell power");
    let m = metrics(&request, &character, &pack);
    assert_eq!(m["expectedDamage"]["gap"]["code"], "spellPower");
    assert_eq!(m["resourceCost"], quantity("3", "1", "manaPerCast"));
    assert_eq!(m["castTime"], quantity("3", "2", "secondsPerCast"));
}
