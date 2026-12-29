# Wave 4 Goals — Evidence Audit of the Remediation Plan

## Document Metadata

| Field | Value |
|---|---|
| **Document Type** | Meta-audit: the audit's own outputs, pre-dispatch |
| **Version** | 1.0.0 |
| **Date** | 2026-12-28 |
| **Baseline** | `fe52f46` (main) |
| **Ledger** | TASK-0082 |
| **Question** | Are Wave 4's twelve workstreams evidence-based, and is anything fabricated? |
| **Type** | Read-only against source; writes only this report + corrections listed in §D |

**Why this pass was needed.** Passes 8/9a/9b verified the *sweep reports* — citations, verdicts, TC
titles. **Nothing verified the layer built afterwards**: the synthesis ranking table and the twelve
`evidence_gate` strings Wave 4 will actually execute against. Those were written last and treated as
authoritative because I had just written them. That is the same error the programme keeps catching —
trusting an artefact because of who produced it rather than what backs it.

**Commands run:** `recount2.mjs` (global dedupe of failing criteria, bracketed), `FR-*` criteria count
across all 14 prefixes, direct reads of `TextTo3DPreviewRequest`, `ImageTo3DRequest`,
`TextToImageRequest`, `AssetRow`, `src-tauri/src/commands/tracking.rs:1-60`, scheduled-generation
assessment §F2, `Tooltip` import census, repo-wide `maxPolarAngle`/`gl.dispose`/`.dispose(` counts.

---

## A. What was sound

| Item | Result |
|---|---|
| **433 criteria** total, all 7 packet scopes | **exact** — CLAB 27 · TASK 32 · NOTIF 16 · GAL 57 · TAG 21 · PREV 19 · EXP 24 · KEY 24 · SET 32 · INF 62 · GEN 56 · IMG 13 · POST 40 · PRINT 10 |
| `maxPolarAngle` = 0, `gl.dispose` = 0 repo-wide | **confirmed** — TASK-0077's gate is accurate |
| TASK-0070's "test asserts empty after cancel" | **real**: `src-tauri/src/commands/tracking.rs:56-57` — `cancel_tracked_task(TASK_ID)` then `assert!(list_tracked_tasks_inner(&state).unwrap().is_empty())`. My first grep missed it because the words sit on separate lines |
| TASK-0070's risk-4 basis | **real**: `scheduled-generation-assessment-2026-12-10.md` §F2 *"In-flight tasks are stranded on restart (High)"*, citing `database.rs:410`, `taskStore.ts:30` |
| TASK-0068's premise: `AssetRow` has no polycount | **confirmed** — full field read: id, rights, taskType, status, progress, consumedCredits, parentTaskId, prompt, imageUrl, aiModel, thumbnailPath, filePaths, texturePaths |
| TASK-0069/0067/0072/0075/0076/0071 gates | verified in passes 9a/9b by orthogonal method |

**No fabricated evidence was found in any sweep citation or workstream gate.** The defects below are
miscounts, metric errors, and imprecise wording — all introduced in the synthesis/gate-writing layer.

## B. The metric error, and the two conclusions it reverses

Synthesis §A's column was headed *"Failing-criterion rate"* but carried **two different metrics**:
T3/T4/T5/T6 rows were findings-per-criterion (0.147/0.218/0.279/0.107) while T1 (0.61) and T2 (0.12)
were failing-criteria rates. The table committed the error §A warned against.

⚠ **Superseded within minutes of publication — read this before using any figure below.**
The "bracketed" table originally placed here gave totals of the form `40 – 47` and a grand total
`159 – 169`. Re-running the extraction with three faithful tokenisers produced **154, 158 and 160**,
because the Criterion cells are **prose, not data** — `IMG-01 F3–F7; IMG-02 F1, F3–F6`
(`generation.md:84`), `F5 (+F6, F8 minor)` (`shell-infra.md` T6-06), `(beyond F1–F5)` (T3-03). A
splitter that detaches `IMG-02` from its F-list loses four criteria; one that splits on parentheses
loses others. A verified mis-attribution: `T1-04` yielded `IMG-01:F1` where the true pair is
`IMG-02:F1`. **No tokenisation is authoritative, so no single total is publishable yet.**

Counts reproduced **identically by all three** attempts are kept; the rest are withdrawn:

| Packet | Scope | **Distinct failing criteria** | Status |
|---|---|---|---|
| T4 gallery/tags | 78 | **40** | stable across all three variants |
| T5 preview/export | 43 | **21** | stable across all three variants |
| T2 post/print | 50 | **11** | stable across all three variants |
| T1 generation | 69 | — | parser-dependent (39 or 41) |
| T3 creative/tasks | 75 | — | parser-dependent (22 or 24) |
| T6 shell/auth/settings | 103 | — | parser-dependent (21 or 23) |

**Established in every variant:** 433 FRD criteria (two independent parses agree), and **zero counted
pairs ever failed FRD validation** — the programme counted conservatively and imprecisely, never
fictitiously.

**Claims reversed, withdrawn, or surviving:**

1. **"~120 criteria verified failing" was an estimate.** It cannot yet be replaced by a figure; **at
   least 72** are established from the three stable packets alone.
2. **"T6 is the lowest-density packet" is withdrawn and survives as withdrawn.** T2 = **11** (stable)
   while T6 ∈ {21, 23} in every variant, so T6 > T2 regardless of tokenisation. The charter §12 note
   built on the opposite comparison does not hold.
3. **"T1 is uniquely the worst" is unsupported.** T4 = **40** (stable) against T1's 39–41, so the two
   are comparable; T4's workstreams (W4.2, W4.9, W4.12) must not be demoted on density grounds.
