//! Wavefront OBJ reader and writer (geometry statements only).
//!
//! The mesh IR keeps UVs in glTF's convention (V origin top-left); OBJ's is
//! bottom-left, so `v' = 1 - v` is applied on both read and write.

use super::mesh::{vertex_cap, Mesh, Parsed};
use super::{ConvertError, ConvertLimits};
use std::collections::{BTreeSet, HashMap};
use std::io::Write;

/// One face corner after index resolution: position, texcoord, normal.
type Corner = (u32, Option<u32>, Option<u32>);

const OVER_VERTICES: ConvertError = ConvertError::LimitExceeded("vertices");
const OUT_OF_RANGE: ConvertError = ConvertError::SourceCorrupt("faceIndexOutOfRange");

fn corrupt(reason: &'static str) -> ConvertError {
    ConvertError::SourceCorrupt(reason)
}

/// True when `bytes` plausibly are an OBJ: text (no NUL) with a `v ` line.
pub(super) fn sniff(bytes: &[u8]) -> bool {
    if bytes.starts_with(b"glTF") || bytes.contains(&0) {
        return false;
    }
    bytes.split(|&b| b == b'\n').any(|line| {
        let mut rest = line.iter().skip_while(|b| **b == b' ' || **b == b'\t');
        rest.next() == Some(&b'v') && matches!(rest.next(), Some(b' ' | b'\t'))
    })
}

/// Parse up to `N` leading floats; `None` if fewer than `required` parse.
/// Missing trailing values stay `0.0`.
fn floats<'t, const N: usize>(
    tokens: impl Iterator<Item = &'t str>,
    required: usize,
) -> Option<([f32; N], usize)> {
    let mut out = [0.0f32; N];
    let mut count = 0;
    for (slot, token) in out.iter_mut().zip(tokens) {
        // Stop at the first non-number (e.g. a trailing comment).
        let Ok(value) = token.parse() else {
            break;
        };
        *slot = value;
        count += 1;
    }
    (count >= required).then_some((out, count))
}

/// Resolve a 1-based (or negative, relative) OBJ index against `count`.
fn resolve(raw: i64, count: usize) -> Option<u32> {
    let count = i64::try_from(count).ok()?;
    let zero_based = match raw {
        0 => return None,
        positive if positive > 0 => positive.checked_sub(1)?,
        negative => count.checked_add(negative)?,
    };
    if zero_based < 0 || zero_based >= count {
        return None;
    }
    u32::try_from(zero_based).ok()
}

/// Parse one face corner: `v`, `v/vt`, `v//vn` or `v/vt/vn`.
fn parse_corner(
    token: &str,
    positions: usize,
    texcoords: usize,
    normals: usize,
) -> Result<Corner, ConvertError> {
    let mut parts = token.split('/');
    let mut field = |count: usize, required: bool| -> Result<Option<u32>, ConvertError> {
        match parts.next() {
            None | Some("") if required => Err(corrupt("objFace")),
            None | Some("") => Ok(None),
            Some(text) => {
                let raw: i64 = text.parse().map_err(|_| corrupt("objFace"))?;
                resolve(raw, count).map(Some).ok_or(OUT_OF_RANGE)
            }
        }
    };
    let position = field(positions, true)?.ok_or(corrupt("objFace"))?;
    let texcoord = field(texcoords, false)?;
    let normal = field(normals, false)?;
    if parts.next().is_some() {
        return Err(corrupt("objFace"));
    }
    Ok((position, texcoord, normal))
}

