# Changelog

All notable changes to MeshyForge are documented here. The format follows
[Keep a Changelog 1.1.0](https://keepachangelog.com/en/1.1.0/), and version
numbers follow [Semantic Versioning 2.0.0](https://semver.org/spec/v2.0.0.html)
as defined for this app by [ADR-0013](adr/0013-version-number-semantics.md):

- **MAJOR**: existing user data, install identity, or a shipped capability is broken or removed.
- **MINOR**: any SQLite migration, any new capability, or any widened security posture.
- **PATCH**: fixes only.

Versions `1.0.0`–`1.0.2` were recorded here but never tagged or built by the
release pipeline. The first tagged release will be the next version cut under
ADR-0013.

## [Unreleased]

Planned as **1.1.0** under ADR-0013. MINOR triggers: migrations
`002_persistence_integrity.sql`, `005_asset_conversions.sql` and `006_task_tracking.sql`, new capabilities (below), and a new allowed
image origin (see Security).

### Added

- **Tasks are finished even if you close the app** (ADR-0026): a generation task is now followed from the Rust backend and recorded in the database (migration `006_task_tracking.sql`). A task still running when you quit is picked up on the next start, saved, and downloaded. Temporary failures (rate limits, server errors, no network, a missing key or no credits) are retried for up to 7 days; creating a task is never retried automatically, so nothing is charged twice. Nothing runs while the app is closed. At most three downloads run at once. New command `list_tracked_tasks`; new event `task-settled`
- **Convert between 3D formats on your own machine** (ADR-0025): a model that was not generated as GLB, OBJ or STL can now be converted from one of those formats to another locally — free, offline, and without a Meshy credit. The Export dialog offers "Convert Locally & Export" beside the existing paid "Generate & Export". Local conversion carries **geometry only**: materials, textures, rigs and animations are not carried over, and the dialog says so before and lists what was dropped after. Coordinates are carried through unchanged (no axis or unit conversion). The original file is never modified; the converted file is written to a temporary file, re-read and verified, and only then saved. FBX, USDZ and 3MF still use the Meshy Convert task
- **Conversion ledger and crash recovery** (ADR-0025): migration `005_asset_conversions.sql` records every local conversion attempt with its outcome and the SHA-256 of its input and output. Only one conversion of an asset to a given format can run at a time. A conversion interrupted by a crash is marked `interrupted` on the next start and its temporary file is removed. A converted file that no longer matches its recorded digest is detected and rebuilt — conversion is deterministic, so it is rebuilt to the same bytes. New commands: `get_format_catalog`, `convert_asset_local`, `list_asset_conversions`, `verify_asset_files`
- **Format registry** (ADR-0025): `src-tauri/src/formats.rs` is now the single definition of every image and 3D format the app handles — key, extensions, MIME type, conversion capability and a content check. `verify_asset_files` reports whether each file an asset owns is intact, missing, or not the format it claims to be
- **Automatic backup before upgrades** (ADR-0008): when an update needs to change the database structure, MeshyForge now first saves a copy of the existing library database to the recovery backups folder. If the upgrade ever goes wrong, that copy appears on the recovery screen and can be restored. If the backup cannot be written (for example, the disk is full), the app still starts, and a warning is logged
- **Database recovery** (ADR-0008, ADR-0009): migration `002_persistence_integrity.sql` adds nullable task-log foreign keys and `assets.updated_at`, and makes migrations run sequentially. A `RecoveryManager` provides integrity checks, rotating online backups, coordinated database/WAL/SHM quarantine, and staged, integrity-verified restore. It refuses to create an empty database when no valid backup exists. Startup runs `PRAGMA integrity_check` before any normal app state is built. A failed check opens a database-free recovery screen, and a user-confirmed restore runs in a dedicated `--recovery-mode` restart of the same executable. New commands: `recovery_status` and `request_recovery_restore`
- **Animation playback in the 3D preview** (ADR-0010): rigged and animated models now play their clips, with play/pause, clip selection, and loop mode. Previously the clips were loaded and then discarded
- **Text-to-motion and multi-clip animation** (ADR-0012): new `TextToMotion` task type (`/v1/text-to-motion`). Animations can now be created from one action, up to 10 unique actions, or a text-to-motion task. The Animate panel offers preset, custom-motion, retarget, and merge modes
- **Export Asset** (ADR-0007): a new `export_asset` command copies an already-downloaded model file to a location the user chooses, through the `useExportAsset` hook
- **Creative Lab panel**, with product-specific option forms (badge, keycap, lamp), a prototype stage, and a printability report card
- **Viewport control registry** (ADR-0006): `docs/adr/0006-viewport-control-registry.md` adopts a typed `useViewportControls` hook as the single seam for local, free, client-side preview controls (reset-view, scale-preview, and future additions), replacing ad hoc props-per-control. Adds `VP-13` (registry-only pattern) and `VP-14` (a local-first decision rule — check whether a new capability can be satisfied locally before wiring it to a paid `TaskProvider` endpoint) to `UI_UX_Documentation.md` §10.1 and `coding_standards.md` §19.1
- **Settings persistence commands**: new `get_setting`/`set_setting` Tauri commands wrap the existing database settings store, with the key allowlist and value cap validated before any write. Prompt presets now actually save (they previously invoked commands that were never registered)
- **IPC contract enforcement** (architectural remediation): `invoke` only accepts command names from an exported `CommandName` union, and `src/lib/ipc-contract.guardrail.test.ts` parses both `generate_handler!` registries and every frontend invoke site — an unregistered command name now fails type-check and tests instead of failing at runtime. Parity tests pin the Rust `TaskType`/`ArtifactRole`/`TaskStatus` wire values against their TypeScript unions
- **Documentation conformance gate (ADR-0027)**: `docs/governance/doc-schemas.yaml` declares the required shape of every tracked doc and `scripts/governance/check-docs.mjs` (`npm run docs:check`, new blocking `docs-check` CI job) validates it against git — metadata fields, closed status vocabularies, ISO dates, strict semver, ADR index bijection, audit baseline SHAs, embedded CSV parseability, link resolution, and the DOC-REP-06 line cap with TD-09 waivers. Content staleness (a doc lagging its last commit, or predating an ADR that lists it under Docs Affected) prints as a non-blocking review queue routed to the task ledger. New rules: CSD DOC-11–13, GREB DOC-REP-11

### Changed

- **Doc metadata normalized per ADR-0027** (owner-approved sync: `docs/doc-sync/2026-12-30-adr-0027-doc-conformance-sync-plan.md`): statuses collapsed onto the closed vocabulary (Active/Reference/Superseded/Archived), `Date: 2026` placeholders made ISO, `Version: 1.0.3 (MVP)`/`1.0` made strict semver, missing rows added (TDD Document Type/Dependencies, TSS Dependencies); ten broken README doc links repointed to `docs/`; the `(none yet)` placeholder removed from the provider-abstraction deviation register and its change-log rows quoted so the CSV parses; five legacy sync plans given evidence-verified APPLIED status markers; TSS §16.2's drifted `ci.yml` transcription replaced by a pointer to the committed workflow. All touched docs patch-bumped per DOC-REP-02
- **ADR-0027 warning queue cleared (TASK-0058)**: `SECURITY.md`'s local-data section now states deletion semantics verified against the code (files-first, fail-closed per-file containment, irreversible, UI enumerates the files); `CONTRIBUTING.md` gained the MockRuntime IPC round-trip harness (ADR-0016 / CSD IPC-11), the `docs:check` gate in its commands table and PR checklist, and lost a duplicated License section; `rust_type_definitions.md` (v1.1.0) gained ADR pointer blocks for the legal-metadata (ADR-0018/0019/0022) and formats/tracker (ADR-0025/0026) type families — pointer, not duplicated bodies; `security_threat_model.md` (v1.1.0) gained additive updates for restart-mode recovery (ADR-0009), the Rust task tracker (ADR-0026), and deletion/sidecar/conversion containment (ADR-0019/0020/0025), plus a §10 residual-risk **status recheck table** grounded in code (2 partially addressed, 2 open, 1 partially addressed, 1 ongoing-by-decision — recorded at whatever status the evidence supports, no rule invented to close a gap). Full hunks and evidence: `docs/doc-sync/2026-12-30-warning-queue-sync-plan.md`

- **Installers for every platform** (ADR-0014): the bundle targets are now `msi`, `dmg`, `deb` and `appimage`, matching FRD §9 and TSS §2.3. Previously only an MSI was built, so the macOS and Linux release jobs produced no installer. The macOS DMG is built by CI but not tested on real hardware, and like all installers it is unsigned
- The animation library now comes from the documented, credit-free `GET /v1/animations/library` endpoint (ADR-0011), replacing an undocumented internal endpoint. Responses are normalized into a camelCase `AnimationLibraryEntry`, and preview images are cached locally and served from disk first
- Completed animation and motion tasks now save their nested result URLs, so these outputs persist and auto-download. When several source fields map to the same format, the primary FBX wins over processed variants
- `update_tags` and `delete_asset` are now atomic: tag updates run in a single transaction with de-duplicated input, and asset deletion relies on the existing `ON DELETE CASCADE`
- The About panel version now comes from `package.json` instead of a hardcoded `'1.0.0'` (ADR-0013)
- **Task responses are normalized at the provider boundary** (ADR-0015 steps 1–3): `poll_task` and the `task-progress` stream return a typed camelCase `TaskSnapshot` with role-tagged artifacts instead of raw provider JSON. `useActiveTaskPolling`, `useTaskPolling` and the printability card read the snapshot; the snake_case `MeshyTaskResponse`/`flattenResultUrls` wire-knowledge copies in TypeScript are deleted. `prompt`/`texture_urls` still read the transitional `providerPayload` (retires in step 4, TD-08)
- **Task commands dispatch by `taskType`** (ADR-0015 TPC-05): `poll_task`, `stream_task` and `delete_task` take the serde task-type wire value instead of an endpoint path, and an unknown value is rejected before any network call. The silent fallback to Text-to-3D and the frontend's duplicate endpoint tables are gone; `provider::meshy::ENDPOINT_MAP` is the only endpoint list
- **`save_completed_task` takes a typed args struct and artifact list** (ADR-0015 step 3): the 14 loose positional parameters and the frontend `as unknown as Record` cast are replaced by `SaveCompletedTaskArgs` with `TaskArtifact[]`; storage keys follow the closed TPC-04 mapping (primary keeps bare format keys, so existing library rows and the 3D preview are unaffected). `has_rig`/`has_animation` are now derived instead of hardcoded false
- **`download_asset` downloads every artifact** (TASK-0031): armature, fps-variant, format-variant, preset-clip and pre-remesh outputs are no longer discarded by the format→url map. An unmappable role/format, an empty URL, or two artifacts colliding on one storage key is a validation error before any file lands — never a silent skip
- **`AssetRow` ships typed JSON values**: `filePaths`/`texturePaths`/`tags` deserialize in Rust (malformed or NULL blobs degrade to empty with a local log) instead of crossing the boundary as raw strings; every frontend `JSON.parse` of these columns is deleted
- **SSE streaming is wired up** (review F4): the `useSseStreaming` preference now actually selects the transport. With it on, each active task gets a `stream_task` connection demultiplexed by snapshot id, with the interval poll kept as a safety net for rejected or quiet streams; one shared pipeline saves/downloads each task exactly once. The orphan `useTaskStream` hook was folded in and deleted, and TaskMonitor's duplicate orchestrator mount removed
- Components go through hooks: `ApiKeyManager`, `App`/`RecoveryScreen`, `CreditBalance` and the image dropzones no longer invoke commands inline (new `useApiKey`/`useRecovery`/`useReadImageFile`); `CreditBalance` reuses the existing `useCreditBalance` query instead of duplicating it; the API-key existence check no longer fires IPC during render
- File pickers route through `openFileDialog`/`saveFileDialog` in `src/lib/tauri.ts` — the phantom `open_dialog` invoke is gone and the dialog plugin is imported only at the boundary (the `ExportDialog` direct-import exception was closed)
- **Bundle size is now a CI gate rather than a release checklist item** (ADR-0024): new `scripts/check-bundle-budget.mjs` (`npm run bundle:check`) walks `dist/index.html` → entry → **static** imports only, and fails if the gzipped startup closure exceeds 185 KB *or* if any `/three/`-named chunk is statically reachable from the entry. Asserting the mechanism as well as the total means a reintroduced `manualChunks` fails even if the numbers happened to fit. Runs in the existing `frontend-checks` job after `npm run build`, so the PR pays no second `npm ci`; a build-free companion guard in `runtime-guardrails.test.ts` also catches it in `npm run test:guardrails`. Verified by deliberately re-adding `manualChunks` as a regression probe — the gate exited 1 on both rules (1533.4 KB raw / 417.5 KB gz)

### Fixed

- `coding_standards.md` §19.1's `VP` cross-reference index row was stale since ADR-0003 (said `VP-01–08`, should have said `VP-01–12` after ADR-0003 added VP-09–12); corrected to `VP-01–14` alongside the ADR-0006 addition
- Prompt presets silently failed: `usePromptPresets` invoked `get_setting`/`set_setting`, commands that were never registered in `generate_handler!`, so saving a preset always errored at runtime while compiling clean. The commands now exist, and the registry guardrail makes the unregistered-name class impossible to ship again
- The native file-browse path in `ImageDropzone`/`MultiImageUpload` never worked: they invoked a nonexistent `open_dialog` command whose rejection was swallowed by a catch that fell back to the HTML input. They now use the dialog plugin through the typed boundary helper
- `useTaskStream` typed the raw snake_case `task-progress` payload as camelCase `TaskObject` — every field would have read `undefined` (the LESSONS #10 defect class). The event now carries the normalized `TaskSnapshot` and the hook's typing matches
- Recovery commands returned bare error codes while every other command returned the `{code, message}` envelope, so `parseError` flattened them to `UNKNOWN`. Recovery errors now carry their stable code across the IPC boundary with a human message; a scan test fails if a new bare code ships unmapped
- `PostProcessPanel`'s Resize tab never collected or sent a resize mode (`resizeHeight`/`resizeLongestSide`/`autoSize`), so every Resize call was likely rejected by Meshy's API (mutually exclusive, exactly one required). The tab now offers a mode selector, a conditional value input, and an origin selector
- `.gitignore` no longer blanket-ignores `.claude/`, which had silently kept every governance skill (`adr-log`, `doc-sync`, `phase-gate-check`, and 11 others) untracked in git since they were introduced — a fresh clone had none of this tooling. Now only `.claude/state/` (generated, ephemeral) and `.claude/*.local.*` are ignored
- `package.json` version corrected from `1.0.0` to `1.0.2`, matching this changelog's actual latest entry — the field had not been bumped alongside the two prior releases
- Animation-library command coverage now exercises the configured provider and asserts the bare-array IPC result; the missing-API-key behavior has an independent negative-path test
- Signed-download regression coverage now rejects deceptive hosts at the URL validator and untrusted origins in all three download branches: model, thumbnail, and texture
- Rust test-only warnings were removed so `cargo clippy --tests -- -D warnings` completes without suppressions
- `src-tauri/Cargo.toml`, `Cargo.lock`, and `tauri.conf.json` still said `1.0.0` while `package.json` said `1.0.2`, which broke REL-03/04, so any installer built would have reported `1.0.0`. All version sources are restored to `1.0.2`, and a guardrail test (REL-06, proposed) now fails if they ever drift apart
- Animation requests with duplicate `action_ids` (for example `[5, 5]`) are rejected before they spend credits twice
- **The app no longer parses 1.08 MB of Three.js at launch** (ADR-0024; fixes BDL-01/BDL-02/BDL-03, PRF-10, RND-10, NFR-INF-01-2): `build.rollupOptions.output.manualChunks` claimed `@react-three/fiber`, which dragged its `scheduler`/`react-reconciler` transitives into the named `three-vendor` chunk. The entry needs `scheduler` via react-dom, so Rollup gave it a hard **static** edge to that whole chunk and `dist/index.html` emitted a `<link rel="modulepreload">` for it — silently defeating the `React.lazy()` boundary in `AssetDetail.tsx`, which was correct. 66.6% of everything parsed at startup was 3D code reachable only from Gallery → select an asset. Removing the config drops the startup closure from 1663.4 KB raw / 457.0 KB gzipped to 740.3 KB / 205.3 KB. The nine generate panels are now lazy-loaded as well (BDL-03 named only Creative Lab, but all nine were static imports), taking startup to **609.7 KB raw / 167.1 KB gzipped — a 63.4% reduction** and bringing NFR-INF-01-2's 300 KB budget into compliance for the first time. Total bundle size is unchanged: the bytes moved off the critical path, they were not deleted. Restating the split in function form was measured and does **not** work — any rule claiming `@react-three/fiber` reproduces the edge. The §6.3 rules had been prose rather than controls since they were written; their named enforcement, `rollup-plugin-visualizer`, was never a dependency

### Security

- **Downloads are checked before they are kept** (ADR-0025): every downloaded model, thumbnail and texture is streamed to a `.part` file and compared with its expected format before it replaces anything. A truncated GLB, an empty file, or an error page served with a success status is now rejected with `CORRUPT_FILE` instead of being stored as the asset, and a failed re-download no longer overwrites a good file
- **Widened:** `https://cdn.meshy.ai` is added to the CSP `img-src` directive, only as a fallback for animation-library preview images when the local cache misses (ADR-0011). It uses a separate `PREVIEW_HOSTS` allowlist (`allowed_preview_hosts`), and tests assert that it never widens the model/texture `DOWNLOAD_HOSTS` allowlist from ADR-0002
- **Narrowed:** recovery requests take only opaque backup IDs that must resolve inside the recovery root, so arbitrary paths are rejected. Request and result files are written atomically, and result metadata is sanitized
- **Recovery hardening** (TASK-0025; see the audit in `docs/audits/security-review-task-0025-recovery-2026-10-11.md`):
  - A failed, exhausted or interrupted restore can no longer brick startup or loop. When a restore has moved the live database aside and could not put it back, the next launch shows the recovery screen instead of creating an empty library. This now covers a quarantine that fails partway through as well: the failure returns a code the caller recognises, so the damaged files are never overwritten by an empty library (audit M5, closed)
  - A stale staging `-wal`/`-shm` pair is removed together with the staging database, so it can no longer be replayed onto the next staged copy (audit M3, closed)
  - Only one recovery attempt runs at a time. Concurrent launches no longer share a request claim or a staging file: the attempt holds an exclusive lock, and every restore stages under its own name (audit M2, closed)
  - A backup must match the current schema after migration, so a crafted `schema_version` cannot pass a foreign or partial database off as a backup
  - The destructive restore command is no longer reachable from normal mode while the live database is open
  - Only real `backup-<digits>.db` SQLite files that contain the app schema are accepted as backups
  - The startup integrity check is read-only, and treats only genuine corruption as corruption (a busy or locked database no longer traps users on the recovery screen)
- Command validation and signed-download regression coverage are extended (see Fixed)

### Governance

- **Version semantics** (ADR-0013): defines what MAJOR, MINOR and PATCH mean for MeshyForge, makes `package.json` the authoritative version source, and suspends REL-02 pre-release tags because the MSI bundler rejects non-numeric pre-release identifiers. It also proposes REL-06 to REL-08
- **Task response contract** (ADR-0015, amends ADR-0004): providers will normalize task responses into a typed `TaskSnapshot` with role-tagged artifacts, and `poll_task`/`stream_task`/`delete_task` will dispatch by `taskType`, rejecting unknown types. The decision is accepted and implementation follows in four staged PRs. It retires the 2026-09-11 "not proposed" entry on `get_task` normalization. **Status update: steps 1–3 landed on this branch** (snapshot + normalizer, taskType dispatch + snapshot IPC, artifact-native save/download closing TASK-0031); step 4 (retire `providerPayload`, TD-08) remains open
- **IPC remediation decision log**: `.claude/decisions.jsonl` records D-003–D-010 (ADR-0015 supersession of the original WU-C/D/E scoping, red-first guardrail landing, transitional providerPayload reads, the `{args}` nested-payload verification against tauri 2.11.5, typed AssetRow blobs, and the SSE wiring design)
- **Documentation sync — ADR-0015**: CSD → v1.0.4 (§7.1 TPC-01–06, §17.2 TD-08); TDD → v1.0.2 (§6.2, §7.1, §7.2 superseded-shape notes); hook reference → v1.0.1; Rust type reference → v1.0.1; ADR-0004 amendment note; implementation-artifacts trait note; task-manifest addendum (retired non-proposal, TASK-0031 re-scoped); LESSONS #10, #13 cross-references
- **Documentation sync — ADR-0013**: GREB → v1.0.2 (§6.3 `release` scope, §10.1 version semantics, REL-02 suspended, REL-06–08 added, §10.2 steps); CSD → v1.0.3 (GIT-06, tag example); TSS → v1.0.2 (§2.3/§17.1 version placeholders); SECURITY.md supported-version wording
- **Agentic delivery governance** (ADR-0005): `docs/governance/task-manifest.yaml`, a durable task ledger any agent/machine can read cold and resume work from, projected into a queryable (gitignored, rebuildable) SQLite cache via `scripts/governance/sync_task_ledger.mjs`. `docs/governance/model-routing.md` defines capability tiers (T0 mechanical → T3 irreversible/high-blast-radius) so work routes to the cheapest tier proven sufficient, with an evidence-gated promotion/demotion rule. `.claude/skills/meshyforge-agent-orchestrator` turns a batch of findings/backlog items into risk-classified, tier-routed, ledger-tracked, dispatched work — handing off to `adr-log`, `doc-sync`, and `phase-gate-check` rather than duplicating them
- New devDependency: `js-yaml` (parses the task manifest in `sync_task_ledger.mjs`; devDependency only, outside `tsconfig.json`'s type-check scope)
- Secure delivery skill pack added under `.claude/skills/`
- ADRs 0007–0013 accepted. The rule IDs they propose (`VAL-07`, `RST-DB-01`–`05`, `SEC-10`–`12`) are **not yet registered** in the planning docs and are pending `doc-sync`

## [1.0.2] — 2026-08-26

### Fixed

- The Animate tab no longer crashes to a black screen: the real Meshy animation-library endpoint returns `{"animations": [...]}`, not a bare array, but the backend passed the wrapper object straight through. `AnimationPanel`'s `(library ?? []).map(...)` threw on the object, and with no top-level error boundary anywhere in the app, the crash unmounted the whole React tree. `MeshyProvider::fetch_animation_library` now unwraps the `animations` key (falling back to an empty array if it's ever missing), and `useAnimationLibrary` adds a defensive `Array.isArray` guard as a second line of defense
- "Generate Image" (Text to Image / Image to Image) no longer 404s: the endpoints were hardcoded to `/v2/text-to-image` and `/v2/image-to-image`, but Meshy's real API is `/openapi/v1/text-to-image` and `/openapi/v1/image-to-image` — there is no v2. The Animate creation call had the same class of bug: `/v1/animation` instead of the real `/v1/animations`. `docs/feature_requirements_documentation.md` had the correct paths all along — the implementation had drifted from its own spec
- Root cause of the drift: the endpoint-path list was hardcoded independently in three places (`provider/meshy.rs`, `commands/api.rs`'s reverse lookup, and `commands/validation.rs`'s security allowlist), so a path could be fixed in one and missed in the others. `provider::meshy::ENDPOINT_MAP` is now the single canonical list; the other two derive from it. This also completes an ADR-0004 consequence (`validation.rs`'s allowlist becoming provider-supplied) that was decided but never implemented

### Added

- **Asset picker UX**: Rigging, Post-Process, Animation, and Print panels now offer a visual, thumbnail-driven picker (`AssetTaskPicker`, built on the existing `useAssets` data and the previously-unused `ui/command.tsx` combobox) for selecting an input task ID, instead of requiring users to hand-type a raw UUID. Each panel filters to eligible assets (a completed 3D model for Rigging/Post-Process/Print; a completed rigging task for Animation's rig-task-id field). A manual entry field remains available alongside the picker
- **Crash containment**: a shared `ErrorBoundary` component (generalized from the 3D-preview-only boundary that used to live in `AssetPreview3D.tsx`) now wraps every Generate tab panel, so a render-time crash in one panel shows an inline message instead of blacking out the whole app

## [1.0.1] — 2026-08-26

### Documentation Sync — ADR-0001, ADR-0002, ADR-0003

- **coding_standards.md** → v1.0.1: Corrected SEC-02 API-key presence contract (`Result<bool, String>` not `Option<String>`); added SEC-09 download-origin allowlist rule per ADR-0002; clarified GIT-08 secret-scan filename-only output
- **technical_design_document.md** → v1.0.1 (MVP): Updated `get_api_key` signature to `Result<bool, String>`; added `validate_download_url` calls to `download_asset` listing per ADR-0002; updated signed-download-URLs row with SEC-09 reference; replaced input-validation row with explicit-validator wording
- **security_threat_model.md** → v1.0.1: Added SEC-09 to Tampering mitigation (SSRF prevention via host allowlist); noted `assets.meshy.ai` TLS covered by reqwest defaults in Residual Risk #1
- **technical_stack_documentation.md** → v1.0.1: Replaced Drei barrel import with direct `@react-three/drei/core/*.js` module imports; removed Environment maps from bundle tree and helper list; updated lighting to match implementation (ambient 1.2, directional [5,8,5] at 2.5, no Environment preset) per ADR-0003; updated ci.yml example to `push: [main]` + all PRs per ADR-0001; noted `next-themes` as vestigial dependency
- **UI_UX_Documentation.md** → v1.0.1: Added VP-09 (Drei core-path imports), VP-10 (lazy module-load rejection), VP-11 (CSP connect-src scoping), VP-12 (deterministic local lights, no Environment preset) per ADR-0003; updated §10.3 lighting table to match implementation; updated 3D Viewport guardrail count 8→12 and total 126→130; removed Environment from deliverables list
- **test_plan.md** → v1.0.1: Corrected TC-INF-06-01 keychain service name from `com.meshyforge.app` to `meshyforge` to match implementation
- **Github_Repository_Expectations.md** → v1.0.1: Narrowed CI-01 from "every push to any branch" to "every push to `main` and every pull request" per ADR-0001; updated §11.1 ci.yml trigger description
- **feature_requirements_documentation.md** → v1.0.1: Updated acceptance criteria from "GIVEN a push to any branch" to "GIVEN a push to `main` or a pull request" per ADR-0001

### Code

- `.github/workflows/ci.yml`: Removed `develop` from push trigger; removed `branches` filter from `pull_request` per ADR-0001
- `src/lib/runtime-guardrails.test.ts`: Added VP-12 assertion (no Environment import, no external CDN in connect-src)

### Fixed

- Completed tasks (e.g. Multi-Image to 3D) now save to the Gallery: `save_completed_task`'s Rust parameter and the `AssetRow` struct's read-side field were renamed to `task_type` to match the frontend's `taskType` key, restoring the IPC argument-name match Tauri requires
- The API key's "Validate" button no longer fails on a correct key that carries incidental leading/trailing whitespace from copy-paste; the key is trimmed before being sent to `validate_api_key`/`set_api_key`
- The API key now actually persists in the OS credential store: `keyring` had no platform backend feature enabled, so it silently used an in-memory mock with no state shared between calls — every `get_api_key` looked empty regardless of a prior `set_api_key`. Enabled `windows-native`, `apple-native`, and `async-secret-service` (pure-Rust D-Bus, no `libdbus` system dependency) so Windows Credential Manager, macOS Keychain, and Linux Secret Service are used for real
- API key validation no longer fails with an indistinguishable "invalid" on a machine where an HTTPS-scanning antivirus or corporate TLS-inspecting proxy is trusted by the OS but not by `reqwest`'s bundled CA list: switched from `rustls-tls` to `rustls-tls-native-roots`, which sources trusted roots from the OS certificate store (matching what `curl`/the browser already trust) instead of only a bundled Mozilla list
- `validate_api_key` now logs the real failure reason (HTTP status/body, or the full network/TLS error chain) server-side instead of discarding it — a genuine key failing for any non-auth reason previously looked identical to a wrong key

### Authentication Regression Coverage

- `security::keychain::tests::real_keychain_uses_a_real_os_backend_not_the_mock` (Rust, always runs — no `--ignored` needed): fails fast if `keyring` ever resolves to the mock backend again, without touching a real OS credential store
- `commands::assets::tests::save_completed_task_command_args_match_frontend_payload_shape` and `meshy::client::tests::get_balance_reaches_real_api_without_a_tls_trust_error` (`#[ignore]`d — real network/keychain): assert a request to the real Meshy API reaches an HTTP response instead of failing at the TLS layer
- `src/lib/runtime-guardrails.test.ts`: three new assertions parsing `Cargo.toml` and `ApiKeyManager.tsx` directly — `keyring` keeps its platform features, `reqwest` keeps `rustls-tls-native-roots`, and the API key is trimmed before every `invoke` call that sends it
- `src/hooks/useActiveTaskPolling.test.tsx` and `src/components/settings/ApiKeyManager.test.tsx`: pinned exact IPC key sets and whitespace-trimming behavior with dedicated regression tests

### Architecture Decision Records

- ADR-0001: CI Branch-Trigger and Branching-Model Reconciliation (Option C — hybrid `main` push + all PRs)
- ADR-0002: Signed Download Origin Policy (Option A — exact host allowlist `assets.meshy.ai`, new SEC-09)
- ADR-0003: 3D Preview Lighting (Option B — deterministic local lights, new VP-12)

## [1.0.0] — 2026-08-25

### Added

- **Phase 0 — Project Scaffold**: Tauri 2 + Vite 6 + React 19 + TypeScript 5.7 shell with green CI
- **Phase 1 — Backend Foundation**: Rust backend with MeshyClient (HTTP, SSE streaming, file download), SQLite database (6 tables, 7 indexes), OS keychain integration, 28 Tauri commands
- **Phase 2 — Core UI Shell**: Navigation sidebar, top bar with credit balance, status bar, settings panel (API key, preferences, about), Sonner toast system
- **Phase 3 — Generation Workflows**: 15 mutation hooks, 9 generate panels (text-to-3D, image-to-3D, multi-image, post-processing, rigging, animation, image generation, print tools, creative lab), task monitor with real-time progress
- **Phase 4 — Asset Library**: Gallery grid with search and tag filter, asset detail with 3D preview (lazy-loaded R3F), tag management, notes, favorites, export dialog
- **Phase 5 — Polish and Release**: Empty/error states, keyboard shortcuts, prompt presets, release and audit CI workflows, contributing guide
- Runtime regression guardrails for Drei imports, Tauri asset CSP, preview failure containment, and antivirus-safe Vite configuration
- Security regression tests for command validation, asset-path confinement, upload signatures, download origins, filename allowlists, and API-key input
- A filename-only CI guardrail that rejects realistic Meshy API keys in tracked files

### Security

- Restricted task polling, streaming, and deletion to supported Meshy endpoints and UUID task IDs
- Restricted signed asset downloads to HTTPS on `assets.meshy.ai` and fixed model/texture filenames
- Validated credit-consuming request bodies in Rust before client acquisition or network access
- Confined reveal operations to canonical paths under the managed asset directory
- Validated PNG, JPEG, and WebP uploads by extension and file signature
- Sanitized database, filesystem, keychain, header, and internal errors at the IPC boundary
- Replaced production mutex, authorization-header, and startup panics with fallible error handling
- Removed plaintext environment-key setup instructions and restored `Cargo.lock` tracking for reproducible builds

### Fixed

- Task creation now registers active tasks before polling so notifications and Task Monitor remain synchronized
- Meshy snake_case polling responses now map explicitly to frontend and SQLite fields
- Successful tasks now persist, download locally, and invalidate Gallery data without requiring a restart
- Remote thumbnails bypass Tauri file conversion while local assets use the scoped asset protocol
- Gallery previews now load the downloaded GLB instead of a placeholder and contain loader or lazy-module failures inside the preview panel
- Drei preview helpers use direct module imports, avoiding the broken unused `Stats` dependency when root prebundling is disabled

### Technical Details

- 43 Rust unit tests (39 passing; 4 OS-keychain tests intentionally ignored in standard CI)
- 23 frontend regression tests across task polling, IPC mapping, runtime guardrails, and 3D preview behavior
- TypeScript passes `tsc --noEmit`; Biome completes with two known polling-hook dependency warnings
- `cargo clippy` passes with zero warnings
- Three-vendor chunk (Three.js + R3F) code-split for lazy loading
- Dark-only theme with `prefers-reduced-motion` support
- WCAG 2.1 AA accessibility compliance
- Cross-platform CI (macOS, Windows, Linux)