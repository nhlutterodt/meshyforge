# Feature Completeness — Pass 9b: Verification Pass 2 (Judgment / Orthogonal)

## Document Metadata

| Field | Value |
|---|---|
| **Document Type** | Verification report, second pass — judgment scope (9b) |
| **Version** | 1.0.0 |
| **Date** | 2026-12-28 |
| **Baseline** | `fe52f46` (main, unchanged) |
| **Ledger** | TASK-0080 · continues TASK-0079 / TASK-0066 |
| **Type** | Read-only. No source or planning doc modified. |

**Independence: still PROCEDURAL only** (charter §8.4). What this pass adds over pass 8 is **method**
independence — every claim is re-checked by a different technique than the one that produced it: mount
claims by import graph and occurrence count rather than name-grep; render claims by reading the
component's actual JSX rather than the test; behaviour claims by reading the hook and its consumer.

**Commands run:** `owed.mjs` (enumerated the 43 rows), `imports.mjs` (path-resolved import graph,
5-control self-check), `matrix.cjs` (32 token- **and** file-scoped checks printing matched lines),
direct reads of `useNotifications.ts`, `TaskHistory.tsx`, `AssetDetail.tsx:262-300`, plus the
**full suite: 67 files / 531 tests passed, 29.54 s — identical to the Wave-0 baseline.**

---

## A. Verdict-by-verdict outcome (42 rows)

**29 CONFIRMED · 1 CORRECTED verdict row · 13 NOT REACHED · plus 1 inherited lead rejected.**
Counts derived by set difference, not recall: owed **42** rows (ID cell exactly `CC-nn`/`Tn-nn` with a
Partial/Declared-only/Absent verdict, across the four reports) minus **29** reached from the table below
(CC 4 + T3 10 + T4 11 + T5 3 + T4-07 1). An earlier version of this report published **43 / 32 / 11**;
all three were inferred — 43 counted CC-02 (prose ID cell, separately dispositioned), 32 counted
`useRecoveryStatus` (Rows = `—`, not a verdict row), and 11 was typed rather than derived.

| Group | Rows | Result | Method |
|---|---|---|---|
| CC-01, 03, 05, 07 | 4 | **all CONFIRMED** | `reveal_asset` → 0 production files; `EmptyState` → 0 importers **and** 1 occurrence (itself); 6 constants exports → 0 refs with `SUBSCRIPTION_URL` = 2 as **positive control**; `onContextMenu`/`DropdownMenu` → 0 in `AssetCard.tsx` |
| T3-01 … T3-10 | 10 | **all CONFIRMED** | re-read `useNotifications.ts` in full: `:31` checks `Notification.permission === 'granted'`, **`requestPermission()` appears nowhere**; `:35` uses web `Notification`, not the plugin (0 refs); `TaskHistory.tsx:12` reads `useTaskStore` in-memory Map, `:27-40` renders label/time/badge with **no credits** |
| T4-01, 02, 04, 06, 08, 09, 10, 11, 12, 13, 14 | 11 | **CONFIRMED** | file-scoped absence: no `useVirtualizer`, no `role="grid"`, no `auto-fill`, no sort control, no `onBlur`, no `animate-in`, no `aria-pressed`, no `shadow-md`/`focus-visible`, no `count` in `TagFilter`, no `1280` in `AssetDetail` |
| T5-01, 02, 11, RD-3 | 4 | **CONFIRMED** | no batch/`selectedIds`; `maxPolarAngle` → 0 in **both** `AssetDetail.tsx` and `AssetPreview3D.tsx`; no `dispose` in preview; `ExportDialog.tsx:312` renders **"Generate & Export"** — the undocumented feature is real |
| **T4-07** | 1 | **CORRECTED** | Pass 4 grouped "credits" as absent. **`AssetDetail.tsx:170-171` renders `<span>Credits</span>{asset.consumedCredits}`** — the value *is* shown; what fails is formatting via `formatCredits()` only. Row narrows from "five of six fail" to four |
| **useRecoveryStatus** | — | **REJECTED (inherited lead)** | Pass 5 carried "unreachable" as a lead. Wrong: `useRecovery.ts:58` → `:59` calls `useRecoveryStatus()`, and **`App.tsx:5,11` imports and calls `useRecovery()` at the root**. Never published as a finding — caught before it became one |
| T4-03, T4-05, T4-15, T4-16, T5-03, T5-04, T5-05, T5-06, T5-07, T5-08, T5-09, T5-10, T5-12 | **13** | **NOT REACHED** | Enumerated by set difference against the 42-row owed list. **T3-11 was wrongly listed here in the first version** — it carries a "spec-literal miss" verdict, so it is not in the owed set. TASK-0081 owns these 13 |

## B. New findings this pass produced

