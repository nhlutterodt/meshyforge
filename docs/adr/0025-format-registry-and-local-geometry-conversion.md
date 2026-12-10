# ADR-0025: Format Registry, Download Integrity Guard, and Local Geometry-Only Conversion

| Field | Value |
|---|---|
| **Status** | Accepted |
| **Date** | 2026-12-10 |
| **Deciders** | Owner directive (2026-12-10): "format management fully in place for images and 3D" and "baseline capabilities to convert between 3D formats safely with error, failure and corruption guards, mitigations and recoveries". The option below was selected by the implementing agent under the repository autonomy policy and logged as `D-023`; it is reported to the owner for review rather than pre-confirmed through the `adr-log` weight gate. |
| **Phase** | Phase 4 (Asset Library) — applies to all later phases |
| **Related rules/features** | FR-EXP-01, FR-EXP-03; VAL-01, VAL-07; IPC-04, IPC-06; SEC-A, SEC-B; TPC-04; DEP-06, DEP-09; VP-14 (local-first); BPR-04 |
| **Supersedes** | None. **Resolves the local-processing fork of `TASK-0014` for the Convert category only** and the remote-vs-local question of `TASK-0015`; extends ADR-0007. |

## Context

**Trigger:** criteria **1** (a new Rust↔TS contract: four commands), **3** (a
SQLite migration), and **6** (the first local geometry processing in the
codebase — `TASK-0014` records that this decision must not be made silently).

Three gaps, verified in source on 2026-12-10:

1. **No format authority.** The format vocabulary lived in four unrelated
   string matches — `model_filename` and `artifact_format_supported`
   (`commands/validation.rs`), `validated_image_mime` (`commands/assets.rs`), and
   the frontend `ExportFormat` union. None could answer whether a file's content
   is what its name claims.
2. **No content check on downloads.** `download_asset_inner` streamed each body
   straight to its final path. A truncated transfer, an empty body or an error
   page served with a success status became the asset's model file, and a failed
   re-download overwrote a good file.
3. **No local conversion.** The only conversion was the provider's remote
   Convert task (ADR-0007), which costs credits, needs the network, and cannot
   run on an asset whose provider task has expired.

