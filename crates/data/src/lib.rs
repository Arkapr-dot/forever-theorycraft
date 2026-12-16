//! Game data as relational tables.
//!
//! The tables live as JSON Lines files in `data/db` (one per table, described by
//! `data/db/schema.sql`). [`build`] loads them into an SQLite database with every key and
//! constraint enforced, [`check`] runs the integrity checks of `data/db/checks.sql`, and
//! [`export`] writes the JSON files the engine and the web read (`data/items.json`,
//! `data/<class>/class.json`, ...). Those files are generated: edit the tables instead.

use rusqlite::types::{Value as Sql, ValueRef};
use rusqlite::{Connection, params_from_iter};
use serde_json::{Map, Number, Value, json};
use std::collections::HashMap;
use std::fmt;
use std::path::Path;

mod export;
pub use export::export;

/// What went wrong while loading or checking the tables: one line per problem.
#[derive(Debug)]
pub struct DataError(pub Vec<String>);

impl fmt::Display for DataError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0.join("\n"))
    }
}

impl std::error::Error for DataError {}

impl From<rusqlite::Error> for DataError {
    fn from(e: rusqlite::Error) -> Self {
        DataError(vec![e.to_string()])
    }
}

fn err(msg: impl Into<String>) -> DataError {
    DataError(vec![msg.into()])
}

/// A column as the schema declares it.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Kind {
    Boolean,
    Json,
    /// INTEGER, REAL, TEXT and NUMBER: the stored value as it is.
    Plain,
}

fn kind(decl: Option<&str>) -> Kind {
    match decl.map(str::to_ascii_uppercase).as_deref() {
        Some("BOOLEAN") => Kind::Boolean,
        Some("JSON") => Kind::Json,
        _ => Kind::Plain,
    }
}

/// Loads the tables of `dir` (schema.sql and one `<table>.jsonl` per table) into an
/// in-memory database, then checks every foreign key. A table with no file is empty.
pub fn build(dir: &Path) -> Result<Connection, DataError> {
    let schema = read(&dir.join("schema.sql"))?;
    let conn = Connection::open_in_memory()?;
    // Keys are checked once everything is loaded, so rows may come in any order.
    conn.execute_batch("PRAGMA foreign_keys = OFF")?;
    conn.execute_batch(&schema)?;
    let tables: Vec<String> = conn
        .prepare("SELECT name FROM sqlite_schema WHERE type = 'table' ORDER BY rowid")?
        .query_map([], |r| r.get(0))?
        .collect::<Result<_, _>>()?;
    let mut problems = Vec::new();
    conn.execute_batch("BEGIN")?;
    for table in &tables {
        let path = dir.join(format!("{table}.jsonl"));
        if !path.exists() {
            continue;
        }
        if let Err(e) = load(&conn, table, &read(&path)?) {
            problems.extend(e.0);
        }
    }
    conn.execute_batch("COMMIT")?;
    let mut fk = conn.prepare("PRAGMA foreign_key_check")?;
    let broken = fk.query_map([], |r| {
        Ok(format!(
            "{}: row {} has no matching row in {}",
            r.get::<_, String>(0)?,
            r.get::<_, i64>(1)
                .map(|n| n.to_string())
                .unwrap_or_default(),
            r.get::<_, String>(2)?
        ))
    })?;
    for b in broken {
        problems.push(b?);
    }
    drop(fk);
    conn.execute_batch("PRAGMA foreign_keys = ON")?;
    if problems.is_empty() {
        Ok(conn)
    } else {
        Err(DataError(problems))
    }
}

fn read(path: &Path) -> Result<String, DataError> {
    std::fs::read_to_string(path).map_err(|e| err(format!("{}: {e}", path.display())))
}

fn load(conn: &Connection, table: &str, text: &str) -> Result<(), DataError> {
    let columns: Vec<(String, Kind)> = conn
        .prepare(&format!("PRAGMA table_info(\"{table}\")"))?
        .query_map([], |r| {
            Ok((
                r.get::<_, String>(1)?,
                kind(r.get::<_, Option<String>>(2)?.as_deref()),
            ))
        })?
        .collect::<Result<_, _>>()?;
    let names: Vec<String> = columns.iter().map(|(c, _)| format!("\"{c}\"")).collect();
    let sql = format!(
        "INSERT INTO \"{table}\" ({}) VALUES ({})",
        names.join(", "),
        vec!["?"; names.len()].join(", ")
    );
    let mut insert = conn.prepare(&sql)?;
    let mut problems = Vec::new();
    for (n, line) in text
        .lines()
        .enumerate()
        .filter(|(_, l)| !l.trim().is_empty())
    {
        let at = format!("{table}.jsonl line {}", n + 1);
        let row: Map<String, Value> = match serde_json::from_str(line) {
            Ok(r) => r,
            Err(e) => {
                problems.push(format!("{at}: {e}"));
                continue;
            }
        };
        if let Some(k) = row.keys().find(|k| !columns.iter().any(|(c, _)| c == *k)) {
            problems.push(format!("{at}: no column {k}"));
            continue;
        }
        let values: Result<Vec<Sql>, String> = columns
            .iter()
            .map(|(c, k)| {
                to_sql(row.get(c).unwrap_or(&Value::Null), *k).map_err(|e| format!("{at}: {c} {e}"))
            })
            .collect();
        match values {
            Ok(v) => {
                if let Err(e) = insert.execute(params_from_iter(v)) {
                    problems.push(format!("{at}: {e}"));
                }
            }
            Err(e) => problems.push(e),
        }
    }
    if problems.is_empty() {
        Ok(())
    } else {
        Err(DataError(problems))
    }
}

