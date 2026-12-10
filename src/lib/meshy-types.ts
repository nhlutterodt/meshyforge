// src/lib/meshy-types.ts
// Source: TDD §6.2 (canonical TypeScript type definitions)

// ─── Enums ─────────────────────────────────────────────────────
export type TaskStatus = 'PENDING' | 'IN_PROGRESS' | 'SUCCEEDED' | 'FAILED' | 'CANCELED';

export type ModelId = 'meshy-5' | 'meshy-6' | 'meshy-7' | 'latest';

export type TaskType =
  | 'text-to-3d-preview'
  | 'text-to-3d-refine'
  | 'image-to-3d'
  | 'multi-image-to-3d'
  | 'retexture'
  | 'remesh'
  | 'convert'
  | 'resize'
  | 'uv-unwrap'
  | 'rig'
  | 'animate'
  | 'text-to-motion'
  | 'text-to-image'
  | 'image-to-image'
  | 'print-multi-color'
  | 'print-analyze'
  | 'print-repair'
  | 'creative-lab-keychain-prototype'
  | 'creative-lab-keychain-build'
  | 'creative-lab-fridge-magnet-prototype'
  | 'creative-lab-fridge-magnet-build'
  | 'creative-lab-figure-prototype'
  | 'creative-lab-figure-build'
  | 'creative-lab-vinyl-figure-prototype'
  | 'creative-lab-vinyl-figure-build'
  | 'creative-lab-brick-figure-prototype'
  | 'creative-lab-brick-figure-build'
  | 'creative-lab-lamp-prototype'
  | 'creative-lab-lamp-build'
  | 'creative-lab-keycap-prototype'
  | 'creative-lab-keycap-build';

export type ExportFormat = 'glb' | 'fbx' | 'obj' | 'stl' | 'usdz' | '3mf';

// ─── Rights record (ADR-0018 / LM-01) ─────────────────────────
//
// `identifier` and `reason` are DERIVED IN RUST and cross IPC as plain strings.
// The frontend renders them and must never recompute them (D-1): a duplicated
// derivation is exactly the drift class this project keeps paying for.
export type RightsPredicate = 'yes' | 'no' | 'unknown';
export type PlanTier = 'free' | 'paid' | 'unknown';

export interface RightsRecord {
  readonly planTierAtGeneration: PlanTier | null;
  readonly publishedToCommunity: RightsPredicate | null;
  readonly thirdPartyMaterialAttested: RightsPredicate | null;
  readonly disclosurePosture: RightsPredicate | null;
  readonly recordedAt: number | null;
  /** DERIVED (Rust): `LicenseRef-Meshy-Paid-Owned` | `CC-BY-4.0` | `NOASSERTION`. */
  readonly identifier: string;
  /** DERIVED (Rust): which fact is missing when `identifier` is `NOASSERTION`. */
  readonly reason: string | null;
}

/**
 * A brand-new asset records **nothing**: predicates are null (pre-baseline /
 * never recorded), which the Rust derivation reads as `NOASSERTION`. It is
 * deliberately not `'unknown'`, which would be the app asserting on the owner's
 * behalf (ADR-0018).
 *
 * The `NOASSERTION` string here mirrors the Rust `RIGHTS_NOASSERTION` constant.
 * It is allowed in this file only — the source guardrail test fails if any other
 * file under `src/` mentions a rights identifier, so the derivation cannot be
 * reimplemented in the frontend.
 */
export const UNRECORDED_RIGHTS: RightsRecord = {
  planTierAtGeneration: null,
  publishedToCommunity: null,
  thirdPartyMaterialAttested: null,
  disclosurePosture: null,
  recordedAt: null,
  identifier: 'NOASSERTION',
  reason: 'tier-unrecorded',
};

// ─── Texture URLs ─────────────────────────────────────────────
export interface TextureUrl {
  baseColor: string | null;
  metallic: string | null;
  normal: string | null;
  roughness: string | null;
  emission: string | null;
}

