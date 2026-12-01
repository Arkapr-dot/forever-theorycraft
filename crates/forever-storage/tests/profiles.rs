use forever_engine::Character;
use forever_storage::{Change, ChangeRequest, Store};
use rusqlite::Connection;
use serde_json::json;
use tempfile::tempdir;
use uuid::Uuid;

fn sheet() -> Character {
    serde_json::from_value(json!({
        "schemaVersion":1, "name":"Test observation", "race":"Manual race", "className":"Hybrid",
        "level":null, "context":{"buffState":"buffed","activeBuffs":"Recorded aura","form":"Stance",
            "observedOn":"2026-01-02","gameBuild":"test-build","notes":"Target unknown"},
        "observations":[{"label":"Reserve","group":"resources","unit":"points","value":null,"basis":"observedFinal"},
            {"label":"Chance","group":"offense","unit":"%","value":"0.00","basis":"observedFinal"}]
    })).unwrap()
}
fn request(change: Change) -> ChangeRequest {
    ChangeRequest {
        request_id: Uuid::new_v4(),
        change,
    }
}
fn save(id: Uuid, parent: Option<Uuid>, name: &str) -> ChangeRequest {
    let mut document = sheet();
    document.name = name.to_owned();
    request(Change::Save {
        profile_id: id,
        expected_revision: parent,
        document,
    })
}

#[test]
fn restart_revision_copy_delete_and_retry() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("nested/characters.sqlite3");
    let id = Uuid::new_v4();
    let initial = save(id, None, "Test observation");
    let created = Store::new(path.clone()).apply(&initial).unwrap().unwrap();
    let store = Store::new(path.clone());
    assert_eq!(store.open(id).unwrap().document, sheet());
    assert_eq!(
        store.apply(&initial).unwrap().unwrap().revision_id,
        created.revision_id
    );
    let edit = save(id, Some(initial.request_id), "Edited");
    let edited = store.apply(&edit).unwrap().unwrap();
    assert_eq!(
        edited.parent_revision.as_deref(),
        Some(created.revision_id.as_str())
    );
    assert_eq!(created.created_ms, edited.created_ms);
    let copy_id = Uuid::new_v4();
    let copy = request(Change::Duplicate {
        profile_id: copy_id,
        source_id: id,
        expected_revision: edit.request_id,
    });
    let cloned = store.apply(&copy).unwrap().unwrap();
    assert_eq!(cloned.copied_from_revision, Some(edited.revision_id));
    assert_eq!(cloned.document.name, "Edited (copy)");
    assert_eq!(cloned.document.observations, created.document.observations);
    assert_eq!(cloned.document.context, created.document.context);
    store.apply(&copy).unwrap();
    assert_eq!(store.list().unwrap().len(), 2);
    let delete = request(Change::Delete {
        profile_id: id,
        expected_revision: edit.request_id,
    });
    store.apply(&delete).unwrap();
    store.apply(&delete).unwrap();
    assert_eq!(store.apply(&initial).unwrap_err().kind, "missing");
    assert_eq!(store.open(id).unwrap_err().kind, "missing");
    assert_eq!(store.open(copy_id).unwrap().document, cloned.document);
    let db = Connection::open(path).unwrap();
    assert_eq!(
        db.query_row("SELECT COUNT(*) FROM revisions", [], |r| r.get::<_, i64>(0))
            .unwrap(),
        1
    );
}

#[test]
fn competing_edits_keep_the_winner_and_reject_stale_deletion() {
    let dir = tempdir().unwrap();
    let store = Store::new(dir.path().join("characters.db"));
    let id = Uuid::new_v4();
    let first = save(id, None, "First");
    store.apply(&first).unwrap();
    let parent = first.request_id;
    let barrier = std::sync::Arc::new(std::sync::Barrier::new(2));
    let handles: Vec<_> = ["Left", "Right"]
        .into_iter()
        .map(|name| {
            let s = store.clone();
            let start = barrier.clone();
            std::thread::spawn(move || {
                start.wait();
                s.apply(&save(id, Some(parent), name))
            })
        })
        .collect();
    let mut outcomes: Vec<_> = handles.into_iter().map(|h| h.join().unwrap()).collect();
    outcomes.sort_by_key(|r| r.is_err());
    let winner = outcomes[0].as_ref().unwrap().as_ref().unwrap();
    assert_eq!(store.open(id).unwrap().revision_id, winner.revision_id);
    assert_eq!(outcomes[1].as_ref().unwrap_err().kind, "conflict");
    let stale = request(Change::Delete {
        profile_id: id,
        expected_revision: parent,
    });
    assert_eq!(store.apply(&stale).unwrap_err().kind, "conflict");
    let mut reused = save(id, None, "Changed payload");
    reused.request_id = first.request_id;
    assert_eq!(store.apply(&reused).unwrap_err().kind, "request");
}

