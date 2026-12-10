// MeshyForge — task tracker (ADR-0026)
//
// Follows every provider task to its end from Rust, so a task no longer
// depends on a mounted webview or on the session that created it.
//
// The tracker has no memory of its own. Everything it knows is a row in the
// `task_tracking` ledger (migration 006), so "resume after a restart" is not a
// special path: the loops simply read the rows the previous process left.
//
// Two independent passes, each owning one ledger state:
//
//   poll_due      'tracking'     poll the provider; on a final status save the
//                                asset and hand the row on, or close it
//   download_due  'downloading'  fetch fresh signed URLs, download the files
//
// They are separate so a long download never delays progress for other tasks.
// Each pass is a plain async function over `&AppState` — no Tauri types — and
// is tested without a runtime. `spawn` is the only Tauri-specific part.
//
// Failure handling follows TDD §12.2 through `provider::retry`. One deliberate
// difference from that table: a transient failure (rate limit, server error,
// timeout, network, blocked account) is retried for as long as the task is
// young enough to matter, not a fixed number of times. The provider has
// already charged for the task, so giving up after three attempts would
// discard paid work because of an outage.

use crate::app_state::AppState;
use crate::commands::api::{
    download_asset_inner, parse_task_type_wire, poll_and_persist, PollFailure,
};
use crate::commands::assets::save_completed_task_inner;
use crate::commands::events::{self, SettleOutcome};
use crate::commands::validation::validate_task_reference;
use crate::provider::retry::{self, RetryClass};
use crate::provider::types::{TaskSnapshot, TaskSnapshotStatus, TaskType};
use crate::provider::TaskProvider;
use crate::storage::tracking::{
    TrackedTask, STATE_CANCELED, STATE_DOWNLOADING, STATE_DOWNLOAD_FAILED, STATE_FAILED,
    STATE_SETTLED, STATE_TRACKING,
};
use std::time::Duration;

/// Settings the frontend mirrors from its preferences store, so the tracker
/// honours them without a window. Keys follow `validate_setting_key`.
pub const SETTING_POLL_INTERVAL_MS: &str = "tracker_poll_interval_ms";
pub const SETTING_AUTO_DOWNLOAD: &str = "tracker_auto_download";

const DEFAULT_POLL_INTERVAL_MS: u64 = 5_000;
const MIN_POLL_INTERVAL_MS: u64 = 1_000;
const MAX_POLL_INTERVAL_MS: u64 = 60_000;
/// How often the download pass looks for work. Cheap when idle: one indexed
/// query on a table that only holds unfinished tasks' rows in this state.
const DOWNLOAD_PASS_INTERVAL: Duration = Duration::from_secs(2);
/// Wait this long after startup before the first pass. It lets the window
/// subscribe to the tracker's events and mirror the user's preferences into
/// SQLite first, so a task that finished while the app was closed is announced
/// and is not downloaded against a setting the user turned off.
const STARTUP_DELAY: Duration = Duration::from_secs(3);

/// A task is followed for at most this long after it was created. Past it the
/// provider's files are gone on every plan this app targets, so continuing
/// would poll forever for nothing.
const MAX_TRACKING_AGE_MS: i64 = 7 * 24 * 60 * 60 * 1000;
/// Consecutive "not found" answers before the task is considered gone.
const NOT_FOUND_STRIKES: i64 = 3;
/// Consecutive identical non-transient failures before giving up.
const PERMANENT_STRIKES: i64 = 5;
/// Download attempts that failed for a reason about the files themselves.
const MAX_DOWNLOAD_ATTEMPTS: i64 = 5;

const LOST_MESSAGE: &str = "This task can no longer be retrieved from the provider.";

/// What a pass observed. The Tauri layer turns these into events; tests
/// collect them.
#[derive(Debug, Clone, PartialEq)]
pub enum TrackerEvent {
    /// A fresh normalized snapshot (boxed: it is far larger than its siblings).
    Progress(Box<TaskSnapshot>),
    /// The provider reported a final status. Emitted once per task.
    Complete {
        task_id: String,
        status: &'static str,
    },
    /// The tracker finished its own work for the task. Emitted once per task.
    Settled {
        task_id: String,
        outcome: SettleOutcome,
    },
}

type Emit<'a> = &'a (dyn Fn(TrackerEvent) + Sync);

// ─── Preferences ───────────────────────────────────────────────

/// The poll interval the user chose, clamped. Anything unreadable falls back
/// to the documented default.
pub fn poll_interval(state: &AppState) -> Duration {
    let millis = state
        .database
        .get_setting(SETTING_POLL_INTERVAL_MS)
        .ok()
        .flatten()
        .and_then(|value| value.parse::<u64>().ok())
        .unwrap_or(DEFAULT_POLL_INTERVAL_MS)
        .clamp(MIN_POLL_INTERVAL_MS, MAX_POLL_INTERVAL_MS);
    Duration::from_millis(millis)
}

/// Download finished tasks unless the user turned it off. Defaults to on: the
/// provider deletes files after a few days, so "not downloaded" must be a
/// choice, never the result of an unreadable setting.
fn auto_download(state: &AppState) -> bool {
    !matches!(
        state.database.get_setting(SETTING_AUTO_DOWNLOAD),
        Ok(Some(value)) if value == "false"
    )
}

// ─── Shared helpers ────────────────────────────────────────────

fn expired(row: &TrackedTask, now: i64) -> bool {
    now.saturating_sub(row.created_at) > MAX_TRACKING_AGE_MS
}

fn delay_ms(class: RetryClass, attempts: i64) -> i64 {
    let attempt = u32::try_from(attempts).unwrap_or(u32::MAX);
    i64::try_from(retry::backoff_delay(class, attempt).as_millis()).unwrap_or(i64::MAX)
}

/// The `code` of an IPC error envelope produced by a command inner function.
fn envelope_code(envelope: &str) -> String {
    serde_json::from_str::<serde_json::Value>(envelope)
        .ok()
        .and_then(|value| value.get("code")?.as_str().map(str::to_owned))
        .unwrap_or_else(|| "INTERNAL_ERROR".to_string())
}