// ─── API Request Types ────────────────────────────────────────
export interface TextTo3DPreviewRequest {
  mode: 'preview';
  prompt: string;
  modelType?: 'standard' | 'lowpoly' | 'smart-topology';
  aiModel?: ModelId;
  shouldRemesh?: boolean;
  topology?: 'quad' | 'triangle';
  targetPolycount?: number;
  decimationMode?: 1 | 2 | 3 | 4;
  poseMode?: 'a-pose' | 't-pose' | '';
  moderation?: boolean;
  targetFormats?: ExportFormat[];
  alphaThumbnail?: boolean;
  autoSize?: boolean;
  originAt?: 'bottom' | 'center';
}

export interface TextTo3DRefineRequest {
  mode: 'refine';
  previewTaskId: string;
  enablePbr?: boolean;
  textureResolution?: '2k' | '4k' | '8k';
  texturePrompt?: string;
  textureImageUrl?: string;
  aiModel?: ModelId;
  moderation?: boolean;
  removeLighting?: boolean;
  targetFormats?: ExportFormat[];
  autoSize?: boolean;
  originAt?: 'bottom' | 'center';
}

export interface ImageTo3DRequest {
  imageUrl: string;
  inputTaskId?: string;
  modelType?: 'standard' | 'smart-topology' | 'lowpoly';
  aiModel?: ModelId;
  ultraMode?: boolean;
  shouldTexture?: boolean;
  enablePbr?: boolean;
  textureResolution?: '2k' | '4k' | '8k';
  texturePrompt?: string;
  textureImageUrl?: string;
  shouldRemesh?: boolean;
  topology?: 'quad' | 'triangle';
  targetPolycount?: number;
  poseMode?: 'a-pose' | 't-pose' | '';
  imageEnhancement?: boolean;
  removeLighting?: boolean;
  moderation?: boolean;
  targetFormats?: ExportFormat[];
  autoSize?: boolean;
  originAt?: 'bottom' | 'center';
  alphaThumbnail?: boolean;
  multiViewThumbnails?: boolean;
}

export interface MultiImageTo3DRequest {
  imageUrls?: string[];
  inputTaskId?: string;
  aiModel?: ModelId;
  shouldTexture?: boolean;
  enablePbr?: boolean;
  textureResolution?: '2k' | '4k' | '8k';
  texturePrompt?: string;
  textureImageUrl?: string;
  textureImageUrls?: string[];
  shouldRemesh?: boolean;
  topology?: 'quad' | 'triangle';
  targetPolycount?: number;
  decimationMode?: 1 | 2 | 3 | 4;
  savePreRemeshedModel?: boolean;
  poseMode?: 'a-pose' | 't-pose' | '';
  imageEnhancement?: boolean;
  removeLighting?: boolean;
  moderation?: boolean;
  targetFormats?: ExportFormat[];
  autoSize?: boolean;
  originAt?: 'bottom' | 'center';
  alphaThumbnail?: boolean;
  multiViewThumbnails?: boolean;
}

export interface RemeshRequest {
  inputTaskId?: string;
  modelUrl?: string;
  targetFormats?: ExportFormat[];
  topology?: 'quad' | 'triangle';
  targetPolycount?: number;
  decimationMode?: 1 | 2 | 3 | 4;
  alphaThumbnail?: boolean;
}

export interface RetextureRequest {
  inputTaskId?: string;
  modelUrl?: string;
  textStylePrompt?: string;
  imageStyleUrl?: string;
  multiviewImageUrls?: string[];
  aiModel?: ModelId;
  enableOriginalUv?: boolean;
  enablePbr?: boolean;
  textureResolution?: '2k' | '4k' | '8k';
  removeLighting?: boolean;
  targetFormats?: ExportFormat[];
  alphaThumbnail?: boolean;
}

export interface ConvertRequest {
  inputTaskId?: string;
  modelUrl?: string;
  targetFormats: ExportFormat[];
}

export interface ResizeRequest {
  inputTaskId?: string;
  modelUrl?: string;
  resizeHeight?: number;
  resizeLongestSide?: number;
  autoSize?: boolean;
  originAt?: 'bottom' | 'center';
}

export interface RiggingRequest {
  inputTaskId?: string;
  modelUrl?: string;
  heightMeters?: number;
  textureImageUrl?: string;
}

export interface AnimationRequest {
  rigTaskId: string;
  /** One preset from the Animation Library (exactly one of actionId/actionIds/motionTaskId). */
  actionId?: number;
  /** 1-10 preset action IDs merged into one file (exactly one of the three). */
  actionIds?: number[];
  /** A SUCCEEDED text-to-motion task ID, retargeted onto the rig (exactly one of the three). */
  motionTaskId?: string;
  postProcess?: {
    operationType: 'change_fps' | 'fbx2usdz' | 'extract_armature';
    fps?: 24 | 25 | 30 | 60;
  };
}

