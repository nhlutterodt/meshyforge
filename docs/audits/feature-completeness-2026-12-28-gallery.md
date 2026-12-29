# Feature Completeness — Pass 4: Gallery, Preview Grid & Tagging

## Document Metadata

| Field | Value |
|---|---|
| **Project** | MeshyForge — AI 3D Asset Studio |
| **Document Type** | Audit report (sweep T4, pass 4 of the sequential plan) |
| **Version** | 1.0.0 |
| **Date** | 2026-12-28 |
| **Baseline** | `fe52f46` (main) |
| **Charter** | v1.1.0, rules R1–R20 |
| **Ledger** | TASK-0061 |
| **Scope** | FR-GAL-01–10 (57 criteria) + FR-TAG-01–04 (21) = **78**; 41 unique TC-IDs |
| **Type** | Read-only. No source or planning doc modified. |

**Tests run:** `npx vitest run` over `components/gallery`, `useAssets`, `useUpdateTags`,
`useToggleFavorite`, `useUpdateNotes`, `useDeleteAsset`, `useAllTags` → **13 files / 75 tests
passed**, 14.75 s. §E shows at least four of those asserting a substitution.

---

## A. Step 0 — R18 reconciliation of the prior audits

The perf audit's status table was inherited by this programme's own charter (W3 cites it). Re-verified
row by row, each with a token- and file-scoped query (R20) and no `-First` cap (R19):

| Row | Audit says | Verified on `fe52f46` | Evidence |
|---|---|---|---|
| P-02 gallery not virtualized | Open | **Open** ✓ | `@tanstack/react-virtual` still absent from `package.json`; no virtualizer in `AssetGrid.tsx` |
| P-03 storage usage | Open | **Open** ✓ | `StatusBar.tsx:17` is still `const storageUsage = 0;` |
| **P-04** "`delete_asset` is DB-only; no file removal" | Open | **Premise stale** | `assets.rs:278` *"its record, its tag links, AND the managed files it owns"*; `managed_asset_files` at `:766`; tests `delete_asset_inner_removes_managed_files`, outside-root refusal, directory refusal, already-gone tolerance, idempotent re-delete. **The orphan-sweep half remains unverified** — `orphan`/`sweep` hits are all recovery/migration-related, no startup directory sweep found, but that needs its own scoped check before claiming |
| **P-09** "Zero `Semaphore` in `src-tauri/src`" | Open | **RESOLVED** | `app_state.rs:37,133` `download_permits: Arc<Semaphore>::new(MAX_CONCURRENT_DOWNLOADS)`, threaded at `api.rs:257,370,387,422,557`, referenced `tracker.rs:386` |
| **P-12** `get_all_assets`/`search_assets` lost callers | Open | **RESOLVED by retirement** | `get_all_assets`: **0** in `lib.rs`, **0** in `tauri.ts`. `search_assets` appears only as a substring of `search_assets_page` — `-SimpleMatch` counting misled until the line was read (R19) |

**Three of five "Open" statuses are wrong.** Consequence: the perf audit's Tier-3 open list
should not be used for planning until corrected → `doc-sync`.

**Two charter attributions corrected:**
- **Virtualization** is required by **FR-GAL-01-F4 *and* FR-GAL-06-F1–F4**. Charter W3 attributed
  it to FR-GAL-06 only. **Two features fail it, not one.**
- **Context menu** is required by **FR-GAL-02-F4 *and* FR-GAL-08-F1** ("Delete is accessible via
  context menu **and** asset detail panel"). CC-07 attributed it to GAL-02 only.

**And one of my own planning errors, caught before it became a finding:** a grouped per-file count
implied `formatCredits` was a dead export. It is live at `CreditBalance.tsx:7,29`. The real
finding is narrower — `AssetDetail.tsx:171` renders raw `{asset.consumedCredits}` without it. This
is now charter **R20**.

## B. Supersession register

**Retired command names — authority is the paging refactor + `DAT-01`, not an ADR** (which is
why R18 exists):

| Criterion | FRD names | Actual |
|---|---|---|
| GAL-01-F2 | `get_all_assets` | retired → `list_assets_page` (`useAssets.ts:51,83`) |
| GAL-03-F3 | `search_assets` | retired → `search_assets_page` (`useAssets.ts:44`) |
| GAL-04-F3 | `search_assets(query, tag)` | same |
| GAL-05-F3 | `get_all_assets` or `search_assets` | both retired |

All four scored on **intent**, not literal command name.

**Declared — not filed:** ADR-0020's idempotent-no-op deviation (recorded in TASK-0043's own note);
ADR-0018's production-inert rights (`tier=unknown` ⇒ every asset derives NOASSERTION, so a green
rights suite ≠ established rights); ND-8 `null` = pre-baseline; ADR-0022 single-command capture;
P-11 offset-paging shift (open **by design**, ADR territory).


