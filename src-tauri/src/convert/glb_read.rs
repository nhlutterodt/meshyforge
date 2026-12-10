//! GLB reader: bakes the default scene of a glTF 2.0 binary into one mesh.
//!
//! Container validation is delegated to [`crate::glb::read_layout`]; this
//! module only interprets the JSON document against the embedded BIN chunk.
//! Every index, offset and count in that document is untrusted.

use super::mesh::{vertex_cap, Mesh, Parsed};
use super::{read_f32, read_u32, ConvertError, ConvertLimits};
use crate::glb::{self, GlbError};
use serde_json::Value;
use std::collections::BTreeSet;
use std::fs::File;

/// Deepest node nesting walked before giving up.
const MAX_NODE_DEPTH: usize = 64;
/// Most node visits (instances included) walked before giving up.
const MAX_NODE_VISITS: u64 = 100_000;
/// Most primitive visits (instances included) walked before giving up.
const MAX_PRIMITIVE_VISITS: u64 = 1_000_000;

const COMPONENT_UNSIGNED_BYTE: u64 = 5121;
const COMPONENT_UNSIGNED_SHORT: u64 = 5123;
const COMPONENT_UNSIGNED_INT: u64 = 5125;
const COMPONENT_FLOAT: u64 = 5126;

const MODE_TRIANGLES: u64 = 4;
const MODE_TRIANGLE_STRIP: u64 = 5;
const MODE_TRIANGLE_FAN: u64 = 6;

/// Column-major 4x4 matrix, as glTF stores it.
type Mat4 = [f64; 16];

const IDENTITY: Mat4 = [
    1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0,
];

fn corrupt(reason: &'static str) -> ConvertError {
    ConvertError::SourceCorrupt(reason)
}

fn map_glb_error(error: GlbError) -> ConvertError {
    match error {
        GlbError::NotGlb => ConvertError::SourceFormatMismatch,
        GlbError::Truncated => corrupt("glbTruncated"),
        GlbError::UnsupportedVersion(_) => ConvertError::UnsupportedFeature("glbVersion"),
        GlbError::LengthMismatch => corrupt("glbLengthMismatch"),
        GlbError::JsonTooLarge => ConvertError::LimitExceeded("jsonChunk"),
        GlbError::JsonUnparseable => corrupt("glbJson"),
        GlbError::TooLarge => ConvertError::LimitExceeded("glbContainer"),
        GlbError::Io => ConvertError::SourceUnreadable,
    }
}

/// An optional top-level or nested array: absent is empty, a non-array is corrupt.
fn array<'a>(value: &'a Value, key: &str) -> Result<&'a [Value], ConvertError> {
    match value.get(key) {
        None => Ok(&[]),
        Some(Value::Array(items)) => Ok(items.as_slice()),
        Some(_) => Err(corrupt("gltfSchema")),
    }
}

fn as_index(value: &Value) -> Result<usize, ConvertError> {
    value
        .as_u64()
        .and_then(|raw| usize::try_from(raw).ok())
        .ok_or(corrupt("gltfSchema"))
}

/// An optional non-negative integer field.
fn index_field(value: &Value, key: &str) -> Result<Option<usize>, ConvertError> {
    match value.get(key) {
        None => Ok(None),
        Some(raw) => as_index(raw).map(Some),
    }
}

fn non_empty(document: &Value, key: &str) -> bool {
    document
        .get(key)
        .and_then(Value::as_array)
        .is_some_and(|items| !items.is_empty())
}

fn number_array<const N: usize>(value: &Value) -> Option<[f64; N]> {
    let items = value.as_array()?;
    if items.len() != N {
        return None;
    }
    let mut out = [0.0; N];
    for (slot, item) in out.iter_mut().zip(items) {
        *slot = item.as_f64()?;
    }
    Some(out)
}

fn multiply(a: &Mat4, b: &Mat4) -> Mat4 {
    let mut out = [0.0; 16];
    for (index, slot) in out.iter_mut().enumerate() {
        let (column, row) = (index / 4, index % 4);
        *slot = (0..4)
            .map(|k| a[k * 4 + row] * b[column * 4 + k])
            .sum::<f64>();
    }
    out
}

