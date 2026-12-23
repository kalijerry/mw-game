//! GPU-independent damaged armor, seam, fissure, dent, and scorch overlay geometry.
//!
//! Builds outward-facing textured quads in vehicle-local space, applies an explicit
//! surface-normal offset to avoid Z-fighting, rotates UVs orthogonally for the two
//! in-plane strip directions, and transforms vertices/normals with [`Placement`].
//! Does not touch the 20-byte `ChunkVertex` layout or its 6-bit `flags`.

mod types;

use self::types::clamp_unit;
pub use self::types::{
    rotate_seam_mask, strip_uv, ArmorOverlayEntry, ArmorOverlayLod, StripAxis, ARMOR_FACES,
    MAX_OVERLAY_FACES, SEAM_ALL, SEAM_NEG_U, SEAM_NEG_V, SEAM_POS_U, SEAM_POS_V, SURFACE_OFFSET,
};
use crate::voxel::space::Placement;
use glam::{DVec3, Vec3};

/// GPU-independent vertex produced for armor overlay quads.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ArmorOverlayVertex {
    /// World-space position in double precision before render-origin rebasing.
    pub pos: [f64; 3],
    /// World-space unit outward normal.
    pub normal: [f32; 3],
    /// Strip-aligned UV coordinate in `0..=1` (`uv.x` runs along the strip primary axis).
    pub uv: [f32; 2],
    /// `[damage, dent, scorch, oriented_seam_mask]`.
    pub params: [f32; 4],
    /// `[block_light, sky_light]` in `0.0..=1.0`.
    pub light: [f32; 2],
}

/// Batched armor overlay quad geometry shared by both WGPU and Metal backends.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ArmorOverlayList {
    /// Quad vertices (4 per face, CCW outward winding).
    pub vertices: Vec<ArmorOverlayVertex>,
    /// Triangle indices (6 per face).
    pub indices: Vec<u32>,
}

impl ArmorOverlayList {
    /// Creates an empty overlay list with zero allocations.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Removes all generated quads without dropping capacity.
    pub fn clear(&mut self) {
        self.vertices.clear();
        self.indices.clear();
    }

    /// Returns `true` when there are no quads to upload or draw.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.indices.is_empty()
    }

    /// Returns the number of overlay quads currently buffered.
    #[must_use]
    pub fn quad_count(&self) -> usize {
        self.indices.len() / 6
    }

    /// Builds a LOD-filtered overlay list from `entries` relative to camera position `eye`.
    #[must_use]
    pub fn build(entries: &[ArmorOverlayEntry], eye: DVec3, lod: &ArmorOverlayLod) -> Self {
        let mut out = Self::new();
        if entries.is_empty() {
            return out;
        }
        for entry in entries {
            let dist_sq = entry.world_center().distance_squared(eye);
            if lod.is_visible(entry, dist_sq) {
                out.push(entry);
            }
        }
        out
    }

    /// Appends one entry as an outward CCW quad if its face index is valid and effect is active.
    pub fn push(&mut self, entry: &ArmorOverlayEntry) {
        let Some(&(n, r, u)) = ARMOR_FACES.get(usize::from(entry.face)) else {
            return;
        };
        if !entry.has_visible_effect() {
            return;
        }
        let origin = entry.cell.map(|c| c as f64);
        let d = [
            if n[0] > 0 { 1.0 } else { 0.0 },
            if n[1] > 0 { 1.0 } else { 0.0 },
            if n[2] > 0 { 1.0 } else { 0.0 },
        ];
        let local_n = Vec3::new(n[0] as f32, n[1] as f32, n[2] as f32);
        let world_n = (entry.placement.turn * local_n.as_dvec3())
            .as_vec3()
            .normalize_or_zero()
            .to_array();
        let params = entry.sanitized_params();
        let light = [clamp_unit(entry.light[0]), clamp_unit(entry.light[1])];
        let base = self.vertices.len() as u32;
        for (sc, tc) in [(0.0f32, 0.0f32), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)] {
            let local_pos = DVec3::from_array(std::array::from_fn(|i| {
                let on_n = if n[i] != 0 { d[i] } else { 0.0 };
                let on_r = if r[i] > 0 {
                    sc
                } else if r[i] < 0 {
                    1.0 - sc
                } else {
                    0.0
                };
                let on_u = if u[i] > 0 {
                    tc
                } else if u[i] < 0 {
                    1.0 - tc
                } else {
                    0.0
                };
                origin[i] + f64::from(on_n + on_r + on_u + n[i] as f32 * SURFACE_OFFSET)
            }));
            let world_pos = entry.placement.at + entry.placement.turn * local_pos;
            self.vertices.push(ArmorOverlayVertex {
                pos: world_pos.to_array(),
                normal: world_n,
                uv: strip_uv([sc, tc], entry.strip_axis),
                params,
                light,
            });
        }
        self.indices
            .extend([base, base + 1, base + 2, base, base + 2, base + 3]);
    }

    /// Transforms all existing vertices and normals by an additional [`Placement`].
    pub fn transform_placement(&mut self, placement: Placement) {
        for v in &mut self.vertices {
            v.pos = (placement.at + placement.turn * DVec3::from_array(v.pos)).to_array();
            v.normal = (placement.turn * Vec3::from_array(v.normal).as_dvec3())
                .as_vec3()
                .normalize_or_zero()
                .to_array();
        }
    }
}

#[cfg(test)]
mod tests;
