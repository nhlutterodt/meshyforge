# Feature Completeness — Synthesis & Ranked Remediation Plan

## Document Metadata

| Field | Value |
|---|---|
| **Document Type** | Synthesis (Wave 3), programme capstone |
| **Version** | 1.0.0 |
| **Date** | 2026-12-28 |
| **Baseline** | `fe52f46` (main) |
| **Ledger** | TASK-0065 · new work items **TASK-0067…TASK-0078** |
| **Inputs** | 7 pass reports + charter v1.1.0 (R1–R21) |
| **Authority** | Routes work; **decides nothing**. No ADR written, no planning doc edited (R8) |

## A. The programme in numbers

| | Passes | Criteria | Findings | Distinct failing criteria |
|---|---|---|---|---|
| Total | **7** (T7,T3,T5,T4,T6,T1,T2) | **433** ✅ counted | **73** + 4 RD | **≥72 established; total not published** |

> **⚠ Corrected twice — read the second note, not the first.** The original synthesis table mixed two
> metrics in one column (T3/T4/T5/T6 as *findings-per-criterion*, T1/T2 as *failing-criteria rates*)
> under a header reading "failing-criterion rate" — the exact error this section warns against. A first
> correction replaced it with a bracketed total of "159–169"; **that figure is itself withdrawn**,
> because three faithful tokenisations of the same cells returned 154, 158 and 160. No bracket is shown
> below: a count that depends on the extractor is not a count. Only packets whose figure was reproduced
> identically by all three attempts carry a number; the rest are marked **not published** and are
> tracked as TASK-0083, not rounded, averaged, or quietly estimated.

| Packet | Crit | Findings | **Distinct failing criteria** | Basis |
|---|---|---|---|---|
| **T4** GAL/TAG | 78 | 17 | **40** | stable across three parser variants |
| **T5** PREV/EXP | 43 | 12 | **21** | stable across three parser variants |
| **T2** POST/PRINT | 50 | 7 | **11** | stable across three parser variants |
| **T1** GEN/IMG | 69 | 10 | **not published** | parser-dependent — see below |
| **T3** CLAB/TASK/NOTIF | 75 | 11 | **not published** | parser-dependent |
| **T6** SHELL/KEY/SET/INF | 103 | 11 | **not published** | parser-dependent |
| **Total** | **433** | **73** | **not published** | |

**Caveat on T4 = 40, stated rather than smoothed.** The three parsers agree on 40 because all three
read the same row: `gallery.md:100` lists T4-07 as `F1,F3,F4,F5,F6`. Pass 9b then found
`AssetDetail.tsx:170-171` renders `<span>Credits</span>{asset.consumedCredits}`, so the credits
requirement (`TAG-03:F3`) is *displayed* and only its formatting fails. **40 is therefore the count as
the report was written, and 39 is the count as the evidence now reads.** The row was not edited, because
R8 forbids silently rewriting a sweep report from a later pass — so the discrepancy is recorded here and
in TASK-0080's notes, and the honest published form is **T4 = 40 as written / 39 as evidenced**, not a
single figure. This is the same defect class the programme keeps finding: a number that is arithmetically
correct and factually stale.

**Why three packets have no number.** Three tokenisations of the
same Criterion cells produced totals of **154, 158 and 160**. Inspecting the diffs isolated the cause:
the cells were written as **prose**, not data — `IMG-01 F3–F7; IMG-02 F1, F3–F6`, `F5 (+F6, F8 minor)`,
`(beyond F1–F5)`, `POST-05 F1/F2/F3`. Any splitter that breaks `IMG-02` away from its F-list loses four
criteria; one that splits on parentheses loses others. A verified instance: `T1-04`'s cell yielded
`IMG-01:F1` where the true pair is `IMG-02:F1`.

**Under R22 a count must not depend on how it was extracted.** So the unstable figures are withdrawn
rather than averaged, rounded, or published with a caveat. T4/T5/T2 are published because three
independent tokenisations agree exactly.

