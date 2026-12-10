// MeshyForge — task tracking ledger (ADR-0026, migration 006)
//
// One row per provider task the app follows to its end. See
// `migrations/006_task_tracking.sql` for why the ledger exists and what each
// state means. The tracker (`src-tauri/src/tracker.rs`) is the only writer
// after creation; this file is its storage API.
//
// Kept apart from `database.rs` for the same reason as `conversions.rs`: this
// is a process ledger with its own lifecycle, not the asset read/write model.

use super::database::Database;
use rusqlite::params;
use serde::Serialize;

pub const STATE_TRACKING: &str = "tracking";
pub const STATE_DOWNLOADING: &str = "downloading";
pub const STATE_SETTLED: &str = "settled";
pub const STATE_FAILED: &str = "failed";
pub const STATE_CANCELED: &str = "canceled";
pub const STATE_LOST: &str = "lost";
pub const STATE_DOWNLOAD_FAILED: &str = "download_failed";

/// One ledger row, as the tracker reads it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrackedTask {
    pub task_id: String,
    pub task_type: String,
    pub state: String,
    pub attempts: i64,
    pub last_error_code: Option<String>,
    pub next_attempt_at: i64,
    pub created_at: i64,
}

/// A task still being followed, as it crosses IPC (`list_tracked_tasks`).
/// `status` and `progress` come from the asset row, so the task monitor shows
/// the last state the tracker persisted.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct TrackedTaskView {
    pub task_id: String,
    pub task_type: String,
    pub state: String,
    pub status: String,
    pub progress: i64,
    pub created_at: i64,
}

fn now_ms() -> i64 {
    chrono::Utc::now().timestamp_millis()
}

