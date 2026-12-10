// MeshyForge — local conversion ledger (ADR-0025, migration 005)
//
// One row per local conversion attempt. See `migrations/005_asset_conversions.sql`
// for why the ledger exists (recovery, exclusion, integrity over time).
//
// Kept apart from `database.rs` on purpose: that file is the asset read/write
// model, this is a process ledger with its own lifecycle.

use super::database::Database;
use rusqlite::{params, OptionalExtension};
use serde::Serialize;

pub const STATUS_RUNNING: &str = "running";
pub const STATUS_SUCCEEDED: &str = "succeeded";
pub const STATUS_FAILED: &str = "failed";
pub const STATUS_INTERRUPTED: &str = "interrupted";

/// One ledger row as it crosses IPC (`list_asset_conversions`).
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ConversionRecord {
    pub id: String,
    pub asset_id: String,
    pub source_key: String,
    pub source_format: String,
    pub target_format: String,
    pub output_key: String,
    pub status: String,
    pub error_code: Option<String>,
    pub input_sha256: Option<String>,
    pub output_sha256: Option<String>,
    pub input_bytes: i64,
    pub output_bytes: i64,
    pub vertices: i64,
    pub triangles: i64,
    pub dropped: Vec<String>,
    pub started_at: i64,
    pub finished_at: i64,
}

pub struct NewConversion<'a> {
    pub id: &'a str,
    pub asset_id: &'a str,
    pub source_key: &'a str,
    pub source_format: &'a str,
    pub target_format: &'a str,
    pub output_key: &'a str,
}

/// What the engine measured, recorded when a conversion commits.
pub struct ConversionOutcome<'a> {
    pub input_sha256: &'a str,
    pub output_sha256: &'a str,
    pub input_bytes: u64,
    pub output_bytes: u64,
    pub vertices: u64,
    pub triangles: u64,
    pub dropped: &'a [&'static str],
}

#[derive(Debug, PartialEq, Eq)]
pub enum BeginConversion {
    Started,
    /// Another conversion of this asset to this format is already running.
    AlreadyRunning,
}

#[derive(Debug, PartialEq, Eq)]
pub enum CompleteConversion {
    Committed,
    /// The asset row disappeared, or its `file_paths` is unreadable.
    AssetUnavailable,
    /// The ledger row is no longer `running` (it was interrupted meanwhile).
    NotRunning,
}

const SELECT_COLUMNS: &str = "id, asset_id, source_key, source_format, target_format, output_key,
     status, error_code, input_sha256, output_sha256, input_bytes, output_bytes,
     vertices, triangles, dropped, started_at, finished_at";

fn record_from_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<ConversionRecord> {
    let dropped_json: String = row.get(14)?;
    Ok(ConversionRecord {
        id: row.get(0)?,
        asset_id: row.get(1)?,
        source_key: row.get(2)?,
        source_format: row.get(3)?,
        target_format: row.get(4)?,
        output_key: row.get(5)?,
        status: row.get(6)?,
        error_code: row.get(7)?,
        input_sha256: row.get(8)?,
        output_sha256: row.get(9)?,
        input_bytes: row.get(10)?,
        output_bytes: row.get(11)?,
        vertices: row.get(12)?,
        triangles: row.get(13)?,
        // An unreadable list degrades to empty rather than failing the read:
        // the ledger must stay listable even if one row is damaged.
        dropped: serde_json::from_str(&dropped_json).unwrap_or_default(),
        started_at: row.get(15)?,
        finished_at: row.get(16)?,
    })
}

fn is_unique_violation(error: &rusqlite::Error) -> bool {
    matches!(
        error,
        rusqlite::Error::SqliteFailure(failure, _)
            if failure.extended_code == rusqlite::ffi::SQLITE_CONSTRAINT_UNIQUE
    )
}

fn clamp_i64(value: u64) -> i64 {
    i64::try_from(value).unwrap_or(i64::MAX)
}