export type TextToMotionMode = 'prime' | 'swift';

export interface TextToMotionRequest {
  /** Natural-language motion description (<= 400 chars). */
  prompt: string;
  /** `prime` (FBX, 10 credits) or `swift` (BVH, 3 credits). */
  mode: TextToMotionMode;
  /** Clip length in seconds, 2-10 in 0.5 steps. */
  duration: number;
}

export interface TextToImageRequest {
  aiModel: 'nano-banana' | 'nano-banana-2' | 'nano-banana-pro' | 'gpt-image-2';
  prompt: string;
  generateMultiView?: boolean;
  poseMode?: 'a-pose' | 't-pose';
  aspectRatio?: '1:1' | '16:9' | '9:16' | '4:3' | '3:4' | '3:2' | '2:3';
}

export interface ImageToImageRequest {
  aiModel: 'nano-banana' | 'nano-banana-2' | 'nano-banana-pro' | 'gpt-image-2';
  prompt: string;
  referenceImageUrls: string[];
  generateMultiView?: boolean;
  aspectRatio?: '1:1' | '16:9' | '9:16' | '4:3' | '3:4' | '3:2' | '2:3';
}

// ─── API Response Types ───────────────────────────────────────
//
// The Rust `provider::types::TaskCreateResponse` also carries `http_status` and
// `response_body` (TASK-0024), which feed task_log's audit columns. Both are
// `#[serde(skip)]`, so they never cross IPC and are deliberately NOT mirrored
// here — the wire shape is still exactly `{ result }`. The parity guardrail
// excludes `skip` fields for this reason, and a Rust test pins the serialized
// JSON so dropping `skip` fails there rather than silently widening this
// contract.
export interface TaskCreateResponse {
  result: string;
}

export interface TaskError {
  message: string;
  type?: string;
  code?: string;
  docUrl?: string;
}

// ─── Normalized Task Snapshot (ADR-0015 TPC-02/TPC-03) ────────
//
// The TypeScript mirror of `provider::types::TaskSnapshot`. `poll_task` and
// the `task-progress` event carry this shape — camelCase, provider-agnostic —
// instead of raw provider JSON (the LESSONS_LEARNED #10 snake/camel defect
// class). Field names must stay in lockstep with the Rust serde renames;
// `src/lib/ipc-contract.guardrail.test.ts` pins the closed enums.

/** Closed artifact taxonomy (ADR-0015 TPC-03). Mirrors `ArtifactRole`. */
export type ArtifactRole =
  | 'primary'
  | 'armature'
  | 'fpsVariant'
  | 'formatVariant'
  | 'presetClip'
  | 'motion'
  | 'preRemeshed';

/** Compact error summary for a FAILED/CANCELED task (TPC-02). Mirrors
 * `TaskErrorSummary`; `code` falls back to the provider's error type. */
export interface TaskErrorSummary {
  code: string;
  message: string;
}

/** One downloadable output of a task (TPC-03). Mirrors `TaskArtifact`.
 * `format` is the lower-case container key (`glb`, `fbx`, `usdz`, `bvh`, …)
 * and `label` is an optional sanitized slug (for example `walking`). */
export interface TaskArtifact {
  role: ArtifactRole;
  format: string;
  label?: string;
  url: string;
}

/** Normalized provider task response (ADR-0015 TPC-02). Mirrors
 * `provider::types::TaskSnapshot`. */
export interface TaskSnapshot {
  id: string;
  /** The serde wire value of the task type (`text-to-3d-preview`, `animate`, …). */
  taskType: string;
  status: TaskStatus;
  progress: number;
  error?: TaskErrorSummary | null;
  consumedCredits: number;
  /** Unix epoch milliseconds; 0 when the provider omitted the field. */
  createdAt: number;
  startedAt: number;
  finishedAt: number;
  thumbnailUrl?: string | null;
  artifacts: TaskArtifact[];
  /**
   * The raw provider JSON, verbatim. **Transitional** (ADR-0015 TPC-06): no
   * new code may read it; it is retired in step 4 once the last reader
   * (`PrintabilityReportCard`) moves to a typed report. Registered as TD-08.
   */
  providerPayload: unknown;
}

