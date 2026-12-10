//! GLB writer: one buffer, one mesh, one primitive, one node, one scene.

use super::mesh::Mesh;
use super::ConvertError;
use crate::glb::{BIN_CHUNK, GLB_MAGIC, GLB_VERSION, JSON_CHUNK, MAX_JSON_CHUNK};
use serde_json::{json, Map, Value};
use std::io::Write;

const TARGET_ARRAY_BUFFER: u32 = 34962;
const TARGET_ELEMENT_ARRAY_BUFFER: u32 = 34963;
const COMPONENT_UNSIGNED_INT: u32 = 5125;
const COMPONENT_FLOAT: u32 = 5126;

fn too_large() -> ConvertError {
    ConvertError::LimitExceeded("outputBytes")
}

fn put(out: &mut impl Write, bytes: &[u8]) -> Result<(), ConvertError> {
    out.write_all(bytes).map_err(|_| ConvertError::WriteFailed)
}

/// Serialize `mesh` as a GLB. The total size is computed and checked against
/// `max_output_bytes` and the 4 GiB container limit before a byte is written.
pub(super) fn write(
    mesh: &Mesh,
    max_output_bytes: u64,
    out: &mut impl Write,
) -> Result<(), ConvertError> {
    let vertex_count = mesh.positions.len() as u64;
    let index_count = (mesh.triangles.len() as u64)
        .checked_mul(3)
        .ok_or_else(too_large)?;
    let (min, max) = mesh.bounds().ok_or(ConvertError::EmptyMesh)?;

    let mut buffer_views: Vec<Value> = Vec::new();
    let mut accessors: Vec<Value> = Vec::new();
    let mut attributes = Map::new();
    let mut bin_length: u64 = 0;

    // Every view is a multiple of four bytes long, so each one starts aligned
    // and the BIN chunk needs no padding.
    let mut add_view =
        |element_bytes: u64, count: u64, target: u32| -> Result<usize, ConvertError> {
            let length = count.checked_mul(element_bytes).ok_or_else(too_large)?;
            buffer_views.push(json!({
                "buffer": 0,
                "byteOffset": bin_length,
                "byteLength": length,
                "target": target,
            }));
            bin_length = bin_length.checked_add(length).ok_or_else(too_large)?;
            Ok(buffer_views.len() - 1)
        };

    let position_view = add_view(12, vertex_count, TARGET_ARRAY_BUFFER)?;
    attributes.insert("POSITION".to_string(), json!(accessors.len()));
    accessors.push(json!({
        "bufferView": position_view,
        "componentType": COMPONENT_FLOAT,
        "count": vertex_count,
        "type": "VEC3",
        "min": min.map(f64::from),
        "max": max.map(f64::from),
    }));
    if mesh.normals.is_some() {
        let view = add_view(12, vertex_count, TARGET_ARRAY_BUFFER)?;
        attributes.insert("NORMAL".to_string(), json!(accessors.len()));
        accessors.push(json!({
            "bufferView": view,
            "componentType": COMPONENT_FLOAT,
            "count": vertex_count,
            "type": "VEC3",
        }));
    }
    if mesh.uvs.is_some() {
        let view = add_view(8, vertex_count, TARGET_ARRAY_BUFFER)?;
        attributes.insert("TEXCOORD_0".to_string(), json!(accessors.len()));
        accessors.push(json!({
            "bufferView": view,
            "componentType": COMPONENT_FLOAT,
            "count": vertex_count,
            "type": "VEC2",
        }));
    }
    let index_view = add_view(4, index_count, TARGET_ELEMENT_ARRAY_BUFFER)?;
    let index_accessor = accessors.len();
    accessors.push(json!({
        "bufferView": index_view,
        "componentType": COMPONENT_UNSIGNED_INT,
        "count": index_count,
        "type": "SCALAR",
    }));

    let document = json!({
        "asset": { "version": "2.0", "generator": "MeshyForge local converter" },
        "scene": 0,
        "scenes": [{ "nodes": [0] }],
        "nodes": [{ "mesh": 0 }],
        "meshes": [{
            "primitives": [{
                "attributes": Value::Object(attributes),
                "indices": index_accessor,
                "mode": 4,
            }],
        }],
        "buffers": [{ "byteLength": bin_length }],
        "bufferViews": buffer_views,
        "accessors": accessors,
    });
    let json_bytes = serde_json::to_vec(&document).map_err(|_| ConvertError::WriteFailed)?;
    let json_length = json_bytes.len() as u64;
    if json_length > MAX_JSON_CHUNK {
        return Err(too_large());
    }
    let json_padded = (json_length + 3) & !3;

    let total = 12u64
        .checked_add(8 + json_padded)
        .and_then(|sum| sum.checked_add(8))
        .and_then(|sum| sum.checked_add(bin_length))
        .ok_or_else(too_large)?;
    if total > max_output_bytes {
        return Err(too_large());
    }
    // Each fits in u32 once the total does: this is the 4 GiB container limit.
    let total_u32 = u32::try_from(total).map_err(|_| too_large())?;
    let json_u32 = u32::try_from(json_padded).map_err(|_| too_large())?;
    let bin_u32 = u32::try_from(bin_length).map_err(|_| too_large())?;

    put(out, &GLB_MAGIC.to_le_bytes())?;
    put(out, &GLB_VERSION.to_le_bytes())?;
    put(out, &total_u32.to_le_bytes())?;

    put(out, &json_u32.to_le_bytes())?;
    put(out, &JSON_CHUNK.to_le_bytes())?;
    put(out, &json_bytes)?;
    for _ in json_length..json_padded {
        put(out, b" ")?;
    }

    put(out, &bin_u32.to_le_bytes())?;
    put(out, &BIN_CHUNK.to_le_bytes())?;
    for value in mesh.positions.iter().flatten() {
        put(out, &value.to_le_bytes())?;
    }
    if let Some(normals) = &mesh.normals {
        for value in normals.iter().flatten() {
            put(out, &value.to_le_bytes())?;
        }
    }
    if let Some(uvs) = &mesh.uvs {
        for value in uvs.iter().flatten() {
            put(out, &value.to_le_bytes())?;
        }
    }
    for index in mesh.triangles.iter().flatten() {
        put(out, &index.to_le_bytes())?;
    }
    Ok(())
}
