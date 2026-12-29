# Feature Completeness — Pass 2: Tasks, Notifications & Creative Lab

## Document Metadata

| Field | Value |
|---|---|
| **Project** | MeshyForge — AI 3D Asset Studio |
| **Document Type** | Audit report (sweep T3, pass 2 of the sequential plan) |
| **Version** | 1.0.0 |
| **Date** | 2026-12-28 |
| **Baseline** | `fe52f46` (main) |
| **Charter** | v1.1.0, rules R1–R15 |
| **Ledger** | TASK-0060 |
| **Scope** | FR-CLAB-01–07, FR-TASK-01–07, FR-NOTIF-01–03 — 17 features, 75 criteria, 47 unique TC-IDs |
| **Type** | Read-only. No source or planning doc modified. |

**Tests actually run:** `npx vitest run` over `components/tasks`, `useActiveTaskPolling.test.tsx`,
`common/ErrorToast.test.tsx`, `generate/CreativeLabPanel.test.tsx`, `useNotifications.test.tsx`,
`stores/taskStore.test.ts` → **8 files / 80 tests passed**, 7.55 s. The packet's tests are
green. **That fact carries no weight here** — §D shows why.

---

## A. Supersession register (built first, per R14)

Pass 1 established that ADR-declared limits are a dedupe source. Read before the inventory.

### A.1 Mechanisms ADR-0026 moved — score on intent, cite the ADR

ADR-0026 §Decision moved polling, saving and downloading out of the webview into
`src-tauri/src/tracker.rs`. `useActiveTaskPolling.ts:4-19` states it plainly: the hook
"used to BE the tracker" and now only does "what needs a window". Four criteria name the
old mechanism literally:

| Criterion | Literal spec | Post-ADR-0026 reality | How scored |
|---|---|---|---|
| FR-TASK-02-F1 | `usePollTask(taskId, endpoint)` with TanStack `refetchInterval` | Rust poll loop from `setup` | **Superseded** — verified intent met |
| FR-TASK-02-F2 | `refetchInterval` fn returns `false` at terminal | `due_tracked_tasks` filters `WHERE state = ?1` (`storage/tracking.rs:85`) | **Superseded** — intent met |
| FR-TASK-02-F3 | `refetchIntervalInBackground: true` | Runs with no window at all — strictly stronger | **Superseded** — intent exceeded |
| FR-TASK-07-F2 | on success call `useDownloadAsset().mutate()` | tracker downloads; a guardrail **forbids** the frontend call (`useActiveTaskPolling.ts:21`, pinned by `ipc-contract.guardrail.test.ts`) | **Superseded** |

### A.2 Declared limits — **not** filed as findings

From ADR-0026 §Consequences `:69-72`: nothing runs while the app is closed; `Retry-After`
not read; **`maxConcurrentTasks` not enforced**; `stream_task` does not check HTTP status;
`save_completed_task` registered with no frontend caller. Also ADR-0015 / TPC-06 / TD-08
(`provider_payload` transitional, moved to `tracker.rs` unchanged), and TASK-0017's recorded
FR-CLAB-07-F1 keycap `candidate_ids` deferral.

**Closed and verified, so also not gaps:** `provider/retry.rs:47` (`401..=403 =>
RetryClass::Blocked`) implements retry with the two documented deviations, and
`AppState::download_permits` is the three-permit semaphore satisfying FR-INF-05-F7.

### A.3 Boundaries honoured (charter §7.7)

`create_text_to_motion` → T2 owns it, cited only. `TC-TASK-03-01` / `TC-INF-04-04` shared
SSE fixture → T7 owns it, cited only. `FR-SET-03-F1`'s "16 settings vs 13 store fields" →
T6 lead, not scored here.

### A.4 Two inventory defects found while building this register

1. **`FR-TASK-06-F02` is malformed** — zero-padded where every sibling is `F`+digits. The
   FRD therefore contains **no `FR-TASK-06-F2`**. Normalised to F2 for this inventory; the
   typo goes to `doc-sync`. It is still one of the 433, so no count changes.
2. **FR-CLAB-02 and FR-CLAB-04 have no Given/When/Then block** (test_plan §9.3 item 2).
   Their 5 rows here are **derived from the functional-requirements tables**, labelled as
   derived, and are not reported as spec gaps.

---

## B. Inventory

| Feature | Priority | Criteria | Notes |
|---|---|---|---|
| FR-CLAB-01…07 | Must ×7 | 27 (5,3,4,2,3,5,5) | CLAB-02/-04 derived |
| FR-TASK-01…07 | Must ×6, Should ×1 (TASK-03) | 32 (5,5,5,4,4,4,5) | includes normalised F02 |
| FR-NOTIF-01…03 | Must ×3 | 16 (5,4,7) | |
| **Total** | | **75** | |

