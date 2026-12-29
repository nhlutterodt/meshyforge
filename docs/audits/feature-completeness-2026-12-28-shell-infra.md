# Feature Completeness — Pass 5: Shell, Auth, Settings & Platform

## Document Metadata

| Field | Value |
|---|---|
| **Project** | MeshyForge — AI 3D Asset Studio |
| **Document Type** | Audit report (sweep T6, pass 5 of the sequential plan) |
| **Version** | 1.0.0 |
| **Date** | 2026-12-28 |
| **Baseline** | `fe52f46` (main) |
| **Charter** | v1.1.0, rules R1–R20 |
| **Ledger** | TASK-0063 |
| **Scope** | FR-KEY-01–04 (24) + FR-SET-01–05 (32) + FR-INF-01/02/03/05/06/08 (47) = **103 criteria**; 66 unique TC-IDs |
| **Type** | Read-only. No source or planning doc modified. |

**Tests run:** `npx vitest run` over `components/settings`, `components/common`, `useApiKey`,
`useCreditBalance`, `src/lib` → **20 files / 152 tests passed**, 63 s.

---

## A. Step 0 — dedupe and supersession

**R18 (prior audits):** the E2E/UI QA record marks **QA-01** (navigation dead-end while an asset is
open) as *found, root-caused, fixed and re-verified*, and **ENV-01** as a local-machine issue — both
closed, neither re-filed here.

**Superseded names, not defects:**

| Criterion | FRD names | Actual |
|---|---|---|
| FR-KEY-01-F7 | `delete_key` | **`delete_api_key`** — wired at `ApiKeyManager.tsx:60` via `remove()`, asserted at `ApiKeyManager.test.tsx:212` |
| FR-KEY-02-F1 | `get_api_key` returns the key so the client can be built | `useApiKey.ts:8,36` — *"reports existence only — it returns a boolean, never the key"*. **Better than spec**; Rust builds the client from the keychain. Credit, not a gap |

**Declared, not filed:** `theme` (TD-01 dark-only MVP), auto-update (TD-02), i18n (TD-03), batch
queue (TD-06) per FRD §8; ADR-0020's idempotent no-op; ADR-0018's production-inert rights.

## B. The settings model is incoherent — the packet's central finding

**`FR-SET-03-F1` is wrong twice over.** It requires *"all **16** settings from TDD §16.1 are
editable"*, but TDD §16.1 lists **17** keys and `settingsStore.ts` declares **13** fields. The four
absentees:

| TDD §16.1 key | In store? | Editable? | Honoured? |
|---|---|---|---|
| `api_key_service` | no | no | fixed constant in `security/keychain.rs` — arguably not a user setting |
| `theme` | no | no | legitimately out (TD-01) |
| **`max_concurrent_tasks`** | **yes** | **no setter, no control** | **read by nothing** (pass 1 §F) |
| **`max_concurrent_downloads`** | **no** | n/a | **honoured as a compile-time const** — `app_state.rs:41 = 3` |
| `gallery_page_size` | no | no | hardcoded literal; `useAssets.ts:4,20` cites §16.1 in a comment |

**The two concurrency settings are exactly inverted** — the one that exists is dead, the one that
works isn't a setting. F1 fails as written *and* the spec's count is wrong, so this needs `doc-sync`
on the FRD plus a product decision on which knobs should be user-facing.

**`FR-SET-03-F2`** persists via Zustand `persist`, while the tracker reads
`tracker_poll_interval_ms` / `tracker_auto_download` from the SQLite settings table
(`useActiveTaskPolling.ts:164-180`). Two stores, bridged one way; the bridge works, the duplication
is undocumented.


---

## C. Findings

