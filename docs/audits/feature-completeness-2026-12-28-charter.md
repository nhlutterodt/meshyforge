# Feature Completeness Audit — Charter, Rubric & Execution Plan

## Document Metadata

| Field | Value |
|---|---|
| **Project** | MeshyForge — AI 3D Asset Studio |
| **Document Type** | Audit charter (Wave 0 output) |
| **Version** | 1.1.0 (corrected same-day after grounding; see §4.1, §7.3, §8.4, §14.4) |
| **Date** | 2026-12-28 |
| **Status** | Active — governs Waves 1–3 |
| **Baseline** | `fe52f46` (main, == `origin/main`, ADR-0026 / PR #23) |
| **Audit type** | Read-only. No team edits source or planning docs. |
| **Governed by** | [ADR-0005](../adr/0005-agentic-delivery-governance.md) delivery governance, [model-routing.md](../governance/model-routing.md) |
| **Method authority** | `validate-implementation` skill Steps 4–7, corrected per §2 below |
| **Surface** | 76 FRD features · 433 acceptance-criteria rows · 246 unique TC-IDs |

---

## 1. Why this programme exists

The previous full feature audit — [validation-33d1e43-2026-08-25.md](validation-33d1e43-2026-08-25.md)
— returned **Feature Coverage: ✅ Pass**, "All 76 FRD features have corresponding
source artifacts". Its own §4 Methodology states the technique used for that step:

> | 4 — Feature Coverage | Mapped FR-xxx-NN IDs to source artifacts | `list_dir` on all component/hook/store/command directories |

Every feature passed because a file with its expected name existed.

Four findings later in the same ledger prove that method produces false passes:

| Task | What the file-existence pass missed |
|---|---|
| TASK-0016 | `ExportDialog.tsx` existed and was wired into the gallery. `handleExport()` called **zero** Tauri commands and showed a success toast for an operation that never happened. |
| TASK-0017 | `CreativeLabPanel.tsx` existed and its tests were green. The tests **asserted the bug** (`TC-GEN-02-02/03` pinned the string-prefix hack as expected behaviour). |
| TASK-0023 | Four panels existed. Each collected only `inputTaskId` of 5–9 required fields, or fired a mutation and rendered no result at all. |
| TASK-0011 | `PostProcessPanel.tsx` existed. Its Resize tab never sent a resize mode, which the API requires. |

## 2. The method defect, stated once

A feature is not a file. Four of these audits' own blind spots reduce to one
cause: **the check stopped at the boundary where a name is visible and behaviour
is not.** This charter therefore scores every acceptance criterion against five
independent gates, and forbids any verdict that rests on existence alone.

### 2.1 Worked examples, re-verified at this baseline

Each was confirmed by direct inspection on `fe52f46` on 2026-12-28, not inherited
from a prior report. All four sit behind a green test suite.

| # | Feature | Priority | Evidence | Which gate the old method skipped |
|---|---|---|---|---|
| W1 | FR-TASK-04 Task Cancellation | Must | `useDeleteTask` is defined at [useMeshyApi.ts:255](../../src/hooks/useMeshyApi.ts) and has **zero** references anywhere in `src/` — no caller, no test. [TaskCard.tsx:42](../../src/components/tasks/TaskCard.tsx) wires its ✕ to `removeTask(taskId)`, a Zustand store delete. | G3/G4 — a hook exists; nothing invokes it |
| W2 | FR-TASK-05 Task Retry | Must | No retry affordance exists in `src/components/tasks/`. Every `Retry` match repo-wide is TanStack `retry:` config or toast copy. `TaskCard.test.tsx:86` states plainly: *"The component implements a remove (X) button rather than a cancel-with-confirmation dialog."* | G5 — the test documents the substitution instead of catching it |
| W3 | FR-GAL-06 Gallery Virtualization | Must | `@tanstack/react-virtual` is **absent from `package.json`** (verified: pattern match returns `False`). [AssetGrid.tsx:54](../../src/components/gallery/AssetGrid.tsx) is a `ScrollArea` + "Load More". `AssetGrid.test.tsx:177` asserts *"renders all 50 assets without virtualization"* and `:190` asserts `data-virtual` is `null`, while `test_plan.md` TC-GAL-06-02 requires 500 assets rendered windowed with overscan. | G3 — pagination substitutes for the specified mechanism, and the test enforces the substitution |
| W4 | FR-EXP-02 Batch Export | Must | [ExportProgress.tsx](../../src/components/export/ExportProgress.tsx) has **no importer outside its own test file** (grep across `src/` returns only `ExportProgress.tsx` and `ExportProgress.test.tsx`). | G2/G4 — the component is real and unreachable |
| W5 | FR-SET-05 Prompt Presets | Should | [usePromptPresets.ts](../../src/hooks/usePromptPresets.ts) has **zero production importers** — only its own file and its test. The hook itself is correct: `get_setting`/`set_setting` on key `prompt_presets`, matching IEP step 5.1. So G1/G2 pass, G3/G4 fail. This is **the only Phase-5 feature** (FRD §4.3 = 1), and the 2026-08-25 audit scored the whole Phase-5 row "All present → **Pass**" on it. | G3 — a working hook no screen ever calls |
| W6 | **FR-GAL-07 Empty States** | **Must** | [EmptyState.tsx](../../src/components/common/EmptyState.tsx) implements FR-GAL-07-F2 exactly (centered icon + title + description + action `Button`) and has **zero production importers** — only its own file and its test. The gallery actually renders two bare `<div className="py-12 text-center">` strings at [AssetGrid.tsx:43-51](../../src/components/gallery/AssetGrid.tsx) with copy that **differs from spec** (`'No assets match your filters'` vs FRD's *"No assets match your search or filter."*; `'Generate a model to get started'` vs *"Generate your first 3D model to get started."*), **no icons**, **no action buttons** (F3 `setActiveView('settings')`, F4 `setActiveView('generate')`, F5 clear-filters all unimplemented), and **no no-API-key state at all** — F1 requires three, two exist. | G3/G4/G5 — the right component was built, tested, and never mounted |

> **Correction 2026-12-28, second pass.** This row originally read "IEP 5.4 keyboard
> shortcuts — `useKeyboardShortcuts` has zero production importers". **That was false.**
> `useKeyboardShortcuts` is imported at `routes.tsx:18` and called at `routes.tsx:115`;
> it is correctly wired. The error came from grepping `src/` for
> `'useKeyboardShortcuts|EmptyState'` as one alternation, seeing hits only in
> `routes.tsx`, and attributing them to the first alternative that came to mind instead
> of re-checking which token matched which line. The contrast sentence in the old row
> ("EmptyState *is* wired") was the exact inverse of the truth. Fixed here rather than
> left for a later pass, and the same failure mode is now R13 in §10: an OR-pattern grep
> establishes that *one of* the alternatives occurs, never *which* one, and must be
> re-run per token before any claim is written down. This is the audit's own method
> defect, found by the audit's own rubric — G5 applied to my own evidence.

**The strongest evidence in this section is W6's test file, not its absence.**
`EmptyState.test.tsx` carries tests labelled **TC-GAL-07-01, -02, -03** — the exact
three ids `test_plan.md:583-585` specifies — and uses the exact spec button copy:

```
// TC-GAL-07-01: no API key shows add API key empty state linking to settings
<EmptyState ... actionLabel="Add API Key" />
expect(screen.getByRole('button', { name: /add api key/i })).toBeInTheDocument();
```

Every one of those assertions says, in substance, *"when I hand this component a
button, it renders the button I handed it."* None mounts the gallery. `AssetGrid.test.tsx:204/213/222`
separately claim TC-GAL-07 for the substituted inline divs. So **TC-GAL-07-01…03 pass,
are labelled as the spec's own ids, and FR-GAL-07 is not implemented in the shipped
UI** — a Must-Have, Phase 4, with a green suite. Any automated TC-ID coverage check
scores this 3/3 covered.


Also confirmed at this baseline, and owned by §7's cross-cutting packet:

- **FR-EXP-05** — [StatusBar.tsx:17](../../src/components/common/StatusBar.tsx)
  is `const storageUsage = 0;`, rendering a permanent "0 assets". The backend
  `get_storage_usage` returns `COUNT(*)`, not bytes. **Both** sides of the
  contract are wrong, which is itself a PR-05 finding.
- **FR-TAG-04 Task Chain Visualization** — [AssetDetail.tsx](../../src/components/gallery/AssetDetail.tsx)
  renders no parent/chain; `assets.parent_task_id` exists and is written.

**Do not re-report W1–W6 as findings.** They are charter evidence. Teams may
extend them (name every unmet `F`-criterion, and for W1/W2/W5/W6 record which
`TC-` ids have no real test), but the existence of the gap is already established
here. W5 and W6 were added on 2026-12-28 by the grounding pass described in §8.4
and §14.4.

### 2.2 Which `TC-` ids have no real test (grounded, not inferred)

Grepping `src/**/*.{ts,tsx}` for the ids that should cover the gaps above:

| TC id | Required behaviour (`test_plan.md`) | State in `src/` |
|---|---|---|
| `TC-TASK-05-01`, `TC-TASK-05-02` | retry resubmits stored body; retry disabled + tooltip on 402 | **Zero matches** — no test, no feature |
| `TC-EXP-02-01`, `-02`, `-03` | multi-select; batch copy + progress bar; missing-format skip with warning | **Zero matches** — all three absent |
| `TC-GAL-06-02` | 500 assets render only visible cards with overscan | **Zero matches** (`-06-01` exists and asserts the *opposite*) |
| `TC-TAG-04-*` | task chain visualisation | **Zero matches** |
| `TC-SET-05-01`…`-04` | save dialog → write, sorted load dropdown, field population, per-form isolation | **Cannot exist** while `usePromptPresets` has no caller |
| `TC-TASK-04-01`, `TC-TASK-04-02` | confirmation dialog with credit-refund copy; DELETE + status → CANCELED | **Claimed in a comment, not implemented** — one test asserts `removeTaskMock` for both (R11) |
| `TC-EXP-05-01` | `get_storage_usage` + `formatFileSize` render | **Claimed in a comment, vacuous** — asserts `/assets/i` against a hardcoded 0 (R11) |

This table is why R11 exists. Two of these would pass a comment-grep coverage check
and two would pass a name-match check only if you misread a substitution as absence.


---

## 3. The completeness rubric (normative)

### 3.1 The five gates

Score **each acceptance-criterion row** (`FR-xxx-NN-Fm`), not each feature. A
feature's verdict is derived from its worst criterion.

| Gate | Question | What counts as evidence | Failure this gate exists to catch |
|---|---|---|---|
| **G1 Contract** | Does the field/state exist on **both** sides — TS interface in `meshy-types.ts` *and* serde struct in `meshy/models.rs` or `provider/types.rs`? | `file:line` on each side, plus the parity guardrail's verdict | One-sided IPC (violates GREB PR-05) |
| **G2 Transport** | Is the command in `generate_handler!` in `lib.rs` **and** in the `CommandName` union in `src/lib/tauri.ts`? | Both lines cited | TASK-0016 (no command existed); or registered but not in the typed union |
| **G3 Input** | Does the UI actually collect the field and include it in the request body sent? | The submit handler line + a test asserting the outgoing body | TASK-0011 Resize, TASK-0023 Remesh/Retexture |
| **G4 Output** | Is the response **rendered or persisted** — not just toasted? | The render site bound to typed data | TASK-0023 Print analyze/repair; TASK-0016 fake success |
| **G5 Test** | Does an existing test assert **the FRD criterion**, rather than the shipped deviation? | The `it(...)` description, quoted, compared against the criterion text | TASK-0017 CreativeLab; W2/W3 today |

**A feature is `Complete` only when all five gates pass for every Must-Have
criterion.** G5 is not optional: a green suite that asserts a substitution is a
**false negative**, and this programme exists to stop producing them.

### 3.2 Verdict taxonomy

| Verdict | Meaning | Report as |
|---|---|---|
| `Complete` | All five gates pass, all criteria met | baseline strength |
| `Partial` | ≥1 criterion met, ≥1 unmet — **name the failing `F`-IDs** | gap |
| `Declared-only` | G1/G2 pass, G3 or G4 fails. Type/command/hook exists but is unused or half-wired | gap (highest-value class found so far) |
| `Absent` | No artifact for the criterion | gap |
| `Superseded` | An accepted ADR or doc-sync changed the requirement. **Cite the ADR id.** | **not a gap** |
| `Not yet due` | Belongs to a phase whose gate has not passed, or to an open `blocked` ADR task | **not a gap** |
| `NOT RUN` | Not verifiable here — needs a live Meshy key, another OS, or a manual smoke step. **State the reason.** | open verification item |

`NOT RUN` is a **required** answer where applicable. TASK-0009 explicitly refused
to let an isolation harness stand in for real-crate `cargo test`, and TASK-0023
flagged the PrintabilityReport field mapping as "best-effort … NOT a confirmed
live API schema". Inferring a pass where a check was not run is the defect this
taxonomy blocks.

### 3.3 Severity

Do not invent severity. Take it from the source that already assigns it:

- **Priority** — FRD §4.1 column (`Must` / `Should`).
- **Rule severity** — `coding_standards.md` §18.5 Block/Warn/Info by rule prefix,
  per the `validate-implementation` skill's instruction.
- **Finding severity** — the two above, plus whether shipped behaviour **actively
  misleads the user** (false success toast, silently dropped paid artifact) or
  merely omits a convenience. `misleading` outranks `missing` regardless of
  priority: TASK-0016, and finding F2 of the 2026-12-10 assessment (a closed
  app strands a paid task, and Meshy retains files only 3 days), are the reason.

## 4. Scope

### 4.1 In scope

All 76 features in FRD §4.1, partitioned per §9. The real surface is
**433 acceptance-criteria rows** (FRD §5, counted by `FR-*-NN-Fm`; 433 mentions
resolve to **433 unique ids** — verified, no duplicated criterion) and
**246 unique TC-IDs** (`test_plan.md` §3–§8).

> **Correction 2026-12-28 (grounding pass).** An earlier draft of this charter
> counted **250** TC-IDs and recorded the gap against 246 as "reported, not
> averaged away", to be reconciled by T6/T7. That was the wrong kind of caution:
> it treated a counting error as a finding. The true figure is 246. `test_plan.md`
> contains 250 *mentions* across 246 *distinct* ids — `TC-GEN-01-03`,
> `TC-INF-04-04`, `TC-SET-04-03` and `TC-TASK-03-01` each appear a second time in
> prose, two of them deliberately (§9.3 items 4–5) because a Rust-side case doubles
> as a feature-level one. Nothing needs reconciling; the cross-reference is the
> docs working as intended. Every per-team TC figure in §8, §9 and the ledger is
> the de-duplicated count.
>
> The 433 figure was re-verified the same way and **holds** — so §8's team sizing
> by criteria load stands unchanged.

### 4.2 Out of scope — do not report these as gaps

| Item | Why |
|---|---|
| The 15 rows of FRD §8 Out of Scope | Decided. Includes "Batch generation queue" (TD-06) and "Automated pipeline scheduling / cron jobs" — relevant to the 2026-12-10 assessment, not to this audit. |
| TASK-0013/0014/0015/0018/0019/0020/0021/0022 (`status: blocked`) | **Net-new capability awaiting an ADR decision**, not incomplete implementation. Reporting one as an implementation gap is a scope error. |
| `docs/legal-metadata-baseline.md` ND-1 … ND-9 | Deliberate, priced cuts with recorded reasons. |
| Anything already owned by an open ledger task | Check §6 first. TASK-0024/0025/0050 are `in_progress`. |
| Meshy API behaviour absent from `Meshy_Documentation/` | Not verifiable from this repo. Emit `NOT RUN` naming what would be needed. |


---

## 5. Baseline gate run (2026-12-28, HEAD `fe52f46`)

Every check below was **actually run** in this session on this machine. Toolchain:
`node v26.7.0`, `npm 11.19.0`, `cargo 1.98.0`, `rustc 1.98.0`. This matters:
several earlier ledger entries were written where cargo was unavailable and had
to settle for an isolation harness (TASK-0009's evidence gate says so explicitly).
That excuse is gone — **all Rust evidence in Waves 1–3 must come from the real
crate.**

| # | Check | Command | Result |
|---|---|---|---|
| 1 | Types | `npx tsc --noEmit` | ✅ exit 0 |
| 2 | Format/lint | `npm run lint` (biome `src/ scripts/`) | ✅ 163 files, no fixes |
| 3 | Frontend tests | `npm run test` (vitest) | ✅ **67 files / 531 tests passed**, 41.5 s |
| 4 | Rust format | `cargo fmt -- --check` | ✅ exit 0 |
| 5 | Rust lint | `cargo clippy --all-targets -- -D warnings` | ✅ clean, 38.5 s |
| 6 | Rust tests | `cargo test` | ✅ **552 passed / 0 failed / 5 ignored** (lib) + **21 passed** (`ipc_round_trip`) = **573**; doc-tests 0 |
| 7 | Root layout | `npm run layout:check` | ✅ 26 tracked top-level entries match GREB §4.1 |
| 8 | Dependency rules | `npm run deps:check` | ✅ all pass (incl. DEP-03 lockfiles, DEP-10 `three` pinned exact) |
| 9 | Notices drift | `npm run notices:check` | ✅ `THIRD_PARTY_NOTICES.md` up to date |
| 10 | Bundle budget | `npm run bundle:check` | ✅ startup closure **167.4 KB gz** / 185 KB budget; no Three.js chunk on the startup path; 18 lazy chunks correct |
| 11 | Docs integrity | `npm run docs:check:report` | ⚠️ **81 documentation violations** + 11 staleness warnings (report mode exits 0) |
| 12 | CI parity | — | ⬜ Not run: `npm run build`, Tauri build smoke, cross-platform. See §14. |

**Baseline verdict: all quality gates green.** This is load-bearing context for
Waves 1–3. A green suite on this repo does **not** mean features are complete —
§2.1 proves four Must-Have gaps survive 1,104 passing tests. Teams must therefore
never cite "the suite passes" as G5 evidence; G5 asks *what the test asserts*.

**Note on item 11:** `scripts/check-doc-integrity.mjs` is **untracked** — present
only in this working tree, alongside its `package.json` scripts and the
`docs-check` CI job in `.github/workflows/ci.yml`. This audit does not commit it.
T7 consumes its 81 findings as input and verifies them rather than re-deriving.

---

## 6. Dedupe index — check here before filing anything

Append a note to the existing task instead of opening a duplicate (orchestrator
Step 2.2). These are owned, fixed, or deliberately open.

| Owned by | Subject | Status / caveat |
|---|---|---|
| TASK-0011 | PostProcessPanel Resize tab missing mode fields | completed 2026-09-05 |
| TASK-0016 | ExportDialog fake-success stub | completed 2026-09-05 |
| TASK-0017 | CreativeLab string-prefix hack + wrong `ENDPOINT_MAP` routing | completed. **Open TODO**: FR-CLAB-07-F1 keycap `candidate_ids` needs a response-shape change; id is a manual field today |
| TASK-0023 | Six field/response gaps across PostProcess/Rigging/Animation/Print | completed. **Open caveat**: `PrintabilityReportCard` snake_case mapping unverified against a live schema → record `NOT RUN`, do not re-report as new |
| TASK-0007 / -0012 | Viewport control registry, dolly rework | completed |
| TASK-0024 | ADR-0008 persistence/recovery; **timestamp-mutation tests still owed** | in_progress |
| TASK-0025 | ADR-0009 recovery; L1–L8, N2–N4, N7, N9, N10, C2-a, C3-a, I2, I3 open | in_progress |
| TASK-0050 | Recovery residual-risk register | in_progress |
| TASK-0040 / -0042 / -0049 | Rights record, export sidecar + GLB embed, `update_asset_rights` | completed |
| TASK-0056 / ADR-0024 | Startup chunk graph + bundle budget | completed — §5 item 10 is its live proof |
| ADR-0025 / ADR-0026 | Format registry, local conversion, Rust task tracker | landed 2026-12-10; **doc-sync never ran** (§7.1) |
| F1–F5, [scheduled-generation-assessment-2026-12-10.md](scheduled-generation-assessment-2026-12-10.md) | Webview orchestration, stranded in-flight tasks, unimplemented retry/backoff/semaphore/concurrency | **Superseded, see §6.1.** F3/F4 closed by ADR-0026; F5 and part of F1 remain as *declared* limits. |

### 6.1 ADR-declared known limits — a dedupe source this charter originally missed

**Added 2026-12-28 after pass 1.** §6 indexes ledger tasks and completed work. It did not
index what the ADRs themselves declare as *deliberately unfinished*. That gap caused two
false discoveries in pass 1: `maxConcurrentTasks` and the orphaned `save_completed_task`
were both reported as findings, when ADR-0026 already names them.

**Rule:** before filing a gap, grep the `Consequences` / `Known limits` / `Deviation`
sections of the ADRs that touch the area. If the limitation is declared there, the finding
is **"a declared limit with no owning task"** — a governance gap, not an implementation
gap — and it is worded and severitied accordingly.

| Declared in | Known limit | Correct disposition |
|---|---|---|
| ADR-0026 §Consequences `:69-72` | `maxConcurrentTasks` is still not enforced | Not a new gap. **No ledger task owns it** → that ownership is the finding |
| ADR-0026 `:72` | `save_completed_task` stays registered with no frontend caller | Intentional migration artifact, already recorded. Candidate removal only |
| ADR-0026 `:69` | `Retry-After` is not read (`ProviderError` carries no headers) | Declared. Do not file as a retry defect |
| ADR-0026 `:71` | `stream_task` does not check the HTTP status (assessment F10) | Declared, with the assessment id already cited |
| ADR-0026 `:69` | Nothing runs while the app is closed | Declared scope boundary; scheduling is an FRD §8 non-goal |
| ADR-0026 `:52-55` | Two deliberate retry deviations (retry-until-7-days; creation never retried) | Decided. Verifying the code matches is in scope; reporting the deviation as a gap is not |
| ADR-0015 / TD-08 | `provider_payload` is transitional, moved to `tracker.rs` unchanged, retires at step 4 | Known debt. TPC-06 forbids *new* readers, not the existing one |
| TASK-0017 (ledger) | FR-CLAB-07-F1 keycap `candidate_ids` deferred; manual field is the workaround | Explicit recorded TODO |

**Conversely — closed, so not gaps either:** `provider/retry.rs` implements retry with the
deviations above, and `AppState::download_permits` is the three-permit semaphore, which
closes assessment F3/F4 and satisfies FR-INF-05-F7 (max 3 concurrent downloads, BPR-07).

## 7. Cross-cutting register — owned by T7, not by any domain team

These are systemic patterns. A domain team that notices one records a single line
under "cross-cutting observations"; **T7 owns the enumeration.**

### 7.1 Documentation drift — measured, not asserted
`npm run docs:check:report` on this baseline reports **81 violations**: among
them undocumented *registered* commands (`recovery_status`,
`request_recovery_restore`, `save_completed_task`, `search_assets_page`,
`set_setting`, `task-complete`, `task-settled`, `update_asset_rights`,
`verify_asset_files`) and **13 undocumented hooks** (`useViewportControls`,
`useExportAsset`, `useConvertAssetLocal`, `useFormatCatalog`, `usePromptPresets`,
`useKeyboardShortcuts`, `useNotifications`, `useRecovery`, `useUpdateAssetRights`,
`useAllTags`, `useAnimationPreview`, `useReadImageFile`, `assetQueryKeys`).
ADR-0016…0022 appear in the ADR index but never in the CHANGELOG. All 11 design
docs carry staleness warnings against 2026-12-10 source.

### 7.2 ADR-0023 does not exist

> **RESOLVED by pass 1 — and this heading is too strong.** ADR-0023 exists as
> `docs/adr/0023-user-confirmed-start-fresh-recovery.md` on `origin/docs/track2-decision-briefs`
> (commit `f2e61af`). TASK-0056's note records that its own cherry-pick onto `main`
> deliberately dropped "the ADR-0023 index row". The real issue is narrower: an accepted
> ADR sits **unmerged**, so `main`'s index shows a numbering gap and a cold reader could
> conclude start-fresh recovery is undecided. Warn, route `doc-sync`/merge — not `adr-log`.
> See `feature-completeness-2026-12-28-crosscutting.md` §H1.
`docs/adr/` runs 0001–0022 then 0024–0026. There is **no `0023-*.md`** and no
ADR-0023 row in `docs/adr/README.md`. Yet the unmerged `origin` branch
`docs/track2-decision-briefs` carries *"docs(governance): accept ADR-0023
start-fresh; record D-023 retention"*, and TASK-0024 notes the start-fresh
deferral. **Determine whether 0023 was deliberately retired or is a lost
decision.** A silently missing accepted ADR is a governance defect, not a typo.

### 7.3 `CLAUDE.md` points at tooling that is not in the repo
CLAUDE.md §"Skills and autonomy" references `.claude/project-adapter.md`,
`.claude/gates.json`, `.claude/scaffolds.md`, `gate.mjs`, `decision-log.mjs`, a
personal `db-migration` skill and a repo `meshy-checks` skill. **None exist in
this checkout** — `.claude/` holds `rules/ skills/ state/ worktrees/` plus
`decisions.jsonl` and `gate-ledger.jsonl`, and the 15 present skills exclude
those names. The `chore/skills-adapter` branch is unmerged on `origin`.
Non-existent gates cannot gate anything, and "Done = `gate.mjs --level N` PASS"
is currently unfollowable instruction.

> **Correction 2026-12-28: this is not a new finding, and T7 must not report it as
> one.** `.claude/gate-ledger.jsonl` already records it, four times, in the notes of
> the very runs that worked around it — 2026-11-08, 2026-11-24 and 2026-12-10 each
> say *"gate.mjs absent; ran CI-equivalent gates directly"*, and 2026-10-19 logged
> level-0/level-1 PASS entries on `chore/skills-adapter`. So the gap is known,
> worked around by convention, and **still unresolved**: the workaround is invisible
> to anyone reading CLAUDE.md rather than the ledger, and `chore/skills-adapter`
> remains unmerged three months on. That reframing — recorded-but-unenforced, not
> undiscovered — is the finding. It belongs in the `adr-log`/doc-sync queue, not the
> completeness findings table. My first draft listed it as freshly discovered, which
> is precisely the §6 dedupe failure this charter exists to prevent.

### 7.4 Remaining systemic sweeps
- **Dead production code** — exported hooks/components with zero importers. §2.1
  gives two instances; enumerate all.
- **Reverse drift** (`validate-implementation` Step 7) — commands registered in
  `lib.rs` never invoked from `src/`, and `CommandName` union entries with no Rust
  counterpart.
- **Settings stored but never read** — `settingsStore` fields with no consumer.
- **Tests that assert a substitution** rather than the criterion (§2.1 W2/W3).
- **Ledger hygiene** — ids 0051–0055 are unused while 0056 exists, against the
  manifest header's "sequential, never reused" rule. Reconcile; do not reuse.
  > **RESOLVED by pass 1 — item withdrawn.** Those ids belong to the same unmerged
  > recovery stack; TASK-0056's note says "the remaining entries arrive with the stack".
  > Nothing was skipped and 0057 was the correct next id. See crosscutting §H2.

### 7.5 Spec-side register — items that are **not** implementation gaps

`test_plan.md` §9.3 was not read before the first draft of this charter. Reading it
in the grounding pass surfaced five items that would otherwise have become false
findings, plus two doc corrections:

| Item | Consequence for the audit |
|---|---|
| **FR-CLAB-02 and FR-CLAB-04 have no Given/When/Then block** — only a description and a pointer at FR-CLAB-01's shared workflow | §8.1's Mapper instruction is **impossible** as written for these two. T3 must derive their inventory from the functional-requirements table and *label the derivation*, not report a spec gap. |
| **FR-SET-04 "Refresh API Spec" defines no diff-detected state** | A finding here is a **spec gap**, not an incomplete implementation. Route to `doc-sync`/owner, verdict `Not specified` — never `Partial`. |
| **`TC-TASK-03-01` duplicates `TC-INF-04-04` by design** | Features are owned once, but this *test* spans T3 (FR-TASK-03) and T7 (FR-INF-04). Assign the shared fixture to **T7**; T3 cites it rather than scoring it. The "no feature scored twice" claim in §8 is unaffected — this is a test-level overlap. |
| **FR-PREV-02 / FR-PREV-04 are manual gates** per UI/UX §13.2 | Confirms the §14.1/14.3 ceiling and gives the authoritative citation for T5's expected `NOT RUN` on FR-PREV-04 — better than my original cite of IEP 5.7 alone. |
| **§9.3 item 1 is itself stale** | It still says "FRD §4.2/§4.3 report a total of 65 features", but both tables now read **76 / 72 Must / 4 Should** with their own 2026 correction notes. The discrepancy §9.3 describes has been fixed in the FRD and §9.3 never caught up → `doc-sync`. |
| **`TC-SET-05-01` says "SQLite `prompt_presets` write"** | IEP step 5.1 says "save/load via `settings` table", and `usePromptPresets.ts:20,34` correctly uses `get_setting`/`set_setting`. So the **test plan is the drifted doc**, not the code. T6 must not file a migration gap for a table the design never called for. |
| **`FR-TASK-06-F02` is a malformed criterion id** (FRD §5.9) | Every other row is `F`+digits; this one is zero-padded. A mechanical `FR-*-F\d` sweep counts it as a distinct criterion **and** leaves `FR-TASK-06-F2` looking absent. Pass 2 must normalise it before building its inventory and report the typo to `doc-sync`. It is one of the 433, so no count changes — only the per-feature row set. |
| **`FR-SET-03-F1` requires "all 16 settings from TDD §16.1 are editable"** | `settingsStore` declares **13** fields, and `maxConcurrentTasks` has no setter and no control in `PreferencesPanel.tsx` (which wires only poll interval, SSE, auto-download and notify). The 16-vs-13 question is **T6's**, reached from T3's `maxConcurrentTasks` lead — record as a cross-packet lead, do not score it in T3 (M7/R9). |

### 7.7 Cross-packet boundary rulings (R9, recorded so synthesis does not double-count)

- **`create_text_to_motion`** is an animation (ADR-0012) task type living in the same
  `ENDPOINT_MAP` block T3 reads. **T2 owns and scores it; T3 cites it.**
- **FR-EXP-04 Reveal** — T4 owns the dead button in `AssetDetail.tsx`, T5 owns the
  unreachable command. Synthesis merges them into one finding (decided in pass 1).
- **`TC-TASK-03-01` / `TC-INF-04-04`** — one shared SSE fixture, **T7 owns it**; T3 cites.

### 7.6 One signal to reconcile, explicitly **not** to assert as a regression

`.claude/gate-ledger.jsonl` records **69 files / 543 tests** on the 2026-12-10
ADR-0025 working tree, and TASK-0056's note records **68 files / 531 tests** on the
`main` base. This session measured **67 files / 531 tests** on `fe52f46`. Two files
disappear between the recorded stack and current `main`, while the test count moves
543 → 531. The most likely explanation is unmerged recovery-stack work
(`fix/recovery-review-closeout`, `feat/task-0055-start-fresh` and friends are still
open on `origin`), not deleted coverage. **T7 must identify which two files are absent
and why, and must not report a coverage regression until it does** — asserting one on
this evidence would be exactly the inference R5 forbids.

> **RESOLVED by pass 1 — no regression, and "two files" was wrong.** `main` has 67 test
> files, every candidate branch 68. Branch-only: `useActiveTaskPolling.polling.test.tsx`,
> `useActiveTaskPolling.streaming.test.tsx`. Main-only: `useConvertAssetLocal.test.tsx`.
> Net −1, from unmerged work, not deleted coverage. The 69 figure came from an
> uncommitted working tree. See crosscutting §H3 — and note the real consequence for
> pass 2: FR-TASK-02/-03's dedicated test files exist only off-`main`.


---

## 8. Team design

Eight teams, none larger than two people. The shape mirrors the programme that
produced TASK-0034 → TASK-0039 (charter → parallel grounded teams → synthesis),
which is the only multi-agent pattern in this repo with recorded passing results.

| Team | Size | Tier | Mandate | Features | Criteria | TC-IDs |
|---|---|---|---|---|---|---|
| **T0 Programme lead** | 1 | T2 | This charter; Wave 3 synthesis, triage, ledger. Produces no findings itself. | — | — | — |
| **T1 Generation & image** | 2 | T1 + T2 | `FR-GEN-01`–`07`, `FR-IMG-01`–`02` | 9 | 69 | 31 |
| **T2 Post-processing & print** | 2 | T1 + T2 | `FR-POST-01`–`07`, `FR-PRINT-01`–`03` | 10 | 50 | 27 |
| **T3 Creative Lab, tasks & notifications** | 2 | T1 + T2 | `FR-CLAB-01`–`07`, `FR-TASK-01`–`07`, `FR-NOTIF-01`–`03` | 17 | 75 | 47 |
| **T4 Gallery & metadata** | 2 | T1 + T2 | `FR-GAL-01`–`10`, `FR-TAG-01`–`04` | 14 | 78 | 41 |
| **T5 Preview & export** | 2 | T1 + T2 | `FR-PREV-01`–`04`, `FR-EXP-01`–`05` | 9 | 43 | 23 |
| **T6 Shell, auth, settings & scaffold** | **3** | T1 + T2 | `FR-KEY-01`–`04`, `FR-SET-01`–`05`, `FR-INF-01/02/03/05/06/08` | 15 | 103 | 66 |
| **T7 Verification, cross-cutting & platform plumbing** | 2 | T2 | `FR-INF-04`, `FR-INF-07` + §7 register + re-check of T1–T6 | 2 | 15 | 11 |

Totals: **9+10+17+14+9+15+2 = 76 features**, **69+50+75+78+43+103+15 = 433
criteria**, **31+27+47+41+23+66+11 = 246 TC-IDs** — each owned exactly once. No
feature is scored by two teams — which keeps each pass bounded even when they run
sequentially (§8.4), and turns a disagreement between passes into a visible finding
instead of an average.

The partition is by **feature domain with disjoint source files**, not by layer.
Layer splits (a "frontend team" and a "backend team") would guarantee failure
here: the dominant defect class is one-sided wiring, and a team that only reads
one side cannot see it. T6 is deliberately the largest at three members because
its criteria count is 2.4× T5's; the load figures above, not feature counts, drive
team size.

### 8.1 Roles inside a sweep team

- **Mapper — T0/T1.** Mechanical, no judgment: extract every `FR-*-NN-Fm` row and
  every `TC-` id in the packet, with its `Given/When/Then` text, into a checklist.
  Per `model-routing.md`, template-following with a deterministic output is T0;
  summarising doc drift is T1. Recorded as a table at the top of the team report.
- **Auditor — T2.** Walks the five gates per criterion, opens **both sides of the
  IPC boundary**, runs the packet's specific test files, assigns a verdict with
  `file:line`. T2 because this is cross-module judgment without a pre-existing
  spec for what "complete" meant per criterion.

### 8.2 Why T7 is separate and not a sweep team

The repo's own hardest-won lesson (TASK-0025, 2026-10-11): *"the T1 builder
produced two regressions that only the T2 reviewer caught."* Findings must not be
self-certified. T7 re-checks:

1. **Every** `Absent` / `Declared-only` / `Partial` verdict — cheap to confirm, and
   a false gap wastes remediation budget.
2. A risk-weighted sample of `Complete` verdicts on Must features — the
   false-*negative* direction, i.e. the exact error the 2026-08-25 audit made.
   Sample: all features with a `misleading` severity neighbour, plus ≥1 in every 5.
3. That no team reported an item from §6 or §4.2.

T7 may reject a finding outright. Rejected findings stay in the verification
report with the reason — they are not silently deleted, per the repo's habit of
recording negative results.

### 8.3 Tier discipline

No audit task is T3. Tier governs who *does* the work, and this work is read-only.
T3 arrives only downstream, if a finding needs a Security- or Dependency-class ADR —
and then `adr-log` Step 5's human confirmation applies regardless of tier.

### 8.4 Execution mechanism — corrected, and it changes §12

The `meshyforge-agent-orchestrator` skill dispatches subagents via an Agent tool, and
§12's "six teams in parallel" was written on that assumption. **That tool is not
available in this environment.** There is no way to run six agents concurrently here,
so the design as first written was not executable, and the honest adjustment is below.
Nothing about the rubric changes; only the delivery mechanism and one guarantee
weaken.

| | Original | Revised |
|---|---|---|
| Wave 1 | 6 teams concurrent | **6 sequential passes**, one per packet, same disjoint scope |
| Team | 2 agents, different tiers | **1 executor per pass**, with the Mapper inventory written out *before* any verdict — the two roles stay separated on the page even though one agent performs both |
| Independence | different model reviews | **temporal + procedural**: a later pass that re-opens source files rather than reading the sweep report |
| Effort | 10–12 sessions, parallel | **≈9 sequential sessions**, longer critical path |

Two things this does **not** buy, stated so nobody assumes otherwise:

1. **Not a true adversarial review.** A single agent that wrote a `Complete` verdict in
   pass 3 and re-checks it in pass 8 is less reliable than the TASK-0025 pattern — a
   T1 builder plus a genuinely separate T2 reviewer. §12's gate still demands the
   re-check, but its confidence should be read as *lower*. If a real reviewer becomes
   available, re-run T7 stream 3 with it before Wave 4 dispatch.
2. **Not a defence against self-confirmation drift.** The specific risk is inheriting my
   own earlier conclusion across passes. Mitigation is procedural and mandatory: each
   verification row must cite a command or file read performed **in that pass**, never
   a line number copied from the sweep report it is checking.

`docs/governance/model-routing.md`'s tiers remain the right classification for the
*work*, and §13's ledger tiers are still correct — they describe capability required,
which is portable to any environment that can dispatch. Only the concurrency claim dies.

---

## 9. Work packets

**Shared read-only files.** `src/lib/meshy-types.ts`, `src/lib/tauri.ts`,
`src-tauri/src/lib.rs`, `src-tauri/src/meshy/models.rs`, `src/lib/constants.ts`,
`src/lib/errors.ts` and `src/hooks/useMeshyApi.ts` are read by every team for G1/G2
and owned by none. Disjointness is enforced on *report writes* (one file per team)
and on the source files listed below. The programme is read-only end to end, so no
worktrees or branches are needed — the orchestrator's Step 6 worktree guidance
applies only when work "could collide", and auditing cannot collide.

### T1 — Generation & image (9 feat / 69 criteria / 31 TC)
- **Features:** FR-GEN-01–07, FR-IMG-01–02. Tests: TC-GEN-01…07, TC-IMG-01…02.
- **Owns:** `generate/{TextTo3D,ImageTo3D,MultiImage,ImageGen}Panel.tsx`,
  `common/{PromptEditor,ImageDropzone,MultiImageUpload,ModelSelector}.tsx`,
  `hooks/{useReadImageFile,usePromptPresets}.ts`.
- **Rust side:** `create_text_to_3d`, `create_image_to_3d`, `create_multi_image_to_3d`,
  `create_text_to_image`, `create_image_to_image` in `commands/api.rs`; matching
  `TaskType` variants + `ENDPOINT_MAP` rows in `provider/meshy.rs`; the per-type
  branches in `commands/validation.rs`.
- **Watch for:** the TASK-0017 lesson — a panel that submits successfully against
  the *wrong* endpoint still looks complete. Verify the `ENDPOINT_MAP` path per
  type, not merely that a request leaves. FR-GEN-01 alone carries 15 criteria.

### T2 — Post-processing & print (10 feat / 50 criteria / 27 TC)
- **Features:** FR-POST-01–07, FR-PRINT-01–03. Tests: TC-POST-01…07, TC-PRINT-01…03.
- **Owns:** `generate/{PostProcess,Rigging,Animation,Print,PrintabilityReportCard}.tsx`,
  `hooks/{useAnimationLibrary,useAnimationPreview,useTaskPolling}.ts`.
- **Rust side:** `create_remesh` / `retexture` / `convert` / `resize` / `uv_unwrap` /
  rig / animate / `create_multi_color_print` / `create_analyze_printability` /
  `create_repair_printability`; ADR-0012 text-to-motion + multi-clip lane; the
  ADR-0025 format-registry interaction with FR-POST-03 Convert.
- **Boundaries:** FR-CLAB is T3. Do **not** re-report the six TASK-0023 gaps as new
  — verify whether they still hold post ADR-0015/0025/0026 and file regressions
  only. `PrintabilityReportCard` field mapping stays `NOT RUN` (§6).
- **Rigging:** the FR-POST-06-F5 face-count gate lives on the unmerged
  `feat/rigging-face-count-gate` branch; today the warning is static text by
  recorded design. Score against merged `main`, and say so.

### T3 — Creative Lab, tasks & notifications (17 feat / 75 criteria / 47 TC)
- **Features:** FR-CLAB-01–07, FR-TASK-01–07, FR-NOTIF-01–03.
- **Owns:** `generate/CreativeLabPanel.tsx` + `generate/creativeLab/*` (8 files),
  `tasks/{TaskMonitor,TaskCard,TaskHistory,TaskProgressBar}.tsx`,
  `hooks/{useActiveTaskPolling,useNotifications}.ts`, `common/ErrorToast.tsx`,
  `stores/taskStore.ts`; Rust `tracker.rs`, `storage/tracking.rs`,
  `commands/tracking.rs`, `create_creative_lab`.
- **Highest-value packet.** Holds both task-side worked examples (W1, W2) plus the
  FR-TASK-03 / DAT-08 SSE interaction, and the **ADR-0026 Rust tracker, ten days
  old and never audited** against FR-TASK-01–07.
- **Boundaries:** findings F1–F5 of the 2026-12-10 assessment must be **re-verified
  against `tracker.rs`** before citation — F1/F2 were written before it existed.

### T4 — Gallery & metadata (14 feat / 78 criteria / 41 TC)
- **Features:** FR-GAL-01–10, FR-TAG-01–04.
- **Owns:** `gallery/{AssetGrid,AssetCard,AssetDetail,SearchBar,TagFilter,RightsEditor}.tsx`,
  `hooks/{useAssets,useAllTags,useUpdateTags,useUpdateNotes,useToggleFavorite,useDeleteAsset,useUpdateAssetRights}.ts`;
  Rust `search_assets_page`, `get_all_assets`, `update_tags`, `toggle_favorite`,
  `update_notes`, `delete_asset` (ADR-0020 file removal), `update_asset_rights`
  (ADR-0022).
- **Watch for:** W3 and FR-TAG-04 are established — name every unmet `F`-criterion
  rather than re-arguing existence. FR-GAL-10 is the largest gallery feature at
  10 criteria. Rights UI (TASK-0040/0049) must be checked against LM-01's
  "NOASSERTION renders as *not established*, never blank" rule, not just presence.

### T5 — Preview & export (9 feat / 43 criteria / 23 TC)
- **Features:** FR-PREV-01–04, FR-EXP-01–05.
- **Owns:** `gallery/AssetPreview3D.tsx`, `hooks/useViewportControls.ts`,
  `export/{ExportDialog,ExportProgress}.tsx`,
  `hooks/{useExportAsset,useConvertAssetLocal,useFormatCatalog,useDownloadAsset}.ts`;
  Rust `glb.rs`, `formats.rs`, `convert/*`, `commands/{assets,conversions}.rs`,
  `storage/conversions.rs`.
- **Watch for:** W4 and FR-EXP-05 (§2.1, both sides wrong). FR-PREV-04 memory
  cleanup is IEP step 5.7 ("open/close 3D preview ×20") and has **never been run** —
  expect `NOT RUN` with that reason, not an inferred pass. ADR-0025's local-vs-remote
  conversion routing per format, the `asset_conversions` ledger and startup recovery
  of interrupted conversions are all recent and unaudited.

### T6 — Shell, auth, settings & scaffold (15 feat / 103 criteria / 66 TC — 3 members)
- **Features:** FR-KEY-01–04, FR-SET-01–05, FR-INF-01/02/03/05/06/08.
- **Owns:** `src/components/settings/*`, `common/{Sidebar,TopBar}.tsx`,
  `recovery/RecoveryScreen.tsx`, `src/app/{layout,routes}.tsx`, `src/{main,App}.tsx`,
  `src/stores/{appStore,settingsStore}.ts`,
  `hooks/{useApiKey,useKeyboardShortcuts,useRecovery}.ts`;
  Rust `security/keychain.rs`, `commands/{keychain,settings,recovery}.rs`,
  `storage/{database,recovery,recovery_protocol}.rs`, `migrations/*`,
  `tauri.conf.json`, `capabilities/*`, `.github/workflows/*`.
- **Watch for:** FR-INF-03 carries 15 criteria — the largest single feature in the
  FRD. Settings stored but never read feed §7.4's register. Do **not** re-open
  TASK-0024/0025/0050 items (§6); report only what is new, or a regression.
- **Overlap warning:** FR-SET-01/02 sit adjacent to blocked TASK-0022 (unified
  workbench). Score against the **current** UI/UX doc; if a finding exists only
  because TASK-0022 is undecided, mark it `Not yet due`.

### T7 — Verification, cross-cutting & platform plumbing (2 feat / 15 criteria / 11 TC)
- **Features:** FR-INF-04 (`MeshyClient`), FR-INF-07 (command registration).
  Chosen because their correctness is defined by *parity across the whole surface*,
  which no domain team can see from inside its own packet.
- **Three work streams, now split across two ledger tasks and two positions in the
  sequence** (see §12 and §13):
  1. FR-INF-04/07 scoring — **pass 1**, with stream 2. TASK-0064.
  2. The §7.1–§7.6 cross-cutting register — **pass 1**, needs no other packet. TASK-0064.
  3. Independent verification of T1–T6 per §8.2 — **Wave 2**, after every sweep report
     exists. TASK-0066.
- **Owns no panel.** Its verification output must not be folded into any domain
  report; rejections stay visible with reasons.
- **Extra duty from §7.6:** identify the two test files present on the 2026-12-10
  recorded stack but absent on `main`, and say why — without labelling it a coverage
  regression until the cause is named.

---

## 10. Rules binding on every team

Each rule exists because a specific past failure produced it. The citation is the
justification — do not generalise a rule beyond it.

| # | Rule | Why |
|---|---|---|
| R1 | Every claim carries reproducible `file:line`. No line, no finding. | `governance/README.md` §Grounding discipline: "paste numbers from a command run in that task". |
| R2 | **A green suite is not evidence of completeness.** G5 must quote what the test asserts. | TASK-0017: *"the existing test suite currently locks the bug in as expected behavior."* |
| R3 | Check all five gates. Never report a feature complete because its file exists. | §1: `list_dir` returned 76/76 Pass and four Must gaps survived. |
| R4 | Open **both** sides of the IPC boundary for every G1/G2 verdict. | GREB PR-05; TASK-0016 shipped a UI with no command behind it. |
| R5 | Run the named test file; report `NOT RUN` if you could not. Never infer. | TASK-0009 refused harness evidence for the real crate. |
| R6 | Search the ledger, ADRs and §6 **before** filing. A duplicate is a defect. | TASK-0006 was abandoned because TASK-0004's grounding never checked whether the panels already existed. |
| R7 | Distinguish a **gap** from a **decided cut** from **net-new awaiting an ADR**. | §4.2; the eight `blocked` tasks are not implementation debt. |
| R8 | Read-only. No source, planning-doc, lockfile or config edits. Write only your own report. | `validate-implementation` contract; doc changes go to `doc-sync`, decisions to `adr-log`. |
| R9 | Report cross-cutting observations in one line; do not enumerate another team's work. | Prevents the scope overreach the ledger repeatedly calls out ("saying otherwise is the scope overreach this programme keeps catching", TASK-0024). |
| R10 | Mark `misleading` severity explicitly. | TASK-0016's false toast; 2026-12-10 F2 (a paid artifact silently lost). |
| **R11** | **G5 quotes the assertion body, never the label or a comment.** A test bearing a `TC-` id in a comment is not evidence that id is covered — open the `expect(...)` and compare it to the criterion. | Proven twice on this baseline: `StatusBar.test.tsx:64-70` is annotated `// TC-EXP-05-01: displays total asset storage size`, states in a comment that the component renders 0, and then asserts only `getByText(/assets/i)` — a regex `getByRole`-free substring match any "…assets" string satisfies. And `TaskCard.test.tsx:85-96` is annotated for **two** ids, `TC-TASK-04-01 / TC-TASK-04-02`, but asserts `removeTaskMock` was called — neither the confirmation dialog nor the DELETE request either id requires. |
| **R12** | **`validate-implementation` Step 5's "mechanical match" premise does not hold here; do not rely on it.** That step says test names map 1:1 to `it(...)` descriptions "by reading underscores as spaces, so this is a mechanical match, not a fuzzy one". On this baseline the TC ids live in **comments**, not descriptions, so a name-match scores W1/W5 as *absent* while a comment-grep scores them *covered*. Both readings are wrong; only R11 resolves it. | The two examples in R11, plus `AssetGrid.test.tsx:1`, which claims `TC-GAL-01-01 through TC-GAL-01-04, TC-GAL-06-01` in a header comment — an honest inventory that nonetheless silently omits `TC-GAL-06-02`, the virtualization case that does not exist. And `EmptyState.test.tsx:24/60/76` + `AssetGrid.test.tsx:204/213/222`, which between them claim `TC-GAL-07-01…03` twice over for a feature the shipped UI does not implement (§2.1 W6). |
| **R13** | **Never conclude from an OR-pattern grep which alternative matched.** `grep 'A|B'` proves only that *one of* them occurs. Re-run per token, or read the matched line, before writing a claim. | Committed by this charter's own author on 2026-12-28 and caught by re-checking: grepping `useKeyboardShortcuts|EmptyState` returned only `routes.tsx` hits, read as EmptyState's — producing an inverted W6 claim (`useKeyboardShortcuts` is in fact wired at `routes.tsx:18,115`; `EmptyState` is the dead one). See §2.1's correction note. |
| **R14** | **Dedupe against ADR-declared limits, not just ledger tasks.** Read the `Consequences` / `Known limits` / `Deviation` sections of every ADR touching the packet before filing a gap. Where a limit is declared, the finding is *unowned declared limit*, never *undiscovered defect*. | Pass 1 filed CC-02 (`maxConcurrentTasks` unenforced) and the `save_completed_task` orphan as discoveries. ADR-0026 `:69-72` names both, in the same list, with the assessment id cited. |
| **R15** | **Self-check the tooling before trusting a count.** Every scripted measurement must assert its own sanity — a nonzero denominator, a known-present token found, and a hand-verified spot check — and any surprising `0` or implausibly large number is treated as a defect in the script until disproven. | Pass 1's first parser returned "0 commands registered, 51 declared" (`indexOf` matched a doc comment at `lib.rs:55`); the second returned "21 commands never invoked" (missing the dynamic invoke at `useMeshyApi.ts:50`). Both were publication-grade false findings, stopped only by reading the source behind the number. |
| **R16** | **Run the reverse-drift sweep in every pass, not only at synthesis.** For each packet: what code, rule id or feature exists that no design document specifies? Report it even when it is *good* work. | Pass 2 found a duplicated error path (`ErrorToast.tsx` vs `errors.ts`). Pass 3 step 0 found an **entire undocumented feature**: ADR-0010 mandates `FR-PREV-05` and rules `VP-15`/`VP-16`/`VP-17`, yet all four have **zero** mentions in the FRD and UI/UX docs, while `AssetPreview3D.test.tsx:324,356` cites `VP-16`/`VP-17` by name. An FRD-driven audit is structurally blind to it. |
| **R17** | **Check ADR `Follow-ups` for unapplied `doc-sync`, and report the follow-up as a finding in its own right.** An accepted ADR whose document edits were never applied leaves the design docs describing a system that no longer exists. | Of the four ADRs governing pass 3's packet, three carry doc follow-ups and at least **three were never applied**: ADR-0010 → `FR-PREV-05` + `VP-15`–`VP-17` (0 mentions); ADR-0007 `:162-167` → the FR-EXP-01 on-demand-convert note (0 mentions for `on-demand`/`Generate & Export`) and `VAL-07` (**0** in `coding_standards.md`, proposed by ADR-0007 *and* ADR-0019); ADR-0025 `:144-148` → FR-EXP-03-F2/F3 amendment. |
| **R20** | **Attribution must be mechanical, not remembered.** Any claim of the form "X is absent / unused in Y" must come from a query scoped to **both** the token *and* the file set, with the matched line printed. Never infer from a grouped per-file total, a combined alternation, or an unscoped count. | Nearly fired twice. Pass 1's inverted W6 came from an `'A|B'` alternation. Pass 4's planning grep grouped `formatCredits|hasRig|hasAnimation|hasTextures` per file, showed `CreditBalance.tsx 2`, and implied `formatCredits` was dead — it is live at `CreditBalance.tsx:7,29`. Only reading the actual line separated "unused export" from "used, but not in this panel". |
| **R21** | **Compare the `it()` title to the `test_plan` description string-for-string.** A silently *shortened* test name is a distinct defect from a substituted assertion: it removes the requirement rather than mis-asserting it, and it defeats both automated coverage methods at once. | `CreditBalance.test.tsx:55` ships `'shows a dash when the balance query fails'` where TC-KEY-03-06 specifies `credit_balance__shows_dash_and_tooltip_when_balance_query_fails` — **`and_tooltip` deleted**. A name-match finds no test; a TC-id grep finds the comment and reports covered. Rust equivalent: `get_storage_usage_inner_returns_count` asserts a count where the FRD demands bytes. |
| **R22** | **No estimate may appear in an `evidence_gate` or a ranking table — counts or nothing.** A gate is itself a claim, and it must be re-executed against source before dispatch. Recency of authorship is not evidence: the layer written *last* by the same author is the least likely to have been checked and the most likely to be trusted. **Corollary (added same day): a count derived from prose is not a count.** Every extracted figure must be reproducible by a stated rule whose variance is known; if two faithful parsers disagree, publish neither. | Six figures were wrong, all understating work: "~28"→**42** owed verdicts, "16"→**19** orphans, "~30"→**37** INF criteria, "~120"→ undeterminable, "76"→**73** findings, "4 of 13"→**4 of 14** fields; plus T1's "42 of 69" double-counted a roll-up row, and the "43 / 32 / 11" verification tallies were inferred rather than differenced. **Then the replacement failed too:** three tokenisations of the Criterion column gave totals of **154, 158 and 160** — cells like `IMG-01 F3–F7; IMG-02 F1, F3–F6` and `F5 (+F6, F8 minor)` are prose, so any total was parser-dependent. Only counts stable across all three were kept (T4 40, T5 21, T2 11); T1/T3/T6 are published as **not measured**. Sweep citations, by contrast, were 90/91 honest — **the failures were in the summary layer, never the evidence layer.** |
| **R23** | **Report tables must carry machine-readable counts in a dedicated column, not counts embedded in prose.** Where a finding enumerates criteria, write full ids (`GEN-01-F3, GEN-01-F4`), never ranges under a shared label (`F3–F9`), and never `F5 (+F6, F8 minor)`. | Direct consequence of R22's corollary: the programme could not establish its own headline total because its evidence table was prose. Fixing the format is cheaper than re-deriving the numbers, and it is what makes any future coverage gate possible — see TASK-0083. |
| **R18** | **Prior audit reports are a dedupe source, and their status tables must be re-verified rather than inherited.** | `perf-findings-asset-read-path-2026-11-08.md` lists P-02/P-03/P-04/P-09/P-12 as Open. Re-verified on `fe52f46`: **P-09 resolved** (`app_state.rs:37,133` `download_permits` semaphore, threaded through `api.rs:257,370,387,422,557`), **P-12 resolved** (`get_all_assets` 0/0, `search_assets` retired — only the `_page` variants remain), **P-04 premise stale** (`managed_asset_files` at `assets.rs:766` with five tests). P-02/P-03 genuinely open. **Three of five statuses are wrong.** |
| **R19** | **A truncated or `-First`-limited result is not an absence.** Never conclude "not present" from a list that was capped, and never from a substring match — `-SimpleMatch 'search_assets'` counts `search_assets_page`. | Three near-misses: CLAB-05's 403 handling (capped list), `managed_asset_files` (`-First 10` hid it behind 10 `remove_file` hits, making P-04 look unresolved), and `search_assets` ⊂ `search_assets_page`. |


## 11. Output contract

One file per team, in `docs/audits/`, flat, matching the existing naming style:

```
feature-completeness-2026-12-28-charter.md        (T0, this file)
feature-completeness-2026-12-28-crosscutting.md   (T7 stream 2 — pass 1)
feature-completeness-2026-12-28-generation.md     (T1)
feature-completeness-2026-12-28-postprint.md      (T2)
feature-completeness-2026-12-28-creative-tasks.md (T3)
feature-completeness-2026-12-28-gallery.md        (T4)
feature-completeness-2026-12-28-preview-export.md (T5)
feature-completeness-2026-12-28-shell-infra.md    (T6)
feature-completeness-2026-12-28-verification.md   (T7 stream 3)
feature-completeness-2026-12-28-synthesis.md      (T0, Wave 3)
```

Ten files for ten passes. `crosscutting.md` was added on 2026-12-28 when §12 became
sequential: T7's register work is mechanical enough to run first and cheap enough to
finish first, so it gets its own report rather than being buried inside
`verification.md`.

Each domain report has the same six sections, per the `validate-implementation`
output shape: **(1)** metadata table with baseline sha + commands actually run;
**(2)** the Mapper's criterion inventory; **(3)** the finding table; **(4)**
per-feature verdict roll-up; **(5)** `NOT RUN` register with reasons; **(6)**
cross-cutting observations (one line each).

**Finding row schema** (identical across teams so Wave 3 can merge without
reinterpretation):

| ID | Feature | Criterion | Priority | Expected (`DOC §x.y`) | Actual (`file:line`) | Failed gate(s) | Verdict | Severity | Recommendation | Route |
|---|---|---|---|---|---|---|---|---|---|---|

`Route` ∈ `inline-T1` · `adr-log` · `doc-sync` · `phase-gate-check` · `owner-decision`.
Every doc file stays under 2000 lines (DOC-REP-06).

---

## 12. Execution order — revised to sequential passes (2026-12-28)

> **Revision note.** This section originally specified six teams running
> concurrently. Per §8.4, subagent dispatch is unavailable in this environment, so
> Wave 1 is **six sequential passes** with the same disjoint scopes. The order below
> is therefore chosen for *yield per pass*, not for parallelism — which is why T7's
> register now runs first instead of alongside.

```
WAVE 0  T0 charter + dedupe index + baseline gate run          DONE (this file)
        └─ TASK-0057, §5 numbers, TASK-0058…0066
              │
PASS 1  T7 stream 2 + 1  cross-cutting register + INF-04/07    ← cheap, seeds all others
              │   output: crosscutting.md
PASS 2  T3   CLAB / TASK / NOTIF   (75 criteria)               2 known Must gaps + tracker.rs
PASS 3  T5   PREV / EXP            (43 criteria)               batch export, both-sides storage
PASS 4  T4   GAL / TAG             (78 criteria)               virtualization, task chain
PASS 5  T6   KEY / SET / INF       (103 criteria)              largest; 2 unwired hooks
PASS 6  T1   GEN / IMG             (69 criteria)               post-TASK-0011/0017 remediation
PASS 7  T2   POST / PRINT          (50 criteria)               post-TASK-0023 remediation
              │   output: one report per pass, six §11 sections each
              │
WAVE 2  T7 stream 3  verification (re-opens source, does not re-read reports)
        gate: every Absent/Declared-only re-checked; ≥1-in-5 Complete re-checked
              │
WAVE 3  T0 synthesis → triage → ledger → ranked remediation
        gate: zero findings without risk_level + tier + route + evidence_gate
              │
WAVE 4  remediation execution                                   ✂ OUT OF SCOPE
```

### Why this pass order, and what changed

1. **Wave 0 still blocks everything**, for two independent reasons both drawn from
   recorded failure: without a frozen rubric each pass invents its own bar and Wave 3
   cannot merge the tables, and without the dedupe index passes re-file settled work —
   TASK-0006 was abandoned precisely because the prior grounding never checked whether
   the panels already existed.
2. **The register moves from last-ish to first.** It is mostly grep over the whole
   tree, needs no other pass's output, and the dead-importer sweep inside it is what
   found W1, W4, W5 and W6. Running it first means every subsequent pass starts from
   a known list of unreachable code instead of rediscovering it packet by packet —
   which partly recovers what losing parallelism costs.
3. **T3 → T5 → T4 before T6 → T1 → T2**, ordered by expected finding yield. T3 holds
   two confirmed Must gaps plus a 1,214-line Rust module merged ten days ago and never
   audited. T1 and T2 sit last precisely *because* TASK-0011/-0017/-0023 already
   remediated them; they are the packets most likely to come back `Complete`, which
   makes them the right place to spend remaining budget on verification rather than
   discovery.

   > **Heuristic corrected after pass 5 — measured, not argued.** Two successive
   > revisions of this rule have now been falsified by yield data:
   > T3 11/75 = **0.147** · T5 12/43 = **0.279** · T4 17/78 = **0.218** ·
   > T6 11/103 = **0.107** (lowest). Pass 4 concluded "recency of remediation predicts
   > coverage"; pass 5's own packet was never remediated and came back the *sparsest*.
   > **The real driver is spec precision.** `SET-01`/`SET-02` are written as exact class
   > lists and were implemented almost verbatim; the dense packets (`PREV`/`EXP` one-liners,
   > `GAL`/`TAG` display rules) are where the FRD is terse. So passes 6–7 should weight by
   > **how precisely the criterion is stated**, not by code age — and because generation and
   > post-processing criteria are unusually detailed (per-field tables from TASK-0011/-0017/-0023),
   > they are now expected to be *verification* passes rather than discovery passes.
   > The lesson is about the method, not the order: three ordering heuristics have been
   > overturned by measurement, which is exactly why passes report density and the next
   > pass consumes it.
   >
   > **Pass 6 falsified the pass-5 revision; the surviving rule is pass 4's, at file
   > granularity.** Pass 6's criteria are the *most* precise in the FRD (exact credit figures,
   > `meshy-t1`/`meshy-t2`, polycount 100–15,000, 1–5 reference images) and the packet came back
   > the **worst** in the programme: **42 of 69 criteria failing (0.61)** vs T5 0.279, T4 0.218,
   > T3 0.147, T6 0.107. Spec precision had no predictive power. What did: **whether any commit
   > whose purpose was feature-completeness for that specific file ever happened.** Per-file
   > `git log` — `ImageGenPanel.tsx` and `PromptEditor.tsx`: **1 commit each, the 2026-08-25
   > initial release**; `TextTo3DPanel`/`ImageTo3DPanel`/`ModelSelector`/`MultiImagePanel`: 2
   > commits, last `958bd8c` 2026-08-26; `PostProcessPanel`: 4, last 2026-09-05. And inside the
   > packet the rule holds file-by-file: `MultiImagePanel`, expanded **by name** in `958bd8c`,
   > scores 5/6; `ImageGenPanel`, never touched, scores 1/6. Note the distinction that broke the
   > earlier formulations — generic refactors and IPC-conformance commits touch many files without
   > adding feature breadth, so raw commit count is also the wrong signal.
   >
   > **Two consequences for TASK-0065 synthesis.** (1) Rank remediation by **failing-criterion
   > count weighted by severity**, not by finding count: T6 filed 11 narrow findings and looked
   > sparse while T1 filed 10 spanning up to 12 criteria each, so finding-count inverts the real
   > priority order. (2) **IPC-parity-style tooling is structurally blind to the dominant class
   > here** — the type layer is *ahead* of the form layer (G1/G2 pass, G3 fails), so a command and
   > a typed field can both be "complete" while no UI ever collects them. Completeness checks must
   > diff declared request-body fields against the body each panel actually sends.
   >
   > **Third revision — the density figures in this note were themselves wrong (R22).** The
   > numbers quoted above (0.147 / 0.279 / 0.218 / 0.107 / 0.147) are **findings-per-criterion**,
   > while T1's "42 of 69 = 0.61" is a **failing-criteria rate**; the two were placed in one column
   > and compared. Recounted with global dedupe, **three faithful tokenisations disagreed** — totals of
   > **154, 158 and 160** — because the Criterion cells are prose, not data
   > (`IMG-01 F3–F7; IMG-02 F1, F3–F6`, `F5 (+F6, F8 minor)`, `(beyond F1–F5)`). So only counts
   > reproduced identically by all three are kept: **T4 40, T5 21, T2 11**; **T1, T3 and T6 are not
   > measured**. Two conclusions in this section therefore **do not hold**: T1 is *not* uniquely the
   > worst (T4 = 40 against T1's 39–41), and T6 is *not* the sparsest (T2 = 11 is lower in every
   > variant). **What survives is the metric change itself** — ranking by distinct failing criteria
   > rather than ticket count is still correct, and still the reason the ordering differs from the
   > original six-team plan. The heuristic has been overturned three times and the *units* once; the
   > durable lessons are **R22** (counts, never estimates) and **R23** (make the count a field, not a
   > sentence — see TASK-0083, which must land before any T1/T3/T6 ordering is claimed).
4. **Verification still cannot precede discovery.** §8.4 states plainly that this
   pass is now procedural independence, not reviewer independence, and that its
   confidence should be read as lower.
5. **Wave 4 stays behind a hard gate.** The audit ends at tracked, routed, ranked
   work.

### Gate criteria per wave

| Wave | Pass condition | Who checks |
|---|---|---|
| 0 → 1 | This charter exists at v1.1.0 (corrections applied); §5 numbers reproducible; 7 packets issued with explicit feature IDs; R1–R12 briefed | T0 |
| 1 → pass 2 | `crosscutting.md` exists: dead-importer list, reverse-drift pairs, settings-never-read list, substitution-test list, ADR-0023 disposition, 0051–0055 reconciliation, §7.6 two-missing-files answer, and INF-04/07 verdicted | T0 |
| pass 7 → Wave 2 | Seven reports total (`crosscutting.md` + six domain reports); every domain report has the six §11 sections; no finding lacking `file:line`; no §6 duplicate | T0 spot-check |
| Wave 2 → 3 | Every `Absent`/`Declared-only` verdict confirmed or rejected **with reason**, each reason citing a file read performed in *that* pass (§8.4); rejected findings retained | T7 stream 3 |
| 3 → done | Every surviving finding has `risk_level`, `capability_tier`, `route`, `evidence_gate`; ledger synced; ranked plan in IEP column format | T0, then owner review |

### Estimated effort

Rough, stated so a slip is visible rather than silently absorbed. **Sequential, per
§8.4** — no pass can overlap another, so these add rather than parallelise.

| Stage | Passes | Estimate |
|---|---|---|
| Wave 0 | charter + corrections | done (this session) |
| Pass 1 | T7 register + INF-04/07 | 1 session |
| Passes 2–7 | T3, T5, T4, T6, T1, T2 | 6 sessions (T6 may need 2 at 103 criteria) |
| Wave 2 | verification | 1–2 sessions |
| Wave 3 | synthesis | 1 session |

**Total ≈ 9–11 sequential sessions**, no human time until the Wave 3 review, plus any
`adr-log` confirmations that findings trigger downstream. The prior figure of
"10–12 agent-sessions" was the same work compressed by parallelism that is not
available; wall-clock cost is roughly an order of magnitude higher even though the
session count is similar.

---

## 13. Ledger entries written by Wave 0

Recorded as TASK-0057 … TASK-0066 (highest existing id is 0056; ids 0051–0055 are
an unused gap and are **not** reused — see §7.4). `status: pending`, `owner`
unassigned until dispatch. Full entries live in
[`docs/governance/task-manifest.yaml`](../governance/task-manifest.yaml).

| ID | Task | Tier | Risk | blocked_by |
|---|---|---|---|---|
| TASK-0057 | Charter, rubric, dedupe index, baseline gate run | T2 | 1 | — (completed by this file) |
| TASK-0058 | T1 sweep — GEN-01–07, IMG-01–02 | T2 | 0 | 0057 |
| TASK-0059 | T2 sweep — POST-01–07, PRINT-01–03 | T2 | 0 | 0057 |
| TASK-0060 | T3 sweep — CLAB-01–07, TASK-01–07, NOTIF-01–03 | T2 | 0 | 0057 |
| TASK-0061 | T4 sweep — GAL-01–10, TAG-01–04 | T2 | 0 | 0057 |
| TASK-0062 | T5 sweep — PREV-01–04, EXP-01–05 | T2 | 0 | 0057 |
| TASK-0063 | T6 sweep — KEY, SET, INF-01/02/03/05/06/08 | T2 | 0 | 0057 |
| TASK-0064 | T7 stream 1+2 — INF-04/07 + cross-cutting register (pass 1) | T2 | 1 | 0057 |
| TASK-0066 | T7 stream 3 — independent verification of every sweep verdict (Wave 2) | T2 | 1 | 0058–0064 |
| TASK-0065 | Wave 3 synthesis, triage, routing, ranked remediation plan | T2 | 1 | 0066 |

TASK-0064 was **split** on 2026-12-28. Its first draft carried a dependency
contradiction: it was marked `blocked_by` all six sweeps while two of its three
streams were specified to run *alongside* them. With §12 now sequential, the register
pass is the programme's first executable action, so folding it behind the sweeps would
have left the ledger asserting a dependency that the plan itself contradicts. Streams
1+2 → TASK-0064 (blocked only by the charter); stream 3 → TASK-0066 (blocked by the
sweeps, because verification with nothing to check is theatre).

Synthesis is its own entry rather than a step inside TASK-0066, so that the
verifier and the synthesizer stay separately accountable in the record — the
distinction only matters if they can be attributed to different owners.


Risk is **0** for the six sweeps: read-only, zero blast radius, fully revertable
by deleting a report file. Risk **1** for the charter and T7 because they bind
later work and T7's verdicts gate remediation dispatch. Neither axis is T3:
nothing here decides an Architectural, Contract, Security or Dependency question.
Findings that *imply* one get routed to `adr-log`, whose human confirmation gate
is unchanged by this programme.

## 14. Limitations of this audit — read before trusting a `Complete`

Stated so the report cannot be over-read. The charter's own credibility depends on
declaring its ceiling.

1. **Static + unit-test evidence only.** No team runs the desktop app. A feature
   can pass G1–G5 and still fail at runtime. The 2026-11-08 E2E/UI QA found exactly
   this class ("StatusBar renders '0 assets' while the gallery shows 13 cards") —
   that finding is **still live on `main`** (§2.1 FR-EXP-05).
2. **No live Meshy API.** Credit costs, real response shapes and undocumented
   defaults are unverifiable. Expect a substantial `NOT RUN` register; TASK-0023's
   printability mapping is the standing example.
3. **Single platform.** Windows only. IEP 5.9's four-target matrix and the Tauri
   build smoke are not covered — CI parity (§5 item 12) is unrun here.
4. **The phase boundary is nearly irrelevant here — corrected after grounding.**
   FRD §4.3 counts features per phase as **3 / 5 / 9 / 35 / 23 / 1**. Phase 5 holds
   exactly **one** feature, FR-SET-05, and it is already specified in §5.15 — so
   "not yet due" applies to essentially nothing at feature level and must **not** be
   used as a soft `Complete`-by-default. Teams score all 76 features as due.
   What is genuinely unrun is a different category: IEP §9's Phase-5 *gate
   activities* (5.7 memory-leak ×20, 5.8 a11y audit, 5.9 four-platform matrix) and
   the `npm run build` / installer smoke that §5 item 12 marks as not run. Record
   those as `NOT RUN` against the specific IEP step, never as `Not yet due`
   against a feature. An earlier draft of this section said "Phase 5 is largely not
   yet due", which would have handed every team a licence to under-report.
5. **The rubric can under-report over-engineering.** It measures spec → code, not
   code that exceeds or contradicts spec without an ADR. §7.4's reverse-drift sweep
   is the only counterweight, and it is sampled, not exhaustive.
6. **Docs may be wrong, and then a correct verdict is still wrong.** §7.1's 81
   violations mean some criteria are documented stale. Where a team's finding
   depends on a doc claim that contradicts an accepted ADR, it must file the
   contradiction, not pick a side.

### Owner decisions this audit will *not* make

Blocked ADRs TASK-0013/0014/0015/0018/0019/0020/0021/0022 stay blocked; they are
not audit findings. If Wave 3 produces a decision brief, it follows the
TASK-0039 pattern — one page, a recommended default per item, each marked
reversible or irreversible — and nothing writes an ADR without `adr-log` Step 5.

---

*End of charter. Wave 1 does not begin until this file, §5's numbers and
TASK-0057…0066 are on disk.*



