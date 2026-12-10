# ADR-0024: Startup Chunk Graph — No Vendor `manualChunks`, Enforced Bundle Budget

| Field | Value |
|---|---|
| **Status** | Accepted |
| **Date** | 2026-12-04 |
| **Deciders** | Owner, via the `adr-log` Step 5 weight gate (2026-12-04). Selected Option A: restate PRF-10 / BDL-02 / RND-10 in startup-closure terms with **no chunk names**, enforcement pointed at `npm run bundle:check`, full 6-location doc list handed to `doc-sync`. |
| **Phase** | Phase 4 — closes the Phase-4 code-splitting gate (`implementation_execution_plan.md:228`, `gap_assessment_documentation.md:394`). Applies to all later phases. |
| **Related rules/features** | BDL-01, BDL-02, BDL-03, BDL-04, BDL-05, BDL-06; PRF-10, PRF-11, PRF-12, PRF-13; RND-10; NFR-INF-01-1, NFR-INF-01-2, NFR-INF-01-3 |
| **Supersedes** | None |

## Context

**Trigger:** An audit of build optimisation, prompted by the observation that no
commit had touched `vite.config.ts`, `package.json`, `Cargo.toml`,
`tauri.conf.json` or `.github/workflows/` since `aeebe85` (#15, 2026-11-23) while
~10 feature commits landed afterwards. Measuring the built output showed the
startup path carrying 1.08 MB of Three.js.

Satisfies needs-an-ADR criteria **1** (Architectural — reverses a documented
build-config decision), **2** (contradicts four existing rule IDs across four
planning docs), **4** (a new contradiction discovered during implementation:
PRF-10 names a chunk that this decision causes to stop existing) and **6**
(expensive to re-litigate — the rejected option was measured, and would be
retried without a record).

`docs/UI_UX_Documentation.md` §6.3 defines six bundle rules (BDL-01–06) and names
`rollup-plugin-visualizer` as their enforcement. That plugin was never a
dependency and no CI job ever ran it, so the rules were prose rather than
controls. Measured at `f9ca6bd`, **three of the six were violated**:

| Rule | Requirement | Measured at HEAD | Verdict |
|---|---|---|---|
| BDL-01 | initial JS ≤ 300 KB gzipped | 457.0 KB gz | **violated** (+52%) |
| BDL-02 | Three.js loads only when the preview opens | `dist/index.html` emitted `<link rel="modulepreload">` for the 1108.3 KB chunk | **violated** |
| BDL-03 | CreativeLabPanel lazy-loaded on its tab | static import in `src/app/routes.tsx`, as were all eight sibling panels | **violated** |
| BDL-04 | Biome bans `from 'three'` outside the preview | no `noRestrictedImports` in `biome.json` **or** `eslint.config.js` | unenforced |
| BDL-05 | Biome bans lucide barrel imports | absent from both linter configs | unenforced |
| BDL-06 | Devtools behind `import.meta.env.DEV` | `main.tsx:23` | **met** |

66.6% of everything parsed at launch was 3D code reachable only from
Gallery → select an asset. This also breaches NFR-INF-01-2 (`≤ 300 KB gzipped`)
and pressures NFR-INF-01-1 (`window launches in ≤ 3 seconds`).

**Root cause — verified, not inferred.** `build.rollupOptions.output.manualChunks`
claimed `three`, `@react-three/fiber` and `@react-three/drei` into a named
`three-vendor` chunk. That dragged fiber's transitives (`scheduler`,
`react-reconciler`) into the same chunk. The entry needs `scheduler` via
`react-dom`, so Rollup gave the entry a hard **static** edge to the whole chunk.
A module-placement probe over the built output found `scheduler` present in
`three-vendor` **only**. The `React.lazy()` boundary in `AssetDetail.tsx` was
correct and was silently defeated by the config. The same mechanism inverted the
React split: React's core landed in `query-vendor`, while `react-vendor` was a
3.8 KB `react-dom` shim importing React *from* `query-vendor`.

**Constraints found:**
- `coding_standards.md:1601` **PRF-10** — "The `three-vendor` chunk is lazy-loaded
  via `React.lazy()`." Violated; and its wording presumes a chunk name this
  decision removes, so the rule itself must be restated (criterion 4).
