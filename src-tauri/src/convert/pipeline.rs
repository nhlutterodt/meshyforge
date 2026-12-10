//! The safety pipeline around the format readers and writers: validate the
//! destination, read and hash the source once, parse, validate, write to a
//! sibling temporary file, verify what was written, re-check the source, and
//! only then commit without clobbering.

use super::mesh::{Bounds, Mesh, Parsed};
use super::{
    glb_read, glb_write, obj, stl, ConversionReport, ConvertError, ConvertLimits, MeshFormat,
    TEMP_SUFFIX,
};
use sha2::{Digest, Sha256};
use std::ffi::OsString;
use std::fs::{self, File, OpenOptions};
use std::io::{self, BufWriter, ErrorKind, Read, Write};
use std::path::{Path, PathBuf};

const HASH_BUFFER_LEN: usize = 64 * 1024;

/// Points between pipeline steps, observable by tests so that races (a source
/// edited mid-conversion, a destination appearing before commit) can be
/// reproduced deterministically. Production passes a no-op observer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Stage {
    /// The temporary file is written and synced; verification is next.
    TempWritten,
    /// The output verified; the source re-check is next.
    OutputVerified,
    /// The source re-checked; the commit is next.
    SourceRechecked,
}

/// Removes the temporary file on every exit path unless disarmed.
struct TempGuard {
    path: PathBuf,
    armed: bool,
}

impl Drop for TempGuard {
    fn drop(&mut self) {
        if self.armed {
            let _ = fs::remove_file(&self.path);
        }
    }
}

/// Counts bytes and refuses to pass `limit`, recording that it did so.
struct LimitedWriter<W: Write> {
    inner: W,
    written: u64,
    limit: u64,
    exceeded: bool,
}

impl<W: Write> Write for LimitedWriter<W> {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        let within = self
            .written
            .checked_add(buf.len() as u64)
            .is_some_and(|total| total <= self.limit);
        if !within {
            self.exceeded = true;
            return Err(io::Error::other("output limit exceeded"));
        }
        let count = self.inner.write(buf)?;
        self.written = self.written.saturating_add(count as u64);
        Ok(count)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.inner.flush()
    }
}

/// A file read once into memory, with the handle it came from.
struct Loaded {
    file: File,
    bytes: Vec<u8>,
    sha256: String,
}

enum LoadError {
    Unreadable,
    TooLarge,
    Empty,
}

/// Read a regular, non-symlink file of at most `max_bytes` into memory and
/// hash exactly the bytes read.
fn load(path: &Path, max_bytes: u64) -> Result<Loaded, LoadError> {
    let metadata = fs::symlink_metadata(path).map_err(|_| LoadError::Unreadable)?;
    if !metadata.file_type().is_file() {
        return Err(LoadError::Unreadable);
    }
    if metadata.len() > max_bytes {
        return Err(LoadError::TooLarge);
    }
    // Read-only: the source is never opened for writing.
    let mut file = File::open(path).map_err(|_| LoadError::Unreadable)?;
    if !file.metadata().is_ok_and(|opened| opened.is_file()) {
        return Err(LoadError::Unreadable);
    }
    // Bounded by the limit, not by the size the filesystem reported.
    let mut bytes = Vec::new();
    (&mut file)
        .take(max_bytes.saturating_add(1))
        .read_to_end(&mut bytes)
        .map_err(|_| LoadError::Unreadable)?;
    if bytes.len() as u64 > max_bytes {
        return Err(LoadError::TooLarge);
    }
    if bytes.is_empty() {
        return Err(LoadError::Empty);
    }
    let sha256 = hex::encode(Sha256::digest(&bytes));
    Ok(Loaded {
        file,
        bytes,
        sha256,
    })
}

/// Hash a regular file by streaming it. `None` if it cannot be read.
fn hash_file(path: &Path) -> Option<(String, u64)> {
    if !fs::symlink_metadata(path).ok()?.file_type().is_file() {
        return None;
    }
    let mut file = File::open(path).ok()?;
    let mut hasher = Sha256::new();
    let mut buffer = vec![0u8; HASH_BUFFER_LEN];
    let mut total: u64 = 0;
    loop {
        let read = file.read(&mut buffer).ok()?;
        if read == 0 {
            break;
        }
        hasher.update(buffer.get(..read)?);
        total = total.checked_add(read as u64)?;
    }
    Some((hex::encode(hasher.finalize()), total))
}

/// Confirm the bytes are the declared format before any parser sees them.
fn sniff(bytes: &[u8], format: MeshFormat) -> bool {
    match format {
        MeshFormat::Glb => bytes.starts_with(b"glTF"),
        MeshFormat::Obj => obj::sniff(bytes),
        MeshFormat::Stl => stl::sniff(bytes),
    }
}

fn parse(
    loaded: &mut Loaded,
    format: MeshFormat,
    limits: &ConvertLimits,
) -> Result<Parsed, ConvertError> {
    match format {
        MeshFormat::Glb => glb_read::parse(&mut loaded.file, &loaded.bytes, limits),
        MeshFormat::Obj => obj::parse(&loaded.bytes, limits),
        MeshFormat::Stl => stl::parse(&loaded.bytes, limits),
    }
}