export interface BalanceResponse {
  balance: number;
}

// ─── Active Task (for taskStore) ──────────────────────────────
//
// `taskType` is the serde wire value (`text-to-3d-preview`, `rig`, …) and is
// what `poll_task`/`stream_task`/`delete_task` dispatch on (ADR-0015 TPC-05).
// The former `endpoint` field is removed: the frontend no longer keeps a copy
// of provider endpoint paths — `provider::meshy::ENDPOINT_MAP` is the only
// endpoint table.
// ─── Task tracking (ADR-0026) ─────────────────────────────────
//
// A task the Rust tracker is still following, as `list_tracked_tasks` returns
// it. Mirrors `storage::tracking::TrackedTaskView`. `state` is the tracker's
// own ledger state; `status` and `progress` are the asset row's, i.e. the last
// provider status the tracker persisted.
export interface TrackedTask {
  taskId: string;
  taskType: string;
  state: string;
  status: TaskStatus;
  progress: number;
  createdAt: number;
}

// Arguments of the `save_completed_task` command. Mirrors Rust
// `commands::assets::SaveCompletedTaskArgs` (camelCase serde). Since ADR-0026
// the Rust tracker saves finished tasks itself, so the frontend no longer
// calls the command; the mirror stays while the command stays registered, and
// the guardrail test keeps the two in step.
export interface SaveCompletedTaskArgs {
  taskId: string;
  taskType: string;
  prompt: string | null;
  aiModel: null;
  status: string;
  progress: number;
  consumedCredits: number;
  thumbnailUrl: string | null;
  artifacts: TaskArtifact[];
  textureUrls: Array<Record<string, string | null>> | null;
  createdAt: number;
  startedAt: number;
  finishedAt: number;
}

export interface ActiveTask {
  taskId: string;
  taskType: string;
  status: TaskStatus;
  progress: number;
  label: string;
  startedAt: number;
  error: string | null;
}

// ─── Asset Row (from SQLite via Tauri) ────────────────────────
//
// A texture entry from the `assets.texture_paths` blob. Entries are stored
// verbatim from the provider payload / downloaded-path maps, so their keys
// keep the provider shape (`base_color`, `metallic`, … or the camelCase
// form, depending on the writer) and are NOT normalized into TextureUrl
// (finding F2 — the Rust side deserializes the array without reshaping).
export type TexturePathEntry = Record<string, string | null>;

export interface AssetRow {
  id: string;
  /** Rights position (ADR-0018 / `LM-01`). Derived values come from Rust. */
  rights: RightsRecord;
  taskType: string;
  status: string;
  progress: number;
  consumedCredits: number;
  parentTaskId?: string;
  prompt?: string;
  imageUrl?: string;
  aiModel?: string;
  thumbnailPath?: string;
  /**
   * Role-keyed storage map (TPC-04): `primary` artifacts keep the bare
   * format key (`glb`, `fbx`, …); other roles use
   * `<role>[-<label>].<format>` (e.g. `armature.fbx`,
   * `presetClip-walking.glb`). Values are provider URLs before download,
   * local paths after. Crosses IPC as a JSON object (finding F2) — never
   * parse it with JSON.parse.
   */
  filePaths: Record<string, string>;
  texturePaths: TexturePathEntry[];
  notes: string;
  tags: string[];
  createdAt: number;
  startedAt: number;
  finishedAt: number;
  downloadedAt: number;
  errorMessage?: string;
  hasTextures: boolean;
  hasRig: boolean;
  hasAnimation: boolean;
  favorite: boolean;
  lastViewedAt: number;
}

// ─── Asset Page (paginated asset list, DAT-01) ───────────────
//
// Gallery assets load in pages of 50 (the catalog's `gallery_page_size`).
// `total` is the full match count for the same filter, so the UI can decide
// whether a "Load More" affordance is still warranted without guessing from a
// short page — the last page is often exactly full.
export interface AssetPage {
  assets: AssetRow[];
  total: number;
  /** Effective page size applied by the backend. */
  limit: number;
  offset: number;
}