/// A node's local transform: `matrix`, else `T * R * S`.
fn local_matrix(node: &Value) -> Result<Mat4, ConvertError> {
    if let Some(raw) = node.get("matrix") {
        return number_array::<16>(raw).ok_or(corrupt("nodeMatrix"));
    }
    let translation = match node.get("translation") {
        None => [0.0; 3],
        Some(raw) => number_array::<3>(raw).ok_or(corrupt("nodeTransform"))?,
    };
    let rotation = match node.get("rotation") {
        None => [0.0, 0.0, 0.0, 1.0],
        Some(raw) => number_array::<4>(raw).ok_or(corrupt("nodeTransform"))?,
    };
    let scale = match node.get("scale") {
        None => [1.0; 3],
        Some(raw) => number_array::<3>(raw).ok_or(corrupt("nodeTransform"))?,
    };
    if translation == [0.0; 3] && rotation == [0.0, 0.0, 0.0, 1.0] && scale == [1.0; 3] {
        return Ok(IDENTITY);
    }

    let length = rotation.iter().map(|c| c * c).sum::<f64>().sqrt();
    let [x, y, z, w] = if length > 0.0 && length.is_finite() {
        rotation.map(|c| c / length)
    } else {
        rotation
    };
    let [sx, sy, sz] = scale;
    Ok([
        (1.0 - 2.0 * (y * y + z * z)) * sx,
        (2.0 * (x * y + z * w)) * sx,
        (2.0 * (x * z - y * w)) * sx,
        0.0,
        (2.0 * (x * y - z * w)) * sy,
        (1.0 - 2.0 * (x * x + z * z)) * sy,
        (2.0 * (y * z + x * w)) * sy,
        0.0,
        (2.0 * (x * z + y * w)) * sz,
        (2.0 * (y * z - x * w)) * sz,
        (1.0 - 2.0 * (x * x + y * y)) * sz,
        0.0,
        translation[0],
        translation[1],
        translation[2],
        1.0,
    ])
}

/// How one instance maps mesh-local data into the baked mesh.
struct Placement {
    world: Mat4,
    /// `None` for an exact identity, so untransformed data is copied bit-exact.
    /// Otherwise the cofactor matrix of the upper 3x3 (row-major), already
    /// multiplied by the determinant's sign: the inverse-transpose direction.
    normal_matrix: Option<[f64; 9]>,
    /// A mirroring transform flips triangle winding.
    flip_winding: bool,
}

impl Placement {
    fn new(world: Mat4) -> Self {
        if world == IDENTITY {
            return Self {
                world,
                normal_matrix: None,
                flip_winding: false,
            };
        }
        // a[row][column]
        let a = |row: usize, column: usize| world[column * 4 + row];
        let cofactor = [
            a(1, 1) * a(2, 2) - a(1, 2) * a(2, 1),
            a(1, 2) * a(2, 0) - a(1, 0) * a(2, 2),
            a(1, 0) * a(2, 1) - a(1, 1) * a(2, 0),
            a(0, 2) * a(2, 1) - a(0, 1) * a(2, 2),
            a(0, 0) * a(2, 2) - a(0, 2) * a(2, 0),
            a(0, 1) * a(2, 0) - a(0, 0) * a(2, 1),
            a(0, 1) * a(1, 2) - a(0, 2) * a(1, 1),
            a(0, 2) * a(1, 0) - a(0, 0) * a(1, 2),
            a(0, 0) * a(1, 1) - a(0, 1) * a(1, 0),
        ];
        let determinant = a(0, 0) * cofactor[0] + a(0, 1) * cofactor[1] + a(0, 2) * cofactor[2];
        let sign = if determinant < 0.0 { -1.0 } else { 1.0 };
        Self {
            world,
            normal_matrix: Some(cofactor.map(|c| c * sign)),
            flip_winding: determinant < 0.0,
        }
    }

    fn point(&self, p: [f32; 3]) -> [f32; 3] {
        if self.normal_matrix.is_none() {
            return p;
        }
        let m = &self.world;
        let [x, y, z] = p.map(f64::from);
        [
            (m[0] * x + m[4] * y + m[8] * z + m[12]) as f32,
            (m[1] * x + m[5] * y + m[9] * z + m[13]) as f32,
            (m[2] * x + m[6] * y + m[10] * z + m[14]) as f32,
        ]
    }