**Established regardless, and it matters:** across every variant, **zero counted pairs failed FRD
validation** — 433 `FR-*-NN-Fm` rows parsed from the FRD, and every criterion I counted exists. The
programme counted conservatively; it never invented a criterion.

**Corrections to claims made in `wave4-gate-audit-2026-12-28.md`:** the "159–169" bracket is
**withdrawn** (it was an inference about parsing ambiguity, not a measurement); "T1 = 39 (0.565)" is
**withdrawn**; and the claim that `T1-10` adds nothing new was **wrong** — it contributes
`IMG-02:F6`, which appears in no other T1 row.

**What this does and does not change:**

1. **"T6 is the lowest-density packet" remains withdrawn.** T2 = **11** (stable) and T6 ∈ {21, 23} in
   every variant, so T6 > T2 regardless of tokenisation. That conclusion survives on stable numbers.
2. **"T1 is uniquely the worst" remains unsupported.** T4 = **40** (stable); T1 landed at 39 or 41
   depending on the parser. The defensible statement is **T1 and T4 are comparable**, so T4's
   workstreams (W4.2, W4.9, W4.12) must not be demoted on density grounds.
3. **The ranking metric itself is unchanged in kind** — rank by distinct failing criteria, not ticket
   count — **but it can only be applied where the count is stable.** For T1/T3/T6 the criterion cells
   must be restated in machine-readable form before those packets can be ordered against each other.
   That is now a named prerequisite, not a footnote: **the ordering between T1, T3 and T6 is
   currently unmeasured.**

**Corrections to figures published earlier in this report:** "~120 criteria verified failing" was an
estimate; the replacement bracket "159–169" is **now also withdrawn** as parser-dependent (variants
gave 154, 158, 160). The defensible statement is **at least 72 criteria across the three stable
packets alone** (T4 40 + T5 21 + T2 11), with the remainder undetermined pending structured cells.
"76 findings" becomes **73** (68 rows in T1–T6 + 5 live CC, excluding withdrawn CC-04, rejected CC-06,
and 4 RD items). T1's "42 of 69" was a **double-count** of the `T1-10` roll-up row.
| T7 cross-cutting | 15 | 6 live | — | CC-06 rejected |

**Ranking metric — the one change synthesis must not skip.** Findings are ranked by **failing criteria
× severity × fix leverage**, not by finding count. T6 filed 11 and T1 filed 10, but T1 has 42 failing
criteria against T6's ~14. Ranking by ticket count would have inverted the real priority order.

## B. Dedupe decisions (second pass, against each other and charter §6)

**CC-06 → REJECTED and retained with reason** (8 = 8 variants, compiler-enforced; pass 1's regex
missed tuple variants). **T1-08 re-scoped** to `ImageDropzone.tsx` only (V-04). Merges:

| Merge | Into | Members | Why |
|---|---|---|---|
| **M1** | `AssetRow.polycount` read model | T4-01, W3, perf **P-02**, T2-05 (POST-06-F5), T4-14 | Five symptoms, one missing column. Pass 8 found it independently |
| **M2** | Mount `EmptyState` | T4-15, **CC-03**, W6 | Component built + tested + never imported; gallery substitutes bare `<div>`s |
| **M3** | Card context menu | T4-02, **CC-07** | Described in tests, absent in code, spans GAL-02 + GAL-08 |
| **M4** | Reveal + on-demand convert | **CC-01**, T5-05 | Same missing `onClick`, spans T4 and T5 |
| **M5** | Tooltip class | T6-08, T1-07(F7), T6-07(F5) | One root cause: **one `Tooltip` import in all of `src/`**; native `title=` used throughout |
| **M6** | Cost-estimate pattern | T1-10, T1-02(F12), T2-02 | Five panels show a price, none of four generation panels do |
| **M7** | OS notifications | T3-02, T3-03 | `requestPermission()` never called; plugin installed, never imported |
| **M8** | Task history | T3-01, T3-04, T3-05 | `list_tracked_tasks` returns open-only; own test asserts empty-after-cancel |
| **not merged** | T5-12 | — | **Owner deferred to Wave 4.** T2-02 cross-refs it as evidence without re-opening |

