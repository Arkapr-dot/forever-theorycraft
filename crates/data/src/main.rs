//! forever-data: build, check and export the game data tables.

use std::path::{Path, PathBuf};
use std::process::ExitCode;

const USAGE: &str = "Usage: forever-data <command> [--data <dir>]

Commands:
  build [--out <file>]  Load data/db into SQLite and run the integrity checks; --out saves the database.
  export                Write the JSON files the engine and the web read (data/items.json, ...).
  check                 Fail if a generated JSON file differs from what the tables export.
  diagram               Print the entity-relationship diagram of the schema (Mermaid).

The data directory defaults to ./data; its tables are in <dir>/db.";

fn main() -> ExitCode {
    match run(std::env::args().skip(1).collect()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}

fn run(args: Vec<String>) -> Result<(), String> {
    let mut data = PathBuf::from("data");
    let mut out = None;
    let mut command = None;
    let mut it = args.into_iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--data" => data = it.next().ok_or(USAGE)?.into(),
            "--out" => out = Some(PathBuf::from(it.next().ok_or(USAGE)?)),
            "-h" | "--help" => return Err(USAGE.into()),
            c if command.is_none() => command = Some(c.to_string()),
            _ => return Err(USAGE.into()),
        }
    }
    let conn = forever_data::build_checked(&data.join("db")).map_err(|e| e.to_string())?;
    match command.as_deref() {
        Some("build") => {
            let tables: i64 = conn
                .query_row(
                    "SELECT count(*) FROM sqlite_schema WHERE type = 'table'",
                    [],
                    |r| r.get(0),
                )
                .map_err(|e| e.to_string())?;
            println!("{tables} tables loaded; foreign keys and checks pass");
            if let Some(path) = out {
                let _ = std::fs::remove_file(&path);
                conn.execute("VACUUM INTO ?1", [path.to_string_lossy()])
                    .map_err(|e| e.to_string())?;
                println!("saved {}", path.display());
            }
            Ok(())
        }
        Some("export") => {
            for f in forever_data::export(&conn).map_err(|e| e.to_string())? {
                let path = data.join(&f.path);
                std::fs::write(&path, forever_data::to_text(&f.value, f.compact))
                    .map_err(|e| format!("{}: {e}", path.display()))?;
                println!("wrote {}", path.display());
            }
            Ok(())
        }
        Some("check") => {
            let stale = stale(&conn, &data)?;
            if stale.is_empty() {
                println!("generated JSON files match the tables");
                Ok(())
            } else {
                Err(format!(
                    "generated files differ from the tables (edit data/db, then run `cargo run -p forever-data -- export`):\n{}",
                    stale.join("\n")
                ))
            }
        }
        Some("diagram") => {
            print!(
                "{}",
                forever_data::diagram(&conn).map_err(|e| e.to_string())?
            );
            Ok(())
        }
        _ => Err(USAGE.into()),
    }
}

fn stale(conn: &rusqlite::Connection, data: &Path) -> Result<Vec<String>, String> {
    let mut out = Vec::new();
    for f in forever_data::export(conn).map_err(|e| e.to_string())? {
        let path = data.join(&f.path);
        let now = std::fs::read_to_string(&path).unwrap_or_default();
        if now != forever_data::to_text(&f.value, f.compact) {
            out.push(path.display().to_string());
        }
    }
    Ok(out)
}
