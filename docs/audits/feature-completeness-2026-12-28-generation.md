# Feature Completeness — Pass 6: Generation & Image

## Document Metadata

| Field | Value |
|---|---|
| **Project** | MeshyForge — AI 3D Asset Studio |
| **Document Type** | Audit report (sweep T1, pass 6 of the sequential plan) |
| **Version** | 1.0.0 |
| **Date** | 2026-12-28 |
| **Baseline** | `fe52f46` (main) |
| **Charter** | v1.1.0, rules R1–R21 |
| **Ledger** | TASK-0058 |
| **Scope** | FR-GEN-01–07 (56) + FR-IMG-01–02 (13) = **69 criteria**; 31 unique TC-IDs |
| **Type** | Read-only. No source or planning doc modified. |

**Commands actually run:** `npx vitest run src/components/generate src/components/common
src/hooks/useReadImageFile.test.tsx` → **18 files / 126 tests passed**, 17.8 s. Per-file `git log`
for all seven packet components. Token-scoped greps, uncapped, with matched lines printed (R19/R20).

---

## A. Headline: the generation UI is the oldest code in the audit, and it shows

Charter §9 sent this packet to verify one specific historic failure — TASK-0017's wrong-endpoint
routing. **That risk is closed:** `provider/meshy.rs` `ENDPOINT_MAP` routes each type correctly
(`TextTo3dPreview`/`TextTo3dRefine` → `/v2/text-to-3d`, `ImageTo3d` → `/v1/image-to-3d`,
`MultiImageTo3d` → `/v1/multi-image-to-3d`, `TextToImage` → `/v1/text-to-image`, `ImageToImage` →
`/v1/image-to-image`). No misrouting found.

What replaced it is bigger. **Per-file history:**

| File | Commits | Last touched |
|---|---|---|
| `ImageGenPanel.tsx` | **1** | `6b83adc` **2026-08-25 — initial release** |
| `PromptEditor.tsx` | **1** | `6b83adc` **2026-08-25 — initial release** |
| `TextTo3DPanel.tsx` | 2 | `958bd8c` 2026-08-26 |
| `ImageTo3DPanel.tsx` | 2 | `958bd8c` 2026-08-26 |
| `ModelSelector.tsx` | 2 | `958bd8c` 2026-08-26 |
| `MultiImagePanel.tsx` | 2 | `958bd8c` *"multi-image panel **expansion**"* |
| `PostProcessPanel.tsx` | 4 | `7260225` 2026-09-05 |

**Four of the six generation panels have not been edited since before the first remediation wave.**
`ImageGenPanel` — which carries all 13 FR-IMG criteria — has exactly one commit in the repository's
history: the initial release.

The contrast inside the packet is the proof. **`MultiImageUpload.tsx` is complete**: `maxImages = 4`
(`:29`), over-limit toast (`:38`), per-image remove (`:44`), `Primary (front view)` (`:112`) — and it
is the *only* panel whose commit message names an expansion. **One of four generation panels was ever
finished.**

## B. The dominant defect class: G1 passes, G3 fails

The typed contracts are **ahead of the UI**. `TextToImageRequest` (`meshy-types.ts:250-256`) declares:

```ts
generateMultiView?: boolean;
poseMode?: 'a-pose' | 't-pose';
aspectRatio?: '1:1' | '16:9' | '9:16' | '4:3' | '3:4' | '3:2' | '2:3';
```

`ImageGenPanel.tsx:34` sends `{ aiModel, prompt }`. Those three fields have **zero UI occurrences**
(`generateMultiView` 2 hits, `aspectRatio` 2 hits — **all four are in `meshy-types.ts`**). Same shape
across the packet: `previewTaskId` exists in types, **`preview_task_id` 0 in `src/`**; `meshy-t1`/
`meshy-t2` **0 repo-wide**; `origin_at`/`auto_size` 0 in `src/` (they exist as `originAt` — the
camelCase trap, checked before claiming, R20).

Per charter §3.2 this is **`Declared-only` — "the highest-value class found so far"** — and it is
dense here because IPC parity (pass 1, 50/50) and the type layer were built *completely*, while the
forms that should feed them were not.

---

## C. Findings