    /// Transform by the inverse-transpose and renormalize. A normal that
    /// cannot be normalized (zero input, singular transform) becomes zero.
    fn normal(&self, n: [f32; 3]) -> [f32; 3] {
        let Some(c) = &self.normal_matrix else {
            return n;
        };
        let [x, y, z] = n.map(f64::from);
        let out = [
            c[0] * x + c[1] * y + c[2] * z,
            c[3] * x + c[4] * y + c[5] * z,
            c[6] * x + c[7] * y + c[8] * z,
        ];
        let length = out.iter().map(|v| v * v).sum::<f64>().sqrt();
        if length > 0.0 && length.is_finite() {
            out.map(|v| (v / length) as f32)
        } else {
            [0.0; 3]
        }
    }
}

/// A resolved accessor: a validated window onto the BIN chunk.
struct Accessor<'a> {
    data: &'a [u8],
    count: usize,
    stride: usize,
    component: u64,
    components: usize,
    normalized: bool,
}

impl Accessor<'_> {
    /// Byte offset of component `component` of element `element`. In range by
    /// construction for `element < count`; checked anyway.
    fn offset(&self, element: usize, component: usize, size: usize) -> Option<usize> {
        element
            .checked_mul(self.stride)?
            .checked_add(component.checked_mul(size)?)
    }

    fn float(&self, element: usize, component: usize) -> Option<f32> {
        read_f32(self.data, self.offset(element, component, 4)?)
    }

    fn unsigned(&self, element: usize, component: usize) -> Option<u32> {
        match self.component {
            COMPONENT_UNSIGNED_BYTE => self
                .data
                .get(self.offset(element, component, 1)?)
                .map(|&b| u32::from(b)),
            COMPONENT_UNSIGNED_SHORT => {
                let at = self.offset(element, component, 2)?;
                let raw: [u8; 2] = self.data.get(at..at.checked_add(2)?)?.try_into().ok()?;
                Some(u32::from(u16::from_le_bytes(raw)))
            }
            COMPONENT_UNSIGNED_INT => read_u32(self.data, self.offset(element, component, 4)?),
            _ => None,
        }
    }
}

struct Baker<'a> {
    bin: &'a [u8],
    buffer_views: &'a [Value],
    accessors: &'a [Value],
    meshes: &'a [Value],
    nodes: &'a [Value],
    limits: &'a ConvertLimits,

    positions: Vec<[f32; 3]>,
    normals: Vec<[f32; 3]>,
    uvs: Vec<[f32; 2]>,
    triangles: Vec<[u32; 3]>,
    /// True while every kept primitive so far carried the attribute.
    all_normals: bool,
    all_uvs: bool,
    any_normals: bool,
    any_uvs: bool,
    dropped: BTreeSet<&'static str>,
    node_visits: u64,
    primitive_visits: u64,
}

impl<'a> Baker<'a> {
    fn accessor(&self, index: usize) -> Result<Accessor<'a>, ConvertError> {
        let accessor = self.accessors.get(index).ok_or(corrupt("accessorIndex"))?;
        if accessor.get("sparse").is_some() {
            return Err(ConvertError::UnsupportedFeature("sparseAccessor"));
        }
        let component = accessor
            .get("componentType")
            .and_then(Value::as_u64)
            .ok_or(corrupt("accessorComponentType"))?;
        let component_size: usize = match component {
            5120 | COMPONENT_UNSIGNED_BYTE => 1,
            5122 | COMPONENT_UNSIGNED_SHORT => 2,
            COMPONENT_UNSIGNED_INT | COMPONENT_FLOAT => 4,
            _ => return Err(corrupt("accessorComponentType")),
        };
        let components: usize = match accessor.get("type").and_then(Value::as_str) {
            Some("SCALAR") => 1,
            Some("VEC2") => 2,
            Some("VEC3") => 3,
            Some("VEC4") => 4,
            _ => return Err(corrupt("accessorType")),
        };
        let count = index_field(accessor, "count")?.ok_or(corrupt("accessorCount"))?;
        let normalized = accessor
            .get("normalized")
            .and_then(Value::as_bool)
            .unwrap_or(false);

