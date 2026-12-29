# Feature Completeness — Pass 1: Cross-cutting Register + FR-INF-04/07

## Document Metadata

| Field | Value |
|---|---|
| **Project** | MeshyForge — AI 3D Asset Studio |
| **Document Type** | Audit report (T7 streams 1 + 2, pass 1 of the sequential plan) |
| **Version** | 1.1.0 (errata applied — see §M) |
| **Date** | 2026-12-28 |
| **Status** | Complete for streams 1–2; stream 3 (verification) is TASK-0066 |
| **Baseline** | `fe52f46` (main) |
| **Charter** | [feature-completeness-2026-12-28-charter.md](feature-completeness-2026-12-28-charter.md) v1.1.0 |
| **Ledger** | TASK-0064 |
| **Type** | Read-only. No source, planning doc, lockfile or config was modified. |

### Commands actually run (R1, R5)

| What | How |
|---|---|
| Command parity, registration sites, orphan detection | `ipc-parity.mjs` — parses `tauri::generate_handler![…]` blocks, `#[tauri::command]` decls, the `CommandName` union and every `invoke(` site |
| Dead-export sweep | `dead-exports.mjs` — 99 zero-production-importer exports, filtered in §E |
| Test-file delta | `git ls-files` vs `git ls-tree origin/fix/recovery-review-closeout` + `Compare-Object` |
| ADR-0023 | `git ls-tree -r origin/docs/track2-decision-briefs -- docs/adr` |
| Gate baseline | charter §5 |

Two parser failures occurred, recorded because both would have produced major **false**
findings had they gone unchecked:

1. **`generate_handler!` → 0 commands.** `lib.indexOf('generate_handler!')` matched a
   **doc comment** at `lib.rs:55` that mentions the macro. The first run therefore
   reported "51 declared, none registered". Fixed with bracket-balanced scanning and
   `//`-stripping.
2. **21 commands "never invoked".** Twelve are false: `useMeshyApi.ts:50` invokes
   **dynamically** (`invoke(command, { body })`, `command: CommandName`), so `create_*`
   names never appear as literals; they live in the config objects at `:76+`.

Both are the R11/R13 class — a mechanical match that looks authoritative and is not.

---

## A. FR-INF-07 — command registration (Must, Phase 1)

| ID | Criterion | Evidence | Verdict |
|---|---|---|---|
| F1 | `AppState` holds `Database` + lazy `MeshyClient` | `app_state.rs` (432 lines); `MeshyClient::new` at `client.rs:51` | Complete |
| F2 | Client built from keychain key on first use | `security/keychain.rs` → `AppState`; `api_key()` at `client.rs:40` | Complete |
| F3 | All TDD §10 commands registered | 49 in the normal block (`lib.rs:59`) + 2 in the recovery block (`lib.rs:405`) = **50 unique**; union = **50**; set difference **empty both ways** | Complete |
| F4 | Inputs validated before the API call (IPC-04, VAL-01) | `commands/validation.rs` (1,061 lines) | Complete — per-command depth re-checked in pass 5 |
| F5 | `Result<T, String>` with JSON-encoded errors (IPC-01) | `commands/error.rs` (62 lines) | Complete — sampled |

**FR-INF-07: Complete.** A genuine pass. Note carefully: §7.1's "9 undocumented commands"
is a *documentation* gap and does **not** make F3 fail. Conflating the two would be a
finding error.

## B. FR-INF-04 — Meshy HTTP client (Must, Phase 1)

