//! STL reader (binary and ASCII) and binary writer.
//!
//! STL stores three loose corners per facet; the reader welds bit-identical
//! positions into shared vertices in first-seen order. Stored facet normals
//! are ignored on read and recomputed from geometry on write.

use super::mesh::{vertex_cap, Mesh, Parsed};
use super::{read_f32, read_u32, ConvertError, ConvertLimits};
use std::collections::{BTreeSet, HashMap};
use std::io::Write;

const HEADER_LEN: usize = 80;
const PREFIX_LEN: usize = 84;
const RECORD_LEN: usize = 50;
/// Must not begin with `solid`, or readers mistake the file for ASCII.
const HEADER_TEXT: &[u8] = b"MeshyForge STL";

fn corrupt(reason: &'static str) -> ConvertError {
    ConvertError::SourceCorrupt(reason)
}

/// Binary STL is recognised by its length alone: exactly `84 + 50 * n` bytes
/// for the facet count `n` it declares.
pub(super) fn is_binary(bytes: &[u8]) -> bool {
    read_u32(bytes, HEADER_LEN)
        .and_then(|count| {
            u64::from(count)
                .checked_mul(RECORD_LEN as u64)?
                .checked_add(PREFIX_LEN as u64)
        })
        .is_some_and(|expected| expected == bytes.len() as u64)
}

/// ASCII STL starts (after whitespace) with `solid` and contains `facet`.
pub(super) fn is_ascii(bytes: &[u8]) -> bool {
    let start = bytes
        .iter()
        .position(|b| !b.is_ascii_whitespace())
        .unwrap_or(bytes.len());
    bytes.get(start..).is_some_and(|rest| {
        rest.starts_with(b"solid") && rest.windows(5).any(|window| window == b"facet")
    })
}

/// True when `bytes` are a binary or ASCII STL (and not a GLB).
pub(super) fn sniff(bytes: &[u8]) -> bool {
    !bytes.starts_with(b"glTF") && (is_binary(bytes) || is_ascii(bytes))
}

/// Welds bit-identical positions into shared vertices, first-seen order.
struct Welder {
    /// Look-ups only: vertex order comes from `positions`.
    seen: HashMap<[u32; 3], u32>,
    positions: Vec<[f32; 3]>,
    triangles: Vec<[u32; 3]>,
    vertex_cap: usize,
    triangle_cap: usize,
}

impl Welder {
    fn new(limits: &ConvertLimits) -> Self {
        Self {
            seen: HashMap::new(),
            positions: Vec::new(),
            triangles: Vec::new(),
            vertex_cap: usize::try_from(vertex_cap(limits)).unwrap_or(usize::MAX),
            triangle_cap: usize::try_from(limits.max_triangles).unwrap_or(usize::MAX),
        }
    }

    fn vertex(&mut self, position: [f32; 3]) -> Result<u32, ConvertError> {
        // -0.0 and 0.0 are the same point.
        let position = position.map(|c| if c == 0.0 { 0.0 } else { c });
        let key = position.map(f32::to_bits);
        if let Some(&index) = self.seen.get(&key) {
            return Ok(index);
        }
        if self.positions.len() >= self.vertex_cap {
            return Err(ConvertError::LimitExceeded("vertices"));
        }
        let index = u32::try_from(self.positions.len())
            .map_err(|_| ConvertError::LimitExceeded("vertices"))?;
        self.seen.insert(key, index);
        self.positions.push(position);
        Ok(index)
    }

    fn triangle(&mut self, corners: [[f32; 3]; 3]) -> Result<(), ConvertError> {
        if self.triangles.len() >= self.triangle_cap {
            return Err(ConvertError::LimitExceeded("triangles"));
        }
        let [a, b, c] = corners;
        let triangle = [self.vertex(a)?, self.vertex(b)?, self.vertex(c)?];
        self.triangles.push(triangle);
        Ok(())
    }

    fn finish(self) -> Parsed {
        Parsed {
            mesh: Mesh {
                positions: self.positions,
                normals: None,
                uvs: None,
                triangles: self.triangles,
            },
            dropped: BTreeSet::new(),
        }
    }
}

fn parse_binary(bytes: &[u8], limits: &ConvertLimits) -> Result<Parsed, ConvertError> {
    let records = bytes.get(PREFIX_LEN..).ok_or(corrupt("stlTruncated"))?;
    let mut welder = Welder::new(limits);
    // The facet count is implied by the real byte length (see `is_binary`);
    // nothing is pre-allocated from the declared count.
    for record in records.chunks_exact(RECORD_LEN) {
        let mut corners = [[0.0f32; 3]; 3];
        for (corner_index, corner) in corners.iter_mut().enumerate() {
            for (axis, slot) in corner.iter_mut().enumerate() {
                // 12 bytes of stored normal, then three 12-byte corners.
                let at = 12 + corner_index * 12 + axis * 4;
                *slot = read_f32(record, at).ok_or(corrupt("stlTruncated"))?;
            }
        }
        welder.triangle(corners)?;
    }
    Ok(welder.finish())
}

