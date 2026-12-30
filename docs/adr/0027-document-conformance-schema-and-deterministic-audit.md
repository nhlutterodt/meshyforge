# ADR-0027: Evidence-Based Documentation Governance — Conformance Schema and Deterministic Audit Gate

| Field | Value |
|---|---|
| **Status** | Accepted |
| **Date** | 2026-12-30 |
| **Deciders** | Neils (confirmed Option B at the adr-log Step 5 weight gate, 2026-12-30: "Option B but make the CI gate blocking immediately (fix all violations in the same pass)") |
| **Phase** | Phase 5 (Polish & Release) — applies to every later phase and every documentation change |
| **Related rules/features** | CSD DOC-10 (extended), DOC-11–13 (new), TD-09 (new); GREB DOC-REP-02 (extended), DOC-REP-06 (now enforced), DOC-REP-11 (new); ADR-0005/ADR-0024 patterns |
| **Supersedes** | None — codifies intent already in CSD §16.2 and GREB §14.3 |

## Context

**Trigger:** needs-an-ADR criteria 1 (directory-level convention binding every
file under `docs/`, a new script under `scripts/governance/`, and a new CI
job), 2 (extends the `DOC`/`DOC-REP` namespaces — DOC-10 and DOC-REP-02
require versioning and changelog entries, but nothing ever checked them),
and 6 (retrofitting ~80 documents is expensive to reverse).

**Problem (measured on main, 2026-12-30):**

- `docs/user_guide.md` and `docs/zustand_store_implementations.md` declare
  `Date: 2026` — not ISO 8601 (last git touch 2026-08-25).
- `docs/technical_design_document.md` declares `Version: 1.0.3 (MVP)` — not
  parseable semver; `docs/legal-metadata-baseline.md` declares `Version: 1.0`.
- `docs/hook_implementations.md` declares `Date: 2026-10-30` but was last
  committed 2026-11-08 — a DOC-REP-02 violation no check caught.
