//! Local, geometry-only 3D mesh conversion between GLB, OBJ and STL.
//!
//! This module is pure Rust and knows nothing about Tauri, SQLite, `AppState`
//! or asset ids: it takes two paths, two formats and a set of limits, and
//! either writes one complete, verified output file or writes nothing.
//!
//! # Safety contract
//!
//! * **Never panics on any input.** Every byte of the source is untrusted:
//!   offsets and lengths use checked arithmetic, every slice access is
//!   bounds-checked, and nothing is allocated from a number a file declares
//!   about itself until that number has been validated against the real byte
//!   length and the [`ConvertLimits`].
//! * **Never touches the source.** It is opened read-only, read once, hashed,
//!   and re-hashed before commit; a change in between is `SourceChanged`.
//! * **Never leaves a partial output.** The output is written to a sibling
//!   temporary file (`<name>` + [`TEMP_SUFFIX`]), synced, re-read, re-parsed
//!   and compared against the source geometry, and only then linked into place
//!   without clobbering. Any failure removes the temporary file.
//! * **Deterministic.** Byte-identical input yields byte-identical output: no
//!   timestamps, no randomness, and no hash-map iteration order reaches the
//!   output (maps are used for look-ups only).
//!
//! # Documented baseline decisions
//!
//! * **No axis or unit conversion.** Coordinates are carried through verbatim;
//!   a Y-up GLB becomes a Y-up OBJ/STL. Callers that need Z-up output must
//!   transform separately.
//! * **Geometry only.** Materials, textures, skins, animations, cameras, morph
//!   targets and vertex colours are not carried; each is named in
//!   [`ConversionReport::dropped`] when the source had it.
//! * **UV origin.** glTF's V origin is top-left and OBJ's is bottom-left, so
//!   `v' = 1 - v` is applied in both directions between GLB and OBJ.
//! * **GLB scenes are baked.** Node transforms and instances of the default
//!   scene are flattened into one mesh; skinned meshes are taken in bind pose.

mod glb_read;
mod glb_write;
mod mesh;
mod obj;
mod pipeline;
mod stl;
#[cfg(test)]
mod tests;

pub use pipeline::{convert_file, sweep_stale_temporaries};

/// Suffix of the sibling temporary file a conversion writes before commit.
pub const TEMP_SUFFIX: &str = ".convert.tmp";

/// A mesh file format this engine can read and write.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MeshFormat {
    Glb,
    Obj,
    Stl,
}

impl MeshFormat {
    /// Stable lower-case key for the format: `"glb"`, `"obj"` or `"stl"`.
    pub fn key(self) -> &'static str {
        match self {
            Self::Glb => "glb",
            Self::Obj => "obj",
            Self::Stl => "stl",
        }
    }

    /// Parse an exact lower-case key. Anything else is `None`.
    pub fn from_key(key: &str) -> Option<Self> {
        match key {
            "glb" => Some(Self::Glb),
            "obj" => Some(Self::Obj),
            "stl" => Some(Self::Stl),
            _ => None,
        }
    }
}

/// Resource ceilings applied to one conversion.
#[derive(Debug, Clone)]
pub struct ConvertLimits {
    /// Largest source file accepted, in bytes.
    pub max_input_bytes: u64,
    /// Largest vertex count accepted after parsing.
    pub max_vertices: u64,
    /// Largest triangle count accepted after parsing.
    pub max_triangles: u64,
    /// Largest output file written, in bytes. GLB output is additionally
    /// bound by the 4 GiB container limit.
    pub max_output_bytes: u64,
}

impl Default for ConvertLimits {
    fn default() -> Self {
        Self {
            max_input_bytes: 512 * 1024 * 1024,
            max_vertices: 20_000_000,
            max_triangles: 20_000_000,
            max_output_bytes: 2 * 1024 * 1024 * 1024,
        }
    }
}