| ID | Criterion | Evidence | Verdict |
|---|---|---|---|
| F1 | `new(api_key)`, 120 s timeout, rustls, pooling | `client.rs:51`; `.timeout(Duration::from_secs(120))` at `:61`; `Cargo.toml:25` `reqwest = { version = "0.12", features = ["json","stream","rustls-tls-native-roots"], default-features = false }` | Complete — with a **deliberate, documented deviation** |
| F2 | `create_task` POST + Bearer | `client.rs:87` | Complete |
| F3 | `get_task` GET `{endpoint}/{task_id}` | `client.rs:118` | Complete |
| F4 | `delete_task` DELETE | `client.rs:135` | Complete |
| F5 | `download_file` streams (BPR-04) | `client.rs:153`; `bytes_stream()` + per-chunk `write_all` `:202-214`; `:16` records the old buffering bug | Complete — **perf P-10 is fixed** |
| F6 | `stream_task` SSE, `data:` parsing | `client.rs:222`; `Accept: text/event-stream` `:233`; `:237-241` | Complete |
| F7 | `get_balance()` GET `/v1/balance` | `client.rs:263,266`; wiremock 401/402/429/500 at `:385-471` | Complete |
| F8 | All methods `Result<T, MeshyError>` | every signature above | Complete |
| F9 | `MeshyError` = `ApiError, DownloadFailed, Network, Filesystem, Json, Database, MissingApiKey, InvalidInput` | `client.rs:292-320` defines `ApiError, DownloadFailed, DownloadTooLarge, Network, Filesystem, Json, MissingApiKey, InvalidApiKey` | **Partial** |
| F10 | 4xx/5xx → `ApiError { status, body }` | variant carries both fields; four status-specific tests prove the mapping | Complete |

**F1's deviation, recorded not judged.** The FRD says "rustls TLS"; the manifest selects
`rustls-tls-native-roots`, not plain `rustls-tls`, with the reason written out at
`Cargo.toml:17-23`: plain `rustls-tls` (= `webpki-roots`) trusts only a bundled Mozilla
set, which broke a real download origin, whereas native roots keep rustls as the
implementation while sourcing trust from the OS store — and avoid adding OpenSSL on
Linux. This is consistent with ADR-0002's signed-download-origin posture. **Verdict
stays Complete**: the criterion's intent (rustls, not native-tls/OpenSSL) is met, the
trust-store choice is a better answer than the spec's literal one. Logged as a
`doc-sync` candidate alongside F9, not as a defect.

**F9 in detail.** Two FRD-named variants **do not exist** — `Database` (absent entirely)
and `InvalidInput` (absent; the nearest is the narrower `InvalidApiKey`, so an
invalid-input condition has no honest error type). Two exist that the FRD does not name:
`DownloadTooLarge { declared, limit }`, added deliberately for BPR-04 with a written
rationale at `:296-299`, and `InvalidApiKey`.

Disposition: **`doc-sync`, not a code fix.** The code's shape is better-reasoned than the
spec's list, so the FRD should be corrected rather than the enum widened to satisfy a
stale line. Severity **Info** — behaviour is correct either way. Recorded here rather
than silently resolved, per R8.

**FR-INF-04: Partial (F9).**


---

## C. Register — registered commands with zero production callers

Five `CommandName` entries whose only occurrence anywhere in `src/` is the union
declaration itself (`tauri.ts:85,86,89,93,94`). Checked per-token (R13) and re-checked
by hand after the dynamic-invoke correction in the preamble.

| Command | Serves | Prod | Assessment |
|---|---|---|---|
| **`reveal_in_file_manager`** | **FR-EXP-04 — Must, Phase 4** | **0** | **Real gap — see §D** |
| **`get_storage_usage`** | FR-EXP-05 — Should | 0 | Corroborates §2.1: `StatusBar.tsx:17` hardcodes `0`. The command is *also* wrong (`COUNT(*)`, not bytes). Dead **and** incorrect. |
| **`list_asset_conversions`** | ADR-0025 | 0 | **Declared, not discovered.** ADR-0025 §Follow-ups `:149-152` lists *"a UI surface for `verify_asset_files` and the conversion ledger"* under **"Not built, offered."** An accepted, recorded omission. Correct finding: **no ledger task owns it** → pass 3 cites, does not file |
| **`verify_asset_files`** | ADR-0025 | 0 | Same declaration at `:149-152`. Scope note so nobody double-counts: the **automatic** download guard is live and tested in `commands/api.rs:245-292` (`CORRUPT_FILE`, plus `download_asset_inner_rejects_corrupt_artifact_content` at `:2359` and the redownload-preserves-previous test at `:2400`). This command is the separate **on-demand re-check**, whose `…_inner` (`conversions.rs:563`) has no production caller — only the `#[tauri::command]` wrapper at `:110` and tests at `:1029/:1053/:1065`. Missing piece is the UI, which was offered and not taken |
| `save_completed_task` | ADR-0015/-0026 | 0 (1 test) | **Not a gap, and already declared.** ADR-0026 §Consequences `:72` states *"`save_completed_task` stays registered with no frontend caller"*; `useActiveTaskPolling.ts:21` and its test at `:285` (`not.toContain('save_completed_task')`) enforce it. The wrapper is orphaned because ADR-0026 migrated the duty into the Rust tracker. Disposition: candidate removal or a doc note — **not** a completeness finding, and per R14 not a discovery either. |

