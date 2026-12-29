# Feature Completeness — Pass 7: Post-Processing & Print

## Document Metadata

| Field | Value |
|---|---|
| **Project** | MeshyForge — AI 3D Asset Studio |
| **Document Type** | Audit report (sweep T2, pass 7 of the sequential plan) |
| **Version** | 1.0.0 |
| **Date** | 2026-12-28 |
| **Baseline** | `fe52f46` (main) |
| **Charter** | v1.1.0, rules R1–R21 |
| **Ledger** | TASK-0059 |
| **Scope** | FR-POST-01–07 (40) + FR-PRINT-01–03 (10) = **50 criteria**; 27 unique TC-IDs |
| **Type** | Read-only. No source or planning doc modified. |

**Commands actually run:** `npx vitest run` over `PostProcessPanel`, `RiggingPanel`,
`AnimationPanel`, `PrintPanel`, `PrintabilityReportCard` → **5 files / 48 tests passed**, 12.2 s.
Token-scoped uncapped greps across `src/` **and** `src-tauri/src/` (R19/R20).

---

## A. Headline: TASK-0023's six gaps are all still closed — and it missed a feature

Charter §9 made this a **re-verification** packet, not a discovery packet. Result: **no regressions.**
All six gaps TASK-0023 closed on 2026-09-05 are still closed on `fe52f46`:

| Gap | Re-verified at | Status |
|---|---|---|
| 1 Remesh fields | `PostProcessPanel.tsx` `useState(30000)`, `max={300000}`, decimation + formats | **still closed** |
| 2 Convert formats | `:445-453` real checkbox group, `:171` submit blocked until ≥1 | **still closed** |
| 3 Retexture params | `:153` `enableOriginalUv`, style-mode selector, dynamic cost `:436` | **still closed** |
| 4 Rigging | `RiggingPanel.tsx:24` `heightMeters`, `:79` `Cost: 5 credits` | **still closed** |
| 5 Animation | `AnimationPanel.tsx:330-331` `fbx2usdz`/`extract_armature`, `change_fps` 8 hits, `:252` cost | **still closed** |
| 6 Print report | `PrintabilityReportCard.tsx` (81 lines) + `PrintPanel.tsx:125,143` | **still closed** |

**But the six-gap list was built from a list, not from the FRD — and FR-POST-05 UV Unwrap is not on
it.** That feature is the packet's main gap, and it was invisible to the remediation because
`TASK-0023` enumerated *panel symptoms* ("each ships a bare button wired to only `inputTaskId`") and
the UV tab was not cited. **The lesson generalises: gap-lists scoped by symptom, not by feature id,
silently skip features.**

This packet also **confirms the corrected ordering rule predictively** rather than post-hoc. Pass 6
established that coverage tracks *whether any commit whose purpose was feature-completeness for that
file ever landed*. Every file here except the UV tab had such a commit (TASK-0011, TASK-0023,
ADR-0012, `65960b0`) — and indeed the stable criteria-failure count here is **11 of 50**, the lowest
measured in the programme, while pass 6's packet was materially worse (its exact total is not yet
publishable; see synthesis §A).

---

## B. Findings