TC-IDs: CLAB 18 + TASK 19 (−1 cross-ref = 18 counted for scoring, `TC-TASK-03-01` owned by
T7) + NOTIF 11 = **47**.


---

## C. Findings

| ID | Feature | Criterion | Pri | Expected | Actual (`file:line`) | Gate | Verdict | Severity | Route |
|---|---|---|---|---|---|---|---|---|---|
| **T3-01** | **FR-TASK-06** | **F02** | Must | History items read from SQLite, not polled | `TaskHistory.tsx:12` reads `useTaskStore` (in-memory Map). The only SQLite path, `list_tracked_tasks`, returns **open tasks only** — `commands/tracking.rs:11` "Every task the tracker is **still following**", backed by `list_open_tracked_tasks()`, and its own test `lists_only_tasks_that_are_still_followed` asserts the list is **empty after cancel**. `useActiveTaskPolling.ts:107` additionally skips any non-unfinished row during hydration | G4 | **Partial — major** | **misleading** | `inline-T1` + doc-sync for the F02 typo |
| **T3-02** | **FR-NOTIF-01** | **F2,F3,F4** | Must | Tauri notification plugin; title "MeshyForge — Task Complete/Failed"; body includes the task label | `useNotifications.ts:31-35` uses the **web** `Notification` API. The plugin is installed (`Cargo.toml:12`), registered (`lib.rs:30`, `:402`) and granted (`capabilities/default.json:10-11`), but **no file in `src/` imports `@tauri-apps/plugin-notification`** — zero matches for `sendNotification`/`requestPermission`/`isPermissionGranted`. Title is hardcoded `'MeshyForge'`; body is generic `'Your 3D asset is ready.'` — **the task label never reaches it** | G2,G4 | **Partial** | **misleading** | `inline-T1` |
| **T3-03** | **FR-NOTIF-01** | (beyond F1–F5) | Must | OS notification on completion | `useNotifications.ts:31` checks `Notification.permission === 'granted'` but **`requestPermission()` is never called anywhere in `src/`**. On a fresh install the condition is never true, so the OS notification silently never appears while every test passes | G4 | **Declared-only** | **misleading** | `inline-T1` |
| **T3-04** | **FR-TASK-04** | F1,F2,F3,F4 | Must | Cancel on active cards; confirmation dialog with credit-refund warning; `delete_task`; status → CANCELED in store **and SQLite** | Extends charter W1. `useDeleteTask` (`useMeshyApi.ts:255`) has **zero callers**. `TaskCard.tsx:38-46` wires ✕ to `removeTask` — a Map delete (`taskStore.ts:47`). No dialog, no `delete_task`, no CANCELED write. Backend is ready: `delete_task` is registered and `storage/tracking.rs` exposes `cancel_tracked_task` | G3,G4,G5 | **Declared-only** | **misleading** | `inline-T1` |
| **T3-05** | **FR-TASK-05** | F1,F2,F3,F4 | Must | Retry re-submits the stored `task_log` body; disabled on 402; new id | Extends charter W2. **Feature absent** — zero retry affordance in `components/tasks/`. Deeper than a button: F2 needs the original body, and `task_log` **has no production reader at all** (2026-12-10 §1). Two-layer gap | G3,G4 | **Absent** | missing | `inline-T1`, needs a task **pair** |
| **T3-06** | **FR-TASK-07** | F4,F5 | Must | Download button when auto-download is off; download errors show a toast **with retry** | No such button in `TaskCard.tsx` (full file: title, badge, progress, timestamp, error, ✕ only). `useActiveTaskPolling.ts:147` fires `toast.error('Asset saved but download failed')` with **no `action`** — a failed download cannot be retried from the UI | G4 | **Partial** | **misleading** | `inline-T1` |
| **T3-07** | **FR-TASK-01** | F2,F4 | Must | Card shows **endpoint**; `aria-live="polite"` on status text | `TaskCard.tsx` shows label `:33`, badge `:36`, progress `:51`, elapsed `:53` — **no endpoint**, and `ActiveTask` has **no `endpoint` field**, so it is unrepresentable. `aria-live` occurs in exactly **one** file in all of `src/`: `CreditBalance.tsx:28`. F4 and UI/UX SEM-07 fail | G1,G4 | **Partial** | missing (a11y) | `inline-T1` |
| **T3-08** | **FR-NOTIF-03** | F1,F3,F4 | Must | CSD §10.3 pattern; 402 subscription link; 401 Settings button | **Two divergent error paths.** The canonical one (`errors.ts:65`) is correct — `SUBSCRIPTION_URL` `:20` used at `:92`, `openSettings` at `:75,:82`. But `CreativeLabPanel.tsx:4,40` uses the stale `showErrorToast` (`ErrorToast.tsx:8`), where `:27-29` is **`onClick: () => { /* Navigate to settings */ }`** — an empty handler — and `:15-18` gives 402 copy with **no link or action**. A live path shows a button that does nothing | G4 | **Partial** | **misleading** | `inline-T1` (delete the duplicate) |
| T3-09 | FR-NOTIF-03 | F6 | Must | 429 auto-dismisses when retry succeeds | No mechanism. `errors.ts:98-101` fires a warning with no dismissal handle; nothing observes a later success | G4 | Absent | missing | `inline-T1` |
| T3-10 | FR-TASK-06 | F4 | Must | History shows label, badge, **credits**, timestamp | `TaskHistory.tsx:27-40` renders label, relative time, badge — **credits missing**; `ActiveTask` has no credits field | G1,G4 | Partial | missing | `inline-T1` |
| T3-11 | FR-NOTIF-02 | F2 | Must | Toaster at root with `z-[100]` | Root-mounted ✓ (`App.tsx:24`) but **no `z-[100]`** anywhere in `src/`. Sonner's default stacking is higher, so intent is likely met | — | spec-literal miss | Info | `doc-sync`, not a code change |

