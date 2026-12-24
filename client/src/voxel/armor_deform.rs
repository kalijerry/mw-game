//! Dirty `16³` vehicle chunk local armor deformation rebuild helpers.
//!
//! Splits only quads overlapping cells with significant plastic denting or shifted
//! normals into crisp sloped sub-triangles mapped onto the existing `turned_normal`
//! table (`8..=247`) and [`flags::FINE_UV`]. Intact faces remain flat and keep full
//! greedy merging. Does **not** alter the 20-byte `ChunkVertex` layout or 6-bit `flags`.

mod emit;

use self::emit::{
    axis_bounds, emit_deformed_cell, emit_flat_strip, has_nonzero_normal, is_int_span,
    push_raw_quad, sanitize_signed, span_axes,
};
use crate::voxel::mesh::{ChunkMesh, MeshPart};
use crate::voxel::vertex::{
    flags, turned_normal, ChunkVertex, FINE_UV_STEPS, NORMALS, RING_FIRST, TURNED_FIRST,
    TURNED_RINGS, TURNED_STEPS,
};
use crate::voxel::CHUNK;
use glam::Vec3;

/// Sparse plastic deformation input for one vehicle-local voxel cell.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ArmorFaceDeform {
    /// Vehicle-local cell coordinate `[x, y, z]`.
    pub local_cell: [i32; 3],
    /// Signed normalized dent depth in `-1.0..=1.0` (negative = inward dent, positive = bulge).
    pub dent: f32,
    /// Seam/surface damage severity in `0.0..=1.0`.
    pub damage: f32,
    /// Optional shifted unit outward normal; all zero derives slope from `dent`.
    pub normal_offset: [f32; 3],
}

impl Default for ArmorFaceDeform {
    fn default() -> Self {
        Self {
            local_cell: [0; 3],
            dent: 0.0,
            damage: 0.0,
            normal_offset: [0.0; 3],
        }
    }
}

impl ArmorFaceDeform {
    /// Returns whether this entry exceeds deformation thresholds or carries a shifted normal.
    #[must_use]
    pub fn has_significant_deform(&self, cfg: &ArmorDeformConfig) -> bool {
        let dent = sanitize_signed(self.dent);
        if dent.abs() >= cfg.min_dent.max(0.0) {
            return true;
        }
        has_nonzero_normal(self.normal_offset)
    }
}

/// Threshold and displacement settings for local armor surface rebuilding.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ArmorDeformConfig {
    /// Minimum absolute normalized `dent` required to split a greedy-merged quad.
    pub min_dent: f32,
    /// Maximum center displacement (in blocks) for `|dent| == 1.0`.
    pub max_inset: f32,
    /// Subtle bevel displacement factor applied when only `normal_offset` is active.
    pub normal_only_bevel: f32,
}

impl Default for ArmorDeformConfig {
    fn default() -> Self {
        Self {
            min_dent: 0.08,
            max_inset: 0.18,
            normal_only_bevel: 0.12,
        }
    }
}

/// Encodes face-local normalized UV coordinates in `1/32`-block [`flags::FINE_UV`] steps.
#[must_use]
pub fn encode_fine_uv(local_u: f32, local_v: f32) -> [u8; 2] {
    let q = |t: f32| {
        if t.is_finite() {
            (t * FINE_UV_STEPS).round().clamp(0.0, 255.0) as u8
        } else {
            0
        }
    };
    [q(local_u), q(local_v)]
}

/// Quantizes a sloped outward normal strictly into the `turned_normal` band (`8..=247`).
#[must_use]
pub fn quantize_sloped_normal(normal: Vec3) -> u8 {
    let dir = normal.normalize_or_zero();
    if dir.length_squared() < 0.25 {
        return TURNED_FIRST;
    }
    let code = turned_normal(dir);
    if (TURNED_FIRST..RING_FIRST).contains(&code) {
        return code;
    }
    let turn = dir.z.atan2(dir.x).rem_euclid(std::f32::consts::TAU) / std::f32::consts::TAU;
    let step = (turn * f32::from(TURNED_STEPS)).round() as u8 % TURNED_STEPS;
    let ring = ((dir.y.asin() / std::f32::consts::PI + 0.5) * f32::from(TURNED_RINGS)) as u8;
    (TURNED_FIRST + ring.min(TURNED_RINGS - 1) * TURNED_STEPS + step)
        .clamp(TURNED_FIRST, RING_FIRST - 1)
}

/// Rebuilds the opaque mesh of a dirty `16³` vehicle chunk using `deforms`.
///
/// Returns the number of deformed face instances emitted. When no cell crosses
/// `cfg.min_dent`, returns `0` immediately without allocating or touching greedy quads.
pub fn rebuild_dirty_armor_chunk(
    mesh: &mut ChunkMesh,
    deforms: &[ArmorFaceDeform],
    cfg: &ArmorDeformConfig,
) -> usize {
    let origin = mesh.key.map(|k| (k * i64::from(CHUNK)) as i32);
    deform_chunk_mesh(&mut mesh.opaque, origin, deforms, cfg)
}