// ─── Additional Request Types (from hook_implementations.md §1.3) ──
export interface UvUnwrapRequest {
  inputTaskId?: string;
  modelUrl?: string;
  targetFormats?: ExportFormat[];
}

export interface MultiColorPrintRequest {
  inputTaskId?: string;
  modelUrl?: string;
  maxColors?: number;
}

export interface AnalyzePrintabilityRequest {
  inputTaskId?: string;
  modelUrl?: string;
}

export interface RepairPrintabilityRequest {
  inputTaskId?: string;
  modelUrl?: string;
}

// ─── Print Analysis Result (FR-PRINT-02) ───────────────────────
// Normalized (camelCase) view of an analyze-printability task's completed
// result. The raw poll_task response is snake_case and undocumented (no
// /v1/print/analyze schema exists in Meshy_Documentation/) — see
// src/components/generate/PrintabilityReportCard.tsx for the raw shape and
// the parsing function that produces this type.
export interface PrintabilityReport {
  status: 'healthy' | 'warning' | 'error';
  issueCount: number;
  watertight: boolean;
  volume: number;
  nonManifoldEdgeCount: number;
  degenerateFaceCount: number;
  holeCount: number;
}

// ─── Download / Animation Library Types ───────────────────────
// ADR-0015 step 3: `download_asset` takes the typed role-tagged artifacts
// (TPC-03) instead of the legacy `format → url` map. Every artifact is
// downloaded — none may be silently dropped (TASK-0031).
export interface DownloadAssetRequest {
  taskId: string;
  artifacts: TaskArtifact[];
  thumbnailUrl?: string;
  textureUrls?: TextureUrl[];
}

export interface DownloadAssetResponse {
  /**
   * Role-keyed local paths (TPC-04): `primary` artifacts keep the bare format
   * key (`glb`, `fbx`, …); other roles use `<role>[-<label>].<format>` (for
   * example `armature.fbx`, `presetClip-walking.glb`).
   */
  filePaths: Record<string, string>;
  thumbnailPath: string | null;
  texturePaths: unknown | null;
}

export interface AnimationLibraryItem {
  id: number;
  /**
   * Stable slug. `id` carries the provider's `action_id`, which is documented
   * as non-contiguous — retired actions leave permanent gaps and vanish from
   * the catalogue — so `key` is the durable identity for storage and caching.
   */
  key: string;
  name: string;
  category: string;
  subCategory?: string;
  previewUrl?: string;
}

// ─── Creative Lab Types ────────────────────────────────────────
// Source: FRD FR-CLAB-01–07. Each of the 7 products has a two-stage
// prototype -> build flow backed by its own pair of real TaskType wire
// values (see the `creative-lab-*` members of `TaskType` above).
export type CreativeLabProductType =
  | 'keychain'
  | 'fridge-magnet'
  | 'figure'
  | 'vinyl-figure'
  | 'brick-figure'
  | 'lamp'
  | 'keycap';

export type CreativeLabOutputFormat = 'glb' | 'obj' | 'stl' | 'zip';
export type CreativeLabBadgeShape = 'circle' | 'rounded-rect' | 'hexagon' | 'shield' | 'star';
export type CreativeLabReliefCurve = 'linear' | 'gamma' | 's-curve';

/** FR-CLAB-01-F2 / FR-CLAB-02-F2 — the 14 badge-relief build options shared
 * by Keychain and Fridge Magnet (which differs only in its defaults). */
export interface CreativeLabBadgeOptions {
  badgeShape?: CreativeLabBadgeShape;
  sizeMm?: number;
  reliefHeightMm?: number;
  reliefOffsetMm?: number;
  baseThicknessMm?: number;
  hasClosedBack?: boolean;
  reliefCurve?: CreativeLabReliefCurve;
  curveParam?: number;
  invertDepth?: boolean;
  smoothing?: number;
  reliefScale?: number;
  depthThreshold?: number;
  removeBackground?: boolean;
  exportResolution?: number;
}

/** FR-CLAB-06-F3 — the 10 Lamp geometry build options. */
export interface CreativeLabLampOptions {
  diameterMm?: number;
  thicknessMm?: number;
  cutAmountPercent?: number;
  lightSourcePreset?: 'bambu_mh001_60mm' | 'none';
  fixtureOffsetXMm?: number;
  fixtureOffsetZMm?: number;
  rotateXDeg?: number;
  rotateYDeg?: number;
  rotateZDeg?: number;
  includeResultJson?: boolean;
}

