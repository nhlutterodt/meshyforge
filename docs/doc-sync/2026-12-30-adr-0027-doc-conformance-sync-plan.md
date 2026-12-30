# Doc-Sync Plan — ADR-0027 (evidence-based documentation conformance)

| Field | Value |
|---|---|
| **Date** | 2026-12-30 |
| **Trigger** | ADR-0027 Accepted (owner confirmed Option B with immediate blocking CI gate at the adr-log Step 5 weight gate, 2026-12-30: "Option B but make the CI gate blocking immediately (fix all violations in the same pass)"). |
| **Status** | **APPLIED 2026-12-30** (owner-approved at the weight gate, same application pattern as `2026-12-04-adr-0024-sync-plan.md`). Hunks were derived from the first `check-docs.mjs` run: 66 errors → 35 after two registry corrections → 0 after the hunks below. |
| **Docs affected** | All 14 `spec` docs except `security_threat_model.md` and `rust_type_definitions.md` (no blocking findings), `legal-metadata-baseline.md` + `model-routing.md` (charter), `provider-abstraction.md`, `README.md`, five legacy sync plans, `docs/adr/README.md`, `docs/CHANGELOG.md` |

## Why the plans get status markers (evidence, not assumption)

Five `docs/doc-sync/` plans predate the current header shape and carried no
status marker (REC-01). Each was verified as applied before writing the
marker — the marker states what is provable in the corpus:

| Plan | Applied-evidence found |
|---|---|
| 2026-09-05-persistence-recovery | `RST-DB-01–05` in CSD §11/§19.1; `docs/CHANGELOG.md` Unreleased recovery entries |
| 2026-09-05-viewport-registry | `VP-13`/`VP-14` present in `UI_UX_Documentation.md` §10.1 |
| 2026-10-11-version-semantics | `REL-06–08` present in GREB §10; CHANGELOG "Documentation sync — ADR-0013" |
| 2026-10-30-task-snapshot | TPC notes in TDD §6.2/§7.x; CHANGELOG "Documentation sync — ADR-0015" |
| 2026-11-08-mock-runtime-ipc | `TC-INF-07-01–03` in `test_plan.md`; `src-tauri/tests/ipc_round_trip.rs` exists |

## Applied hunks (owner-approved 2026-12-30)

1. **`README.md`** — ten relative links to planning docs pointed at the repo
   root (`](user_guide.md)`), where no such files exist; corrected to
   `](docs/...)`. (MD-02 ×10)
2. **Status normalization to the closed vocabulary** (`DOC-12`) with the
   original wording preserved in parentheses — `Approved for Implementation`
   → `Active (approved for implementation)` (CSD, TSS, FRD, UI/UX, GREB,
   IEP), `Design Phase` → `Active (design record…)`, `Final` →
   `Reference (final assessment)`, legal-baseline prose → `Active — …`.
   (META-04 ×9)
3. **`technical_design_document.md`** — Version `1.0.3 (MVP)` → `1.0.4`
   (META-02); added `Document Type` and `Dependencies` rows (META-01 ×2);
   `Project Name` accepted by the schema via the `Project|Project Name`
   alias so the historical field name is not rewritten.
4. **`technical_stack_documentation.md`** — added `Dependencies` row
   (META-01); §16.2 transcription of `ci.yml` replaced with a canonical-file
   pointer (ADR-0027 Decision 6: the transcription predated five governance
   jobs — a second source of truth for the CI file).
5. **ISO dates** — `user_guide.md` / `zustand_store_implementations.md`
   `Date: 2026` → `2026-12-30` (META-03 ×2); all touched spec/charter docs
   re-dated to the edit date, patch-version bumped per DOC-REP-02.
6. **`legal-metadata-baseline.md`** — Version `1.0` → `1.0.1` (META-02).
7. **`provider-abstraction.md`** — deviation-log `(none yet)` row deleted
   (the register is header-only; the sentence moved outside the fence,
   CSV-01/02); change-log rows quoted so embedded commas parse (CSV-01);
   `Last Updated` → 2026-12-30.
8. **New rules landed (were proposed in ADR-0027):** CSD §16.2 `DOC-11`,
   `DOC-12`, `DOC-13`; CSD §17.2 `TD-09` (oversized docs, splits deferred);
   CSD §18.1 enforcement row; GREB §14.3 `DOC-REP-11`; GREB §11.2/§11.3
   `docs-check` rows; §11.2 malformed separator row fixed. (DOC-REP-11
   documents the gate this repo now runs; CAP-01 waivers in
   `doc-schemas.yaml` cite `TD-09` for FRD/TDD/TSS/CSD.)
9. **`docs/CHANGELOG.md`** — Added: document-conformance gate. Changed:
   metadata normalization + TSS §16.2 pointer hunk.

## Not applied here (deliberate)

- `security_threat_model.md` / `SECURITY.md` / `CONTRIBUTING.md` content
  refresh vs ADR-0008/0009/0014/0016/0020 (W2 queue): content-level security
  and onboarding analysis, not metadata conformance → routed as ledger
  review tasks, visible in every `check-docs.mjs` run until closed.
- Splitting FRD/TDD/TSS/CSD (TD-09): structural reorganization beyond a
  conformance pass; waived with the debt citation, not silently.