        let view_index =
            index_field(accessor, "bufferView")?.ok_or(corrupt("accessorWithoutBufferView"))?;
        let view = self
            .buffer_views
            .get(view_index)
            .ok_or(corrupt("bufferViewIndex"))?;
        if index_field(view, "buffer")?.ok_or(corrupt("bufferViewBuffer"))? != 0 {
            return Err(ConvertError::UnsupportedFeature("multipleBuffers"));
        }
        let view_offset = index_field(view, "byteOffset")?.unwrap_or(0);
        let view_length = index_field(view, "byteLength")?.ok_or(corrupt("bufferViewRange"))?;
        let view_end = view_offset
            .checked_add(view_length)
            .ok_or(corrupt("bufferViewRange"))?;
        let view_bytes = self
            .bin
            .get(view_offset..view_end)
            .ok_or(corrupt("bufferViewRange"))?;

        let element_size = component_size * components;
        let stride = index_field(view, "byteStride")?.unwrap_or(element_size);
        if stride < element_size {
            return Err(corrupt("byteStride"));
        }
        let accessor_offset = index_field(accessor, "byteOffset")?.unwrap_or(0);
        // The declared count is proven against real bytes here, before any
        // caller sizes an allocation from it.
        let needed = match count.checked_sub(1) {
            None => 0,
            Some(last) => last
                .checked_mul(stride)
                .and_then(|span| span.checked_add(element_size))
                .ok_or(corrupt("accessorRange"))?,
        };
        let accessor_end = accessor_offset
            .checked_add(needed)
            .ok_or(corrupt("accessorRange"))?;
        let data = view_bytes
            .get(accessor_offset..accessor_end)
            .ok_or(corrupt("accessorRange"))?;

