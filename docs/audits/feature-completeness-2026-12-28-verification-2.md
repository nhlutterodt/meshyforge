# Feature Completeness — Pass 9a: Verification Pass 2 (Mechanical)

## Document Metadata

| Field | Value |
|---|---|
| **Document Type** | Verification report, second pass — mechanical scope (9a) |
| **Version** | 1.0.0 |
| **Date** | 2026-12-28 |
| **Baseline** | `fe52f46` (main, unchanged) |
| **Ledger** | TASK-0079 · continues TASK-0066 |
| **Type** | Read-only. No source or planning doc modified. |

**Independence status — unchanged and stated up front.** Still one model, so this remains
**procedural** separation (charter §8.4). What 9a *does* change is **method independence**: pass 8
re-checked greps with greps, which is correlated error. Here, citations are verified by **re-reading
the cited line**, coverage by **reading assertion bodies**, and attribution by **mapping test-file →
FRD feature** rather than by matching names.

**Commands run:** `claims.mjs` (typed claim register + 91-citation re-read), `titles.mjs` (59
TC-bearing `it()` titles scored against 246 plan descriptions), `describe(...TC-` enumeration, plus
direct reads of `ImageGenPanel.test.tsx:70-145`, `PostProcessPanel.test.tsx:356-395`,
`provider/error.rs`.

---

## A. Two of pass 8's own numbers were wrong

Pass 8 §F published estimates where counts were available. Both understated:

| Pass 8 said | Measured now | Effect |
|---|---|---|
| "~28" owed verdicts from passes 2–5 | **42** (CC 4, T3 10, T5 12, T4 16) | debt understated by **50%** |
| "16" orphan TC-ids | **19** | 3 collisions missed |
| "~30" spot FR-INF criteria | **37** | understated |

Recorded here rather than by editing pass 8's report (R8). **Governance finding V2-01**: three of the
programme's own disclosure figures were guesses. The estimates all erred in the *same direction* —
toward making the remaining work look smaller — which is the signature of optimism, not noise.

## B. Citation integrity: pass 8's evidence is sound

**91 `file:line` citations across all 82 finding rows: 90 on-target, 1 flagged, 0 stale.**

The single flag — `error.rs:68` — was **my resolver's fault**, not the report's: two files share that
basename (`src-tauri/src/commands/error.rs`, `src-tauri/src/provider/error.rs`) and it picked the
wrong one. Direct read confirms `provider/error.rs:68` is exactly the parity test. **Disproven rather
than published (R15).**

**But that surfaced a genuine precision defect in my own reports (V2-02):** bare-basename citations
are not reproducible when the basename is duplicated. R1 requires *reproducible* `file:line`; a third
of the repo's Rust modules share names across directories. Wave 4 citations should be path-qualified.

**Conclusion: none of the seven sweeps fabricated evidence.** The failures this programme found are
in *interpretation and attribution*, not citation honesty — an important distinction for how much to

---

## C. Headline: the TC-id namespace is scrambled in two places, and pass 8 found only one

Pass 8 discovered V-01 (`CreativeLabPanel` squatting `TC-GEN-02-*`). Sweeping **all** `describe(...TC-`
blocks reveals a second, structurally identical collision — and that the first was not isolated.

| Test file | Component's real FRD feature | ids it uses | Verdict |
|---|---|---|---|
| `TextTo3DPanel.test.tsx:53` | FR-GEN-01/02 | `TC-GEN-01` | ✓ correct |
| `ImageTo3DPanel.test.tsx:75` | FR-GEN-03 | `TC-GEN-03` | ✓ correct |
| `MultiImagePanel.test.tsx:65` | FR-GEN-04 | `TC-GEN-04` | ✓ correct |
| **`CreativeLabPanel.test.tsx:96`** | **FR-CLAB-01..07** | **`TC-GEN-02`** | **COLLISION — steals Refine** |
| **`ImageGenPanel.test.tsx:74`** | **FR-IMG-01/02** | **`TC-GEN-05`** | **COLLISION — steals the dropzone** |
| `PostProcessPanel.test.tsx:68,129,263,300,356` | FR-POST-01..05 | `TC-POST-01..05` | ✓ correct |
| `RiggingPanel.test.tsx:53` | FR-POST-06 | `TC-POST-06` | ✓ correct |
| `AnimationPanel.test.tsx:101` | FR-POST-07 | `TC-POST-07` | ✓ correct |
| **`PrintPanel.test.tsx:71`** | FR-PRINT-01..03 | **`TC-PRINT`** (unnumbered) | **7 tests, 0 addressable ids** |