| ID | Feature | Criterion | Pri | Expected (`FRD §`) | Actual (`file:line`) | Gate | Verdict | Severity | Route |
|---|---|---|---|---|---|---|---|---|---|
| **T2-01** | **FR-POST-05** | **F1, F2, F4** | Must | Input = task ID **with GLB output** or `.glb`-only URL; warning *"UV Unwrap supports meshes up to 40,000 faces. Run Remesh first if larger."*; *"Cost: 5 credits"* | **The UV tab is a bare button.** `PostProcessPanel.tsx:202-206` `handleUvUnwrap` sends **`{ inputTaskId }`** only; `:522-523` renders nothing but `<Button>`. **No warning text** — `40,000 faces` → **0**, `supportsmeshes` → **0**, `supports meshes` → **0** (all three checked separately, R13). **No `.glb`-only validation.** The `Cost: 5 credits` at `:309` sits in the **Remesh** tab (`:309 ≪ :522`), not UV — attributed by position, not assumption (R20). This is FR-POST-01's shape *pre*-TASK-0023, still shipped | G3,G4 | **Partial** | **missing→misleading** — a 40k-face limit that silently fails upstream is paid work lost, and no price is shown | `inline-T1` |
| **T2-02** | **FR-POST-03** × ADR-0025 | F1–F3 | Must | Convert: task ID or URL, ≥1 target format, *"Cost: 1 credit"* | The three FRD criteria **pass** (`:171,174-176,:445-453`). The **new** question charter §9 T2 flagged is the real finding: local conversion exists and is free — `useConvertAssetLocal.ts:19` *"on device — **no network call, no credits**"* — but it is consulted **only by `ExportDialog.tsx:108,111`** via `localConvertSource`/`localConvertTarget` (`meshy-types.ts:637,639`). **`PostProcessPanel`'s Convert tab never reads the format catalog** and always calls the remote `useCreateConvert`. So **the same GLB→OBJ conversion is free in Export and costs a credit in Post-process, with nothing telling the user** | G4 | **Partial** | **misleading** — avoidable spend, silent | `inline-T1` (gate the tab on the catalog) + **cross-ref T5-12, without re-opening the owner decision** |
| **T2-03** | **FR-POST-07** | **F1** | Must | Library fetched from `https://api.meshy.ai/web/public/animations/resources` | **Endpoint diverges from spec, and the auth model changed with it.** `useAnimationLibrary.ts:13` invokes `fetch_animation_library`; the Rust side hits **`/v1/animations/library`** (`api.rs:1820,1849` test mocks) — **not** the FRD's `/web/public/...`, which is an **unauthenticated public** endpoint. `/web/public` → **0 occurrences in `src/` or `src-tauri/`**. The replacement is key-gated: `fetch_animation_library_inner_requires_api_key` (`api.rs:1889`), `..._synthesizes_key_when_absent` (`:1846`). **F2 ✓ exactly** — `staleTime: Number.POSITIVE_INFINITY` (`:25`); F3/F4/F6/F7 ✓ | G1,G2 ✓ / spec ✗ | **Partial** | missing→**misleading if the FRD is right about Meshy's API** (a public resource becomes unavailable pre-key) | `inline-T1` **or** `doc-sync`; needs one live-key check → `NOT RUN` |
| **T2-04** | **FR-POST-02** | **F2** | Must | Multi-view image URLs **only available when** `ai_model` is meshy-7 or latest | Not gated. `PostProcessPanel.tsx` has **no `meshy-7`/`latest` reference at all**; `:215` validates only that multiview mode has ≥1 URL, and `:153`-region sends `multiviewImageUrls` whenever `retextureStyleMode === 'multiview'`. So a user on meshy-5 can select multi-view and the app will submit it | G3 | **Partial** | missing (silent API rejection downstream) | `inline-T1` |
| **T2-05** | **FR-POST-06** | **F5** | Must | 300,000-face limit **warning if input exceeds** | Scored against merged `main` as chartered: the warning is **always-visible static text**, not a per-asset gate — `TASK-0023` recorded this explicitly: *"NOT a dynamic per-asset gate, since `AssetRow` has no polycount/face-count field to gate on — a real, explicitly-flagged limitation, not silently skipped."* The face-limit branch exists only on unmerged `feat/rigging-face-count-gate` | G4 | **Partial (declared limit, unowned)** | missing (minor) | **merge with T4-01 + W3 + P-02** — one `AssetRow.polycount` read-model change closes POST-06-F5, GAL-06 and the perf finding together |
| **T2-06** | **FR-PRINT-02/03** | F2, F3 | Must | Status badge / issue count / metrics table; repair warning text | Both **render** (`PrintabilityReportCard.tsx` 81 lines; `PrintPanel.tsx:125` *"Cost: Free — no credits consumed"*, `:143` repair cost; asserted `PrintPanel.test.tsx:123,:219`, `RiggingPanel.test.tsx:114`, `AnimationPanel.test.tsx:159`). **The field mapping stays `NOT RUN`** per charter §6 / TASK-0023's own caveat: `Meshy_Documentation/` has **no schema** for `/v1/print/analyze` or `/v1/print/repair`, so `printability_status`, `issue_count` etc. are best-effort snake_case guesses that degrade to defaults. **Not re-filed as new**, per R6 | G4 ✓ / G1 unverified | **NOT RUN** | unknown — **could be silently showing defaults forever** | live-key smoke test; `owner-decision` on whether to gate release on it |
| **T2-07** | *doc defects* | POST-05 F1/F2/F3 | — | — | Two FRD-side defects found while auditing, filed so they are not "fixed" into the code: **(a)** `FR-POST-05-F1` and `FR-POST-05-F3` are **character-for-character identical** — one criterion is duplicated, so the feature has 3 distinct requirements posing as 4; **(b)** `FR-POST-05-F2`'s literal UI string contains a typo — *"UV Unwrap supports**meshes** up to 40,000 faces"*. Implementing it verbatim would ship the typo; implementing it correctly deviates from a Must string | — | n/a | Info | **`doc-sync`** — and note the codebase escaped this only because the whole warning is missing (T2-01) |


---

## C. Per-feature verdicts (10 features, 50 criteria)

