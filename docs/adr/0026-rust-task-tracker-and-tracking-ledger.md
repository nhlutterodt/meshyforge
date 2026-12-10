# ADR-0026: Rust Task Tracker Backed by a SQLite Tracking Ledger

| Field | Value |
|---|---|
| **Status** | Accepted (autonomous, veto window open) |
| **Date** | 2026-12-10 |
| **Deciders** | Owner approval (2026-12-10, "Yes, build it") of the durability fix proposed in `docs/audits/scheduled-generation-assessment-2026-12-10.md` (slice 1). The design below was chosen by the implementing agent and is reported for review. |
| **Phase** | Phase 3 (Generation) — applies to all later phases |
| **Related rules/features** | TDD §12.2 (retry table); BPR-07 (download concurrency); IPC-07 (event contract); ADR-0015 (TaskSnapshot, TPC-06); ADR-0025 (ledger pattern) |
| **Supersedes** | None. Moves task orchestration ownership described in ADR-0015 step 2 and WU-G from the webview to Rust. |

## Context

**Trigger:** crosses the IPC boundary (one command, one event), adds a SQLite
migration, and deviates from a numbered rule (TDD §12.2).

Verified in source on 2026-12-10 (assessment findings F1–F4, F8):

1. The only task tracker was `src/hooks/useActiveTaskPolling.ts`: a webview
   `setInterval` over an in-memory Zustand map. A task still running when the
   app closed was never polled again, although the provider charges at creation
   and keeps files for a limited time.
2. No retry or backoff existed anywhere, although TDD §12.2 documents one.
3. BPR-07 (at most three concurrent downloads) was documented, not implemented.

Precedent search: `task_tracking`, `tracker`, `retry`, `backoff`, `semaphore`
in `docs/` and `docs/adr/` — no earlier decision; ADR-0025 supplies the ledger
pattern (`storage/conversions.rs`, migration 005).

## Options Considered

| Option | Pros | Cons |
|---|---|---|
| **A: Rust tracker over a SQLite ledger, in-process** | Survives restarts; no window needed; one owner for save and download; testable without a runtime | Runs only while the app is open |
| **B: Keep the webview tracker, persist its list** | Small change | Still needs a mounted window; save/download stay split across the IPC seam |
| **C: Provider webhooks** | No polling | Needs a public https endpoint; not possible for a desktop app |

## Decision

**Adopt Option A.**

1. **Ledger — migration `006_task_tracking.sql`, `storage/tracking.rs`.** One
   row per task, written at creation, cascading on asset deletion. States:
   `tracking` → `downloading` → `settled`, or `failed` / `canceled` / `lost` /
   `download_failed`. Existing PENDING / IN_PROGRESS stubs are backfilled.
2. **Tracker — `src-tauri/src/tracker.rs`.** Two loops started from `setup`:
   a poll pass (interval from setting `tracker_poll_interval_ms`, 1–60 s) and a
   download pass. It holds no memory; resume after restart is the normal path.
   It saves a succeeded task itself and downloads it unless
   `tracker_auto_download` is `false`.
3. **Retry — `provider/retry.rs`.** Classification and delays follow TDD §12.2.
   **Deviation 1:** transient failures (429, 5xx, timeout, network, blocked
   account) are retried until the task is 7 days old instead of a fixed count,
   because the task is already paid for. **Deviation 2:** task *creation* is
   never retried automatically — it is not idempotent and charges credits.
   A 404 ends tracking after three consecutive answers.
4. **Download limit — `AppState::download_permits`.** A three-permit semaphore
   shared by every download path (BPR-07).
5. **IPC.** New command `list_tracked_tasks`; new event `task-settled`
   (`saved` / `downloaded` / `downloadFailed` / `lost`). The frontend hook keeps
   its file name but only mirrors the tracker; a guardrail test forbids it from
   invoking `poll_task`, `save_completed_task` or `download_asset`.

## Consequences

- Tasks complete, save and download without a window and across restarts.
- The transitional `provider_payload` read (prompt, texture URLs; TPC-06) moved
  from the frontend to `tracker.rs` unchanged and retires with it.
- Known limits: nothing runs while the app is closed; `Retry-After` is not read
  (`ProviderError` carries no headers); `maxConcurrentTasks` is still not
  enforced; `stream_task` still does not check the HTTP status (assessment F10);
  `save_completed_task` stays registered with no frontend caller.
- Documents synced with this change: TDD §12.2 and §13;
  `docs/coding_standards.md` §8.4 and TD-08; `docs/UI_UX_Documentation.md`
  DAT-02, DAT-03, DAT-08 and §8.4; `docs/CHANGELOG.md`.

## Rollback

Revert the commit. Migration 006 is additive; an older build ignores the table.
