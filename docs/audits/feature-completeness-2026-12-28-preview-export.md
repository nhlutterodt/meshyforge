# Feature Completeness — Pass 3: Preview & Export

## Document Metadata

| Field | Value |
|---|---|
| **Project** | MeshyForge — AI 3D Asset Studio |
| **Document Type** | Audit report (sweep T5, pass 3 of the sequential plan) |
| **Version** | 1.0.0 |
| **Date** | 2026-12-28 |
| **Baseline** | `fe52f46` (main) |
| **Charter** | v1.1.0, rules R1–R17 |
| **Ledger** | TASK-0062 |
| **Scope** | FR-PREV-01–04 (19 criteria) + FR-EXP-01–05 (24) = **43**; 23 unique TC-IDs; **plus** the undocumented FR-PREV-05 surface found at step 0 |
| **Type** | Read-only. No source or planning doc modified. |

**Tests run:** `npx vitest run` over `components/export`, `AssetPreview3D.test.tsx`,
`useViewportControls.test.tsx`, `useConvertAssetLocal.test.tsx`, `useExportAsset.test.tsx` →
**5 files / 59 tests passed**, 19.5 s. As in every prior pass, that number is **not** evidence
of completeness — §E shows 6 of those tests exercising a component nothing imports.

**Step 0 (boundary exception, recorded):** this pass also re-audited pass 1's findings against
all 26 ADRs, because R14 had only been applied forward. Result: **CC-04 withdrawn** (declared
"not built, offered" at ADR-0025 `:149-152`), **CC-06 re-opened** (ADR-0004 §Decision `:195-197`
mandates `ProviderError`/`MeshyError` variant parity, which pass 1 never tested, and its own
enumeration pattern missed tuple variants), **CC-01/03/07 survive**. Recorded in
[crosscutting.md](feature-completeness-2026-12-28-crosscutting.md) §M. The exception to R9 is
deliberate: leaving three known over-claims published until synthesis is worse than a pass
editing a report it does not own.

---

## A. Supersession register (R14, built before the inventory)

### A.1 Declared omissions — **not** filed

| Source | Declared |
|---|---|
| ADR-0025 `:126-133` | local conversion is **geometry-only**; no axis/unit conversion (STL may lie down in slicers); engine is now self-owned code |
| ADR-0025 `:149-152` | **no UI surface** for `verify_asset_files` or the conversion ledger; no download-time SHA-256 manifest; no OBJ `.mtl` carry-over |
| ADR-0019 `:127-130,145` | ND-10 two-artefact pairing (resolved by ordering); ND-1 content hash |
| Baseline ND-3 | embedding exists but **must not be relied on** to survive a round-trip |
| Baseline ND-4 / ND-5 | 3MF/USDZ and STL/OBJ embedding not built (carriers unverified / no container) |
| Baseline **ND-7** | **no blocking gate on export** — "inform, never block". Any recommendation here must not block a delivery |
| Baseline ND-9 | dismissible disclosure note deferred pending jurisdiction |
| ADR-0010 `:145-146` | loop-mode inference from library `category` deferred pending ADR-0011 metadata |
| ADR-0007 `:152-154` | two frontend code paths (immediate copy vs convert-then-copy) accepted |
| TASK-0014 / -0015 | `status: blocked` — net-new capability, not implementation debt |

### A.2 Mechanisms superseded — score on intent

| Criterion | FRD literal | Governing ADR | Scored |
|---|---|---|---|
| **FR-PREV-01-F3** | `scene.clone(true)` (VP-06) | ADR-0010 `VP-17`: `Object3D.clone` leaves a cloned `SkinnedMesh` bound to the **original** bones so it never deforms | **Superseded — code is correct.** `AssetPreview3D.tsx:23,60` uses `SkeletonUtils.clone`; a literal read of F3 would report a violation |
| **FR-EXP-03-F2/F3** | availability from `file_paths` only | ADR-0025: a locally convertible format **is** selectable; Follow-ups `:144-148` say to amend F2/F3 | **Superseded**, and `ExportDialog.tsx:253-255` cites the ADR in a comment |
| **FR-EXP-01-F4** | copy "This format was not generated. Re-generate…" | ADR-0025 changed the semantics | **stale spec copy** → `doc-sync`, not a code defect |
| FR-PREV-02 / FR-PREV-04 | pointer-drag + 20-cycle memory | UI/UX §13.2 and test_plan §9.3 item 3 classify these **manual** | `NOT RUN` with that citation |

