// MeshyForge — format catalog, file verification and local conversion commands
//
// Source: ADR-0025. The command layer here only validates, plans and records;
// the geometry work is `crate::convert`, the format rules are `crate::formats`
// and the ledger is `storage::conversions`.
//
// Safety model of `convert_asset_local`, in the order things happen:
//
//   1. Every argument is validated and every path resolved BEFORE any side
//      effect. The source is read from the asset row's own `file_paths` (never
//      from a path the caller supplies) and must canonicalise inside
//      `data_dir/assets`. The destination is DERIVED — asset directory plus a
//      fixed name — and is never caller- or database-supplied.
//   2. A ledger row is written as `running` first. SQLite's partial unique
//      index refuses a second concurrent conversion to the same target.
//   3. The engine writes to a temporary file, verifies it by re-reading it, and
//      commits without clobbering. The source is never opened for writing.
//   4. The output is registered in `file_paths` and the ledger row finalised in
//      one transaction. If that fails the output file is removed again, so a
//      file the library does not know about is never left behind.
//   5. A crash at any point leaves a `running` row, which startup recovery
//      (`app_state::recover_interrupted_conversions`) marks `interrupted` and
//      whose temporary file it sweeps.

use crate::app_state::AppState;
use crate::commands::assets::canonical_asset_path;
use crate::commands::error::error_json;
use crate::commands::validation::validate_task_id;
use crate::convert::{self, ConversionReport, ConvertLimits};
use crate::formats::{self, AssetFormat, FormatInfo, Verdict};
use crate::storage::conversions::{
    BeginConversion, CompleteConversion, ConversionOutcome, ConversionRecord, NewConversion,
};
use crate::storage::Database;
use serde::Serialize;
use std::path::{Path, PathBuf};

/// Storage-key role of a locally converted file: `localConversion.<format>`.
/// Distinct from every provider `ArtifactRole` on purpose — a geometry-only
/// local conversion must never be mistaken for the provider's own artifact.
pub const LOCAL_CONVERSION_ROLE: &str = "localConversion";

const DATABASE_ERROR_MESSAGE: &str = "Database error. Try restarting the app.";

/// Result of `convert_asset_local`.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct LocalConversionResult {
    pub conversion_id: String,
    /// The `file_paths` key the output is registered under.
    pub output_key: String,
    pub path: String,
    pub source_format: String,
    pub target_format: String,
    pub vertices: i64,
    pub triangles: i64,
    pub output_bytes: i64,
    pub output_sha256: String,
    /// What a geometry-only conversion could not carry (`materials`, …).
    pub dropped: Vec<String>,
    /// True when an existing, still-intact conversion was returned instead of
    /// converting again.
    pub reused: bool,
}

/// One file's integrity verdict (`verify_asset_files`).
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AssetFileCheck {
    pub key: String,
    pub format: Option<&'static str>,
    /// `match | unverifiable | mismatch | missing | remote | invalid`
    pub status: &'static str,
    /// Stable reason key for `mismatch` / `invalid`; never file content.
    pub reason: Option<&'static str>,
    pub bytes: i64,
}

/// The format registry (`crate::formats`) — the frontend's single source for
/// which formats exist and what can be converted where.
#[tauri::command]
pub async fn get_format_catalog() -> Result<Vec<FormatInfo>, String> {
    Ok(formats::catalog())
}

/// Convert one of an asset's downloaded 3D files to another format locally —
/// no network, no credits. Geometry only; see `LocalConversionResult::dropped`.
#[tauri::command]
pub async fn convert_asset_local(
    state: tauri::State<'_, AppState>,
    asset_id: String,
    source_key: String,
    target_format: String,
) -> Result<LocalConversionResult, String> {
    convert_asset_local_inner(&state, &asset_id, &source_key, &target_format).await
}

/// The conversion ledger for one asset, newest first.
#[tauri::command]
pub async fn list_asset_conversions(
    state: tauri::State<'_, AppState>,
    asset_id: String,
) -> Result<Vec<ConversionRecord>, String> {
    list_asset_conversions_inner(&state, &asset_id)
}

/// Check every file an asset owns against its declared format (and, for local
/// conversions, against the digest recorded when it was produced).
#[tauri::command]
pub async fn verify_asset_files(
    state: tauri::State<'_, AppState>,
    asset_id: String,
) -> Result<Vec<AssetFileCheck>, String> {
    verify_asset_files_inner(&state, &asset_id).await
}

fn database_error(error: &rusqlite::Error) -> String {
    log::error!("Conversion ledger operation failed: {error}");
    error_json("DATABASE_ERROR", DATABASE_ERROR_MESSAGE)
}

fn invalid_input(message: &str) -> String {
    error_json("INVALID_INPUT", message)
}

pub(crate) fn local_conversion_key(target: AssetFormat) -> String {
    format!("{LOCAL_CONVERSION_ROLE}.{}", target.key())
}

fn is_local_conversion_key(key: &str) -> bool {
    key.strip_prefix(LOCAL_CONVERSION_ROLE)
        .is_some_and(|rest| rest.starts_with('.'))
}

