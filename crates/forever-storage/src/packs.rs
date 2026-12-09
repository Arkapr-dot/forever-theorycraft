//! Separate database so a pack change cannot rewrite a character revision.
use super::{Error, Result, Store};
use forever_data::{Inspection, Manifest, ValidatedPack, bytes, inspect, load_validated};
use rusqlite::{Connection, OptionalExtension, TransactionBehavior, params};
use serde::Serialize;

#[derive(Debug, Serialize)]
pub struct Library {
    pub active: Option<Inspection>,
    pub retained: Vec<Manifest>,
}

fn invalid(s: impl Into<String>) -> Error {
    Error::new("pack", s)
}
fn eligible(input: &[u8]) -> Result<ValidatedPack> {
    let p = load_validated(input).map_err(invalid)?;
    if p.pack().data.build.product != "wowf" {
        return Err(invalid(
            "Synthetic packs cannot be activated. Open the synthetic demonstration from Character Builder.",
        ));
    }
    Ok(p)
}
fn active(db: &Connection) -> Result<Option<String>> {
    Ok(db
        .query_row("SELECT digest FROM active WHERE slot=1", [], |row| {
            row.get(0)
        })
        .optional()?)
}
fn stored(db: &Connection, id: &str) -> Result<ValidatedPack> {
    let raw: Vec<u8> = db
        .query_row("SELECT payload FROM packs WHERE digest=?1", [id], |row| {
            row.get(0)
        })
        .optional()?
        .ok_or_else(|| invalid("Requested pack is not installed."))?;
    let pack = eligible(&raw)?;
    if pack.pack().manifest.digest != id {
        return Err(invalid("Stored pack identity failed verification."));
    }
    Ok(pack)
}
impl Store {
    fn packs_db(&self) -> Result<Connection> {
        let path = self.path.with_file_name("data-packs.sqlite3");
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|_| Error::unavailable())?
        }
        let mut db = Connection::open(path)?;
        db.busy_timeout(std::time::Duration::from_secs(2))?;
        db.pragma_update(None, "foreign_keys", true)?;
        let version =
            |db: &Connection| db.query_row("PRAGMA user_version", [], |r| r.get::<_, u32>(0));
        match version(&db)? {
            1 => return Ok(db),
            0 => (),
            _ => return Err(Error::incompatible()),
        }
        let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
        match version(&tx)? {
            1 => (),
            0 => {
                let count: u32 = tx.query_row(
                    "SELECT count(*) FROM sqlite_schema WHERE name NOT LIKE 'sqlite_%'",
                    [],
                    |r| r.get(0),
                )?;
                if count != 0 {
                    return Err(Error::incompatible());
                }
                tx.execute_batch("CREATE TABLE packs(digest TEXT PRIMARY KEY NOT NULL, identity BLOB UNIQUE NOT NULL, manifest BLOB NOT NULL, payload BLOB NOT NULL);
                 CREATE TABLE active(slot INTEGER PRIMARY KEY CHECK(slot=1), digest TEXT NOT NULL REFERENCES packs(digest));
                 PRAGMA user_version=1;")?;
            }
            _ => return Err(Error::incompatible()),
        }
        tx.commit()?;
        Ok(db)
    }
    pub(super) fn active_digest(&self) -> Result<Option<String>> {
        active(&self.packs_db()?)
    }

    pub(super) fn selected_pack(&self, expected: &str) -> Result<ValidatedPack> {
        let mut db = self.packs_db()?;
        let tx = db.transaction()?;
        if active(&tx)?.as_deref() != Some(expected) {
            return Err(Error::selection_changed());
        }
        stored(&tx, expected)
    }

    pub fn pack_library(&self) -> Result<Library> {
        let mut db = self.packs_db()?;
        let tx = db.transaction()?;
        let current = active(&tx)?
            .map(|id| stored(&tx, &id).map(|p| inspect(p.pack())))
            .transpose()?;
        let mut query = tx.prepare("SELECT manifest FROM packs ORDER BY digest")?;
        let rows = query.query_map([], |r| r.get::<_, Vec<u8>>(0))?;
        let mut retained = Vec::new();
        for row in rows {
            retained.push(forever_data::decode(&row?).map_err(invalid)?)
        }
        Ok(Library {
            active: current,
            retained,
        })
    }
    pub fn preview_pack(input: &[u8]) -> Result<Inspection> {
        Ok(inspect(eligible(input)?.pack()))
    }
    /// A preview digest guards the inspected bytes; the expected active pointer guards competing windows.
    pub fn activate_pack(
        &self,
        input: Option<&[u8]>,
        digest: &str,
        expected: Option<&str>,
    ) -> Result<()> {
        let incoming = input.map(eligible).transpose()?;
        if incoming
            .as_ref()
            .is_some_and(|p| p.pack().manifest.digest != digest)
        {
            return Err(invalid("Pack changed since preview."));
        }
        let mut db = self.packs_db()?;
        let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let current = active(&tx)?;
        if current.as_deref() != Some(digest) && current.as_deref() != expected {
            return Err(invalid(
                "Active pack changed in another window. Refresh and review again.",
            ));
        }
        if let Some(ref incoming) = incoming {
            let p = incoming.pack();
            let identity = bytes(&(&p.data.build, &p.data.pack_version)).map_err(invalid)?;
            let previous: Option<String> = tx
                .query_row(
                    "SELECT digest FROM packs WHERE identity=?1",
                    [&identity],
                    |r| r.get(0),
                )
                .optional()?;
            if previous
                .as_deref()
                .is_some_and(|existing| existing != digest)
            {
                return Err(invalid(
                    "Build and pack version already identify different immutable content.",
                ));
            }
            if previous.is_none() {
                tx.execute(
                    "INSERT INTO packs(digest,identity,manifest,payload) VALUES(?1,?2,?3,?4)",
                    params![
                        digest,
                        identity,
                        bytes(&p.manifest).map_err(invalid)?,
                        bytes(p).map_err(invalid)?
                    ],
                )?;
            }
        }
        stored(&tx, digest)?;
        tx.execute("INSERT INTO active(slot,digest) VALUES(1,?1) ON CONFLICT(slot) DO UPDATE SET digest=excluded.digest",[digest])?;
        tx.commit()?;
        Ok(())
    }
}