---

## C. Defect-class battery (standing pre-step, run before the walk)

Repo-wide counts in `src/components/gallery/*.tsx`, each untruncated and file-scoped (R19, R20):

| Token | Hits | Meaning |
|---|---|---|
| `role="grid"` | **0** | GAL-01-F5 (SEM-09) fails |
| `aria-pressed` | **0** | GAL-09-F6 fails |
| `auto-fill` / `minmax` | **0** | GAL-01-F1 (RES-02) fails — `AssetGrid.tsx:31,55` uses fixed `grid-cols-2 md:3 lg:4` |
| `focus-visible` | **0** | GAL-02-F5 (KBD-03) ring fails |
| `onKeyDown` | 3 → **none in `AssetCard.tsx`** | GAL-02-F6 (KBD-06) fails; `AssetDetail.tsx:203` is the tag input, unrelated |
| `tabIndex` | 4 → `AssetCard.tsx:27` only | card focusable ✓, but no ring |
| `DropdownMenu` / `onContextMenu` | **0 in `AssetCard.tsx`** | GAL-02-F4 **and** GAL-08-F1 fail (CC-07) |
| `AlertDialog` | **0** — `AssetDetail.tsx:262` uses `Dialog` | GAL-08-F2 names a component not used (minor; TASK-0043 documented `DialogClose` lacking `asChild`) |

**The battery surfaced every high-severity gap in this packet before the criterion walk began** —
the empirical case for making it a standing pre-step.

## D. Findings

