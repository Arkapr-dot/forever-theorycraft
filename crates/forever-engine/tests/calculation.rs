use forever_data::{
    Claim, Dataset, Origin, ValidatedPack, bytes, decode, generate, load_validated,
};
use forever_engine::{
    Character,
    calculation::{Request, calculate},
    stat_inputs::{CharacterRevision, resolve_spell_crit},
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{path::Path, process::Command};

const REQUEST: &[u8] = include_bytes!("../../../examples/stat-calculation/request.json");
const PROFILE: &[u8] = include_bytes!("../../../examples/stat-calculation/profile.json");
const PACK: &[u8] = include_bytes!("../../../examples/stat-calculation/pack.json");

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Profile {
    revision_id: String,
    document: Character,
}

struct Example {
    request: Request,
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

    fn response(&self) -> Value {
        serde_json::to_value(calculate(
            &self.request,
            &self.profile.revision_id,
            &self.profile.document,
            &self.pack,
        ))
        .unwrap()
    }

    fn use_data(&mut self, data: Dataset) {
        self.pack = generate(data).unwrap().try_into().unwrap();
        self.request.pack_digest = self.pack.pack().manifest.digest.clone();
    }
}

fn unavailable(response: &Value) -> &Value {
    assert_eq!(response["schemaVersion"], 1);
    assert_eq!(response["status"], "unavailable");
    assert!(response.get("value").is_none());
    assert!(response["limitations"].is_array());
    &response["gaps"][0]
}

#[test]
fn shared_result_matches_resolver_and_preserves_input_evidence() {
    let e = Example::new();
    let direct = resolve_spell_crit(
        CharacterRevision {
            id: &e.profile.revision_id,
            document: &e.profile.document,
            observed_build: e.request.observed_build.as_ref(),
        },
        &e.pack,
    )
    .unwrap();
    let response = e.response();
    assert_eq!(
        response["request"],
        serde_json::to_value(&e.request).unwrap()
    );
    assert_eq!(response["schemaVersion"], 1);
    assert_eq!(response["status"], "calculated");
    assert_eq!(
        response["value"],
        json!({"numerator":"85","denominator":"2","unit":"basisPoints"})
    );
    let ratio = direct.calculation.spell_crit_basis_points;
    assert_eq!(response["value"]["numerator"], ratio.numerator.to_string());
    assert_eq!(
        response["value"]["denominator"],
        ratio.denominator.to_string()
    );
    assert_eq!(
        format!(
            "{}/{}",
            response["formula"]["id"].as_str().unwrap(),
            response["formula"]["version"].as_str().unwrap()
        ),
        direct.calculation.formula_version
    );
    let intel = &response["inputs"][0];
    assert_eq!(intel["value"]["numerator"], "17");
    assert_eq!(intel["contributions"].as_array().unwrap().len(), 1);
    assert_eq!(intel["contributions"][0]["displayed"], "17.00");
    assert_eq!(intel["contributions"][0]["claim"], direct.revision_id);
    assert_eq!(intel["contributions"][0]["verification"], "synthetic");
    assert_eq!(intel["contributions"][0]["applications"], json!([]));
    assert_eq!(
        response["inputs"][1]["value"],
        json!({"numerator":"5","denominator":"2","unit":"basisPointsPerIntellectPoint"})
    );
    assert_eq!(response["evidence"]["ruleId"], direct.rule.id);
    assert_eq!(
        response["evidence"]["fieldEvidence"]["coefficient"],
        json!(["coefficient"])
    );
    assert_eq!(response["verification"], "synthetic");
    assert_eq!(response["evidence"]["verification"], "synthetic");
    assert_eq!(response, e.response());
}

#[test]
fn missing_and_unsupported_selectors_and_wrong_identities_return_distinct_gaps() {
    for (field, replacement, code) in [
        ("schemaVersion", Some(json!(2)), "unsupportedVersion"),
        ("statistic", None, "missingStatistic"),
        (
            "statistic",
            Some(json!("totalSpellCrit")),
            "unsupportedStatistic",
        ),
        ("basis", None, "missingBasis"),
        ("basis", Some(json!("flatComponents")), "unsupportedBasis"),
        ("characterRevisionId", None, "missingRevisionIdentity"),
        (
            "characterRevisionId",
            Some(json!("other-revision")),
            "revisionMismatch",
        ),
        ("packDigest", None, "missingPackDigest"),
        (
            "packDigest",
            Some(json!("another-digest")),
            "packDigestMismatch",
        ),
    ] {
        let mut e = Example::new();
        let mut wire: Value = decode(REQUEST).unwrap();
        if let Some(value) = replacement {
            wire[field] = value;
        } else {
            wire.as_object_mut().unwrap().remove(field);
        }
        e.request = serde_json::from_value(wire).unwrap();
        let response = e.response();
        let gap = unavailable(&response);
        assert_eq!(gap["code"], code);
        if code == "revisionMismatch" {
            assert_eq!(gap["detail"]["loaded"], e.profile.revision_id);
        }
        if code == "packDigestMismatch" {
            assert_eq!(gap["detail"]["loaded"], e.pack.pack().manifest.digest);
        }
    }
}

#[test]
fn unknown_hotfix_is_never_a_match_and_known_mismatch_is_rejected() {
    let mut e = Example::new();
    for field in ["product", "version", "region", "locale", "hotfix"] {
        let mut build = serde_json::to_value(&e.pack.pack().manifest.build).unwrap();
        build[field] = json!("different");
        e.request.observed_build = Some(serde_json::from_value(build).unwrap());
        assert_eq!(
            unavailable(&e.response())["detail"]["code"],
            "incompatibleBuild"
        );
    }
    e.request.observed_build = None;
    assert_eq!(
        unavailable(&e.response())["detail"]["code"],
        "missingBuildContext"
    );
    let known = e.pack.pack().manifest.build.clone();
    let mut unknown = known.clone();
    unknown.hotfix = None;
    e.request.observed_build = Some(unknown.clone());
    assert_eq!(
        unavailable(&e.response())["detail"]["code"],
        "missingBuildContext"
    );
    let mut data = e.pack.pack().data.clone();
    data.build = unknown.clone();
    for source in &mut data.evidence {
        source.build = Some(unknown.clone());
    }
    e.use_data(data);
    for observed in [known, unknown] {
        e.request.observed_build = Some(observed);
        assert_eq!(
            unavailable(&e.response())["detail"]["code"],
            "missingBuildContext"
        );
    }
    for label in ["Unknown", "unreported"] {
        let mut data = e.pack.pack().data.clone();
        data.build.hotfix = Some(label.into());
        for record in &mut data.evidence {
            record.build = Some(data.build.clone());
        }
        e.request.observed_build = Some(data.build.clone());
        e.use_data(data);
        assert_eq!(
            unavailable(&e.response())["detail"]["code"],
            "missingBuildContext"
        );
    }
}

#[test]
fn schema_one_and_bundled_packs_preserve_missing_facts() {
    let mut e = Example::new();
    e.profile.document.observations[0].value = None;
    let missing = e.response();
    assert_eq!(
        unavailable(&missing),
        &json!({"code":"resolution","detail":{"code":"calculation","detail":{"code":"missing","detail":"observed Intellect"}}})
    );
    e.profile.document.observations[0].value = Some("0.00".into());
    assert_eq!(e.response()["value"]["numerator"], "0");
    for original in [
        include_bytes!("../../../data/packs/wowf-us-71139.json").as_slice(),
        include_bytes!("../../../data/packs/wowf-warlock-71139.json").as_slice(),
    ] {
        e.pack = load_validated(original).unwrap();
        e.request.pack_digest = e.pack.pack().manifest.digest.clone();
        let response = e.response();
        assert_eq!(unavailable(&response)["detail"]["code"], "missingRule");
        let limits = response["limitations"].as_array().unwrap();
        assert_eq!(limits.len(), e.pack.pack().data.limitations.len());
        for (limit, message) in limits.iter().zip(&e.pack.pack().data.limitations) {
            assert_eq!(
                limit,
                &json!({"code":"pack","source":e.request.pack_digest,"message":message})
            );
        }
    }
}

#[test]
fn rule_claim_and_formula_gaps_keep_their_machine_readable_details() {
    let mut e = Example::new();
    let mut data = e.pack.pack().data.clone();
    let original = data.records[0].fields["coefficient"].clone();
    for (state, claim) in [
        (
            "unknownClaim",
            json!({"state":"unknown","reason":"Missing fixture rate","evidence":[]}),
        ),
        (
            "conflictingClaim",
            json!({"state":"conflicting","reason":"Conflicting fixture rates","alternatives":[
            {"value":{"numerator":5,"denominator":2},"evidence":["coefficient"]},
            {"value":{"numerator":3,"denominator":2},"evidence":["inputUnit"]}]}),
        ),
    ] {
        data.records[0]
            .fields
            .insert("coefficient".into(), serde_json::from_value(claim).unwrap());
        e.use_data(data.clone());
        let response = e.response();
        assert_eq!(
            unavailable(&response)["detail"],
            json!({"code":state,"detail":{"rule":"gnome-mage-1-crit","field":"coefficient"}})
        );
    }
    data.records[0]
        .fields
        .insert("coefficient".into(), original);
    let Claim::Known { value, .. } = data.records[0].fields.get_mut("formulaVersion").unwrap()
    else {
        unreachable!()
    };
    *value = json!("intellect-spell-crit/v2");
    e.use_data(data);
    assert_eq!(
        unavailable(&e.response())["detail"]["code"],
        "unsupportedFormula"
    );
}

#[test]
fn provisional_sheet_keeps_verified_rule_and_all_applicable_limitations_visible() {
    let mut e = Example::new();
    let mut data = e.pack.pack().data.clone();
    // Test the resolver's classifications with mock claims. No game data is published.
    data.build.product = "wowf".into();
    e.request.observed_build = Some(data.build.clone());
    data.limitations.push("Fixture pack limit".into());
    for record in &mut data.evidence {
        record.build = Some(data.build.clone());
        record.origin = Origin::OfficiallyDocumented {
            section: "Fixture only".into(),
        };
        if record.id == "coefficient" {
            record.limitations.push("Fixture source limit".into());
        }
    }
    for (label, expected) in [
        ("provisional", "provisional"),
        ("verified", "verifiedInputs"),
    ] {
        let Claim::Known { value, .. } = data.records[0].fields.get_mut("verification").unwrap()
        else {
            unreachable!()
        };
        *value = json!(label);
        e.use_data(data.clone());
        let response = e.response();
        assert_eq!(response["verification"], "provisional");
        assert_eq!(response["evidence"]["verification"], expected);
        assert_eq!(
            response["inputs"][0]["contributions"][0]["verification"],
            "provisional"
        );
        let limits = response["limitations"].as_array().unwrap();
        for (code, source, message) in [
            ("evidence", "coefficient", "Fixture source limit"),
            ("pack", e.request.pack_digest.as_str(), "Fixture pack limit"),
            (
                "rule",
                "gnome-mage-1-crit",
                "Original synthetic test values only",
            ),
        ] {
            assert!(limits.contains(&json!({"code":code,"source":source,"message":message})));
        }
    }
}

#[test]
fn rationals_above_the_json_safe_integer_range_round_trip_losslessly() {
    let mut e = Example::new();
    let mut data = e.pack.pack().data.clone();
    let Claim::Known { value, .. } = data.records[0].fields.get_mut("coefficient").unwrap() else {
        unreachable!()
    };
    *value = json!({"numerator":9007199254740993_u64,"denominator":4294967295_u32});
    e.use_data(data);
    e.profile.document.observations[0].value = Some("1.00".into());
    assert_eq!(
        e.response()["value"],
        json!({"numerator":"9007199254740993","denominator":"4294967295","unit":"basisPoints"})
    );
}

#[test]
fn cli_emits_the_same_json_bytes_and_structured_input_errors() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let example = root.join("examples/stat-calculation");
    let request = example.join("request.json");
    let profile = example.join("profile.json");
    let pack = example.join("pack.json");
    let run = |r: &Path, p: &Path, d: &Path| {
        Command::new(env!("CARGO_BIN_EXE_forever-calc"))
            .args([r, p, d])
            .output()
            .unwrap()
    };
    let e = Example::new();
    let mut expected = bytes(&calculate(
        &e.request,
        &e.profile.revision_id,
        &e.profile.document,
        &e.pack,
    ))
    .unwrap();
    expected.push(b'\n');
    for _ in 0..2 {
        let output = run(&request, &profile, &pack);
        assert!(output.status.success());
        assert_eq!(output.stdout, expected);
    }
    for (r, p, d, input) in [
        (&pack, &profile, &pack, "request"),
        (&request, &example.join("missing.json"), &pack, "profile"),
        (&request, &profile, &profile, "pack"),
    ] {
        let output = run(r, p, d);
        assert_eq!(output.status.code(), Some(1));
        let response: Value = serde_json::from_slice(&output.stdout).unwrap();
        assert_eq!(unavailable(&response)["detail"]["input"], input);
        assert_eq!(response["request"].is_null(), input == "request");
    }
    let output = run(
        &request,
        &profile,
        &root.join("data/packs/wowf-us-71139.json"),
    );
    assert_eq!(output.status.code(), Some(2));
    assert_eq!(
        unavailable(&serde_json::from_slice(&output.stdout).unwrap())["code"],
        "packDigestMismatch"
    );
}
