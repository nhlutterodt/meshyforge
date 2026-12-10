# Scheduled and batch generation: capability assessment

| | |
|---|---|
| Date | 2026-12-10 |
| Baseline | `8be4447` (main, after ADR-0025) |
| Type | Read-only assessment. No code was changed and no test suite was run. |
| Question | Can MeshyForge run scheduled or batch asset generation safely, and can the running app account for what it did? |
| Sources | Source at the baseline, the governing docs, and the live Meshy docs read on 2026-12-10 (rate limits, pricing, usage, webhooks). |

## 1. Verdict

MeshyForge has no scheduling, batch or queue capability today, and it is not close to one.
Three things stand in the way, in this order:

1. **Task orchestration lives in the webview, not in Rust.** Polling, saving and downloading a
   finished task are driven by a React hook. Nothing runs without a mounted window.
2. **In-flight tasks are not durable.** A task that is still running when the app closes is never
   picked up again. Meshy charges credits at creation and keeps files for 3 days on
   non-Enterprise plans, so this already loses paid output today, with or without scheduling.
3. **The controls the docs rely on for unattended safety are not in the code.** The retry and
   backoff strategy, the download semaphore and the concurrency limit are documented or stored
   as settings but not implemented.

The audit side is equally thin: `task_log` records successful create calls only, has no reader,
and nothing in the app can show the owner what was submitted, what it cost or why it failed.

Scheduling is also an explicit non-goal in the design docs. Building it is an owner decision
that needs an ADR, not just a feature ticket.

The recommended path is in section 6: fix durability and the missing controls first (this has
value on its own), then add the audit ledger, then batch jobs, then the clock.

## 2. What exists today

| Capability | State | Evidence |
|---|---|---|
| Create one task per user action | Works | `create_task_inner`, `src-tauri/src/commands/api.rs:106` |
| Poll or stream a task | Works, driven by the webview | `src/hooks/useActiveTaskPolling.ts:273` (interval), `:304` (SSE) |
| Save and auto-download on success | Works, driven by the webview | `handleTaskSnapshot`, `src/hooks/useActiveTaskPolling.ts:139` |
| Active task tracking | In-memory Zustand `Map`, not persisted | `src/stores/taskStore.ts:30` |
| Background work in Rust | None. Only `spawn_blocking` for local conversion | `src-tauri/src/commands/conversions.rs:470` |
| Queue, job or schedule tables | None. Five migrations, none for jobs | `src-tauri/migrations/` |
| Create-call log | Successful creates only | `log_task_create`, `src-tauri/src/storage/database.rs:860` |
| Credit balance | Read on demand and every 60 s by the UI | `src/hooks/useCreditBalance.ts:15` |
| Credit cost per request | Static text in UI panels only | e.g. `src/components/generate/RiggingPanel.tsx:14` |
| Window lifecycle | Default. Closing the window exits the process | no `on_window_event` in `src-tauri/src/lib.rs` |
| Tray, autostart, single-instance | None | `src-tauri/Cargo.toml`, `src-tauri/capabilities/default.json` |
| Startup recovery pattern | Exists for local conversions and DB restore | `recover_interrupted_conversions`, `src-tauri/src/app_state.rs:71` |

Two existing pieces are directly reusable:

- Every create command already funnels through one validated function (`create_task_inner`).
  A runner can call it per item and inherit the same validation and logging.
- ADR-0025 already established the pattern this feature needs: a ledger row per unit of work,
  a `running` state, and a startup pass that marks survivors `interrupted`.

## 3. Findings

Severity is about unattended generation. "Pre-existing" means the defect affects the app today.

### F1. Orchestration depends on the webview (High)

The poll loop, the success detection, `save_completed_task` and `download_asset` are all called
from `useActiveTaskPolling` in the frontend. Rust only answers individual requests. A scheduler
cannot be built on this: the pipeline stops when the window is closed, reloaded or crashed.

### F2. In-flight tasks are stranded on restart (High, pre-existing)

- `create_task_inner` writes a `PENDING` stub row (`database.rs:410`).
- The only tracker of that task is the in-memory `taskStore` (`taskStore.ts:30`), filled by
  `addTask` in `useMeshyApi.ts:59`.
- No code reads `PENDING` or `IN_PROGRESS` rows at startup. The stub stays `PENDING` forever.

Meshy charges at creation ("Meshy charges credits when it creates a task", live Usage docs) and
retains files for 3 days on non-Enterprise plans (`Meshy_Documentation/01-quickstart.md:78`).
Closing the app during a generation therefore loses a paid asset unless the owner fetches it
elsewhere within 3 days. A batch of 30 makes this 30 times worse.

### F3. Documented retry strategy is not implemented (High)

