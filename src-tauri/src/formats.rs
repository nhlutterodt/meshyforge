//! Format registry — the single source of truth for every file format
//! MeshyForge stores, previews, exports or converts (`ADR-0025`).
//!
//! Before this module the format vocabulary lived in four unrelated string
//! matches (`model_filename`, `artifact_format_supported`,
//! `validated_image_mime`, and the frontend's `ExportFormat` union), none of
//! which could answer "is this file actually what its name claims?". The
//! registry answers three questions in one place:
//!
//! 1. **Identity** — key, label, kind, extensions, MIME type.
//! 2. **Capability** — can it be a local conversion source/target, and is it a
//!    remote (provider) conversion target.
//! 3. **Integrity** — does a file's content agree with its declared format.
//!
//! The integrity check is deliberately asymmetric. [`Verdict::Mismatch`] is
//! returned only when the bytes *positively contradict* the declared format (a
//! wrong magic number on a format whose magic is mandatory, a truncated GLB, an
//! HTML error page saved as a model). Anything merely unrecognised is
//! [`Verdict::Unverifiable`], never a failure: rejecting a file the user paid
//! credits for because this build did not recognise a legal variant is the
//! worse error.

use crate::convert::MeshFormat;
use serde::Serialize;
use std::fs::File;
use std::io::Read;
use std::path::Path;

/// How many leading bytes a signature check may inspect. Every signature in
/// this file fits; binary STL needs 84 bytes for its triangle count.
pub const SNIFF_LEN: usize = 512;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum FormatKind {
    Image,
    Model,
    Motion,
    Material,
}

/// Every format the application recognises. Closed on purpose: a provider
/// string never becomes a format without an entry here.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AssetFormat {
    Png,
    Jpeg,
    Webp,
    Glb,
    Fbx,
    Obj,
    Mtl,
    Usdz,
    Stl,
    ThreeMf,
    Blend,
    Bvh,
}

/// Outcome of comparing a file's content with its declared format.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    /// The content carries the declared format's signature.
    Match,
    /// The format has no mandatory signature, or the content is a variant this
    /// build cannot confirm. Not a failure.
    Unverifiable,
    /// The content positively contradicts the declared format. The reason is a
    /// stable key, never file content.
    Mismatch(&'static str),
}

impl Verdict {
    pub fn is_mismatch(self) -> bool {
        matches!(self, Self::Mismatch(_))
    }

    /// Stable wire value for IPC (`"match" | "unverifiable" | "mismatch"`).
    pub fn wire(self) -> &'static str {
        match self {
            Self::Match => "match",
            Self::Unverifiable => "unverifiable",
            Self::Mismatch(_) => "mismatch",
        }
    }
}

impl AssetFormat {
    pub const ALL: [AssetFormat; 12] = [
        Self::Png,
        Self::Jpeg,
        Self::Webp,
        Self::Glb,
        Self::Fbx,
        Self::Obj,
        Self::Mtl,
        Self::Usdz,
        Self::Stl,
        Self::ThreeMf,
        Self::Blend,
        Self::Bvh,
    ];