**V2-03, the new one.** `describe('ImageGenPanel — TC-GEN-05 (Image Generation)')` — but **FR-GEN-05 is
the image dropzone**, and its plan descriptions are `dropzone__dragover_with_image_file_highlights_border_accent`,
`dropzone__enter_key_on_focused_dropzone_opens_file_dialog`. Read the bodies (`ImageGenPanel.test.tsx:75-136`):
they assert `textMutate`/`imageMutate` payloads for **nano-banana text/image-to-image** — correct, useful
tests, wearing the wrong feature's numbers.

**The damage runs in both directions, which is why a single check cannot see it:**

- **FR-GEN-05 looks covered** (4 `TC-GEN-05-*` tests exist) — it is not. There is **no
  `ImageDropzone.test.tsx`**.
- **FR-IMG-01/02 look untested** (all 6 `TC-IMG-*` ids appear nowhere — they were in pass 8's 155) —
  they are not; those 4 mislabelled tests are them.

**V2-04.** The four shared generation components — `ImageDropzone`, `ModelSelector`, `PromptEditor`,
`MultiImageUpload` — have **no dedicated test files** (verified: only `RightsEditor.test.tsx` matched
the name filter). They are exercised only indirectly through panel tests. **`ImageDropzone` is the
single component carrying the most defects found in pass 6** (T1-05 validation bypass, T1-06 swallowed
errors, T1-08 affordance) **and it has no test file of its own.**

## D. Title sweep: 26 suspects ranked, then read

59 TC-bearing titles scored against their plan descriptions by token overlap: **4 high, 10 mid,
26 low, 19 orphan**. Overlap is a **ranking signal, not a verdict** — prose titles legitimately
paraphrase snake_case specs — so each low one was read. Three confirmed classes:

| Class | Example | Evidence |
|---|---|---|
| **Collision** (wrong feature's id) | `TC-GEN-05-01` title *"text-to-image tab posts request with selected model"* vs spec `dropzone__dragover...` | body is a correct IMG test — an **attribution** defect, not a false test |
| **Requirement deleted from the title** (R21) | `TC-POST-05-02`: spec `uv_unwrap_form__shows_40000_face_warning_and_suggests_remesh_first` → shipped `'uv unwrap tab renders the uv unwrap button'` | **`PostProcessPanel.test.tsx:379-380` says so in a comment**: *"The 40000-face warning is not yet implemented in the component, but the UV unwrap form and submit button are present."* Then asserts only `expect(uvButton).toBeInTheDocument()` |
| **Id reused for different behaviour** | `TC-POST-07-04`: spec `animation_library_query__uses_infinite_stale_time_cache` → title *"displays the credit cost estimate"* (overlap 0.00) | `AnimationPanel.test.tsx:156` |

**V2-05 — the D-case is the fourth documented-in-comment admission in the programme**, alongside
`CreditBalance.test.tsx:52-54`, `StatusBar.test.tsx:64-70` and the Rust
`get_storage_usage_inner_returns_count`. The pattern is stable and repo-wide: **when a test author
finds a required behaviour missing, the suite records the gap in a comment and narrows the `it()`
title rather than failing.** A green suite therefore *systematically* encodes unimplemented Must
requirements as expected behaviour — which is the charter §2 method defect, now demonstrated four
independent times in four different areas.

**And it independently corroborates pass 7's T2-01** from the test side: FR-POST-05 was skipped by
TASK-0023, and the test that should have caught it says out loud that it doesn't.

---

### D2. The convention — six admissions, six independent corroborations

Section-D said four. A dedicated sweep (`'not implemented|not yet implemented'` across all 67 test
files) returns **exactly 6**, and reading all six shows this is not four accidents — it is a
**consistent, repo-wide convention**:

1. keep the `TC-` id in a **comment**, so an id-grep reports the case covered;
2. **rewrite the `it()` title** to describe what was actually built;
3. record the missing requirement in a **NOTE**.

Every one of the six corroborates a gap that an audit pass found independently, by reading the
component rather than the test:

| Test admission | Requirement it concedes | Found in | How it was found |
|---|---|---|---|
| `AboutPanel.test.tsx:30-31` *"Docs links … not implemented"* — id `TC-SET-04-01`, title drops **`and_docs_links`** | FR-SET-04-F3 | **pass 5** | `docs.meshy.ai` → 0 occurrences |
| `ApiKeyManager.test.tsx:74-75` *"balance in the toast — that feature is not implemented"* | FR-KEY-01-F4 | **pass 5** | component read |
| `ApiKeyManager.test.tsx:153-154` *"masked `msy_••••` placeholder — not implemented"* | FR-KEY-01-F6 | **pass 5** | "Configured" badge instead |
| `CreditBalance.test.tsx:53-54` *"tooltip … not implemented"* | FR-KEY-03-F8 | **pass 5** | title drops **`and_tooltip`** |
| `PostProcessPanel.test.tsx:379-380` *"40000-face warning is not yet implemented"* | FR-POST-05-F2 | **pass 7** | `40,000` → 0 occurrences |
| `RiggingPanel.test.tsx:74` *"face-count >300000 gate is not yet implemented"* | FR-POST-06-F5 | **pass 7** | static text by recorded design |

**Six admissions, six independent corroborations, spanning four packets.** Two consequences, and they
pull in opposite directions:

- **Positive for the audit's validity.** Passes 5 and 7 found these by reading components with no
  knowledge of the comments, and every one is confirmed by the suite's own annotation. The method works.
- **Damning for automated coverage.** This convention makes *both* standard checks wrong in the
  **flattering** direction simultaneously — id-grep says covered (the comment is there), title-match
  says covered (the id is prefixed), and the green suite says nothing regressed. A codebase can absorb
  an unimplemented Must requirement permanently this way with every signal reporting health.

Note the `RiggingPanel.test.tsx:71-76` case is subtler than the others: `TC-POST-06-02`'s title is
*not* narrowed, yet its assertion (`toBeDisabled()` on empty input) is unrelated to the face-count
gate the comment discusses — so the comment documents a gap under a test that neither claims nor
covers it. Reading bodies, not titles, is the only way to tell these apart.


## E. Findings raised

| ID | Class | Evidence | Severity | Route |
|---|---|---|---|---|
| **V2-01** | Programme self-measurement | "~28"→**42** owed verdicts, "16"→**19** orphans, "~30"→**37** INF criteria; all three err in the direction of shrinking remaining work | misleading *(about the audit itself)* | record corrections here + ledger; do not edit pass 8 (R8) |
| **V2-02** | Citation precision | `error.rs:68` ambiguous across `commands/` and `provider/`; resolver picked the wrong file | Info | Wave 4 gates must use **path-qualified** citations |
| **V2-03** | **TC namespace collision #2** | `ImageGenPanel.test.tsx:74` squatting `TC-GEN-05-*` (dropzone) with IMG tests; `TC-IMG-01/02-*` used nowhere | **misleading** — hides one feature's absence and another's existence | **expands TASK-0067** |
| **V2-04** | Untested shared components | No `ImageDropzone`/`ModelSelector`/`PromptEditor`/`MultiImageUpload` test files; `ImageDropzone` carries T1-05/06/08 | missing | **TASK-0072 must add tests for the component, not only via panels** |
| **V2-05** | Comment-admitted narrowing — **a convention, §D2** | 6 instances of the phrasing; `PostProcessPanel.test.tsx:379-380` narrows the `it()` title *and* concedes the gap in a comment | **misleading** | **TASK-0067 + TASK-0073**; escalate R11/R21 from "check bodies" to "**fail on comment-admitted gaps**" |
| **V2-08** | **Cross-method convergence** | All 6 test-comment admissions match a gap an audit pass found independently by reading components (passes 5 and 7, four packets) | — | **validates the sweep method**; carry into 9b as a prior, not a result |
| **V2-06** | Unaddressable ids | `PrintPanel.test.tsx:71` `describe('PrintPanel — TC-PRINT …')` with 7 tests and no numbering | Info | TASK-0067 |
| **V2-07** | Citation honesty verified | 90/91 citations on-target, 0 stale | — | **positive control — record so later passes trust the evidence layer** |

## F. Consequences for the existing Wave 4 plan

1. **TASK-0067 (W4.1) scope grows, and its priority hardens.** It was "renumber `TC-GEN-02-*`". It is
   now: renumber **two** collision clusters, number `TC-PRINT-*`, resolve **19** orphans, and add
   dedicated tests for four shared components. **It must still run first** — 9a strengthens that case
   rather than weakening it, because the coverage signal is now demonstrably wrong in *both*
   directions.
2. **T2-01 gains independent corroboration** (test-side, not just component-side) → higher confidence,
   unchanged route.
3. **Recommend a new gate, not just a fix:** any `it()` whose body comment contains
   *"not yet implemented"* / *"is not implemented"* must fail CI or be tracked. **Six** such comments
   exist today (§D2), plus more phrased differently (`StatusBar.test.tsx:64-70`); each one is a Must
   requirement the suite has absorbed.
4. **No re-ranking of Wave 4** is warranted from 9a alone: the collisions affect *measurement*, and
   measurement work already sits at W4.1.

## G. What 9a did not do — the residual for 9b

Mechanical scope is complete. **Not yet done, by design:**

- **The 43 verdicts from passes 2–5** — orthogonal re-reads (import graph for mount claims,
  fixture content for render claims, Rust reads for `list_tracked_tasks` / `get_storage_usage`).
- **37 FR-INF criteria** deepened to line level.
- **The `texturePaths` sweep beyond counting** — 12 occurrences, 0 non-empty, confirmed; what the
  affected assertions would do with real data is unexamined.
- **No test suite re-run** in this pass.

## H. Summary

**Pass 8's central discovery was not an isolated bug — it was one instance of a systemic attribution
failure, and 9a found the second instance.** Two `describe` blocks wear the ids of features they do
not test; six `TC-IMG-*` ids are unused while their tests exist under other names; four `TC-GEN-05-*`
ids are "covered" while `ImageDropzone` has no test file at all; seven print tests carry no id.

**The most important line in this pass is a comment in someone's test:**

> *"The 40000-face warning is not yet implemented in the component, but the UV unwrap form and submit
> button are present."* — `PostProcessPanel.test.tsx:379-380`

Four times across four areas, this codebase has responded to a missing Must requirement by **narrowing
the test and writing the gap into a comment** — and §D2 shows it is a **convention**, not a coincidence
(six instances of the phrasing, each corroborating a gap an audit pass found independently). A green
suite is therefore not weak evidence of completeness here — it is close to *uninformative*, because it
has been continuously adjusted to accommodate the gaps. That validates charter §2 and explains why the
audit's yield kept appearing in places no automated signal could see it. **The six is a floor for this
exact phrasing, not a total** — the charter's `StatusBar.test.tsx:64-70` case admits the same thing in
different words ("component renders 0") and so is not counted here.

**Positive control worth stating plainly:** every citation checked was honest. The problem was never
fabricated evidence; it is **unexamined attribution**. 9b should proceed on that basis.


trust passes 2–5 going into 9b.