/// Everything a conversion needs, resolved and validated, with no side effect
/// taken yet.
#[derive(Debug, Clone)]
struct ConversionPlan {
    conversion_id: String,
    asset_id: String,
    source_key: String,
    source_path: PathBuf,
    source: AssetFormat,
    target: AssetFormat,
    output_key: String,
    destination: PathBuf,
    /// The path currently registered under `output_key`, if any.
    registered_output: Option<String>,
}

fn read_file_paths(
    database: &Database,
    asset_id: &str,
) -> Result<serde_json::Map<String, serde_json::Value>, String> {
    let raw = database
        .get_asset_file_paths(asset_id)
        .map_err(|error| database_error(&error))?
        .ok_or_else(|| invalid_input("That asset is no longer in the library."))?;
    serde_json::from_str::<serde_json::Value>(&raw)
        .ok()
        .and_then(|value| value.as_object().cloned())
        .ok_or_else(|| error_json("DATABASE_ERROR", "This asset's file list is unreadable."))
}

fn plan_conversion(
    state: &AppState,
    asset_id: &str,
    source_key: &str,
    target_format: &str,
) -> Result<ConversionPlan, String> {
    // The id becomes a directory name below, so it is validated first.
    validate_task_id(asset_id).map_err(invalid_input)?;

    let target = AssetFormat::from_key(target_format)
        .filter(|format| format.mesh_format().is_some())
        .ok_or_else(|| invalid_input("That format cannot be produced by local conversion."))?;
    if is_local_conversion_key(source_key) {
        // Converting a conversion compounds what was already dropped.
        return Err(invalid_input(
            "Convert from an original file, not from a converted copy.",
        ));
    }
    let source = formats::format_of_storage_key(source_key)
        .filter(|format| format.mesh_format().is_some())
        .ok_or_else(|| invalid_input("That file cannot be read by local conversion."))?;
    if source == target {
        return Err(invalid_input("The file is already in that format."));
    }

    let file_paths = read_file_paths(&state.database, asset_id)?;
    let stored = file_paths
        .get(source_key)
        .and_then(serde_json::Value::as_str)
        .ok_or_else(|| invalid_input("This asset does not have that file."))?;
    let source_path = canonical_asset_path(&state.data_dir, stored)?;

    let invalid_path = || error_json("INVALID_PATH", "The asset's storage folder is unavailable.");
    let asset_root = state
        .data_dir
        .join("assets")
        .canonicalize()
        .map_err(|_| invalid_path())?;
    let asset_dir = state.asset_dir(asset_id);
    std::fs::create_dir_all(&asset_dir).map_err(|_| invalid_path())?;
    let asset_dir = asset_dir.canonicalize().map_err(|_| invalid_path())?;
    if !asset_dir.starts_with(&asset_root) {
        return Err(invalid_path());
    }

    let output_key = local_conversion_key(target);
    let extension = target.extensions().first().copied().unwrap_or(target.key());
    Ok(ConversionPlan {
        conversion_id: uuid::Uuid::new_v4().to_string(),
        asset_id: asset_id.to_string(),
        source_key: source_key.to_string(),
        source_path,
        source,
        target,
        registered_output: file_paths
            .get(&output_key)
            .and_then(serde_json::Value::as_str)
            .map(str::to_string),
        output_key,
        destination: asset_dir.join(format!("converted_model.{extension}")),
    })
}

/// Streamed SHA-256 of a file (never loads the file into memory).
fn sha256_file(path: &Path) -> std::io::Result<String> {
    use sha2::{Digest, Sha256};
    use std::io::Read;

    let mut file = std::fs::File::open(path)?;
    let mut hasher = Sha256::new();
    let mut buffer = vec![0u8; 64 * 1024];
    loop {
        let read = file.read(&mut buffer)?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
    }
    Ok(hex::encode(hasher.finalize()))
}

fn to_i64(value: u64) -> i64 {
    i64::try_from(value).unwrap_or(i64::MAX)
}

/// Return the existing conversion when it is provably still the bytes the
/// ledger recorded for this same source. Read-only.
fn try_reuse(database: &Database, plan: &ConversionPlan) -> Option<LocalConversionResult> {
    let registered = plan.registered_output.as_deref()?;
    let registered_path = Path::new(registered).canonicalize().ok()?;
    if registered_path != plan.destination {
        return None;
    }
    let record = database
        .latest_successful_conversion(&plan.asset_id, &plan.output_key)
        .ok()??;
    if record.source_key != plan.source_key {
        return None;
    }
    // The source must still be the bytes that produced this output: a
    // replaced or re-downloaded source keeps its key but not its geometry.
    let recorded_input = record.input_sha256.as_deref()?;
    if sha256_file(&plan.source_path).ok()?.as_str() != recorded_input {
        return None;
    }
    let recorded = record.output_sha256.as_deref()?;
    if sha256_file(&registered_path).ok()?.as_str() != recorded {
        return None;
    }
    Some(LocalConversionResult {
        conversion_id: record.id,
        output_key: plan.output_key.clone(),
        path: plan.destination.to_string_lossy().into_owned(),
        source_format: record.source_format,
        target_format: record.target_format,
        vertices: record.vertices,
        triangles: record.triangles,
        output_bytes: record.output_bytes,
        output_sha256: recorded.to_string(),
        dropped: record.dropped,
        reused: true,
    })
}