### A.3 Trap noted

ADR-0025's "no OBJ `.mtl`" applies to **local conversion only**. Provider-side "OBJ + MTL"
(FR-CLAB-03-F3, pass 2) is a different path and stays `NOT RUN`. Not conflated here.

## B. Inventory

43 criteria: PREV-01 ×8, PREV-02 ×5, PREV-03 ×3, PREV-04 ×3, EXP-01 ×6, EXP-02 ×5, EXP-03 ×5,
EXP-04 ×4, EXP-05 ×4. Plus **FR-PREV-05**, which has **no criteria anywhere** (§D).


---

## C. Findings

| ID | Feature | Criterion | Pri | Expected | Actual (`file:line`) | Gate | Verdict | Severity | Route |
|---|---|---|---|---|---|---|---|---|---|
| **T5-01** | **FR-EXP-02** | **F1–F5** | Must | Ctrl/Cmd+Click multi-select; batch dialog with directory picker; `Exporting {N}/{total}…`; skip missing formats with warning; success toast | **Feature absent.** No `selectedIds`, `multiSelect`, or `batchExport` anywhere in `src/`. The only `ctrlKey`/`metaKey` handling is the `Cmd/Ctrl+K` command palette (`useKeyboardShortcuts.ts:15`), unrelated to selection. `ExportProgress.tsx` — the F3 component — has **zero production importers** (charter W4) | G3,G4 | **Absent** | missing | `inline-T1`, needs a task |
| **T5-02** | **FR-PREV-02** | **F3** | Must | `maxPolarAngle={Math.PI * 0.9}` prevents orbiting below ground (CAM-04) | **Zero occurrences of `maxPolarAngle` in all of `src/`.** `OrbitControls` at `AssetPreview3D.tsx:186-196` lists every prop explicitly with no spread, so the absence is real rather than hidden. The camera can go under the floor while `ContactShadows` sits at `y = -1.2` (`:184`), producing a visibly wrong view | G4 | **Absent** | missing | `inline-T1` — one prop |
| **T5-03** | **FR-PREV-04** | **F2** | Must | `gl.dispose()` in Canvas `onUnmounted` (MEM-01) | **Zero occurrences of `.dispose(` (excluding `scope.dispose()` in an unrelated file) or `onUnmounted` in `src/`.** `Canvas` at `:161-167` sets no `onCreated`/`onUnmounted`; only `useGLTF.clear` runs (`:65-69`). WebGL contexts leak across open/close — and IEP 5.7's 20-cycle check has **never been run**, so nothing measures it | G4 | **Partial** | missing | `inline-T1` + IEP 5.7 stays `NOT RUN` |
| **T5-04** | **FR-EXP-05** | **F1,F2,F3** | Should | `get_storage_usage` sums the assets directory; render via `formatFileSize()`; refresh after download and delete | **All three fail, on both sides.** The command returns `COUNT(*)`, not bytes (`commands/assets.rs:293` comment "Get the count of downloaded assets"); it has **zero production callers** (pass 1 §C); `formatFileSize` has **zero production references**; `StatusBar.tsx:17` is `const storageUsage = 0;`. F4 *does* pass — the `HardDrive` icon is at `:34` | G1,G3,G4 | **Partial** | **misleading** (renders "0 assets") | `inline-T1`, **PR-05 both sides**. On record since perf audit P-03 (2026-11-08), never tasked |
| **T5-05** | **FR-EXP-04** | **F1,F2,F3** | Must | Platform-specific label; call `reveal_in_file_manager`; `aria-label` matching the label | **3 of 4 fail, not 1.** `AssetDetail.tsx:250-253` is `<Button variant="ghost">` with **no `onClick` and no `aria-label`**, labelled just "Reveal" — F1 requires "Reveal in Finder"/"…Explorer"/"…File Manager". F4 (`FolderOpen`) passes. The command is registered and tested but has zero callers | G3,G4 | **Declared-only** | **misleading** | `inline-T1`. **Merged with pass 1 CC-01** per charter §7.7 — one finding, not two |
| **T5-06** | **FR-EXP-03** | **F4,F5** | Must | Radio buttons (single) / checkboxes (batch); group in `<fieldset>` + `<legend>` (FRM-07) | `ExportDialog.tsx:245-268` uses a **`<Select>` dropdown**. No `fieldset`/`legend` in this file — though the correct pattern already exists at `MultiImagePanel.tsx:409-425` and `PostProcessPanel.tsx:283-300,410-427`, so the fix has an in-repo precedent | G4 | **Partial** | missing (a11y) | `inline-T1` |
| **T5-07** | **FR-EXP-03** | **F3** | Must | Unavailable formats disabled **with tooltip** (UI/UX FRM-05) | A native **`title` attribute** (`:262`), not the shadcn `Tooltip` component — and `ExportDialog.test.tsx:163` pins it: `toHaveAttribute('title', 'Not generated for this asset')`. Intent arguably met, but the assertion makes correction fail the suite. **Judgement recorded rather than auto-failed** | G5 | Partial | Info | `inline-T1` + `doc-sync` to settle intent |
| **T5-08** | **FR-EXP-01** | **F1** | Must | Dialog with **format radio buttons** and a file path picker | Same `<Select>` substitution as T5-06. `ExportDialog.test.tsx:136` names it outright: `'opens with format selection **dropdown** and Export button visible'` — the test title encodes the deviation, the R2 class exactly. F2 ✓ (`save()`), F3 ✓, F5 ✓, F6 ✓ | G5 | **Partial** | missing | `inline-T1` |
| **T5-09** | **FR-PREV-03** | **F3** | Must | Fallback text *"Unable to load 3D preview. Showing thumbnail instead."* | Two different strings instead: `"3D preview unavailable."` (`AssetPreview3D.tsx:153`) and `"No downloaded 3D model is available."` (`:145`). No test asserts the spec copy. F1 partial (generic `ErrorBoundary`, not a `CanvasErrorBoundary` — 0 occurrences repo-wide, though it does contain and render the fallback, tested at `:214`); F2 ✓ | G4 | **Partial** | missing (minor) | `inline-T1` |
| **T5-10** | **FR-PREV-01** | **F8** | Must | Text below canvas: type, AI model, **polycount**, texture status (3D-A11Y-03) | Met elsewhere, not below the canvas: `AssetDetail.tsx:173-176` shows `aiModel`, `:157` a `PBR` badge. **`AssetRow` has no `polycount` field at all**, so that part is unrepresentable — same structural class as pass 2's missing `endpoint` | G1,G4 | **Partial** | missing (a11y) | `inline-T1`; needs a read-model field |
| T5-11 | FR-PREV-01 | F6,F7 | Must | `Canvas` has `aria-label="3D preview of: …"` and `role="img"` | Both sit on the **wrapper `<div>`** (`:156-160`), not the `Canvas`, and copy is `"Interactive 3D preview of …"`. An `<canvas>` is a poor `role="img"` host, so the code's placement is arguably **better than the spec** — but it diverges from 3D-A11Y-01/02 as written | — | Partial | Info | `doc-sync` (spec is the weaker text) |
| **T5-12** | **FR-EXP-01/03** | *(ADR-0007 requirement, no `F` row)* | Must | ADR-0007 §Negative `:155-159`: on-demand convert may spend credits, so it *"should be clearly priced/labeled in the UI (e.g., showing Convert's credit cost) … so it isn't a surprise charge"* | `ExportDialog.tsx:285` says *"uses a Convert credit"* and `:290` *"credit and will export automatically once ready"* — **no number anywhere in the dialog.** Precedent exists: `creativeLabConfig.ts` carries explicit `prototypeCredits`/`buildCredits`, and TASK-0023 added dynamic credit labels to PostProcess/Rigging/Animation | G4 | **Partial** | **misleading** (unpriced spend) | `inline-T1` — **deferred to Wave 4 by owner decision 2026-12-28** |