`docs/technical_design_document.md:1819` (§12.2) specifies backoff for 429, 5xx, timeouts and
network errors. `docs/security_threat_model.md:117` cites that section as the mitigation for
retry storms that exhaust credits. There is no retry, backoff or `Retry-After` handling in
`src-tauri/src/meshy/client.rs` or anywhere in `src-tauri/src`. Frontend create mutations use
`retry: 0`. A 429 is surfaced to the user as an error toast and nothing else.

This is a code and documentation disagreement on a security control. It should be reported as
such whatever is decided about scheduling.

### F4. Download semaphore is not implemented (Medium)

`docs/coding_standards.md:1624` (BPR-07) requires a maximum of 3 concurrent downloads through a
Rust semaphore. `docs/security_threat_model.md:104` and `:156` cite it as a control. There is no
semaphore in `src-tauri/src`. One `download_asset` call downloads its files in sequence, but
concurrent calls are unbounded. A batch finishing together would start one download chain per
task.

### F5. `maxConcurrentTasks` is stored but never enforced (Medium)

`src/stores/settingsStore.ts:45` persists `maxConcurrentTasks: 5`. It has no setter, no reader
and no effect. Nothing limits how many tasks the app submits. Meshy enforces the account limit
with a 429 (`NoMorePendingTasks`), which the app does not handle (F3).

### F6. The audit trail cannot answer basic questions (High for this request)

`task_log` (`001_initial.sql:35`) is described as "every API call (successful or not)". In
practice (`database.rs:843-907`):

- Only successful create calls are written. A 402, 429 or 400 leaves no record.
- Polls, cancels, downloads and saves are not recorded.
- `credits_before`, `credits_after` and `error` are never written.
- `request_body` is stored uncapped while `response_body` is capped at 4 KiB. Image inputs are
  sent as data URIs, so one image-to-3D row can hold megabytes of base64.
- There is no read path: no query function outside tests, no IPC command, no UI.
- `TaskHistory` (`src/components/tasks/TaskHistory.tsx`) reads the in-memory store, so history
  is empty after every restart.

The threat model marks Repudiation as not applicable at every boundary
(`security_threat_model.md:89` and following) because a single user performs every action by
hand. That reasoning stops holding once the app spends credits without a person present.

### F7. Cost is not known to the backend (Medium)

Credit costs are literal strings and constants in UI panels. Rust has no cost table, so no
backend budget check is possible. The live pricing page also shows a matrix the static values
do not model (model, texture resolution, Ultra geometry and low-poly surcharges for 3D
generation). One value disagrees with the live page: Lamp is 6 prototype and 30 build in
`creativeLabConfig.ts:60`, and 30 prototype and 6 build on the live page. The live page may be
the one that is wrong. It needs a real request to settle.

### F8. Poll loop does not scale to a batch (Medium)

`useActiveTaskPolling.ts:276` uses `setInterval` with an async body and no in-flight guard. With
many tasks, a tick that takes longer than the interval overlaps the next. Errors are written to
`console.error` and the task is polled again forever; there is no cap for a task that returns
404 every time. The live docs also say `Retry-After` is sent when a polled task is still
running. The app ignores it.

### F9. No single-instance guard (Medium for a runner)

Two app instances today are harmless. Two instances each running a scheduler would submit every
due job twice. The recovery path already solved the same class of problem with an exclusive
lock file (decision D-020). A runner needs the equivalent.

### F10. SSE client ignores the HTTP status (Low, pre-existing)

`client.rs:229-235` does not check `response.status()` before reading the stream. A 401 or 429
is read as an empty stream and returns `Ok`. The polling safety net hides it.

### F11. Local Meshy docs are stale (Low)

`Meshy_Documentation/04-rate-limits.md` was last changed 2026-08-25. The live page differs:

| Item | Local copy | Live, 2026-12-10 |
|---|---|---|
| Studio concurrent tasks | 20 | 60 (20 on some earlier plans) |
| Enterprise concurrent tasks | 50 | 100 |
| Queue-limit message | `NoMoreConcurrentTasks` | `NoMorePendingTasks` (the old name only on unlimited plans with no credits) |
| Pacing headers | not mentioned | `Retry-After`, `X-RateLimit-Limit`, `-Remaining`, `-Reset` |
| Webhook authentication | none documented | `X-MESHY-API-WEBHOOK-SECRET-KEY` header |

The `meshy-webhook-handler` skill states that no signature exists. That is now wrong.

### F12. Scope and governance (blocking decision)

- `docs/technical_design_document.md:45` lists "Automated pipeline scheduling / cron jobs" as a
  non-goal.
- `docs/feature_requirements_documentation.md:4203` and `:4207` exclude scheduling and a batch
  queue from the MVP.
- `docs/coding_standards.md:1966` tracks the batch queue as TD-06, post-MVP.

