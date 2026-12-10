-- 006_task_tracking.sql — the task tracking ledger (ADR-0026)
--
-- One row per provider task the application is responsible for following to
-- its end. The ledger exists because the previous tracker was an in-memory
-- list in the webview: a task still running when the app closed was never
-- polled again, although the provider had already charged for it and only
-- keeps its files for a limited time.
--
-- The row is written when the task is created and is the ONLY thing the Rust
-- tracker (`src-tauri/src/tracker.rs`) reads to decide what to do next, so a
-- restart resumes exactly where the previous process stopped.
--
-- Stored values:
--   task_type        the `TaskType` serde wire value (e.g. 'text-to-3d-preview')
--   state            'tracking'        poll the provider until a final status
--                    'downloading'     saved as an asset; files not yet local
--                    'settled'         finished (saved, and downloaded if enabled)
--                    'failed'          the provider reported FAILED
--                    'canceled'        the provider reported CANCELED, or the
--                                      user cancelled the task
--                    'lost'            the task can no longer be followed
--                    'download_failed' saved, but the download was given up
--   attempts         consecutive failed attempts in the current state
--   last_error_code  a stable code for the last failure, else NULL. Never a
--                    provider message and never a URL.
--   next_attempt_at  Unix milliseconds; the row is not touched before then
--   created_at / updated_at   Unix milliseconds (project convention)
--
-- ON DELETE CASCADE: the row describes work on an asset row. Deleting the
-- asset must also stop the tracker from recreating it.
--
-- Rollout: additive only. No existing table or column changes.

CREATE TABLE IF NOT EXISTS task_tracking (
    task_id         TEXT PRIMARY KEY,
    task_type       TEXT NOT NULL,
    state           TEXT NOT NULL DEFAULT 'tracking',
    attempts        INTEGER NOT NULL DEFAULT 0,
    last_error_code TEXT,
    next_attempt_at INTEGER NOT NULL DEFAULT 0,
    created_at      INTEGER NOT NULL,
    updated_at      INTEGER NOT NULL,
    FOREIGN KEY (task_id) REFERENCES assets(id) ON DELETE CASCADE
);

CREATE INDEX IF NOT EXISTS idx_task_tracking_due
    ON task_tracking(state, next_attempt_at);

-- Backfill: every asset row that was left PENDING or IN_PROGRESS by an earlier
-- version is a task nobody is following. Adopt them so the tracker either
-- completes them or records that the provider no longer has them.
INSERT OR IGNORE INTO task_tracking (task_id, task_type, state, created_at, updated_at)
SELECT id, meshy_type, 'tracking', created_at, strftime('%s', 'now') * 1000
FROM assets
WHERE status IN ('PENDING', 'IN_PROGRESS');