/// Remove a stale file at the derived destination. Only a regular file is ever
/// removed; anything else there is refused rather than followed.
fn remove_managed_leftover(destination: &Path) -> Result<(), String> {
    match std::fs::symlink_metadata(destination) {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(_) => Err(error_json(
            "FILESYSTEM_ERROR",
            "The conversion destination could not be inspected.",
        )),
        Ok(metadata) if metadata.is_file() && !metadata.file_type().is_symlink() => {
            std::fs::remove_file(destination).map_err(|_| {
                error_json(
                    "FILESYSTEM_ERROR",
                    "A previous conversion could not be replaced.",
                )
            })
        }
        Ok(_) => Err(error_json(
            "INVALID_PATH",
            "The conversion destination is not a regular file.",
        )),
    }
}

/// A failure inside the exclusive section: the envelope for the caller and the
/// stable code for the ledger.
struct StepFailure {
    ledger_code: &'static str,
    envelope: String,
}

fn convert_exclusive(
    database: &Database,
    plan: &ConversionPlan,
) -> Result<ConversionReport, StepFailure> {
    let step = |ledger_code: &'static str| {
        move |envelope: String| StepFailure {
            ledger_code,
            envelope,
        }
    };

    // An output that failed the reuse check is unregistered before it is
    // replaced, so the library never points at a file mid-replacement.
    if plan.registered_output.is_some() {
        database
            .remove_file_path_key(&plan.asset_id, &plan.output_key)
            .map_err(|error| database_error(&error))
            .map_err(step("CONVERT_LEDGER_FAILED"))?;
    }
    remove_managed_leftover(&plan.destination).map_err(step("CONVERT_DESTINATION_BLOCKED"))?;

    let (Some(source), Some(target)) = (plan.source.mesh_format(), plan.target.mesh_format())
    else {
        return Err(StepFailure {
            ledger_code: "CONVERT_UNSUPPORTED_PAIR",
            envelope: invalid_input("That conversion is not supported locally."),
        });
    };

    // No directory-wide sweep here: another target's conversion of this asset
    // may be mid-write. The engine clears this target's own temporary file,
    // and startup recovery removes whatever a crash left behind.
    let report = convert::convert_file(
        &plan.source_path,
        source,
        &plan.destination,
        target,
        &ConvertLimits::default(),
    )
    .map_err(|error| StepFailure {
        ledger_code: error.code(),
        envelope: error_json("CONVERSION_FAILED", &error.message()),
    })?;

    let outcome = ConversionOutcome {
        input_sha256: &report.input_sha256,
        output_sha256: &report.output_sha256,
        input_bytes: report.input_bytes,
        output_bytes: report.output_bytes,
        vertices: report.vertices,
        triangles: report.triangles,
        dropped: &report.dropped,
    };
    let committed = database.complete_conversion(
        &plan.conversion_id,
        &plan.asset_id,
        &plan.output_key,
        &plan.destination.to_string_lossy(),
        &outcome,
    );
    let failure = match committed {
        Ok(CompleteConversion::Committed) => return Ok(report),
        Ok(CompleteConversion::AssetUnavailable) => StepFailure {
            ledger_code: "CONVERT_ASSET_GONE",
            envelope: invalid_input("That asset is no longer in the library."),
        },
        Ok(CompleteConversion::NotRunning) => StepFailure {
            ledger_code: "CONVERT_INTERRUPTED",
            envelope: error_json(
                "CONVERSION_FAILED",
                "The conversion was interrupted before it could be saved. Try again.",
            ),
        },
        Err(error) => StepFailure {
            ledger_code: "CONVERT_LEDGER_FAILED",
            envelope: database_error(&error),
        },
    };
    // The library does not know this file, so it must not stay on disk.
    let _ = std::fs::remove_file(&plan.destination);
    Err(failure)
}

