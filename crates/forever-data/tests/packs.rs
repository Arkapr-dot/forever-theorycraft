use forever_data::{
    versions::{self, Recipe},
    *,
};
use serde_json::{Value, json};
use std::process::Command;

const OBS: &[u8] = include_bytes!("../../../data/packs/wowf-warlock-71139.json");
const INDEX: &[u8] = include_bytes!("../../../data/packs/wowf-us-71139.json");
#[test]
fn observation_pack_contract() {
    let p = load(OBS).unwrap();
    let i = inspect(&p);
    assert_eq!(
        p.manifest.digest,
        "8eae61181506b68c3c4a76c38619d81c96ba805f2c5034e8254fa903faedde35"
    );
    assert_eq!(
        (p.manifest.records, p.manifest.evidence, p.manifest.fixtures),
        (8, 3, 0)
    );
    assert!(!i.talent_ready && p.data.scope.is_none());
    assert_eq!(i.observed_scope.unwrap().playability, "troll-warlock-28");
    let range = p
        .data
        .records
        .iter()
        .find(|r| r.kind == Kind::DisplayedRange)
        .unwrap();
    assert_eq!(range.fields["minimum"].value(), Some(&json!(57)));
    assert_eq!(range.fields["maximum"].value(), Some(&json!(64)));
    let effect = p
        .data
        .records
        .iter()
        .find(|r| r.kind == Kind::Effect)
        .unwrap();
    assert!(effect.fields["value"].value().is_none());
    assert!(
        p.data
            .evidence
            .iter()
            .all(|e| matches!(e.origin, Origin::ExternalImplementation { .. }))
    );
    assert!(
        p.data
            .sources
            .iter()
            .all(|s| s.family == "efficient-games-link"
                && s.rights.attribution.contains("CC BY 4.0"))
    );
    assert_eq!(compatibility(&p.data.build, None), "unknown");
    assert_eq!(compatibility(&p.data.build, Some("  ")), "unknown");
    assert_eq!(
        compatibility(&p.data.build, Some("1.60.1.70425")),
        "buildDiffers"
    );
    assert_eq!(
        compatibility(&p.data.build, Some("1.60.1.71139")),
        "buildMatches"
    );
    let recipe = decode(include_bytes!(
        "../../../data/recipes/wowf-warlock-71139.json"
    ))
    .unwrap();
    assert!(observations::ingest_observations(recipe, b"changed", b"", b"").is_err());
}
#[test]
fn versions_input_contract() {
    let p = load(INDEX).unwrap();
    assert_eq!(
        p.manifest.digest,
        "18cf3925aa27e2a59a551a2bf9c6894816ad426f3626a024f557c4af93c8a69d"
    );
    // Minimal reconstruction of the reviewed public US facts; no other regional rows are redistributed.
    let header = "Region!STRING:0|BuildConfig!HEX:16|CDNConfig!HEX:16|KeyRing!HEX:16|BuildId!DEC:4|VersionsName!String:0|ProductConfig!HEX:16";
    let row =
        "us|7a16decda3672d84db0d34d0784fda98|3c3def2b9b626e766a04acde614eb5f4||71139|1.60.1.71139|";
    let raw = format!("{header}\n## seqn = 4164880\n{row}\n");
    let recipe = |input: &str| Recipe {
        build: p.data.build.clone(),
        source_sha256: sha256(input.as_bytes()),
        verified_on: "2026-12-01".into(),
        pack_version: "test-reconstruction".into(),
    };
    assert_eq!(
        versions::ingest_versions(recipe(&raw), raw.as_bytes())
            .unwrap()
            .data
            .records,
        p.data.records
    );
    assert!(versions::ingest_versions(recipe(&raw), b"changed").is_err());
    for bad in [
        raw.replace("KeyRing", "Other"),
        raw.replace("71139|", "71138|"),
        format!("{raw}{row}\n"),
        raw.replace("us|", "eu|"),
    ] {
        assert!(versions::ingest_versions(recipe(&bad), bad.as_bytes()).is_err());
    }
}
#[test]
fn cli_round_trip_refuses_to_replace_different_outputs() {
    let dir = tempfile::tempdir().unwrap();
    let input = dir.path().join("normalized.json");
    let output = dir.path().join("pack.json");
    std::fs::write(&input, bytes(&load(OBS).unwrap().data).unwrap()).unwrap();
    let cli = || Command::new(env!("CARGO_BIN_EXE_forever-data"));
    for _ in 0..2 {
        assert!(
            cli()
                .arg("ingest")
                .arg(&input)
                .arg(&output)
                .output()
                .unwrap()
                .status
                .success()
        )
    }
    assert_eq!(std::fs::read(&output).unwrap(), OBS);
    let diagnostics = cli().arg("validate").arg(&output).output().unwrap();
    assert!(diagnostics.status.success());
    assert_eq!(
        decode::<Value>(&diagnostics.stdout).unwrap()["talentReady"],
        false
    );
    let unchanged = cli()
        .arg("diff")
        .arg(&output)
        .arg(&output)
        .output()
        .unwrap();
    assert_eq!(
        decode::<Value>(&unchanged.stdout).unwrap()["modified"],
        json!([])
    );
    std::fs::write(&input, bytes(&load(INDEX).unwrap().data).unwrap()).unwrap();
    assert!(
        !cli()
            .arg("ingest")
            .arg(&input)
            .arg(&output)
            .output()
            .unwrap()
            .status
            .success()
    );
    assert_eq!(std::fs::read(&output).unwrap(), OBS);
}