## D. Reverse drift (R16) — code and tests with no design document

Found by asking what exists that no doc specifies, not only what is missing.

| ID | What exists | Evidence nothing specifies it | Route |
|---|---|---|---|
| **RD-1** | **An entire fifth preview feature** — animation playback: Play/Pause, clip selector, Loop/Once, `frameloop` policy (`AssetPreview3D.tsx:199-234`, `useViewportControls.ts:146`) | **`FR-PREV-05` has 0 mentions in the FRD**, yet ADR-0010 §Follow-ups `:137` instructs `doc-sync` to add exactly that entry | `doc-sync` |
| **RD-2** | Rules **`VP-15`/`VP-16`/`VP-17`** implemented and cited by name | **0 mentions in `UI_UX_Documentation.md`.** Tests assert against them: `AssetPreview3D.test.tsx:324` ("…not `Object3D.clone` (**VP-17**)") and `:356` ("…switches to always (**VP-16**)") | `doc-sync` |
| **RD-3** | The on-demand **"Generate & Export"** affordance (`ExportDialog.tsx:260-290`; tested `:176,:260,:276`) | ADR-0007 `:162-167` says the FRD "should gain a note under FR-EXP-01 that the on-demand-convert path is an approved enhancement". **0 matches** for `on-demand` / `Generate & Export` / `approved enhancement` in the FRD | `doc-sync` |
| **RD-4** | Rule **`VAL-07`** (path canonicalisation/validation) | Proposed by **both** ADR-0007 `:165-166` and ADR-0019; **0 occurrences in `coding_standards.md`** | `doc-sync` |