/// Parse the ledger's task type and check the reference exactly as the
/// `poll_task` command does, so a damaged row can never reach the network.
fn resolve(provider: &dyn TaskProvider, row: &TrackedTask) -> Result<TaskType, &'static str> {
    let task_type = parse_task_type_wire(&row.task_type).map_err(|_| "UNKNOWN_TASK_TYPE")?;
    validate_task_reference(provider.endpoint_for(&task_type), &row.task_id)
        .map_err(|_| "INVALID_TASK_REFERENCE")?;
    Ok(task_type)
}

fn lose(state: &AppState, row: &TrackedTask, code: &str, emit: Emit<'_>) {
    match state
        .database
        .mark_tracked_task_lost(&row.task_id, code, LOST_MESSAGE)
    {
        Ok(true) => {
            log::warn!("Stopped tracking a task ({code}).");
            emit(TrackerEvent::Settled {
                task_id: row.task_id.clone(),
                outcome: SettleOutcome::Lost,
            });
        }
        Ok(false) => {}
        Err(_) => log::warn!("TASK_TRACKING_WRITE_FAILED"),
    }
}

// ─── Poll pass ─────────────────────────────────────────────────

/// Poll every task that is due. Does nothing without an API key: the rows
/// wait, untouched, until a key is set.
pub async fn poll_due(state: &AppState, now: i64, emit: Emit<'_>) {
    let Some(provider) = state.provider() else {
        return;
    };
    let rows = match state.database.due_tracked_tasks(STATE_TRACKING, now) {
        Ok(rows) => rows,
        Err(_) => {
            log::warn!("TASK_TRACKING_READ_FAILED");
            return;
        }
    };
    for row in rows {
        poll_one(state, provider.as_ref(), &row, now, emit).await;
    }
}

async fn poll_one(
    state: &AppState,
    provider: &dyn TaskProvider,
    row: &TrackedTask,
    now: i64,
    emit: Emit<'_>,
) {
    let task_type = match resolve(provider, row) {
        Ok(task_type) => task_type,
        Err(code) => return lose(state, row, code, emit),
    };
    match poll_and_persist(state, provider, &task_type, &row.task_id).await {
        Ok(snapshot) => on_snapshot(state, row, snapshot, now, emit),
        Err(PollFailure::Provider(error)) => {
            let code = retry::error_code(&error);
            poll_failed(state, row, retry::classify(&error), &code, now, emit);
        }
        Err(PollFailure::Snapshot) => {
            poll_failed(
                state,
                row,
                RetryClass::Permanent,
                "SNAPSHOT_ERROR",
                now,
                emit,
            );
        }
    }
}

fn on_snapshot(
    state: &AppState,
    row: &TrackedTask,
    snapshot: TaskSnapshot,
    now: i64,
    emit: Emit<'_>,
) {
    emit(TrackerEvent::Progress(Box::new(snapshot.clone())));
    match snapshot.status {
        TaskSnapshotStatus::Pending | TaskSnapshotStatus::InProgress => {
            if expired(row, now) {
                lose(state, row, "TRACKING_EXPIRED", emit);
            } else if row.attempts > 0 || row.last_error_code.is_some() {
                // A good answer ends any failure streak.
                let _ = state.database.defer_tracked_task(&row.task_id, 0, None, 0);
            }
        }
        TaskSnapshotStatus::Failed => close(state, row, STATE_FAILED, "FAILED", emit),
        TaskSnapshotStatus::Canceled => close(state, row, STATE_CANCELED, "CANCELED", emit),
        TaskSnapshotStatus::Succeeded => on_succeeded(state, row, &snapshot, now, emit),
    }
}

/// The provider reported FAILED or CANCELED: nothing to save.
fn close(
    state: &AppState,
    row: &TrackedTask,
    to_state: &str,
    status: &'static str,
    emit: Emit<'_>,
) {
    if matches!(
        state
            .database
            .advance_tracked_task(&row.task_id, STATE_TRACKING, to_state, None),
        Ok(true)
    ) {
        emit(TrackerEvent::Complete {
            task_id: row.task_id.clone(),
            status,
        });
    }
}

fn on_succeeded(
    state: &AppState,
    row: &TrackedTask,
    snapshot: &TaskSnapshot,
    now: i64,
    emit: Emit<'_>,
) {
    // The poll awaited the network. If the task was cancelled or its asset
    // deleted meanwhile, saving now would bring a deleted asset back.
    if !matches!(
        state.database.tracking_state(&row.task_id),
        Ok(Some(ref current)) if current == STATE_TRACKING
    ) {
        return;
    }
    if let Err(envelope) = save_snapshot(state, row, snapshot) {
        let code = envelope_code(&envelope);
        return poll_failed(state, row, RetryClass::Permanent, &code, now, emit);
    }
    let download = auto_download(state) && !snapshot.artifacts.is_empty();
    let next = if download {
        STATE_DOWNLOADING
    } else {
        STATE_SETTLED
    };
    if !matches!(
        state
            .database
            .advance_tracked_task(&row.task_id, STATE_TRACKING, next, None),
        Ok(true)
    ) {
        return;
    }
    emit(TrackerEvent::Complete {
        task_id: row.task_id.clone(),
        status: "SUCCEEDED",
    });
    if !download {
        emit(TrackerEvent::Settled {
            task_id: row.task_id.clone(),
            outcome: SettleOutcome::Saved,
        });
    }
}

/// Texture URLs have no typed snapshot field yet (ADR-0015 TPC-06). This is
/// the transitional read that used to live in the frontend hook, moved here
/// unchanged; it retires with `provider_payload`.
fn texture_urls(snapshot: &TaskSnapshot) -> Option<&serde_json::Value> {
    snapshot
        .provider_payload
        .get("texture_urls")
        .filter(|value| value.is_array())
}