---

## D. G5 evidence — assertion bodies, not labels (R11)

The packet's 80 passing tests do not evidence the 75 criteria. Four worked cases, each
quoted from the `expect(...)`:

**1. `TaskCard.test.tsx:88-96` — one test, two claimed TC-ids, neither verified.**

```js
// TC-TASK-04-01 / TC-TASK-04-02: remove button removes the task from the store
it('calls removeTask when the remove button is clicked', async () => {
  await user.click(screen.getByRole('button', { name: /remove task from monitor/i }));
  expect(removeTaskMock).toHaveBeenCalledTimes(1);
  expect(removeTaskMock).toHaveBeenCalledWith('task-abc');
});
```

`TC-TASK-04-01` requires a confirmation dialog with credit-refund copy; `TC-TASK-04-02`
requires a DELETE plus a CANCELED status. The assertion checks neither. The button's own
accessible name — *"Remove task from monitor"* — is the honest label; the FRD's is "Cancel".

**2. `TaskMonitor.test.tsx:83` — the history test that cannot see T3-01.**

```
it('moves completed tasks to the history section with label and status', ...)
```

Label and status only. F02 (SQLite) and F4 (credits) are unasserted, which is exactly why
both fail silently. **No `TaskHistory.test.tsx` exists** — the component is covered only
through the monitor, with an in-memory store preseeded, so the persistence question is never
posed.

**3. `ErrorToast.test.tsx:85,102,113,124,132` — tests for the stale duplicate, none for its stub.**

Every case calls `showErrorToast(error)` and asserts a `toast.*` fired. None clicks the
"Update Key" action, so the empty `onClick` at `ErrorToast.tsx:27-29` is unreachable by the
suite. `errors.test.ts` covers `handleMutationError` separately — the **divergence itself is
never compared**, which is how two paths drift unnoticed behind a green suite.

**4. `useActiveTaskPolling.test.tsx:197` — the hydration test that proves the gap.**

```js
await waitFor(() => expect(invokedCommands()).toContain('list_tracked_tasks'));
```

An invocation assertion, not a terminal-task assertion. Paired with the fixture at `:79`
(`if (command === 'list_tracked_tasks') return Promise.resolve(tracked)`), the test supplies
whatever `tracked` it chooses — so it passes whether or not the real command can ever return
a settled task. It cannot (T3-01). A green test built on an optimistic stub is precisely the
class the charter's §A exists to catch.

**Inventory:** `TaskCard` 6, `TaskMonitor` 5, `TaskProgressBar` 6, plus `CreativeLabPanel`
(including `TC-GEN-02-08`, a genuine 403 assertion), `useActiveTaskPolling`,
`useNotifications`, `ErrorToast`, `taskStore` — **8 files, 80 tests, all passing**.

---

## E. Per-feature verdict roll-up