    /// The storage / wire key. For model formats this is exactly the key the
    /// provider uses in `model_urls` and the one stored in `file_paths`.
    pub fn key(self) -> &'static str {
        match self {
            Self::Png => "png",
            Self::Jpeg => "jpeg",
            Self::Webp => "webp",
            Self::Glb => "glb",
            Self::Fbx => "fbx",
            Self::Obj => "obj",
            Self::Mtl => "mtl",
            Self::Usdz => "usdz",
            Self::Stl => "stl",
            Self::ThreeMf => "3mf",
            Self::Blend => "blend",
            Self::Bvh => "bvh",
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|format| format.key() == key)
    }

    /// Resolve a file extension (no dot, any case). `jpg` and `jpeg` are the
    /// same format.
    pub fn from_extension(extension: &str) -> Option<Self> {
        let lowered = extension.to_ascii_lowercase();
        Self::ALL
            .into_iter()
            .find(|format| format.extensions().contains(&lowered.as_str()))
    }

    pub fn from_path(path: &Path) -> Option<Self> {
        path.extension()
            .and_then(|extension| extension.to_str())
            .and_then(Self::from_extension)
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Png => "PNG",
            Self::Jpeg => "JPEG",
            Self::Webp => "WebP",
            Self::Glb => "GLB",
            Self::Fbx => "FBX",
            Self::Obj => "OBJ",
            Self::Mtl => "MTL",
            Self::Usdz => "USDZ",
            Self::Stl => "STL",
            Self::ThreeMf => "3MF",
            Self::Blend => "Blender",
            Self::Bvh => "BVH",
        }
    }

    pub fn kind(self) -> FormatKind {
        match self {
            Self::Png | Self::Jpeg | Self::Webp => FormatKind::Image,
            Self::Glb
            | Self::Fbx
            | Self::Obj
            | Self::Usdz
            | Self::Stl
            | Self::ThreeMf
            | Self::Blend => FormatKind::Model,
            Self::Mtl => FormatKind::Material,
            Self::Bvh => FormatKind::Motion,
        }
    }

    /// Lower-case extensions, canonical one first.
    pub fn extensions(self) -> &'static [&'static str] {
        match self {
            Self::Png => &["png"],
            Self::Jpeg => &["jpg", "jpeg"],
            Self::Webp => &["webp"],
            Self::Glb => &["glb"],
            Self::Fbx => &["fbx"],
            Self::Obj => &["obj"],
            Self::Mtl => &["mtl"],
            Self::Usdz => &["usdz"],
            Self::Stl => &["stl"],
            Self::ThreeMf => &["3mf"],
            Self::Blend => &["blend"],
            Self::Bvh => &["bvh"],
        }
    }

    pub fn mime(self) -> &'static str {
        match self {
            Self::Png => "image/png",
            Self::Jpeg => "image/jpeg",
            Self::Webp => "image/webp",
            Self::Glb => "model/gltf-binary",
            Self::Fbx => "application/octet-stream",
            Self::Obj => "model/obj",
            Self::Mtl => "model/mtl",
            Self::Usdz => "model/vnd.usdz+zip",
            Self::Stl => "model/stl",
            Self::ThreeMf => "model/3mf",
            Self::Blend => "application/x-blender",
            Self::Bvh => "application/octet-stream",
        }
    }

    /// The local conversion engine's view of this format, when it has one.
    /// This is the ONLY bridge between the registry and `crate::convert`, so
    /// "which formats convert locally" cannot drift from what the engine reads
    /// and writes.
    pub fn mesh_format(self) -> Option<MeshFormat> {
        match self {
            Self::Glb => Some(MeshFormat::Glb),
            Self::Obj => Some(MeshFormat::Obj),
            Self::Stl => Some(MeshFormat::Stl),
            _ => None,
        }
    }

    /// Formats the provider's remote Convert task can produce (the frontend's
    /// `ExportFormat`). These cost credits; local conversion never does.
    pub fn remote_convert_target(self) -> bool {
        matches!(
            self,
            Self::Glb | Self::Fbx | Self::Obj | Self::Stl | Self::Usdz | Self::ThreeMf
        )
    }

    /// Compare leading bytes (up to [`SNIFF_LEN`]) and the true file length
    /// with this format. See the module docs for the asymmetry.
    pub fn verify_bytes(self, head: &[u8], file_len: u64) -> Verdict {
        if file_len == 0 || head.is_empty() {
            return Verdict::Mismatch("empty");
        }
        match self {
            Self::Png => magic_or_mismatch(is_png(head)),
            Self::Jpeg => magic_or_mismatch(is_jpeg(head)),
            Self::Webp => magic_or_mismatch(is_webp(head)),
            Self::Glb => verify_glb(head, file_len),
            // Both are ZIP containers by specification.
            Self::Usdz | Self::ThreeMf => magic_or_mismatch(is_zip(head)),
            // Native, gzip-compressed and zstd-compressed .blend files.
            Self::Blend => {
                magic_or_mismatch(head.starts_with(b"BLENDER") || is_gzip(head) || is_zstd(head))
            }
            Self::Fbx => {
                if head.starts_with(b"Kaydara FBX Binary") || head.starts_with(b"; FBX") {
                    Verdict::Match
                } else {
                    contradiction_or_unverifiable(head, self)
                }
            }
            Self::Stl => {
                if is_binary_stl(head, file_len) || starts_with_token(head, b"solid") {
                    Verdict::Match
                } else {
                    contradiction_or_unverifiable(head, self)
                }
            }
            Self::Bvh => {
                if starts_with_token(head, b"HIERARCHY") {
                    Verdict::Match
                } else {
                    text_contradiction_or_unverifiable(head, self)
                }
            }
            Self::Obj | Self::Mtl => text_contradiction_or_unverifiable(head, self),
        }
    }
}

