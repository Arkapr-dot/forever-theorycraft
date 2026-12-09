pub mod calculations;
pub mod packs;
use forever_engine::Character;
use rusqlite::{Connection, OptionalExtension, TransactionBehavior, params};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::path::PathBuf;
use uuid::Uuid;

type Result<T> = std::result::Result<T, Error>;

#[derive(Clone, Debug, Serialize)]
pub struct Error {
    pub kind: &'static str,
    pub message: String,
}

impl Error {
    fn new(kind: &'static str, message: impl Into<String>) -> Self {
        Self {
            kind,
            message: message.into(),
        }
    }
    pub fn unavailable() -> Self {
        Self::new(
            "storage",
            "Cannot access local character storage. Check disk space and folder permissions, then retry.",
        )
    }
    fn missing() -> Self {
        Self::new("missing", "This character or revision has been deleted.")
    }
    fn conflict() -> Self {
        Self::new(
            "conflict",
            "This character changed in another window. Keep your draft as a new character or reopen the saved version.",
        )
    }
    fn incompatible() -> Self {
        Self::new(
            "schema",
            "Unrecognized character database format. Open it with a compatible version of Forever Theorycraft.",
        )
    }
}

impl From<rusqlite::Error> for Error {
    fn from(error: rusqlite::Error) -> Self {
        use rusqlite::ErrorCode::{DatabaseBusy, DatabaseLocked};
        match error {
            rusqlite::Error::SqliteFailure(code, _)
                if matches!(code.code, DatabaseBusy | DatabaseLocked) =>
            {
                Self::new(
                    "busy",
                    "Another operation is writing to the local database. Retry when it finishes.",
                )
            }
            _ => Self::unavailable(),
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ChangeRequest {
    pub request_id: Uuid,
    pub change: Change,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum Change {
    Save {
        profile_id: Uuid,
        expected_revision: Option<Uuid>,
        document: Character,
    },
    Duplicate {
        profile_id: Uuid,
        source_id: Uuid,
        expected_revision: Uuid,
    },
    Delete {
        profile_id: Uuid,
        expected_revision: Uuid,
    },
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Profile {
    pub id: String,
    pub revision_id: String,
    pub parent_revision: Option<String>,
    pub copied_from_revision: Option<String>,
    pub created_ms: i64,
    pub modified_ms: i64,
    pub document: Character,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Summary {
    pub id: String,
    pub revision_id: String,
    pub name: String,
    pub race: Option<String>,
    pub class_name: Option<String>,
    pub level: Option<u32>,
    pub modified_ms: i64,
}

#[derive(Clone)]
pub struct Store {
    path: PathBuf,
}

impl Store {
    pub fn new(path: PathBuf) -> Self {
        Self { path }
    }

    fn connect(&self) -> Result<Connection> {
        if let Some(parent) = self.path.parent() {
            std::fs::create_dir_all(parent).map_err(|_| Error::unavailable())?;
        }
        let mut db = Connection::open(&self.path)?;
        db.busy_timeout(std::time::Duration::from_secs(2))?;
        db.pragma_update(None, "foreign_keys", true)?;
        match schema_version(&db)? {
            1 => return Ok(db),
            0 => (),
            _ => return Err(Error::incompatible()),
        }
        let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
        match schema_version(&tx)? {
            0 => {
                let objects: i64 = tx.query_row(
                    "SELECT COUNT(*) FROM sqlite_schema WHERE name NOT LIKE 'sqlite_%'",
                    [],
                    |r| r.get(0),
                )?;
                if objects != 0 {
                    return Err(Error::incompatible());
                }
                tx.execute_batch(include_str!("schema.sql"))?;
            }
            1 => (),
            _ => return Err(Error::incompatible()),
        }
        tx.commit()?;
        Ok(db)
    }

    pub fn list(&self) -> Result<Vec<Summary>> {
        let db = self.connect()?;
        let mut query = db.prepare(
            "SELECT p.id, r.id, json_extract(r.document,'$.name'),
            json_extract(r.document,'$.race'), json_extract(r.document,'$.className'),
            json_extract(r.document,'$.level'), r.modified_ms
            FROM profiles p JOIN revisions r ON r.id=p.head
            ORDER BY r.modified_ms DESC, p.id",
        )?;
        Ok(query
            .query_map([], |r| {
                Ok(Summary {
                    id: r.get(0)?,
                    revision_id: r.get(1)?,
                    name: r.get(2)?,
                    race: r.get(3)?,
                    class_name: r.get(4)?,
                    level: r.get(5)?,
                    modified_ms: r.get(6)?,
                })
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?)
    }

    pub fn open(&self, id: Uuid) -> Result<Profile> {
        let db = self.connect()?;
        read_revision(
            &db,
            "(SELECT head FROM profiles WHERE id=?1)",
            &id.to_string(),
        )
    }

    pub fn apply(&self, request: &ChangeRequest) -> Result<Option<Profile>> {
        let mut db = self.connect()?;
        let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let key = request.request_id.to_string();
        let fingerprint =
            hash(&serde_json::to_vec(&request.change).map_err(|_| Error::unavailable())?);
        let receipt = tx
            .query_row(
                "SELECT fingerprint, revision FROM operations WHERE id=?1",
                [&key],
                |r| Ok((r.get::<_, String>(0)?, r.get::<_, Option<String>>(1)?)),
            )
            .optional()?;
        if let Some((saved, revision)) = receipt {
            if saved != fingerprint {
                return Err(Error::new(
                    "request",
                    "This request identifier already refers to a different edit.",
                ));
            }
            return revision.map(|id| read_revision(&tx, "?1", &id)).transpose();
        }

        let revision = match &request.change {
            Change::Save {
                profile_id,
                expected_revision,
                document,
            } => Some(write_revision(
                &tx,
                &key,
                *profile_id,
                *expected_revision,
                None,
                document,
            )?),
            Change::Duplicate {
                profile_id,
                source_id,
                expected_revision,
            } => {
                check_head(&tx, *source_id, Some(*expected_revision))?;
                let mut source = read_revision(&tx, "?1", &expected_revision.to_string())?;
                source.document.name.push_str(" (copy)");
                Some(write_revision(
                    &tx,
                    &key,
                    *profile_id,
                    None,
                    Some(*expected_revision),
                    &source.document,
                )?)
            }
            Change::Delete {
                profile_id,
                expected_revision,
            } => {
                check_head(&tx, *profile_id, Some(*expected_revision))?;
                tx.execute("DELETE FROM profiles WHERE id=?1", [profile_id.to_string()])?;
                None
            }
        };
        tx.execute(
            "INSERT INTO operations(id,fingerprint,revision) VALUES (?1,?2,?3)",
            params![key, fingerprint, revision.as_ref().map(|p| &p.revision_id)],
        )?;
        tx.commit()?;
        Ok(revision)
    }
}

fn hash(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

fn schema_version(db: &Connection) -> Result<i64> {
    Ok(db.query_row("PRAGMA user_version", [], |r| r.get(0))?)
}

fn check_head(db: &Connection, profile: Uuid, expected: Option<Uuid>) -> Result<()> {
    let head: Option<String> = db
        .query_row(
            "SELECT head FROM profiles WHERE id=?1",
            [profile.to_string()],
            |r| r.get(0),
        )
        .optional()?;
    if head.is_none() && expected.is_some() {
        return Err(Error::missing());
    }
    if head != expected.map(|id| id.to_string()) {
        return Err(Error::conflict());
    }
    Ok(())
}

fn write_revision(
    db: &Connection,
    key: &str,
    profile: Uuid,
    expected: Option<Uuid>,
    copied_from: Option<Uuid>,
    document: &Character,
) -> Result<Profile> {
    document
        .validate()
        .map_err(|msg| Error::new("validation", msg))?;
    check_head(db, profile, expected)?;
    let id = profile.to_string();
    let now: i64 = db.query_row(
        "SELECT CAST(unixepoch('subsec') * 1000 AS INTEGER)",
        [],
        |r| r.get(0),
    )?;
    if expected.is_none() {
        db.execute(
            "INSERT INTO profiles(id,created_ms) VALUES (?1,?2)",
            params![id, now],
        )?;
    }
    let body = serde_json::to_string(document).map_err(|_| Error::unavailable())?;
    db.execute(
        "INSERT INTO revisions(id,profile_id,parent,copied_from,modified_ms,document,document_hash)
        VALUES (?1,?2,?3,?4,?5,?6,?7)",
        params![
            key,
            id,
            expected.map(|x| x.to_string()),
            copied_from.map(|x| x.to_string()),
            now,
            body,
            hash(body.as_bytes())
        ],
    )?;
    db.execute("UPDATE profiles SET head=?1 WHERE id=?2", params![key, id])?;
    read_revision(db, "?1", key)
}

fn read_revision(db: &Connection, selector: &str, key: &str) -> Result<Profile> {
    // The selector is one of two internal SQL expressions. All caller input is bound.
    let sql = format!(
        "SELECT p.id, r.id, r.parent, r.copied_from, p.created_ms, r.modified_ms, r.document, r.document_hash
        FROM revisions r JOIN profiles p ON p.id=r.profile_id WHERE r.id={selector}"
    );
    let row = db
        .query_row(&sql, [key], |r| {
            Ok((
                r.get(0)?,
                r.get(1)?,
                r.get(2)?,
                r.get(3)?,
                r.get(4)?,
                r.get(5)?,
                r.get::<_, String>(6)?,
                r.get::<_, String>(7)?,
            ))
        })
        .optional()?
        .ok_or_else(Error::missing)?;
    if hash(row.6.as_bytes()) != row.7 {
        return Err(Error::new(
            "integrity",
            "This saved revision failed its integrity check. Keep a copy of the database and restore a known-good backup.",
        ));
    }
    let document: Character = serde_json::from_str(&row.6).map_err(|_| Error::incompatible())?;
    document.validate().map_err(|_| Error::incompatible())?;
    Ok(Profile {
        id: row.0,
        revision_id: row.1,
        parent_revision: row.2,
        copied_from_revision: row.3,
        created_ms: row.4,
        modified_ms: row.5,
        document,
    })
}