**Consequence for this audit's own method.** RD-1 and RD-2 mean the 43-criteria scope is
*smaller than the real preview surface*. A completeness check driven by the FRD is structurally
blind to anything specified only in an ADR — including work this pass found to be **correct and
well tested**. That is the strongest argument yet for R16 and R17 being mandatory per pass
rather than a synthesis-time afterthought.

---

## E. G5 evidence — assertion bodies, not labels (R11)

**1. Six green tests for a component nothing imports.** `ExportProgress.test.tsx:21-54` has 6
tests — *"shows the file name and current/total count"*, *"renders the percentage derived from
current/total"*, *"shows 0% when total is zero"*, *"shows the completion state…"* — all passing.
`ExportProgress` has **zero production importers**. Charter W4, quantified: test count is not
coverage.

**2. The substitution is written into the test's own title.**

```js
// ExportDialog.test.tsx:136
it('opens with format selection dropdown and Export button visible', () => {
  expect(screen.getByLabelText('Format')).toBeInTheDocument();
```

FR-EXP-01-F1 and FR-EXP-03-F4 require **radio buttons**; the test names the replacement
("dropdown") and asserts a label lookup a `<Select>` satisfies. Same self-documenting pattern as
`TaskCard.test.tsx:86` and `AssetGrid.test.tsx:177`.

**3. An assertion that fails if the spec is followed.**

```js
// ExportDialog.test.tsx:161-163
const fbxOption = await screen.findByRole('option', { name: 'FBX' });
expect(fbxOption).toHaveAttribute('aria-disabled', 'true');
expect(fbxOption).toHaveAttribute('title', 'Not generated for this asset');
```

`findByRole('option')` can only match a listbox, never a radiogroup, and `title` pins both the
native-tooltip substitution (T5-07) and the stale copy. Correcting either breaks a passing test —
which is precisely how these survive.

**4. Genuine, correct G5 — recorded so the report is not skewed.** `ExportDialog.test.tsx` has
19 tests and the ADR-0025 paths are covered honestly:

```
:311  keeps a locally convertible format selectable and a remote-only one disabled
:377  prefers GLB as the local source when several primary files exist
:410  does not treat a remote URL or a role-keyed file as a local conversion source
:433  offers nothing local while the catalog is unavailable
:445  routes a local conversion failure through the error catalog and exports nothing
```

`:410` and `:433` matter most: they assert **fail-closed** behaviour on the untrusted
`file_paths` boundary rather than happy-path output. `:201` asserts the export toast verbatim,
and `AssetPreview3D.test.tsx:179` genuinely proves the 2–15 clamp defined at
`useViewportControls.ts:14-15`. Those pass honestly.

## F. Per-feature verdict roll-up