| ID | Feature | Criterion | Pri | Expected (`FRD §`) | Actual (`file:line`) | Gate | Verdict | Severity | Route |
|---|---|---|---|---|---|---|---|---|---|
| **T1-01** | **FR-GEN-02** | **F1–F12** | Must | Refine form accepts `preview_task_id` from a **SUCCEEDED** preview; PBR, 2k/4k/8k, texture prompt/URL, model, remove-lighting, formats, auto-size, alpha; disabled until SUCCEEDED; *"Cost: ~10 credits (2k/4k) or ~15 credits (8k)"* | **The whole second stage is absent as UI.** `RefinePanel` → **0 files**; `refine` only in `meshy-types.ts`/`useMeshyApi.ts`; `preview_task_id` → **0 in `src/`**, `previewTaskId` types-only. `TextTo3DPanel.tsx:28` hardcodes `mode: 'preview'`; nothing consumes the result. G1 ✓ G2 ✓ **G3 ✗ G4 ✗** | G3,G4 | **Declared-only** | **misleading** — plumbing exists so a code reader believes the advertised two-stage flow works | `inline-T1` — largest single build item in the audit |
| **T1-02** | **FR-GEN-01** | **F3–F9, F12, F15** | Must | Model-type selector, remesh sub-fields (topology + polycount + decimation **when enabled**), pose, moderation, format checkboxes, auto-size + `origin_at`, alpha; toast *"Task created — {credits} credits deducted"*; formats in `<fieldset>`/`<legend>` | `TextTo3DPanel.tsx` is **67 lines for 15 criteria**. Body `:27-32` = **`{mode, prompt, aiModel, shouldRemesh}`** — **ten** of the 14 declared fields in `TextTo3DPreviewRequest` never collected. Remesh is a bare `Switch` (`:62-66`), **no conditional sub-fields**. `<fieldset>` → **0 in this file** (present `MultiImagePanel.tsx:409`, `PostProcessPanel.tsx:283,410,446`). Toast `:36` = `'Text-to-3D task created'` — **no credit figure**, contradicting F12 | G3,G4 | **Declared-only** | **misleading** — F12 promises a credit deduction the UI never reports, on the primary paid action | `inline-T1` |
| **T1-03** | **FR-GEN-03** | **F4, F5, F6, F7** | Must | All §6.2 `ImageTo3DRequest` params; ultra toggle **only for meshy-7/latest**; smart-topology → meshy-t1/t2 + polycount 100–15,000; *"Cost: ~20-35 credits"* | `ImageTo3DPanel.tsx:29-33` sends **`{imageUrl, aiModel, shouldTexture}`**. **`ultra` appears in `ImageTo3DPanel.test.tsx` but not in `ImageTo3DPanel.tsx`** (file-scoped check, R20). `meshy-t1`/`meshy-t2` → **0 repo-wide**. No `Cost:` line | G3,G4,G5 | **Partial** | missing | `inline-T1`; a test naming `ultra` for a component that lacks it is an **R11 case** — TASK-0066 must read its assertion body |
| **T1-04** | **FR-IMG-01/02** | **IMG-01 F3–F7; IMG-02 F1, F3–F6** | Must | Multi-view toggle; a-pose/t-pose; **model-dependent** aspect sets; ratio disabled under multi-view; per-model cost; **1–5** reference images | `ImageGenPanel.tsx` (112 lines, **1 commit since initial release**): only a model `Select` `:59-72` and `PromptEditor`. `:34` body = `{aiModel, prompt}`. **F3 is structurally impossible** — `:92` `setRefImageUrl([dataUri])` **replaces** the array and `ImageDropzone` is single-image, so max 1 with no way to add more. F1 omits spec'd costs (3/6/9/9; 3/6/9/**12**) | G3,G4 | **Declared-only** | missing | `inline-T1` |
| **T1-05** | **FR-GEN-03/05** | **GEN-03-F3, GEN-05-F3** | Must | Data URI **via `read_file_as_data_uri`**; non-images show **"not-allowed" cursor** + toast | **Two ingestion paths, different validation.** Dialog `ImageDropzone.tsx:52` → Rust `assets.rs:357`, which **rejects unsupported types** (tests `:1401`, `:1413`). **Drop path `:33-41` uses browser `FileReader`, never calls the command**, gated only by **filename** suffix (`:68-69`). A mislabelled file passes one path and is rejected by the other. `cursor-not-allowed` **absent** (`:111-113`) | G3,G4 | **Partial** | **misleading** — validation is bypassable by choosing to drag | `inline-T1`; **security-adjacent → cross-ref `meshyforge-security-review`** |