        Ok(Accessor {
            data,
            count,
            stride,
            component,
            components,
            normalized,
        })
    }

    fn visit(
        &mut self,
        node_index: usize,
        parent: &Mat4,
        ancestors: &mut Vec<usize>,
    ) -> Result<(), ConvertError> {
        // Recursion is bounded: `ancestors` never exceeds MAX_NODE_DEPTH.
        if ancestors.len() >= MAX_NODE_DEPTH {
            return Err(ConvertError::LimitExceeded("nodeDepth"));
        }
        if ancestors.contains(&node_index) {
            return Err(corrupt("nodeCycle"));
        }
        self.node_visits += 1;
        if self.node_visits > MAX_NODE_VISITS {
            return Err(ConvertError::LimitExceeded("nodes"));
        }
        let nodes = self.nodes;
        let node = nodes.get(node_index).ok_or(corrupt("nodeIndex"))?;
        let world = multiply(parent, &local_matrix(node)?);

        if let Some(mesh_index) = index_field(node, "mesh")? {
            let meshes = self.meshes;
            let mesh = meshes.get(mesh_index).ok_or(corrupt("meshIndex"))?;
            let placement = Placement::new(world);
            for primitive in array(mesh, "primitives")? {
                self.add_primitive(primitive, &placement)?;
            }
        }

        ancestors.push(node_index);
        for child in array(node, "children")? {
            self.visit(as_index(child)?, &world, ancestors)?;
        }
        ancestors.pop();
        Ok(())
    }

    fn add_primitive(
        &mut self,
        primitive: &Value,
        placement: &Placement,
    ) -> Result<(), ConvertError> {
        self.primitive_visits += 1;
        if self.primitive_visits > MAX_PRIMITIVE_VISITS {
            return Err(ConvertError::LimitExceeded("primitives"));
        }
        if !array(primitive, "targets")?.is_empty() {
            self.dropped.insert("morphTargets");
        }
        let attributes = primitive
            .get("attributes")
            .and_then(Value::as_object)
            .ok_or(corrupt("primitiveAttributes"))?;
        if attributes.contains_key("COLOR_0") {
            self.dropped.insert("vertexColors");
        }
        let mode = match primitive.get("mode") {
            None => MODE_TRIANGLES,
            Some(raw) => raw.as_u64().ok_or(corrupt("primitiveMode"))?,
        };
        match mode {
            0..=3 => {
                self.dropped.insert("nonTriangleGeometry");
                return Ok(());
            }
            MODE_TRIANGLES | MODE_TRIANGLE_STRIP | MODE_TRIANGLE_FAN => {}
            _ => return Err(corrupt("primitiveMode")),
        }
        let Some(position_index) = attributes.get("POSITION") else {
            self.dropped.insert("nonTriangleGeometry");
            return Ok(());
        };

        let positions = self.accessor(as_index(position_index)?)?;
        if positions.component != COMPONENT_FLOAT {
            return Err(ConvertError::UnsupportedFeature("quantizedPositions"));
        }
        if positions.components != 3 {
            return Err(corrupt("positionAccessor"));
        }
        let vertex_count = positions.count;

        let indices = match primitive.get("indices") {
            None => None,
            Some(raw) => {
                let accessor = self.accessor(as_index(raw)?)?;
                let supported = matches!(
                    accessor.component,
                    COMPONENT_UNSIGNED_BYTE | COMPONENT_UNSIGNED_SHORT | COMPONENT_UNSIGNED_INT
                );
                if !supported || accessor.components != 1 {
                    return Err(corrupt("indexAccessor"));
                }
                Some(accessor)
            }
        };
        let corner_count = indices.as_ref().map_or(vertex_count, |a| a.count);
        let triangle_count = if mode == MODE_TRIANGLES {
            corner_count / 3
        } else {
            corner_count.saturating_sub(2)
        };
        if triangle_count == 0 {
            return Ok(());
        }

        // Limits are enforced on the running totals BEFORE reserving, so an
        // instanced scene cannot multiply a small file into a huge allocation.
        let base = self.positions.len();
        let total_vertices = (base as u64)
            .checked_add(vertex_count as u64)
            .ok_or(ConvertError::LimitExceeded("vertices"))?;
        if total_vertices > vertex_cap(self.limits) {
            return Err(ConvertError::LimitExceeded("vertices"));
        }
        let total_triangles = (self.triangles.len() as u64)
            .checked_add(triangle_count as u64)
            .ok_or(ConvertError::LimitExceeded("triangles"))?;
        if total_triangles > self.limits.max_triangles {
            return Err(ConvertError::LimitExceeded("triangles"));
        }
        let base = u32::try_from(base).map_err(|_| ConvertError::LimitExceeded("vertices"))?;

        let normals = match attributes.get("NORMAL") {
            None => None,
            Some(raw) => {
                let accessor = self.accessor(as_index(raw)?)?;
                if accessor.count != vertex_count {
                    return Err(corrupt("attributeCountMismatch"));
                }
                (accessor.component == COMPONENT_FLOAT && accessor.components == 3)
                    .then_some(accessor)
            }
        };
        let uvs = match attributes.get("TEXCOORD_0") {
            None => None,
            Some(raw) => {
                let accessor = self.accessor(as_index(raw)?)?;
                if accessor.count != vertex_count {
                    return Err(corrupt("attributeCountMismatch"));
                }
                let decodable = match accessor.component {
                    COMPONENT_FLOAT => true,
                    COMPONENT_UNSIGNED_BYTE | COMPONENT_UNSIGNED_SHORT => accessor.normalized,
                    _ => false,
                };
                (decodable && accessor.components == 2).then_some(accessor)
            }
        };
        // An attribute present but in an encoding this baseline does not
        // decode still counts as "the source had it", so it is reported.
        self.any_normals |= attributes.contains_key("NORMAL");
        self.any_uvs |= attributes.contains_key("TEXCOORD_0");

        self.positions.reserve(vertex_count);
        for element in 0..vertex_count {
            let mut point = [0.0f32; 3];
            for (component, slot) in point.iter_mut().enumerate() {
                *slot = positions
                    .float(element, component)
                    .ok_or(corrupt("accessorRange"))?;
            }
            self.positions.push(placement.point(point));
        }

        match normals {
            Some(accessor) if self.all_normals => {
                self.normals.reserve(vertex_count);
                for element in 0..vertex_count {
                    let mut normal = [0.0f32; 3];
                    for (component, slot) in normal.iter_mut().enumerate() {
                        *slot = accessor
                            .float(element, component)
                            .ok_or(corrupt("accessorRange"))?;
                    }
                    self.normals.push(placement.normal(normal));
                }
            }
            Some(_) => {}
            None => {
                self.all_normals = false;
                self.normals = Vec::new();
            }
        }

        match uvs {
            Some(accessor) if self.all_uvs => {
                self.uvs.reserve(vertex_count);
                for element in 0..vertex_count {
                    let mut uv = [0.0f32; 2];
                    for (component, slot) in uv.iter_mut().enumerate() {
                        *slot = match accessor.component {
                            COMPONENT_FLOAT => accessor.float(element, component),
                            COMPONENT_UNSIGNED_BYTE => accessor
                                .unsigned(element, component)
                                .map(|raw| raw as f32 / 255.0),
                            _ => accessor
                                .unsigned(element, component)
                                .map(|raw| raw as f32 / 65535.0),
                        }
                        .ok_or(corrupt("accessorRange"))?;
                    }
                    self.uvs.push(uv);
                }
            }
            Some(_) => {}
            None => {
                self.all_uvs = false;
                self.uvs = Vec::new();
            }
        }

        let corner = |position: usize| -> Result<u32, ConvertError> {
            let local = match &indices {
                Some(accessor) => accessor
                    .unsigned(position, 0)
                    .ok_or(corrupt("accessorRange"))?,
                None => u32::try_from(position).map_err(|_| corrupt("indexOutOfRange"))?,
            };
            if (local as usize) >= vertex_count {
                return Err(corrupt("indexOutOfRange"));
            }
            base.checked_add(local).ok_or(corrupt("indexOutOfRange"))
        };
        self.triangles.reserve(triangle_count);
        for triangle in 0..triangle_count {
            let (first, second, third) = match mode {
                MODE_TRIANGLES => (triangle * 3, triangle * 3 + 1, triangle * 3 + 2),
                MODE_TRIANGLE_STRIP if triangle % 2 == 0 => (triangle, triangle + 1, triangle + 2),
                MODE_TRIANGLE_STRIP => (triangle, triangle + 2, triangle + 1),
                _ => (triangle + 1, triangle + 2, 0),
            };
            let (a, b, c) = (corner(first)?, corner(second)?, corner(third)?);
            self.triangles.push(if placement.flip_winding {
                [a, c, b]
            } else {
                [a, b, c]
            });
        }
        Ok(())
    }
}