**Net: four genuinely unreachable commands, one explained migration artifact.**

## D. NEW Must-Have gap — FR-EXP-04 "Reveal asset in OS file manager"

[AssetDetail.tsx:250-253](../../src/components/gallery/AssetDetail.tsx):

```jsx
<Button variant="ghost">
  <FolderOpen className="mr-1 h-4 w-4" />
  Reveal
</Button>
```

**No `onClick` prop at all.** Its three neighbours in the same row do have handlers —
`:244` favourite, `:247` export, `:254` delete. This one renders, is enabled, is styled
identically, and does nothing.

Verified on both sides (R4): the Rust command is fully implemented and tested
(`reveal_in_file_manager` was an explicit Phase-1 gate item and is the canonicalisation
pattern `export_asset` later reused per TASK-0016), it is registered at `lib.rs:59`, and
it is in the union at `tauri.ts:86`. There is **no second path** to it — `AssetCard.tsx`
has no context menu, only `onClick={onSelect}` at `:26` and the favourite star at `:44-50`.

| Field | Value |
|---|---|
| **Verdict** | `Declared-only` |
| **Failed gate** | G3 — no call site. G1/G2 pass; the Rust G4 path works |
| **Priority** | **Must Have**, Phase 4 |
| **Severity** | **misleading** — an enabled button indistinguishable from its working siblings |
| **Fix cost** | one `onClick` invoking an existing, tested command |
| **Route** | `inline-T1` |

The cheapest Must-Have fix found so far, and the cleanest illustration of the 2026-08-25

## E. Register — dead exports, filtered to signal

The raw sweep returned **99** exports with zero production importers. Reporting that
number would be noise: the bulk is legitimate surface.

| Class | Count | Why excluded |
|---|---|---|
| `src/components/ui/**` shadcn primitives | ~45 | Library re-exports (`DropdownMenu*`, `Dialog*`, `InputGroup*`, `Progress*`). Designed to expose more than is used. |
| Type-only exports (`interface`/`type`) | ~30 | Erased at build; a missing importer is not dead code. Some are IPC mirrors used by the parity guardrail. |
| `src/test-utils.tsx` | 3 | The test harness itself. |

**Signal set — production code that exists and is never reached:**

| Export | File | Serves | Status |
|---|---|---|---|
| `EmptyState` | `components/common/EmptyState.tsx` | **FR-GAL-07 Must** | charter §2.1 W6 |
| `ExportProgress` | `components/export/ExportProgress.tsx` | **FR-EXP-02 Must** | charter §2.1 W4 |
| `useDeleteTask` | `hooks/useMeshyApi.ts:255` | **FR-TASK-04 Must** | charter §2.1 W1 |
| `usePromptPresets` | `hooks/usePromptPresets.ts:14` | FR-SET-05 Should | charter §2.1 W5 |
| `rightsSummary` | `components/gallery/RightsEditor.tsx` | helper | **Not dead** — used inside its own file by `RightsEditor`; the sweep excludes self-references. Reported as a false positive, not a finding. |
| `useRecoveryStatus` | `hooks/useRecovery.ts` | ADR-0009 UI | **New lead** → pass 5 |
| `FRIDGE_MAGNET_DEFAULTS` | `creativeLab/creativeLabConfig.ts` | FR-CLAB-02 | Likely shared-config alias → pass 2 (T3) |
| `DEFAULT_POLL_INTERVAL_MS`, `DEFAULT_STALE_TIME_MS`, `SIDEBAR_*`, `DEFAULT_GC_TIME_MS` | `lib/constants.ts` | UI/UX constants | Referenced only in tests. **New lead** → pass 5 |