| Feature | Verdict | Basis |
|---|---|---|
| FR-CLAB-01 Keychain | **Complete** | format selector `CreativeLabBadgeOptionsForm.tsx:149-151` = glb/obj/zip with spec labels; costs 6/30 `creativeLabConfig.ts:23-25` |
| FR-CLAB-02 Fridge Magnet | **Complete** *(derived inventory)* | `:31-33` |
| FR-CLAB-03 Figure | **Complete** | image-only flow, costs ✓ |
| FR-CLAB-04 Vinyl Figure | **Complete** *(derived inventory)* | `:47` |
| FR-CLAB-05 Brick Figure | **Complete** | 403 IP path real: `CreativeLabPanel.tsx:26-29`, asserted at `CreativeLabPanel.test.tsx:282-298`; `retry.rs:47` blocks 403 from retry |
| FR-CLAB-06 Lamp | **Complete** | `CreativeLabLampOptionsForm.tsx:117` ZIP = lampshade + base disk |
| FR-CLAB-07 Keycap | **Partial (recorded)** | costs 12/50 ✓ `creativeLabConfig.ts:71-72`; manual `candidateId` = TASK-0017's declared TODO |
| FR-TASK-01 | **Partial** | F2 (no endpoint), F4 (no `aria-live`) |
| FR-TASK-02 | **Complete** via supersession | F1–F3 superseded, intent verified; F4 ✓ bridged; F5 ✓ `WHERE state = ?1` |
| FR-TASK-03 (Should) | **Complete** | opt-in `:199`, fallback `:204-205`, listener `:116` |
| **FR-TASK-04** | **Declared-only** | all four criteria; hook exists, unused |
| **FR-TASK-05** | **Absent** | all four; also needs a `task_log` reader |
| **FR-TASK-06** | **Partial** | F02 major; F4 credits; F3 label drift ("Clear Finished" vs "Clear Done") |
| **FR-TASK-07** | **Partial** | F1 ✓, F2 superseded ✓, F3 ✓; F4/F5 fail |
| **FR-NOTIF-01** | **Partial** | F2/F3/F4 fail; permission never requested |
| FR-NOTIF-02 | **Complete*** | F1 ✓; F2 spec-literal only (T3-11); F3/F4 sonner defaults |
| **FR-NOTIF-03** | **Partial** | F1/F3/F4 fail on the Creative Lab path; F6 absent |

**14 of 17 Complete or Complete-via-supersession.** **CLAB is genuinely healthy** — an
independent confirmation that TASK-0017's fix held, including the 403 handling that pass 1
almost misreported as missing. The concentration is in **FR-TASK-04/05/06/07 and
FR-NOTIF-01**: five Must-Have features.

## F. NOT RUN register (R5)

| Item | Reason |
|---|---|
| FR-NOTIF-02 F3/F4 (3–5 s dismiss, `aria-live` on toasts) | sonner internal defaults; needs a rendered-DOM assertion |
| FR-TASK-01 F5 (`aria-valuenow`) | `Progress` passes `value` to the base-ui primitive, which should emit it — but **no test asserts the DOM attribute** and there are zero `aria-valuenow` occurrences in `src/` |
| FR-NOTIF-01 F2 on real Windows | the Web `Notification` API may be unsupported outright in a Tauri webview; needs the running app |
| FR-CLAB-03/04/05/06 output-artifact claims (OBJ+MTL, STL pair, textures) | response-shape claims require a live Meshy task |
| FR-TASK-03 F2 (`app.emit('task-progress')`) | the Rust emit site was not opened this pass; the listener side is verified |

## G. Cross-cutting observations (one line each, R9)

- **A third duplicated implementation**: `ErrorToast.tsx` vs `errors.ts` — same failure shape
  as the wire-knowledge copies TASK-0015 deleted. Add to charter §7.4's register.
- **Optimistic fixtures as a class**: `useActiveTaskPolling.test.tsx:79` and
  `TaskMonitor.test.tsx` both preseed exactly the state that hides the gap. T7 stream 3 should
  sample **fixture setup**, not only assertions.
- **`ActiveTask` is too narrow for three criteria at once** (F2 endpoint, F4 credits,
  FR-TASK-05's stored body) — one type change unblocks several rows.
- **Lead → pass 5 (T6):** `PreferencesPanel.tsx` wires 4 of 13 settings; the FR-SET-03-F1
  "16 settings" question stays with T6 (§A.3).

## H. Summary

Eleven findings — **six `misleading`**, two Absent-class, three Info/doc.

The headline is **T3-01**: task history does not survive a restart, because the one command
that could supply it is explicitly scoped to *unfinished* tasks and its own test asserts that
scoping. It is **not** among ADR-0026's declared limits, so unlike pass 1's CC-02 it is a
genuine discovery. **T3-03** is the quietest severe item: OS notifications are silently dead
on a fresh install because permission is checked and never requested.

**Method check.** Applying R14 first changed the outcome materially — six of the seventeen
features came back Complete or superseded-Complete rather than "gap", and the two items pass 1
over-claimed (concurrency, `save_completed_task`) were excluded here by design. R15 also fired
again: a truncated grep initially suggested the CLAB 403 handling was missing; it is not.



**Deliberately not filed:** ADR-0026's five declared limits (§A.2); the `save_completed_task`
orphan; TPC-06 `provider_payload`; FR-CLAB-07-F1 keycap candidate ids (recorded TASK-0017
TODO); `create_text_to_motion` (T2's); the SSE fixture duplication (T7's).