/// Selectively splits greedy-merged quads in `part` that overlap significant entries in `deforms`.
///
/// Intact quads (and intact contiguous strips of partially affected quads) keep their
/// original axis-aligned normal (`0..6`) and whole-block UV coordinates.
pub fn deform_chunk_mesh(
    part: &mut MeshPart,
    chunk_origin: [i32; 3],
    deforms: &[ArmorFaceDeform],
    cfg: &ArmorDeformConfig,
) -> usize {
    if part.is_empty() || deforms.is_empty() {
        return 0;
    }
    let active: Vec<ArmorFaceDeform> = deforms
        .iter()
        .copied()
        .filter(|d| d.has_significant_deform(cfg))
        .collect();
    if active.is_empty() {
        return 0;
    }

    let mut out_verts = Vec::with_capacity(part.vertices.len());
    let mut out_idx = Vec::with_capacity(part.indices.len());
    let mut deformed_faces = 0usize;

    let mut cursor = 0usize;
    while cursor < part.indices.len() {
        let rem = part.indices.len() - cursor;
        if rem >= 6 {
            let tri = &part.indices[cursor..cursor + 6];
            if let Some(q) = extract_quad_indices(tri) {
                let verts = q.map(|i| part.vertices[i as usize]);
                let hit = try_deform_quad(
                    verts,
                    chunk_origin,
                    &active,
                    cfg,
                    &mut out_verts,
                    &mut out_idx,
                );
                if hit > 0 {
                    deformed_faces += hit;
                } else {
                    push_raw_quad(verts, &mut out_verts, &mut out_idx);
                }
                cursor += 6;
                continue;
            }
        }
        if rem >= 3 {
            let base = out_verts.len() as u32;
            for k in 0..3 {
                out_verts.push(part.vertices[part.indices[cursor + k] as usize]);
                out_idx.push(base + k as u32);
            }
            cursor += 3;
        } else {
            break;
        }
    }

    if deformed_faces > 0 {
        part.vertices = out_verts;
        part.indices = out_idx;
    }
    deformed_faces
}

fn extract_quad_indices(idx6: &[u32]) -> Option<[u32; 4]> {
    (idx6[0] == idx6[3] && idx6[2] == idx6[4]).then_some([idx6[0], idx6[1], idx6[2], idx6[5]])
}

fn try_deform_quad(
    quad: [ChunkVertex; 4],
    chunk_origin: [i32; 3],
    active: &[ArmorFaceDeform],
    cfg: &ArmorDeformConfig,
    out_verts: &mut Vec<ChunkVertex>,
    out_idx: &mut Vec<u32>,
) -> usize {
    let base = quad[0];
    let face = base.normal;
    if usize::from(face) >= NORMALS.len()
        || (base.flags & (flags::SWAY | flags::LIQUID)) != 0
        || flags::is_card(base.flags)
        || flags::is_flame(base.flags)
    {
        return 0;
    }
    let n = NORMALS[usize::from(face)];
    let n_axis = (0..3).find(|&i| n[i] != 0).unwrap_or(0);
    let (a_axis, b_axis) = span_axes(face);
    let plane = quad[0].pos[n_axis];
    if quad.iter().any(|v| (v.pos[n_axis] - plane).abs() > 1e-4) {
        return 0;
    }
    let (a_min, a_max) = axis_bounds(&quad, a_axis);
    let (b_min, b_max) = axis_bounds(&quad, b_axis);
    if !is_int_span(a_min, a_max) || !is_int_span(b_min, b_max) {
        return 0;
    }
    let (a0, a1) = (a_min.round() as i32, a_max.round() as i32);
    let (b0, b1) = (b_min.round() as i32, b_max.round() as i32);
    let owner_n = if n[n_axis] > 0 {
        (plane - 1.0).round() as i32
    } else {
        plane.round() as i32
    };
    let find_deform = |ca: i32, cb: i32| {
        let mut cell = [0i32; 3];
        cell[n_axis] = chunk_origin[n_axis] + owner_n;
        cell[a_axis] = chunk_origin[a_axis] + ca;
        cell[b_axis] = chunk_origin[b_axis] + cb;
        active.iter().copied().find(|d| d.local_cell == cell)
    };
    if !(b0..b1).any(|cb| (a0..a1).any(|ca| find_deform(ca, cb).is_some())) {
        return 0;
    }

    let axis_n = Vec3::new(n[0] as f32, n[1] as f32, n[2] as f32);
    let frame = emit::FaceFrame {
        base,
        n_axis,
        plane,
        a_axis,
        b_axis,
        axis_n,
    };
    let mut hits = 0usize;
    for cb in b0..b1 {
        let mut run_start: Option<i32> = None;
        for ca in a0..=a1 {
            let d = if ca < a1 { find_deform(ca, cb) } else { None };
            if ca < a1 && d.is_none() {
                run_start.get_or_insert(ca);
                continue;
            }
            if let Some(start) = run_start.take() {
                emit_flat_strip(frame, start, ca, cb, out_verts, out_idx);
            }
            if let Some(def) = d {
                emit_deformed_cell(frame, ca, cb, def, cfg, out_verts, out_idx);
                hits += 1;
            }
        }
    }
    hits
}

#[cfg(test)]
mod tests;