The `constants.ts` cluster is worth flagging: six exported constants read by **no
production file** means `src/lib/constants.ts` — an IEP step 2.3 deliverable whose stated
purpose is "endpoint map and defaults" as a single source of truth — is partly bypassed by
inline literals.

## F. Register — settingsStore fields never read

13 persisted fields, 7 actions. Per-token reference count outside the store itself:

| Field | Prod reads | Note |
|---|---|---|
| **`maxConcurrentTasks`** | **0** | **Declared limit, not a discovery — see note below.** |
| `defaultAiModel` | 12 | healthy |
| `pollIntervalMs` | 10 | healthy |
| `useSseStreaming` | 9 | healthy |
| `autoDownloadOnSuccess` / `notifyOnTaskComplete` | 7 each | healthy |
| the 7 `default*` fields | 3 each, **only `MultiImagePanel` + `PreferencesPanel`** | lead → pass 2 |

**`maxConcurrentTasks = 5` is persisted and read by nothing — and it is not even editable.**
Two corrections to how this was first written:

1. **"Editable" was wrong.** There is no `setMaxConcurrentTasks` action in
   `settingsStore.ts` (7 actions for 13 fields) and no control in
   `PreferencesPanel.tsx`, which wires only poll interval, SSE, auto-download and notify.
   It is **inert config**, not a broken control.
2. **Severity `misleading` was wrong, and it was already declared.** ADR-0026
   §Consequences `:69-72` lists *"`maxConcurrentTasks` is still not enforced"* among its
   known limits, alongside `Retry-After`, `stream_task` status checking, and the orphaned
   `save_completed_task`. Nothing misleads a user who was never offered a toggle. Per R14
   this is a **declared limit**, so the finding is narrower and different in kind:
   **assessment F5 of `scheduled-generation-assessment-2026-12-10.md` is still open after
   ADR-0026, was correctly re-declared in that ADR, and has never been given a ledger
   task.** The gap is ownership, not enforcement.

**Revised disposition:** severity **Info** (dead field) rising to **Warn** only against the
governance half — *an ADR-declared limitation with no owner will not be picked up by any
future session reading the ledger*. Route: new ledger task, and `doc-sync` if the field
should simply be deleted until a concurrency feature needs it.

**Separate lead, T6's not T3's:** `FR-SET-03-F1` requires *"all 16 settings from TDD §16.1
are editable"*, but `settingsStore` declares 13 fields. That 16-vs-13 discrepancy is a
T6 criterion reached from a T3 observation — recorded as a cross-packet lead per §7.7, not
scored here.

**Lead from the 7 `default*` fields:** they are consumed only by `MultiImagePanel` and
`PreferencesPanel` — **not** by `TextTo3DPanel` or `ImageTo3DPanel`. If FR-SET-03 means
"preferences supply generation defaults", two of the four primary panels ignore them.
Handed to pass 2 (T1, generation), which owns those files.

## G. Register — tests that claim a TC id they do not verify

The rubric's G5 failure class, enumerated. In every case the test **passes**.

| Test file:line | Claims | Actually asserts | Feature |
|---|---|---|---|
| `EmptyState.test.tsx:24,60,76` | TC-GAL-07-01, -02, -03 | `EmptyState` in isolation, given `actionLabel` **as a prop**; never mounts the gallery | FR-GAL-07 **Must** |
| `AssetGrid.test.tsx:204,213,222` | TC-GAL-07 (again) | the substituted inline `<div>` strings | FR-GAL-07 **Must** |
| `AssetGrid.test.tsx:176-190` | TC-GAL-06-01 | renders 50 assets **without** virtualization; asserts `data-virtual` is absent | FR-GAL-06 **Must** |
| `TaskCard.test.tsx:85-96` | TC-TASK-04-01 **and** -02 | `removeTaskMock` called — no dialog, no DELETE | FR-TASK-04 **Must** |
| `StatusBar.test.tsx:64-70` | TC-EXP-05-01 | `getByText(/assets/i)` with a comment admitting `storageUsage = 0` | FR-EXP-05 Should |
| `AssetCard.test.tsx:91,96` | TC-GAL-02-03 | comments describe a context menu "with export/tag/delete/reveal" that **does not exist** in `AssetCard.tsx` | FR-GAL-02 **Must** |