| **T1-06** | **FR-GEN-06** | **F3** + swallowed errors | Must | Upload button with `aria-label="Upload image"` | `ImageDropzone.tsx:122` labels the zone *"Drop image here or click to browse"*; **no control is labelled "Upload image"** (`Upload` icon `:8,:124` only). Worse, `handleOpenDialog`'s `catch` (`:56-59`) **swallows a genuine read failure and silently re-opens the OS picker**, and `useReadImageFile`'s `error`, `isReading`, `clearError` (returned `:58`) are **never consumed** by any caller — the hook's entire error surface is dead code | G3,G4 | **Partial** | **misleading** — a failed upload loops the user back to the picker with no explanation | `inline-T1` |
| **T1-07** | **FR-GEN-07** | **F2, F3, F4, F7** | Must | Auto-resizing textarea w/ counter; polycount slider 100–300,000; format group in `<fieldset>`; tooltip per control | `PromptEditor.tsx:38` = `className="min-h-24 resize-none"` — counter ✓ `:31`, `maxLength=600` ✓ `:25`, but **`resize-none` is the opposite of auto-resize**, so F2 and GEN-01-F1 ("up to 200px") both fail. `<fieldset>` absent from every GEN-07 consumer except MultiImage/PostProcess. Tooltips: **one `Tooltip` import in all of `src/`** — same root cause as **T6-08**, merge at synthesis | G4 | **Partial** | missing (minor) | `inline-T1` + merge T6-08 |
| **T1-08** | **FR-GEN-05** | **F6** + label element | Must | "Upload" button **always present** as keyboard-accessible alternative (DND-03) | `ImageDropzone.tsx:88-128` — once `previewUrl` is set the zone is **replaced by the preview**, leaving only "Remove image" (`:99-105`); the upload affordance is not *always* present. `:87` renders the field label as a bare `<span className="text-sm font-medium">`, **not** a `<Label htmlFor>` bound to a control (FRM-01). **F4/F5 are met and better than spec** — a real `<button>` `:108` gives the role and Enter/Space handling free, so the absence of a literal `role="button"`/`tabIndex={0}` is **not** a gap (R15) | G4 | **Partial** | missing (a11y) | `inline-T1` |
| **T1-09** | **FR-GEN-04** | **F6** | Should | Credit cost estimate displayed | **The best-implemented panel in the packet**: F1 ✓ `maxImages = 4` (`MultiImageUpload.tsx:29`), F2 ✓ thumbnails + remove `:44`, F3 ✓ over-limit toast `:38`, F4 ✓ `Primary (front view)` `:112`, F5 ✓ real param set (`MultiImagePanel.tsx:88,98,106,138` — textureResolution, decimationMode, removeLighting, seeded from settings). **Only F6 fails** — no `Cost:` line. A five-criterion Must feature turned on one Should | G4 | **Partial** | missing (minor) | `inline-T1` |
| **T1-10** | *pattern* | GEN-01-F12, GEN-03-F7, GEN-04-F6, IMG-01-F7, IMG-02-F6 | Must | Cost estimate shown before spend | `Cost:` exists in exactly **five** panels — `CreativeLabHeader.tsx:68`, `AnimationPanel.tsx:252-256`, `PostProcessPanel.tsx:309,436`, `PrintPanel.tsx:125,143`, `RiggingPanel.tsx:79` — and in **none** of TextTo3D / ImageTo3D / MultiImage / ImageGen. **Every panel touched by the Sept–Dec remediation waves shows a price; no generation panel ever has** — on flows costing 10–35 credits. Filed once as the pattern, not four times as instances | G4 | n/a | **misleading** (spend without notice) | `inline-T1`; feeds T5-12's pricing question without re-opening it |

---

## D. Per-feature verdicts (9 features, 69 criteria)

| Feature | Criteria | Failing | Verdict | One-line basis |
|---|---|---|---|---|
| FR-GEN-01 Text→3D | 15 | **9** | **Declared-only** | 67-line panel, 4-field body; F1 ✓-partial, F2 ✓, F10 ✓, F13 ✓, F14 ✓ |
| FR-GEN-02 Refine | 12 | **11** | **Declared-only** | No UI at all; types + hook only |
| FR-GEN-03 Img→3D | 7 | **4** | **Partial** | F1 ✓ F2 ✓ (via dropzone) F3 ✓ on dialog path only |
| FR-GEN-04 Multi-image | 6 | **1** | **Partial** | 5 of 6 correct — the packet's benchmark |
| FR-GEN-05 Dropzone | 6 | **2** | **Partial** | F2 exact `border-accent bg-accent/10` ✓; F4/F5 met by native `<button>` |
| FR-GEN-06 OS dialog | 3 | **1** | **Partial** | F1 ✓ `openFileDialog` `:45`; F2 ✓ `readFileAsDataUri(path)` `:52` |
| FR-GEN-07 Shared controls | 7 | **4** | **Partial** | F1 ✓ 4 models `ModelSelector.tsx:21-26`; F5 ✓ settings defaults; F6 ✓ `<Label>` |
| FR-IMG-01 Text→image | 7 | **5** | **Declared-only** | F1 ✓ F2 ✓ only |
| FR-IMG-02 Image→image | 6 | **5** | **Declared-only** | Mutation wired `:49`; 1–5 refs impossible |