#[test]
fn failed_transaction_and_locked_writer_leave_prior_revision_intact() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("characters.db");
    let store = Store::new(path.clone());
    let id = Uuid::new_v4();
    let first = save(id, None, "Original");
    store.apply(&first).unwrap();
    let edit = save(id, Some(first.request_id), "Second");
    let db = Connection::open(path).unwrap();
    db.execute_batch("BEGIN IMMEDIATE").unwrap();
    assert_eq!(store.apply(&edit).unwrap_err().kind, "busy");
    db.execute_batch(
        "ROLLBACK; CREATE TRIGGER interrupt_save BEFORE INSERT ON operations
        BEGIN SELECT RAISE(ABORT, 'interrupted before commit'); END;",
    )
    .unwrap();
    assert!(store.apply(&edit).is_err());
    assert_eq!(store.open(id).unwrap().document.name, "Original");
    assert_eq!(
        db.query_row("SELECT COUNT(*) FROM revisions", [], |r| r.get::<_, i64>(0))
            .unwrap(),
        1
    );
    db.execute_batch("DROP TRIGGER interrupt_save").unwrap();
    assert_eq!(store.apply(&edit).unwrap().unwrap().document.name, "Second");
}

#[test]
fn migrations_refuse_newer_and_unidentified_databases_without_writes() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("characters.db");
    let store = Store::new(path.clone());
    let db = Connection::open(path).unwrap();
    db.execute_batch("CREATE TABLE unrelated(note TEXT); INSERT INTO unrelated VALUES('keep')")
        .unwrap();
    assert_eq!(store.list().unwrap_err().kind, "schema");
    db.execute_batch("PRAGMA user_version=9").unwrap();
    assert_eq!(store.list().unwrap_err().kind, "schema");
    assert_eq!(
        db.query_row("SELECT note FROM unrelated", [], |r| r.get::<_, String>(0))
            .unwrap(),
        "keep"
    );
    assert_eq!(
        db.query_row("PRAGMA user_version", [], |r| r.get::<_, i64>(0))
            .unwrap(),
        9
    );
}

#[test]
fn interrupted_process_recovers_the_last_committed_revision() {
    const CHILD_DB: &str = "FOREVER_TEST_INTERRUPTED_DB";
    if let Some(path) = std::env::var_os(CHILD_DB) {
        let db = Connection::open(path).unwrap();
        db.execute_batch("BEGIN IMMEDIATE; UPDATE revisions SET document='interrupted write'")
            .unwrap();
        db.cache_flush().unwrap();
        // Bypass destructors to leave the on-disk rollback journal for the next process.
        std::process::exit(42);
    }
    let dir = tempdir().unwrap();
    let path = dir.path().join("characters.db");
    let store = Store::new(path.clone());
    let id = Uuid::new_v4();
    let first = save(id, None, "Original");
    store.apply(&first).unwrap();
    let status = std::process::Command::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            "interrupted_process_recovers_the_last_committed_revision",
        ])
        .env(CHILD_DB, &path)
        .status()
        .unwrap();
    assert_eq!(status.code(), Some(42));
    assert_eq!(Store::new(path).open(id).unwrap().document.name, "Original");
}

#[test]
fn a_damaged_saved_document_remains_available_for_recovery() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("characters.db");
    let store = Store::new(path.clone());
    let id = Uuid::new_v4();
    store.apply(&save(id, None, "Original")).unwrap();
    let db = Connection::open(path).unwrap();
    db.execute(
        "UPDATE revisions SET document=replace(document, 'Original', 'Changed')",
        [],
    )
    .unwrap();
    assert_eq!(store.open(id).unwrap_err().kind, "integrity");
    assert_eq!(
        db.query_row("SELECT COUNT(*) FROM revisions", [], |r| r.get::<_, i64>(0))
            .unwrap(),
        1
    );
}

#[test]
fn pack_switch_preserves_saved_character_document_and_history() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("characters.sqlite3");
    let store = Store::new(path.clone());
    let id = Uuid::new_v4();
    let create = save(id, None, "Earlier observed build");
    store.apply(&create).unwrap();
    let revised = store
        .apply(&save(id, Some(create.request_id), "Current observation"))
        .unwrap()
        .unwrap();
    let before = std::fs::read(&path).unwrap();
    let pack = include_bytes!("../../../data/packs/wowf-warlock-71139.json");
    let digest = Store::preview_pack(pack).unwrap().manifest.digest;
    store.activate_pack(Some(pack), &digest, None).unwrap();
    assert_eq!(std::fs::read(&path).unwrap(), before);
    let reopened = Store::new(path).open(id).unwrap();
    assert_eq!(reopened.revision_id, revised.revision_id);
    assert_eq!(reopened.parent_revision, revised.parent_revision);
    assert_eq!(reopened.document, revised.document);
}