- `coding_standards.md:97` §4 — maps Vite 6 to "Manual chunks for react-vendor,
  three-vendor, query-vendor". The config no longer exists.
- `UI_UX_Documentation.md:385` **RND-10** — enforcement column reads
  "Vite manualChunks + React.lazy"; half of that is now gone.
- `UI_UX_Documentation.md:404-405` **BDL-01/02** — BDL-01 *mandates* the
  `manualChunks` config that causes the BDL-02 violation. The two rules contradict
  each other, and BDL-01's "before code-splitting" wording is ambiguous enough
  that nothing could ever fail against it.
- `UI_UX_Documentation.md:1116, 1147` — two release-checklist lines keyed to the
  `three-vendor` chunk name and the 300 KB figure.
- `feature_requirements_documentation.md:374` **NFR-INF-01-2** — the same 300 KB
  budget restated as an NFR.
- `technical_stack_documentation.md:337-350` — prints the literal `vite.config.ts`
  including the `manualChunks` block; `:694` states Three.js "is split into a
  separate Vite chunk (`three-vendor`) to avoid blocking the initial app load".
- `technical_design_document.md:1843` — bundle-size row: "Code-splitting via React
  lazy() for heavy panels (3D viewer, Creative Lab)".
- `implementation_execution_plan.md:228` and `gap_assessment_documentation.md:394`
  — the Phase-4 gate row: "Verify code-splitting (three-vendor chunk lazy-loads) …
  Bundle analyzer confirms lazy chunks". Never actually verified. (An earlier draft
  of this ADR mis-attributed this row to `technical_design_document.md` §5.5 and to
  `feature_requirements_documentation.md:228`; `git grep "Verify code-splitting"`
  shows it exists in exactly those two files.)
- `Github_Repository_Expectations.md` §4.1 — root layout is a control; the new
  script lives under `scripts/`, so no root entry is added (`npm run
  layout:check` still reports 26 tracked top-level entries).

**Precedent search record:**
- **Searched:** `manualChunks`, `code-split`, `codesplit`, `chunk`, `bundle size`,
  `lazy` (case-insensitive); rule namespaces `BDL-0[1-6]`, `PRF-1[0-3]`, `RND-10`,
  `NFR-INF-01`.
- **Searched in:** all root-level planning docs under `docs/*.md` (14), plus
  `docs/adr/*.md` (23 existing ADRs), `biome.json`, `eslint.config.js`,
  `vite.config.ts`, `package.json`.
- **Result:** **no prior ADR touches the chunk graph or bundle size.** ADR-0014
  governs installer *targets* (msi/dmg/deb/appimage) — a different axis. ADR-0003
  (preview lighting) and ADR-0006/0010 (viewport-control registry) touch the 3D
  preview but not bundling. The governing *prose* precedent is
  `scripts/check-root-layout.mjs`: "A rule that nothing checks is documentation of
  an intention, not a control; that is the same failure class as DEP-06." The
  governing *remedy* precedent is **ADR-0017**, which fixed DEP-06 by restating an
  unenforceable rule as a mechanically-checkable policy behind a CI gate. This ADR
  applies that same remedy to BDL-01–03.


## Options Considered

| Option | Pros | Cons | Conflicts With |
|---|---|---|---|
| **A. Remove `manualChunks` entirely; no vendor splitting** | Measured −55.5% startup raw on its own; total bundle unchanged (bytes moved off the critical path, not deleted); the existing `React.lazy()` boundary works as written; zero config to maintain; cannot drift when Rollup renames chunks | A single 654 KB entry chunk before the panel split (523 KB after); no long-term cache granularity | None, once BDL-01/02/03, PRF-10, RND-10, CSD §4 and TSS §4.3 are restated (handed to `doc-sync`) |
| **B. Function-form `manualChunks` claiming `three`/`three-stdlib`/`@react-three`** | Keeps named vendor chunks, so existing doc wording survives | **Measured and rejected** — startup stayed at 1673.0 KB raw and the Three.js chunk remained statically reachable. Any rule that claims `@react-three/fiber` reproduces the `scheduler` edge | BDL-02, PRF-10, NFR-INF-01-2 (all still violated) |
| **C. Keep `manualChunks`, additionally claiming `scheduler`/`react-reconciler` into a react-vendor chunk** | Preserves named chunks; could break the edge | Couples build config to React's internal module graph; breaks silently on any React minor bump; not verified to work | PRF-10 wording still names a chunk whose contents are arbitrary |
| **D. Leave the config; raise BDL-01's budget to fit 457 KB** | Zero code change | Legalises the BDL-02 violation instead of fixing it; 1.08 MB still parsed at every launch; NFR-INF-01-1 pressure remains | BDL-02, PRF-10, RND-10, NFR-INF-01-1 |

