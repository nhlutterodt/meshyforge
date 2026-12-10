//! The in-memory triangle mesh every reader produces and every writer
//! consumes, plus the validation that stands between the two.

use super::{ConvertError, ConvertLimits};
use std::collections::BTreeSet;

/// Axis-aligned bounding box as `(min, max)`.
pub(super) type Bounds = ([f32; 3], [f32; 3]);

/// Indexed triangle mesh. UVs use the glTF convention (V origin top-left).
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Mesh {
    pub positions: Vec<[f32; 3]>,
    /// One per position when present.
    pub normals: Option<Vec<[f32; 3]>>,
    /// One per position when present.
    pub uvs: Option<Vec<[f32; 2]>>,
    pub triangles: Vec<[u32; 3]>,
}

/// A parsed source: the mesh plus what the reader had to leave behind.
#[derive(Debug)]
pub(super) struct Parsed {
    pub mesh: Mesh,
    pub dropped: BTreeSet<&'static str>,
}

/// The vertex ceiling actually enforceable: indices are `u32`.
pub(super) fn vertex_cap(limits: &ConvertLimits) -> u64 {
    limits.max_vertices.min(u64::from(u32::MAX))
}

impl Mesh {
    /// Reject anything a writer could not serialize faithfully.
    pub fn validate(&self, limits: &ConvertLimits) -> Result<(), ConvertError> {
        if self.triangles.is_empty() {
            return Err(ConvertError::EmptyMesh);
        }
        let vertex_count = self.positions.len();
        if vertex_count as u64 > vertex_cap(limits) {
            return Err(ConvertError::LimitExceeded("vertices"));
        }
        if self.triangles.len() as u64 > limits.max_triangles {
            return Err(ConvertError::LimitExceeded("triangles"));
        }
        if self
            .normals
            .as_ref()
            .is_some_and(|normals| normals.len() != vertex_count)
            || self
                .uvs
                .as_ref()
                .is_some_and(|uvs| uvs.len() != vertex_count)
        {
            return Err(ConvertError::SourceCorrupt("attributeCountMismatch"));
        }

        let non_finite = ConvertError::SourceCorrupt("nonFiniteValue");
        if !self.positions.iter().flatten().all(|v| v.is_finite()) {
            return Err(non_finite);
        }
        if let Some(normals) = &self.normals {
            if !normals.iter().flatten().all(|v| v.is_finite()) {
                return Err(non_finite);
            }
        }
        if let Some(uvs) = &self.uvs {
            if !uvs.iter().flatten().all(|v| v.is_finite()) {
                return Err(non_finite);
            }
        }

        if !self
            .triangles
            .iter()
            .flatten()
            .all(|&index| (index as usize) < vertex_count)
        {
            return Err(ConvertError::SourceCorrupt("indexOutOfRange"));
        }
        Ok(())
    }

    /// Remove vertices no triangle references, preserving order. Out-of-range
    /// indices are left alone (and are rejected by [`Mesh::validate`]).
    pub fn compact(&mut self) {
        let mut used = vec![false; self.positions.len()];
        for &index in self.triangles.iter().flatten() {
            if let Some(slot) = used.get_mut(index as usize) {
                *slot = true;
            }
        }
        if used.iter().all(|&flag| flag) {
            return;
        }

        let mut remap = vec![u32::MAX; used.len()];
        let mut next: u32 = 0;
        for (slot, &flag) in remap.iter_mut().zip(&used) {
            if flag {
                *slot = next;
                next = next.saturating_add(1);
            }
        }

        self.positions = keep_used(&self.positions, &used);
        if let Some(normals) = &mut self.normals {
            *normals = keep_used(normals, &used);
        }
        if let Some(uvs) = &mut self.uvs {
            *uvs = keep_used(uvs, &used);
        }
        for index in self.triangles.iter_mut().flatten() {
            if let Some(&mapped) = remap.get(*index as usize) {
                *index = mapped;
            }
        }
    }

    /// Bounding box over every stored position, or `None` for no vertices.
    pub fn bounds(&self) -> Option<Bounds> {
        let mut iter = self.positions.iter();
        let first = *iter.next()?;
        let mut min = first;
        let mut max = first;
        for position in iter {
            for axis in 0..3 {
                if position[axis] < min[axis] {
                    min[axis] = position[axis];
                }
                if position[axis] > max[axis] {
                    max[axis] = position[axis];
                }
            }
        }
        Some((min, max))
    }
}

fn keep_used<T: Copy>(values: &[T], used: &[bool]) -> Vec<T> {
    values
        .iter()
        .zip(used)
        .filter(|(_, &flag)| flag)
        .map(|(&value, _)| value)
        .collect()
}