| ID | Feature | Criterion | Pri | Expected | Actual (`file:line`) | Gate | Verdict | Severity | Route |
|---|---|---|---|---|---|---|---|---|---|
| **T6-01** | **FR-SET-03** | **F1** | Must | All 16 §16.1 settings editable | **17 keys in TDD §16.1, 13 in the store, concurrency settings inverted** (§B). No control for `max_concurrent_tasks`, `max_concurrent_downloads` or `gallery_page_size` | G1,G4 | **Partial** | **misleading** | `inline-T1` + **`doc-sync`** + owner decision |
| **T6-02** | **FR-KEY-02** | **F4** | Must | With no key, TopBar shows **"No API Key"** instead of the balance | `TopBar.tsx` (full read) renders `<CreditBalance />` **unconditionally** — no key-state branch. `No API Key` exists only in `errors.ts:73` (a toast) and the **unused** `EmptyState` test | G4 | **Absent** | **misleading** — first-run users get a placeholder, not guidance | `inline-T1` |
| **T6-03** | **FR-SET-04** | **F3, F4** | Must | Link to `docs.meshy.ai`; **"Refresh API Spec"** vs bundled `llms.txt` | **Both absent, uncapped:** `docs.meshy.ai` **0**, `Refresh API Spec` **0**, `llms.txt` **0**. F1 ✓, F2 ✓ (`AboutPanel.tsx:26,29`; asserted `AboutPanel.test.tsx:40`) | G3,G4 | **Partial** | missing — F4 is a whole sub-feature | `inline-T1`; **test_plan §9.3 item 4** describes `TC-SET-04-03` as firing a fetch for code that does not exist → `doc-sync` |
| **T6-04** | **FR-SET-01** | **F6** | Must | Sidebar auto-collapses below **1280px** (RES-01) | **`1280` → 0 occurrences in `src/`.** `Sidebar.tsx:25-26,41` is manual `toggleSidebar` only — no width listener, no `ResizeObserver` | G4 | **Absent** | missing | `inline-T1` |
| **T6-05** | **FR-KEY-03** | **F8** | Must | Balance failure shows "—" **with tooltip "Unable to fetch balance"** | Dash ✓; **tooltip absent, and the test says so**: `CreditBalance.test.tsx:52-54` *"the tooltip mentioned in the test plan is not implemented"* — and the `it()` is **renamed** from `…shows_dash_and_tooltip_when_balance_query_fails` to `'shows a dash when the balance query fails'` | G4,G5 | **Partial** | missing | `inline-T1`. **Prime R11 case: the requirement was silently narrowed, not asserted wrong** |
| **T6-06** | **FR-KEY-01** | **F3, F5** (+F6, F8 minor) | Must | On validation success `set_api_key` is called; **401-specific** toast; "Delete Key"; `aria-label="Meshy API key"` | `ApiKeyManager.tsx:112-115` requires a **separate "Save to Keychain" click**; `ApiKeyManager.test.tsx:117-123` encodes it, so F3's automatic save is a deliberate deviation. `:37,41` fire **generic** toasts, not `API_ERROR_401`-specific → F5 partial. Label **"Remove Key"** ≠ "Delete Key" (F6). No `aria-label` on the input (`:83-93`); `<Label htmlFor>` at `:81` meets SEM-02 intent (F8 → Info) | G4,G5 | **Partial** | missing (F3, F5) | `inline-T1` for F5; F3/F6/F8 → `doc-sync`/judgement |
| **T6-07** | **FR-SET-02** | **F1, F2, F4, F5** | Must | Tasks = **Zap**; active `bg-accent/10 text-accent`; toggle at the **bottom**; collapsed icons with tooltips | `:19` uses **`ListTodo`** not Zap. Active state is `variant="secondary"` (`:61`), **not** the accent classes → F2 fails. Toggle at the **top** (`:36-51`) → F4 fails. F5 uses native `title` (`:43,:69`). **F3 ✓ `:66`; F6 ✓ a real `<nav>` at `:29` (implicit role — the 0 count for `role="navigation"` is *not* a gap); F7 ✓ `:67`; `aria-current="page"` `:68` exceeds spec** | G4 | **Partial** | missing (minor) | `inline-T1` for F2/F4; F1/F5 → `doc-sync` |

---

## D. FR-INF (47 criteria) — grouped verdicts, with depth stated

**Disclosure first, per R5:** the INF block was verified at the level of structural anchors (command
parity, migration registry, pragmas, keychain contract, CI files, build gates) rather than one
`expect()` per criterion. Rows marked *spot* carry less weight than §C's line-level evidence, and
TASK-0066 should deepen them.