| Feature | Pri | Verdict | Failing criteria |
|---|---|---|---|
| FR-PREV-01 Preview GLB | Must | **Partial** | F8 (polycount unrepresentable); F6/F7 placement+copy (spec arguably wrong, T5-11) |
| FR-PREV-02 Camera controls | Must | **Partial** | **F3 `maxPolarAngle` absent**. F1 ✓ F2 ✓ F4 ✓ F5 `NOT RUN` |
| FR-PREV-03 Thumbnail fallback | Must | **Partial** | F3 copy; F1 naming. F2 ✓ |
| FR-PREV-04 Memory cleanup | Must | **Partial** | **F2 `gl.dispose()` absent**. F1 ✓ F3 ✓ (verified `routes.tsx:188`) |
| FR-EXP-01 Single export | Must | **Partial** | F1 radio buttons; F4 stale copy. F2 F3 F5 F6 ✓ |
| **FR-EXP-02 Batch export** | Must | **Absent** | F1–F5 all |
| FR-EXP-03 Format selection | Must | **Partial** | F4, F5 fail; F3 judgement. F1 ✓ (all six formats, `meshy-types.ts:42`) F2 ✓ superseded-and-verified |
| FR-EXP-04 Reveal | Must | **Declared-only** | F1, F2, F3 fail; F4 ✓ |
| FR-EXP-05 Storage usage | Should | **Partial** | F1, F2, F3 fail **on both sides**; F4 ✓ |

**Zero Complete, nine Partial-or-worse** — the weakest packet so far by feature count, and the
one with the most `misleading` items relative to size (T5-04, T5-05, T5-12).

---

## G. NOT RUN register (R5)

| Item | Reason |
|---|---|
| FR-PREV-02 F5 (Canvas not focusable) | No assertion anywhere; needs a rendered-DOM `tabIndex` check |
| FR-PREV-04 memory growth (IEP 5.7, 20 open/close cycles) | Manual gate per UI/UX §13.2 and test_plan §9.3 item 3; **never run**. T5-03 makes this materially riskier, not less |
| FR-EXP-01 F2 / FR-EXP-02 F2 native dialogs | `save()`/`open()` are OS-level; mocked in tests |
| FR-EXP-03 F1 whether the provider really returns all six formats | needs a live task |
| Local conversion validity on real provider files | `convert/*` is tested against synthetic GLB/OBJ/STL fixtures (`convert/tests.rs`, `glb.rs:424`), not real downloads |

## H. Quality observations

Recording what is right, since the goal is a quality product and a report of only defects is
less useful than an accurate one.

- **`meshy-types.ts:623-629`** — *"Rust is the source of truth: the frontend never hard-codes
  which formats convert"*, with a mirrored `FormatInfo`. The ADR-0025 registry is respected on
  both sides instead of duplicated — the direct opposite of the pass-2 `ErrorToast` disease.
- **`api.rs:2400` `download_asset_inner_keeps_the_previous_file_when_a_redownload_is_corrupt`** —
  a redownload that turns corrupt cannot destroy a good local file. Adversarial thinking inside
  the test suite, and uncommon.
- **`ExportDialog.tsx:72`** — the `localConversion` role key is ordered **last on purpose**, so a
  geometry-only file can never silently shadow a real provider artifact. Deliberate and commented.
- **ADR-0025's disclosure requirement is met** — `:283-287` tells the user materials, textures,
  rigs and animations are not carried over **before** they commit, exactly as `:126-128` asks.
- **`AssetPreview3D.tsx:58-59`** explains *why* `SkeletonUtils.clone` is required (skinned meshes
  stay bound to original bones otherwise). The VP-17 rule may be undocumented, but the reasoning
  survives in the code.

## I. Leads and summary

**Handed on:** `AssetRow` needs a `polycount` field — the third missing read-model field in two
passes (after `ActiveTask.endpoint`, `ActiveTask.credits`); synthesis should recommend a single
pass over the read models rather than three separate patches. `AssetDetail.tsx` is **T4's file**
yet holds T5-05's button, so the CC-01 merge must happen at synthesis per charter §7.7.
`constants.ts` and `useRecoveryStatus` stay with pass 5.

**Totals: 12 findings (T5-01…T5-12) + 4 reverse-drift items (RD-1…RD-4).** One whole Must-Have
feature absent (batch export), three `misleading`, and T5-12 **deferred to Wave 4 by owner
decision on 2026-12-28** rather than pulled forward — recorded with that provenance so nobody
re-litigates it during synthesis.

**Method note.** R14 and R15 both earned their keep here. Four criteria a literal reading fails
came out superseded or correctly absent only after reading the ADRs and the control's explicit
prop list. And step 0 caught **an error I had just written myself** — I asserted the
`verify_asset_files` guard "runs on the download/convert path". It does not: that guard lives in
`api.rs:245-292`, while `verify_asset_files_inner` (`conversions.rs:563`) has no production
caller at all. Checking my own claim before leaving it in is the entire point of R15, and the
correction is in crosscutting §M rather than quietly overwritten.