/// Whitespace-separated tokens, with optional awareness of line ends.
struct Tokens<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl<'a> Tokens<'a> {
    /// The next token. With `same_line`, returns `None` if a line break comes
    /// first (the break is consumed).
    fn take(&mut self, same_line: bool) -> Option<&'a [u8]> {
        while let Some(&byte) = self.bytes.get(self.at) {
            if !byte.is_ascii_whitespace() {
                break;
            }
            self.at += 1;
            if same_line && (byte == b'\n' || byte == b'\r') {
                return None;
            }
        }
        let start = self.at;
        while let Some(&byte) = self.bytes.get(self.at) {
            if byte.is_ascii_whitespace() {
                break;
            }
            self.at += 1;
        }
        if start == self.at {
            None
        } else {
            self.bytes.get(start..self.at)
        }
    }

    fn float(&mut self) -> Option<f32> {
        std::str::from_utf8(self.take(false)?).ok()?.parse().ok()
    }
}

fn parse_ascii(bytes: &[u8], limits: &ConvertLimits) -> Result<Parsed, ConvertError> {
    let mut tokens = Tokens { bytes, at: 0 };
    let mut welder = Welder::new(limits);
    // Corners collected for the facet currently open, if any.
    let mut facet: Option<([[f32; 3]; 3], usize)> = None;

    while let Some(token) = tokens.take(false) {
        match token {
            b"solid" | b"endsolid" => {
                // The rest of the line is a free-form name; skip it. A `facet`
                // on the same line still opens a facet (single-line files).
                while let Some(name_part) = tokens.take(true) {
                    if name_part == b"facet" {
                        facet = Some(([[0.0; 3]; 3], 0));
                        break;
                    }
                }
            }
            b"facet" => facet = Some(([[0.0; 3]; 3], 0)),
            b"vertex" => {
                let mut position = [0.0f32; 3];
                for slot in &mut position {
                    *slot = tokens.float().ok_or(corrupt("stlVertex"))?;
                }
                let (corners, count) = facet.as_mut().ok_or(corrupt("stlFacet"))?;
                *corners.get_mut(*count).ok_or(corrupt("stlFacet"))? = position;
                *count += 1;
            }
            b"endfacet" => match facet.take() {
                Some((corners, 3)) => welder.triangle(corners)?,
                _ => return Err(corrupt("stlFacet")),
            },
            _ => {}
        }
    }
    if facet.is_some() {
        return Err(corrupt("stlTruncated"));
    }
    Ok(welder.finish())
}

/// Parse a binary or ASCII STL.
pub(super) fn parse(bytes: &[u8], limits: &ConvertLimits) -> Result<Parsed, ConvertError> {
    if is_binary(bytes) {
        parse_binary(bytes, limits)
    } else if is_ascii(bytes) {
        parse_ascii(bytes, limits)
    } else {
        Err(ConvertError::SourceFormatMismatch)
    }
}

/// Unit facet normal from geometry; the zero vector for a degenerate facet.
fn facet_normal(a: [f32; 3], b: [f32; 3], c: [f32; 3]) -> [f32; 3] {
    let [a, b, c] = [a, b, c].map(|p| p.map(f64::from));
    let u = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
    let v = [c[0] - a[0], c[1] - a[1], c[2] - a[2]];
    let cross = [
        u[1] * v[2] - u[2] * v[1],
        u[2] * v[0] - u[0] * v[2],
        u[0] * v[1] - u[1] * v[0],
    ];
    let length = cross.iter().map(|x| x * x).sum::<f64>().sqrt();
    if length > 0.0 && length.is_finite() {
        cross.map(|x| (x / length) as f32)
    } else {
        [0.0; 3]
    }
}

/// Serialize `mesh` as binary STL. The exact size is checked against
/// `max_output_bytes` before a byte is written.
pub(super) fn write(
    mesh: &Mesh,
    max_output_bytes: u64,
    out: &mut impl Write,
) -> Result<(), ConvertError> {
    let failed = |_| ConvertError::WriteFailed;
    let count = u32::try_from(mesh.triangles.len())
        .map_err(|_| ConvertError::LimitExceeded("triangles"))?;
    let total = u64::from(count) * RECORD_LEN as u64 + PREFIX_LEN as u64;
    if total > max_output_bytes {
        return Err(ConvertError::LimitExceeded("outputBytes"));
    }

    let mut header = [0u8; HEADER_LEN];
    for (slot, byte) in header.iter_mut().zip(HEADER_TEXT) {
        *slot = *byte;
    }
    out.write_all(&header).map_err(failed)?;
    out.write_all(&count.to_le_bytes()).map_err(failed)?;

    for triangle in &mesh.triangles {
        let mut corners = [[0.0f32; 3]; 3];
        for (corner, index) in corners.iter_mut().zip(triangle) {
            *corner = *mesh
                .positions
                .get(*index as usize)
                .ok_or(ConvertError::WriteFailed)?;
        }
        let [a, b, c] = corners;
        let mut record = [0u8; RECORD_LEN];
        let values = facet_normal(a, b, c)
            .into_iter()
            .chain(corners.into_iter().flatten());
        for (chunk, value) in record.chunks_exact_mut(4).zip(values) {
            chunk.copy_from_slice(&value.to_le_bytes());
        }
        // The trailing two bytes are the attribute byte count: always zero.
        out.write_all(&record).map_err(failed)?;
    }
    Ok(())
}