fn serialize(
    mesh: &Mesh,
    format: MeshFormat,
    max_output_bytes: u64,
    out: &mut impl Write,
) -> Result<(), ConvertError> {
    match format {
        MeshFormat::Glb => glb_write::write(mesh, max_output_bytes, out),
        MeshFormat::Obj => obj::write(mesh, out),
        MeshFormat::Stl => stl::write(mesh, max_output_bytes, out),
    }
}

/// True when both paths exist and name the same file.
fn same_file(a: &Path, b: &Path) -> bool {
    match (fs::canonicalize(a), fs::canonicalize(b)) {
        (Ok(a), Ok(b)) => a == b,
        _ => false,
    }
}

/// Re-read the written file with this module's own reader and require the
/// geometry that went in. Returns the output hash and vertex count.
///
/// Positions are written and re-read as exact `f32` bit patterns (binary) or
/// shortest round-trip decimals (OBJ), so the bounding box must match exactly;
/// no epsilon is needed or allowed.
fn verify(
    temp_path: &Path,
    format: MeshFormat,
    written: u64,
    expected_triangles: usize,
    expected_bounds: Bounds,
) -> Result<(String, u64), ConvertError> {
    let mut loaded = load(temp_path, written).map_err(|error| match error {
        LoadError::TooLarge => ConvertError::VerificationFailed("outputLength"),
        LoadError::Unreadable | LoadError::Empty => {
            ConvertError::VerificationFailed("outputUnreadable")
        }
    })?;
    if loaded.bytes.len() as u64 != written {
        return Err(ConvertError::VerificationFailed("outputLength"));
    }
    // The limits were enforced on the way in; the read-back is bounded by the
    // bytes this process just wrote.
    let unlimited = ConvertLimits {
        max_input_bytes: u64::MAX,
        max_vertices: u64::MAX,
        max_triangles: u64::MAX,
        max_output_bytes: u64::MAX,
    };
    let Parsed { mut mesh, .. } = parse(&mut loaded, format, &unlimited)
        .map_err(|_| ConvertError::VerificationFailed("outputUnparseable"))?;
    mesh.validate(&unlimited)
        .map_err(|_| ConvertError::VerificationFailed("outputInvalid"))?;
    mesh.compact();
    if mesh.triangles.len() != expected_triangles {
        return Err(ConvertError::VerificationFailed("triangleCount"));
    }
    if mesh.bounds() != Some(expected_bounds) {
        return Err(ConvertError::VerificationFailed("boundingBox"));
    }
    Ok((loaded.sha256, mesh.positions.len() as u64))
}

/// Convert `source` (declared as `source_format`) into a new file at
/// `destination` in `target_format`.
///
/// Blocking: call it from `spawn_blocking`. On success the destination holds a
/// complete, verified file; on any error the destination does not exist, no
/// temporary file is left behind, and the source is untouched.
pub fn convert_file(
    source: &Path,
    source_format: MeshFormat,
    destination: &Path,
    target_format: MeshFormat,
    limits: &ConvertLimits,
) -> Result<ConversionReport, ConvertError> {
    convert_observed(
        source,
        source_format,
        destination,
        target_format,
        limits,
        &mut |_, _| {},
    )
}