| Feature | Crit | Failing | Verdict | Basis |
|---|---|---|---|---|
| FR-POST-01 Remesh | 7 | 0 | **Complete** | selector + `useState(30000)` + `max={300000}` + decimation + formats + alpha + `:309` cost |
| FR-POST-02 Retexture | 9 | **1** | **Partial** | F1 exactly-one ✓ `:215`; **F2 model-gate missing** (T2-04) |
| FR-POST-03 Convert | 3 | 0 | **Complete** *(with T2-02 caveat)* | `:171,174-176,445-453` |
| FR-POST-04 Resize | 4 | 0 verified, 1 unverified | **Partial (F4 unverifiable)** | F2 ✓ three modes; F3 ✓ `'bottom'` default exact; **F4 cost line not located in the resize tab — not claimed either way** |
| **FR-POST-05 UV Unwrap** | 4 | **3** | **Partial** | T2-01 — the packet's real gap |
| FR-POST-06 Rigging | 6 | **1** | **Partial (declared)** | `:24` `heightMeters`, `:79` cost; F5 static by recorded design |
| FR-POST-07 Animation | 7 | **1** | **Partial** | `staleTime: Infinity` ✓, `change_fps` ✓, cost ✓; **F1 endpoint** (T2-03) |
| FR-PRINT-01 Multi-color | 3 | 0 | **Complete** | `:101` `maxColors`, `:219` test asserts cost 10 |
| FR-PRINT-02 Analyze | 3 | 0 | **Complete**, mapping **NOT RUN** | report card renders; snake_case unconfirmed |
| FR-PRINT-03 Repair | 4 | 0 | **Complete**, mapping **NOT RUN** | verbatim warning + cost `:125,:143` |

**11–14 of 50 criteria verified failing (0.220–0.280)** — recounted by the Wave-4 gate audit; the
originally published "~6 (0.12)" was an estimate. On this single metric T2 is the **least** dense
packet, which is what the corrected rule predicts, so the conclusion survives even though the figure
moved. It remains the *only* packet whose low density was
low density was **predicted by the corrected rule before the pass ran**. Five `Complete` features,
against zero in pass 3.

## D. Reverse drift and supersession (R16/R17)

- **`ADR-0004:57-58` is stale.** It grounds its argument on "`commands/api.rs:286` —
  `fetch_animation_library_inner` hardcodes
  `https://api.meshy.ai/web/public/animations/resources`." Today the function is at `api.rs:493,963`
  and hits `/v1/animations/library`. The ADR's *argument* survives; its **citations and the URL it
  complains about do not**. → `doc-sync`.
- **Undocumented positive:** `useAnimationPreview.ts` (ADR-0011 local-first preview cache, `retry:
  false` so a cache miss falls back immediately) is sound engineering found only by reading the hook.
- **Boundary respected (R9):** FR-CLAB belongs to pass 2; `create_text_to_motion` and the multi-clip
  lane are in `AnimationPanel.tsx` and present ✓.

## E. NOT RUN register (R5)

| Item | Reason |
|---|---|
| **`PrintabilityReportCard` snake_case mapping** | Chartered as `NOT RUN`; `Meshy_Documentation/` has no analyze/repair schema. **Highest-value open verification item in the programme** — a wrong guess degrades to safe defaults, so a broken mapping is invisible |
| FR-POST-07-F1 which Meshy endpoint is real | Needs a live key to know whether `/v1/animations/library` is correct and the FRD stale, or the reverse |
| FR-POST-04-F4 resize cost line | Located in neither tab nor absence confirmed; left unclaimed rather than guessed |
| Actual credit deduction vs the FRD's 5/1/10/3 figures | Live account |
| `.glb`-only enforcement on UV input | Would require driving the real form against a live task |

## F. Summary

**Seven findings; two `misleading` (T2-02, T2-01) and one genuinely dangerous unknown (T2-06).**

**T2-02 is the most user-costly finding in the whole audit relative to effort.** ADR-0025 shipped a
free local converter and wired it into one of two places that need it. A user converting GLB→OBJ from
Post-process **pays a credit for work the app can do offline** — and no doc says so, because ADR-0025
was written about the export path. One catalog lookup in `PostProcessPanel` fixes it.

**T2-01 shows the value of auditing against the FRD rather than against past findings.** A
remediation task that fixed six documented gaps across four panels left an entire feature untouched
for four months because the gap list, not the feature list, defined the work. **Recommendation for
Wave 4: scope remediation by `FR-*` id, never by symptom list.**

**T2-07 is the only finding where the correct fix is to change the spec, not the code** — the FRD
contains a duplicated criterion and a typo inside a literal UI string.