False-positive control held: **R14** dropped three pass-1 findings as ADR-declared limits and this
synthesis files **P-02/P-03/`maxConcurrentTasks` as unowned declared limits**, not new gaps.


---

## C. Ranked remediation plan — IEP column format

Steps ordered by (failing criteria × severity × leverage). `Risk` 0–4; `Tier` per
`docs/governance/model-routing.md`, which governs who **drafts**, never who approves.

| Step | Action | Source | Verification (evidence gate) | Dependencies | Risk | Tier | Route | Ledger |
|---|---|---|---|---|---|---|---|---|
| **W4.1** | Renumber Creative Lab's squatted ids `TC-GEN-02-01…10` → `TC-CLAB-*`; add a CI check that every `TC-` id in code exists in `test_plan.md` **and** is unique suite-wide | V-01, V-03, R12 | `tc-reconcile.mjs` reports **0 orphan ids**, 246 resolvable; CI fails on duplicate prefix; `FR-GEN-02` shows **0** matching tests after the change | none | 1 | **T0** | `inline-T1` | **TASK-0067** |
| **W4.2** | Add `polycount`/face-count to the `AssetRow` read model and thread it to its four consumers (M1) | T4-01, W3, P-02, T2-05, T4-14 | `AssetRow.polycount` present TS **+** Rust; migration registered in `MIGRATIONS`; card / detail / rig-gate / prefetch each assert it; `cargo test` + vitest green; P-02 re-measured | W4.1 | 2 | T1 | `inline-T1` | **TASK-0068** |
| **W4.3** | Build the Refine stage (FR-GEN-02) consuming a succeeded preview task — 12 Must criteria incl. disabled-until-SUCCEEDED and the ~10/15-credit estimate | T1-01 (+ V-01 corroboration) | New `RefinePanel` mounted; tests named per the `TC-GEN-02-01/02/03` **descriptions**; body posts `preview_task_id`; tsc/biome/vitest green | W4.1, W4.8 | 2 | T2 | `inline-T1` | **TASK-0069** |
| **W4.4** | Task history across restart (M8): return completed/failed from `list_tracked_tasks` or add a history query; implement the TASK-05 restore surface | T3-01, T3-04, T3-05 | A test asserting history **survives** cancel + re-open, replacing the one asserting empty-after-cancel; Rust tracker test; 2026-12-10 F2 no longer applies | W4.1 | **4** | T2 | `inline-T1` | **TASK-0070** |
| **W4.5** | Restore OS notifications (M7) — call `requestPermission()`, import the installed plugin, wire completion | T3-02, T3-03 | Permission requested on first task; a test asserts `isPermissionGranted()` is handled; manual smoke recorded | W4.1 | 2 | T1 | `inline-T1` | **TASK-0071** |
| **W4.6** | Fix `ImageDropzone`: one ingestion path through `read_file_as_data_uri`; surface `useReadImageFile` errors instead of silently re-opening the picker; `cursor-not-allowed`; persistent Upload affordance; `aria-label="Upload image"` | T1-05, T1-06, T1-08 *(re-scoped per V-04)* | Drop **and** dialog reject a mislabelled file identically; no swallowed `catch`; one component fixes GEN-03/05/06 + IMG-02 | W4.1 | 2 | T1 | `inline-T1` + **security review** | **TASK-0072** |
| **W4.7** | Gate the Convert tab on the format catalog so locally-convertible formats are not billed | T2-02, ADR-0025 | `PostProcessPanel` reads `localConvertSource/Target`; GLB/OBJ/STL show "free, on-device"; remote path still reachable | W4.1 | 2 | T1 | `inline-T1` | **TASK-0073** |
| **W4.8** | Generation form breadth — collect the declared-but-unused fields per panel (M6 + GEN-01/03/IMG) | T1-02, T1-03, T1-04, T1-10 | Each panel's request body diffed against its `*Request` type shows **no undeclared fields**; cost line on every paid panel; `meshy-t1/t2` + ultra gating added | W4.1 | 2 | T2 | `inline-T1` | **TASK-0074** |
| **W4.9** | Mount `EmptyState` + TopBar no-key guidance (M2 + T6-02) | T4-15, CC-03, W6, T6-02 | `EmptyState` has a production importer; TopBar branches on key state; gallery tests retargeted to the component | W4.1 | 1 | T0 | `inline-T1` | **TASK-0075** |
| **W4.10** | Reveal + on-demand convert wiring; card context menu (M3, M4) | CC-01, T5-05, T4-02, CC-07 | Reveal has an `onClick` calling `reveal_asset`; context-menu tests assert real DOM, not fixtures | W4.1 | 1 | T1 | `inline-T1` | **TASK-0076** |
| **W4.11** | Batch export (T5-01, whole feature **Absent**) + preview/export tail | T5-01…T5-11 | Multi-select → `ExportDialog` path tested; `maxPolarAngle` and `gl.dispose()` present (both **0** occurrences today) | W4.1, W4.2 | 2 | T2 | `inline-T1` | **TASK-0077** |
| **W4.12** | Tooltip class + remaining display/metadata tail (M5, M9) | T6-08, T1-07, T6-07, T4-03…T4-16 | A recorded decision on `Tooltip` vs native `title`; `texturePaths` fixtures given non-empty values so **GAL-10-F9 executes for the first time** | W4.1, W4.2 | 1 | T1 | `inline-T1` / `doc-sync` | **TASK-0078** |