fn magic_or_mismatch(matches: bool) -> Verdict {
    if matches {
        Verdict::Match
    } else {
        Verdict::Mismatch("signature")
    }
}

fn is_png(head: &[u8]) -> bool {
    head.starts_with(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A])
}

fn is_jpeg(head: &[u8]) -> bool {
    head.starts_with(&[0xFF, 0xD8, 0xFF])
}

fn is_webp(head: &[u8]) -> bool {
    head.len() >= 12 && head.starts_with(b"RIFF") && head.get(8..12) == Some(b"WEBP".as_slice())
}

fn is_zip(head: &[u8]) -> bool {
    head.starts_with(b"PK\x03\x04")
}

fn is_gzip(head: &[u8]) -> bool {
    head.starts_with(&[0x1F, 0x8B])
}

fn is_zstd(head: &[u8]) -> bool {
    head.starts_with(&[0x28, 0xB5, 0x2F, 0xFD])
}

fn le_u32(bytes: &[u8], at: usize) -> Option<u32> {
    let slice = bytes.get(at..at.checked_add(4)?)?;
    Some(u32::from_le_bytes([slice[0], slice[1], slice[2], slice[3]]))
}

/// A GLB header declares the container's total length, so a truncated or
/// padded download is detectable without parsing a single chunk.
fn verify_glb(head: &[u8], file_len: u64) -> Verdict {
    if !head.starts_with(b"glTF") {
        return Verdict::Mismatch("signature");
    }
    let (Some(version), Some(declared)) = (le_u32(head, 4), le_u32(head, 8)) else {
        return Verdict::Mismatch("truncated");
    };
    if version != crate::glb::GLB_VERSION {
        return Verdict::Mismatch("version");
    }
    if u64::from(declared) != file_len {
        return Verdict::Mismatch("truncated");
    }
    Verdict::Match
}

/// Binary STL: 80-byte header, u32 triangle count, 50 bytes per triangle —
/// the length is fully determined by the count.
fn is_binary_stl(head: &[u8], file_len: u64) -> bool {
    le_u32(head, 80)
        .and_then(|count| u64::from(count).checked_mul(50))
        .and_then(|body| body.checked_add(84))
        .is_some_and(|expected| expected == file_len)
}

fn starts_with_token(head: &[u8], token: &[u8]) -> bool {
    let start = head
        .iter()
        .position(|byte| !byte.is_ascii_whitespace())
        .unwrap_or(head.len());
    head.get(start..)
        .is_some_and(|rest| rest.starts_with(token))
}

/// A markup or JSON document where a model was expected: the shape of an
/// error page that arrived with a success status.
fn looks_like_document(head: &[u8]) -> bool {
    starts_with_token(head, b"<") || starts_with_token(head, b"{")
}