| Feature | Criteria | Verdict | Basis / what was actually checked |
|---|---|---|---|
| FR-INF-01 Scaffold & build | 10 | **Complete** | `tsc --noEmit` 0, `biome` 163 files clean, `cargo fmt`/`clippy -D`/`test` green (charter §5), `bundle:check` 167.4 KB of 185 budget, 18 lazy chunks — all executed in this programme |
| FR-INF-02 IPC contract layer | 5 | **Partial** | Sole boundary ✓; `CommandName` 50 = registered 50, empty difference both ways ✓ (pass 1). But **T6-10** — five `constants.ts` exports duplicated as literals; `useAssets.ts:20` cites TDD §16.1 instead of importing the value |
| FR-INF-03 SQLite & migrations | 15 | **Complete** *(spot)* | `MIGRATIONS: &[(i64,&str)]` at `database.rs:12` with all **six** `include_str!` entries; `schema_version`; WAL + `foreign_keys=ON` on both open paths; `cache_size=-64000` and `synchronous=NORMAL` added per perf P-06/P-08 |
| FR-INF-05 File storage | 7 | **Complete** *(spot)* | `MAX_DOWNLOAD_BYTES = 2 GiB` (`client.rs:29`) with a `Content-Length` pre-check **and** a running total; streaming chunks; partial removed on every failure path (`api.rs:280,290,295`); 3-permit semaphore (`app_state.rs:41,133`); corrupt redownload cannot destroy a good file (`api.rs:2400`). Satisfies BPR-04 and BPR-07 |
| FR-INF-06 OS keychain | 5 | **Complete** *(spot)* | `useApiKey.ts:8,36` — *"returns a boolean, never the key"*, so SEC-02 holds structurally; single fixed `SERVICE_NAME`/`ACCOUNT_NAME`; four commands registered. Linux fallback → `NOT RUN` |
| FR-INF-08 CI/CD | 5 | **Partial** | `ci.yml`, `release.yml`, `audit.yml` all present ✓. But `audit.yml` is **weekly-cron with every job `continue-on-error`** (recorded in TASK-0041/-0045), so it gates nothing — the placement defect those tasks routed around is still in the file. The `docs-check` job exists only as an uncommitted local change |

**INF-04 and INF-07 were scored by pass 1** (FR-INF-07 Complete; FR-INF-04 Partial on F9 — since
re-opened as an ADR-0004 parity question and handed to TASK-0066).

## E. G5 evidence — the strongest case in the audit

`CreditBalance.test.tsx:52-55` does not merely fail to assert a requirement; it **removes the
requirement from the test's own name**:

```
// TC-KEY-03-06 — credit_balance__shows_dash_and_tooltip_when_balance_query_fails
// NOTE: The component renders a dash (—) on error but does not include a
// tooltip element — the tooltip mentioned in the test plan is not implemented.
it('shows a dash when the balance query fails', async () => {
```

`test_plan.md` specifies `credit_balance__shows_dash_and_tooltip_when_balance_query_fails`. The
shipped `it()` drops **`and_tooltip`**. So a name-match check finds **no** test for TC-KEY-03-06,
while a TC-id grep finds the comment and reports **covered** — both automated methods fail, and only
reading the block shows the requirement was quietly deleted rather than tested.

Likewise `ApiKeyManager.test.tsx:117-123` *requires* a second click on "Save to keychain" before
asserting `set_api_key`, so FR-KEY-01-F3's automatic save is contradicted by a passing test that
encodes the opposite flow.

| **T6-08** | **FR-SET-03** | **F5, F6** | Must | Every control has a `<Label>` **and** a `Tooltip` (FRM-01, FRM-06) | Labels ✓, but tooltips are native `title=` (10 repo-wide) and **`Tooltip` is imported once in all of `src/`** — the component requirement is systematically substituted in the settings panel | G4 | **Partial** | missing (a11y) | `inline-T1` or `doc-sync` to accept `title` |

---

## F. NOT RUN register (R5)

| Item | Reason |
|---|---|
| FR-INF-06 Linux keychain fallback | Windows host only |
| FR-SET-01-F8 z-index collision | `TopBar` and `StatusBar` both `z-30`; needs UI/UX §3.3 re-read to judge |
| FR-KEY-03-F7 zero-balance styling | `.text-warning` asserted against a mocked balance, not a live 0 |
| FR-INF-08 required-status-check parity with GREB §11.3 | `ci.yml` jobs not diffed against the GREB list this pass |
| FR-SET-04-F2 OS browser handoff | `openExternalUrl` present and unit-tested; real launch untested headless |
| ~30 INF sub-criteria marked *spot* | see §D disclosure — deliberate, not accidental |

## G. Quality observations

- **FR-SET-01's layout is exemplary** — `layout.tsx:16` matches LAY-01 verbatim and every child
  carries its specified height/shrink classes. Six of eight criteria correct, one acceptable
  deviation, one absence.
- **`Sidebar.tsx:29` uses a real `<nav>` plus `aria-current="page"`** — better than the spec's
  literal `role="navigation"`, and it nearly produced a false finding here (R15 again).