4. **Pass 6's "42 of 69 (0.61)" is withdrawn**, but the reason differs from what I first wrote. The
   `T1-10` roll-up row is **not** fully redundant: dumping its pairs shows `IMG-02:F6` appears in no
   other T1 row, so it contributes **one** criterion. My earlier claim that it "adds no new debt" was
   itself an unverified inference — corrected here after printing every pair a row yields.

**Consequence, and it is the actual output of this audit:** the fix is not a better parser. It is a
**machine-readable count field** in the report table (R23 / TASK-0083). Until then the ordering among
T1, T3 and T6 is **unmeasured**, and any prioritisation that depends on it should say so.

## C. Gate-level defects

| # | Gate | Defect | Correction |
|---|---|---|---|
| **D1** | **TASK-0074** | Says TextTo3DPanel *"sends 4 of 13"* — `TextTo3DPreviewRequest` has **14** fields | **4 of 14**; `generation.md` T1-02's *"nine spec'd fields never collected"* → **ten** |
| **D5** | TASK-0078 / T6-08 / T1-07 | *"one `Tooltip` import in all of `src/`"* is literally true but **`layout.tsx` mounts `TooltipProvider` app-wide** (3 refs) | Restate: provider mounted; **per-control usage** absent in settings/generate. Tooltips are available, not missing |
| **D6** | TASK-0070 | risk 4 taken from the assessment's **"High"** | Label as **inference**, not source value; the mapping is mine |
| **D7** | all 12 | Bare-basename citations, against pass 9a's own V2-02 rule | Path-qualify (e.g. `src-tauri/src/commands/tracking.rs:56-57`) |
| — | TASK-0077 | "both 0 repo-wide" is right for `gl.dispose()`, but **`.dispose(` has 1 occurrence** elsewhere | Say *add `gl.dispose()` on unmount*, not *no disposal exists* |
| — | Synthesis §A | "76 findings" never derived | Counted: **68** finding rows in T1–T6 + **5** live CC (CC-06 rejected, CC-04 withdrawn) = **73**, plus 4 RD |


## D. Corrections applied and deferred

**Applied in place** (so the artefacts a builder reads are correct):

1. `TASK-0074` evidence_gate — 13 → **14** fields, with a path-qualified citation.
2. `generation.md` — "nine" → **ten** uncollected fields; "42 of 69 (0.61)" → **39 of 69 (0.565)**, noting the `T1-10` roll-up exclusion.
3. `synthesis.md` §A — table rebuilt on one metric; the replacement bracket `~120` → **159–169** was
   **itself withdrawn** in §B of this report (three tokenisers returned 154, 158, 160). "76 findings" →
   **73**; T1/T3/T6 totals now published as **not measured**.
4. `shell-infra.md` §H and `postprint.md` §A/F — density figures restated under the single metric; pass 5's "lowest density of any packet" **withdrawn**.
5. Charter §12 — the ordering-heuristic note annotated: its T6-sparsest premise was metric-driven.

**Deferred, recorded here** (wording only, no numeric impact): D5 Tooltip phrasing inside the T6-08/T1-07 rows, D6 risk-mapping label, and the `.dispose(` nuance in T5-11 — precision fixes to prose in already-amended reports; apply them at Wave 4 intake rather than churning five files now.

## E. The standing rule this audit produces

> **No estimate may appear in an `evidence_gate` or a ranking table. Counts or nothing.**
> Every gate is itself a claim and must be re-executed against source before dispatch — not
> trusted because the auditor wrote it five minutes ago.

Added to charter §10 as **R22**, and then **extended the same day as R23** — because R22 alone
produced a better-worded wrong answer rather than a right one.

**Sixth correction cycle, and the pattern is now unmistakable.** Every failure in this programme —
false-positive rate, ordering by recency, ordering by spec precision, "~28/16/~30", "~120/76",
"42 of 69", "43/32/11", "T6 sparsest", "159–169" — came from the same place: **an authoritative-sounding
number I produced myself, in a summary layer, that nobody re-derived.** The sweeps were honest; the
summaries were guesses.

**This report is not exempt.** The bracket "159–169" published in its first revision was withdrawn by
its own §B within the hour, when three faithful tokenisations returned 154, 158 and 160. The lesson is
therefore narrower and harder than "stop estimating": **a count extracted from prose is not a count**,
however carefully the extraction is described. The fix is structural — R23, machine-readable count
fields, tracked as TASK-0083.

## F. Verdict on Wave 4

**The plan is evidence-based; two of its summary figures were not.**

- **Ordering survives where it does not depend on the unmeasured packets.** W4.1 still goes first —
  TASK-0067's justification (coverage wrong in *both* directions) was verified in 9a and is untouched
  by the recount. W4.2/W4.4/W4.7 stand on verified `file:line` gates.
- **"T1 and T4 are comparable" replaces "T1 is worst"** — T4 = **40** (stable), T1 = 39–41
  (parser-dependent). T4's workstreams must not be demoted on density grounds.
- **The relative order of T1, T3 and T6 is currently unmeasured** and should not be cited in any
  prioritisation until TASK-0083 lands.
- **Nothing is fabricated.** Across 91 sweep citations, 29 re-checked verdict rows, 13 workstream gates
  and 6 numeric summaries: zero invented evidence, zero counted pairs absent from the FRD. The failures
  were **understatement and unexamined extraction**, never invention.

**Still open, tracked:** TASK-0081's 37 Rust-side FR-INF criteria and **13** unreached verdict rows;
TASK-0083's machine-readable counts; TASK-0067's renumbering, which gates honest coverage reporting for
everything after it.