/// Save a succeeded task as an asset: the Rust equivalent of the frontend's
/// former `mapSnapshotToSaveArgs` + `save_completed_task` call.
fn save_snapshot(
    state: &AppState,
    row: &TrackedTask,
    snapshot: &TaskSnapshot,
) -> Result<(), String> {
    // Same transitional read as `texture_urls` (TPC-06).
    let prompt = snapshot
        .provider_payload
        .get("prompt")
        .and_then(|value| value.as_str());
    save_completed_task_inner(
        state,
        &row.task_id,
        &row.task_type,
        prompt,
        None,
        "SUCCEEDED",
        snapshot.progress,
        snapshot.consumed_credits,
        snapshot.thumbnail_url.as_deref(),
        &snapshot.artifacts,
        texture_urls(snapshot),
        snapshot.created_at,
        snapshot.started_at,
        snapshot.finished_at,
    )
}

/// Record a failed poll (or save) and decide between "try again later" and
/// "this task is gone".
///
/// `attempts` counts consecutive failures with the SAME code, so a run of
/// rate-limit answers can never add up to the strike limit of a different,
/// task-specific failure.
fn poll_failed(
    state: &AppState,
    row: &TrackedTask,
    class: RetryClass,
    code: &str,
    now: i64,
    emit: Emit<'_>,
) {
    let attempts = if row.last_error_code.as_deref() == Some(code) {
        row.attempts.saturating_add(1)
    } else {
        1
    };
    let strike_limit = match class {
        RetryClass::NotFound => Some(NOT_FOUND_STRIKES),
        RetryClass::Permanent => Some(PERMANENT_STRIKES),
        _ => None,
    };
    if strike_limit.is_some_and(|limit| attempts >= limit) {
        return lose(state, row, code, emit);
    }
    if expired(row, now) {
        return lose(state, row, "TRACKING_EXPIRED", emit);
    }
    let next_attempt_at = now.saturating_add(delay_ms(class, attempts));
    if state
        .database
        .defer_tracked_task(&row.task_id, attempts, Some(code), next_attempt_at)
        .is_err()
    {
        log::warn!("TASK_TRACKING_WRITE_FAILED");
    }
}

// ─── Download pass ─────────────────────────────────────────────

/// Download the files of every saved task that is due. Tasks run
/// concurrently; the shared download semaphore (BPR-07) bounds the transfers.
pub async fn download_due(state: &AppState, now: i64, emit: Emit<'_>) {
    let Some(provider) = state.provider() else {
        return;
    };
    let rows = match state.database.due_tracked_tasks(STATE_DOWNLOADING, now) {
        Ok(rows) => rows,
        Err(_) => {
            log::warn!("TASK_TRACKING_READ_FAILED");
            return;
        }
    };
    futures_util::future::join_all(
        rows.iter()
            .map(|row| download_one(state, provider.as_ref(), row, now, emit)),
    )
    .await;
}

async fn download_one(
    state: &AppState,
    provider: &dyn TaskProvider,
    row: &TrackedTask,
    now: i64,
    emit: Emit<'_>,
) {
    let task_type = match resolve(provider, row) {
        Ok(task_type) => task_type,
        Err(code) => return give_up_download(state, row, code, emit),
    };
    // Signed URLs expire, so every attempt starts from a fresh snapshot.
    let snapshot = match poll_and_persist(state, provider, &task_type, &row.task_id).await {
        Ok(snapshot) if snapshot.status == TaskSnapshotStatus::Succeeded => snapshot,
        Ok(_) => return download_failed(state, row, "TASK_NOT_SUCCEEDED", now, emit),
        Err(PollFailure::Provider(error)) => {
            let code = retry::error_code(&error);
            let class = retry::classify(&error);
            return if class.is_transient() {
                download_waits(state, row, class, &code, now, emit)
            } else {
                download_failed(state, row, &code, now, emit)
            };
        }
        Err(PollFailure::Snapshot) => {
            return download_failed(state, row, "SNAPSHOT_ERROR", now, emit)
        }
    };

    let result = download_asset_inner(
        state,
        &row.task_id,
        &snapshot.artifacts,
        snapshot.thumbnail_url.as_deref(),
        texture_urls(&snapshot),
    )
    .await;
    match result {
        Ok(_) => {
            if matches!(
                state.database.advance_tracked_task(
                    &row.task_id,
                    STATE_DOWNLOADING,
                    STATE_SETTLED,
                    None
                ),
                Ok(true)
            ) {
                emit(TrackerEvent::Settled {
                    task_id: row.task_id.clone(),
                    outcome: SettleOutcome::Downloaded,
                });
            }
        }
        Err(envelope) => {
            let code = envelope_code(&envelope);
            match code.as_str() {
                // Nothing about the files: wait and try again, uncounted.
                "NETWORK_ERROR" => {
                    download_waits(state, row, RetryClass::Network, &code, now, emit)
                }
                "MISSING_API_KEY" => {
                    download_waits(state, row, RetryClass::Blocked, &code, now, emit)
                }
                // The same request can never succeed.
                "INVALID_INPUT" | "DOWNLOAD_TOO_LARGE" => give_up_download(state, row, &code, emit),
                _ => download_failed(state, row, &code, now, emit),
            }
        }
    }
}

/// A failure that says nothing about the files: keep the attempt count.
fn download_waits(
    state: &AppState,
    row: &TrackedTask,
    class: RetryClass,
    code: &str,
    now: i64,
    emit: Emit<'_>,
) {
    if expired(row, now) {
        return give_up_download(state, row, "TRACKING_EXPIRED", emit);
    }
    let next_attempt_at = now.saturating_add(delay_ms(class, 1));
    let _ =
        state
            .database
            .defer_tracked_task(&row.task_id, row.attempts, Some(code), next_attempt_at);
}

/// A failure about the files or the task: counts toward the limit.
fn download_failed(state: &AppState, row: &TrackedTask, code: &str, now: i64, emit: Emit<'_>) {
    let attempts = row.attempts.saturating_add(1);
    if attempts >= MAX_DOWNLOAD_ATTEMPTS || expired(row, now) {
        return give_up_download(state, row, code, emit);
    }
    // Reuses the 5s → 40s exponential schedule; the class is only a curve here.
    let next_attempt_at = now.saturating_add(delay_ms(RetryClass::RateLimited, attempts));
    let _ = state
        .database
        .defer_tracked_task(&row.task_id, attempts, Some(code), next_attempt_at);
}