/// Parse OBJ text into a unified-vertex triangle mesh.
pub(super) fn parse(bytes: &[u8], limits: &ConvertLimits) -> Result<Parsed, ConvertError> {
    let vertex_cap = usize::try_from(vertex_cap(limits)).unwrap_or(usize::MAX);
    let triangle_cap = usize::try_from(limits.max_triangles).unwrap_or(usize::MAX);

    let mut raw_positions: Vec<[f32; 3]> = Vec::new();
    let mut raw_texcoords: Vec<[f32; 2]> = Vec::new();
    let mut raw_normals: Vec<[f32; 3]> = Vec::new();
    // Look-ups only: output order comes from `corners`, in first-seen order.
    let mut seen: HashMap<Corner, u32> = HashMap::new();
    let mut corners: Vec<Corner> = Vec::new();
    let mut triangles: Vec<[u32; 3]> = Vec::new();
    let mut face: Vec<u32> = Vec::new();
    let mut corners_with_texcoord: u64 = 0;
    let mut corners_with_normal: u64 = 0;
    let mut corner_total: u64 = 0;
    let mut dropped = BTreeSet::new();

    for line in bytes.split(|&b| b == b'\n') {
        let text = String::from_utf8_lossy(line);
        let mut tokens = text.split_whitespace();
        let Some(keyword) = tokens.next() else {
            continue;
        };
        match keyword {
            "v" => {
                let (values, count) = floats::<6>(tokens, 3).ok_or(corrupt("objVertex"))?;
                if count >= 6 {
                    dropped.insert("vertexColors");
                }
                if raw_positions.len() >= vertex_cap {
                    return Err(OVER_VERTICES);
                }
                raw_positions.push([values[0], values[1], values[2]]);
            }
            "vt" => {
                let (values, _) = floats::<2>(tokens, 1).ok_or(corrupt("objTexcoord"))?;
                if raw_texcoords.len() >= vertex_cap {
                    return Err(OVER_VERTICES);
                }
                raw_texcoords.push([values[0], 1.0 - values[1]]);
            }
            "vn" => {
                let (values, _) = floats::<3>(tokens, 3).ok_or(corrupt("objNormal"))?;
                if raw_normals.len() >= vertex_cap {
                    return Err(OVER_VERTICES);
                }
                raw_normals.push(values);
            }
            "f" => {
                face.clear();
                for token in tokens {
                    let corner = parse_corner(
                        token,
                        raw_positions.len(),
                        raw_texcoords.len(),
                        raw_normals.len(),
                    )?;
                    corner_total += 1;
                    corners_with_texcoord += u64::from(corner.1.is_some());
                    corners_with_normal += u64::from(corner.2.is_some());
                    let index = match seen.get(&corner) {
                        Some(&index) => index,
                        None => {
                            if corners.len() >= vertex_cap {
                                return Err(OVER_VERTICES);
                            }
                            let index = u32::try_from(corners.len()).map_err(|_| OVER_VERTICES)?;
                            seen.insert(corner, index);
                            corners.push(corner);
                            index
                        }
                    };
                    face.push(index);
                }
                let Some((&anchor, rest)) = face.split_first() else {
                    return Err(corrupt("objFace"));
                };
                if rest.len() < 2 {
                    return Err(corrupt("objFace"));
                }
                // Fan triangulation: (0, i, i + 1).
                for pair in rest.windows(2) {
                    if let [second, third] = *pair {
                        if triangles.len() >= triangle_cap {
                            return Err(ConvertError::LimitExceeded("triangles"));
                        }
                        triangles.push([anchor, second, third]);
                    }
                }
            }
            "usemtl" | "mtllib" => {
                dropped.insert("materials");
            }
            "l" | "p" => {
                dropped.insert("nonTriangleGeometry");
            }
            _ => {}
        }
    }

    // An attribute survives only if EVERY corner carried it.
    let keep_texcoords = corner_total > 0 && corners_with_texcoord == corner_total;
    let keep_normals = corner_total > 0 && corners_with_normal == corner_total;
    if corners_with_texcoord > 0 && !keep_texcoords {
        dropped.insert("uvs");
    }
    if corners_with_normal > 0 && !keep_normals {
        dropped.insert("normals");
    }

    let mut positions = Vec::with_capacity(corners.len());
    let mut uvs = keep_texcoords.then(|| Vec::with_capacity(corners.len()));
    let mut normals = keep_normals.then(|| Vec::with_capacity(corners.len()));
    for &(position, texcoord, normal) in &corners {
        positions.push(*raw_positions.get(position as usize).ok_or(OUT_OF_RANGE)?);
        if let Some(uvs) = &mut uvs {
            let index = texcoord.ok_or(OUT_OF_RANGE)?;
            uvs.push(*raw_texcoords.get(index as usize).ok_or(OUT_OF_RANGE)?);
        }
        if let Some(normals) = &mut normals {
            let index = normal.ok_or(OUT_OF_RANGE)?;
            normals.push(*raw_normals.get(index as usize).ok_or(OUT_OF_RANGE)?);
        }
    }

    Ok(Parsed {
        mesh: Mesh {
            positions,
            normals,
            uvs,
            triangles,
        },
        dropped,
    })
}

/// Serialize `mesh` as OBJ text with `\n` line endings.
///
/// Floats use Rust's shortest round-trip formatting, which is deterministic
/// and parses back to the identical `f32`.
pub(super) fn write(mesh: &Mesh, out: &mut impl Write) -> Result<(), ConvertError> {
    let failed = |_| ConvertError::WriteFailed;
    out.write_all(b"# MeshyForge local converter (geometry only)\n")
        .map_err(failed)?;
    for [x, y, z] in &mesh.positions {
        writeln!(out, "v {x} {y} {z}").map_err(failed)?;
    }
    if let Some(uvs) = &mesh.uvs {
        for [u, v] in uvs {
            writeln!(out, "vt {u} {}", 1.0 - v).map_err(failed)?;
        }
    }
    if let Some(normals) = &mesh.normals {
        for [x, y, z] in normals {
            writeln!(out, "vn {x} {y} {z}").map_err(failed)?;
        }
    }
    let (has_uvs, has_normals) = (mesh.uvs.is_some(), mesh.normals.is_some());
    for triangle in &mesh.triangles {
        out.write_all(b"f").map_err(failed)?;
        for index in triangle {
            // OBJ indices are 1-based; widen first so u32::MAX cannot overflow.
            let i = u64::from(*index) + 1;
            match (has_uvs, has_normals) {
                (false, false) => write!(out, " {i}"),
                (true, false) => write!(out, " {i}/{i}"),
                (false, true) => write!(out, " {i}//{i}"),
                (true, true) => write!(out, " {i}/{i}/{i}"),
            }
            .map_err(failed)?;
        }
        out.write_all(b"\n").map_err(failed)?;
    }
    Ok(())
}