/// Why a conversion did not produce an output file.
///
/// The `&'static str` payloads are fixed reason keys chosen by this module;
/// they never contain paths or file contents.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConvertError {
    SameFormat,
    /// Missing, not a regular file, a symlink, or an IO error on read.
    SourceUnreadable,
    SourceTooLarge,
    /// The bytes are not the declared source format.
    SourceFormatMismatch,
    /// Structurally invalid source; the payload is a static reason key.
    SourceCorrupt(&'static str),
    /// A feature this baseline does not decode, e.g. `"draco"`.
    UnsupportedFeature(&'static str),
    /// A limit was exceeded, e.g. `"vertices"`, `"triangles"`, `"outputBytes"`.
    LimitExceeded(&'static str),
    /// No triangles after parsing.
    EmptyMesh,
    /// The source bytes changed while converting.
    SourceChanged,
    /// Destination parent missing, not a directory, or no file name.
    DestinationInvalid,
    /// The destination already exists; it is never overwritten.
    DestinationExists,
    WriteFailed,
    /// The written output did not read back as the same geometry.
    VerificationFailed(&'static str),
}

impl ConvertError {
    /// Stable machine-readable code, one per variant.
    pub fn code(&self) -> &'static str {
        match self {
            Self::SameFormat => "CONVERT_SAME_FORMAT",
            Self::SourceUnreadable => "CONVERT_SOURCE_UNREADABLE",
            Self::SourceTooLarge => "CONVERT_SOURCE_TOO_LARGE",
            Self::SourceFormatMismatch => "CONVERT_SOURCE_FORMAT_MISMATCH",
            Self::SourceCorrupt(_) => "CONVERT_SOURCE_CORRUPT",
            Self::UnsupportedFeature(_) => "CONVERT_UNSUPPORTED_FEATURE",
            Self::LimitExceeded(_) => "CONVERT_LIMIT_EXCEEDED",
            Self::EmptyMesh => "CONVERT_EMPTY_MESH",
            Self::SourceChanged => "CONVERT_SOURCE_CHANGED",
            Self::DestinationInvalid => "CONVERT_DESTINATION_INVALID",
            Self::DestinationExists => "CONVERT_DESTINATION_EXISTS",
            Self::WriteFailed => "CONVERT_WRITE_FAILED",
            Self::VerificationFailed(_) => "CONVERT_VERIFICATION_FAILED",
        }
    }

    /// User-safe sentence. Never includes paths or file bytes; the only
    /// interpolated text is one of this module's own static reason keys.
    pub fn message(&self) -> String {
        match self {
            Self::SameFormat => "The file is already in the requested format.".to_string(),
            Self::SourceUnreadable => "The source file could not be read.".to_string(),
            Self::SourceTooLarge => "The source file is too large to convert.".to_string(),
            Self::SourceFormatMismatch => {
                "The source file is not in the format it was declared as.".to_string()
            }
            Self::SourceCorrupt(reason) => {
                format!("The source file is damaged or malformed ({reason}).")
            }
            Self::UnsupportedFeature(feature) => {
                format!("The source file uses a feature that cannot be converted ({feature}).")
            }
            Self::LimitExceeded(limit) => {
                format!("The model exceeds a conversion limit ({limit}).")
            }
            Self::EmptyMesh => "The source file contains no triangles to convert.".to_string(),
            Self::SourceChanged => {
                "The source file changed while it was being converted.".to_string()
            }
            Self::DestinationInvalid => "The destination location is not valid.".to_string(),
            Self::DestinationExists => {
                "A file already exists at the destination; nothing was overwritten.".to_string()
            }
            Self::WriteFailed => "The converted file could not be written.".to_string(),
            Self::VerificationFailed(reason) => {
                format!("The converted file failed verification and was discarded ({reason}).")
            }
        }
    }
}

/// What a successful conversion read, wrote and could not carry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConversionReport {
    pub source_format: MeshFormat,
    pub target_format: MeshFormat,
    /// Vertices in the written output, as this module's own reader for the
    /// target format counts them (for STL: distinct welded positions).
    pub vertices: u64,
    pub triangles: u64,
    pub input_bytes: u64,
    pub output_bytes: u64,
    /// Lower-case hex SHA-256 of the source bytes that were parsed.
    pub input_sha256: String,
    /// Lower-case hex SHA-256 of the committed output file.
    pub output_sha256: String,
    /// Stable, sorted, de-duplicated keys for what the conversion could not
    /// carry: `"animations"`, `"cameras"`, `"materials"`, `"morphTargets"`,
    /// `"nonTriangleGeometry"`, `"normals"`, `"skins"`, `"textures"`, `"uvs"`,
    /// `"vertexColors"`.
    pub dropped: Vec<&'static str>,
}

/// Read a little-endian `u32` at `at`, or `None` if it is out of bounds.
fn read_u32(bytes: &[u8], at: usize) -> Option<u32> {
    let end = at.checked_add(4)?;
    let raw: [u8; 4] = bytes.get(at..end)?.try_into().ok()?;
    Some(u32::from_le_bytes(raw))
}

/// Read a little-endian `f32` at `at`, or `None` if it is out of bounds.
fn read_f32(bytes: &[u8], at: usize) -> Option<f32> {
    read_u32(bytes, at).map(f32::from_bits)
}