/// The signature of some OTHER format whose magic number is unambiguous.
fn foreign_signature(head: &[u8], declared: AssetFormat) -> bool {
    let candidates: [(AssetFormat, bool); 6] = [
        (AssetFormat::Png, is_png(head)),
        (AssetFormat::Jpeg, is_jpeg(head)),
        (AssetFormat::Webp, is_webp(head)),
        (AssetFormat::Glb, head.starts_with(b"glTF")),
        (AssetFormat::Usdz, is_zip(head)),
        (AssetFormat::Blend, head.starts_with(b"BLENDER")),
    ];
    candidates
        .iter()
        .any(|(format, hit)| *hit && *format != declared)
}

fn contradiction_or_unverifiable(head: &[u8], declared: AssetFormat) -> Verdict {
    if looks_like_document(head) {
        Verdict::Mismatch("document")
    } else if foreign_signature(head, declared) {
        Verdict::Mismatch("foreignSignature")
    } else {
        Verdict::Unverifiable
    }
}

/// Text formats have no magic number; NUL bytes are the one thing they can
/// never contain.
fn text_contradiction_or_unverifiable(head: &[u8], declared: AssetFormat) -> Verdict {
    if head.contains(&0) {
        return Verdict::Mismatch("binaryContent");
    }
    contradiction_or_unverifiable(head, declared)
}

/// Identify an image from its content alone. Used where the file name is not
/// trustworthy (a provider thumbnail is always saved as `thumbnail.png`).
pub fn sniff_image(head: &[u8]) -> Option<AssetFormat> {
    if is_png(head) {
        Some(AssetFormat::Png)
    } else if is_jpeg(head) {
        Some(AssetFormat::Jpeg)
    } else if is_webp(head) {
        Some(AssetFormat::Webp)
    } else {
        None
    }
}

/// Verdict for an auxiliary image (thumbnail, texture) whose stored extension
/// is fixed regardless of what the provider served. Only an empty file, an
/// error document or a non-image container is a contradiction.
pub fn verify_auxiliary_image(head: &[u8], file_len: u64) -> Verdict {
    if file_len == 0 || head.is_empty() {
        return Verdict::Mismatch("empty");
    }
    if sniff_image(head).is_some() {
        return Verdict::Match;
    }
    if looks_like_document(head) {
        return Verdict::Mismatch("document");
    }
    if head.starts_with(b"glTF") || is_zip(head) || head.starts_with(b"BLENDER") {
        return Verdict::Mismatch("foreignSignature");
    }
    Verdict::Unverifiable
}

/// Read the leading bytes and true length of a file.
pub fn read_head(path: &Path) -> std::io::Result<(Vec<u8>, u64)> {
    let mut file = File::open(path)?;
    let file_len = file.metadata()?.len();
    let mut head = Vec::with_capacity(SNIFF_LEN);
    file.by_ref()
        .take(SNIFF_LEN as u64)
        .read_to_end(&mut head)?;
    Ok((head, file_len))
}

/// Verify a file on disk against a declared format.
pub fn verify_file(path: &Path, format: AssetFormat) -> std::io::Result<Verdict> {
    let (head, file_len) = read_head(path)?;
    Ok(format.verify_bytes(&head, file_len))
}

/// The format a `file_paths` storage key declares. Primary artifacts use the
/// bare format key (`glb`); every other role uses `<role>[-<label>].<format>`
/// (`armature.fbx`, `localConversion.stl`), so the format is the text after
/// the last dot.
pub fn format_of_storage_key(key: &str) -> Option<AssetFormat> {
    let format_key = key.rsplit_once('.').map_or(key, |(_, format)| format);
    AssetFormat::from_key(format_key)
}

