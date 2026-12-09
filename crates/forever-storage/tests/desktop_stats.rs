use forever_data::{bytes, decode, load_validated};
use forever_engine::{
    Character,
    calculation::{Request, calculate},
};
use forever_storage::{
    Change, ChangeRequest, Profile, Store,
    calculations::{Basis, calculate_demo, demo_inspection},
};
use rusqlite::Connection;
use serde_json::{Value, json};
use tempfile::tempdir;
use uuid::Uuid;

const DEMO_PROFILE: &[u8] = include_bytes!("../../../examples/stat-composition/profile.json");
const DEMO_PACK: &[u8] = include_bytes!("../../../examples/stat-composition/pack.json");
const DEMO_REQUEST: &[u8] = include_bytes!("../../../examples/stat-composition/request.json");
const LIVE_PACK: &[u8] = include_bytes!("../../../data/packs/wowf-warlock-71139.json");
const INDEX: &[u8] = include_bytes!("../../../data/packs/wowf-us-71139.json");

fn activate(store: &Store, data: &[u8], previous: Option<&str>) -> String {
    let digest = Store::preview_pack(data).unwrap().manifest.digest;
    store.activate_pack(Some(data), &digest, previous).unwrap();
    digest
}
fn character() -> Character {
    serde_json::from_value(json!({
        "name":"Test-only saved sheet","schemaVersion":1,"race":"Gnome","className":"Mage","level":1,
        "context":{"buffState":"unknown","gameBuild":"1.60.1.71139"},
        "observations":[{"label":"Intellect","group":"attributes","value":"17.00","unit":"points","basis":"observedFinal"}]
    })).unwrap()
}
fn save(store: &Store, id: Uuid, parent: Option<Uuid>, doc: Character) -> Uuid {
    let rid = Uuid::new_v4();
    store
        .apply(&ChangeRequest {
            request_id: rid,
            change: Change::Save {
                profile_id: id,
                expected_revision: parent,
                document: doc,
            },
        })
        .unwrap();
    rid
}
fn direct(profile: &Profile, request: &Request, pack: &[u8]) -> Vec<u8> {
    let pack = load_validated(pack).unwrap();
    bytes(&calculate(
        request,
        &profile.revision_id,
        &profile.document,
        &pack,
    ))
    .unwrap()
}

#[test]
fn isolated_demo_matches_the_cli_contract_byte_for_byte_in_both_modes() {
    let profile: Profile = decode(DEMO_PROFILE).unwrap();
    let mut request: Request = decode(DEMO_REQUEST).unwrap();
    let inspection = demo_inspection().unwrap();
    assert_eq!(inspection.manifest.digest, request.pack_digest);
    assert_eq!(inspection.manifest.build.product, "synthetic");
    for (basis, id) in [
        (Basis::CalculatedComponents, "calculatedComponents"),
        (Basis::ObservedFinal, "observedFinal"),
    ] {
        request.basis = Some(id.into());
        let desktop = calculate_demo(basis).unwrap();
        assert_eq!(desktop.as_bytes(), direct(&profile, &request, DEMO_PACK));
        let result: Value = decode(desktop.as_bytes()).unwrap();
        let stats = &result["statistics"];
        assert_eq!(stats["intellect"]["verification"], "synthetic");
        if id == "calculatedComponents" {
            assert_eq!(stats["intellect"]["comparison"]["delta"]["numerator"], "-1");
            assert_eq!(stats["intellect"]["trace"][2]["operation"], "modifiers");
            assert_eq!(stats["maximumMana"]["trace"][1]["statistic"], "intellect");
            assert_eq!(stats["healthRegen"]["gap"]["code"], "unsupportedModel");
        } else {
            assert_eq!(
                stats["intellect"]["trace"][0]["reading"]["displayed"],
                "17.00"
            );
        }
    }
}

