-- 005_asset_conversions.sql — the local conversion ledger (ADR-0025)
--
-- One row per attempt to convert a managed asset file to another 3D format
-- with the local engine (`src-tauri/src/convert`). The ledger exists for three
-- reasons, none of which the `assets.file_paths` map can serve:
--
--   1. RECOVERY. A row is written as 'running' BEFORE any file is produced and
--      finalised afterwards. A row still 'running' at startup is an attempt the
--      process did not survive; it is marked 'interrupted' and its temporary
--      file is swept, so a crash never leaves a conversion "in progress"
--      forever.
--   2. EXCLUSION. The partial unique index below admits at most one running
--      conversion per (asset, target format), enforced by SQLite rather than by
--      an in-process flag that a second window or a crash could bypass.
--   3. INTEGRITY OVER TIME. `output_sha256` is the digest of the bytes the
--      engine verified and committed. A later check can prove the stored file
--      is still those bytes — and because conversion is deterministic, a
--      mismatch is repairable by converting again.
--
-- Stored values:
--   status         'running' | 'succeeded' | 'failed' | 'interrupted'
--   source_key     the `file_paths` key that was read (e.g. 'glb')
--   output_key     the `file_paths` key that was written (e.g. 'localConversion.stl')
--   *_format       registry keys (`src-tauri/src/formats.rs`)
--   error_code     the engine's stable code on failure, else NULL
--   dropped        JSON array of what the conversion could not carry
--                  (e.g. ["materials","textures"]) — never file content
--   started_at / finished_at   Unix milliseconds (project convention)
--
-- No path column, deliberately: the output location is derived from the asset
-- directory and the target format, never read back from a row (SEC-A).
--
-- ON DELETE CASCADE: the ledger describes files an asset owns. `delete_asset`
-- removes those files and the row; a ledger entry for a deleted asset would
-- describe nothing.

CREATE TABLE IF NOT EXISTS asset_conversions (
    id              TEXT PRIMARY KEY,
    asset_id        TEXT NOT NULL,
    source_key      TEXT NOT NULL,
    source_format   TEXT NOT NULL,
    target_format   TEXT NOT NULL,
    output_key      TEXT NOT NULL,
    status          TEXT NOT NULL,
    error_code      TEXT,
    input_sha256    TEXT,
    output_sha256   TEXT,
    input_bytes     INTEGER NOT NULL DEFAULT 0,
    output_bytes    INTEGER NOT NULL DEFAULT 0,
    vertices        INTEGER NOT NULL DEFAULT 0,
    triangles       INTEGER NOT NULL DEFAULT 0,
    dropped         TEXT NOT NULL DEFAULT '[]',
    started_at      INTEGER NOT NULL,
    finished_at     INTEGER NOT NULL DEFAULT 0,
    FOREIGN KEY (asset_id) REFERENCES assets(id) ON DELETE CASCADE
);

CREATE INDEX IF NOT EXISTS idx_asset_conversions_asset
    ON asset_conversions(asset_id, started_at DESC);

CREATE UNIQUE INDEX IF NOT EXISTS idx_asset_conversions_running
    ON asset_conversions(asset_id, target_format)
    WHERE status = 'running';
