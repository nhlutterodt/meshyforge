# Doc-Sync Plan — ADR-0027 Warning Queue (TASK-0058)

| Field | Value |
|---|---|
| **Date** | 2026-12-30 |
| **Trigger** | `check-docs.mjs` W2 review queue: four living docs last-committed before ADRs that list them under Docs Affected (security_threat_model.md ← ADR-0008/0009/0014; SECURITY.md ← ADR-0020; CONTRIBUTING.md ← ADR-0016; rust_type_definitions.md ← ADR-0018/0019) |
| **Status** | **APPLIED 2026-12-30** (owner approved "address the warnings" at the plan review, Act-mode switch 2026-12-30). Grounded by the meshyforge-security-review checklist (no new rules invented; residual risks stay informational) |
| **Docs affected** | `SECURITY.md`, `CONTRIBUTING.md`, `rust_type_definitions.md` (1.0.1 → 1.1.0), `security_threat_model.md` (1.0.1 → 1.1.0), `docs/CHANGELOG.md` |

## Per-doc hunks and the code evidence behind each claim

1. **`SECURITY.md` §Local Data** — the ADR-0020 claim "deleting removes managed
   files" was verified true, not assumed: `src-tauri/src/commands/assets.rs`
   now implements files-first deletion with the per-file fail-closed
   containment check (the old "does not delete files" comment was rewritten
   citing ADR-0020), and `src/components/gallery/AssetDetail.tsx` enumerates
   the destroyed files before confirmation (OW-3). Hunk: state irreversibility,
   abort-with-row-intact semantics, and the pre-delete file enumeration.
2. **`CONTRIBUTING.md`** — three gaps: (a) the MockRuntime IPC round-trip
   harness (ADR-0016, `src-tauri/tests/ipc_round_trip.rs`, CSD IPC-11) was
   absent from the Backend testing section; (b) the new `docs:check` gate was
   absent from Common Commands and the PR checklist; (c) a duplicated
   `## License` section (structural defect found while editing, removed —
   first section already covers MIT + DCO).
3. **`rust_type_definitions.md` → v1.1.0** — the §5 preamble already carries
   an ADR-0015 pointer blockquote ("defined there … not here"). Same pattern
   extended: pointer blockquotes for the legal-metadata types
   (`PlanTier`/`RightsPredicate` + nested `rights` on `AssetRow`, derived in
   Rust only per ADR-0018 D3; capture command ADR-0022; `ExportRecord`
   sidecar ADR-0019 — all verified present in `src/lib/meshy-types.ts`,
   `src-tauri/src/meshy/models.rs`, `src/components/gallery/RightsEditor.tsx`)
   and for the ADR-0025/0026 type families (`src-tauri/src/formats.rs`,
   `storage/conversions.rs`, `TrackedTaskView` in `storage/tracking.rs`).
   No type bodies duplicated — a second copy is what drifts.
4. **`security_threat_model.md` → v1.1.0** — additive updates (no table-cell
   rewrites, the doc's §3–§9 rule mappings remain as authored):
   - §2: recovery process-mode and the Rust task tracker cross boundaries
     the v1.0.1 model didn't describe; both narrow rather than widen them.
   - §6/§8: persistence-integrity controls (ADR-0008/0009), deletion
     containment (ADR-0020), sidecar out-of-sandbox write (ADR-0019 SEC-A),
     conversion temp+re-verify (ADR-0025).
   - §10: per-item status recheck table — #1 partially (OS-store trust roots
     in `Cargo.toml`, test-pinned in `runtime-guardrails.test.ts`; pinning
     still open), #2 partially (content-signature + SHA-256 ledger; no
     provider hashes exist), #3 open (register = TASK-0025 audit §addendum
     / TASK-0050), #4 partially (identity documented in GREB §10), #5 open
     (`ci.yml` has no `permissions:` block; actions remain tag-pinned),
     #6 ongoing-accepted restated at ADR-0014 platform scope.

## Verification

After the hunks: `npm run docs:check` → PASS with **zero W2 warnings**; all
four docs' git dates ≥ every ADR listing them. Residual-risk items #3/#5 stay
open by design — the table records reality rather than claiming closure.

## CI feedback follow-up (2026-12-30, same pass)

The new `docs-check` job caught a class no local run could see: `e2e-ui-qa-2026-11-08.md`
and `perf-findings-asset-read-path-2026-11-08.md` anchored their baselines to branch-tip
commits (`48cbbcf`, `517f595`) that exist only in the author's local clone — squash merges
never carry branch tips into `main`, so the anchors were unresolvable on a fresh checkout
(AUD-01 ×2 in CI). Both rows are re-anchored to `6f21996` (the main commit on the audit
date) with the original branch-tip SHAs preserved inline — the finding stays auditable,
the anchor becomes portable. Lesson for record families under ADR-0027: an audit's SHA
field must name a commit reachable from the default branch, not a working branch.

