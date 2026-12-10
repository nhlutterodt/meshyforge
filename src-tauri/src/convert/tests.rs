//! Tests for the conversion engine. Every fixture is synthetic and built in
//! code; every filesystem effect happens inside a `tempfile` directory.

use super::mesh::Mesh;
use super::pipeline::{convert_observed, Stage};
use super::*;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::fs::{self, File};
use std::path::{Path, PathBuf};

const ALL_FORMATS: [MeshFormat; 3] = [MeshFormat::Glb, MeshFormat::Obj, MeshFormat::Stl];

type Bounds = ([f32; 3], [f32; 3]);

// ─── Fixture builders ────────────────────────────────────────────────

fn f32_bytes(values: &[f32]) -> Vec<u8> {
    values.iter().flat_map(|v| v.to_le_bytes()).collect()
}

fn glb_bytes(document: &Value, bin: &[u8]) -> Vec<u8> {
    let mut json = serde_json::to_vec(document).unwrap();
    while json.len() % 4 != 0 {
        json.push(b' ');
    }
    let mut bin = bin.to_vec();
    while bin.len() % 4 != 0 {
        bin.push(0);
    }
    let bin_chunk = if bin.is_empty() { 0 } else { 8 + bin.len() };
    let total = 12 + 8 + json.len() + bin_chunk;
    let mut out = Vec::new();
    out.extend_from_slice(b"glTF");
    out.extend_from_slice(&2u32.to_le_bytes());
    out.extend_from_slice(&(total as u32).to_le_bytes());
    out.extend_from_slice(&(json.len() as u32).to_le_bytes());
    out.extend_from_slice(b"JSON");
    out.extend_from_slice(&json);
    if !bin.is_empty() {
        out.extend_from_slice(&(bin.len() as u32).to_le_bytes());
        out.extend_from_slice(b"BIN\0");
        out.extend_from_slice(&bin);
    }
    out
}

/// A 1 x 2 quad in the XY plane: 4 vertices, 2 triangles, normals and UVs,
/// `u16` indices. BIN: positions @0, normals @48, uvs @96, indices @128.
fn quad_bin() -> Vec<u8> {
    let mut bin = f32_bytes(&[0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 1.0, 2.0, 0.0, 0.0, 2.0, 0.0]);
    bin.extend(f32_bytes(&[
        0.0, 0.0, 1.0, 0.0, 0.0, 1.0, 0.0, 0.0, 1.0, 0.0, 0.0, 1.0,
    ]));
    bin.extend(f32_bytes(&[0.0, 0.0, 1.0, 0.0, 1.0, 0.25, 0.0, 0.25]));
    for index in [0u16, 1, 2, 0, 2, 3] {
        bin.extend(index.to_le_bytes());
    }
    bin
}

fn quad_document() -> Value {
    json!({
        "asset": { "version": "2.0" },
        "scene": 0,
        "scenes": [{ "nodes": [0] }],
        "nodes": [{ "mesh": 0 }],
        "meshes": [{ "primitives": [{
            "attributes": { "POSITION": 0, "NORMAL": 1, "TEXCOORD_0": 2 },
            "indices": 3
        }] }],
        "buffers": [{ "byteLength": 140 }],
        "bufferViews": [
            { "buffer": 0, "byteOffset": 0, "byteLength": 48 },
            { "buffer": 0, "byteOffset": 48, "byteLength": 48 },
            { "buffer": 0, "byteOffset": 96, "byteLength": 32 },
            { "buffer": 0, "byteOffset": 128, "byteLength": 12 }
        ],
        "accessors": [
            { "bufferView": 0, "componentType": 5126, "count": 4, "type": "VEC3" },
            { "bufferView": 1, "componentType": 5126, "count": 4, "type": "VEC3" },
            { "bufferView": 2, "componentType": 5126, "count": 4, "type": "VEC2" },
            { "bufferView": 3, "componentType": 5123, "count": 6, "type": "SCALAR" }
        ]
    })
}

fn quad_glb() -> Vec<u8> {
    glb_bytes(&quad_document(), &quad_bin())
}

/// The quad GLB with its JSON document edited.
fn quad_glb_with(edit: impl FnOnce(&mut Value)) -> Vec<u8> {
    let mut document = quad_document();
    edit(&mut document);
    glb_bytes(&document, &quad_bin())
}

/// A quad plus a triangle addressed with negative indices: 5 unified
/// vertices, 3 triangles, materials referenced.
const OBJ_FIXTURE: &str = "# fixture\n\
mtllib scene.mtl\n\
o quad\n\
v 0 0 0\n\
v 1 0 0\n\
v 1 2 0\n\
v 0 2 0\n\
v 0.5 3 -1.5\n\
vt 0 0\n\
vt 1 0\n\
vt 1 0.25\n\
vt 0 0.25\n\
vn 0 0 1\n\
usemtl paint\n\
s off\n\
f 1/1/1 2/2/1 3/3/1 4/4/1\n\
f -2/4/1 -3/3/1 -1/3/1\n";