**Five of the six are Must-Have.** A TC-id coverage check run mechanically over this repo
reports FR-GAL-07 at 3/3 and FR-TASK-04 at 2/2. Both are false.

`TC-GAL-07` is the worst case: the tests use the spec's **exact button copy**
("Add API Key", "Go to Generate", "Clear Filters"), so they read like faithful
acceptance tests. They simply never render the screen that should contain them.

---

## H. Register — three open questions from the charter, all resolved

### H1. ADR-0023 is **not lost** (closes charter §7.2)

`git ls-tree -r origin/docs/track2-decision-briefs -- docs/adr` returns
**`docs/adr/0023-user-confirmed-start-fresh-recovery.md`**, added in commit `f2e61af`
("docs(governance): accept ADR-0023 start-fresh; record D-023 retention").

TASK-0056's ledger note explains the gap exactly: when that task was cherry-picked onto
`main` so it could merge independently of the unmerged recovery stack, the conflicts were
resolved by dropping "**the ADR-0023 index row**" along with the other stack
bleed-through.

**Corrected disposition:** not a lost decision. An **accepted ADR stranded on an
unmerged branch**, leaving `main`'s ADR index with a numbering gap (0022 → 0024) while a
live decision that amends ADR-0008/0009's terminal-recovery stance exists only off-`main`.
The real risk is that an agent reading `main` concludes start-fresh recovery is
undecided. Severity **Warn**, route **doc-sync/merge**, not `adr-log`.

### H2. Ledger ids 0051–0055 are **reserved, not missing** (closes charter §7.4)

No `id: TASK-0051…0055` entries exist in `docs/governance/*.yaml`, but TASK-0056's note
says it plainly: *"ledger 44 tasks (the remaining entries arrive with the stack)"*, and
TASK-0053/0054/0055 are referenced in notes on that stack. So the ids are in use by
unmerged work, and **0057 was the correct next id** — the "sequential, never reused" rule
was honoured, not violated. No action; charter §7.4's hygiene item is withdrawn.

### H3. The test-count delta is **unmerged work, not a regression** (closes charter §7.6)

`Compare-Object` between `git ls-files` on `main` and
`origin/fix/recovery-review-closeout`:

| | |
|---|---|
| main | **67** test files |
| every candidate branch (`origin/fix/recovery-review-closeout`, `feat/task-0055-start-fresh`, `origin/docs/track2-decision-briefs`, `fix/restore-request-guardrails`) | **68** |
| on branch, not main | `src/hooks/useActiveTaskPolling.polling.test.tsx`, `src/hooks/useActiveTaskPolling.streaming.test.tsx` |
| on main, not branch | `src/hooks/useConvertAssetLocal.test.tsx` |

So main is **one** file net below the stack (two absent, one added after the branch
point), and the charter's "two files" estimate came from comparing against the 69-file
ADR-0025 *working tree*, which was neither main nor a committed branch.

**Disposition: no coverage regression to report.** But note the consequence for pass 2:
FR-TASK-02 (polling) and FR-TASK-03 (SSE) have their dedicated test files on an
**unmerged** branch. T3 must score against `main`, where only
`useActiveTaskPolling.test.tsx` exists — and must not conclude the coverage is absent,
only unmerged.

## I. Corrections this pass made to the charter

Reported because the charter is the instrument every later pass trusts.

1. **§2.1 W6 was wrong and is fixed.** It claimed `useKeyboardShortcuts` had zero
   production importers. It is imported at `routes.tsx:18` and called at `:115` — fully
   wired. The dead component in that grep was **`EmptyState`**. Cause: an
   `'A|B'` alternation grep returned hits and the line numbers were attributed to the
   wrong token. Now **R13** in §10.
2. **FR-EXP-04 was added** — a new Must-Have gap (§D) found by the orphaned-command
   check, not previously in the charter.
3. **§7.4's ledger-hygiene item withdrawn** (H2), **§7.2 downgraded** from "possibly lost"
   to "stranded unmerged" (H1), **§7.6 resolved without a regression claim** (H3).
4. **FR-INF-04 F9 recorded as a spec divergence routed to `doc-sync`**, not a code defect.

## J. NOT RUN register (R5)