- Four unenforced metadata-table shapes (spec `## Document Metadata`, ADR
  tables, audits with `Git HEAD` vs one `Baseline`, prose `**Status:**` in
  grounding memos). Status vocabularies are free text ("Approved for
  Implementation", "Design Phase", "Final") with no lifecycle state
  distinguishing living specs from superseded or archived ones.
- `docs/refactoring/provider-abstraction.md` §6: the embedded ```csv``` deviation
  log contains a bare `(none yet)` row — not parseable CSV.
- DOC-REP-06 (2000-line cap): FRD is 3243 lines. Never checked.
- A script can prove staleness (metadata vs git history; ADR "Docs Affected"
  dates vs a doc's last commit) but nothing ran that proof.

**Constraints found:**

- CSD §16.2 DOC-10 / GREB §14.3 DOC-REP-02 — versioned docs with bump and
  changelog entry; this ADR adds the shape requirements they never had.
- GREB DOC-REP-07 (Markdown docs) and DOC-REP-06 (line cap) — the schema
  extends them; the one cap breach needs a registered waiver, not silence.
- ADR README conventions — record families (ADRs, audits, sync plans, grounding
  memos) carry decision dates, not churn dates, and must be exempt from
  freshness checks or every historical record is a false positive.
- `.gitattributes` (`text=auto eol=lf`) and biome (`lineEnding: lf`) — the
  checker and new files must treat LF as canonical.

**Precedent search record (2026-12-30):**

- Searched: `Document Control|Version History|changelog`,
  `Last Updated|last_updated|Status:`, `DOC-\d|DOC-REP-\d|doc-sync|documentation governance`,
  `schema|frontmatter|front-matter`, `archiv|superseded`, `evidence`.
- Searched in: all planning docs, `docs/adr/*.md`, `docs/governance/`,
  `scripts/`, `.github/workflows/`.
- Result: no prior doc-schema or doc-audit decision exists. Closest precedents:
  ADR-0005 (governance surface with script + durable ledger), ADR-0024
  (deterministic check script gating CI), `scripts/check-root-layout.mjs`
  ("a rule that nothing checks is documentation of an intention, not a
  control"). The doc-sync skill §(c) already describes marker-vs-git
  comparison as a manual pass; this ADR makes it mechanical.

## Options Considered

| Option | Pros | Cons | Conflicts With |
|---|---|---|---|
| A — YAML frontmatter on every doc + JSON-Schema validation | Standard machine-readable form; parses with existing js-yaml | Rewrites 80+ files; duplicates the existing Document Metadata tables — two sources of truth that will drift (the exact failure ADR-0024 names); mass version churn | DOC-REP-02 retrofit cost |
| B — Normalize the existing metadata tables as the schema; one registry declares per-family shape; check-docs.mjs validates structure and evidence anchors against git | Zero new syntax; single source of truth stays in the doc; pure Node + existing js-yaml; deterministic, seconds-fast; git history is the evidence oracle; tables stay human-readable | Strict table shape is a new authoring rule; free-text statuses need a one-time mapping; legacy Version forms need normalization | None — extends DOC-10 / DOC-REP-02 |
| C — Sidecar registry only (doc-registry.yaml describes every doc; docs untouched) | No doc edits at all | Registry drifts from the docs it describes — recreates the manifest-vs-reality problem ADR-0005 solved; docs themselves stay unevidenced | Spirit of DOC-REP-02; ADR-0024 lesson |

## Decision

Adopt Option B with immediate blocking CI enforcement; all violations in the
current corpus are fixed in the same pass as the gate lands.

1. `docs/governance/doc-schemas.yaml` is the single schema registry: family
   classification for every tracked file under `docs/` plus root `README.md`
   (an unclaimed file is an error, so new docs cannot escape the schema),
   required metadata fields per family, closed status vocabularies, semver and
   ISO-8601 constraints, the DOC-REP-06 cap with named waivers, embedded-CSV
   declarations, the text/CSV artifact policy, and severity per check.
2. `scripts/governance/check-docs.mjs` audits conformance deterministically
   (exit 1 on any error): structure, field format, closed status vocabularies,
   lifecycle pointers (Superseded/Archived require a resolvable pointer and
   are exempt from freshness), ADR index-to-file bijection with matching
   Status/Date, audit baseline SHAs that exist in git, filename-date agreement
   for dated records, embedded ```csv``` blocks that parse and match their
   declared column schemas, relative links that resolve against the repo, the
   tracked `.txt`/`.csv` registered-generated policy, and DOC-REP-06.
3. Severity split: structural conformance is blocking (script-provable, cheap
   to fix). Content-freshness signals — a metadata Date lagging the file's
   last git commit, and a doc listed in an accepted ADR's Docs Affected whose
   last commit predates that ADR — are deterministic warnings printed as a
   numbered review queue and routed to the task ledger. A script can prove a
   doc is stale; it cannot write the replacement analysis. Warnings never
   gate CI.
4. New rule IDs land via the doc-sync plan this ADR triggers: CSD DOC-11
   (metadata conformance), DOC-12 (lifecycle states and pointers), DOC-13
   (evidence anchors resolve) in §16.2; GREB DOC-REP-11 (the docs-check job
   is a required status check) in §14.3 and §11.2/§11.3.
5. The FRD cap breach is waived via a registry waiver citing new CSD TD-09
   (oversized docs; split deferred) — visible debt, not a dropped rule.
6. TSS §16.2's embedded ci.yml transcription is replaced by a pointer to the
   committed workflow as canonical: the transcription predates five existing
   governance jobs (already drifted), and a second copy of the CI file is
   exactly the duplicated source this ADR forbids.

## Consequences

**Positive:**

- Every doc is either conformant-current or explicitly archived with a
  pointer; "updated or archived" becomes mechanical.
- Audit evidence (SHAs, links, dates) is verified against git on every PR;
  invalid embedded CSV and phantom ADR index rows fail the build.
- Zero new dependencies; deterministic; seconds to run; findings carry check
  codes for machine consumption.

**Negative:**

- One-time metadata churn: ~16 planning/reference docs receive patch bumps
  for normalization (recorded in CHANGELOG per DOC-REP-02).
- Strict table shape adds authoring ceremony; mitigated by checker messages
  naming the exact file, field, and expected shape.
- The warning queue will surface real content-freshness work (e.g.
  `security_threat_model.md`, last committed 2026-08-26, predates ADR-0008/
  0009/0014 which list it as affected; `docs/SECURITY.md` predates ADR-0020).
  These are tracked as ledger tasks, not hidden.

**Follow-ups:**

- Docs to update (handed to doc-sync, applied in this same pass with owner
  approval): CSD §16.2 DOC-11–13, §17.2 TD-09, §18.1 enforcement row; GREB
  §11.2/§11.3 docs-check job, §14.3 DOC-REP-11; TSS §16.2 canonical-pointer
  hunk; spec/charter metadata normalization; provider-abstraction §6 CSV
  block; CHANGELOG entries.
- Tests to add: none in vitest — scripts are not a src/ coverage target per
  CSD §11.4 (precedent: check-root-layout.mjs ships untested). Verified by a
  red-to-green run plus a deliberate-break negative probe recorded in the
  ledger task notes.
- Tech debt to register: TD-09 (oversized docs — FRD split deferred).

## References

- CSD §16.2 DOC-10; GREB §14.3 DOC-REP-02 / -06 / -07
- Related ADRs: ADR-0005, ADR-0013, ADR-0024
- `docs/governance/doc-schemas.yaml`, `scripts/governance/check-docs.mjs`