| ID | Feature | Criterion | Pri | Expected | Actual (`file:line`) | Gate | Verdict | Severity | Route |
|---|---|---|---|---|---|---|---|---|---|
| **T4-01** | **GAL-06 + GAL-01** | 06-F1–F4, **01-F4** | Must | >100 assets windowed via `@tanstack/react-virtual`, overscan 5, stable keys | **Two features fail this, not one** (attribution corrected in §A). Dependency absent; `AssetGrid.tsx:54-59` renders every loaded page in one `ScrollArea`; `AssetGrid.test.tsx:177` asserts *"without virtualization"* and `:190` that `data-virtual` is null | G3,G4,G5 | **Absent** | missing | **Recorded as P-02** → ownership task only |
| **T4-02** | **GAL-02 + GAL-08** | 02-F4, **08-F1** | Must | Right-click context menu (`DropdownMenu`) with export/tag/delete/reveal; delete via menu **and** panel | No `onContextMenu`, no `DropdownMenu` in `AssetCard.tsx`. `AssetCard.test.tsx:97` is titled *"does not crash on right-click and remains focusable **for context menu integration**"* — asserting the absence of a crash while its own title admits the feature is pending | G4,G5 | **Absent** | missing | `inline-T1`. CC-07 reattributed to **two** criteria |
| **T4-03** | **FR-GAL-10** | **F5, F8** | Must | Action buttons **Remesh, Retexture, Rig, Animate, Convert, Resize** + Export, Delete; navigate pre-selected | `AssetDetail.tsx:243-257` renders **only** Favorite, Export, Reveal, Delete. **All six post-processing buttons absent**, so F8 cannot exist. The panels and `AssetTaskPicker` already exist — missing wiring, not missing capability | G3,G4 | **Absent** | **misleading** — the detail panel is the documented entry point to post-processing | `inline-T1` |
| **T4-04** | **FR-GAL-10** | **F9** | Must | Texture thumbnails: base color, metallic, normal, roughness, emission | Absent. `AssetRow.texturePaths` exists and `:157` shows a `PBR` badge, but no thumbnails render. **Every fixture sets `texturePaths: []`** (`AssetCard.test:39`, `AssetDetail.test:36`, `AssetGrid.test:68`, `AssetPreview3D.test:138`) — the path is never exercised | G4,G5 | **Absent** | missing | `inline-T1` + fixture gap for TASK-0066 |
| **T4-05** | **FR-GAL-10** | **F1** | Must | Preview with **format tabs** (GLB, FBX, OBJ, STL, USDZ) | No tabs. `AssetPreview3D.tsx:142` reads `filePaths.glb` only. `AssetDetail.test.tsx:86-87` shows filenames as **text** — a file list, not a switcher that re-renders | G4 | **Partial** | missing | `inline-T1` |
| **T4-06** | **FR-GAL-05** | **F1, F3** | Must | Sort `Select` with two options, passed to the query | **No sort control exists** in `gallery/`. `AssetGrid` takes only `searchQuery`/`activeTag`; order is hard-wired newest-first (`AssetGrid.test.tsx:155`). F2 ✓ | G3,G4 | **Absent** | missing | `inline-T1` |
| **T4-07** | **FR-TAG-03** | **F1,F3,F4,F5,F6** | Must | ID in `font-mono` + Copy button; credits via `formatCredits()`; booleans as check/x icons; distinct label/value classes | **Five of six fail.** No ID row and no copy button in `AssetDetail.tsx`. `:171` renders raw `{asset.consumedCredits}` — `formatCredits` is live but only at `CreditBalance.tsx:7,29`. `:157-159` uses **text badges**, not check/x icons. `:164` applies one `text-sm text-text-secondary` to labels and values alike | G1,G4 | **Partial** | missing | `inline-T1`; badge-vs-icon is a judgement, recorded not auto-failed |
| **T4-08** | **FR-TAG-02** | **F1, F2** | Must | Auto-resize to 200px; **save on blur, debounced 500 ms** | `AssetDetail.tsx:221-230`: fixed `min-h-20`, no auto-resize; save is an explicit **"Save Notes" button** — **no `onBlur`, no debounce**. A deliberate substitution; the specified mechanism is absent | G4 | **Partial** | missing (spec deviation, arguably better UX) | `inline-T1` or `doc-sync` |
| **T4-09** | **FR-TAG-01** | **F2, F5, F6** | Must | Badges with a remove **button**; `aria-label="Tag: {name}. Press to remove."`; `animate-in …duration-200` | `AssetDetail.tsx:188-196` renders a clickable **`<Badge>`** with a literal `×` glyph — not a button, no `aria-label`, **no keyboard path to remove a tag**. F6 animation classes absent. F1 ✓ `:203-208`, F3 ✓ | G4 | **Partial** | missing (a11y) | `inline-T1` |
| **T4-10** | **FR-GAL-09** | **F5, F6** | Must | `aria-label="Toggle favorite"`; `aria-pressed={isFavorite}` | `AssetCard.tsx:51` uses a **dynamic** label instead of the spec string — defensible, arguably better; **`aria-pressed` absent entirely** (0 hits in `gallery/`), so screen readers get no toggle state | G4 | **Partial** | missing (a11y) | `inline-T1`; label string → `doc-sync` |
| **T4-11** | **FR-GAL-01** | **F1, F5** | Must | `auto-fill` + `minmax(200px,1fr)` (RES-02); `role="grid"` (SEM-09) | `AssetGrid.tsx:31,55` uses breakpoint columns `grid-cols-2 md:grid-cols-3 lg:grid-cols-4`. No `role="grid"` in `gallery/` | G4 | **Partial** | missing (a11y + responsive intent) | `inline-T1` |
| **T4-12** | **FR-GAL-02** | **F2, F5, F6** | Must | Hover `border-accent **shadow-md**`; `focus-visible:ring-2 ring-accent` (KBD-03); Enter opens detail (KBD-06) | `AssetCard.tsx:24` has `hover:border-accent`, **no `shadow-md`**; `tabIndex={0}` at `:27` with **no `focus-visible`** class; **no `onKeyDown`**. Three one-line omissions on the same element | G4 | **Partial** | missing (a11y) | `inline-T1` — cheapest fixes in the audit |
| **T4-13** | **FR-GAL-04** | **F2** | Must | Each tag shows its **name and asset count** | `TagFilter.tsx:31-33` renders `{tag}` only. `useAllTags.ts:17` invokes `get_all_tags` returning `string[]` — **the count is not in the payload**, so this needs a Rust change, not just JSX | G1,G4 | **Partial** | missing | `inline-T1`, **both sides (PR-05)** |
| **T4-14** | **FR-GAL-10** | **F10** | Must | Layout stacks **below 1280px** (RES-03) | `AssetDetail.tsx:139` is `grid-cols-1 md:grid-cols-2` — switches at **768px**. Between 768 and 1280 it is side-by-side where the spec requires stacked: the **opposite** of spec, not merely imprecise | G4 | **Partial** | missing | `inline-T1` (`xl:grid-cols-2`) |
| **T4-15** | **FR-GAL-07** | F2–F5 | Must | Three empty states, each icon + text + **action button** wired to `setActiveView` / clear-filters | Extends CC-03/W6. `EmptyState.tsx` implements F2 exactly, **zero production importers**. `AssetGrid.tsx:43-51` substitutes two bare `<div>`s with **different copy**, no icons, no buttons; the **no-API-key state does not exist** (F1 needs three, two present). `SearchBar` has no clear control, so F5 has nothing to wire | G3,G4,G5 | **Declared-only** | **misleading** | `inline-T1`. **Merge with CC-03** |
| **T4-16** | **FR-TAG-04** | F2–F5 | Should | Recursively fetch parents; breadcrumb chain; highlight current; parents clickable | `AssetRow.parentTaskId` exists and is populated, but `AssetDetail.tsx` renders **no chain**, and no recursive fetch exists anywhere. **Zero `TC-TAG-04` matches in `src/`** | G3,G4 | **Absent** | missing | `inline-T1` |

