//! The game data tables: they load with every key and check, the generated JSON files match
//! them, and broken rows are refused with the file and line.

use forever_data::{build, build_checked, check, diagram, export, to_text};
use std::path::{Path, PathBuf};

fn data() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data")
}

/// A table folder with the real schema and the given tables.
fn tables(name: &str, files: &[(&str, &str)]) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("forever-data-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::copy(data().join("db/schema.sql"), dir.join("schema.sql")).unwrap();
    std::fs::copy(data().join("db/checks.sql"), dir.join("checks.sql")).unwrap();
    for (table, rows) in files {
        std::fs::write(dir.join(format!("{table}.jsonl")), rows).unwrap();
    }
    dir
}

#[test]
fn the_tables_load_with_every_key_and_check() {
    let conn = build_checked(&data().join("db")).unwrap_or_else(|e| panic!("{e}"));
    let items: i64 = conn
        .query_row("SELECT count(*) FROM item", [], |r| r.get(0))
        .unwrap();
    assert!(items > 1000, "{items} items");
}

#[test]
fn the_generated_json_files_match_the_tables() {
    let conn = build(&data().join("db")).unwrap();
    let files = export(&conn).unwrap();
    assert_eq!(
        files.len(),
        6 + 2 * 9,
        "items, buffs, raids, classes, races, base stats, and two files per class"
    );
    for f in files {
        let on_disk = std::fs::read_to_string(data().join(&f.path)).unwrap();
        assert!(
            on_disk == to_text(&f.value, f.compact),
            "data/{} differs from the tables: edit data/db, then run `cargo run -p forever-data -- export`",
            f.path
        );
    }
}

#[test]
fn a_column_the_schema_lacks_is_refused_with_its_line() {
    let dir = tables(
        "column",
        &[(
            "stat",
            "{\"id\":\"agility\"}\n{\"id\":\"strength\",\"colour\":\"red\"}\n",
        )],
    );
    let e = build(&dir).unwrap_err().to_string();
    assert_eq!(e, "stat.jsonl line 2: no column colour");
}

#[test]
fn a_status_outside_the_four_is_refused() {
    let class = r#"{"id":"rogue","name":"Rogue","ready":true,"position":0,"game_build":"b","proficiency_status":"sourced","proficiency_note":"n"}"#;
    let value =
        r#"{"class":"rogue","key":"gcd_seconds","value":1.0,"position":0,"status":"guessed"}"#;
    let e = build(&tables(
        "status",
        &[("class", class), ("class_value", value)],
    ))
    .unwrap_err()
    .to_string();
    assert!(
        e.starts_with("class_value.jsonl line 1: CHECK constraint failed"),
        "{e}"
    );
}

#[test]
fn an_ability_without_a_school_and_a_kind_is_refused() {
    let class = r#"{"id":"rogue","name":"Rogue","ready":true,"position":0,"game_build":"b","proficiency_status":"sourced","proficiency_note":"n"}"#;
    let label = r#""damage_school":"physical","damage_kind":"direct""#;
    let ability = |extra: &str| {
        format!(
            r#"{{"class":"rogue","id":"backstab","position":0,"status":"placeholder","icon":"i"{extra}}}"#
        )
    };
    let e = |name: &str, extra: &str| {
        build(&tables(
            name,
            &[("class", class), ("ability", &ability(extra))],
        ))
    };
    assert!(e("labeled", &format!(",{label}")).is_ok());
    let missing = e("unlabeled", "").unwrap_err().to_string();
    assert!(missing.contains("NOT NULL"), "{missing}");
    let wrong = e(
        "wrong",
        r#","damage_school":"light","damage_kind":"direct""#,
    )
    .unwrap_err()
    .to_string();
    assert!(wrong.contains("CHECK constraint failed"), "{wrong}");
}

#[test]
fn a_row_pointing_at_a_missing_row_is_reported() {
    let e = build(&tables(
        "key",
        &[
            ("stat", "{\"id\":\"agility\"}"),
            (
                "item_stat",
                r#"{"item_id":7,"stat":"agility","value":3,"position":0}"#,
            ),
        ],
    ))
    .unwrap_err()
    .to_string();
    assert_eq!(e, "item_stat: row 1 has no matching row in item");
}

#[test]
fn a_check_finds_an_item_its_set_does_not_list() {
    let item = r#"{"id":7,"name":"Boots","quality":4,"item_level":60,"required_level":60,"slot":"Feet","forever":"same","status":"sourced","set_id":1}"#;
    let conn = build(&tables(
        "set",
        &[
            ("item_set", r#"{"id":1,"name":"Shadowcraft"}"#),
            ("item", item),
        ],
    ))
    .unwrap();
    let failed = check(
        &conn,
        &std::fs::read_to_string(data().join("db/checks.sql")).unwrap(),
    )
    .unwrap();
    let names: Vec<&str> = failed.iter().map(|f| f.check.as_str()).collect();
    assert_eq!(names, ["an item of a set is one of the set's pieces"]);
    assert_eq!(failed[0].rows, ["item 7 set 1"]);
}

#[test]
fn architecture_shows_the_current_table_diagram() {
    let conn = build(&data().join("db")).unwrap();
    let doc = std::fs::read_to_string(data().join("../ARCHITECTURE.md")).unwrap();
    let block = format!(
        "<!-- er-diagram:start -->\n```mermaid\n{}```\n<!-- er-diagram:end -->",
        diagram(&conn).unwrap()
    );
    assert!(
        doc.contains(&block),
        "ARCHITECTURE.md: replace the diagram with `cargo run -p forever-data -- diagram`"
    );
}

#[test]
fn a_health_hotfix_scales_what_was_measured_before_it() {
    let rows = [
        ("raid", r#"{"id":"r","name":"R","players":10,"position":0}"#),
        (
            "boss",
            r#"{"id":"b","raid_id":"r","name":"B","ready":true,"position":0}"#,
        ),
        ("source", r#"{"id":"s","name":"S","position":0}"#),
        (
            "boss_value",
            concat!(
                r#"{"boss_id":"b","key":"health","position":0,"value":1000,"status":"verified","note":"n","measured":"2026-12-16"}"#,
                "\n",
                r#"{"boss_id":"b","key":"kill_seconds","position":1,"value":200,"status":"sourced","note":"n","measured":"2026-12-20"}"#,
            ),
        ),
        (
            "boss_health_change",
            concat!(
                r#"{"boss_id":"b","date":"2026-12-16","percent":-20,"source":"s","source_id":"s"}"#,
                "\n",
                r#"{"boss_id":"b","date":"2026-12-21","percent":-50,"source":"s","source_id":"s"}"#,
            ),
        ),
    ];
    let conn = build(&tables("health", &rows)).unwrap();
    let file = export(&conn)
        .unwrap()
        .into_iter()
        .find(|f| f.path == "raids.json")
        .unwrap();
    let boss = &file.value["raids"][0]["bosses"][0];
    // 1000 x 0.8 x 0.5; the kill time was measured after the first hotfix: 200 x 0.5.
    assert_eq!(boss["health"]["value"], 400);
    assert_eq!(boss["health"]["status"], "sourced");
    assert_eq!(boss["kill_seconds"]["value"], 100);
    assert_eq!(boss["kill_seconds"]["status"], "placeholder");
}