**Zero `Complete`; but also zero `Absent` features** — every feature has a working core, and the gaps
are breadth-of-fields rather than missing endpoints. **Distinct failing criteria for this packet are not
published** — the recount was attempted three times and the total moved with the tokenisation (see
`feature-completeness-2026-12-28-synthesis.md` §A). Earlier figures here read "42 of 69 (0.61)" then
"39 of 69 (0.565)"; both are withdrawn as parser-dependent. **What is measured and stable:** 10
finding rows, 15 FR-GEN-01 criteria, and `T1-10` contributing one criterion (`IMG-02:F6`) found in no
other row. To make this countable, restate each Criterion cell as comma-separated full ids
(`GEN-01-F3, GEN-01-F4`), never `F3–F9` under a shared feature label.

## E. G5 and supersession

**R21 check on TC-GEN/TC-IMG:** `ImageTo3DPanel.test.tsx` references `ultra` for a component with no
`ultra` control, and `RiggingPanel.test.tsx:114` / `AnimationPanel.test.tsx:159` assert exact cost
strings for panels that do render them — so the assertion-substitution risk here is concentrated in
**ImageTo3D**, and TASK-0066 must read that body rather than trust its title.

**R14 / R6 dedupe:** the TASK-0017 wrong-endpoint risk is **closed and not re-filed**. TASK-0011
(Resize fields), TASK-0023 (six POST/PRINT fields) are pass-7 territory. FR-CLAB-07-F1
`candidate_ids` remains a recorded TODO (`§6`). Nothing here duplicates CC-01…07, T3, T4, T5 or T6
except **T1-07 ↔ T6-08** (tooltips), flagged for merge.

**R16 reverse drift:** `TextTo3DPanel.tsx:68` ships a **"Generate Preview"** label and
`mode: 'preview'` — a **deliberate preview/refine split** whose refine half was never built. The
string and the mode discriminant exist in code with no UI counterpart; `UI_UX`/FRD do describe
FR-GEN-02, so this is *incomplete* rather than *undocumented* — recorded so synthesis does not
mistake the hardcoded `'preview'` for a design decision.

## F. NOT RUN register (R5)

| Item | Reason |
|---|---|
| Real Meshy API acceptance for GEN-01..04, IMG-01..02 | Requires a live key; only mocked `invoke` exercised |
| `read_file_as_data_uri` on a genuinely mislabelled file via the dialog path | Rust unit tests cover rejection; the OS picker was not driven |
| Actual credit deduction vs the FRD's stated 10/15/20–35 figures | Needs live account; note `FR-POST-03-F3` prices Convert at "1 credit", relevant to deferred T5-12 |
| Multi-view / aspect-ratio request bodies | Fields never sent, so server behaviour unverifiable |
| `ImageTo3DPanel.test.tsx` `ultra` assertion body | Deferred to TASK-0066 per R11 |

## G. Cross-cutting observations (one line each, R9)

- **Type layer runs ahead of the form layer** — G1/G2 built completely, G3 not; the inverse of the usual drift, and it makes `ipc-parity` scripts structurally blind to this class.
- **Remediation is per-file, not per-packet** — see §H.
- **A single shared component (`ImageDropzone`) propagates two defects** (T1-05 validation, T1-06/T1-08 affordance) across GEN-03/05/06 and IMG-02 — high fix-leverage, low fix-cost.

## H. Summary and the method correction

**Ten findings, four `misleading`.** The packet is **not** a verification pass — it is the densest in
the programme by criterion-failure rate — **the exact figure is not published**, since three faithful
recounts disagreed (see §D and synthesis §A); T4 = 40 and T5 = 21 are the stable comparators. What is
established is the *shape*: 10 finding rows against 69 criteria, with single rows spanning up to 12
criteria (`T1-01`, all of FR-GEN-02).

**My pass-5 conclusion was wrong, and I recorded it as a correction rather than quietly dropping it.**
Pass 5 §H asserted gaps track **spec precision** and that GEN/IMG would be light *because* their
criteria are unusually precise. They are precise — and the packet came back the worst yet. The
evidence instead supports **pass 4's original instinct at the right granularity**: what predicts
coverage is whether a commit whose *purpose* was feature-completeness for that specific file ever
happened. `MultiImagePanel` (expanded by name in `958bd8c`) = 5/6. `ImageGenPanel` (never touched
since `6b83adc`) = 1/6. Spec precision had nothing to do with it.

**Also worth naming: a metric problem for synthesis.** Counting *findings* understates broad,
shallow gaps — T6 filed 11 narrow ones and looked sparse (0.107) while this packet filed 10 that each
span up to 12 criteria. Synthesis should rank by **failing-criterion count weighted by severity**, not
finding count, or it will invert the real priority order.

**Recommended remediation shape (for TASK-0065, not decided here):** one feature-completeness pass
over the four generation panels sharing three components — `ImageDropzone` (validation + affordance),
the cost-estimate pattern, and the collected-fields bodies — rather than four separate tickets.
T1-01 (Refine) is the only genuinely new surface and should be scheduled on its own.