/// Map `extensionsRequired` onto a refusal when the extension changes how
/// geometry is decoded. Appearance-only extensions are safe to ignore for a
/// geometry-only conversion; anything unrecognised is refused, because a
/// required extension this reader does not know may redefine the mesh data.
fn check_required_extensions(document: &Value) -> Result<(), ConvertError> {
    const APPEARANCE_ONLY_PREFIXES: [&str; 6] = [
        "KHR_materials_",
        "KHR_texture_",
        "EXT_texture_",
        "KHR_lights_punctual",
        "KHR_xmp_json_ld",
        "KHR_animation_pointer",
    ];
    for extension in array(document, "extensionsRequired")? {
        let name = extension.as_str().ok_or(corrupt("gltfSchema"))?;
        let feature = match name {
            "KHR_draco_mesh_compression" => "draco",
            "EXT_meshopt_compression" => "meshopt",
            "KHR_mesh_quantization" => "quantizedPositions",
            _ if APPEARANCE_ONLY_PREFIXES
                .iter()
                .any(|prefix| name.starts_with(prefix)) =>
            {
                continue
            }
            _ => "requiredExtension",
        };
        return Err(ConvertError::UnsupportedFeature(feature));
    }
    Ok(())
}

/// Roots of the default scene: `scene`, else scene 0, else every node that is
/// nobody's child.
fn root_nodes(document: &Value, nodes: &[Value]) -> Result<Vec<usize>, ConvertError> {
    let scenes = array(document, "scenes")?;
    let scene = match index_field(document, "scene")? {
        Some(index) => Some(scenes.get(index).ok_or(corrupt("sceneIndex"))?),
        None => scenes.first(),
    };
    if let Some(scene) = scene {
        return array(scene, "nodes")?.iter().map(as_index).collect();
    }

    let mut is_child = vec![false; nodes.len()];
    for node in nodes {
        for child in array(node, "children")? {
            if let Some(slot) = is_child.get_mut(as_index(child)?) {
                *slot = true;
            }
        }
    }
    Ok(is_child
        .iter()
        .enumerate()
        .filter(|(_, &child)| !child)
        .map(|(index, _)| index)
        .collect())
}