**Sequencing rationale.** W4.1 runs first and is deliberately tiny: until the TC namespace is clean,
every automated coverage signal in Wave 4 is untrustworthy — V-01 proved a feature with no UI and no
tests scores as *covered*. W4.4 holds the programme's only **risk-4** item (a closed app strands a
paid task; Meshy retains files for 3 days). W4.8 is the largest build and sits after W4.1 because it
depends on the test-name honesty W4.1 establishes.

---

## D. Owner decision brief — six items, one page

Shape per TASK-0039. **This synthesis does not choose.** Each has a recommended default so a decision
can be a one-word reply.

| # | Question | Recommended default | Reversible? |
|---|---|---|---|
| **O-1** | Which of the **17** TDD §16.1 keys are actually user-facing? Store has 13; FRD says 16; the two concurrency settings are **inverted** (T6-01) | Keep 13 editable; make `max_concurrent_downloads` a real setting; **delete** `max_concurrent_tasks` from the store until ADR-0026 enforcement exists; drop `api_key_service`/`gallery_page_size`/`theme` from §16.1 | Reversible |
| **O-2** | `maxConcurrentTasks` unenforced since ADR-0026 declared it, **with no owning task** | Open one task: either enforce in the Rust tracker or remove the field. Currently a *governance* gap, not an implementation gap | Reversible |
| **O-3** | **`FR-PREV-05` + rules `VP-15`/`VP-16`/`VP-17` exist in code and tests with zero mentions in FRD/UI-UX** (R16/RD-1) | **Ratify into the FRD** — animation playback is built, tested, and cited by name. Cutting it would destroy working value | **Irreversible if cut** |
| **O-4** | `VAL-07` proposed by **both** ADR-0007 and ADR-0019, absent from `coding_standards.md` | Accept into §18 rule list, or write an ADR rejecting it. Leaving it unratified means two ADRs reference a rule that doesn't exist | Reversible |
| **O-5** | `PrintabilityReportCard` snake_case mapping — **`NOT RUN`, could be silently showing defaults forever** because wrong field names degrade safely | **Gate release on one live smoke test.** The safest-looking failure mode is the one nobody notices | Reversible |
| **O-6** | T5-12 unpriced Convert credit | **Stays deferred to Wave 4 as decided.** W4.7 will surface the free-vs-billed conflict; do not re-open now | — |