/// The asset stays saved with its remote URLs; the user can still download it
/// by hand while the provider keeps the files.
fn give_up_download(state: &AppState, row: &TrackedTask, code: &str, emit: Emit<'_>) {
    if matches!(
        state.database.advance_tracked_task(
            &row.task_id,
            STATE_DOWNLOADING,
            STATE_DOWNLOAD_FAILED,
            Some(code)
        ),
        Ok(true)
    ) {
        log::warn!("Gave up downloading a finished task ({code}).");
        emit(TrackerEvent::Settled {
            task_id: row.task_id.clone(),
            outcome: SettleOutcome::DownloadFailed,
        });
    }
}

// ─── Tauri wiring ──────────────────────────────────────────────

fn emit_event<R: tauri::Runtime>(app: &tauri::AppHandle<R>, event: TrackerEvent) {
    use tauri::Emitter;
    // A failed emit only means nobody is listening; the ledger is the record.
    let _ = match event {
        TrackerEvent::Progress(snapshot) => app.emit(events::TASK_PROGRESS, &*snapshot),
        TrackerEvent::Complete { task_id, status } => app.emit(
            events::TASK_COMPLETE,
            &events::TaskCompletePayload {
                task_id,
                status: status.to_string(),
            },
        ),
        TrackerEvent::Settled { task_id, outcome } => app.emit(
            events::TASK_SETTLED,
            &events::TaskSettledPayload { task_id, outcome },
        ),
    };
}