/** FR-CLAB-07-F2 — the 3 Keycap geometry build options. */
export interface CreativeLabKeycapOptions {
  baseModel?: 'cherry-mx-1x1-r1';
  headSizeMm?: number;
  verticalOffsetMm?: number;
}

/** Prototype-stage request. `type` selects which real backend TaskType wire
 * value fires (FR-CLAB-01-F1/03-F1/06-F1/07-F1, etc.). Lamp is the only
 * product where `text` and `imageUrl` are mutually exclusive (FR-CLAB-06-F1);
 * every other product uses `imageUrl` only. `name` is Keychain/Fridge-Magnet
 * only (optional); `imageSubject` is Lamp-only. */
export interface CreativeLabPrototypeRequest {
  type: TaskType;
  imageUrl?: string;
  text?: string;
  name?: string;
  imageSubject?: 'character' | 'landscape';
}

/** Build-stage request, chained from a succeeded prototype's task ID.
 * `candidateId` is required for Keycap only (FR-CLAB-07-F2). `options`'
 * shape depends on the product `type`: `CreativeLabBadgeOptions` for
 * Keychain/Fridge Magnet, `CreativeLabLampOptions` for Lamp,
 * `CreativeLabKeycapOptions` for Keycap; Figure/Vinyl Figure/Brick Figure
 * take no build options at all (FR-CLAB-03-F2). */
export interface CreativeLabBuildRequest {
  type: TaskType;
  inputTaskId: string;
  candidateId?: string;
  options?: CreativeLabBadgeOptions | CreativeLabLampOptions | CreativeLabKeycapOptions;
  targetFormat?: CreativeLabOutputFormat;
}

// ─── Format registry and local conversion (ADR-0025) ──────────
//
// Mirrors of `src-tauri/src/formats.rs` and `commands/conversions.rs`. Rust is
// the source of truth: the frontend never hard-codes which formats convert
// locally — it reads the catalog.

export type FormatKind = 'image' | 'model' | 'motion' | 'material';

/** One format registry entry. Mirrors `formats::FormatInfo`. */
export interface FormatInfo {
  key: string;
  label: string;
  kind: FormatKind;
  extensions: string[];
  mime: string;
  /** The local engine can read this format (free, offline). */
  localConvertSource: boolean;
  /** The local engine can write this format (free, offline). */
  localConvertTarget: boolean;
  /** The provider's Convert task can produce this format (costs credits). */
  remoteConvertTarget: boolean;
}

/** `file_paths` role prefix of a locally converted file (`localConversion.stl`). */
export const LOCAL_CONVERSION_ROLE = 'localConversion';

/** Result of `convert_asset_local`. Mirrors `LocalConversionResult`. */
export interface LocalConversionResult {
  conversionId: string;
  /** The `file_paths` key the output is registered under. */
  outputKey: string;
  path: string;
  sourceFormat: string;
  targetFormat: string;
  vertices: number;
  triangles: number;
  outputBytes: number;
  outputSha256: string;
  /** What a geometry-only conversion could not carry (`materials`, …). */
  dropped: string[];
  /** True when an existing, still-intact conversion was returned. */
  reused: boolean;
}

export type ConversionStatus = 'running' | 'succeeded' | 'failed' | 'interrupted';

/** One conversion ledger row. Mirrors `storage::conversions::ConversionRecord`. */
export interface ConversionRecord {
  id: string;
  assetId: string;
  sourceKey: string;
  sourceFormat: string;
  targetFormat: string;
  outputKey: string;
  status: ConversionStatus;
  errorCode: string | null;
  inputSha256: string | null;
  outputSha256: string | null;
  inputBytes: number;
  outputBytes: number;
  vertices: number;
  triangles: number;
  dropped: string[];
  startedAt: number;
  finishedAt: number;
}

export type AssetFileStatus =
  | 'match'
  | 'unverifiable'
  | 'mismatch'
  | 'missing'
  | 'remote'
  | 'invalid';

/** One file's integrity verdict. Mirrors `AssetFileCheck`. */
export interface AssetFileCheck {
  key: string;
  format: string | null;
  status: AssetFileStatus;
  reason: string | null;
  bytes: number;
}