---

## E. Per-feature verdict roll-up

| Feature | Pri | Criteria | Verdict | Failing |
|---|---|---|---|---|
| FR-GAL-01 Thumbnail grid | Must | 6 | **Partial** | F1, F4, F5 |
| FR-GAL-02 Card display | Must | 7 | **Partial** | F2 (shadow), F4 (menu), F5 (ring), F6 (Enter) |
| FR-GAL-03 Full-text search | Must | 6 | **Partial** | F6 only (structure) |
| FR-GAL-04 Tag filtering | Must | 5 | **Partial** | F2 (count) |
| **FR-GAL-05 Sort by date** | Must | 3 | **Absent** | F1, F3 |
| **FR-GAL-06 Virtualization** | Must | 4 | **Absent** | F1–F4 (= P-02) |
| **FR-GAL-07 Empty states** | Must | 5 | **Declared-only** | F1–F5 |
| FR-GAL-08 Asset deletion | Must | 5 | **Partial** | F1 (menu path). F2–F5 ✓ — **best-implemented feature in the audit** |
| FR-GAL-09 Favorite toggle | Must | 6 | **Partial** | F5, F6 |
| **FR-GAL-10 Detail panel** | Must | 10 | **Partial** | F1, F5, F8, F9, F10; F6 dead (CC-01/T5-05) |
| FR-TAG-01 Add/remove tags | Must | 6 | **Partial** | F2, F5, F6 |
| FR-TAG-02 Notes editor | Must | 4 | **Partial** | F1, F2 |
| FR-TAG-03 Metadata display | Must | 6 | **Partial** | F1, F3, F4, F5, F6 |
| FR-TAG-04 Task chain | Should | 5 | **Absent** | F1–F5 |

**1 Complete-equivalent, 10 Partial, 4 Absent/Declared-only.** Highest finding density of any
packet: 17 findings / 78 criteria = **0.218**, between T3 (0.147) and T5 (0.279).

## F. G5 evidence

Beyond the substitutions already cited in §C/§D, two patterns matter for TASK-0066:

**Test *titles* advertise the gap.** `AssetCard.test.tsx:119` —
*"is keyboard-focusable and opens detail panel **via click after focus**"* — describes the
substitute for Enter-key activation, and `:97` says *"for context menu integration"*, future tense.
These are honest authors; the suite is not lying, it is recording what exists. Only R11-style
reading of titles plus fixtures reveals it.