- **`useApiKey` never returns the key across IPC** — a structural security property, not a policy.
- `useCreditBalance.ts:15` and the `TopBar`/`CreditBalance` composition are clean; the 152 passing
  tests here include genuine retry and permission-state coverage.

## H. Summary

**Eleven findings; three `misleading`.** Two whole Absents — **T6-02** (no first-run guidance in the
TopBar) and **T6-04** (responsive auto-collapse never built) — and **T6-03** is a genuinely missing
sub-feature (Refresh API Spec) whose *test* is nonetheless described in `test_plan.md` §9.3.

The packet's real conclusion is architectural rather than cosmetic: the settings model runs on **two
sources of truth that are inverted** (T6-01) — a user-facing knob that does nothing, and a working
control the user cannot change. That is a design gap, not an implementation gap, and synthesis should
route it as **one owner decision** rather than several tickets.

**Density 11/103 = 0.107 findings-per-criterion — the lowest of any packet on THAT metric.** ⚠
**Withdrawn by the Wave-4 gate audit:** that column mixed metrics across reports. Counted as
**distinct failing criteria** (global dedupe), T6 = **24 of 103 = 0.233**, which is *not* the lowest —
T2 is (0.220–0.280, statistically tied). The substantive T6 conclusion stands: **11 narrow findings
spanning 24 criteria genuinely under-represents a packet compared with T1's 10 findings spanning 39**,
which is exactly why the ranking metric had to change. What does NOT stand is using 0.107 to claim T6
is the sparsest area of the app. This **contradicts my own pass-4 prediction**
that the never-remediated UI shell would be dense. The corrected explanation: `SET-01`/`SET-02` were
built against a very precise spec and came out largely right; the thin spots are where the FRD is
vague (settings model, API spec refresh). **So gaps track spec precision, not code age** — which also
better explains T5 (dense, and its criteria are terse one-liners) versus T3 (sparse, heavily
specified per-field tables).

→ Design change recorded: passes 6–7 weight by **spec precision**, not recency of remediation. This
is the third time the programme's ordering heuristic has been corrected by measurement rather than
argument, and it is the reason the sequential design was worth keeping.

| **T6-09** | **FR-SET-05** | F1, F2, F4, F5, F6 | Should | Save-preset per panel; name dialog; load dropdown by name; field population; per-form isolation | Extends **W5**. `usePromptPresets.ts` is correct and complete but has **zero production importers**; no panel renders any preset affordance. Only F3 (storage shape) is met | G3,G4 | **Declared-only** | missing | `inline-T1` |
| **T6-10** | **FR-INF-02** | constants single source | Must | `src/lib/constants.ts` holds the endpoint map and defaults (IEP 2.3) | Closes pass 1's §7.4 lead: `SIDEBAR_WIDTH_EXPANDED/COLLAPSED`, `DEFAULT_POLL_INTERVAL_MS`, `DEFAULT_STALE_TIME_MS`, `DEFAULT_GC_TIME_MS`, `SIDEBAR_TRANSITION` have **zero production references**, while `Sidebar.tsx:32` hardcodes `w-14`/`w-56` and `useCreditBalance.ts:15` hardcodes `60_000` — **values agree but are duplicated, not imported** | G1 | **Partial** | missing (drift risk) | `inline-T1` |
| **T6-11** | **FR-SET-01** | **F4, F7, F8** | Must | Main `overflow-hidden`; all scroll areas use `ScrollArea`; z-index scale per §3.3 | `layout.tsx:23` is `min-h-0 flex-1 **overflow-y-auto**` with the `overflow-hidden` on the wrapper `:21` — acceptable. F7 partial: `ScrollArea` used in `AssetGrid`/`TaskMonitor`, but the main region scrolls natively. F8: `TopBar` (`:9`) and `StatusBar` (`:20`) are **both `z-30`** — possible scale collision; §3.3 not re-read here | G4 | **Partial** | Info | verify §3.3 in TASK-0066 |

**Otherwise clean:** `layout.tsx:16` is `flex h-screen w-screen flex-col overflow-hidden` —
**exactly** FR-SET-01-F1; F2 `h-14 shrink-0` ✓; F3 `shrink-0` + `w-56`/`w-14` ✓; F5 StatusBar
`h-8 shrink-0` ✓; F6 is the only hard absence. **FR-SET-01 is the best-implemented feature in the
audit** — 6 of 8 correct, 1 deviation, 1 missing.