fn run_conversion(
    database: &Database,
    plan: &ConversionPlan,
) -> Result<LocalConversionResult, String> {
    if let Some(reused) = try_reuse(database, plan) {
        return Ok(reused);
    }

    let begun = database
        .begin_conversion(&NewConversion {
            id: &plan.conversion_id,
            asset_id: &plan.asset_id,
            source_key: &plan.source_key,
            source_format: plan.source.key(),
            target_format: plan.target.key(),
            output_key: &plan.output_key,
        })
        .map_err(|error| database_error(&error))?;
    if begun == BeginConversion::AlreadyRunning {
        return Err(error_json(
            "CONVERSION_IN_PROGRESS",
            "This asset is already being converted to that format.",
        ));
    }

    match convert_exclusive(database, plan) {
        Ok(report) => Ok(LocalConversionResult {
            conversion_id: plan.conversion_id.clone(),
            output_key: plan.output_key.clone(),
            path: plan.destination.to_string_lossy().into_owned(),
            source_format: plan.source.key().to_string(),
            target_format: plan.target.key().to_string(),
            vertices: to_i64(report.vertices),
            triangles: to_i64(report.triangles),
            output_bytes: to_i64(report.output_bytes),
            output_sha256: report.output_sha256,
            dropped: report.dropped.iter().map(|key| key.to_string()).collect(),
            reused: false,
        }),
        Err(failure) => {
            if let Err(error) = database.fail_conversion(&plan.conversion_id, failure.ledger_code) {
                log::error!("Could not record a failed conversion: {error}");
            }
            log::warn!(
                "Local conversion {} -> {} failed: {}",
                plan.source.key(),
                plan.target.key(),
                failure.ledger_code
            );
            Err(failure.envelope)
        }
    }
}

pub(crate) async fn convert_asset_local_inner(
    state: &AppState,
    asset_id: &str,
    source_key: &str,
    target_format: &str,
) -> Result<LocalConversionResult, String> {
    let plan = plan_conversion(state, asset_id, source_key, target_format)?;
    let database = state.database.clone();
    let conversion_id = plan.conversion_id.clone();

    // Parsing and hashing are CPU- and disk-bound; keep them off the async
    // runtime's worker threads.
    let worker = database.clone();
    match tokio::task::spawn_blocking(move || run_conversion(&worker, &plan)).await {
        Ok(result) => result,
        Err(_) => {
            // The worker died without finalising its ledger row.
            let _ = database.fail_conversion(&conversion_id, "CONVERT_WORKER_STOPPED");
            Err(error_json(
                "INTERNAL_ERROR",
                "The conversion stopped unexpectedly.",
            ))
        }
    }
}

pub(crate) fn list_asset_conversions_inner(
    state: &AppState,
    asset_id: &str,
) -> Result<Vec<ConversionRecord>, String> {
    validate_task_id(asset_id).map_err(invalid_input)?;
    state
        .database
        .list_conversions(asset_id)
        .map_err(|error| database_error(&error))
}

fn check_one_file(
    database: &Database,
    asset_root: &Path,
    asset_id: &str,
    key: &str,
    value: &serde_json::Value,
) -> AssetFileCheck {
    let format = formats::format_of_storage_key(key);
    let check = |status: &'static str, reason: Option<&'static str>, bytes: u64| AssetFileCheck {
        key: key.to_string(),
        format: format.map(AssetFormat::key),
        status,
        reason,
        bytes: to_i64(bytes),
    };

    let Some(stored) = value.as_str() else {
        return check("invalid", Some("notAString"), 0);
    };
    if stored.starts_with("http://") || stored.starts_with("https://") {
        return check("remote", None, 0);
    }
    let stored = Path::new(stored);
    if !stored.is_absolute() {
        return check("invalid", Some("relativePath"), 0);
    }
    let metadata = match std::fs::symlink_metadata(stored) {
        Ok(metadata) => metadata,
        Err(_) => return check("missing", None, 0),
    };
    if !metadata.is_file() || metadata.file_type().is_symlink() {
        return check("invalid", Some("notARegularFile"), 0);
    }
    let Ok(canonical) = stored.canonicalize() else {
        return check("missing", None, 0);
    };
    if !canonical.starts_with(asset_root) {
        return check("invalid", Some("outsideAssetStorage"), 0);
    }
    let bytes = metadata.len();

    let Some(format) = format else {
        return check("unverifiable", None, bytes);
    };
    let verdict = match formats::verify_file(&canonical, format) {
        Ok(verdict) => verdict,
        Err(_) => return check("missing", None, bytes),
    };
    if let Verdict::Mismatch(reason) = verdict {
        return check("mismatch", Some(reason), bytes);
    }

    // A local conversion has a recorded digest: prove the bytes are unchanged.
    if is_local_conversion_key(key) {
        let recorded = database
            .latest_successful_conversion(asset_id, key)
            .ok()
            .flatten()
            .and_then(|record| record.output_sha256);
        return match (recorded, sha256_file(&canonical)) {
            (Some(recorded), Ok(actual)) if recorded == actual => check("match", None, bytes),
            (Some(_), Ok(_)) => check("mismatch", Some("digest"), bytes),
            (None, _) => check("unverifiable", Some("noLedgerRecord"), bytes),
            (_, Err(_)) => check("missing", None, bytes),
        };
    }
    check(verdict.wire(), None, bytes)
}