fn to_sql(v: &Value, kind: Kind) -> Result<Sql, String> {
    Ok(match (v, kind) {
        (Value::Null, _) => Sql::Null,
        (_, Kind::Json) => Sql::Text(v.to_string()),
        (Value::Bool(b), Kind::Boolean) => Sql::Integer(*b as i64),
        (_, Kind::Boolean) => return Err(format!("must be true or false, not {v}")),
        (Value::Bool(_), _) => return Err("is a boolean; declare the column BOOLEAN".into()),
        (Value::Number(n), _) => match n.as_i64() {
            Some(i) => Sql::Integer(i),
            None => Sql::Real(n.as_f64().ok_or("is out of range")?),
        },
        (Value::String(s), _) => Sql::Text(s.clone()),
        _ => return Err("is a list or object; declare the column JSON".into()),
    })
}

fn from_sql(v: ValueRef<'_>, kind: Kind) -> Result<Value, DataError> {
    Ok(match (v, kind) {
        (ValueRef::Null, _) => Value::Null,
        (ValueRef::Integer(i), Kind::Boolean) => Value::Bool(i != 0),
        // A JSON column holding a number is stored as that number (NUMERIC affinity).
        (ValueRef::Text(t), Kind::Json) => {
            serde_json::from_slice(t).map_err(|e| err(e.to_string()))?
        }
        (ValueRef::Integer(i), _) => json!(i),
        (ValueRef::Real(f), _) => Number::from_f64(f)
            .map(Value::Number)
            .ok_or_else(|| err("not a finite number"))?,
        (ValueRef::Text(t), _) => Value::String(String::from_utf8_lossy(t).into_owned()),
        (ValueRef::Blob(_), _) => return Err(err("blob values are not used")),
    })
}

/// One integrity check of checks.sql that found rows breaking its rule.
#[derive(Debug)]
pub struct Failed {
    pub check: String,
    pub rows: Vec<String>,
}

/// Runs every check of `checks.sql` (a `-- check: <rule>` line, then a query returning the
/// rows that break it). Returns the checks that found rows.
pub fn check(conn: &Connection, checks_sql: &str) -> Result<Vec<Failed>, DataError> {
    let mut failed = Vec::new();
    for part in checks_sql.split("-- check: ").skip(1) {
        let (name, query) = part
            .split_once('\n')
            .ok_or_else(|| err("a check has no query"))?;
        let rows: Vec<String> = conn
            .prepare(query.trim())
            .map_err(|e| err(format!("check '{name}': {e}")))?
            .query_map([], |r| r.get::<_, String>(0))?
            .collect::<Result<_, _>>()?;
        if !rows.is_empty() {
            failed.push(Failed {
                check: name.trim().to_string(),
                rows,
            });
        }
    }
    Ok(failed)
}

/// Builds the tables of `dir` and runs its checks.sql: the database, or every problem found.
pub fn build_checked(dir: &Path) -> Result<Connection, DataError> {
    let conn = build(dir)?;
    let failed = check(&conn, &read(&dir.join("checks.sql"))?)?;
    if failed.is_empty() {
        return Ok(conn);
    }
    Err(DataError(
        failed
            .iter()
            .map(|f| {
                format!(
                    "check failed: {} ({} rows, first: {})",
                    f.check,
                    f.rows.len(),
                    f.rows[0]
                )
            })
            .collect(),
    ))
}

/// Rows of a query as JSON objects, columns in SELECT order, NULL columns left out. A
/// column `extra` (a JSON object) is merged into its row.
fn rows(conn: &Connection, sql: &str) -> Result<Vec<Map<String, Value>>, DataError> {
    let mut stmt = conn.prepare(sql)?;
    let cols: Vec<(String, Kind)> = stmt
        .columns()
        .iter()
        .map(|c| (c.name().to_string(), kind(c.decl_type())))
        .collect();
    let mut rows = stmt.query([])?;
    let mut out = Vec::new();
    while let Some(r) = rows.next()? {
        let mut m = Map::new();
        for (i, (name, k)) in cols.iter().enumerate() {
            let v = from_sql(r.get_ref(i)?, *k)?;
            match (name.as_str(), v) {
                (_, Value::Null) => {}
                ("extra", Value::Object(extra)) => m.extend(extra),
                (_, v) => {
                    m.insert(name.clone(), v);
                }
            }
        }
        out.push(m);
    }
    Ok(out)
}

