# Feature Completeness — Pass 8: Verdict Verification (TASK-0066)

## Document Metadata

| Field | Value |
|---|---|
| **Document Type** | Verification report — independent re-check of sweep verdicts |
| **Version** | 1.0.0 |
| **Date** | 2026-12-28 |
| **Baseline** | `fe52f46` (main) |
| **Ledger** | TASK-0066 |
| **Inputs** | Passes 1–7 (`crosscutting`, `creative-tasks`, `preview-export`, `gallery`, `shell-infra`, `generation`, `postprint`) |
| **Type** | Read-only against source; writes only this report |

**Independence, stated honestly (charter §8.4).** Subagent dispatch is unavailable in this
environment, so this is **procedural** independence — a later pass forced to re-open every file
rather than a different reviewer. Confidence is therefore **lower than the original design intended**.

**Commands actually run** (every row below cites a file read or command performed *in this pass*,
never a line number copied from a report — the gate's hard requirement):

- `node tc-reconcile.mjs` — TC-ID extraction from `docs/test_plan.md` vs all `src/**/*.test.{ts,tsx}`
- `node verify-absence.mjs` — 18 absence claims re-checked token-scoped against `src/` **and** `src-tauri/src/`
- Full read `src-tauri/src/provider/error.rs` (82 lines), `meshy/client.rs:288-315`
- Targeted reads: `ImageTo3DPanel.test.tsx:123-135`, `CreativeLabPanel.test.tsx:96`, `test_plan.md` GEN-02/03

---

## A. CC-06 — resolved, and it closes as **no gap**

The assigned hard item. Pass 1 reported `ProviderError` had "4 variants" against `MeshyError`'s 8 and
left the ADR-0004 parity question open. **Read both enums in full this pass:**

`MeshyError` (`meshy/client.rs:292-315`) — 8 variants:
`ApiError{status,body}`, `DownloadFailed(StatusCode)`, `DownloadTooLarge{declared,limit}`,
`Network(reqwest::Error)`, `Filesystem(std::io::Error)`, `Json(serde_json::Error)`, `MissingApiKey`,
`InvalidApiKey`.

`ProviderError` (`provider/error.rs:12-36`) — **the same 8, identical names, payloads and order.**

`impl From<MeshyError> for ProviderError` (`error.rs:42-59`) maps **all eight in an exhaustive match
with no `_ =>` arm**, so adding or renaming a variant on either enum is a **compile error**. ADR-0004
§Decision `:195-197` ("Same variants, different name") is **satisfied, and structurally locked**.

**Verdict: CC-06 → REJECTED as a completeness gap.** Pass 1's count was an artifact of its own regex
matching only brace- and bare-comma variants — precisely the failure TASK-0066's note anticipated.
What survives is the *separate* finding pass 1 already made: the FR-INF-04-F9 variant **list in the
FRD** is stale → `doc-sync` only.

**But a new G5 finding replaced it.** `provider_error_has_same_variants_as_meshy_error`
(`error.rs:68-81`) promises parity and constructs **2 of 8** variants (`MissingApiKey`,
`InvalidApiKey`), under a comment claiming it checks "each MeshyError variant". The test is not wrong,
but it is **90% weaker than its name advertises**; the actual guarantee is the exhaustive match.
→ **V-05**, low severity, `inline-T1`.
---

## B. TC-ID reconciliation — the arithmetic holds, the premise does not

`test_plan.md` contains **246 unique TC-IDs**, confirming charter §8.4's figure. Per prefix:
`CLAB 18 · EXP 12 · GAL 32 · GEN 25 · IMG 6 · INF 40 · KEY 17 · NOTIF 11 · POST 20 · PREV 11 ·
PRINT 7 · SET 20 · TAG 9 · TASK 18`.

Every per-packet sum in the ledger checks out, including the one that needed care — T6 is **66**, not
77, because `INF-04` (8 ids) and `INF-07` (3 ids) belong to T7: `KEY 17 + SET 20 + INF 29 = 66` ✓,
and `T7 = 8 + 3 = 11` ✓. **No misfiled ids; no arithmetic error anywhere in the programme's scope
claims.**

Against that, the mechanical results:

| Measurement | Count | Meaning |
|---|---|---|
| Spec ids **mentioned** in some `src` test file | **91 / 246** | 37% |
| Spec ids with **zero mention** in any test file | **155 / 246** | 63% — includes `TC-INF-01…08` (all 40), `TC-GAL-10-*`, `TC-TAG-*`, `TC-PREV-*` |
| Ids **cited in code but absent from `test_plan.md`** | **16** | reverse drift on the test axis |

The 16 orphans cluster tellingly: **`TC-GEN-02-04 … TC-GEN-02-10`** (7), `TC-GEN-02-05b/05c/06b`
(3 suffixed variants the plan's numbering scheme has no room for), `TC-GEN-04-04/05/06`,
`TC-POST-07-05/06`, `TC-POST-01-03`, `TC-POST-02-05`, `TC-POST-06-04/05`.

## C. Headline: the Refine feature reads as *test-covered* while having neither tests nor UI

This is the audit's cleanest demonstration of the method defect charter §2 exists to catch, found only
by cross-referencing the two lists above.

`test_plan.md` **does** specify the Refine flow — three RTL cases:

```
| TC-GEN-02-01 | refine_form__prefills_preview_task_id_and_shows_texturing_controls |
| TC-GEN-02-02 | refine_form__generate_texture_click_posts_refine_mode_with_preview_task_id |
| TC-GEN-02-03 | refine_form__refine_button_disabled_until_preview_task_succeeds |
```

`ImageTo3DPanel.test.tsx` and `TextTo3DPanel.test.tsx` contain **no** such tests (T1-01 confirmed:
`RefinePanel` → 0 files, `preview_task_id` → 0 occurrences in `src/`).

Yet an id-grep for `TC-GEN-02-01`, `-02`, `-03` **hits** — in
`CreativeLabPanel.test.tsx:96-322`, where `describe('CreativeLabPanel — TC-GEN-02 (Creative Lab)')`
houses **ten** tests carrying `TC-GEN-02-01` through `TC-GEN-02-10`. Creative Lab was spec'd under
`FR-GEN-02` before it got its own `FR-CLAB-*` namespace; the tests kept the old prefix while the file
itself cites `FR-CLAB-03-F2`, `FR-CLAB-05-F2`, `FR-CLAB-07-F3` inline, and its header note at `:5`
admits they "replace the old TC-GEN-02-02/03".

**Consequence:** any automated TC-coverage gate — including `validate-implementation` Step 5's
"mechanical match, not a fuzzy one" — scores **FR-GEN-02 as tested**, because the ids exist, while the
feature has **zero UI and zero tests**. That is a false negative produced by namespace reuse, in the
opposite direction from R11's substitution cases, and it corroborates T1-01 independently of my own
pass-6 reading. → **V-01**, `misleading` as a *measurement* defect.

**And the same file shows forward substitution too.** Two consecutive GEN-03 ids assert something
other than what the plan specifies:

| Id | `test_plan.md` requires | Shipped `it()` | 
|---|---|---|
| TC-GEN-03-03 | `image_to_3d_panel__ultra_mode_toggle_visible_only_for_meshy7_or_latest` | `ImageTo3DPanel.test.tsx:123` `'model selector is visible and offers meshy-7 and latest options'` — **"ultra" appears only in a comment** (`:127`); no assertion touches a toggle, because none exists |
| TC-GEN-03-04 | `image_to_3d_panel__smart_topology_shows_t1_t2_selector_and_100_15000_polycount_range` | `ImageTo3DPanel.test.tsx:132` `'generate texture toggle is present and reflects shouldTexture in request'` — **an entirely different behaviour wearing the id** |

Two ids in a row, same file: this is **systematic, not incidental** (→ **V-02**). It also independently
confirms pass 6's T1-03 (GEN-03-F5 ultra, F6 meshy-t1/t2 absent) from the test side rather than the
component side.



## D. Absence-claim re-verification (18 claims, checked from source)

Every claim below was re-run in this pass against `src/` and, where relevant, `src-tauri/src/` —
token-scoped, not substring-scoped (R19/R20).

| Claim | Result | Note |
|---|---|---|
| T1-01 `RefinePanel` / `preview_task_id` | **CONFIRMED absent** | second signal from §C |
| T1-02 `auto_size`, `origin_at` | **CONFIRMED absent** in `src/`; `originAt` present in `MultiImagePanel`/`PostProcessPanel`/`meshy-types` — camelCase trap avoided |
| T1-03 `meshy-t1`, `meshy-t2` | **CONFIRMED absent** repo-wide |
| T1-04 `aspectRatio`, `generateMultiView` | **CONFIRMED** — present **only** in `meshy-types.ts`, zero UI consumers |
| T2-01 `40,000`, `Run Remesh first` | **CONFIRMED absent in both `src/` and `src-tauri/`** — not merely un-grepped |
| T2-03 `/web/public`, `animations/resources` | **CONFIRMED absent** in both trees; `/v1/animations/library` **present** in `api.rs`, `meshy.rs` |
| T6-02 `No API Key` | **CONFIRMED** — only `errors.ts`, `errors.test.ts`, `EmptyState.test.tsx`; **not `TopBar.tsx`** |
| T6-03 `docs.meshy.ai`, `Refresh API Spec`, `llms.txt` | **CONFIRMED absent** ×3 |
| T6-04 `1280` | **CONFIRMED absent** in `src/` |
| T6-07 `Zap` | **CONFIRMED absent** repo-wide — spec names an icon the code never used |
| T1-05 `read_file_as_data_uri` | **CONFIRMED present** in 5 files incl. `assets.rs`, `lib.rs` — the finding is the *drop-path bypass*, not a missing command |
| **T1-08 `cursor-not-allowed`** | **⚠ CORRECTED** — present in `checkbox.tsx`, `command.tsx`, `input.tsx`, `label.tsx`, `select.tsx`. Pass 6's claim is true **only for `ImageDropzone.tsx`** (`:111-113` uses `cursor-pointer`/`pointer-events-none`). **Must be read file-scoped, not repo-wide** |

**17 confirmed as scoped, 1 required a scoping correction, 0 rejected on the facts.**
CC-06 is the only outright **rejection**, and it was rejected by this pass, not by its author.

## E. Findings raised by verification

| ID | Class | Evidence | Severity | Route |
|---|---|---|---|---|
| **V-01** | **Measurement integrity** | `CreativeLabPanel.test.tsx:96` squatting the `TC-GEN-02-*` namespace makes an unimplemented, untested feature (FR-GEN-02, 12 Must criteria) read as covered | **misleading** — corrupts every automated coverage gate | `inline-T1` renumber to `TC-CLAB-*` + **gate addition**: TC ids unique suite-wide and resolvable 1:1 to `test_plan.md` |
| **V-02** | **Systematic id substitution** | `ImageTo3DPanel.test.tsx:123,132` — two consecutive ids asserting different behaviours than the plan specifies; `ultra` survives only in a comment | missing | `inline-T1`; treat as a **class** — sample all `TC-GEN-*/TC-IMG-*` titles against descriptions |
| **V-03** | **Coverage debt, quantified** | **155 / 246 (63%)** spec TC-IDs appear nowhere in any `src` test, including **all 40** `TC-INF-*` | missing (informational — id-mention ≠ untested; R12 cuts both ways) | `owner-decision`: close in Wave 4 or amend `test_plan.md` |
| **V-04** | **Scope correction** | T1-08's `cursor-not-allowed` claim must be file-scoped | Info | amend **at synthesis**, not in the sweep report (R8) |
| **V-05** | **Weak-but-named Rust test** | `error.rs:68-81` parity test covers 2 of 8 variants | Info | `inline-T1` extend cases; the real guard is the exhaustive match |
| **V-06** | **CC-06 closed** | 8 = 8, compiler-enforced | — | record as **rejected finding**; retained with reason per the gate |

## F. Coverage disclosure — what this pass did **not** do

Stated rather than glossed, because the gate asks for *every* Partial/Absent/Declared-only verdict to
be re-checked and this pass did not reach that bar:

1. **Fully verified:** passes 6–7 (T1-01…T1-10, T2-01…T2-07) via source re-read plus mechanical
   absence checks; CC-06; the TC arithmetic; the GEN-02/03 test titles.
2. **Verified only at absence-claim level:** T6-02, T6-03, T6-04, T6-07 — the tokens were re-run, the
   component reads behind them were not re-performed.
3. **Not re-verified in this pass:** the ~28 Partial/Absent/Declared-only verdicts from passes 2–5
   (`CC-01/02/03/05/07`, T3-01…11, T4-01…17, T5-01…12), the ~30 *spot* FR-INF criteria pass 5
   disclosed, and the `texturePaths: []` fixture sweep. **Doing those properly needs a second
   verification pass, not a shorter one.**
4. No test suite was re-run here; passes 6 and 7 ran theirs (126 and 48 tests) at authoring time.

**Confidence statement.** Where this pass and a sweep agree, the finding is doubly grounded. Where a
verdict rests only on a read this pass did not repeat, treat it as **single-verified**. The
false-negative direction that sank the 2026-08-25 `list_dir` audit is guarded by §D's mechanical
re-runs — but §D covers two packets, not seven, and synthesis must carry that limit forward rather
than average it away.