**Measured evidence** (`node scripts/check-bundle-budget.mjs --report`; gzip = zlib level 6):

| Stage | Startup raw | Startup JS gz | Three.js in startup? |
|---|---|---|---|
| Baseline at `f9ca6bd` | 1663.4 KB | 457.0 KB | **yes** (1108.3 KB) |
| Option A alone (`manualChunks` removed) | 740.3 KB | 205.3 KB | no |
| A + nine panels lazy-loaded | **609.7 KB** | **167.1 KB** | no |
| Option B (function-form), measured separately | 1673.0 KB | — | **yes** |
| Regression probe (Option A reverted after panel work) | 1533.4 KB | 417.5 KB | **yes** (1121.3 KB) — gate exited 1 |

Net: **startup JS gzipped 457.0 → 167.1 KB, a 63.4% reduction.** The regression
probe confirms the new gate fails on both BDL-02 and BDL-01 with exit code 1.
Vite's `>1000 kB` chunk-size warning disappeared. Full suite after the change:
68 files / 537 tests passing (531 on the `main` base, which lacks the unmerged
recovery stack's tests); `biome check` clean on 161 files; `tsc --noEmit`
clean; `layout:check` and `deps:check` passing.

## Decision

**Remove `build.rollupOptions.output.manualChunks` from `vite.config.ts` entirely,
lazy-load the nine generate panels, and enforce BDL-01/02/03 mechanically with a
CI gate that asserts the chunk-graph mechanism rather than a chunk name.**

1. `vite.config.ts` — delete the `manualChunks` block. Do not vendor-split. Tauri
   embeds `frontendDist` in the binary and serves it from a custom protocol, so
   there is no HTTP cache to preserve across chunk boundaries; vendor splitting
   costs a static edge and buys nothing here.
2. `src/app/routes.tsx` — lazy-load all nine generate panels via the named-export
   idiom `.then((m) => ({ default: m.X }))`, each wrapped `ErrorBoundary >
   Suspense` through a new `PanelBoundary` helper so a rejected chunk load lands
   on the existing `GeneratePanelFallback`. `ErrorBoundary` must be the outer
   element: a rejected dynamic import surfaces as a render error, which only an
   ancestor boundary can catch.
3. New `scripts/check-bundle-budget.mjs` (`npm run bundle:check`), wired into the
   existing CI `frontend-checks` job after a real `npm run build`. It walks
   `dist/index.html` → entry → **static** imports only, and asserts both the
   budget and the mechanism.
4. A build-free source-level guard in `src/lib/runtime-guardrails.test.ts`, so the
   regression also fails in `npm run test:guardrails` without needing a build.

**Newly proposed rule ID(s)** (marked proposed — they do not exist in
CSD/UI-UX/FRD until `doc-sync` applies them):

- `BDL-01` (restated, proposed) — The **startup closure** — the entry chunk plus
  every chunk reachable from it by static `import` only, excluding dynamic
  `import()` edges — must not exceed **185 KB gzipped**. Budget = the measured
  167.1 KB plus ~10% headroom; ratchet down, never raise without an ADR.
  *Enforcement: `npm run bundle:check` in CI `frontend-checks`.*
- `BDL-02` (restated, proposed) — No Three.js / R3F / drei code may be statically
  reachable from the entry chunk; it is reachable only through a dynamic
  `import()` behind `React.lazy()` + `Suspense`. Stated as a **graph property, not
  a chunk name**, so it cannot drift when Rollup renames chunks.
  *Enforcement: `npm run bundle:check` (no `/three/` chunk in the startup closure)
  + `runtime-guardrails.test.ts`.*
- `BDL-03` (restated, proposed) — Every generate panel is lazy-loaded, so only the
  active tab's chunk is fetched. Because all nine are **named** exports the
  boundary must use `.then((m) => ({ default: m.X }))`; the previously documented
  `React.lazy(() => import('./X'))` assumes a default export and would resolve to
  `undefined`. *Enforcement: `runtime-guardrails.test.ts`.*
- `PRF-10` (restated, proposed) — CSD mirror of BDL-02, in graph terms.
- `RND-10` (proposed correction) — enforcement column becomes
  "`npm run bundle:check` + React.lazy/Suspense", dropping the `manualChunks` half.
- `BDL-07` (new, proposed) — No `manualChunks` entry may name a package reachable
  from both the entry and a dynamic boundary. Vendor splitting is omitted from
  this project's build config by default; reintroducing it requires an ADR.
- `BDL-04` / `BDL-05` (proposed correction) — the enforcement column must not
  claim "Biome lint" until a `noRestrictedImports` rule actually exists in
  `biome.json` or `eslint.config.js`. Neither does today.

## Consequences

**Positive:**
- Startup JS gzipped falls 63.4% (457.0 → 167.1 KB); startup raw falls 63.3%
  (1663.4 → 609.7 KB). Directly serves NFR-INF-01-1 (≤3 s launch) and brings
  NFR-INF-01-2 (≤300 KB gz) into compliance for the first time — with 44% margin.
- BDL-01, BDL-02, BDL-03, PRF-10 and RND-10 move from prose to controls. The
  Phase-4 gate "Bundle analyzer confirms lazy chunks" is finally real, and is
  checked on every PR rather than at a phase boundary.
- The gate asserts the **mechanism**, so it catches a reintroduced `manualChunks`
  even if the total happened to fit the budget — verified by deliberate regression
  probe (exit 1, both rules firing).
- Eighteen chunks are now lazy; only the active generate tab's code is fetched.
- Rules are stated as graph properties, so they survive Rollup renaming chunks.

**Negative:**
- Chunk names change: `react-vendor`, `query-vendor` and `three-vendor` are no
  longer emitted. Six documents reference those names and are now stale until
  `doc-sync` runs (list below).
- `frontend-checks` gains a `npm run build` step (~30 s locally, 4.2 s measured on
  a warm cache). Counted against NFR-INF-01-3 (CI ≤10 min/platform); the job has
  ample headroom, and folding into an existing job avoids a second `npm ci`.
- The entry is a single 523 KB chunk with no vendor split. Correct for an
  embedded-asset desktop app, but would need revisiting if this frontend ever
  ships to a browser where HTTP caching matters.
- `dist/` must exist for `bundle:check`; running it before `npm run build` exits 1
  with an instruction rather than silently passing.

**Follow-ups:**
- **Docs to update (handed to `doc-sync` — `adr-log` does not edit these):**
  1. `docs/UI_UX_Documentation.md` §6.3 lines 404-406 — restate BDL-01 (startup
     closure, 185 KB gz), BDL-02 (graph property, no chunk name), BDL-03 (named
     export idiom); add BDL-07; correct the BDL-04/05 enforcement column; replace
     the `rollup-plugin-visualizer` reference with `npm run bundle:check`.
  2. `docs/UI_UX_Documentation.md` line 385 — RND-10 enforcement column.
  3. `docs/UI_UX_Documentation.md` lines 1116, 1147 — release-checklist items
     keyed to the `three-vendor` name and the 300 KB figure.
  4. `docs/coding_standards.md` line 1601 — PRF-10 restated in graph terms.
  5. `docs/coding_standards.md` line 97 — §4 Vite 6 row ("Manual chunks for
     react-vendor, three-vendor, query-vendor").
  6. `docs/technical_stack_documentation.md` lines 337-350 — the printed
     `vite.config.ts` block still shows the deleted `manualChunks`; line 694 —
     the `three-vendor` claim.
  7. `docs/feature_requirements_documentation.md` line 374 — NFR-INF-01-2 figure
     and its BDL-01 cross-reference. (The Phase-4 "Verify code-splitting" row is
     *not* in this doc — see items 8 and 9.)
  8. `docs/gap_assessment_documentation.md` line 394 — the Phase-4 gate row
     "Verify code-splitting (three-vendor chunk lazy-loads) | TSS §4.3, CSD §13 |
     Bundle analyzer confirms lazy chunks | Phase 4 gate".
  9. `docs/implementation_execution_plan.md` line 228 — the identical Phase-4 gate
     row.
  10. `docs/technical_design_document.md` line 1843 — bundle-size row.
  11. `docs/CHANGELOG.md` — new entry; note line 192's historical claim
      ("Three-vendor chunk … code-split for lazy loading") was not true as shipped.
  12. `docs/adr/README.md` — index row for ADR-0024.

  **Applied 2026-12-04** via `docs/doc-sync/2026-12-04-adr-0024-sync-plan.md`.
  Application surfaced **13 further stale sites in 2 additional docs** that this
  list had missed, because they repeat BDL-01's *number* without naming the rule:
  `Github_Repository_Expectations.md:1254` (PR checklist) and `test_plan.md:52,73`
  (the `GATE` toolchain row and test case **TC-INF-01-06**, whose very identifier
  was `bundle__initial_js_is_under_300kb_gzipped`); plus `coding_standards.md:115`
  (§2 alignment row claiming "BDL-01–06 **enforced**"), `:1609` (**PRF-18**, a
  rule this ADR had not catalogued, duplicating BDL-01's 300 KB figure), `:2092`
  (§19 cross-ref index), `UI_UX_Documentation.md:1182,1401`, and the row-5.6 /
  Quality-Gate prose in `GAP:395,405` and `IEP:229,239`. All are corrected in the
  sync plan's "Additions found during application" table. Nine design docs were
  version-bumped, not seven.
- **Tests added:** `runtime-guardrails.test.ts` — "keeps Three.js and the generate
  panels off the startup path (BDL-02/BDL-03)"; `routes.test.tsx` — two assertions
  converted from `getByTestId` to `await findByTestId` because the panels now
  suspend.
- **Tech debt to register:** BDL-04 and BDL-05 still claim Biome enforcement that
  does not exist in either linter config. Either add `noRestrictedImports` rules
  or correct the column — out of scope here, since neither rule was violated by
  the current source.
- **Deferred (from the same audit, not addressed):** CI `build-smoke` runs full
  installer bundling on 3 OSes per PR; the 283 KB `THIRD_PARTY_NOTICES` `?raw`
  chunk; Geist font subsetting (~30 KB of unused subsets) and the duplicate
  `--font-sans` token at `globals.css:29` vs `:89`; `tokio` `features=["full"]`
  and `rusqlite` `bundled` compile cost; `@tanstack/react-query-devtools` listed
  under `dependencies` rather than `devDependencies`.

## References

- `docs/UI_UX_Documentation.md` §6.1 (RND-10), §6.3 (BDL-01–06), §14 checklists
- `docs/coding_standards.md` §4 mapping row, §19.1 (PRF-10–13)
- `docs/feature_requirements_documentation.md` NFR-INF-01-1/-2/-3
- `docs/technical_stack_documentation.md` §4.3 (Vite config), §7.3 (Three.js)
- `docs/technical_design_document.md` bundle-size row (line 1843)
- `docs/implementation_execution_plan.md` line 228 and
  `docs/gap_assessment_documentation.md` line 394 — the Phase-4 code-splitting gate
- Related ADRs: **ADR-0017** (remedy precedent — restate an unenforceable rule as
  a checked policy), ADR-0014 (bundle *targets*, a different axis), ADR-0013
  (single-source-of-truth enforcement pattern), ADR-0003 / ADR-0006 / ADR-0010
  (3D preview, not bundling)
- `scripts/check-root-layout.mjs` — the DEP-06 "rule that nothing checks" diagnosis
- `scripts/check-bundle-budget.mjs`, `vite.config.ts`, `src/app/routes.tsx`,
  `src/lib/runtime-guardrails.test.ts`, `.github/workflows/ci.yml`