/// Rows grouped by the text of their first `keys` columns, which are removed from each row.
fn grouped(
    conn: &Connection,
    sql: &str,
    keys: usize,
) -> Result<HashMap<String, Vec<Map<String, Value>>>, DataError> {
    let mut out: HashMap<String, Vec<Map<String, Value>>> = HashMap::new();
    for mut r in rows(conn, sql)? {
        let names: Vec<String> = r.keys().take(keys).cloned().collect();
        let key = names
            .iter()
            .map(|n| match r.shift_remove(n) {
                Some(Value::String(s)) => s,
                Some(v) => v.to_string(),
                None => String::new(),
            })
            .collect::<Vec<_>>()
            .join("\u{1f}");
        out.entry(key).or_default().push(r);
    }
    Ok(out)
}

fn key(parts: &[&Value]) -> String {
    parts
        .iter()
        .map(|v| match v {
            Value::String(s) => s.clone(),
            v => v.to_string(),
        })
        .collect::<Vec<_>>()
        .join("\u{1f}")
}

/// JSON text as the data files are written: one-space indentation, a list of plain values
/// on one line; or all on one line (`compact`).
pub fn to_text(v: &Value, compact: bool) -> String {
    let mut out = String::new();
    if compact {
        out.push_str(&v.to_string());
    } else {
        write_pretty(v, 0, &mut out);
    }
    out.push('\n');
    out
}

fn write_pretty(v: &Value, depth: usize, out: &mut String) {
    let pad = |d: usize, out: &mut String| {
        out.push('\n');
        out.push_str(&" ".repeat(d));
    };
    match v {
        Value::Object(m) if !m.is_empty() => {
            out.push('{');
            for (i, (k, x)) in m.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                pad(depth + 1, out);
                out.push_str(&Value::String(k.clone()).to_string());
                out.push_str(": ");
                write_pretty(x, depth + 1, out);
            }
            pad(depth, out);
            out.push('}');
        }
        Value::Array(a) if a.iter().any(|x| x.is_object() || x.is_array()) => {
            out.push('[');
            for (i, x) in a.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                pad(depth + 1, out);
                write_pretty(x, depth + 1, out);
            }
            pad(depth, out);
            out.push(']');
        }
        Value::Array(a) => {
            let parts: Vec<String> = a.iter().map(Value::to_string).collect();
            out.push('[');
            out.push_str(&parts.join(", "));
            out.push(']');
        }
        v => out.push_str(&v.to_string()),
    }
}

/// A Mermaid entity-relationship diagram of the schema: each table with its key columns
/// (primary and foreign), and a line per foreign key.
pub fn diagram(conn: &Connection) -> Result<String, DataError> {
    let tables: Vec<String> = conn
        .prepare("SELECT name FROM sqlite_schema WHERE type = 'table' ORDER BY rowid")?
        .query_map([], |r| r.get(0))?
        .collect::<Result<_, _>>()?;
    let mut out = String::from("erDiagram\n");
    let mut lines = Vec::new();
    for t in &tables {
        let fks: Vec<(i64, String, String)> = conn
            .prepare(&format!("PRAGMA foreign_key_list(\"{t}\")"))?
            .query_map([], |r| Ok((r.get(0)?, r.get(2)?, r.get(3)?)))?
            .collect::<Result<_, _>>()?;
        let cols: Vec<(String, String, i64)> = conn
            .prepare(&format!("PRAGMA table_info(\"{t}\")"))?
            .query_map([], |r| {
                Ok((
                    r.get(1)?,
                    r.get::<_, Option<String>>(2)?.unwrap_or_default(),
                    r.get(5)?,
                ))
            })?
            .collect::<Result<_, _>>()?;
        out.push_str(&format!("    \"{t}\" {{\n"));
        for (name, ty, pk) in &cols {
            let fk = fks.iter().any(|(_, _, from)| from == name);
            let marks: Vec<&str> = [(*pk > 0, "PK"), (fk, "FK")]
                .into_iter()
                .filter(|(on, _)| *on)
                .map(|(_, m)| m)
                .collect();
            if !marks.is_empty() {
                out.push_str(&format!("        {ty} {name} {}\n", marks.join(", ")));
            }
        }
        out.push_str("    }\n");
        let mut ids: Vec<i64> = fks.iter().map(|(id, _, _)| *id).collect();
        ids.dedup();
        for id in ids {
            let parent = &fks.iter().find(|(i, _, _)| *i == id).expect("listed").1;
            let via: Vec<&str> = fks
                .iter()
                .filter(|(i, _, _)| *i == id)
                .map(|(_, _, from)| from.as_str())
                .collect();
            lines.push(format!(
                "    \"{parent}\" ||--o{{ \"{t}\" : \"{}\"\n",
                via.join(", ")
            ));
        }
    }
    out.extend(lines);
    Ok(out)
}