Building this reverses a recorded non-goal and adds a new protected asset (credits spent with
no person present). It needs an ADR and a threat-model update before code.

### Side finding

`CLAUDE.md` points to `.claude/project-adapter.md`, `.claude/gates.json` and
`.claude/scaffolds.md`. None of them exists in this worktree or in the main checkout.

## 4. Where the practical value is

Ranked by value to a single owner on a paid plan.

| Rank | Use | Needs a clock? | Notes |
|---|---|---|---|
| 1 | **Reliable completion.** Every submitted task is tracked to the end and downloaded, across restarts. | No | Fixes F1 and F2. Worth doing alone. |
| 2 | **Batch generation.** N prompts or a folder of images with one set of options, run under a concurrency limit and a credit cap. | No | TD-06. The main time saver. |
| 3 | **Pipelines.** Preview, then refine, then remesh or rig, chained per item. | No | Each stage is a manual click today. Each stage is a separate charge. |
| 4 | **Deferred start.** "Run this batch at 01:00." | Yes, one-shot | Useful when queues are busy in the day. |
| 5 | **Recurring maintenance.** File verification sweep, backup, orphan cleanup, balance snapshot. | Yes, recurring | Costs no credits. Reuses `verify_asset_files` and `RecoveryManager`. |
| 6 | **Recurring generation.** The same prompt every week. | Yes, recurring | Weak value and the highest spend risk. Not recommended in a first version. |

Most of the value (ranks 1 to 3) needs a durable queue and a runner, not a scheduler. The clock
is the last and smallest part.

## 5. Design options

### Option A (recommended): durable job queue with an in-process Rust runner

- New tables by numbered migration: `jobs`, `job_items`, `job_events`.
- One runner task started in `setup`, owning dispatch, polling, save and download in Rust.
  The frontend becomes a viewer: it lists jobs and listens for events.
- Startup pass resumes every non-terminal item, the same shape as
  `recover_interrupted_conversions`.
- Scheduling is a `not_before` timestamp and an optional recurrence rule evaluated by the same
  runner. Jobs run only while the app is open.
- No new HTTP surface, no new capability, no OS integration. New crates: none required
  (`tokio` and `chrono` are already present); a cron-expression parser is avoidable by offering
  fixed intervals.

### Option B: Option A plus an OS wake-up

A Windows Task Scheduler, launchd or systemd entry starts `meshyforge --run-due` without a
window. This gives true unattended runs with the app closed. It costs a headless process mode,
keychain access without a session UI, per-platform installers, and a larger attack surface
(another program can now trigger spend by starting the binary). Defer until Option A has been
used for a while and the need is proven.

### Option C: batch UI on top of the current webview orchestration

Cheapest to build. It inherits F1, F2, F3 and F8, so a closed window or a reload loses the
batch after the credits are spent. Not recommended.

### Rejected: webhooks

Meshy delivers only to a public `https://` URL. A desktop app has none without a relay service,
which would put a third party between Meshy and the user's library.

## 6. Required controls

Each control is tied to the risk it answers. "Enforced in Rust" means the frontend cannot skip it.

### Spend

| Control | Detail |
|---|---|
| Rust cost table | One table keyed by task type and options. The UI reads it over IPC instead of holding its own numbers (fixes F7). |
| Estimate and confirm | Creating a job shows the estimated total. The confirmed figure is stored on the job. |
| Per-job hard cap | The runner checks the cap before every create, because the charge happens at create. |
| Daily cap and balance floor | Global settings. The runner pauses all jobs when either is reached. |
| Balance bracketing | Read balance before the first and after the last create of a job, and periodically between. Fills the unused `credits_before` and `credits_after` idea with real data. |
| No recurring generation by default | Recurrence is limited to maintenance jobs unless the owner turns it on. |

### Double-spend

Meshy's create call has no idempotency key in the docs. This is the control that matters most:

- A create that fails with a clear 4xx or 5xx is safe to retry under the §12.2 rules.
- A create that **times out or loses the connection after the request was sent** has an unknown
  outcome. The runner must mark the item `unknown`, not retry it, and reconcile through the task
  list endpoint (`Meshy_Documentation/10-text-to-3d.md:195`) or leave it for the owner.
- An item moves to `submitting` in SQLite **before** the HTTP call and to `submitted` with the
  task id after it. A crash between the two is found at startup and treated as `unknown`.

### Rate and concurrency

- One semaphore in the runner, sized to the lower of the user setting and the plan limit
  (fixes F5).
- `429` with `Retry-After`: wait that long.
- `429` with `NoMorePendingTasks`: wait for one of the runner's own tasks to finish. There is no
  `Retry-After` on this response.
- Download semaphore of 3 (fixes F4).
- The §12.2 table implemented once, in the runner (fixes F3).