#[test]
fn saved_head_reopens_with_its_own_context_and_inventory_and_never_uses_demo_values() {
    let dir = tempdir().unwrap();
    let store = Store::new(dir.path().join("characters.sqlite3"));
    let digest = activate(&store, LIVE_PACK, None);
    let id = Uuid::new_v4();
    let mut doc = character();
    doc.context.region = Some("EU".into());
    doc.context.locale = Some("deDE".into());
    doc.components =
        serde_json::from_value(json!({"intellect":{"claim":"test inventory","entries":[]}}))
            .unwrap();
    let rid = save(&store, id, None, doc.clone());
    let reopened = Store::new(dir.path().join("characters.sqlite3"));
    let profile = reopened.open(id).unwrap();
    assert_eq!(profile.document, doc);
    for (basis, name) in [
        (Basis::ObservedFinal, "observedFinal"),
        (Basis::CalculatedComponents, "calculatedComponents"),
    ] {
        let wire = reopened
            .calculate_character_stats(id, rid, &digest, basis)
            .unwrap();
        let value: Value = decode(wire.as_bytes()).unwrap();
        let request = &value["request"];
        assert_eq!(request["characterRevisionId"], rid.to_string());
        assert_eq!(request["packDigest"], digest);
        assert_eq!(request["basis"], name);
        assert_eq!(
            request["components"]["intellect"]["claim"],
            "test inventory"
        );
        assert_eq!(
            request["observedBuild"],
            json!({"product":"wowf","version":"1.60.1.71139","region":"EU","locale":"deDE","hotfix":null})
        );
        let typed: Request = serde_json::from_value(request.clone()).unwrap();
        assert_eq!(wire.as_bytes(), direct(&profile, &typed, LIVE_PACK));
        let intel = &value["statistics"]["intellect"];
        if name == "observedFinal" {
            assert_eq!(intel["verification"], "provisional");
            assert_eq!(intel["trace"][0]["reading"]["displayed"], "17.00");
            assert_eq!(
                value["statistics"]["armor"]["gap"]["code"],
                "missingObservation"
            );
        } else {
            assert_eq!(intel["status"], "unavailable");
            assert_eq!(intel["observed"]["displayed"], "17.00");
            assert!(intel.get("value").is_none());
        }
    }
    assert!(Store::preview_pack(DEMO_PACK).is_err());
    let demo_digest = demo_inspection().unwrap().manifest.digest;
    assert!(
        store
            .activate_pack(Some(DEMO_PACK), &demo_digest, Some(&digest))
            .is_err()
    );
    assert_eq!(
        store
            .pack_library()
            .unwrap()
            .active
            .unwrap()
            .manifest
            .digest,
        digest
    );
    assert_eq!(store.open(id).unwrap().document, doc);
}

#[test]
fn legacy_sheets_keep_unknown_context_and_changed_selections_fail_closed() {
    let dir = tempdir().unwrap();
    let store = Store::new(dir.path().join("characters.sqlite3"));
    let a = Uuid::new_v4();
    let b = Uuid::new_v4();
    let sheet = character();
    let revision = save(&store, a, None, sheet.clone());
    let other = save(&store, b, None, sheet.clone());
    let digest = activate(&store, LIVE_PACK, None);
    let result: Value = decode(
        store
            .calculate_character_stats(a, revision, &digest, Basis::ObservedFinal)
            .unwrap()
            .as_bytes(),
    )
    .unwrap();
    assert!(result["request"]["observedBuild"].is_null());
    assert!(result["request"].get("components").is_none());
    assert_eq!(
        store
            .calculate_character_stats(a, other, &digest, Basis::ObservedFinal)
            .unwrap_err()
            .kind,
        "selectionChanged"
    );
    let new_rev = save(&store, a, Some(revision), sheet);
    assert!(store.check_stat_selection(a, revision, &digest).is_err());
    assert!(
        store
            .calculate_character_stats(a, revision, &digest, Basis::CalculatedComponents)
            .is_err()
    );
    let second = activate(&store, INDEX, Some(&digest));
    assert_ne!(second, digest);
    assert_eq!(
        store
            .calculate_character_stats(a, new_rev, &digest, Basis::ObservedFinal)
            .unwrap_err()
            .kind,
        "selectionChanged"
    );
    store.check_stat_selection(a, new_rev, &second).unwrap();
    let db = Connection::open(dir.path().join("data-packs.sqlite3")).unwrap();
    db.execute(
        "UPDATE packs SET payload=?1 WHERE digest=?2",
        rusqlite::params![LIVE_PACK, second],
    )
    .unwrap();
    assert!(
        store
            .calculate_character_stats(a, new_rev, &second, Basis::ObservedFinal)
            .is_err()
    );
}