impl Database {
    /// Record the start of a conversion. The partial unique index makes
    /// "already running" an answer from SQLite, not from an in-process flag.
    pub fn begin_conversion(
        &self,
        new: &NewConversion<'_>,
    ) -> Result<BeginConversion, rusqlite::Error> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| rusqlite::Error::InvalidQuery)?;
        let inserted = conn.execute(
            "INSERT INTO asset_conversions
                 (id, asset_id, source_key, source_format, target_format, output_key,
                  status, started_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![
                new.id,
                new.asset_id,
                new.source_key,
                new.source_format,
                new.target_format,
                new.output_key,
                STATUS_RUNNING,
                chrono::Utc::now().timestamp_millis(),
            ],
        );
        match inserted {
            Ok(_) => Ok(BeginConversion::Started),
            Err(error) if is_unique_violation(&error) => Ok(BeginConversion::AlreadyRunning),
            Err(error) => Err(error),
        }
    }

    /// Commit a finished conversion: register the output under `output_key` in
    /// the asset's `file_paths` AND mark the ledger row succeeded, in ONE
    /// transaction. Either both are visible or neither is — a registered file
    /// with no ledger row (or the reverse) cannot be observed.
    pub fn complete_conversion(
        &self,
        id: &str,
        asset_id: &str,
        output_key: &str,
        output_path: &str,
        outcome: &ConversionOutcome<'_>,
    ) -> Result<CompleteConversion, rusqlite::Error> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| rusqlite::Error::InvalidQuery)?;
        let transaction = conn.unchecked_transaction()?;

        let raw: Option<String> = transaction
            .query_row(
                "SELECT file_paths FROM assets WHERE id = ?1",
                params![asset_id],
                |row| row.get(0),
            )
            .optional()?;
        let Some(mut file_paths) = raw
            .as_deref()
            .and_then(|raw| serde_json::from_str::<serde_json::Value>(raw).ok())
            .and_then(|value| value.as_object().cloned())
        else {
            return Ok(CompleteConversion::AssetUnavailable);
        };
        file_paths.insert(
            output_key.to_string(),
            serde_json::Value::String(output_path.to_string()),
        );

        let now = chrono::Utc::now().timestamp_millis();
        let finalized = transaction.execute(
            "UPDATE asset_conversions
             SET status = ?2, input_sha256 = ?3, output_sha256 = ?4, input_bytes = ?5,
                 output_bytes = ?6, vertices = ?7, triangles = ?8, dropped = ?9,
                 finished_at = ?10, error_code = NULL
             WHERE id = ?1 AND status = ?11",
            params![
                id,
                STATUS_SUCCEEDED,
                outcome.input_sha256,
                outcome.output_sha256,
                clamp_i64(outcome.input_bytes),
                clamp_i64(outcome.output_bytes),
                clamp_i64(outcome.vertices),
                clamp_i64(outcome.triangles),
                serde_json::to_string(outcome.dropped).unwrap_or_else(|_| "[]".to_string()),
                now,
                STATUS_RUNNING,
            ],
        )?;
        if finalized == 0 {
            // Dropping the transaction rolls back; nothing was registered.
            return Ok(CompleteConversion::NotRunning);
        }
        transaction.execute(
            "UPDATE assets SET file_paths = ?2, updated_at = ?3 WHERE id = ?1",
            params![
                asset_id,
                serde_json::Value::Object(file_paths).to_string(),
                now
            ],
        )?;
        transaction.commit()?;
        Ok(CompleteConversion::Committed)
    }

    /// Mark a running conversion failed with the engine's stable code.
    pub fn fail_conversion(&self, id: &str, error_code: &str) -> Result<(), rusqlite::Error> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| rusqlite::Error::InvalidQuery)?;
        conn.execute(
            "UPDATE asset_conversions SET status = ?2, error_code = ?3, finished_at = ?4
             WHERE id = ?1 AND status = ?5",
            params![
                id,
                STATUS_FAILED,
                error_code,
                chrono::Utc::now().timestamp_millis(),
                STATUS_RUNNING,
            ],
        )?;
        Ok(())
    }

    /// Startup recovery: every row still `running` belongs to a process that
    /// did not survive. Mark them `interrupted` and return the affected asset
    /// ids so the caller can sweep their temporary files.
    pub fn interrupt_running_conversions(&self) -> Result<Vec<String>, rusqlite::Error> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| rusqlite::Error::InvalidQuery)?;
        let transaction = conn.unchecked_transaction()?;
        let asset_ids = {
            let mut statement = transaction.prepare(
                "SELECT DISTINCT asset_id FROM asset_conversions
                 WHERE status = ?1 ORDER BY asset_id",
            )?;
            let rows = statement.query_map(params![STATUS_RUNNING], |row| row.get(0))?;
            rows.collect::<Result<Vec<String>, _>>()?
        };
        transaction.execute(
            "UPDATE asset_conversions SET status = ?2, error_code = ?3, finished_at = ?4
             WHERE status = ?1",
            params![
                STATUS_RUNNING,
                STATUS_INTERRUPTED,
                "CONVERT_INTERRUPTED",
                chrono::Utc::now().timestamp_millis(),
            ],
        )?;
        transaction.commit()?;
        Ok(asset_ids)
    }

    /// Every conversion attempt for one asset, newest first.
    pub fn list_conversions(
        &self,
        asset_id: &str,
    ) -> Result<Vec<ConversionRecord>, rusqlite::Error> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| rusqlite::Error::InvalidQuery)?;
        let mut statement = conn.prepare(&format!(
            "SELECT {SELECT_COLUMNS} FROM asset_conversions
             WHERE asset_id = ?1 ORDER BY started_at DESC, id ASC"
        ))?;
        let rows = statement.query_map(params![asset_id], record_from_row)?;
        rows.collect()
    }

    /// The most recent successful conversion that produced `output_key` — the
    /// row whose `output_sha256` describes the file currently registered there.
    pub fn latest_successful_conversion(
        &self,
        asset_id: &str,
        output_key: &str,
    ) -> Result<Option<ConversionRecord>, rusqlite::Error> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| rusqlite::Error::InvalidQuery)?;
        conn.query_row(
            &format!(
                "SELECT {SELECT_COLUMNS} FROM asset_conversions
                 WHERE asset_id = ?1 AND output_key = ?2 AND status = ?3
                 ORDER BY finished_at DESC, id ASC LIMIT 1"
            ),
            params![asset_id, output_key, STATUS_SUCCEEDED],
            record_from_row,
        )
        .optional()
    }

    /// Unregister one `file_paths` key (used to repair a converted output that
    /// is missing or no longer matches its recorded digest). Returns whether
    /// the key was present.
    pub fn remove_file_path_key(&self, asset_id: &str, key: &str) -> Result<bool, rusqlite::Error> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| rusqlite::Error::InvalidQuery)?;
        let transaction = conn.unchecked_transaction()?;
        let raw: Option<String> = transaction
            .query_row(
                "SELECT file_paths FROM assets WHERE id = ?1",
                params![asset_id],
                |row| row.get(0),
            )
            .optional()?;
        let Some(mut file_paths) = raw
            .as_deref()
            .and_then(|raw| serde_json::from_str::<serde_json::Value>(raw).ok())
            .and_then(|value| value.as_object().cloned())
        else {
            return Ok(false);
        };
        if file_paths.remove(key).is_none() {
            return Ok(false);
        }
        transaction.execute(
            "UPDATE assets SET file_paths = ?2, updated_at = ?3 WHERE id = ?1",
            params![
                asset_id,
                serde_json::Value::Object(file_paths).to_string(),
                chrono::Utc::now().timestamp_millis(),
            ],
        )?;
        transaction.commit()?;
        Ok(true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::meshy::models::AssetRecord;

    fn asset(id: &str, file_paths: &str) -> AssetRecord {
        AssetRecord {
            rights: Default::default(),
            id: id.to_string(),
            meshy_type: "text-to-3d".to_string(),
            parent_task_id: None,
            prompt: None,
            image_url: None,
            ai_model: None,
            status: "SUCCEEDED".to_string(),
            progress: 100,
            consumed_credits: 0,
            thumbnail_path: None,
            file_paths_json: file_paths.to_string(),
            texture_paths_json: "[]".to_string(),
            notes: String::new(),
            tags_json: "[]".to_string(),
            created_at: 1,
            started_at: 1,
            finished_at: 1,
            downloaded_at: 1,
            error_message: None,
            has_textures: false,
            has_rig: false,
            has_animation: false,
            favorite: false,
            last_viewed_at: 0,
        }
    }

    fn new_conversion<'a>(id: &'a str, asset_id: &'a str, target: &'a str) -> NewConversion<'a> {
        NewConversion {
            id,
            asset_id,
            source_key: "glb",
            source_format: "glb",
            target_format: target,
            output_key: "localConversion.stl",
        }
    }

    fn outcome() -> ConversionOutcome<'static> {
        ConversionOutcome {
            input_sha256: "aa",
            output_sha256: "bb",
            input_bytes: 10,
            output_bytes: 20,
            vertices: 3,
            triangles: 1,
            dropped: &["materials", "textures"],
        }
    }

    fn database_with_asset() -> Database {
        let db = Database::open_in_memory().unwrap();
        db.insert_asset(&asset("a1", r#"{"glb":"/assets/a1/model.glb"}"#))
            .unwrap();
        db
    }

    #[test]
    fn a_second_running_conversion_for_the_same_target_is_refused() {
        let db = database_with_asset();
        assert_eq!(
            db.begin_conversion(&new_conversion("c1", "a1", "stl"))
                .unwrap(),
            BeginConversion::Started
        );
        assert_eq!(
            db.begin_conversion(&new_conversion("c2", "a1", "stl"))
                .unwrap(),
            BeginConversion::AlreadyRunning
        );
        // A different target format is independent work.
        assert_eq!(
            db.begin_conversion(&new_conversion("c3", "a1", "obj"))
                .unwrap(),
            BeginConversion::Started
        );
    }

    #[test]
    fn finishing_a_conversion_frees_the_slot_for_a_retry() {
        let db = database_with_asset();
        db.begin_conversion(&new_conversion("c1", "a1", "stl"))
            .unwrap();
        db.fail_conversion("c1", "CONVERT_SOURCE_CORRUPT").unwrap();

        assert_eq!(
            db.begin_conversion(&new_conversion("c2", "a1", "stl"))
                .unwrap(),
            BeginConversion::Started
        );
        let rows = db.list_conversions("a1").unwrap();
        let failed = rows.iter().find(|row| row.id == "c1").unwrap();
        assert_eq!(failed.status, STATUS_FAILED);
        assert_eq!(failed.error_code.as_deref(), Some("CONVERT_SOURCE_CORRUPT"));
        assert!(failed.finished_at > 0);
    }

    #[test]
    fn completing_registers_the_file_and_the_ledger_row_together() {
        let db = database_with_asset();
        db.begin_conversion(&new_conversion("c1", "a1", "stl"))
            .unwrap();

        let result = db
            .complete_conversion(
                "c1",
                "a1",
                "localConversion.stl",
                "/assets/a1/converted_model.stl",
                &outcome(),
            )
            .unwrap();
        assert_eq!(result, CompleteConversion::Committed);

        let file_paths: serde_json::Value =
            serde_json::from_str(&db.get_asset_file_paths("a1").unwrap().unwrap()).unwrap();
        assert_eq!(
            file_paths["glb"], "/assets/a1/model.glb",
            "existing keys kept"
        );
        assert_eq!(
            file_paths["localConversion.stl"],
            "/assets/a1/converted_model.stl"
        );

        let row = db
            .latest_successful_conversion("a1", "localConversion.stl")
            .unwrap()
            .unwrap();
        assert_eq!(row.status, STATUS_SUCCEEDED);
        assert_eq!(row.output_sha256.as_deref(), Some("bb"));
        assert_eq!(row.triangles, 1);
        assert_eq!(row.dropped, ["materials", "textures"]);
    }

    /// The transaction is the point: a ledger row that is no longer running
    /// must NOT leave the file registered.
    #[test]
    fn completing_an_interrupted_conversion_registers_nothing() {
        let db = database_with_asset();
        db.begin_conversion(&new_conversion("c1", "a1", "stl"))
            .unwrap();
        assert_eq!(db.interrupt_running_conversions().unwrap(), ["a1"]);

        let result = db
            .complete_conversion("c1", "a1", "localConversion.stl", "/x.stl", &outcome())
            .unwrap();
        assert_eq!(result, CompleteConversion::NotRunning);

        let raw = db.get_asset_file_paths("a1").unwrap().unwrap();
        assert!(
            !raw.contains("localConversion"),
            "nothing registered: {raw}"
        );
        assert_eq!(
            db.list_conversions("a1").unwrap()[0].status,
            STATUS_INTERRUPTED
        );
    }

    #[test]
    fn completing_for_a_vanished_asset_reports_it() {
        let db = database_with_asset();
        db.begin_conversion(&new_conversion("c1", "a1", "stl"))
            .unwrap();
        db.delete_asset("a1").unwrap();

        let result = db
            .complete_conversion("c1", "a1", "localConversion.stl", "/x.stl", &outcome())
            .unwrap();
        assert_eq!(result, CompleteConversion::AssetUnavailable);
        // ON DELETE CASCADE removed the ledger rows with the asset.
        assert!(db.list_conversions("a1").unwrap().is_empty());
    }

    #[test]
    fn startup_recovery_interrupts_only_running_rows_and_is_idempotent() {
        let db = database_with_asset();
        db.begin_conversion(&new_conversion("done", "a1", "stl"))
            .unwrap();
        db.complete_conversion("done", "a1", "localConversion.stl", "/x.stl", &outcome())
            .unwrap();
        db.begin_conversion(&new_conversion("stuck", "a1", "obj"))
            .unwrap();

        assert_eq!(db.interrupt_running_conversions().unwrap(), ["a1"]);
        assert!(db.interrupt_running_conversions().unwrap().is_empty());

        let rows = db.list_conversions("a1").unwrap();
        let status = |id: &str| rows.iter().find(|row| row.id == id).unwrap().status.clone();
        assert_eq!(status("done"), STATUS_SUCCEEDED);
        assert_eq!(status("stuck"), STATUS_INTERRUPTED);
        // The interrupted slot is free again.
        assert_eq!(
            db.begin_conversion(&new_conversion("again", "a1", "obj"))
                .unwrap(),
            BeginConversion::Started
        );
    }

    #[test]
    fn removing_a_file_path_key_reports_whether_it_existed() {
        let db = database_with_asset();
        assert!(db.remove_file_path_key("a1", "glb").unwrap());
        assert!(!db.remove_file_path_key("a1", "glb").unwrap());
        assert!(!db.remove_file_path_key("missing", "glb").unwrap());
        assert_eq!(db.get_asset_file_paths("a1").unwrap().unwrap(), "{}");
    }

    #[test]
    fn a_conversion_for_an_unknown_asset_is_a_foreign_key_error_not_already_running() {
        let db = Database::open_in_memory().unwrap();
        assert!(db
            .begin_conversion(&new_conversion("c1", "ghost", "stl"))
            .is_err());
    }
}