impl Database {
    /// Start following a task. Idempotent: a task already in the ledger keeps
    /// its row, so a repeated call can never restart a finished task.
    pub fn track_task(&self, task_id: &str, task_type: &str) -> Result<(), rusqlite::Error> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| rusqlite::Error::InvalidQuery)?;
        let now = now_ms();
        conn.execute(
            "INSERT OR IGNORE INTO task_tracking
                 (task_id, task_type, state, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?4)",
            params![task_id, task_type, STATE_TRACKING, now],
        )?;
        Ok(())
    }

    /// Rows in `state` whose `next_attempt_at` has passed, oldest first.
    pub fn due_tracked_tasks(
        &self,
        state: &str,
        now: i64,
    ) -> Result<Vec<TrackedTask>, rusqlite::Error> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| rusqlite::Error::InvalidQuery)?;
        let mut statement = conn.prepare(
            "SELECT task_id, task_type, state, attempts, last_error_code,
                    next_attempt_at, created_at
             FROM task_tracking
             WHERE state = ?1 AND next_attempt_at <= ?2
             ORDER BY created_at ASC, task_id ASC",
        )?;
        let rows = statement.query_map(params![state, now], |row| {
            Ok(TrackedTask {
                task_id: row.get(0)?,
                task_type: row.get(1)?,
                state: row.get(2)?,
                attempts: row.get(3)?,
                last_error_code: row.get(4)?,
                next_attempt_at: row.get(5)?,
                created_at: row.get(6)?,
            })
        })?;
        rows.collect()
    }

    /// Move a row from `from_state` to `to_state`, clearing the failure
    /// counters. Returns false when the row was not in `from_state` (it was
    /// cancelled, deleted or already moved), so the caller never acts twice.
    pub fn advance_tracked_task(
        &self,
        task_id: &str,
        from_state: &str,
        to_state: &str,
        error_code: Option<&str>,
    ) -> Result<bool, rusqlite::Error> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| rusqlite::Error::InvalidQuery)?;
        let changed = conn.execute(
            "UPDATE task_tracking
             SET state = ?3, attempts = 0, last_error_code = ?4,
                 next_attempt_at = 0, updated_at = ?5
             WHERE task_id = ?1 AND state = ?2",
            params![task_id, from_state, to_state, error_code, now_ms()],
        )?;
        Ok(changed > 0)
    }

    /// Record the outcome of an attempt that leaves the row in its state:
    /// the failure count, a stable code, and when to try again.
    pub fn defer_tracked_task(
        &self,
        task_id: &str,
        attempts: i64,
        error_code: Option<&str>,
        next_attempt_at: i64,
    ) -> Result<(), rusqlite::Error> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| rusqlite::Error::InvalidQuery)?;
        conn.execute(
            "UPDATE task_tracking
             SET attempts = ?2, last_error_code = ?3, next_attempt_at = ?4, updated_at = ?5
             WHERE task_id = ?1",
            params![task_id, attempts, error_code, next_attempt_at, now_ms()],
        )?;
        Ok(())
    }

    /// Stop following a task that can no longer be followed, and close the
    /// asset row it left open, in one transaction.
    ///
    /// The asset row is only touched while it is still PENDING or IN_PROGRESS:
    /// a row the provider already reported as final keeps that status.
    pub fn mark_tracked_task_lost(
        &self,
        task_id: &str,
        error_code: &str,
        message: &str,
    ) -> Result<bool, rusqlite::Error> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| rusqlite::Error::InvalidQuery)?;
        let transaction = conn.unchecked_transaction()?;
        let now = now_ms();
        let changed = transaction.execute(
            "UPDATE task_tracking
             SET state = ?2, last_error_code = ?3, next_attempt_at = 0, updated_at = ?4
             WHERE task_id = ?1 AND state IN (?5, ?6)",
            params![
                task_id,
                STATE_LOST,
                error_code,
                now,
                STATE_TRACKING,
                STATE_DOWNLOADING
            ],
        )?;
        if changed > 0 {
            transaction.execute(
                "UPDATE assets
                 SET status = 'FAILED', error_message = ?2, updated_at = ?3
                 WHERE id = ?1 AND status IN ('PENDING', 'IN_PROGRESS')",
                params![task_id, message, now],
            )?;
        }
        transaction.commit()?;
        Ok(changed > 0)
    }

    /// Stop following a task the user cancelled. A row that already reached a
    /// final state is left as it is.
    pub fn cancel_tracked_task(&self, task_id: &str) -> Result<(), rusqlite::Error> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| rusqlite::Error::InvalidQuery)?;
        conn.execute(
            "UPDATE task_tracking
             SET state = ?2, next_attempt_at = 0, updated_at = ?3
             WHERE task_id = ?1 AND state IN (?4, ?5)",
            params![
                task_id,
                STATE_CANCELED,
                now_ms(),
                STATE_TRACKING,
                STATE_DOWNLOADING
            ],
        )?;
        Ok(())
    }

    /// The current state of one ledger row, or `None` when the task is not in
    /// the ledger (never tracked, or its asset was deleted).
    pub fn tracking_state(&self, task_id: &str) -> Result<Option<String>, rusqlite::Error> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| rusqlite::Error::InvalidQuery)?;
        match conn.query_row(
            "SELECT state FROM task_tracking WHERE task_id = ?1",
            params![task_id],
            |row| row.get(0),
        ) {
            Ok(state) => Ok(Some(state)),
            Err(rusqlite::Error::QueryReturnedNoRows) => Ok(None),
            Err(error) => Err(error),
        }
    }

    /// Every task still being followed, oldest first.
    pub fn list_open_tracked_tasks(&self) -> Result<Vec<TrackedTaskView>, rusqlite::Error> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| rusqlite::Error::InvalidQuery)?;
        let mut statement = conn.prepare(
            "SELECT t.task_id, t.task_type, t.state, a.status, a.progress, t.created_at
             FROM task_tracking t
             JOIN assets a ON a.id = t.task_id
             WHERE t.state IN (?1, ?2)
             ORDER BY t.created_at ASC, t.task_id ASC",
        )?;
        let rows = statement.query_map(params![STATE_TRACKING, STATE_DOWNLOADING], |row| {
            Ok(TrackedTaskView {
                task_id: row.get(0)?,
                task_type: row.get(1)?,
                state: row.get(2)?,
                status: row.get(3)?,
                progress: row.get(4)?,
                created_at: row.get(5)?,
            })
        })?;
        rows.collect()
    }

    /// Test-only read of one ledger row in any state.
    #[cfg(test)]
    pub(crate) fn tracked_task(&self, task_id: &str) -> Option<TrackedTask> {
        let conn = self.conn.lock().ok()?;
        conn.query_row(
            "SELECT task_id, task_type, state, attempts, last_error_code,
                    next_attempt_at, created_at
             FROM task_tracking WHERE task_id = ?1",
            params![task_id],
            |row| {
                Ok(TrackedTask {
                    task_id: row.get(0)?,
                    task_type: row.get(1)?,
                    state: row.get(2)?,
                    attempts: row.get(3)?,
                    last_error_code: row.get(4)?,
                    next_attempt_at: row.get(5)?,
                    created_at: row.get(6)?,
                })
            },
        )
        .ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TASK_ID: &str = "01a039b2-b12c-7b56-b955-7fe20515aed0";

    fn database_with_stub() -> Database {
        let database = Database::open_in_memory().unwrap();
        database
            .ensure_task_stub(TASK_ID, "text-to-3d-preview")
            .unwrap();
        database
    }

    #[test]
    fn tracking_a_task_twice_keeps_the_first_row() {
        let database = database_with_stub();
        database.track_task(TASK_ID, "text-to-3d-preview").unwrap();
        assert!(database
            .advance_tracked_task(TASK_ID, STATE_TRACKING, STATE_SETTLED, None)
            .unwrap());

        // A second create-path call must not reopen a finished task.
        database.track_task(TASK_ID, "text-to-3d-preview").unwrap();

        assert_eq!(database.tracked_task(TASK_ID).unwrap().state, STATE_SETTLED);
    }

    #[test]
    fn a_deferred_row_is_not_due_until_its_time() {
        let database = database_with_stub();
        database.track_task(TASK_ID, "text-to-3d-preview").unwrap();
        database
            .defer_tracked_task(TASK_ID, 2, Some("API_ERROR_429"), 5_000)
            .unwrap();

        assert!(database
            .due_tracked_tasks(STATE_TRACKING, 4_999)
            .unwrap()
            .is_empty());
        let due = database.due_tracked_tasks(STATE_TRACKING, 5_000).unwrap();
        assert_eq!(due.len(), 1);
        assert_eq!(due[0].attempts, 2);
        assert_eq!(due[0].last_error_code.as_deref(), Some("API_ERROR_429"));
    }

    #[test]
    fn advancing_is_refused_when_the_row_is_not_in_the_expected_state() {
        let database = database_with_stub();
        database.track_task(TASK_ID, "text-to-3d-preview").unwrap();
        database.cancel_tracked_task(TASK_ID).unwrap();

        let advanced = database
            .advance_tracked_task(TASK_ID, STATE_TRACKING, STATE_DOWNLOADING, None)
            .unwrap();

        assert!(!advanced, "a cancelled task must not be advanced");
        assert_eq!(
            database.tracked_task(TASK_ID).unwrap().state,
            STATE_CANCELED
        );
    }

    #[test]
    fn losing_a_task_closes_the_open_asset_row() {
        let database = database_with_stub();
        database.track_task(TASK_ID, "text-to-3d-preview").unwrap();

        assert!(database
            .mark_tracked_task_lost(TASK_ID, "TASK_NOT_FOUND", "gone")
            .unwrap());

        let row = database.tracked_task(TASK_ID).unwrap();
        assert_eq!(row.state, STATE_LOST);
        assert_eq!(row.last_error_code.as_deref(), Some("TASK_NOT_FOUND"));
        let asset = &database.get_all_assets().unwrap()[0];
        assert_eq!(asset.status, "FAILED");
        assert_eq!(asset.error_message.as_deref(), Some("gone"));
        assert!(database.list_open_tracked_tasks().unwrap().is_empty());
    }

    #[test]
    fn deleting_the_asset_removes_its_ledger_row() {
        let database = database_with_stub();
        database.track_task(TASK_ID, "text-to-3d-preview").unwrap();

        database.delete_asset(TASK_ID).unwrap();

        assert!(database.tracked_task(TASK_ID).is_none());
    }

    #[test]
    fn open_tasks_carry_the_asset_status_for_the_task_monitor() {
        let database = database_with_stub();
        database.track_task(TASK_ID, "text-to-3d-preview").unwrap();
        database
            .update_task_status(
                TASK_ID,
                &serde_json::json!({"status": "IN_PROGRESS", "progress": 42}),
            )
            .unwrap();

        let open = database.list_open_tracked_tasks().unwrap();

        assert_eq!(open.len(), 1);
        assert_eq!(open[0].status, "IN_PROGRESS");
        assert_eq!(open[0].progress, 42);
        assert_eq!(open[0].state, STATE_TRACKING);
    }

    /// The upgrade path: a stub left PENDING by an earlier version is adopted
    /// by the backfill, and a finished asset is not.
    #[test]
    fn migration_adopts_unfinished_stubs_and_ignores_finished_assets() {
        let connection = rusqlite::Connection::open_in_memory().unwrap();
        connection
            .execute_batch("PRAGMA foreign_keys = ON;")
            .unwrap();
        for migration in [
            include_str!("../../migrations/001_initial.sql"),
            include_str!("../../migrations/002_persistence_integrity.sql"),
            include_str!("../../migrations/003_paged_asset_ordering_index.sql"),
            include_str!("../../migrations/004_legal_metadata.sql"),
            include_str!("../../migrations/005_asset_conversions.sql"),
        ] {
            connection.execute_batch(migration).unwrap();
        }
        connection
            .execute_batch(
                "INSERT INTO assets (id, meshy_type, status, created_at, updated_at)
                     VALUES ('stranded', 'image-to-3d', 'PENDING', 111, 111);
                 INSERT INTO assets (id, meshy_type, status, created_at, updated_at)
                     VALUES ('running', 'rig', 'IN_PROGRESS', 222, 222);
                 INSERT INTO assets (id, meshy_type, status, created_at, updated_at)
                     VALUES ('done', 'remesh', 'SUCCEEDED', 333, 333);",
            )
            .unwrap();

        connection
            .execute_batch(include_str!("../../migrations/006_task_tracking.sql"))
            .unwrap();

        let mut statement = connection
            .prepare(
                "SELECT task_id, task_type, state, created_at FROM task_tracking ORDER BY task_id",
            )
            .unwrap();
        let rows: Vec<(String, String, String, i64)> = statement
            .query_map([], |row| {
                Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?))
            })
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap();
        assert_eq!(
            rows,
            vec![
                (
                    "running".to_string(),
                    "rig".to_string(),
                    STATE_TRACKING.to_string(),
                    222
                ),
                (
                    "stranded".to_string(),
                    "image-to-3d".to_string(),
                    STATE_TRACKING.to_string(),
                    111
                ),
            ]
        );
    }
}