/// Start the two tracker loops for the lifetime of the application.
///
/// Called once from `setup`, after `AppState` is managed. The loops never
/// exit; they stop with the process.
pub fn spawn<R: tauri::Runtime>(app: &tauri::AppHandle<R>) {
    use tauri::Manager;

    let handle = app.clone();
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(STARTUP_DELAY).await;
        loop {
            let interval = match handle.try_state::<AppState>() {
                Some(state) => {
                    let emit = |event: TrackerEvent| emit_event(&handle, event);
                    let now = chrono::Utc::now().timestamp_millis();
                    poll_due(state.inner(), now, &emit).await;
                    poll_interval(state.inner())
                }
                None => Duration::from_millis(DEFAULT_POLL_INTERVAL_MS),
            };
            tokio::time::sleep(interval).await;
        }
    });

    let handle = app.clone();
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(STARTUP_DELAY).await;
        loop {
            if let Some(state) = handle.try_state::<AppState>() {
                let emit = |event: TrackerEvent| emit_event(&handle, event);
                let now = chrono::Utc::now().timestamp_millis();
                download_due(state.inner(), now, &emit).await;
            }
            tokio::time::sleep(DOWNLOAD_PASS_INTERVAL).await;
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::meshy::MeshyClient;
    use crate::provider::types::TaskCreateResponse;
    use crate::provider::ProviderError;
    use crate::security::{InMemoryKeychain, Keychain};
    use crate::storage::tracking::STATE_LOST;
    use async_trait::async_trait;
    use std::collections::VecDeque;
    use std::path::{Path, PathBuf};
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::{Arc, Mutex};

    const TASK_ID: &str = "01a039b2-b12c-7b56-b955-7fe20515aed0";
    const NOW: i64 = 1_800_000_000_000;

    /// One scripted answer to `get_task`.
    #[derive(Clone)]
    enum Poll {
        Task(serde_json::Value),
        Http(u16),
    }

    /// One scripted answer to `download_file`.
    #[derive(Clone, Copy)]
    enum Transfer {
        Ok,
        Http(u16),
        /// A real refused connection, to exercise the network class.
        Refused,
    }

    /// A provider whose answers are scripted. Normalization and endpoint
    /// mapping are delegated to the real `MeshyClient`, so the tracker is
    /// tested against the real snapshot contract.
    struct ScriptedProvider {
        real: MeshyClient,
        polls: Mutex<VecDeque<Poll>>,
        last_poll: Mutex<Option<Poll>>,
        poll_calls: AtomicUsize,
        transfer: Mutex<Transfer>,
        transfer_calls: AtomicUsize,
        in_flight: AtomicUsize,
        max_in_flight: AtomicUsize,
        transfer_delay: Duration,
    }

    impl ScriptedProvider {
        fn new(polls: Vec<Poll>) -> Arc<Self> {
            Self::with_delay(polls, Duration::ZERO)
        }

        fn with_delay(polls: Vec<Poll>, transfer_delay: Duration) -> Arc<Self> {
            Arc::new(Self {
                real: MeshyClient::new("msy_test_key".to_string()),
                polls: Mutex::new(polls.into()),
                last_poll: Mutex::new(None),
                poll_calls: AtomicUsize::new(0),
                transfer: Mutex::new(Transfer::Ok),
                transfer_calls: AtomicUsize::new(0),
                in_flight: AtomicUsize::new(0),
                max_in_flight: AtomicUsize::new(0),
                transfer_delay,
            })
        }

        fn set_transfer(&self, transfer: Transfer) {
            *self.transfer.lock().unwrap() = transfer;
        }

        fn poll_calls(&self) -> usize {
            self.poll_calls.load(Ordering::SeqCst)
        }
    }

    fn http_error(status: u16) -> ProviderError {
        ProviderError::ApiError {
            status: reqwest::StatusCode::from_u16(status).unwrap(),
            body: String::new(),
        }
    }

    #[async_trait]
    impl TaskProvider for ScriptedProvider {
        async fn create_task(
            &self,
            _task_type: &TaskType,
            _body: serde_json::Value,
        ) -> Result<TaskCreateResponse, ProviderError> {
            Err(ProviderError::MissingApiKey)
        }

        /// Answers in order; the last answer repeats once the script is spent.
        async fn get_task(
            &self,
            _task_type: &TaskType,
            _task_id: &str,
        ) -> Result<serde_json::Value, ProviderError> {
            self.poll_calls.fetch_add(1, Ordering::SeqCst);
            let next = self.polls.lock().unwrap().pop_front();
            let answer = match next {
                Some(poll) => {
                    *self.last_poll.lock().unwrap() = Some(poll.clone());
                    poll
                }
                None => self
                    .last_poll
                    .lock()
                    .unwrap()
                    .clone()
                    .expect("the script has at least one answer"),
            };
            match answer {
                Poll::Task(raw) => Ok(raw),
                Poll::Http(status) => Err(http_error(status)),
            }
        }

        async fn cancel_task(
            &self,
            _task_type: &TaskType,
            _task_id: &str,
        ) -> Result<(), ProviderError> {
            Ok(())
        }

        async fn get_balance(&self) -> Result<i64, ProviderError> {
            Err(ProviderError::MissingApiKey)
        }

        async fn download_file(&self, _url: &str, dest: &Path) -> Result<u64, ProviderError> {
            self.transfer_calls.fetch_add(1, Ordering::SeqCst);
            let running = self.in_flight.fetch_add(1, Ordering::SeqCst) + 1;
            self.max_in_flight.fetch_max(running, Ordering::SeqCst);
            if !self.transfer_delay.is_zero() {
                tokio::time::sleep(self.transfer_delay).await;
            }
            let transfer = *self.transfer.lock().unwrap();
            let result = match transfer {
                Transfer::Ok => {
                    let bytes = glb_bytes();
                    std::fs::write(dest, &bytes)
                        .map(|()| bytes.len() as u64)
                        .map_err(ProviderError::Filesystem)
                }
                Transfer::Http(status) => Err(ProviderError::DownloadFailed(
                    reqwest::StatusCode::from_u16(status).unwrap(),
                )),
                Transfer::Refused => Err(ProviderError::Network(
                    reqwest::Client::new()
                        .get("http://127.0.0.1:1/")
                        .send()
                        .await
                        .expect_err("nothing listens on port 1"),
                )),
            };
            self.in_flight.fetch_sub(1, Ordering::SeqCst);
            result
        }

        async fn stream_task(
            &self,
            _task_type: &TaskType,
            _task_id: &str,
            _on_event: Box<dyn Fn(serde_json::Value) + Send>,
        ) -> Result<(), ProviderError> {
            Err(ProviderError::MissingApiKey)
        }

        async fn fetch_animation_library(&self) -> Result<serde_json::Value, ProviderError> {
            Err(ProviderError::MissingApiKey)
        }

        fn allowed_download_hosts(&self) -> &[&str] {
            self.real.allowed_download_hosts()
        }

        fn allowed_preview_hosts(&self) -> &[&str] {
            self.real.allowed_preview_hosts()
        }

        fn endpoint_for(&self, task_type: &TaskType) -> &str {
            self.real.endpoint_for(task_type)
        }

        fn snapshot(
            &self,
            task_type: &TaskType,
            raw: &serde_json::Value,
        ) -> Result<TaskSnapshot, ProviderError> {
            self.real.snapshot(task_type, raw)
        }
    }

    /// A minimal GLB the format registry accepts (header only).
    fn glb_bytes() -> Vec<u8> {
        let mut bytes = b"glTF".to_vec();
        bytes.extend_from_slice(&2u32.to_le_bytes());
        bytes.extend_from_slice(&32u32.to_le_bytes());
        bytes.resize(32, 0);
        bytes
    }

    fn task(id: &str, status: &str, progress: i64) -> Poll {
        Poll::Task(serde_json::json!({
            "id": id,
            "status": status,
            "progress": progress,
            "created_at": 1_700_000_000_000_i64,
        }))
    }

    fn succeeded(id: &str) -> Poll {
        Poll::Task(serde_json::json!({
            "id": id,
            "status": "SUCCEEDED",
            "progress": 100,
            "prompt": "a wooden chair",
            "model_urls": { "glb": "https://assets.meshy.ai/tasks/out/model.glb?Expires=1" },
            "consumed_credits": 20,
            "created_at": 1_700_000_000_000_i64,
            "started_at": 1_700_000_001_000_i64,
            "finished_at": 1_700_000_060_000_i64,
        }))
    }

    fn open_state(dir: &Path) -> AppState {
        AppState::new_with_keychain(
            dir.to_path_buf(),
            Arc::new(InMemoryKeychain::new()) as Arc<dyn Keychain>,
        )
        .unwrap()
    }

    fn temp_dir() -> PathBuf {
        tempfile::tempdir().unwrap().keep()
    }

    fn use_provider(state: &AppState, provider: &Arc<ScriptedProvider>) {
        *state.provider.lock().unwrap() = Some(provider.clone() as Arc<dyn TaskProvider>);
    }

    /// What `create_task_inner` leaves behind for a new task.
    fn start_tracking(state: &AppState, task_id: &str, created_at: i64) {
        state
            .database
            .ensure_task_stub(task_id, "text-to-3d-preview")
            .unwrap();
        state
            .database
            .track_task(task_id, "text-to-3d-preview")
            .unwrap();
        set_created_at(state, task_id, created_at);
    }

    fn set_created_at(state: &AppState, task_id: &str, created_at: i64) {
        let connection = rusqlite::Connection::open(state.data_dir.join("meshyforge.db")).unwrap();
        connection
            .execute(
                "UPDATE task_tracking SET created_at = ?2 WHERE task_id = ?1",
                rusqlite::params![task_id, created_at],
            )
            .unwrap();
    }

    fn ledger_state(state: &AppState, task_id: &str) -> String {
        state.database.tracked_task(task_id).unwrap().state
    }

    #[derive(Default)]
    struct Recorder(Mutex<Vec<TrackerEvent>>);

    impl Recorder {
        fn record(&self, event: TrackerEvent) {
            self.0.lock().unwrap().push(event);
        }

        /// Everything except progress snapshots, which carry provider data.
        fn outcomes(&self) -> Vec<TrackerEvent> {
            self.0
                .lock()
                .unwrap()
                .iter()
                .filter(|event| !matches!(event, TrackerEvent::Progress(_)))
                .cloned()
                .collect()
        }

        fn progress_count(&self) -> usize {
            self.0
                .lock()
                .unwrap()
                .iter()
                .filter(|event| matches!(event, TrackerEvent::Progress(_)))
                .count()
        }
    }

    fn complete(status: &'static str) -> TrackerEvent {
        TrackerEvent::Complete {
            task_id: TASK_ID.to_string(),
            status,
        }
    }

    fn settled(outcome: SettleOutcome) -> TrackerEvent {
        TrackerEvent::Settled {
            task_id: TASK_ID.to_string(),
            outcome,
        }
    }

    /// The defect this module exists to fix (assessment F2). A task still
    /// running when the app closed was never polled again: its only tracker
    /// was an in-memory list in the webview. Here the first "session" creates
    /// the task and ends; the second one finishes it with no help from a
    /// window.
    #[tokio::test]
    async fn a_task_left_running_by_an_earlier_session_is_finished_after_restart() {
        let dir = temp_dir();
        {
            let first_session = open_state(&dir);
            start_tracking(&first_session, TASK_ID, NOW);
            // The app closes here while the task is still running.
        }

        let state = open_state(&dir);
        let provider = ScriptedProvider::new(vec![succeeded(TASK_ID)]);
        use_provider(&state, &provider);
        let events = Recorder::default();
        let emit = |event: TrackerEvent| events.record(event);

        poll_due(&state, NOW, &emit).await;

        let asset = &state.database.get_all_assets().unwrap()[0];
        assert_eq!(asset.status, "SUCCEEDED");
        assert_eq!(asset.prompt.as_deref(), Some("a wooden chair"));
        assert_eq!(asset.consumed_credits, 20);
        assert_eq!(ledger_state(&state, TASK_ID), STATE_DOWNLOADING);
        assert_eq!(events.outcomes(), vec![complete("SUCCEEDED")]);

        download_due(&state, NOW, &emit).await;

        let model = state.asset_dir(TASK_ID).join("model.glb");
        assert_eq!(std::fs::read(&model).unwrap(), glb_bytes());
        let asset = &state.database.get_all_assets().unwrap()[0];
        assert!(
            asset.downloaded_at > 0,
            "the asset must be marked downloaded"
        );
        assert_eq!(ledger_state(&state, TASK_ID), STATE_SETTLED);
        assert_eq!(
            events.outcomes(),
            vec![complete("SUCCEEDED"), settled(SettleOutcome::Downloaded)]
        );

        // A settled task is never touched again.
        let calls = provider.poll_calls();
        poll_due(&state, NOW + 60_000, &emit).await;
        download_due(&state, NOW + 60_000, &emit).await;
        assert_eq!(provider.poll_calls(), calls);
    }

    #[tokio::test]
    async fn a_running_task_reports_progress_and_stays_tracked() {
        let state = open_state(&temp_dir());
        start_tracking(&state, TASK_ID, NOW);
        let provider = ScriptedProvider::new(vec![task(TASK_ID, "IN_PROGRESS", 40)]);
        use_provider(&state, &provider);
        let events = Recorder::default();

        poll_due(&state, NOW, &|event: TrackerEvent| events.record(event)).await;

        assert_eq!(ledger_state(&state, TASK_ID), STATE_TRACKING);
        assert_eq!(events.progress_count(), 1);
        assert!(events.outcomes().is_empty());
        let open = state.database.list_open_tracked_tasks().unwrap();
        assert_eq!(
            (open[0].status.as_str(), open[0].progress),
            ("IN_PROGRESS", 40)
        );
    }

    #[tokio::test]
    async fn with_auto_download_off_a_finished_task_is_saved_and_not_downloaded() {
        let state = open_state(&temp_dir());
        start_tracking(&state, TASK_ID, NOW);
        state
            .database
            .set_setting(SETTING_AUTO_DOWNLOAD, "false")
            .unwrap();
        let provider = ScriptedProvider::new(vec![succeeded(TASK_ID)]);
        use_provider(&state, &provider);
        let events = Recorder::default();
        let emit = |event: TrackerEvent| events.record(event);

        poll_due(&state, NOW, &emit).await;
        download_due(&state, NOW, &emit).await;

        assert_eq!(ledger_state(&state, TASK_ID), STATE_SETTLED);
        assert_eq!(provider.transfer_calls.load(Ordering::SeqCst), 0);
        assert_eq!(
            events.outcomes(),
            vec![complete("SUCCEEDED"), settled(SettleOutcome::Saved)]
        );
    }

    #[tokio::test]
    async fn a_failed_task_is_closed_and_announced_once() {
        let state = open_state(&temp_dir());
        start_tracking(&state, TASK_ID, NOW);
        let provider = ScriptedProvider::new(vec![task(TASK_ID, "FAILED", 0)]);
        use_provider(&state, &provider);
        let events = Recorder::default();
        let emit = |event: TrackerEvent| events.record(event);

        poll_due(&state, NOW, &emit).await;
        poll_due(&state, NOW + 60_000, &emit).await;

        assert_eq!(ledger_state(&state, TASK_ID), STATE_FAILED);
        assert_eq!(
            provider.poll_calls(),
            1,
            "a closed task is not polled again"
        );
        assert_eq!(events.outcomes(), vec![complete("FAILED")]);
    }

    /// TDD §12.2: a 429 backs off 5s, 10s, 20s, 40s. And however long the rate
    /// limit lasts, the paid task is never abandoned because of it.
    #[tokio::test]
    async fn rate_limited_polls_back_off_and_never_abandon_the_task() {
        let state = open_state(&temp_dir());
        start_tracking(&state, TASK_ID, NOW);
        let provider = ScriptedProvider::new(vec![Poll::Http(429)]);
        use_provider(&state, &provider);
        let events = Recorder::default();
        let emit = |event: TrackerEvent| events.record(event);

        let mut now = NOW;
        for expected_delay in [5_000, 10_000, 20_000, 40_000, 40_000, 40_000] {
            poll_due(&state, now, &emit).await;
            let row = state.database.tracked_task(TASK_ID).unwrap();
            assert_eq!(row.state, STATE_TRACKING);
            assert_eq!(row.last_error_code.as_deref(), Some("API_ERROR_429"));
            assert_eq!(row.next_attempt_at - now, expected_delay);

            // Not due yet: the provider must not be called.
            let calls = provider.poll_calls();
            poll_due(&state, row.next_attempt_at - 1, &emit).await;
            assert_eq!(provider.poll_calls(), calls);

            now = row.next_attempt_at;
        }
        assert!(events.outcomes().is_empty());
    }

    #[tokio::test]
    async fn a_good_answer_after_failures_clears_the_failure_streak() {
        let state = open_state(&temp_dir());
        start_tracking(&state, TASK_ID, NOW);
        let provider =
            ScriptedProvider::new(vec![Poll::Http(503), task(TASK_ID, "IN_PROGRESS", 10)]);
        use_provider(&state, &provider);
        let emit = |_event: TrackerEvent| {};

        poll_due(&state, NOW, &emit).await;
        let row = state.database.tracked_task(TASK_ID).unwrap();
        assert_eq!(
            row.next_attempt_at - NOW,
            10_000,
            "TDD §12.2: 5xx waits 10s"
        );

        poll_due(&state, row.next_attempt_at, &emit).await;

        let row = state.database.tracked_task(TASK_ID).unwrap();
        assert_eq!((row.attempts, row.next_attempt_at), (0, 0));
        assert_eq!(row.last_error_code, None);
    }

    #[tokio::test]
    async fn a_task_the_provider_no_longer_has_is_lost_after_three_answers() {
        let state = open_state(&temp_dir());
        start_tracking(&state, TASK_ID, NOW);
        let provider = ScriptedProvider::new(vec![Poll::Http(404)]);
        use_provider(&state, &provider);
        let events = Recorder::default();
        let emit = |event: TrackerEvent| events.record(event);

        let mut now = NOW;
        for _ in 0..2 {
            poll_due(&state, now, &emit).await;
            assert_eq!(ledger_state(&state, TASK_ID), STATE_TRACKING);
            now = state
                .database
                .tracked_task(TASK_ID)
                .unwrap()
                .next_attempt_at;
        }
        poll_due(&state, now, &emit).await;

        let row = state.database.tracked_task(TASK_ID).unwrap();
        assert_eq!(row.state, STATE_LOST);
        assert_eq!(row.last_error_code.as_deref(), Some("API_ERROR_404"));
        let asset = &state.database.get_all_assets().unwrap()[0];
        assert_eq!(asset.status, "FAILED");
        assert_eq!(asset.error_message.as_deref(), Some(LOST_MESSAGE));
        assert_eq!(events.outcomes(), vec![settled(SettleOutcome::Lost)]);
    }

    /// A streak of rate limits must not count toward the strike limit of a
    /// different failure.
    #[tokio::test]
    async fn transient_failures_do_not_count_toward_the_not_found_limit() {
        let state = open_state(&temp_dir());
        start_tracking(&state, TASK_ID, NOW);
        let provider = ScriptedProvider::new(vec![
            Poll::Http(429),
            Poll::Http(429),
            Poll::Http(429),
            Poll::Http(404),
        ]);
        use_provider(&state, &provider);
        let emit = |_event: TrackerEvent| {};

        let mut now = NOW;
        for _ in 0..4 {
            poll_due(&state, now, &emit).await;
            now = state
                .database
                .tracked_task(TASK_ID)
                .unwrap()
                .next_attempt_at;
        }

        let row = state.database.tracked_task(TASK_ID).unwrap();
        assert_eq!(row.state, STATE_TRACKING, "one 404 is not three");
        assert_eq!(row.attempts, 1);
    }

    #[tokio::test]
    async fn a_task_still_running_past_the_age_limit_is_lost() {
        let state = open_state(&temp_dir());
        start_tracking(&state, TASK_ID, NOW - MAX_TRACKING_AGE_MS - 1);
        let provider = ScriptedProvider::new(vec![task(TASK_ID, "IN_PROGRESS", 10)]);
        use_provider(&state, &provider);
        let events = Recorder::default();

        poll_due(&state, NOW, &|event: TrackerEvent| events.record(event)).await;

        let row = state.database.tracked_task(TASK_ID).unwrap();
        assert_eq!(row.state, STATE_LOST);
        assert_eq!(row.last_error_code.as_deref(), Some("TRACKING_EXPIRED"));
        assert_eq!(events.outcomes(), vec![settled(SettleOutcome::Lost)]);
    }

    /// An old task that DID finish is still saved: the age limit only ends
    /// tasks the provider has not finished.
    #[tokio::test]
    async fn an_old_task_that_finished_is_still_saved() {
        let state = open_state(&temp_dir());
        start_tracking(&state, TASK_ID, NOW - MAX_TRACKING_AGE_MS - 1);
        let provider = ScriptedProvider::new(vec![succeeded(TASK_ID)]);
        use_provider(&state, &provider);

        poll_due(&state, NOW, &|_event: TrackerEvent| {}).await;

        assert_eq!(ledger_state(&state, TASK_ID), STATE_DOWNLOADING);
        assert_eq!(
            state.database.get_all_assets().unwrap()[0].status,
            "SUCCEEDED"
        );
    }

    #[tokio::test]
    async fn a_ledger_row_with_an_unknown_task_type_never_reaches_the_provider() {
        let state = open_state(&temp_dir());
        state
            .database
            .ensure_task_stub(TASK_ID, "not-a-task-type")
            .unwrap();
        state
            .database
            .track_task(TASK_ID, "not-a-task-type")
            .unwrap();
        let provider = ScriptedProvider::new(vec![succeeded(TASK_ID)]);
        use_provider(&state, &provider);

        poll_due(&state, NOW, &|_event: TrackerEvent| {}).await;

        assert_eq!(provider.poll_calls(), 0);
        let row = state.database.tracked_task(TASK_ID).unwrap();
        assert_eq!(row.state, STATE_LOST);
        assert_eq!(row.last_error_code.as_deref(), Some("UNKNOWN_TASK_TYPE"));
    }

    #[tokio::test]
    async fn without_an_api_key_the_ledger_is_left_untouched() {
        let state = open_state(&temp_dir());
        start_tracking(&state, TASK_ID, NOW);
        let before = state.database.tracked_task(TASK_ID).unwrap();

        poll_due(&state, NOW, &|_event: TrackerEvent| {}).await;
        download_due(&state, NOW, &|_event: TrackerEvent| {}).await;

        assert_eq!(state.database.tracked_task(TASK_ID).unwrap(), before);
    }

    /// Deleting the asset while its task is tracked must not bring it back.
    #[tokio::test]
    async fn a_deleted_asset_is_not_recreated_by_a_later_poll() {
        let state = open_state(&temp_dir());
        start_tracking(&state, TASK_ID, NOW);
        let provider = ScriptedProvider::new(vec![succeeded(TASK_ID)]);
        use_provider(&state, &provider);
        state.database.delete_asset(TASK_ID).unwrap();

        poll_due(&state, NOW, &|_event: TrackerEvent| {}).await;

        assert_eq!(provider.poll_calls(), 0);
        assert!(state.database.get_all_assets().unwrap().is_empty());
    }

    #[tokio::test]
    async fn cancelling_a_task_stops_the_tracker_following_it() {
        let state = open_state(&temp_dir());
        start_tracking(&state, TASK_ID, NOW);
        let provider = ScriptedProvider::new(vec![task(TASK_ID, "IN_PROGRESS", 10)]);
        use_provider(&state, &provider);

        crate::commands::api::delete_task_inner(&state, &TaskType::TextTo3dPreview, TASK_ID)
            .await
            .unwrap();
        poll_due(&state, NOW, &|_event: TrackerEvent| {}).await;

        assert_eq!(ledger_state(&state, TASK_ID), STATE_CANCELED);
        assert_eq!(provider.poll_calls(), 0);
    }

    async fn saved_and_waiting_for_download(provider: &Arc<ScriptedProvider>) -> AppState {
        let state = open_state(&temp_dir());
        start_tracking(&state, TASK_ID, NOW);
        use_provider(&state, provider);
        poll_due(&state, NOW, &|_event: TrackerEvent| {}).await;
        assert_eq!(ledger_state(&state, TASK_ID), STATE_DOWNLOADING);
        state
    }

    #[tokio::test]
    async fn a_download_that_keeps_failing_is_given_up_after_five_attempts() {
        let provider = ScriptedProvider::new(vec![succeeded(TASK_ID)]);
        let state = saved_and_waiting_for_download(&provider).await;
        provider.set_transfer(Transfer::Http(500));
        let events = Recorder::default();
        let emit = |event: TrackerEvent| events.record(event);

        let mut now = NOW;
        for expected_delay in [5_000, 10_000, 20_000, 40_000] {
            download_due(&state, now, &emit).await;
            let row = state.database.tracked_task(TASK_ID).unwrap();
            assert_eq!(row.state, STATE_DOWNLOADING);
            assert_eq!(row.next_attempt_at - now, expected_delay);
            now = row.next_attempt_at;
        }
        download_due(&state, now, &emit).await;

        assert_eq!(ledger_state(&state, TASK_ID), STATE_DOWNLOAD_FAILED);
        assert_eq!(provider.transfer_calls.load(Ordering::SeqCst), 5);
        assert_eq!(
            events.outcomes(),
            vec![settled(SettleOutcome::DownloadFailed)]
        );
        // The asset stays saved, so a manual download is still possible.
        assert_eq!(
            state.database.get_all_assets().unwrap()[0].status,
            "SUCCEEDED"
        );
    }

    /// A network outage says nothing about the files, so it must not use up
    /// the download attempts.
    #[tokio::test]
    async fn a_network_outage_does_not_use_up_download_attempts() {
        let provider = ScriptedProvider::new(vec![succeeded(TASK_ID)]);
        let state = saved_and_waiting_for_download(&provider).await;
        provider.set_transfer(Transfer::Refused);
        let emit = |_event: TrackerEvent| {};

        let mut now = NOW;
        for _ in 0..8 {
            download_due(&state, now, &emit).await;
            let row = state.database.tracked_task(TASK_ID).unwrap();
            assert_eq!(row.state, STATE_DOWNLOADING);
            assert_eq!(row.attempts, 0);
            assert_eq!(row.last_error_code.as_deref(), Some("NETWORK_ERROR"));
            now = row.next_attempt_at;
        }

        // The network returns: the same row downloads normally.
        provider.set_transfer(Transfer::Ok);
        download_due(&state, now, &emit).await;
        assert_eq!(ledger_state(&state, TASK_ID), STATE_SETTLED);
    }

    /// BPR-07: at most three transfers at a time, however many tasks finish
    /// together.
    #[tokio::test]
    async fn concurrent_downloads_never_exceed_the_limit() {
        let state = open_state(&temp_dir());
        let ids: Vec<String> = (0..8)
            .map(|index| format!("01a039b2-b12c-7b56-b955-7fe20515ae{index:02}"))
            .collect();
        // Every poll answers with the id it was asked for; a per-id script is
        // not needed because the tracker reads the id from the ledger row.
        let provider =
            ScriptedProvider::with_delay(vec![succeeded(TASK_ID)], Duration::from_millis(40));
        use_provider(&state, &provider);
        for id in &ids {
            start_tracking(&state, id, NOW);
        }
        poll_due(&state, NOW, &|_event: TrackerEvent| {}).await;

        download_due(&state, NOW, &|_event: TrackerEvent| {}).await;

        let peak = provider.max_in_flight.load(Ordering::SeqCst);
        assert!(
            peak <= crate::app_state::MAX_CONCURRENT_DOWNLOADS,
            "peak concurrent downloads was {peak}"
        );
        assert!(peak > 1, "downloads should overlap up to the limit");
        for id in &ids {
            assert_eq!(ledger_state(&state, id), STATE_SETTLED, "{id}");
        }
    }

    #[test]
    fn poll_interval_is_clamped_and_defaults_when_unreadable() {
        let state = open_state(&temp_dir());
        assert_eq!(poll_interval(&state), Duration::from_secs(5));

        for (stored, expected_ms) in [
            ("3000", 3_000),
            ("1", 1_000),
            ("999999", 60_000),
            ("x", 5_000),
        ] {
            state
                .database
                .set_setting(SETTING_POLL_INTERVAL_MS, stored)
                .unwrap();
            assert_eq!(
                poll_interval(&state),
                Duration::from_millis(expected_ms),
                "{stored}"
            );
        }
    }
}