**Fixtures hide entire criteria.** `texturePaths: []` in every gallery/preview fixture (T4-04) means
FR-GAL-10-F9 has never been executed against data. `useAssets.test.tsx` and `AssetGrid.test.tsx`
likewise never assert a sort parameter, so T4-06's absence is invisible to the suite. **Pass 2
flagged fixture setup as a class; pass 4 confirms it is systemic.**

## G. NOT RUN register (R5)

| Item | Reason |
|---|---|
| FR-TAG-01-F4 (case-insensitive unique tags) | needs the `tags` table collation + `update_tags` SQL read; not verified this pass |
| FR-GAL-08-F4 (`['assets']` invalidation) | `assetQueryKeys.ts` refactored this per P-05; behaviour needs a live multi-page check |
| Virtualization performance claim (100+ / 500 assets) | P-02 is the requirement; no runtime measurement possible headless |
| `role="grid"` / `aria-pressed` rendered semantics | absence of the attribute is verified; the resulting screen-reader behaviour is not |
| Real-data `get_all_tags` payload shape | count field requires a Rust change (T4-13), so unverifiable as-is |

## H. Quality observations

- **FR-GAL-08 deletion is exemplary.** `delete_asset_inner` validates every path *before* removing
  anything, deletes files before the row with the reasoning written out (`assets.rs:282-283`), and
  carries five tests including outside-root and directory refusal. `AssetDetail.test.tsx:79,91`
  prove the UI enumerates files and refuses on first click. **ADR-0020 was implemented properly.**
- **P-05's fix is real and measured**: `assetQueryKeys.ts` replaced blanket `['assets']`
  invalidation with scoped patches (3 refetches → 0), and it also closed a latent bug where
  `['all-tags']` never invalidated.
- `SearchBar.tsx` is a clean, correct implementation of all five of its testable criteria.
- `AssetPreview3D.test.tsx` has 14 genuinely adversarial tests (stale-snapshot reset, CSS-vs-dolly,
  clamping at both bounds) — real evidence, not label-matching.

## I. Summary — and what pass 4 changes about the design

**17 findings: three `misleading` (T4-03, T4-15, T4-17), four whole-feature Absents, and a
large a11y cluster that is cheap to fix.** T4-12 alone is three missing classes on one element.

**Three design conclusions, grounded in this pass:**

1. **The battery is validated and stays.** It found every high-severity gap in §C before the walk,
   at a cost of ~4 tool calls for 17 findings. Passes 5–7 keep it as step 2.
2. **R18 paid for itself immediately.** Re-verified audit statuses turned three "open defects" into
   two resolved and one premise-stale — and stopped me re-reporting P-02 as a discovery. Prior
   audits now join ledger/ADRs as a mandatory dedupe source.
3. **Yield hypothesis confirmed, with a correction.** I predicted high yield from the
   never-remediated **display/interaction** surface, and that is exactly where every finding landed
   — GAL-01/02/05/09/10 and TAG-01/02/03, all a11y/layout/formatting. The **data** paths that
   *were* remediated (GAL-03 search, GAL-04 filter, GAL-08 delete) came back largely clean. So
   **recency of remediation predicts coverage better than feature age.** Passes 6–7 (generation,
   post-processing — heavily remediated by TASK-0011/0017/0023) should expect to be *verification*
   passes, and pass 5's infrastructure was recently touched by ADR-0025/0026, so it should
   prioritise the never-remediated UI shell.

**Merges for synthesis:** T4-15 + CC-03 + W6 are one finding; T4-01 + W3 + P-02 are one; T4-02 +
CC-07 is one spanning GAL-02/GAL-08; T4-05/T4-03 + CC-01 + T5-05 is one Reveal finding across
T4/T5. **T4-17 is the first Rust-side G5 substitution found** and goes to TASK-0066 with CC-06.

| **T4-17** | **Rust G5** (FR-EXP-05) | — | Must | — | `database.rs` test **`get_storage_usage_inner_returns_count`** pins the wrong behaviour *by its own name* — asserting a row count where FR-EXP-05-F1 requires bytes. The defect is not merely unimplemented, it is **asserted as correct in Rust** | G5 | substitution | **misleading** | `inline-T1` + `doc-sync`; **new instance for TASK-0066** |