| Item | Why not run | What would settle it |
|---|---|---|
| FR-INF-04 F3/F4 endpoint round-trip against Meshy | no live key | smoke test |
| FR-INF-07 F4 per-command validation depth | 1,061-line `validation.rs` not read line-by-line in this pass | pass 5 (T6) |
| `verify_asset_files` intended trigger | ADR-0025 says a guard; whether it runs on startup, on download or on demand is not stated in the ADR summary read here | read ADR-0025 §Decision |
| FR-PREV-04 memory cleanup | manual gate, UI/UX §13.2 / test_plan §9.3 item 3 | Playwright + DevTools, or manual |

## K. Leads handed to later passes

- **→ pass 2 (T3):** `FRIDGE_MAGNET_DEFAULTS`; `TC-TASK-02/03` test files unmerged (H3);
  `maxConcurrentTasks` never read (§F) belongs to FR-TASK-01/03 enforcement.
- **→ pass 3 (T5):** `list_asset_conversions`, `verify_asset_files` unreachable (§C);
  `FR-EXP-04` is T5's feature and the button is in `AssetDetail.tsx`, which §9 assigns to
  **T4** — boundary decided here: **T4 owns the button, T5 owns the command.** Synthesis
  must merge them into one finding, not two.
- **→ pass 4 (T4):** `EmptyState` unused (FR-GAL-07), `AssetCard` context menu absent.
- **→ pass 5 (T6):** `useRecoveryStatus` unreachable; six `constants.ts` exports read only
  by tests.

---

## L. Verdict summary

**Stream 1 — 2 features scored (15 criteria).**

| Feature | Priority | Verdict |
|---|---|---|
| FR-INF-04 Meshy HTTP client | Must | **Partial** — F9 only (`Database` + `InvalidInput` variants absent). F1 Complete with a documented trust-store deviation. |
| FR-INF-07 Command registration | Must | **Complete** — 50 registered = 50 in union, exact parity both directions, minimal recovery surface |

**Stream 2 — findings raised, deduped against charter §6 and §4.2.**

| # | Finding | Feature | Verdict | Severity | Route |
|---|---|---|---|---|---|
| CC-01 | Reveal button has no `onClick`; command registered and tested, never called | **FR-EXP-04 Must** | `Declared-only` | **misleading** | `inline-T1` |
| CC-02 | `maxConcurrentTasks` persisted, **no setter, no control**, read by nothing — **already declared in ADR-0026** | FR-TASK-01/03 (enforcement), FR-SET-03 (editability) | dead config | Info (Warn for the missing owner) | new ledger task for **ownership**; 16-vs-13 lead → T6 |
| CC-03 | `EmptyState` built, tested, never mounted; gallery substitutes bare `<div>`s with wrong copy and 2 of 3 states | **FR-GAL-07 Must** | `Declared-only` | **misleading** | `inline-T1` |
| ~~CC-04~~ | `list_asset_conversions`, `verify_asset_files` unreachable | ADR-0025 surface | — | — | **WITHDRAWN as a finding** — declared "not built, offered" at ADR-0025 `:149-152`; remains in §C as register data with the ownership note |
| CC-06 | `MeshyError` variant list diverges from FR-INF-04-F9 | FR-INF-04 | **unresolved** | deferred | **re-opened, not closed** — ADR-0004 §Decision `:195-197` mandates `ProviderError` carry the **same variants** as `MeshyError`; pass 1 never compared them, and its `provider/error.rs` enumeration used a pattern that **misses tuple variants**, so "4 variants" is unreliable. Handed to TASK-0066 (T7) for a complete read |
| CC-05 | Six `constants.ts` exports read only by tests | FR-INF-02 / UI-UX | `Partial` | Info | → pass 5 |
| CC-07 | `AssetCard` context menu described in tests, absent in code | **FR-GAL-02 Must** | `Declared-only` | missing | → pass 4 |

**Three charter items closed by evidence, all resolving *against* my earlier framing:**
ADR-0023 exists on an unmerged branch (not lost); ids 0051–0055 are reserved by that stack
(not an anomaly); the test-file delta is unmerged work (not a regression). **One charter
finding was found to be my own error and corrected** (§2.1 W6 → `EmptyState`), producing
R13.