`TASK-0014` classified Convert as a plausible local-execution candidate ("pure
geometry/format math") and required that the dependency strategy be decided
before any local geometry feature is built.

## Options Considered

| Option | Pros | Cons |
|---|---|---|
| **A: Hand-written, zero-dependency Rust engine for GLB / OBJ / STL, geometry only; FBX / USDZ / 3MF stay on the remote Convert task** | No new crate, so DEP-06 / DEP-09 / `deny.toml` are untouched; every parser is in-repo and held to the no-panic, bounds-checked standard `glb.rs` already set; deterministic output is under our control; smallest reviewable surface | Geometry only — materials, textures, rigs and animations are dropped (reported, never silent); three formats, not six |
| **B: Add mesh/format crates (`gltf`, `tobj`, `stl_io`, …)** | Less parsing code to own | A first-ever geometry dependency set needing licence and advisory clearance; third-party parsers with their own panic and allocation behaviour on hostile input; still no FBX or USDZ writer |
| **C: Bundle or shell out to an external converter (Blender, assimp)** | Broad format coverage | A native binary dependency, a process-spawn capability, and platform packaging — far outside a baseline |
| **D: Status quo (remote only)** | Nothing to build | Does not meet the directive; no offline or credit-free path |

## Decision

**Adopt Option A**, as three layered parts.

1. **Format registry — `src-tauri/src/formats.rs`.** One closed `AssetFormat`
   enum (PNG, JPEG, WebP, GLB, FBX, OBJ, MTL, USDZ, STL, 3MF, Blend, BVH) owning
   key, label, kind, extensions, MIME type, conversion capability and a content
   check. The frontend reads it through `get_format_catalog`; it does not
   hard-code which formats convert locally.

   The content check is **asymmetric by rule (`FMT-01`)**: `Mismatch` is returned
   only when bytes positively contradict the declared format — a wrong magic
   number where the magic is mandatory, a GLB whose header length disagrees with
   the file, an empty file, a markup/JSON document where a model was expected.
   Anything merely unrecognised is `Unverifiable` and is **not** a failure.
   Rejecting a file the user paid credits for because this build did not
   recognise a legal variant is the worse error.

2. **Download integrity guard (`FMT-02`).** Every download is streamed to
   `<name>.part`, checked against the registry, and only then renamed over its
   destination. A contradiction removes the partial file and fails with
   `CORRUPT_FILE`; a previously downloaded intact file is left untouched.
   Thumbnails and textures are stored under a fixed `.png` name whatever the
   provider served, so for them only a contradiction fails.

3. **Local conversion — `src-tauri/src/convert/`, `convert_asset_local`.**
   GLB ⇄ OBJ ⇄ STL, geometry only, no axis or unit change. The guarantees
   (`CNV-01`–`CNV-07`):

   - **CNV-01 Source is read-only.** Read from the asset row's own `file_paths`,
     canonicalised inside `data_dir/assets` (VAL-07); never opened for writing.
   - **CNV-02 Destination is derived.** Asset directory plus a fixed name
     (`converted_model.<ext>`); never caller- or database-supplied (SEC-A).
   - **CNV-03 Untrusted input.** Every offset and count is validated against the
     real byte length and explicit limits before use; no panic on any input
     (the release profile is `panic = "abort"`, so a panic is a crash).
   - **CNV-04 Verify before commit.** Output is written to a temporary file,
     flushed and synced, re-read with the engine's own reader, and compared
     (triangle count, bounding box). The source is re-hashed to detect a change
     mid-conversion. Commit is no-clobber.
   - **CNV-05 Deterministic.** Identical input bytes produce identical output
     bytes. This is what makes a damaged output *repairable*: converting again
     reproduces the recorded digest.
   - **CNV-06 Ledgered.** Migration `005_asset_conversions.sql` records each
     attempt (`running` → `succeeded` / `failed` / `interrupted`) with input and
     output SHA-256. A partial unique index admits one running conversion per
     (asset, target). Registering the output and finalising the row is one
     transaction; on failure the output file is removed again.
   - **CNV-07 Recoverable.** At startup, rows still `running` are marked
     `interrupted` and their temporary files swept. An existing output is reused
     only while it and its source both still match their recorded digests; otherwise it is rebuilt.

   Outputs are stored under a distinct `localConversion.<format>` storage key —
   never the bare primary key — so a geometry-only local file cannot be mistaken
   for the provider's artifact, and the export dialog resolves it last. A
   re-download carries these keys over. Converting *from* a local conversion is
   refused, so what was dropped does not compound.

   `verify_asset_files` reports each stored file as `match`, `unverifiable`,
   `mismatch`, `missing`, `remote` or `invalid`, using the registry and, for
   local conversions, the ledger digest.

**New error codes (CSD §10.2):** `CORRUPT_FILE`, `CONVERSION_FAILED`,
`CONVERSION_IN_PROGRESS`.

**Newly proposed rule IDs:** `FMT-01`, `FMT-02`, `CNV-01`–`CNV-07` (above).

## Consequences

**Positive**

- One place defines every format; a new format is one enum variant plus its
  check, and three tests fail until the rest of the code agrees.
- A corrupt download can no longer enter the library or replace a good file.
- Conversion between the three mesh formats is free, offline, and works for
  assets whose provider task has expired — consistent with VP-14.
- No new dependency: DEP-06, DEP-09 and `deny.toml` are unchanged.

**Negative**

- Local conversion is **geometry only**. The UI states this before the user
  commits and lists what was dropped afterwards; the paid full-fidelity remote
  conversion remains available beside it.
- No axis or unit conversion: coordinates are carried verbatim. A model that is
  Y-up in GLB is Y-up in the STL, which some slicers will show lying down.
- A migration is added, so the next release is MINOR (ADR-0013) and backups
  made before it are migrated on restore like any earlier backup.
- The engine is code this project now owns and must keep hostile-input safe.

**Scope explicitly not decided here**

- `TASK-0014` stays open for Resize, Remesh, PrintAnalyze, PrintRepair and
  UvUnwrap; this ADR settles the dependency strategy for Convert only.
- `TASK-0015`'s canonical-storage question (GLB-only vs store-every-format) is
  untouched: this change stores nothing differently at download time.

**Follow-ups**

- **Docs (via `doc-sync`):** FRD — add an FR-CONV entry for local conversion and
  amend FR-EXP-03-F2/F3 (a locally convertible format is selectable);
  `coding_standards.md` — add the `FMT-`/`CNV-` rules to the rule index (the
  §10.2 rows are already added); `security_threat_model.md` — add the conversion
  engine as a parser of untrusted input; `user_guide.md` §8; `test_plan.md`.
- **Not built, offered:** a download-time SHA-256 manifest for provider files
  (so `verify_asset_files` can prove them unchanged, not only well-formed); an
  axis/unit option for STL; a UI surface for `verify_asset_files` and the
  conversion ledger; material/texture carry-over for OBJ (`.mtl`).

## References

- `src-tauri/src/formats.rs`, `src-tauri/src/convert/`,
  `src-tauri/src/commands/conversions.rs`, `src-tauri/src/storage/conversions.rs`
- `src-tauri/migrations/005_asset_conversions.sql`
- `src-tauri/src/commands/api.rs` (`download_verified`)
- `src/hooks/useFormatCatalog.ts`, `src/hooks/useConvertAssetLocal.ts`,
  `src/components/export/ExportDialog.tsx`
- `docs/governance/task-manifest.yaml` — `TASK-0014`, `TASK-0015`
- Related ADRs: ADR-0002 (download origin policy), ADR-0007 (export and remote
  convert), ADR-0015 (artifact roles and storage keys), ADR-0019 (GLB container
  handling), ADR-0020 (asset deletion removes managed files)