/// One registry entry as it crosses IPC (`get_format_catalog`).
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct FormatInfo {
    pub key: &'static str,
    pub label: &'static str,
    pub kind: FormatKind,
    pub extensions: Vec<&'static str>,
    pub mime: &'static str,
    /// The local engine can read this format (free, offline).
    pub local_convert_source: bool,
    /// The local engine can write this format (free, offline).
    pub local_convert_target: bool,
    /// The provider's Convert task can produce this format (costs credits).
    pub remote_convert_target: bool,
}

/// The whole registry, in declaration order (stable across runs).
pub fn catalog() -> Vec<FormatInfo> {
    AssetFormat::ALL
        .into_iter()
        .map(|format| {
            let local = format.mesh_format().is_some();
            FormatInfo {
                key: format.key(),
                label: format.label(),
                kind: format.kind(),
                extensions: format.extensions().to_vec(),
                mime: format.mime(),
                local_convert_source: local,
                local_convert_target: local,
                remote_convert_target: format.remote_convert_target(),
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn glb_header(declared: u32) -> Vec<u8> {
        let mut bytes = b"glTF".to_vec();
        bytes.extend_from_slice(&2u32.to_le_bytes());
        bytes.extend_from_slice(&declared.to_le_bytes());
        bytes
    }

    #[test]
    fn keys_are_unique_and_round_trip() {
        let mut seen = std::collections::BTreeSet::new();
        for format in AssetFormat::ALL {
            assert!(seen.insert(format.key()), "duplicate key {}", format.key());
            assert_eq!(AssetFormat::from_key(format.key()), Some(format));
            for extension in format.extensions() {
                assert_eq!(AssetFormat::from_extension(extension), Some(format));
                assert_eq!(
                    AssetFormat::from_extension(&extension.to_ascii_uppercase()),
                    Some(format)
                );
            }
        }
        assert_eq!(AssetFormat::from_key("gif"), None);
        assert_eq!(AssetFormat::from_key("GLB"), None, "keys are exact");
    }

    #[test]
    fn extensions_never_collide_across_formats() {
        let mut seen = std::collections::BTreeSet::new();
        for format in AssetFormat::ALL {
            for extension in format.extensions() {
                assert!(
                    seen.insert(*extension),
                    "extension {extension} is ambiguous"
                );
            }
        }
    }

    /// The registry must cover every format the download path can store, or a
    /// stored file would have no integrity rule.
    #[test]
    fn covers_every_format_the_artifact_mapping_accepts() {
        use crate::commands::validation::artifact_storage_key;
        use crate::provider::types::ArtifactRole;
        for key in [
            "glb", "fbx", "obj", "mtl", "usdz", "stl", "3mf", "blend", "bvh",
        ] {
            assert!(
                artifact_storage_key(ArtifactRole::Primary, key, None).is_ok(),
                "{key} left the artifact mapping"
            );
            assert!(AssetFormat::from_key(key).is_some(), "{key} not registered");
        }
    }

    #[test]
    fn remote_convert_targets_match_the_frontend_export_format_union() {
        let targets: Vec<&str> = AssetFormat::ALL
            .into_iter()
            .filter(|format| format.remote_convert_target())
            .map(AssetFormat::key)
            .collect();
        assert_eq!(targets, ["glb", "fbx", "obj", "usdz", "stl", "3mf"]);
    }

    #[test]
    fn local_conversion_capability_follows_the_engine() {
        let local: Vec<&str> = catalog()
            .into_iter()
            .filter(|info| info.local_convert_source && info.local_convert_target)
            .map(|info| info.key)
            .collect();
        assert_eq!(local, ["glb", "obj", "stl"]);
        for format in AssetFormat::ALL {
            if let Some(mesh) = format.mesh_format() {
                assert_eq!(mesh.key(), format.key());
            }
        }
    }

    #[test]
    fn image_signatures_match_and_mismatch() {
        let png = b"\x89PNG\r\n\x1a\nrest";
        let jpeg = b"\xff\xd8\xffrest";
        let webp = b"RIFF\x04\x00\x00\x00WEBPrest";
        assert_eq!(AssetFormat::Png.verify_bytes(png, 12), Verdict::Match);
        assert_eq!(AssetFormat::Jpeg.verify_bytes(jpeg, 7), Verdict::Match);
        assert_eq!(AssetFormat::Webp.verify_bytes(webp, 16), Verdict::Match);
        assert_eq!(
            AssetFormat::Png.verify_bytes(jpeg, 7),
            Verdict::Mismatch("signature")
        );
        assert_eq!(sniff_image(webp), Some(AssetFormat::Webp));
        assert_eq!(sniff_image(b"GIF89a"), None);
    }

    #[test]
    fn empty_files_are_always_a_mismatch() {
        for format in AssetFormat::ALL {
            assert_eq!(format.verify_bytes(b"", 0), Verdict::Mismatch("empty"));
        }
        assert_eq!(verify_auxiliary_image(b"", 0), Verdict::Mismatch("empty"));
    }

    #[test]
    fn glb_detects_truncation_from_the_declared_length() {
        let header = glb_header(1000);
        assert_eq!(AssetFormat::Glb.verify_bytes(&header, 1000), Verdict::Match);
        assert_eq!(
            AssetFormat::Glb.verify_bytes(&header, 640),
            Verdict::Mismatch("truncated")
        );
        assert_eq!(
            AssetFormat::Glb.verify_bytes(b"glTF\x02\x00", 6),
            Verdict::Mismatch("truncated")
        );
        assert_eq!(
            AssetFormat::Glb.verify_bytes(b"not a glb at all", 16),
            Verdict::Mismatch("signature")
        );
        let mut v1 = glb_header(12);
        v1[4] = 1;
        assert_eq!(
            AssetFormat::Glb.verify_bytes(&v1, 12),
            Verdict::Mismatch("version")
        );
    }

    #[test]
    fn zip_containers_and_blend_require_their_magic() {
        assert_eq!(
            AssetFormat::Usdz.verify_bytes(b"PK\x03\x04rest", 8),
            Verdict::Match
        );
        assert_eq!(
            AssetFormat::ThreeMf.verify_bytes(b"PK\x03\x04rest", 8),
            Verdict::Match
        );
        assert!(AssetFormat::Usdz.verify_bytes(b"glTF....", 8).is_mismatch());
        assert_eq!(
            AssetFormat::Blend.verify_bytes(b"BLENDER-v300", 12),
            Verdict::Match
        );
        assert_eq!(
            AssetFormat::Blend.verify_bytes(&[0x28, 0xB5, 0x2F, 0xFD, 0], 5),
            Verdict::Match
        );
        assert!(AssetFormat::Blend.verify_bytes(b"random", 6).is_mismatch());
    }

    #[test]
    fn stl_accepts_binary_and_ascii_and_stays_lenient_otherwise() {
        let mut binary = vec![0u8; 84 + 50 * 2];
        binary[80..84].copy_from_slice(&2u32.to_le_bytes());
        assert_eq!(
            AssetFormat::Stl.verify_bytes(&binary, binary.len() as u64),
            Verdict::Match
        );
        assert_eq!(
            AssetFormat::Stl.verify_bytes(b"  solid cube\nfacet", 18),
            Verdict::Match
        );
        // A binary STL with a wrong length is not provably something else.
        assert_eq!(
            AssetFormat::Stl.verify_bytes(&binary, 90),
            Verdict::Unverifiable
        );
        assert_eq!(
            AssetFormat::Stl.verify_bytes(b"<html>nope</html>", 17),
            Verdict::Mismatch("document")
        );
        assert_eq!(
            AssetFormat::Stl.verify_bytes(&glb_header(12), 12),
            Verdict::Mismatch("foreignSignature")
        );
    }

    #[test]
    fn fbx_accepts_binary_and_ascii_and_rejects_contradictions() {
        assert_eq!(
            AssetFormat::Fbx.verify_bytes(b"Kaydara FBX Binary  \x00\x1a\x00", 23),
            Verdict::Match
        );
        assert_eq!(
            AssetFormat::Fbx.verify_bytes(b"; FBX 7.4.0 project file", 24),
            Verdict::Match
        );
        assert_eq!(
            AssetFormat::Fbx.verify_bytes(b"fbx-bytes", 9),
            Verdict::Unverifiable
        );
        assert_eq!(
            AssetFormat::Fbx.verify_bytes(b"{\"error\":\"expired\"}", 19),
            Verdict::Mismatch("document")
        );
    }

    #[test]
    fn text_formats_reject_binary_content_only() {
        assert_eq!(
            AssetFormat::Obj.verify_bytes(b"# comment\nv 0 0 0\n", 18),
            Verdict::Unverifiable
        );
        assert_eq!(
            AssetFormat::Obj.verify_bytes(b"v 0 0 0\x00", 8),
            Verdict::Mismatch("binaryContent")
        );
        assert_eq!(
            AssetFormat::Bvh.verify_bytes(b"HIERARCHY\nROOT Hips", 19),
            Verdict::Match
        );
        assert_eq!(
            AssetFormat::Mtl.verify_bytes(b"<?xml version=\"1.0\"?>", 21),
            Verdict::Mismatch("document")
        );
    }

    #[test]
    fn auxiliary_images_fail_only_on_contradiction() {
        assert_eq!(
            verify_auxiliary_image(b"\xff\xd8\xffjpeg-in-a-png-name", 21),
            Verdict::Match
        );
        assert_eq!(
            verify_auxiliary_image(b"future-image-codec", 18),
            Verdict::Unverifiable
        );
        assert_eq!(
            verify_auxiliary_image(b"<Error><Code>AccessDenied</Code></Error>", 40),
            Verdict::Mismatch("document")
        );
        assert_eq!(
            verify_auxiliary_image(&glb_header(12), 12),
            Verdict::Mismatch("foreignSignature")
        );
    }

    #[test]
    fn storage_keys_resolve_to_their_format() {
        assert_eq!(format_of_storage_key("glb"), Some(AssetFormat::Glb));
        assert_eq!(format_of_storage_key("3mf"), Some(AssetFormat::ThreeMf));
        assert_eq!(
            format_of_storage_key("presetClip-walking.glb"),
            Some(AssetFormat::Glb)
        );
        assert_eq!(
            format_of_storage_key("localConversion.stl"),
            Some(AssetFormat::Stl)
        );
        assert_eq!(format_of_storage_key("pre_remeshed_glb"), None);
        assert_eq!(format_of_storage_key("armature.exe"), None);
    }

    #[test]
    fn verify_file_reads_only_the_head_and_the_true_length() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("model.glb");
        let mut bytes = glb_header(4096);
        bytes.resize(4096, 0);
        std::fs::write(&path, &bytes).unwrap();
        assert_eq!(
            verify_file(&path, AssetFormat::Glb).unwrap(),
            Verdict::Match
        );

        std::fs::write(&path, &bytes[..2000]).unwrap();
        assert_eq!(
            verify_file(&path, AssetFormat::Glb).unwrap(),
            Verdict::Mismatch("truncated")
        );
        assert!(verify_file(&dir.path().join("missing.glb"), AssetFormat::Glb).is_err());
    }

    #[test]
    fn catalog_is_stable_and_serialises_camel_case() {
        let first = catalog();
        assert_eq!(first, catalog());
        assert_eq!(first.len(), AssetFormat::ALL.len());
        let json = serde_json::to_value(&first[3]).unwrap();
        assert_eq!(json["key"], "glb");
        assert_eq!(json["kind"], "model");
        assert_eq!(json["localConvertSource"], true);
        assert_eq!(json["remoteConvertTarget"], true);
        assert_eq!(json["extensions"], serde_json::json!(["glb"]));
    }
}