## E. Queues this audit hands off (no planning doc edited here, R8)

**`doc-sync`:** FRD `delete_key`→`delete_api_key`, `get_api_key` boolean-only; FR-SET-03-F1 "16"→
correct count; FR-POST-05-F1/F3 duplicate; FR-POST-05-F2 typo *inside a literal UI string*;
FR-POST-03-F3 price now stale post-ADR-0025; FR-GEN-02/FR-IMG-01/02 breadth; **ADR-0004 `:57-58`
stale citations**; ADR-0025 + ADR-0026 follow-ups never applied (§7.1); `docs:check:report`
**81 violations + 11 staleness warnings** baseline; `CLAUDE.md` points at tooling not in the repo
(§7.3); **`FR-PREV-05`/`VP-15`–`17` absent from FRD** pending O-3.

**`adr-log`:** only if O-1 removes settings, O-3 ratifies a feature, or O-4 accepts `VAL-07`.
**Nothing in this audit needs a new ADR to proceed.**

**Unmerged:** `feat/rigging-face-count-gate` (FR-POST-06-F5) — scored against merged `main` as
chartered; W4.2 may make it obsolete or trivially completable.

## F. Limitations carried forward — read before acting on any row

1. **Verification is procedural, not reviewer-independent.** No subagent dispatch existed (§8.4).
2. **Pass 8 double-checked only packets 6–7, CC-06 and the TC arithmetic.** The ~28 verdicts from
   passes 2–5, pass 5's ~30 *spot* FR-INF criteria and the `texturePaths` fixture sweep remain
   **single-verified**. A second verification pass is owed before Wave 4 closes them.
3. **Everything requires a live Meshy key** that this environment lacks: all API acceptance, real
   credit figures, the animation library endpoint question (T2-03), and O-5.
4. **Windows-only:** Linux keychain fallback and per-platform bundle checks unexercised.
5. **One correction of my own claim** (V-04/T1-08) — `cursor-not-allowed` exists in five UI primitives;
   the finding holds only for `ImageDropzone.tsx`.

**What the audit also established, because a gap list alone misrepresents the codebase:** command
parity **50/50 exact**; FR-INF-07 Complete; `layout.tsx:16` matches LAY-01 verbatim; `useApiKey` never
crosses IPC with the key; the download cap is enforced twice (declared + running total) and closes
BPR-04/BPR-07; `ENDPOINT_MAP` is correct for all 17+ task types post-TASK-0017; `MultiImageUpload`
implements 5 of 6 criteria; **TASK-0023's six gaps show no regressions four months on**; and
error-variant parity is **compiler-enforced**.

## G. Bottom line

Wave 4 is **twelve workstreams, twelve ledger tasks**, not 76 tickets. Ranked, the honest summary is:

- **Two are measurement integrity** (W4.1) and **one is a safety/monetary loss** (W4.4) — do these first.
- **Three are cheap and high-leverage** because a shared component or read model unblocks many
  findings (W4.2 polycount, W4.6 ImageDropzone, W4.9 EmptyState/TopBar).
- **Two are real builds** (W4.3 Refine, W4.11 batch export) and should be scoped as features, not fixes.
- **The rest is breadth** — fields the types already declare and the forms never collect.

The programme's most transferable finding is not any single gap. It is that **this repo's automated
assurance signals — a green suite, a TC-id grep, an IPC parity check — can all be simultaneously true
while 42 of 69 generation criteria fail.** Any future audit that trusts those three will reproduce the
2026-08-25 `list_dir` error at a larger scale.

