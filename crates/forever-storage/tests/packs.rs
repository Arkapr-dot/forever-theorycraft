use forever_data::{bytes, generate, load};
use forever_storage::Store;
use rusqlite::Connection;
use tempfile::tempdir;
const INDEX: &[u8] = include_bytes!("../../../data/packs/wowf-us-71139.json");
const OBS: &[u8] = include_bytes!("../../../data/packs/wowf-warlock-71139.json");
#[test]
fn validated_activation_rollback_retention_and_stale_preview() {
    let dir = tempdir().unwrap();
    let store = Store::new(dir.path().join("characters.sqlite3"));
    let first = Store::preview_pack(INDEX).unwrap().manifest.digest;
    let next = Store::preview_pack(OBS).unwrap().manifest.digest;
    assert!(store.pack_library().unwrap().active.is_none());
    store.activate_pack(Some(INDEX), &first, None).unwrap();
    let db = Connection::open(dir.path().join("data-packs.sqlite3")).unwrap();
    // Interrupt between inserting the candidate and publishing its active pointer.
    db.execute_batch("CREATE TRIGGER reject_switch BEFORE UPDATE ON active BEGIN SELECT RAISE(ABORT,'test rollback'); END;").unwrap();
    assert!(store.activate_pack(Some(OBS), &next, Some(&first)).is_err());
    let saved = store.pack_library().unwrap();
    assert_eq!(saved.active.unwrap().manifest.digest, first);
    assert_eq!(saved.retained.len(), 1);
    db.execute_batch("DROP TRIGGER reject_switch").unwrap();
    assert!(store.activate_pack(Some(OBS), &next, None).is_err());
    assert!(
        store
            .activate_pack(Some(b"{}"), &next, Some(&first))
            .is_err()
    );
    assert!(
        store
            .activate_pack(Some(OBS), &first, Some(&first))
            .is_err()
    );
    let mut changed = load(INDEX).unwrap().data;
    changed.limitations.push("Different content".into());
    let alternative = generate(changed).unwrap();
    assert!(
        store
            .activate_pack(
                Some(&bytes(&alternative).unwrap()),
                &alternative.manifest.digest,
                Some(&first)
            )
            .is_err()
    );
    store.activate_pack(Some(OBS), &next, Some(&first)).unwrap();
    store.activate_pack(Some(OBS), &next, Some(&first)).unwrap(); // idempotent retry
    assert_eq!(store.pack_library().unwrap().retained.len(), 2);
    let reopened = Store::new(dir.path().join("characters.sqlite3"));
    reopened.activate_pack(None, &first, Some(&next)).unwrap();
    assert_eq!(
        reopened
            .pack_library()
            .unwrap()
            .active
            .unwrap()
            .manifest
            .digest,
        first
    );
    assert!(!dir.path().join("characters.sqlite3").exists());
}
#[test]
fn interrupted_pointer_write_recovers_after_restart() {
    const CHILD: &str = "FTC_TEST_PACK_JOURNAL";
    if let Some(path) = std::env::var_os(CHILD) {
        let db = Connection::open(path).unwrap();
        db.execute_batch("BEGIN IMMEDIATE; DELETE FROM active; DELETE FROM packs;")
            .unwrap();
        db.cache_flush().unwrap();
        std::process::exit(42);
    }
    let dir = tempdir().unwrap();
    let path = dir.path().join("characters.sqlite3");
    let store = Store::new(path.clone());
    let digest = Store::preview_pack(OBS).unwrap().manifest.digest;
    store.activate_pack(Some(OBS), &digest, None).unwrap();
    let status = std::process::Command::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            "interrupted_pointer_write_recovers_after_restart",
        ])
        .env(CHILD, dir.path().join("data-packs.sqlite3"))
        .status()
        .unwrap();
    assert_eq!(status.code(), Some(42));
    let library = Store::new(path).pack_library().unwrap();
    assert_eq!(library.active.unwrap().manifest.digest, digest);
    assert_eq!(library.retained.len(), 1);
}