/// Parse a GLB whose full contents are `bytes`, read from `file`.
///
/// `file` is the handle `bytes` was read from; it is used only for the shared
/// container validation. If the two disagree the file changed mid-read.
pub(super) fn parse(
    file: &mut File,
    bytes: &[u8],
    limits: &ConvertLimits,
) -> Result<Parsed, ConvertError> {
    let layout = glb::read_layout(file).map_err(map_glb_error)?;
    if layout.declared_len != bytes.len() as u64 {
        return Err(ConvertError::SourceChanged);
    }
    // glTF requires the JSON chunk to be first. Tie the validated layout to
    // the hashed in-memory bytes so exactly the hashed bytes are parsed.
    if read_u32(bytes, 16) != Some(glb::JSON_CHUNK) {
        return Err(corrupt("jsonChunkNotFirst"));
    }
    let json_end = 20usize
        .checked_add(layout.json.len())
        .ok_or(corrupt("glbTruncated"))?;
    if bytes.get(20..json_end) != Some(layout.json.as_slice()) {
        return Err(ConvertError::SourceChanged);
    }
    let document = glb::parse_json(&layout).map_err(map_glb_error)?;
    if !document.is_object() {
        return Err(corrupt("gltfSchema"));
    }

    check_required_extensions(&document)?;

    let buffers = array(&document, "buffers")?;
    if buffers.iter().any(|buffer| buffer.get("uri").is_some()) {
        return Err(ConvertError::UnsupportedFeature("externalBuffer"));
    }
    let chunk: &[u8] = match &layout.bin {
        None => &[],
        Some(range) => {
            let start = usize::try_from(range.start).map_err(|_| corrupt("glbTruncated"))?;
            let end = usize::try_from(range.end).map_err(|_| corrupt("glbTruncated"))?;
            bytes.get(start..end).ok_or(corrupt("glbTruncated"))?
        }
    };
    // The buffer may be shorter than its (padded) chunk, never longer.
    let bin = match buffers.first() {
        None => chunk,
        Some(buffer) => {
            let declared = index_field(buffer, "byteLength")?.ok_or(corrupt("bufferLength"))?;
            chunk.get(..declared).ok_or(corrupt("bufferLength"))?
        }
    };

    let mut dropped = BTreeSet::new();
    for (key, label) in [
        ("materials", "materials"),
        ("textures", "textures"),
        ("images", "textures"),
        ("skins", "skins"),
        ("animations", "animations"),
        ("cameras", "cameras"),
    ] {
        if non_empty(&document, key) {
            dropped.insert(label);
        }
    }

    let nodes = array(&document, "nodes")?;
    let mut baker = Baker {
        bin,
        buffer_views: array(&document, "bufferViews")?,
        accessors: array(&document, "accessors")?,
        meshes: array(&document, "meshes")?,
        nodes,
        limits,
        positions: Vec::new(),
        normals: Vec::new(),
        uvs: Vec::new(),
        triangles: Vec::new(),
        all_normals: true,
        all_uvs: true,
        any_normals: false,
        any_uvs: false,
        dropped,
        node_visits: 0,
        primitive_visits: 0,
    };
    let mut ancestors = Vec::with_capacity(MAX_NODE_DEPTH);
    for root in root_nodes(&document, nodes)? {
        baker.visit(root, &IDENTITY, &mut ancestors)?;
    }

    let keep_normals = baker.all_normals && baker.any_normals;
    let keep_uvs = baker.all_uvs && baker.any_uvs;
    if baker.any_normals && !keep_normals {
        baker.dropped.insert("normals");
    }
    if baker.any_uvs && !keep_uvs {
        baker.dropped.insert("uvs");
    }
    Ok(Parsed {
        mesh: Mesh {
            positions: baker.positions,
            normals: keep_normals.then_some(baker.normals),
            uvs: keep_uvs.then_some(baker.uvs),
            triangles: baker.triangles,
        },
        dropped: baker.dropped,
    })
}