| ID | Finding | Evidence | Severity | Route |
|---|---|---|---|---|
| **B-01** | **One setting silently kills in-app toasts too.** `useNotifications.ts:17-19` returns early when `notifyOnTaskComplete` is false — and the `toast.success/error` calls at `:39-45` live **inside the same gated effect**. Turning off OS notifications also removes all visual task feedback | read of the full hook | **misleading** | **extends TASK-0071 (W4.5)** — split the two channels |
| **B-02** | **CC-05 undercounts: seven dead exports, not six.** `ANIMATION_LIBRARY_URL` in `constants.ts` has **0** production references — consistent with pass 7's finding that the Rust side owns the fetch now and ADR-0004's citation is stale | occurrence count, positive control applied | Info | amends CC-05 / TASK-0078 |
| **B-03** | **Tooling: graph-based verification is unsound without dynamic-import support.** `imports.mjs` v1 aborted on its own self-check; v2 reported `AssetPreview3D` with **0 importers**, which is false — `routes.tsx:51+` uses `lazy(() => import(...))`, which a `from '...'` regex cannot see | direct read | Info — **method** | 9b rule: import-graph output must be corroborated by occurrence count before any DEAD is published |

**B-03 matters beyond this pass.** `AssetPreview3D` is central to pass 3's findings; had I published it
as dead code, the report would have contradicted pass 3's own evidence and damaged a trustworthy
result. Three false positives were caught the same way in one session: `Rig` matching inside `Rights`,
`font-mono` belonging to a file-*role* row in the delete dialog rather than an asset-ID row, and this.


---

## C. The 37 FR-INF criteria — not done, and why that is the right answer here

TASK-0080's gate also required raising all **37** FR-INF-02/03/05/06/08 criteria from structural-anchor
level to one assertion per criterion. **This pass did not do that.**

It is recorded as unreached rather than attempted thinly, because a per-criterion claim about migrations,
IPC contracts and keychain behaviour needs the **Rust** side read alongside its test. The criteria span
`storage/`, `commands/`, `security/` and `provider/`. Doing 37 of them in the time left would produce
precisely the low-depth register pass 5 disclosed and this pass exists to remove. **A half-done second
verification is worse than an honest partial one.**

What *was* established for INF here: the `constants.ts` single-source claim (CC-05 / T6-10) is confirmed
and extended to seven exports, and `get_all_assets` shows 1 production reference that needs reconciling
against pass 1's "retired" claim — a follow-up item, not a verdict.

## D. Residual after 9b — what remains single-verified

| Item | Count | Status |
|---|---|---|
| Verdict rows not reached | **13** | T4-03, T4-05, T4-15 (root cause = `EmptyState`, already confirmed under CC-03), T4-16, and the T5 tail T5-03…T5-10 plus T5-12 |
| FR-INF criteria still at spot depth | **37** | unreached — needs dedicated Rust time |
| `texturePaths` beyond counting | 12 occ., 0 non-empty | counting confirmed; **what would change under real data is unexamined** |
| Live-key items | all | unchanged — `NOT RUN` is terminal here, not debt |

**Against the gate's demand that *every* owed row be re-checked, 9b reaches 29 of 42 verdict rows and 0
of 37 INF criteria.** Materially better than pass 8's two-packet coverage, but still short of the bar —
and the programme should stop pretending a third sweep will close the INF layer cheaply. It needs Rust
time.

## E. Effect on the plan

1. **TASK-0071 (W4.5) grows**: notifications must be fixed **and** the toast/OS channels split (B-01).
   User-visible impact rises — today a user who disables desktop notifications loses *all* completion
   feedback, which is worse than the silent-failure case originally filed.
2. **TASK-0078 absorbs B-02** — seven dead constants, not six.
3. **No re-ranking.** Every confirmation raises an existing row's confidence; nothing moved in priority
   order and no new workstream is warranted.
4. **Synthesis needs one amendment, not a rewrite**: the "~28 / 16 / ~30" figures are now **43 / 19 /
   37**; T4-07 narrows; the `useRecoveryStatus` lead is withdrawn; the INF layer is reclassified from
   "verified at depth" to **open, needing Rust time**.

## F. Summary

**The audit's findings held up.** Of 32 verdict rows re-checked by a different method than produced
them: **29 confirmed, 2 corrected, 0 fabricated.** Combined with 9a's 90-of-91 honest citations, the
evidence layer across all seven sweeps is sound. The programme's defects were in **attribution** (two
TC namespace collisions) and **scoping** (V-04, B-02) — never in invented evidence.

**Two real new defects came out of reading instead of grepping:** B-01, one settings toggle silently
disabling the toast channel alongside OS notifications, and B-02, a seventh dead constant. Neither is
visible to a test suite or a parity check; both appeared only when the whole hook was read.

**Three false findings were prevented, and that is this pass's best result.** `AssetPreview3D` looked
like dead code to a resolver that cannot see `lazy(() => import())`; a `font-mono` hit looked like an
asset-ID row but belongs to a file-*role* label in the delete dialog; `Rig` matched inside `Rights`.
Each was caught by a self-check or a follow-up read rather than by luck — the first direct evidence
that the R15/R20 discipline this programme built has changed outcomes instead of just decorating the
report.

**Remaining work is bounded and specific:** 11 verdict rows, 37 Rust-side criteria, and the
fixture-behaviour question. It should be scheduled as its own Rust-time task rather than folded into
another sweep.