const TETRAHEDRON: [[[f32; 3]; 3]; 4] = [
    [[0.0, 0.0, 0.0], [0.0, 1.0, 0.0], [1.0, 0.0, 0.0]],
    [[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 0.0, 1.0]],
    [[0.0, 0.0, 0.0], [0.0, 0.0, 1.0], [0.0, 1.0, 0.0]],
    [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
];

fn stl_binary(header: &[u8], triangles: &[[[f32; 3]; 3]]) -> Vec<u8> {
    let mut out = vec![0u8; 80];
    out[..header.len()].copy_from_slice(header);
    out.extend((triangles.len() as u32).to_le_bytes());
    for triangle in triangles {
        out.extend(f32_bytes(&[0.0, 0.0, 0.0]));
        for corner in triangle {
            out.extend(f32_bytes(corner));
        }
        out.extend([0u8, 0u8]);
    }
    out
}

fn stl_ascii(triangles: &[[[f32; 3]; 3]]) -> String {
    let mut out = String::from("solid tetra\n");
    for triangle in triangles {
        out.push_str("  facet normal 0 0 0\n    outer loop\n");
        for [x, y, z] in triangle {
            out.push_str(&format!("      vertex {x} {y} {z}\n"));
        }
        out.push_str("    endloop\n  endfacet\n");
    }
    out.push_str("endsolid tetra\n");
    out
}

struct Fixture {
    format: MeshFormat,
    bytes: Vec<u8>,
    triangles: u64,
    vertices: u64,
    bounds: Bounds,
}

fn fixtures() -> Vec<Fixture> {
    vec![
        Fixture {
            format: MeshFormat::Glb,
            bytes: quad_glb(),
            triangles: 2,
            vertices: 4,
            bounds: ([0.0, 0.0, 0.0], [1.0, 2.0, 0.0]),
        },
        Fixture {
            format: MeshFormat::Obj,
            bytes: OBJ_FIXTURE.as_bytes().to_vec(),
            triangles: 3,
            vertices: 5,
            bounds: ([0.0, 0.0, -1.5], [1.0, 3.0, 0.0]),
        },
        Fixture {
            format: MeshFormat::Stl,
            bytes: stl_binary(b"fixture", &TETRAHEDRON),
            triangles: 4,
            vertices: 4,
            bounds: ([0.0, 0.0, 0.0], [1.0, 1.0, 1.0]),
        },
    ]
}

fn targets_for(format: MeshFormat) -> Vec<MeshFormat> {
    ALL_FORMATS
        .into_iter()
        .filter(|candidate| *candidate != format)
        .collect()
}

// ─── Helpers ─────────────────────────────────────────────────────────

fn sha256_hex(bytes: &[u8]) -> String {
    hex::encode(Sha256::digest(bytes))
}

fn listing(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(dir)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

fn write_file(dir: &Path, name: &str, bytes: &[u8]) -> PathBuf {
    let path = dir.join(name);
    fs::write(&path, bytes).unwrap();
    path
}

/// Read a file back through this module's own reader.
fn read_mesh(path: &Path, format: MeshFormat) -> Mesh {
    let bytes = fs::read(path).unwrap();
    let limits = ConvertLimits::default();
    match format {
        MeshFormat::Glb => glb_read::parse(&mut File::open(path).unwrap(), &bytes, &limits),
        MeshFormat::Obj => obj::parse(&bytes, &limits),
        MeshFormat::Stl => stl::parse(&bytes, &limits),
    }
    .unwrap()
    .mesh
}

/// Convert in a fresh directory and return the directory, destination and report.
fn convert_ok(
    bytes: &[u8],
    source_format: MeshFormat,
    target_format: MeshFormat,
) -> (tempfile::TempDir, PathBuf, ConversionReport) {
    let dir = tempfile::tempdir().unwrap();
    let source = write_file(dir.path(), "source.bin", bytes);
    let destination = dir.path().join(format!("out.{}", target_format.key()));
    let report = convert_file(
        &source,
        source_format,
        &destination,
        target_format,
        &ConvertLimits::default(),
    )
    .unwrap();
    assert_eq!(
        fs::read(&source).unwrap(),
        bytes,
        "source must be untouched"
    );
    (dir, destination, report)
}

/// Convert expecting failure, and prove the failure left nothing behind.
fn convert_err_with(
    bytes: &[u8],
    source_format: MeshFormat,
    target_format: MeshFormat,
    limits: &ConvertLimits,
) -> ConvertError {
    let dir = tempfile::tempdir().unwrap();
    let source = write_file(dir.path(), "source.bin", bytes);
    let destination = dir.path().join("out.bin");
    let error =
        convert_file(&source, source_format, &destination, target_format, limits).unwrap_err();
    assert_eq!(
        fs::read(&source).unwrap(),
        bytes,
        "source must be untouched"
    );
    assert_eq!(
        listing(dir.path()),
        ["source.bin"],
        "a failed conversion must leave no temporary or destination file"
    );
    error
}

fn convert_err(bytes: &[u8], source_format: MeshFormat, target_format: MeshFormat) -> ConvertError {
    convert_err_with(
        bytes,
        source_format,
        target_format,
        &ConvertLimits::default(),
    )
}

// ─── API surface ─────────────────────────────────────────────────────

#[test]
fn format_keys_round_trip_and_reject_other_spellings() {
    for format in ALL_FORMATS {
        assert_eq!(MeshFormat::from_key(format.key()), Some(format));
    }
    assert_eq!(MeshFormat::Glb.key(), "glb");
    assert_eq!(MeshFormat::Obj.key(), "obj");
    assert_eq!(MeshFormat::Stl.key(), "stl");
    for bad in ["GLB", ".glb", "gltf", "", " obj", "Stl"] {
        assert_eq!(MeshFormat::from_key(bad), None);
    }
}

#[test]
fn default_limits_match_the_documented_values() {
    let limits = ConvertLimits::default();
    assert_eq!(limits.max_input_bytes, 512 * 1024 * 1024);
    assert_eq!(limits.max_vertices, 20_000_000);
    assert_eq!(limits.max_triangles, 20_000_000);
    assert_eq!(limits.max_output_bytes, 2 * 1024 * 1024 * 1024);
}

#[test]
fn error_codes_are_distinct_and_messages_are_path_free() {
    let errors = [
        ConvertError::SameFormat,
        ConvertError::SourceUnreadable,
        ConvertError::SourceTooLarge,
        ConvertError::SourceFormatMismatch,
        ConvertError::SourceCorrupt("reason"),
        ConvertError::UnsupportedFeature("draco"),
        ConvertError::LimitExceeded("vertices"),
        ConvertError::EmptyMesh,
        ConvertError::SourceChanged,
        ConvertError::DestinationInvalid,
        ConvertError::DestinationExists,
        ConvertError::WriteFailed,
        ConvertError::VerificationFailed("boundingBox"),
    ];
    let mut codes: Vec<&str> = errors.iter().map(ConvertError::code).collect();
    for (error, code) in errors.iter().zip(&codes) {
        assert!(code.starts_with("CONVERT_"));
        assert!(code.chars().all(|c| c.is_ascii_uppercase() || c == '_'));
        let message = error.message();
        assert!(!message.is_empty());
        assert!(!message.contains('\\') && !message.contains('/'));
    }
    codes.sort_unstable();
    codes.dedup();
    assert_eq!(codes.len(), errors.len());
    assert_eq!(
        ConvertError::SourceCorrupt("x").code(),
        "CONVERT_SOURCE_CORRUPT"
    );
}

// ─── Round trips ─────────────────────────────────────────────────────

fn expected_dropped(source: MeshFormat, target: MeshFormat) -> Vec<&'static str> {
    match (source, target) {
        (MeshFormat::Glb, MeshFormat::Stl) => vec!["normals", "uvs"],
        (MeshFormat::Obj, MeshFormat::Glb) => vec!["materials"],
        (MeshFormat::Obj, MeshFormat::Stl) => vec!["materials", "normals", "uvs"],
        _ => vec![],
    }
}

#[test]
fn round_trips_all_six_pairs_with_accurate_reports() {
    let mut pairs = 0;
    for fixture in fixtures() {
        for target in targets_for(fixture.format) {
            let (dir, destination, report) = convert_ok(&fixture.bytes, fixture.format, target);
            let output = fs::read(&destination).unwrap();

            assert_eq!(report.source_format, fixture.format);
            assert_eq!(report.target_format, target);
            assert_eq!(report.triangles, fixture.triangles);
            assert_eq!(report.vertices, fixture.vertices);
            assert_eq!(report.input_bytes, fixture.bytes.len() as u64);
            assert_eq!(report.output_bytes, output.len() as u64);
            assert_eq!(report.input_sha256, sha256_hex(&fixture.bytes));
            assert_eq!(report.output_sha256, sha256_hex(&output));
            assert_eq!(report.dropped, expected_dropped(fixture.format, target));

            let mesh = read_mesh(&destination, target);
            assert_eq!(mesh.triangles.len() as u64, fixture.triangles);
            assert_eq!(mesh.positions.len() as u64, fixture.vertices);
            assert_eq!(mesh.bounds(), Some(fixture.bounds));

            let mut expected_files =
                vec![format!("out.{}", target.key()), "source.bin".to_string()];
            expected_files.sort();
            assert_eq!(listing(dir.path()), expected_files);
            pairs += 1;
        }
    }
    assert_eq!(pairs, 6);
}

#[test]
fn identical_input_gives_byte_identical_output_for_every_pair() {
    for fixture in fixtures() {
        for target in targets_for(fixture.format) {
            let (_first_dir, first, first_report) =
                convert_ok(&fixture.bytes, fixture.format, target);
            let (_second_dir, second, second_report) =
                convert_ok(&fixture.bytes, fixture.format, target);
            assert_eq!(fs::read(&first).unwrap(), fs::read(&second).unwrap());
            assert_eq!(first_report, second_report);
        }
    }
}

#[test]
fn attributes_survive_between_glb_and_obj() {
    let (_dir, destination, _) = convert_ok(&quad_glb(), MeshFormat::Glb, MeshFormat::Obj);
    let mesh = read_mesh(&destination, MeshFormat::Obj);
    assert_eq!(mesh.normals.as_ref().map(Vec::len), Some(4));
    assert_eq!(mesh.uvs.as_ref().map(Vec::len), Some(4));

    let (_dir, destination, _) =
        convert_ok(OBJ_FIXTURE.as_bytes(), MeshFormat::Obj, MeshFormat::Glb);
    let mesh = read_mesh(&destination, MeshFormat::Glb);
    assert_eq!(mesh.normals, Some(vec![[0.0, 0.0, 1.0]; 5]));
    assert_eq!(mesh.uvs.as_ref().map(Vec::len), Some(5));
}

// ─── Output format details ───────────────────────────────────────────

#[test]
fn glb_output_passes_the_shared_container_reader() {
    let (_dir, destination, _) =
        convert_ok(OBJ_FIXTURE.as_bytes(), MeshFormat::Obj, MeshFormat::Glb);
    let mut file = File::open(&destination).unwrap();
    let layout = crate::glb::read_layout(&mut file).unwrap();
    assert!(layout.trailing.is_empty());
    assert_eq!(layout.json.len() % 4, 0, "JSON chunk is 4-byte aligned");
    let bin = layout.bin.clone().unwrap();
    assert_eq!((bin.end - bin.start) % 4, 0, "BIN chunk is 4-byte aligned");

    let document = crate::glb::parse_json(&layout).unwrap();
    assert_eq!(document["asset"]["version"], "2.0");
    assert_eq!(document["asset"]["generator"], "MeshyForge local converter");
    assert_eq!(document["buffers"].as_array().unwrap().len(), 1);
    assert_eq!(document["meshes"].as_array().unwrap().len(), 1);
    assert_eq!(document["nodes"].as_array().unwrap().len(), 1);
    assert_eq!(document["scenes"].as_array().unwrap().len(), 1);
    assert_eq!(document["buffers"][0]["byteLength"], bin.end - bin.start);
    let primitive = &document["meshes"][0]["primitives"][0];
    let position =
        &document["accessors"][primitive["attributes"]["POSITION"].as_u64().unwrap() as usize];
    assert_eq!(position["min"], json!([0.0, 0.0, -1.5]));
    assert_eq!(position["max"], json!([1.0, 3.0, 0.0]));
    let indices = &document["accessors"][primitive["indices"].as_u64().unwrap() as usize];
    assert_eq!(indices["componentType"], 5125);
    assert_eq!(indices["count"], 9);
}

#[test]
fn stl_output_is_binary_with_computed_normals() {
    let (_dir, destination, _) = convert_ok(&quad_glb(), MeshFormat::Glb, MeshFormat::Stl);
    let bytes = fs::read(&destination).unwrap();
    assert_eq!(bytes.len(), 84 + 50 * 2);
    assert!(bytes.starts_with(b"MeshyForge STL\0"));
    assert!(!bytes.starts_with(b"solid"));
    assert!(bytes[14..80].iter().all(|b| *b == 0));
    for record in bytes[84..].chunks(50) {
        // The quad faces +Z.
        assert_eq!(&record[..12], f32_bytes(&[0.0, 0.0, 1.0]).as_slice());
        assert_eq!(&record[48..], [0u8, 0u8], "attribute byte count is zero");
    }
}

#[test]
fn stl_writer_emits_a_zero_normal_for_degenerate_triangles() {
    let degenerate = [[[0.0, 0.0, 0.0], [1.0, 1.0, 1.0], [2.0, 2.0, 2.0]]];
    let source = stl_binary(b"degenerate", &degenerate);
    let (_dir, destination, report) = convert_ok(&source, MeshFormat::Stl, MeshFormat::Obj);
    assert_eq!(report.triangles, 1);
    let (_dir, destination, _) = convert_ok(
        &fs::read(&destination).unwrap(),
        MeshFormat::Obj,
        MeshFormat::Stl,
    );
    let bytes = fs::read(&destination).unwrap();
    assert_eq!(&bytes[84..96], [0u8; 12]);
}

#[test]
fn obj_output_uses_newlines_and_one_based_faces() {
    let (_dir, destination, _) = convert_ok(
        &stl_binary(b"fixture", &TETRAHEDRON),
        MeshFormat::Stl,
        MeshFormat::Obj,
    );
    let text = fs::read_to_string(&destination).unwrap();
    assert!(text.starts_with("# "));
    assert!(!text.contains('\r'));
    assert!(text.ends_with('\n'));
    assert!(text.contains("\nv 0 1 0\n"));
    assert!(text.contains("\nf 1 2 3\n"));
    assert!(!text.contains("vn ") && !text.contains("vt "));
}

#[test]
fn uv_v_axis_is_flipped_between_glb_and_obj() {
    // glTF (1, 0.25) is OBJ (1, 0.75).
    let (_dir, destination, _) = convert_ok(&quad_glb(), MeshFormat::Glb, MeshFormat::Obj);
    let text = fs::read_to_string(&destination).unwrap();
    assert!(text.contains("\nvt 1 0.75\n"), "{text}");
    assert!(text.contains("\nvt 0 1\n"), "{text}");

    // OBJ (1, 0.25) is glTF (1, 0.75).
    let (_dir, destination, _) =
        convert_ok(OBJ_FIXTURE.as_bytes(), MeshFormat::Obj, MeshFormat::Glb);
    let mesh = read_mesh(&destination, MeshFormat::Glb);
    let uvs = mesh.uvs.unwrap();
    assert_eq!(uvs[0], [0.0, 1.0]);
    assert_eq!(uvs[2], [1.0, 0.75]);
}

// ─── GLB reading ─────────────────────────────────────────────────────

/// One triangle mesh; `nodes` and scene roots supplied by the caller.
fn triangle_scene(nodes: Value, roots: Value) -> Vec<u8> {
    let bin = f32_bytes(&[0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0]);
    let document = json!({
        "asset": { "version": "2.0" },
        "scenes": [{ "nodes": roots }],
        "nodes": nodes,
        "meshes": [{ "primitives": [{ "attributes": { "POSITION": 0 } }] }],
        "buffers": [{ "byteLength": 36 }],
        "bufferViews": [{ "buffer": 0, "byteLength": 36 }],
        "accessors": [{ "bufferView": 0, "componentType": 5126, "count": 3, "type": "VEC3" }]
    });
    glb_bytes(&document, &bin)
}

#[test]
fn glb_bakes_node_transforms_and_two_instances_of_one_mesh() {
    let source = triangle_scene(
        json!([
            { "mesh": 0, "translation": [10.0, 0.0, 0.0] },
            { "children": [2], "scale": [2.0, 2.0, 2.0] },
            { "mesh": 0, "translation": [0.0, 5.0, 0.0] }
        ]),
        json!([0, 1]),
    );
    let (_dir, destination, report) = convert_ok(&source, MeshFormat::Glb, MeshFormat::Obj);
    assert_eq!(report.triangles, 2);
    assert_eq!(report.vertices, 6);

    let mesh = read_mesh(&destination, MeshFormat::Obj);
    assert_eq!(
        mesh.positions,
        vec![
            [10.0, 0.0, 0.0],
            [11.0, 0.0, 0.0],
            [10.0, 1.0, 0.0],
            // parent scale 2 applied to (p + child translation)
            [0.0, 10.0, 0.0],
            [2.0, 10.0, 0.0],
            [0.0, 12.0, 0.0],
        ]
    );
    assert_eq!(mesh.triangles, vec![[0, 1, 2], [3, 4, 5]]);
    assert_eq!(mesh.bounds(), Some(([0.0, 0.0, 0.0], [11.0, 12.0, 0.0])));
}

#[test]
fn glb_applies_rotation_and_matrix_transforms() {
    let half = std::f64::consts::FRAC_1_SQRT_2;
    // 90 degrees about +Z, then a column-major matrix translating by (0,0,7).
    let source = triangle_scene(
        json!([
            { "mesh": 0, "rotation": [0.0, 0.0, half, half] },
            { "mesh": 0, "matrix": [1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 7, 1] }
        ]),
        json!([0, 1]),
    );
    let (_dir, destination, _) = convert_ok(&source, MeshFormat::Glb, MeshFormat::Obj);
    let mesh = read_mesh(&destination, MeshFormat::Obj);
    let expected = [
        [0.0, 0.0, 0.0],
        [0.0, 1.0, 0.0],
        [-1.0, 0.0, 0.0],
        [0.0, 0.0, 7.0],
        [1.0, 0.0, 7.0],
        [0.0, 1.0, 7.0],
    ];
    assert_eq!(mesh.positions.len(), expected.len());
    for (actual, expected) in mesh.positions.iter().zip(expected) {
        for (a, e) in actual.iter().zip(expected) {
            assert!((a - e).abs() < 1e-6, "{actual:?}");
        }
    }
}

#[test]
fn glb_transforms_normals_and_flips_winding_under_a_mirror() {
    // Non-uniform scale with a mirror in X: a +Z normal stays +Z and unit
    // length, and triangle winding is reversed.
    let source = quad_glb_with(|document| {
        document["nodes"][0]["scale"] = json!([-3.0, 1.0, 0.5]);
    });
    let (dir, _, report) = convert_ok(&source, MeshFormat::Glb, MeshFormat::Obj);
    assert!(report.dropped.is_empty());
    // Read the source directly: the OBJ reader renumbers vertices.
    let mesh = read_mesh(&dir.path().join("source.bin"), MeshFormat::Glb);
    assert_eq!(mesh.positions[1], [-3.0, 0.0, 0.0]);
    assert_eq!(mesh.normals, Some(vec![[0.0, 0.0, 1.0]; 4]));
    assert_eq!(mesh.triangles[0], [0, 2, 1]);
}

#[test]
fn glb_reads_strips_fans_strides_and_small_index_types() {
    // Interleaved: POSITION (12 bytes) + normalized u16 TEXCOORD_0 (4 bytes).
    let corners: [([f32; 3], [u16; 2]); 4] = [
        ([0.0, 0.0, 0.0], [0, 0]),
        ([1.0, 0.0, 0.0], [65535, 0]),
        ([0.0, 1.0, 0.0], [0, 65535]),
        ([1.0, 1.0, 0.0], [65535, 65535]),
    ];
    let mut bin = Vec::new();
    for (position, uv) in corners {
        bin.extend(f32_bytes(&position));
        bin.extend(uv[0].to_le_bytes());
        bin.extend(uv[1].to_le_bytes());
    }
    bin.extend([0u8, 1, 2, 3]); // u8 fan indices @64
    let document = json!({
        "asset": { "version": "2.0" },
        "nodes": [{ "mesh": 0 }],
        "meshes": [{ "primitives": [
            { "attributes": { "POSITION": 0, "TEXCOORD_0": 1 }, "mode": 5 },
            { "attributes": { "POSITION": 0, "TEXCOORD_0": 1 }, "mode": 6, "indices": 2 }
        ] }],
        "buffers": [{ "byteLength": 68 }],
        "bufferViews": [
            { "buffer": 0, "byteOffset": 0, "byteLength": 64, "byteStride": 16 },
            { "buffer": 0, "byteOffset": 64, "byteLength": 4 }
        ],
        "accessors": [
            { "bufferView": 0, "componentType": 5126, "count": 4, "type": "VEC3" },
            { "bufferView": 0, "byteOffset": 12, "componentType": 5123, "normalized": true,
              "count": 4, "type": "VEC2" },
            { "bufferView": 1, "componentType": 5121, "count": 4, "type": "SCALAR" }
        ]
    });
    let dir = tempfile::tempdir().unwrap();
    let path = write_file(dir.path(), "strip.glb", &glb_bytes(&document, &bin));
    let mesh = read_mesh(&path, MeshFormat::Glb);

    assert_eq!(mesh.positions.len(), 8);
    assert_eq!(
        mesh.triangles,
        vec![[0, 1, 2], [1, 3, 2], [5, 6, 4], [6, 7, 4]]
    );
    assert_eq!(
        mesh.uvs.unwrap()[..4],
        [[0.0, 0.0], [1.0, 0.0], [0.0, 1.0], [1.0, 1.0]]
    );
    // No `scenes`: every root node is walked, and the file converts.
    let (_dir, _, report) = convert_ok(
        &glb_bytes(&document, &bin),
        MeshFormat::Glb,
        MeshFormat::Stl,
    );
    assert_eq!(report.triangles, 4);
    assert_eq!(report.dropped, ["uvs"]);
}

#[test]
fn glb_reports_everything_it_cannot_carry() {
    let source = quad_glb_with(|document| {
        document["materials"] = json!([{}]);
        document["images"] = json!([{}]);
        document["skins"] = json!([{}]);
        document["animations"] = json!([{}]);
        document["cameras"] = json!([{}]);
        document["extensionsUsed"] = json!(["VENDOR_unknown"]);
        document["extensionsRequired"] = json!(["KHR_materials_unlit"]);
        let primitive = &mut document["meshes"][0]["primitives"][0];
        primitive["targets"] = json!([{ "POSITION": 0 }]);
        primitive["attributes"]["COLOR_0"] = json!(1);
        // A second primitive: lines, which are skipped.
        let lines = json!({ "attributes": { "POSITION": 0 }, "mode": 1 });
        document["meshes"][0]["primitives"]
            .as_array_mut()
            .unwrap()
            .push(lines);
    });
    let (_dir, _, report) = convert_ok(&source, MeshFormat::Glb, MeshFormat::Stl);
    assert_eq!(
        report.dropped,
        [
            "animations",
            "cameras",
            "materials",
            "morphTargets",
            "nonTriangleGeometry",
            "normals",
            "skins",
            "textures",
            "uvs",
            "vertexColors",
        ]
    );
    assert_eq!(report.triangles, 2);
}

#[test]
fn glb_drops_an_attribute_that_only_some_primitives_carry() {
    let source = quad_glb_with(|document| {
        let bare = json!({ "attributes": { "POSITION": 0, "TEXCOORD_0": 2 }, "indices": 3 });
        document["meshes"][0]["primitives"]
            .as_array_mut()
            .unwrap()
            .push(bare);
    });
    let (_dir, destination, report) = convert_ok(&source, MeshFormat::Glb, MeshFormat::Obj);
    assert_eq!(report.dropped, ["normals"]);
    let mesh = read_mesh(&destination, MeshFormat::Obj);
    assert!(mesh.normals.is_none());
    assert_eq!(mesh.uvs.map(|uvs| uvs.len()), Some(8));
    assert_eq!(mesh.triangles.len(), 4);
}

#[test]
fn glb_refuses_features_it_cannot_decode() {
    let cases: [(&str, Vec<u8>); 8] = [
        (
            "draco",
            quad_glb_with(|d| d["extensionsRequired"] = json!(["KHR_draco_mesh_compression"])),
        ),
        (
            "meshopt",
            quad_glb_with(|d| d["extensionsRequired"] = json!(["EXT_meshopt_compression"])),
        ),
        (
            "quantizedPositions",
            quad_glb_with(|d| d["extensionsRequired"] = json!(["KHR_mesh_quantization"])),
        ),
        (
            "requiredExtension",
            quad_glb_with(|d| d["extensionsRequired"] = json!(["VENDOR_new_geometry"])),
        ),
        (
            "externalBuffer",
            quad_glb_with(|d| d["buffers"][0]["uri"] = json!("mesh.bin")),
        ),
        (
            "externalBuffer",
            quad_glb_with(|d| {
                d["buffers"]
                    .as_array_mut()
                    .unwrap()
                    .push(json!({ "byteLength": 4, "uri": "data:application/octet-stream;base64,AAAAAA==" }));
            }),
        ),
        (
            "sparseAccessor",
            quad_glb_with(|d| {
                d["accessors"][0]["sparse"] = json!({ "count": 1 });
            }),
        ),
        (
            "quantizedPositions",
            quad_glb_with(|d| d["accessors"][0]["componentType"] = json!(5123)),
        ),
    ];
    for (feature, bytes) in cases {
        for target in [MeshFormat::Obj, MeshFormat::Stl] {
            assert_eq!(
                convert_err(&bytes, MeshFormat::Glb, target),
                ConvertError::UnsupportedFeature(feature)
            );
        }
    }
}

#[test]
fn glb_rejects_structurally_invalid_documents() {
    let mut out_of_range_index = quad_bin();
    out_of_range_index[128] = 9; // first index now points past 4 vertices
    let mut nan_position = quad_bin();
    nan_position[..4].copy_from_slice(&f32::NAN.to_le_bytes());
    let mut bad_length = quad_glb();
    bad_length[8] ^= 0x10;
    let mut bad_json = quad_glb();
    bad_json[20] = b'x'; // the JSON chunk no longer opens with `{`

    let cases: Vec<(&str, Vec<u8>)> = vec![
        (
            "accessorRange",
            quad_glb_with(|d| d["accessors"][0]["count"] = json!(5000)),
        ),
        (
            "accessorRange",
            quad_glb_with(|d| d["accessors"][0]["byteOffset"] = json!(u64::MAX)),
        ),
        (
            "bufferViewRange",
            quad_glb_with(|d| d["bufferViews"][0]["byteLength"] = json!(100_000)),
        ),
        (
            "bufferLength",
            quad_glb_with(|d| d["buffers"][0]["byteLength"] = json!(99_999)),
        ),
        (
            "byteStride",
            quad_glb_with(|d| d["bufferViews"][0]["byteStride"] = json!(4)),
        ),
        (
            "accessorIndex",
            quad_glb_with(|d| d["meshes"][0]["primitives"][0]["indices"] = json!(77)),
        ),
        (
            "meshIndex",
            quad_glb_with(|d| d["nodes"][0]["mesh"] = json!(3)),
        ),
        (
            "nodeIndex",
            quad_glb_with(|d| d["scenes"][0]["nodes"] = json!([5])),
        ),
        ("sceneIndex", quad_glb_with(|d| d["scene"] = json!(4))),
        (
            "attributeCountMismatch",
            quad_glb_with(|d| d["accessors"][1]["count"] = json!(3)),
        ),
        (
            "primitiveMode",
            quad_glb_with(|d| d["meshes"][0]["primitives"][0]["mode"] = json!(9)),
        ),
        (
            "gltfSchema",
            quad_glb_with(|d| d["nodes"] = json!({ "not": "an array" })),
        ),
        (
            "nodeCycle",
            quad_glb_with(|d| {
                d["nodes"] = json!([{ "children": [1] }, { "children": [0], "mesh": 0 }]);
            }),
        ),
        (
            "indexOutOfRange",
            glb_bytes(&quad_document(), &out_of_range_index),
        ),
        ("nonFiniteValue", glb_bytes(&quad_document(), &nan_position)),
        ("glbLengthMismatch", bad_length),
        ("glbJson", bad_json),
        // Valid JSON, but not a glTF document.
        ("gltfSchema", glb_bytes(&json!("x"), &[])),
    ];
    for (reason, bytes) in cases {
        assert_eq!(
            convert_err(&bytes, MeshFormat::Glb, MeshFormat::Obj),
            ConvertError::SourceCorrupt(reason),
            "case {reason}"
        );
    }
}

#[test]
fn glb_scene_walk_is_bounded() {
    // A chain deeper than the depth cap.
    let chain: Vec<Value> = (0..80)
        .map(|index| {
            if index < 79 {
                json!({ "children": [index + 1] })
            } else {
                json!({ "mesh": 0 })
            }
        })
        .collect();
    let deep = triangle_scene(Value::Array(chain), json!([0]));
    assert_eq!(
        convert_err(&deep, MeshFormat::Glb, MeshFormat::Obj),
        ConvertError::LimitExceeded("nodeDepth")
    );

    // A DAG that doubles at each of 30 levels: 2^30 visits if unbounded.
    let dag: Vec<Value> = (0..30)
        .map(|index| {
            if index < 29 {
                json!({ "children": [index + 1, index + 1] })
            } else {
                json!({})
            }
        })
        .collect();
    let wide = triangle_scene(Value::Array(dag), json!([0]));
    assert_eq!(
        convert_err(&wide, MeshFormat::Glb, MeshFormat::Obj),
        ConvertError::LimitExceeded("nodes")
    );
}

// ─── OBJ reading ─────────────────────────────────────────────────────

fn obj_mesh(text: &str) -> Mesh {
    obj::parse(text.as_bytes(), &ConvertLimits::default())
        .unwrap()
        .mesh
}

#[test]
fn obj_triangulates_quads_and_ngons_as_fans() {
    let mesh = obj_mesh("v 0 0 0\nv 1 0 0\nv 2 1 0\nv 1 2 0\nv 0 1 0\nf 1 2 3 4 5\nf 1 2 3 4\n");
    assert_eq!(
        mesh.triangles,
        vec![[0, 1, 2], [0, 2, 3], [0, 3, 4], [0, 1, 2], [0, 2, 3]]
    );
    assert_eq!(mesh.positions.len(), 5);
}

#[test]
fn obj_resolves_negative_relative_indices() {
    let mesh = obj_mesh("v 0 0 0\nv 1 0 0\nv 0 1 0\nf -3 -2 -1\nv 5 5 5\nf -1 -2 -3\n");
    assert_eq!(mesh.triangles, vec![[0, 1, 2], [3, 2, 1]]);
    assert_eq!(mesh.positions[3], [5.0, 5.0, 5.0]);
}

#[test]
fn obj_tolerates_crlf_tabs_trailing_space_and_unknown_directives() {
    let text = "# comment\r\n\r\ng group one\r\nv\t0 0 0  \r\nv 1 0 0\t\r\n  v 0 1 0\r\n\
                vt 0.5 0.5\r\nvn 0 0 1\r\ncurv2 1 2\r\nf 1/1/1\t2/1/1  3/1/1 \r\nf 1 2 3\r\n";
    let parsed = obj::parse(text.as_bytes(), &ConvertLimits::default()).unwrap();
    assert_eq!(parsed.mesh.triangles.len(), 2);
    // Only some corners carried vt/vn, so both are dropped and reported.
    assert!(parsed.mesh.uvs.is_none() && parsed.mesh.normals.is_none());
    assert_eq!(
        parsed.dropped.into_iter().collect::<Vec<_>>(),
        ["normals", "uvs"]
    );

    let (_dir, _, report) = convert_ok(text.as_bytes(), MeshFormat::Obj, MeshFormat::Glb);
    assert_eq!(report.dropped, ["normals", "uvs"]);
}

#[test]
fn obj_supports_every_face_reference_form() {
    let base = "v 0 0 0\nv 1 0 0\nv 0 1 0\nvt 0 0\nvn 0 0 1\n";
    let plain = obj_mesh(&format!("{base}f 1 2 3\n"));
    assert!(plain.uvs.is_none() && plain.normals.is_none());
    let with_uv = obj_mesh(&format!("{base}f 1/1 2/1 3/1\n"));
    assert!(with_uv.uvs.is_some() && with_uv.normals.is_none());
    let with_normal = obj_mesh(&format!("{base}f 1//1 2//1 3//1\n"));
    assert!(with_normal.uvs.is_none() && with_normal.normals.is_some());
    let full = obj_mesh(&format!("{base}f 1/1/1 2/1/1 3/1/1\n"));
    assert!(full.uvs.is_some() && full.normals.is_some());
}

#[test]
fn obj_rejects_bad_faces_and_values() {
    let cases = [
        (
            "v 0 0 0\nv 1 0 0\nv 0 1 0\nf 1 2 4\n",
            "faceIndexOutOfRange",
        ),
        (
            "v 0 0 0\nv 1 0 0\nv 0 1 0\nf 0 1 2\n",
            "faceIndexOutOfRange",
        ),
        (
            "v 0 0 0\nv 1 0 0\nv 0 1 0\nf 1 2 -4\n",
            "faceIndexOutOfRange",
        ),
        (
            "v 0 0 0\nv 1 0 0\nv 0 1 0\nf 1/2 2 3\n",
            "faceIndexOutOfRange",
        ),
        ("v 0 0 0\nv 1 0 0\nv 0 1 0\nf 1 2\n", "objFace"),
        ("v 0 0 0\nv 1 0 0\nv 0 1 0\nf 1 x 3\n", "objFace"),
        (
            "v 0 0 0\nv 1 0 0\nv 0 1 0\nvt 0 0\nvn 0 0 1\nf 1/1/1/1 2 3\n",
            "objFace",
        ),
        ("v 0 0\nf 1 1 1\n", "objVertex"),
        ("v 0 0 0\nv nan 0 0\nv 0 1 0\nf 1 2 3\n", "nonFiniteValue"),
        ("v 0 0 0\nv 1e39 0 0\nv 0 1 0\nf 1 2 3\n", "nonFiniteValue"),
    ];
    for (text, reason) in cases {
        assert_eq!(
            convert_err(text.as_bytes(), MeshFormat::Obj, MeshFormat::Stl),
            ConvertError::SourceCorrupt(reason),
            "{text:?}"
        );
    }
}

// ─── STL reading ─────────────────────────────────────────────────────

#[test]
fn ascii_stl_converts_and_matches_the_binary_form() {
    let ascii = stl_ascii(&TETRAHEDRON);
    let (_dir, from_ascii, report) = convert_ok(ascii.as_bytes(), MeshFormat::Stl, MeshFormat::Obj);
    assert_eq!(report.triangles, 4);
    assert_eq!(report.vertices, 4);
    let (_dir, from_binary, _) = convert_ok(
        &stl_binary(b"fixture", &TETRAHEDRON),
        MeshFormat::Stl,
        MeshFormat::Obj,
    );
    assert_eq!(
        fs::read(&from_ascii).unwrap(),
        fs::read(&from_binary).unwrap()
    );
}

#[test]
fn ascii_stl_tolerates_arbitrary_whitespace_and_endsolid_names() {
    let text = "\r\n \t solid my part name with vertex in it\r\n\
                facet normal 0 0 1 outer loop vertex 0 0 0 vertex\t1 0 0\r\n\r\n vertex 0\n1\n0 \
                endloop endfacet\n\
                facet   normal 0 0 1\n outer loop\n vertex 1 0 0\n vertex 1 1 0\n vertex 0 1 0\n \
                endloop\n endfacet\nendsolid my part name   \n\n";
    let parsed = stl::parse(text.as_bytes(), &ConvertLimits::default()).unwrap();
    assert_eq!(parsed.mesh.triangles, vec![[0, 1, 2], [1, 3, 2]]);
    assert_eq!(parsed.mesh.positions.len(), 4);

    // Entirely on one line.
    let one_line = "solid facet normal 0 0 1 outer loop vertex 0 0 0 vertex 1 0 0 vertex 0 1 0 \
                    endloop endfacet endsolid";
    let parsed = stl::parse(one_line.as_bytes(), &ConvertLimits::default()).unwrap();
    assert_eq!(parsed.mesh.triangles.len(), 1);
}

#[test]
fn stl_welds_identical_positions_and_canonicalizes_negative_zero() {
    let triangles = [
        [[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]],
        [[-0.0, 0.0, -0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
    ];
    let parsed = stl::parse(&stl_binary(b"weld", &triangles), &ConvertLimits::default()).unwrap();
    assert_eq!(parsed.mesh.positions.len(), 4);
    assert_eq!(parsed.mesh.triangles, vec![[0, 1, 2], [0, 2, 3]]);
    assert!(parsed.mesh.positions[0]
        .iter()
        .all(|c| c.to_bits() == 0.0f32.to_bits()));
}

#[test]
fn binary_stl_with_a_solid_header_is_read_as_binary() {
    let source = stl_binary(b"solid looks like ascii facet", &TETRAHEDRON);
    let (_dir, _, report) = convert_ok(&source, MeshFormat::Stl, MeshFormat::Glb);
    assert_eq!(report.triangles, 4);
}

#[test]
fn stl_rejects_malformed_input() {
    let nan = [[[f32::NAN, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]]];
    assert_eq!(
        convert_err(&stl_binary(b"nan", &nan), MeshFormat::Stl, MeshFormat::Obj),
        ConvertError::SourceCorrupt("nonFiniteValue")
    );
    let cases = [
        (
            "solid a\nfacet normal 0 0 1\nouter loop\nvertex 0 0 0\nvertex 1 0 0\nendloop\nendfacet\nendsolid\n",
            "stlFacet",
        ),
        (
            "solid a\nfacet normal 0 0 1\nouter loop\nvertex 0 0 0\nvertex 1 0 0\nvertex 0 x 0\nendloop\nendfacet\n",
            "stlVertex",
        ),
        (
            "solid a\nfacet normal 0 0 1\nouter loop\nvertex 0 0 0\nvertex 1 0 0\nvertex 0 1 0\n",
            "stlTruncated",
        ),
        (
            "solid a\nfacet normal 0 0 1\nouter loop\nvertex 0 0 0\nvertex 1 0 0\nvertex 0 1 0\nvertex 1 1 0\nendloop\nendfacet\n",
            "stlFacet",
        ),
    ];
    for (text, reason) in cases {
        assert_eq!(
            convert_err(text.as_bytes(), MeshFormat::Stl, MeshFormat::Obj),
            ConvertError::SourceCorrupt(reason),
            "{text:?}"
        );
    }
}

// ─── Pipeline errors ─────────────────────────────────────────────────

#[test]
fn same_format_is_refused_before_anything_is_touched() {
    for fixture in fixtures() {
        assert_eq!(
            convert_err(&fixture.bytes, fixture.format, fixture.format),
            ConvertError::SameFormat
        );
    }
}

#[test]
fn destination_must_have_a_name_and_an_existing_directory() {
    let dir = tempfile::tempdir().unwrap();
    let source = write_file(dir.path(), "source.obj", OBJ_FIXTURE.as_bytes());
    let not_a_dir = write_file(dir.path(), "file.txt", b"x");
    let limits = ConvertLimits::default();
    let bad_destinations = [
        dir.path().join("missing").join("out.glb"),
        not_a_dir.join("out.glb"),
        dir.path().join(".."),
        PathBuf::from("/"),
    ];
    for destination in bad_destinations {
        assert_eq!(
            convert_file(
                &source,
                MeshFormat::Obj,
                &destination,
                MeshFormat::Glb,
                &limits
            ),
            Err(ConvertError::DestinationInvalid),
            "{destination:?}"
        );
    }
    assert_eq!(listing(dir.path()), ["file.txt", "source.obj"]);
}

#[test]
fn an_existing_destination_is_never_overwritten() {
    let dir = tempfile::tempdir().unwrap();
    let source = write_file(dir.path(), "source.obj", OBJ_FIXTURE.as_bytes());
    let destination = write_file(dir.path(), "out.glb", b"precious");
    let limits = ConvertLimits::default();
    assert_eq!(
        convert_file(
            &source,
            MeshFormat::Obj,
            &destination,
            MeshFormat::Glb,
            &limits
        ),
        Err(ConvertError::DestinationExists)
    );
    // The source itself as the destination is refused the same way.
    assert_eq!(
        convert_file(&source, MeshFormat::Obj, &source, MeshFormat::Glb, &limits),
        Err(ConvertError::DestinationExists)
    );
    // So is a directory at the destination path.
    let directory = dir.path().join("folder.glb");
    fs::create_dir(&directory).unwrap();
    assert_eq!(
        convert_file(
            &source,
            MeshFormat::Obj,
            &directory,
            MeshFormat::Glb,
            &limits
        ),
        Err(ConvertError::DestinationExists)
    );
    assert_eq!(fs::read(&destination).unwrap(), b"precious");
    assert_eq!(fs::read(&source).unwrap(), OBJ_FIXTURE.as_bytes());
    assert_eq!(listing(dir.path()), ["folder.glb", "out.glb", "source.obj"]);
}

#[cfg(unix)]
fn make_file_symlink(target: &Path, link: &Path) -> bool {
    std::os::unix::fs::symlink(target, link).is_ok()
}

#[cfg(windows)]
fn make_file_symlink(target: &Path, link: &Path) -> bool {
    std::os::windows::fs::symlink_file(target, link).is_ok()
}

#[test]
fn source_must_be_a_readable_regular_file() {
    let dir = tempfile::tempdir().unwrap();
    let limits = ConvertLimits::default();
    let destination = dir.path().join("out.glb");
    let folder = dir.path().join("folder");
    fs::create_dir(&folder).unwrap();

    for source in [dir.path().join("missing.obj"), folder.clone()] {
        assert_eq!(
            convert_file(
                &source,
                MeshFormat::Obj,
                &destination,
                MeshFormat::Glb,
                &limits
            ),
            Err(ConvertError::SourceUnreadable)
        );
    }

    let real = write_file(dir.path(), "real.obj", OBJ_FIXTURE.as_bytes());
    let link = dir.path().join("link.obj");
    // Creating a symlink needs a privilege on Windows; when it is not
    // available this part of the test cannot run and is skipped.
    if make_file_symlink(&real, &link) {
        assert_eq!(
            convert_file(
                &link,
                MeshFormat::Obj,
                &destination,
                MeshFormat::Glb,
                &limits
            ),
            Err(ConvertError::SourceUnreadable)
        );
        fs::remove_file(&link).unwrap();
    }
    assert_eq!(listing(dir.path()), ["folder", "real.obj"]);
}

#[test]
fn source_size_is_bounded_and_empty_files_are_corrupt() {
    let bytes = OBJ_FIXTURE.as_bytes();
    let tight = ConvertLimits {
        max_input_bytes: bytes.len() as u64 - 1,
        ..ConvertLimits::default()
    };
    assert_eq!(
        convert_err_with(bytes, MeshFormat::Obj, MeshFormat::Glb, &tight),
        ConvertError::SourceTooLarge
    );
    let exact = ConvertLimits {
        max_input_bytes: bytes.len() as u64,
        ..ConvertLimits::default()
    };
    let dir = tempfile::tempdir().unwrap();
    let source = write_file(dir.path(), "source.obj", bytes);
    assert!(convert_file(
        &source,
        MeshFormat::Obj,
        &dir.path().join("out.glb"),
        MeshFormat::Glb,
        &exact
    )
    .is_ok());

    for format in ALL_FORMATS {
        let target = targets_for(format)[0];
        assert_eq!(
            convert_err(b"", format, target),
            ConvertError::SourceCorrupt("emptyFile")
        );
    }
}

#[test]
fn bytes_that_are_not_the_declared_format_are_a_mismatch() {
    let glb = quad_glb();
    let obj = OBJ_FIXTURE.as_bytes().to_vec();
    let stl = stl_binary(b"fixture", &TETRAHEDRON);
    let ascii_stl = stl_ascii(&TETRAHEDRON).into_bytes();
    let cases: [(&[u8], MeshFormat); 9] = [
        (&glb, MeshFormat::Obj),
        (&glb, MeshFormat::Stl),
        (&obj, MeshFormat::Glb),
        (&obj, MeshFormat::Stl),
        (&stl, MeshFormat::Glb),
        (&stl, MeshFormat::Obj),
        (&ascii_stl, MeshFormat::Obj),
        (b"just some text\n", MeshFormat::Obj),
        (&stl[..stl.len() - 1], MeshFormat::Stl),
    ];
    for (bytes, declared) in cases {
        let target = targets_for(declared)[0];
        assert_eq!(
            convert_err(bytes, declared, target),
            ConvertError::SourceFormatMismatch,
            "declared {declared:?}"
        );
    }
}

#[test]
fn limits_are_enforced() {
    let glb = quad_glb();
    let limits = |edit: fn(&mut ConvertLimits)| {
        let mut limits = ConvertLimits::default();
        edit(&mut limits);
        limits
    };
    let few_vertices = limits(|l| l.max_vertices = 3);
    let few_triangles = limits(|l| l.max_triangles = 1);
    let tiny_output = limits(|l| l.max_output_bytes = 60);

    for fixture in fixtures() {
        for target in targets_for(fixture.format) {
            assert_eq!(
                convert_err_with(&fixture.bytes, fixture.format, target, &few_vertices),
                ConvertError::LimitExceeded("vertices"),
                "{:?}",
                fixture.format
            );
            assert_eq!(
                convert_err_with(&fixture.bytes, fixture.format, target, &few_triangles),
                ConvertError::LimitExceeded("triangles"),
                "{:?}",
                fixture.format
            );
            assert_eq!(
                convert_err_with(&fixture.bytes, fixture.format, target, &tiny_output),
                ConvertError::LimitExceeded("outputBytes"),
                "{:?} -> {target:?}",
                fixture.format
            );
        }
    }

    // Instancing cannot multiply a small file past the limits.
    let instanced = quad_glb_with(|document| {
        document["nodes"] = json!([{ "mesh": 0 }, { "mesh": 0 }, { "mesh": 0 }]);
        document["scenes"][0]["nodes"] = json!([0, 1, 2]);
    });
    assert_eq!(
        convert_err_with(
            &instanced,
            MeshFormat::Glb,
            MeshFormat::Obj,
            &limits(|l| l.max_vertices = 8)
        ),
        ConvertError::LimitExceeded("vertices")
    );
    assert_eq!(
        convert_err_with(
            &instanced,
            MeshFormat::Glb,
            MeshFormat::Obj,
            &limits(|l| l.max_triangles = 5)
        ),
        ConvertError::LimitExceeded("triangles")
    );
    // Exactly at the limit is accepted.
    let dir = tempfile::tempdir().unwrap();
    let source = write_file(dir.path(), "source.glb", &glb);
    let at_limit = ConvertLimits {
        max_vertices: 4,
        max_triangles: 2,
        max_output_bytes: 84 + 100,
        ..ConvertLimits::default()
    };
    assert!(convert_file(
        &source,
        MeshFormat::Glb,
        &dir.path().join("out.stl"),
        MeshFormat::Stl,
        &at_limit
    )
    .is_ok());
}

#[test]
fn a_source_without_triangles_is_an_empty_mesh() {
    let no_faces = "v 0 0 0\nv 1 0 0\nv 0 1 0\n";
    let no_meshes = quad_glb_with(|document| {
        document["nodes"] = json!([{}]);
    });
    let lines_only = quad_glb_with(|document| {
        document["meshes"][0]["primitives"][0]["mode"] = json!(1);
    });
    let no_facets = stl_binary(b"empty", &[]);
    let cases: [(&[u8], MeshFormat); 5] = [
        (no_faces.as_bytes(), MeshFormat::Obj),
        (&no_meshes, MeshFormat::Glb),
        (&lines_only, MeshFormat::Glb),
        (&no_facets, MeshFormat::Stl),
        (b"solid empty\nfacet\nendsolid empty\n", MeshFormat::Stl),
    ];
    for (bytes, format) in cases {
        let target = targets_for(format)[0];
        let error = convert_err(bytes, format, target);
        if bytes.starts_with(b"solid") {
            // An opened-but-never-closed facet is a truncated file.
            assert_eq!(error, ConvertError::SourceCorrupt("stlTruncated"));
        } else {
            assert_eq!(error, ConvertError::EmptyMesh, "{format:?}");
        }
    }
    assert_eq!(
        convert_err(
            b"solid empty\nfacet normal 0 0 1\nendsolid empty\nendfacet\n",
            MeshFormat::Stl,
            MeshFormat::Obj
        ),
        ConvertError::SourceCorrupt("stlFacet")
    );
    assert_eq!(
        convert_err(
            b"solid facetless\nendsolid facetless\n",
            MeshFormat::Stl,
            MeshFormat::Obj
        ),
        ConvertError::EmptyMesh
    );
}

// ─── Mid-conversion races, reproduced through the stage observer ─────

struct Staged {
    dir: tempfile::TempDir,
    source: PathBuf,
    destination: PathBuf,
}

fn staged() -> Staged {
    let dir = tempfile::tempdir().unwrap();
    let source = write_file(dir.path(), "source.obj", OBJ_FIXTURE.as_bytes());
    let destination = dir.path().join("out.glb");
    Staged {
        dir,
        source,
        destination,
    }
}

fn run_staged(staged: &Staged, observer: &mut dyn FnMut(Stage, &Path)) -> ConvertError {
    convert_observed(
        &staged.source,
        MeshFormat::Obj,
        &staged.destination,
        MeshFormat::Glb,
        &ConvertLimits::default(),
        observer,
    )
    .unwrap_err()
}

#[test]
fn the_temporary_file_is_a_sibling_named_with_the_suffix() {
    let staged = staged();
    let mut seen = Vec::new();
    let report = convert_observed(
        &staged.source,
        MeshFormat::Obj,
        &staged.destination,
        MeshFormat::Glb,
        &ConvertLimits::default(),
        &mut |stage, temp| {
            assert_eq!(temp, staged.dir.path().join("out.glb.convert.tmp"));
            assert!(temp.is_file());
            assert!(!staged.destination.exists(), "not committed before the end");
            seen.push(stage);
        },
    )
    .unwrap();
    assert_eq!(
        seen,
        [
            Stage::TempWritten,
            Stage::OutputVerified,
            Stage::SourceRechecked
        ]
    );
    assert_eq!(TEMP_SUFFIX, ".convert.tmp");
    assert_eq!(listing(staged.dir.path()), ["out.glb", "source.obj"]);
    assert_eq!(
        report.output_sha256,
        sha256_hex(&fs::read(&staged.destination).unwrap())
    );
}

#[test]
fn a_damaged_temporary_file_fails_verification_and_is_removed() {
    type Damage = fn(&Path);
    let cases: [(Damage, &str); 4] = [
        (
            |temp| {
                let bytes = fs::read(temp).unwrap();
                fs::write(temp, &bytes[..bytes.len() - 4]).unwrap();
            },
            "outputLength",
        ),
        (
            |temp| {
                let mut bytes = fs::read(temp).unwrap();
                let last = bytes.len() - 1;
                bytes[last] = 0x7F; // an index far out of range
                fs::write(temp, &bytes).unwrap();
            },
            "outputUnparseable",
        ),
        (
            |temp| {
                let mut bytes = fs::read(temp).unwrap();
                let json_length = u32::from_le_bytes(bytes[12..16].try_into().unwrap()) as usize;
                let first_position = 20 + json_length + 8;
                bytes[first_position..first_position + 4].copy_from_slice(&f32::NAN.to_le_bytes());
                fs::write(temp, &bytes).unwrap();
            },
            "outputInvalid",
        ),
        (
            |temp| {
                let mut bytes = fs::read(temp).unwrap();
                bytes[0] = b'x';
                fs::write(temp, &bytes).unwrap();
            },
            "outputUnparseable",
        ),
    ];
    for (damage, reason) in cases {
        let staged = staged();
        let error = run_staged(&staged, &mut |stage, temp| {
            if stage == Stage::TempWritten {
                damage(temp);
            }
        });
        assert_eq!(error, ConvertError::VerificationFailed(reason));
        assert_eq!(listing(staged.dir.path()), ["source.obj"]);
        assert_eq!(fs::read(&staged.source).unwrap(), OBJ_FIXTURE.as_bytes());
    }
}

#[test]
fn a_moved_vertex_in_the_output_fails_the_bounding_box_check() {
    let staged = staged();
    let error = run_staged(&staged, &mut |stage, temp| {
        if stage == Stage::TempWritten {
            let mut bytes = fs::read(temp).unwrap();
            // The BIN payload starts with the first position's X coordinate.
            let json_length = u32::from_le_bytes(bytes[12..16].try_into().unwrap()) as usize;
            let first_position = 20 + json_length + 8;
            bytes[first_position..first_position + 4].copy_from_slice(&(-9.0f32).to_le_bytes());
            fs::write(temp, &bytes).unwrap();
        }
    });
    assert_eq!(error, ConvertError::VerificationFailed("boundingBox"));
    assert_eq!(listing(staged.dir.path()), ["source.obj"]);
}

#[test]
fn a_source_edited_during_conversion_is_detected() {
    let staged = staged();
    let edited = OBJ_FIXTURE.replace("v 1 0 0", "v 9 0 0");
    let error = run_staged(&staged, &mut |stage, _| {
        if stage == Stage::OutputVerified {
            fs::write(&staged.source, &edited).unwrap();
        }
    });
    assert_eq!(error, ConvertError::SourceChanged);
    // The engine did not put the old bytes back, and wrote nothing else.
    assert_eq!(fs::read(&staged.source).unwrap(), edited.as_bytes());
    assert_eq!(listing(staged.dir.path()), ["source.obj"]);

    // A source that disappears is also "changed".
    let staged = self::staged();
    let error = run_staged(&staged, &mut |stage, _| {
        if stage == Stage::OutputVerified {
            fs::remove_file(&staged.source).unwrap();
        }
    });
    assert_eq!(error, ConvertError::SourceChanged);
    assert!(listing(staged.dir.path()).is_empty());
}

#[test]
fn a_destination_that_appears_before_commit_is_not_clobbered() {
    let staged = staged();
    let error = run_staged(&staged, &mut |stage, _| {
        if stage == Stage::SourceRechecked {
            fs::write(&staged.destination, b"someone else's file").unwrap();
        }
    });
    assert_eq!(error, ConvertError::DestinationExists);
    assert_eq!(
        fs::read(&staged.destination).unwrap(),
        b"someone else's file"
    );
    assert_eq!(listing(staged.dir.path()), ["out.glb", "source.obj"]);
}

#[test]
fn a_stale_temporary_file_is_replaced_and_a_blocked_one_fails_the_write() {
    let staged = staged();
    let stale = write_file(staged.dir.path(), "out.glb.convert.tmp", b"stale junk");
    convert_file(
        &staged.source,
        MeshFormat::Obj,
        &staged.destination,
        MeshFormat::Glb,
        &ConvertLimits::default(),
    )
    .unwrap();
    assert!(!stale.exists());
    assert_eq!(listing(staged.dir.path()), ["out.glb", "source.obj"]);

    // A directory squatting on the temporary name cannot be cleared.
    let staged = self::staged();
    let blocker = staged.dir.path().join("out.glb.convert.tmp");
    fs::create_dir(&blocker).unwrap();
    assert_eq!(
        convert_file(
            &staged.source,
            MeshFormat::Obj,
            &staged.destination,
            MeshFormat::Glb,
            &ConvertLimits::default(),
        ),
        Err(ConvertError::WriteFailed)
    );
    assert!(blocker.is_dir());
    assert_eq!(
        listing(staged.dir.path()),
        ["out.glb.convert.tmp", "source.obj"]
    );
}

#[test]
fn a_source_sitting_at_the_temporary_path_is_never_deleted() {
    let dir = tempfile::tempdir().unwrap();
    let source = write_file(dir.path(), "out.glb.convert.tmp", OBJ_FIXTURE.as_bytes());
    let destination = dir.path().join("out.glb");
    assert_eq!(
        convert_file(
            &source,
            MeshFormat::Obj,
            &destination,
            MeshFormat::Glb,
            &ConvertLimits::default(),
        ),
        Err(ConvertError::DestinationInvalid)
    );
    assert_eq!(fs::read(&source).unwrap(), OBJ_FIXTURE.as_bytes());
    assert_eq!(listing(dir.path()), ["out.glb.convert.tmp"]);
}

// ─── Stale temporary sweep ───────────────────────────────────────────

#[test]
fn sweep_removes_only_direct_regular_temporaries() {
    let dir = tempfile::tempdir().unwrap();
    write_file(dir.path(), "a.glb.convert.tmp", b"1");
    write_file(dir.path(), "b.convert.tmp", b"2");
    write_file(dir.path(), "keep.obj", b"3");
    write_file(dir.path(), "convert.tmp.keep", b"4");
    fs::create_dir(dir.path().join("folder.convert.tmp")).unwrap();
    let nested = dir.path().join("nested");
    fs::create_dir(&nested).unwrap();
    write_file(&nested, "deep.convert.tmp", b"5");

    assert_eq!(sweep_stale_temporaries(dir.path()), 2);
    assert_eq!(
        listing(dir.path()),
        [
            "convert.tmp.keep",
            "folder.convert.tmp",
            "keep.obj",
            "nested"
        ]
    );
    assert_eq!(listing(&nested), ["deep.convert.tmp"]);
    assert_eq!(sweep_stale_temporaries(dir.path()), 0);
    assert_eq!(sweep_stale_temporaries(&dir.path().join("missing")), 0);
    assert_eq!(sweep_stale_temporaries(&dir.path().join("keep.obj")), 0);
}

#[test]
fn sweep_does_not_follow_symlinks() {
    let dir = tempfile::tempdir().unwrap();
    let target = write_file(dir.path(), "target.obj", b"keep me");
    let link = dir.path().join("link.convert.tmp");
    if !make_file_symlink(&target, &link) {
        // No symlink privilege on this machine: nothing to assert.
        return;
    }
    assert_eq!(sweep_stale_temporaries(dir.path()), 0);
    assert_eq!(fs::read(&target).unwrap(), b"keep me");
    assert!(fs::symlink_metadata(&link).is_ok());
}

// ─── Robustness sweep ────────────────────────────────────────────────

/// Feed one hostile variant through `convert_file` and assert it returned
/// (rather than panicked), left the source alone and left no debris.
fn survive(dir: &Path, variant: &[u8], format: MeshFormat, target: MeshFormat) {
    let source = dir.join("in.bin");
    let destination = dir.join("out.bin");
    fs::write(&source, variant).unwrap();
    let result = convert_file(
        &source,
        format,
        &destination,
        target,
        &ConvertLimits::default(),
    );
    assert_eq!(fs::read(&source).unwrap(), variant);
    match result {
        Ok(report) => {
            assert_eq!(
                report.output_bytes,
                fs::metadata(&destination).unwrap().len()
            );
            fs::remove_file(&destination).unwrap();
        }
        Err(_) => assert!(!destination.exists()),
    }
    assert_eq!(listing(dir), ["in.bin"]);
}

fn robustness_sweep(bytes: &[u8], format: MeshFormat) {
    let dir = tempfile::tempdir().unwrap();
    let targets = targets_for(format);

    // Every truncation length.
    for length in 0..bytes.len() {
        survive(dir.path(), &bytes[..length], format, targets[length % 2]);
    }
    // Single-byte corruptions: every byte inverted, and every byte with its
    // low bit flipped (which keeps digits digits, so structure stays parseable
    // while offsets, counts and indices go wrong).
    for mask in [0xFFu8, 0x01, 0x80] {
        for at in 0..bytes.len() {
            let mut variant = bytes.to_vec();
            variant[at] ^= mask;
            survive(dir.path(), &variant, format, targets[at % 2]);
        }
    }
    // Every ASCII digit pushed to an extreme.
    for replacement in *b"90" {
        for at in 0..bytes.len() {
            if bytes[at].is_ascii_digit() && bytes[at] != replacement {
                let mut variant = bytes.to_vec();
                variant[at] = replacement;
                survive(dir.path(), &variant, format, targets[at % 2]);
            }
        }
    }
}

#[test]
fn robustness_sweep_glb() {
    robustness_sweep(&quad_glb(), MeshFormat::Glb);
}

#[test]
fn robustness_sweep_glb_with_transforms_strips_and_strides() {
    let bytes = quad_glb_with(|document| {
        document["nodes"] = json!([
            { "mesh": 0, "children": [1], "scale": [2.0, -1.0, 1.0] },
            { "mesh": 0, "rotation": [0.0, 0.0, 0.5, 0.5], "translation": [1.0, 2.0, 3.0] }
        ]);
        document["bufferViews"][0]["byteStride"] = json!(12);
        let strip = json!({ "attributes": { "POSITION": 0 }, "mode": 5 });
        document["meshes"][0]["primitives"]
            .as_array_mut()
            .unwrap()
            .push(strip);
    });
    robustness_sweep(&bytes, MeshFormat::Glb);
}

#[test]
fn robustness_sweep_obj() {
    robustness_sweep(OBJ_FIXTURE.as_bytes(), MeshFormat::Obj);
}

#[test]
fn robustness_sweep_binary_stl() {
    robustness_sweep(&stl_binary(b"fixture", &TETRAHEDRON), MeshFormat::Stl);
}

#[test]
fn robustness_sweep_ascii_stl() {
    robustness_sweep(stl_ascii(&TETRAHEDRON).as_bytes(), MeshFormat::Stl);
}

/// Deterministic xorshift generator: the fuzz below is reproducible.
struct XorShift(u64);

impl XorShift {
    fn step(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
}

/// In-memory multi-byte mutation of the text and STL parsers, plus the
/// writers on whatever survives. Nothing here may panic.
#[test]
fn parsers_and_writers_survive_random_multi_byte_mutations() {
    let binary = stl_binary(b"fixture", &TETRAHEDRON);
    let ascii = stl_ascii(&TETRAHEDRON);
    let seeds: [(&[u8], MeshFormat); 3] = [
        (OBJ_FIXTURE.as_bytes(), MeshFormat::Obj),
        (&binary, MeshFormat::Stl),
        (ascii.as_bytes(), MeshFormat::Stl),
    ];
    let limits = ConvertLimits::default();
    let mut random = XorShift(0x9E37_79B9_7F4A_7C15);
    let alphabet = b"0123456789-+./e \n\tvfntsolidacex\0\xFF";
    for (seed, format) in seeds {
        for _ in 0..4000 {
            let mut variant = seed.to_vec();
            for _ in 0..(1 + random.step() % 6) {
                let at = (random.step() % variant.len() as u64) as usize;
                match random.step() % 4 {
                    0 => variant[at] = alphabet[(random.step() % alphabet.len() as u64) as usize],
                    1 => variant[at] = random.step() as u8,
                    2 => {
                        variant.remove(at);
                        if variant.is_empty() {
                            variant.push(b'v');
                        }
                    }
                    _ => variant.insert(
                        at,
                        alphabet[(random.step() % alphabet.len() as u64) as usize],
                    ),
                }
            }
            let parsed = match format {
                MeshFormat::Obj => obj::parse(&variant, &limits),
                _ => stl::parse(&variant, &limits),
            };
            let Ok(parsed) = parsed else { continue };
            let mut mesh = parsed.mesh;
            if mesh.validate(&limits).is_err() {
                continue;
            }
            mesh.compact();
            let mut sink = Vec::new();
            glb_write::write(&mesh, u64::MAX, &mut sink).unwrap();
            sink.clear();
            obj::write(&mesh, &mut sink).unwrap();
            sink.clear();
            stl::write(&mesh, u64::MAX, &mut sink).unwrap();
        }
    }
}