### Stop conditions

- Global pause, persisted, visible in the status bar, honoured before every create.
- Automatic pause on 401 (key rejected), 402 (no credits), or a missing key.
- Circuit breaker: pause a job after N consecutive item failures.
- Limits on items per job and on job age.
- Cancel stops new creates. Running tasks are either left to finish and download, or cancelled
  at Meshy. The owner chooses per job, and the choice is recorded.

### Schedule semantics

- Missed runs: a job whose time passed while the app was closed runs at most once on the next
  start, and only after a visible notice. Never run a backlog of repeats.
- Single-instance lock so only one process runs the queue (fixes F9).
- Wall-clock changes and sleep: compare against stored UTC timestamps, never count ticks.

### Input and boundary

- Validate every item with `validate_creation_body` at enqueue and again at dispatch.
- A folder of images is a new file-read surface. Canonicalise paths, restrict to a
  user-picked directory, and cap file size and count.
- The runner takes the provider from `AppState::provider()` each time. The key never enters a
  job row, an event or a log line.
- Job payloads must not hold signed URLs. Image inputs are stored as a file reference and a
  digest, not as base64 (fixes the unbounded `request_body` in F6).

## 7. Audit capability

What the running app should be able to answer, and what is needed for it.

| Question | Today | Needed |
|---|---|---|
| What was submitted, when, by which trigger? | Successful creates only, not readable | `job_events` row per transition, with trigger `manual`, `scheduled` or `resume` |
| What did it cost? | `consumed_credits` per saved asset | Estimate, actual per item, balance before and after per job |
| What failed and why? | Toast at the time, then nothing | Error code and sanitised message per event |
| Was a rate limit or cap hit? | Not recorded | Event per wait, pause and cap stop |
| Which runs were skipped or missed? | Not applicable | Event per missed or skipped run |
| Can I see it and export it? | No | Read command, an Activity view, CSV and JSON export |
| Does it match Meshy's own record? | No | Compare against `GET /openapi/v1/usage/tasks` |

Notes on the last row. The Usage API returns 403 unless the key belongs to a Studio or
Enterprise team, it omits Creative Lab and cancelled tasks, and it lists a task only after it
finishes. On other plans the only external check is the balance difference, which is why
balance bracketing is in the spend controls.

Rules for the ledger itself:

- Append-only. No update or delete path in the app except a retention sweep.
- A stated retention policy (for example 12 months or N rows) so the table cannot grow without
  bound. TASK-0050 already carries the retention question for poll auditing.
- No secrets, no signed URLs, no prompt text beyond what `assets.prompt` already stores.
- Keep `task_log` as the HTTP-envelope record, but write failed creates too and cap
  `request_body`.

## 8. Suggested delivery order

Each slice is one reviewable change. Slices 1 to 3 are worth shipping even if scheduling is
never built.

| Slice | Content | Closes |
|---|---|---|
| 0 | ADR reversing the scheduling non-goal, with the option chosen. Threat-model update for unattended spend. | F12 |
| 1 | Rust-side task tracker: poll, save and download in Rust, resume non-terminal tasks at startup. Retry and backoff, download semaphore, SSE status check. | F1, F2, F3, F4, F8, F10 |
| 2 | Audit ledger: events table, failed-create logging, request-body cap, read command, Activity view, export. | F6 |
| 3 | Rust cost table, estimate over IPC, per-job cap, daily cap, balance floor, global pause. | F5, F7 |
| 4 | Batch jobs: job and item tables, enqueue command, double-spend states, cancel, progress events. | TD-06 |
| 5 | Clock: `not_before`, fixed-interval recurrence for maintenance jobs, missed-run rule, single-instance lock, keep-running-in-tray option. | F9 |
| 6 | Optional: OS wake-up (Option B). | |

Also, independent of the above: refresh `Meshy_Documentation/` and the webhook skill (F11), and
either add or stop referencing the three missing `.claude` files.

## 9. Decisions that belong to the owner

1. Reverse the non-goal and build this at all? Slice 1 is a defect fix and can go ahead either way.
2. Must jobs run while the app is closed? If not, Option A is enough and Option B is never needed.
3. Default caps: per-job credits, daily credits, balance floor, concurrency.
4. On cancel, should running Meshy tasks be cancelled or left to finish?

## 10. Limits of this assessment

- Read-only. Findings come from reading source and docs at `8be4447`. No app run, no test run.
- F2 is derived from code paths (no reader of non-terminal rows exists). It was not reproduced
  by closing a running app.
- The Lamp price disagreement in F7 is unresolved.
- The owner's Meshy plan tier is unknown, so the applicable concurrency limit and whether the
  Usage API is available are not known.
- Live Meshy pages were read once on 2026-12-10 and may change.