**Method note worth carrying forward.** This pass produced its largest finding
(CC-01/FR-EXP-04) from a *parser that initially worked* — the orphaned-command check — and
two near-catastrophic false findings from parsers that initially **didn't** (§preamble:
0 registered commands, 21 never invoked). The difference between catching them and
publishing them was refusing to accept a surprising number without reading the source it
came from. Passes 2–7 should treat every "0" and every suspiciously large count as a
question about their own tooling first.

---

## M. Errata after the ADR-limits review (v1.1.0)

A post-pass review against ADR-0026 §Consequences found that **two of this report's seven
findings were re-reports of already-declared limitations**, and one severity was inflated.
Corrected in place rather than left for synthesis to catch:

| Item | Was | Now |
|---|---|---|
| CC-02 `maxConcurrentTasks` | "persisted, **editable**, read by nothing" · severity **misleading** · route `inline-T1` | **no setter, no UI control** · severity **Info** (the field) + **Warn** (no owning task) · route = new ledger task for *ownership*. ADR-0026 `:69-72` already declares it unenforced |
| CC-05-adjacent `save_completed_task` orphan | presented as a register discovery | **declared** at ADR-0026 `:72`; retained in the table as an orphan with the correct provenance, not a completeness finding |
| Charter §6 dedupe index | ledger tasks + completed work only | **§6.1 added** — ADR `Consequences` / `Known limits` / `Deviation` sections are now a first-class dedupe source, with **R14** binding it |
| Charter §10 rules | R1–R13 | **R14** (ADR-limit dedupe), **R15** (self-check tooling before trusting a count) added |
| TASK-0063 evidence gate | "all **five** numbered migrations" | **six** — `006_task_tracking.sql` shipped with ADR-0026. The gate as written would have failed a correct audit |
| `FR-TASK-06-F02` | unnoticed by the 433-count sweep | malformed zero-padded id recorded in charter §7.5 → `doc-sync`. Still one of the 433; only the per-feature row set changes |
| **CC-04** (re-audit, pass 3 step 0) | filed as a genuine `Declared-only` gap | **withdrawn.** ADR-0025 §Follow-ups `:149-152` lists *"a UI surface for `verify_asset_files` and the conversion ledger"* under **"Not built, offered."** Third over-claim of the same class. Per-token ADR search (R13) then reading all hits (R1) settled it |
| **CC-06** (re-audit, pass 3 step 0) | closed as "FRD list is stale → `doc-sync`" | **re-opened.** ADR-0004 §Decision `:195-197` — inside the adopted Decision, not an option — mandates `ProviderError` *"replaces `MeshyError`. Same variants, different name."* Pass 1 compared `MeshyError` to the FRD only and **never tested parity**. Worse, the `provider/error.rs` enumeration used a pattern matching only brace- and bare-comma variants, so it **misses tuple variants** like `Network(reqwest::Error)`; the "4 variants" count is unreliable. Handed to TASK-0066 for a complete read |
| **My own mid-edit error** | I wrote that the `verify_asset_files` guard "runs on the download/convert path" | **wrong, caught by checking my own claim before leaving it.** That guard lives separately in `api.rs:245-292`; `verify_asset_files_inner` (`conversions.rs:563`) has no production caller at all. Recorded because the error I nearly published is the exact error this audit exists to catch |

**Surviving findings after the re-audit: CC-01, CC-03, CC-07 stand** (zero ADR/baseline
mentions for `EmptyState`, `empty state`, `context menu`, `InvalidInput`; `reveal_in_file_manager`'s
3 hits are all about it being export's reusable precedent, none declaring it unused).
CC-02 re-scoped, CC-04 withdrawn, CC-06 re-opened — **three of seven over-claims, all from
the same habit**: treating a newly observed behaviour as an undiscovered one.

**What this says about the method, not just about these rows.** Both misses came from the
same habit: treating a *newly observed* behaviour as an *undiscovered* one. The codebase
had already written down what it deliberately does not do; I had indexed the ledger but not
the ADRs. R14 exists so the next pass queries the right documents first. CC-01, CC-03, CC-04,
CC-06 and CC-07 all survive this review unchanged — they are genuine and undeclared.




method defect: file exists, command exists, button renders, suite green. It was **not**
in the charter.