pub(crate) async fn verify_asset_files_inner(
    state: &AppState,
    asset_id: &str,
) -> Result<Vec<AssetFileCheck>, String> {
    validate_task_id(asset_id).map_err(invalid_input)?;
    let file_paths = read_file_paths(&state.database, asset_id)?;
    // A missing asset root simply means nothing can be inside it.
    let asset_root = state
        .data_dir
        .join("assets")
        .canonicalize()
        .unwrap_or_else(|_| state.data_dir.join("assets"));
    let database = state.database.clone();
    let asset_id = asset_id.to_string();

    tokio::task::spawn_blocking(move || {
        // `serde_json::Map` iterates in key order, so the report is stable.
        file_paths
            .iter()
            .map(|(key, value)| check_one_file(&database, &asset_root, &asset_id, key, value))
            .collect()
    })
    .await
    .map_err(|_| error_json("INTERNAL_ERROR", "The file check stopped unexpectedly."))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::meshy::models::AssetRecord;
    use crate::storage::conversions::{STATUS_FAILED, STATUS_SUCCEEDED};
    use std::sync::Arc;

    const ASSET_ID: &str = "018f4f3e-7b1a-7c3d-9e2f-0a1b2c3d4e5f";

    fn make_state() -> AppState {
        let dir = tempfile::tempdir().unwrap().keep();
        AppState::new_with_keychain(dir, Arc::new(crate::security::InMemoryKeychain::new()))
            .unwrap()
    }

    fn code_of(error: &str) -> String {
        let parsed: serde_json::Value = serde_json::from_str(error).unwrap();
        parsed["code"].as_str().unwrap().to_string()
    }

    /// A valid one-triangle GLB: POSITION (3 x VEC3 f32) + u16 indices.
    fn triangle_glb() -> Vec<u8> {
        let json = serde_json::json!({
            "asset": { "version": "2.0" },
            "scene": 0,
            "scenes": [{ "nodes": [0] }],
            "nodes": [{ "mesh": 0 }],
            "meshes": [{ "primitives": [{ "attributes": { "POSITION": 0 }, "indices": 1 }] }],
            "materials": [{ "name": "painted" }],
            "buffers": [{ "byteLength": 44 }],
            "bufferViews": [
                { "buffer": 0, "byteOffset": 0, "byteLength": 36 },
                { "buffer": 0, "byteOffset": 36, "byteLength": 6 }
            ],
            "accessors": [
                { "bufferView": 0, "componentType": 5126, "count": 3, "type": "VEC3",
                  "min": [0.0, 0.0, 0.0], "max": [1.0, 1.0, 0.0] },
                { "bufferView": 1, "componentType": 5123, "count": 3, "type": "SCALAR" }
            ]
        })
        .to_string();

        let mut bin = Vec::new();
        for value in [0.0f32, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0] {
            bin.extend_from_slice(&value.to_le_bytes());
        }
        for index in [0u16, 1, 2] {
            bin.extend_from_slice(&index.to_le_bytes());
        }
        bin.resize(44, 0);

        let mut json_chunk = json.into_bytes();
        while json_chunk.len() % 4 != 0 {
            json_chunk.push(b' ');
        }
        let total = 12 + 8 + json_chunk.len() + 8 + bin.len();
        let mut out = Vec::new();
        out.extend_from_slice(&crate::glb::GLB_MAGIC.to_le_bytes());
        out.extend_from_slice(&crate::glb::GLB_VERSION.to_le_bytes());
        out.extend_from_slice(&(total as u32).to_le_bytes());
        out.extend_from_slice(&(json_chunk.len() as u32).to_le_bytes());
        out.extend_from_slice(&crate::glb::JSON_CHUNK.to_le_bytes());
        out.extend_from_slice(&json_chunk);
        out.extend_from_slice(&(bin.len() as u32).to_le_bytes());
        out.extend_from_slice(&crate::glb::BIN_CHUNK.to_le_bytes());
        out.extend_from_slice(&bin);
        out
    }

    fn record(file_paths: serde_json::Value) -> AssetRecord {
        AssetRecord {
            rights: Default::default(),
            id: ASSET_ID.to_string(),
            meshy_type: "text-to-3d".to_string(),
            parent_task_id: None,
            prompt: None,
            image_url: None,
            ai_model: None,
            status: "SUCCEEDED".to_string(),
            progress: 100,
            consumed_credits: 0,
            thumbnail_path: None,
            file_paths_json: file_paths.to_string(),
            texture_paths_json: "[]".to_string(),
            notes: String::new(),
            tags_json: "[]".to_string(),
            created_at: 1,
            started_at: 1,
            finished_at: 1,
            downloaded_at: 1,
            error_message: None,
            has_textures: false,
            has_rig: false,
            has_animation: false,
            favorite: false,
            last_viewed_at: 0,
        }
    }

    /// A state with one asset whose `glb` is `bytes` on disk.
    fn state_with_glb(bytes: &[u8]) -> (AppState, PathBuf) {
        let state = make_state();
        let asset_dir = state.asset_dir(ASSET_ID);
        std::fs::create_dir_all(&asset_dir).unwrap();
        let source = asset_dir.join("model.glb");
        std::fs::write(&source, bytes).unwrap();
        state
            .database
            .insert_asset(&record(
                serde_json::json!({ "glb": source.to_string_lossy() }),
            ))
            .unwrap();
        (state, source)
    }

    fn file_paths(state: &AppState) -> serde_json::Value {
        serde_json::from_str(
            &state
                .database
                .get_asset_file_paths(ASSET_ID)
                .unwrap()
                .unwrap(),
        )
        .unwrap()
    }

    fn leftovers(state: &AppState) -> Vec<String> {
        std::fs::read_dir(state.asset_dir(ASSET_ID))
            .unwrap()
            .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
            .filter(|name| name != "model.glb")
            .collect()
    }

    #[tokio::test]
    async fn converts_a_glb_to_stl_and_registers_it_with_a_ledger_row() {
        let source_bytes = triangle_glb();
        let (state, source) = state_with_glb(&source_bytes);

        let result = convert_asset_local_inner(&state, ASSET_ID, "glb", "stl")
            .await
            .unwrap();

        assert!(!result.reused);
        assert_eq!(result.output_key, "localConversion.stl");
        assert_eq!(result.source_format, "glb");
        assert_eq!(result.target_format, "stl");
        assert_eq!(result.triangles, 1);
        assert!(result.dropped.contains(&"materials".to_string()));

        // The output is a well-formed binary STL of exactly one triangle.
        let output = std::fs::read(&result.path).unwrap();
        assert_eq!(output.len(), 84 + 50);
        assert_eq!(result.output_bytes, 134);
        assert_eq!(
            formats::verify_file(Path::new(&result.path), AssetFormat::Stl).unwrap(),
            Verdict::Match
        );

        // Registered under the local-conversion key; the original is untouched.
        let paths = file_paths(&state);
        assert_eq!(paths["localConversion.stl"], result.path.as_str());
        assert_eq!(paths["glb"], source.to_string_lossy().as_ref());
        assert_eq!(std::fs::read(&source).unwrap(), source_bytes);

        let ledger = state.database.list_conversions(ASSET_ID).unwrap();
        assert_eq!(ledger.len(), 1);
        assert_eq!(ledger[0].status, STATUS_SUCCEEDED);
        assert_eq!(ledger[0].id, result.conversion_id);
        assert_eq!(
            ledger[0].output_sha256.as_deref(),
            Some(result.output_sha256.as_str())
        );
        assert_eq!(
            ledger[0].output_sha256.as_deref(),
            Some(sha256_file(Path::new(&result.path)).unwrap().as_str())
        );
        assert_eq!(leftovers(&state), ["converted_model.stl"]);
    }

    #[tokio::test]
    async fn an_intact_conversion_is_reused_and_a_damaged_one_is_rebuilt() {
        let (state, _) = state_with_glb(&triangle_glb());
        let first = convert_asset_local_inner(&state, ASSET_ID, "glb", "obj")
            .await
            .unwrap();

        let second = convert_asset_local_inner(&state, ASSET_ID, "glb", "obj")
            .await
            .unwrap();
        assert!(second.reused);
        assert_eq!(second.conversion_id, first.conversion_id);
        assert_eq!(state.database.list_conversions(ASSET_ID).unwrap().len(), 1);

        // Damage the stored output: it must be detected and rebuilt, and —
        // conversion being deterministic — rebuilt to the very same bytes.
        std::fs::write(&first.path, b"v 9 9 9\n").unwrap();
        let rebuilt = convert_asset_local_inner(&state, ASSET_ID, "glb", "obj")
            .await
            .unwrap();
        assert!(!rebuilt.reused);
        assert_eq!(rebuilt.output_sha256, first.output_sha256);
        assert_eq!(
            sha256_file(Path::new(&rebuilt.path)).unwrap(),
            first.output_sha256
        );
        assert_eq!(state.database.list_conversions(ASSET_ID).unwrap().len(), 2);
    }

    #[tokio::test]
    async fn a_changed_source_is_reconverted_rather_than_reused() {
        let (state, source) = state_with_glb(&triangle_glb());
        let first = convert_asset_local_inner(&state, ASSET_ID, "glb", "obj")
            .await
            .unwrap();

        // Replace the source with a different, still valid, model (as a
        // re-download does): the first vertex moves from x = 0 to x = 0.25.
        let mut changed = triangle_glb();
        let x = changed.len() - 44;
        changed[x..x + 4].copy_from_slice(&0.25f32.to_le_bytes());
        std::fs::write(&source, &changed).unwrap();

        let second = convert_asset_local_inner(&state, ASSET_ID, "glb", "obj")
            .await
            .unwrap();
        assert!(!second.reused);
        assert_ne!(second.conversion_id, first.conversion_id);
        assert_ne!(second.output_sha256, first.output_sha256);
        assert_eq!(
            sha256_file(Path::new(&second.path)).unwrap(),
            second.output_sha256
        );

        let ledger = state.database.list_conversions(ASSET_ID).unwrap();
        assert_eq!(ledger.len(), 2);
        let source_digest = sha256_file(&source).unwrap();
        assert!(ledger.iter().any(|row| row.id == second.conversion_id
            && row.input_sha256.as_deref() == Some(source_digest.as_str())));

        // The new source is now the recorded one, so it is reused again.
        let third = convert_asset_local_inner(&state, ASSET_ID, "glb", "obj")
            .await
            .unwrap();
        assert!(third.reused);
        assert_eq!(third.conversion_id, second.conversion_id);
    }

    #[tokio::test]
    async fn a_conversion_leaves_another_targets_temporary_file_alone() {
        let (state, _) = state_with_glb(&triangle_glb());
        // The temporary file of an STL conversion that is still in flight.
        let other = state
            .asset_dir(ASSET_ID)
            .join(format!("converted_model.stl{}", convert::TEMP_SUFFIX));
        std::fs::write(&other, b"in flight").unwrap();

        convert_asset_local_inner(&state, ASSET_ID, "glb", "obj")
            .await
            .unwrap();

        assert_eq!(std::fs::read(&other).unwrap(), b"in flight");
    }

    #[tokio::test]
    async fn a_corrupt_source_fails_cleanly_and_leaves_nothing_behind() {
        let mut truncated = triangle_glb();
        truncated.truncate(truncated.len() - 20);
        let (state, source) = state_with_glb(&truncated);

        let error = convert_asset_local_inner(&state, ASSET_ID, "glb", "stl")
            .await
            .unwrap_err();
        assert_eq!(code_of(&error), "CONVERSION_FAILED");
        assert!(
            !error.contains(&*state.data_dir.to_string_lossy()),
            "the envelope must not leak a path: {error}"
        );

        assert!(leftovers(&state).is_empty(), "no output and no temp file");
        assert_eq!(std::fs::read(&source).unwrap(), truncated);
        assert!(file_paths(&state).get("localConversion.stl").is_none());

        let ledger = state.database.list_conversions(ASSET_ID).unwrap();
        assert_eq!(ledger.len(), 1);
        assert_eq!(ledger[0].status, STATUS_FAILED);
        assert!(ledger[0]
            .error_code
            .as_deref()
            .is_some_and(|code| code.starts_with("CONVERT_")));

        // A failure frees the slot: a repaired source converts on retry.
        std::fs::write(&source, triangle_glb()).unwrap();
        assert!(convert_asset_local_inner(&state, ASSET_ID, "glb", "stl")
            .await
            .is_ok());
    }

    #[tokio::test]
    async fn rejects_invalid_requests_before_any_side_effect() {
        let (state, _) = state_with_glb(&triangle_glb());
        for (asset_id, source_key, target, expected) in [
            ("not-a-uuid", "glb", "stl", "INVALID_INPUT"),
            ("../../etc", "glb", "stl", "INVALID_INPUT"),
            (ASSET_ID, "glb", "fbx", "INVALID_INPUT"),
            (ASSET_ID, "glb", "exe", "INVALID_INPUT"),
            (ASSET_ID, "glb", "glb", "INVALID_INPUT"),
            (ASSET_ID, "fbx", "stl", "INVALID_INPUT"),
            (ASSET_ID, "obj", "stl", "INVALID_INPUT"),
            (ASSET_ID, "localConversion.obj", "stl", "INVALID_INPUT"),
            (
                "018f4f3e-7b1a-7c3d-9e2f-ffffffffffff",
                "glb",
                "stl",
                "INVALID_INPUT",
            ),
        ] {
            let error = convert_asset_local_inner(&state, asset_id, source_key, target)
                .await
                .unwrap_err();
            assert_eq!(
                code_of(&error),
                expected,
                "{asset_id} {source_key} -> {target}"
            );
        }
        assert!(state
            .database
            .list_conversions(ASSET_ID)
            .unwrap()
            .is_empty());
        assert!(leftovers(&state).is_empty());
    }

    #[tokio::test]
    async fn refuses_a_source_that_is_remote_or_outside_asset_storage() {
        let state = make_state();
        std::fs::create_dir_all(state.data_dir.join("assets")).unwrap();
        let outside = state.data_dir.join("outside.glb");
        std::fs::write(&outside, triangle_glb()).unwrap();
        state
            .database
            .insert_asset(&record(serde_json::json!({
                "glb": "https://assets.meshy.ai/model.glb",
                "obj": outside.to_string_lossy(),
            })))
            .unwrap();

        for source_key in ["glb", "obj"] {
            let error = convert_asset_local_inner(&state, ASSET_ID, source_key, "stl")
                .await
                .unwrap_err();
            assert_eq!(code_of(&error), "INVALID_PATH", "{source_key}");
        }
        assert!(state
            .database
            .list_conversions(ASSET_ID)
            .unwrap()
            .is_empty());
    }

    #[tokio::test]
    async fn a_running_conversion_blocks_a_second_one() {
        let (state, _) = state_with_glb(&triangle_glb());
        state
            .database
            .begin_conversion(&NewConversion {
                id: "in-flight",
                asset_id: ASSET_ID,
                source_key: "glb",
                source_format: "glb",
                target_format: "stl",
                output_key: "localConversion.stl",
            })
            .unwrap();

        let error = convert_asset_local_inner(&state, ASSET_ID, "glb", "stl")
            .await
            .unwrap_err();
        assert_eq!(code_of(&error), "CONVERSION_IN_PROGRESS");
        assert!(leftovers(&state).is_empty());
    }

    /// A destination that is not a regular file is refused, never followed or
    /// replaced — and the failure is recorded.
    #[tokio::test]
    async fn refuses_a_destination_that_is_not_a_regular_file() {
        let (state, _) = state_with_glb(&triangle_glb());
        std::fs::create_dir(state.asset_dir(ASSET_ID).join("converted_model.stl")).unwrap();

        let error = convert_asset_local_inner(&state, ASSET_ID, "glb", "stl")
            .await
            .unwrap_err();
        assert_eq!(code_of(&error), "INVALID_PATH");
        let ledger = state.database.list_conversions(ASSET_ID).unwrap();
        assert_eq!(ledger[0].status, STATUS_FAILED);
        assert_eq!(
            ledger[0].error_code.as_deref(),
            Some("CONVERT_DESTINATION_BLOCKED")
        );
    }

    #[tokio::test]
    async fn deleting_the_asset_removes_converted_files_and_ledger_rows() {
        let (state, source) = state_with_glb(&triangle_glb());
        let result = convert_asset_local_inner(&state, ASSET_ID, "glb", "stl")
            .await
            .unwrap();

        crate::commands::assets::delete_asset_inner(&state, ASSET_ID).unwrap();

        assert!(!Path::new(&result.path).exists());
        assert!(!source.exists());
        assert!(state
            .database
            .list_conversions(ASSET_ID)
            .unwrap()
            .is_empty());
    }

    #[tokio::test]
    async fn verify_reports_each_file_state_in_key_order() {
        let (state, source) = state_with_glb(&triangle_glb());
        let converted = convert_asset_local_inner(&state, ASSET_ID, "glb", "stl")
            .await
            .unwrap();

        // Add a remote entry, a missing file and a file with the wrong content.
        let asset_dir = state.asset_dir(ASSET_ID);
        let wrong = asset_dir.join("model.usdz");
        std::fs::write(&wrong, b"<html>expired</html>").unwrap();
        let mut paths = file_paths(&state);
        paths["fbx"] = serde_json::json!("https://assets.meshy.ai/model.fbx");
        paths["obj"] = serde_json::json!(asset_dir.join("gone.obj").to_string_lossy());
        paths["usdz"] = serde_json::json!(wrong.to_string_lossy());
        state
            .database
            .mark_downloaded(ASSET_ID, &paths, None, None)
            .unwrap();

        let checks = verify_asset_files_inner(&state, ASSET_ID).await.unwrap();
        let summary: Vec<(&str, &str, Option<&str>)> = checks
            .iter()
            .map(|check| (check.key.as_str(), check.status, check.reason))
            .collect();
        assert_eq!(
            summary,
            [
                ("fbx", "remote", None),
                ("glb", "match", None),
                ("localConversion.stl", "match", None),
                ("obj", "missing", None),
                ("usdz", "mismatch", Some("signature")),
            ]
        );

        // Tamper with the converted file: valid STL shape, different bytes.
        let mut tampered = std::fs::read(&converted.path).unwrap();
        tampered[100] ^= 0xFF;
        std::fs::write(&converted.path, &tampered).unwrap();
        // Truncate the original: the GLB header no longer matches the length.
        let original = std::fs::read(&source).unwrap();
        std::fs::write(&source, &original[..original.len() - 8]).unwrap();

        let checks = verify_asset_files_inner(&state, ASSET_ID).await.unwrap();
        let find = |key: &str| checks.iter().find(|check| check.key == key).unwrap();
        assert_eq!(find("localConversion.stl").status, "mismatch");
        assert_eq!(find("localConversion.stl").reason, Some("digest"));
        assert_eq!(find("glb").status, "mismatch");
        assert_eq!(find("glb").reason, Some("truncated"));
    }

    #[tokio::test]
    async fn verify_and_list_validate_the_asset_id() {
        let state = make_state();
        assert_eq!(
            code_of(&verify_asset_files_inner(&state, "nope").await.unwrap_err()),
            "INVALID_INPUT"
        );
        assert_eq!(
            code_of(&list_asset_conversions_inner(&state, "nope").unwrap_err()),
            "INVALID_INPUT"
        );
        assert!(list_asset_conversions_inner(&state, ASSET_ID)
            .unwrap()
            .is_empty());
    }

    #[test]
    fn local_conversion_keys_are_recognised_exactly() {
        assert_eq!(
            local_conversion_key(AssetFormat::Stl),
            "localConversion.stl"
        );
        assert!(is_local_conversion_key("localConversion.stl"));
        assert!(!is_local_conversion_key("localConversionX.stl"));
        assert!(!is_local_conversion_key("glb"));
        assert_eq!(
            formats::format_of_storage_key(&local_conversion_key(AssetFormat::Obj)),
            Some(AssetFormat::Obj)
        );
    }
}