/// [`convert_file`] with an observer called between steps (see [`Stage`]).
pub(super) fn convert_observed(
    source: &Path,
    source_format: MeshFormat,
    destination: &Path,
    target_format: MeshFormat,
    limits: &ConvertLimits,
    observer: &mut dyn FnMut(Stage, &Path),
) -> Result<ConversionReport, ConvertError> {
    // Step 1: formats and destination.
    if source_format == target_format {
        return Err(ConvertError::SameFormat);
    }
    let file_name = destination
        .file_name()
        .ok_or(ConvertError::DestinationInvalid)?;
    let parent = match destination.parent() {
        Some(parent) if parent.as_os_str().is_empty() => Path::new("."),
        Some(parent) => parent,
        None => return Err(ConvertError::DestinationInvalid),
    };
    if !fs::metadata(parent).is_ok_and(|metadata| metadata.is_dir()) {
        return Err(ConvertError::DestinationInvalid);
    }
    match fs::symlink_metadata(destination) {
        Ok(_) => return Err(ConvertError::DestinationExists),
        Err(error) if error.kind() == ErrorKind::NotFound => {}
        Err(_) => return Err(ConvertError::DestinationInvalid),
    }

    // Steps 2-3: read the source once, hash it, confirm the declared format.
    let mut loaded = load(source, limits.max_input_bytes).map_err(|error| match error {
        LoadError::Unreadable => ConvertError::SourceUnreadable,
        LoadError::TooLarge => ConvertError::SourceTooLarge,
        LoadError::Empty => ConvertError::SourceCorrupt("emptyFile"),
    })?;
    if !sniff(&loaded.bytes, source_format) {
        return Err(ConvertError::SourceFormatMismatch);
    }

    // Steps 4-5: parse into the mesh IR and validate it.
    let Parsed {
        mut mesh,
        mut dropped,
    } = parse(&mut loaded, source_format, limits)?;
    mesh.validate(limits)?;
    mesh.compact();
    let input_bytes = loaded.bytes.len() as u64;
    let input_sha256 = loaded.sha256;
    // Release the source bytes and handle before writing.
    drop(loaded.bytes);
    drop(loaded.file);

    if target_format == MeshFormat::Stl {
        if mesh.normals.take().is_some() {
            dropped.insert("normals");
        }
        if mesh.uvs.take().is_some() {
            dropped.insert("uvs");
        }
    }
    let expected_bounds = mesh.bounds().ok_or(ConvertError::EmptyMesh)?;
    let expected_triangles = mesh.triangles.len();

    // Step 6: write to a sibling temporary file.
    let mut temp_name = OsString::from(file_name);
    temp_name.push(TEMP_SUFFIX);
    let temp_path = parent.join(temp_name);
    // The temporary path is about to be cleared; it must never be the source.
    if same_file(&temp_path, source) {
        return Err(ConvertError::DestinationInvalid);
    }
    match fs::symlink_metadata(&temp_path) {
        Ok(_) => fs::remove_file(&temp_path).map_err(|_| ConvertError::WriteFailed)?,
        Err(error) if error.kind() == ErrorKind::NotFound => {}
        Err(_) => return Err(ConvertError::WriteFailed),
    }
    let temp_file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&temp_path)
        .map_err(|_| ConvertError::WriteFailed)?;
    // Declared before the writer so the handle closes before the guard runs.
    let mut guard = TempGuard {
        path: temp_path,
        armed: true,
    };
    let output_bytes = {
        let mut writer = LimitedWriter {
            inner: BufWriter::new(temp_file),
            written: 0,
            limit: limits.max_output_bytes,
            exceeded: false,
        };
        let result = serialize(&mesh, target_format, limits.max_output_bytes, &mut writer)
            .and_then(|()| writer.flush().map_err(|_| ConvertError::WriteFailed));
        if writer.exceeded {
            return Err(ConvertError::LimitExceeded("outputBytes"));
        }
        result?;
        let written = writer.written;
        let file = writer
            .inner
            .into_inner()
            .map_err(|_| ConvertError::WriteFailed)?;
        file.sync_all().map_err(|_| ConvertError::WriteFailed)?;
        written
    };
    drop(mesh);
    observer(Stage::TempWritten, &guard.path);

    // Step 7: verify what is actually on disk.
    let (output_sha256, vertices) = verify(
        &guard.path,
        target_format,
        output_bytes,
        expected_triangles,
        expected_bounds,
    )?;
    observer(Stage::OutputVerified, &guard.path);

    // Step 8: the source must still be the bytes that were converted.
    match hash_file(source) {
        Some((sha256, length)) if sha256 == input_sha256 && length == input_bytes => {}
        _ => return Err(ConvertError::SourceChanged),
    }
    observer(Stage::SourceRechecked, &guard.path);

    // Step 9: commit without clobbering. A hard link is atomic and fails if
    // the destination exists; the guard then removes the temporary name.
    match fs::hard_link(&guard.path, destination) {
        Ok(()) => {}
        Err(error) if error.kind() == ErrorKind::AlreadyExists => {
            return Err(ConvertError::DestinationExists);
        }
        Err(_) => {
            // Hard links unsupported here: re-check, then rename.
            match fs::symlink_metadata(destination) {
                Ok(_) => return Err(ConvertError::DestinationExists),
                Err(error) if error.kind() == ErrorKind::NotFound => {}
                Err(_) => return Err(ConvertError::WriteFailed),
            }
            fs::rename(&guard.path, destination).map_err(|_| ConvertError::WriteFailed)?;
            guard.armed = false;
        }
    }
    drop(guard);

    Ok(ConversionReport {
        source_format,
        target_format,
        vertices,
        triangles: expected_triangles as u64,
        input_bytes,
        output_bytes,
        input_sha256,
        output_sha256,
        dropped: dropped.into_iter().collect(),
    })
}

/// Remove leftover regular files whose name ends with [`TEMP_SUFFIX`] directly
/// inside `dir` (non-recursive, never follows symlinks). Returns how many were
/// removed. Never errors.
pub fn sweep_stale_temporaries(dir: &Path) -> usize {
    let Ok(entries) = fs::read_dir(dir) else {
        return 0;
    };
    let mut removed = 0;
    for entry in entries.flatten() {
        let name = entry.file_name();
        if !name.as_encoded_bytes().ends_with(TEMP_SUFFIX.as_bytes()) {
            continue;
        }
        let path = entry.path();
        // `symlink_metadata` describes the entry itself, so a symlink (or a
        // directory) with a matching name is left alone.
        let is_regular_file =
            fs::symlink_metadata(&path).is_ok_and(|metadata| metadata.file_type().is_file());
        if is_regular_file && fs::remove_file(&path).is_ok() {
            removed += 1;
        }
    }
    removed
}
