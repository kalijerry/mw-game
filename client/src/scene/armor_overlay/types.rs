//! Armor overlay constants, entry descriptors, strip orientation helpers, and LOD thresholds.

use crate::voxel::space::Placement;
use glam::DVec3;
use mw_world::Coord;

/// Surface-normal lift distance so armor overlays sit above base faces and mining cracks.
pub const SURFACE_OFFSET: f32 = 0.0022;

/// Number of orthogonal local block faces supported by armor overlays.
pub const MAX_OVERLAY_FACES: usize = 6;

/// Local seam bit for the `-right` (`u = 0` when unrotated) face edge.
pub const SEAM_NEG_U: u8 = 1 << 0;
/// Local seam bit for the `+right` (`u = 1` when unrotated) face edge.
pub const SEAM_POS_U: u8 = 1 << 1;
/// Local seam bit for the `-up` (`v = 0` when unrotated) face edge.
pub const SEAM_NEG_V: u8 = 1 << 2;
/// Local seam bit for the `+up` (`v = 1` when unrotated) face edge.
pub const SEAM_POS_V: u8 = 1 << 3;
/// Convenience bitmask selecting all four face edges.
pub const SEAM_ALL: u8 = SEAM_NEG_U | SEAM_POS_U | SEAM_NEG_V | SEAM_POS_V;

/// Six local face frames `(normal, right, up)` matching `voxel::vertex::NORMALS`
/// and `scene::crack`, satisfying `right × up = normal`.
pub const ARMOR_FACES: [([i32; 3], [i32; 3], [i32; 3]); 6] = [
    ([1, 0, 0], [0, 0, -1], [0, 1, 0]),
    ([-1, 0, 0], [0, 0, 1], [0, 1, 0]),
    ([0, 1, 0], [1, 0, 0], [0, 0, -1]),
    ([0, -1, 0], [1, 0, 0], [0, 0, 1]),
    ([0, 0, 1], [1, 0, 0], [0, 1, 0]),
    ([0, 0, -1], [-1, 0, 0], [0, 1, 0]),
];

/// Primary strip grain orientation inside a block face.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum StripAxis {
    /// Strip grain runs along the face's local `right` (`+U`) axis.
    #[default]
    U,
    /// Strip grain runs along the face's local `up` (`+V`) axis (90° orthogonal to `U`).
    V,
}

/// Configurable distance and threshold parameters for armor overlay LOD culling.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ArmorOverlayLod {
    /// Maximum distance (blocks) at which subtle dents and fine seams are rendered.
    pub detail_distance: f32,
    /// Maximum distance (blocks) at which high-priority breaks and heavy scorches are rendered.
    pub max_distance: f32,
    /// Minimum `dent` strength kept for subtle detail overlays.
    pub min_dent: f32,
    /// Minimum `damage` value kept for subtle detail overlays.
    pub min_damage: f32,
    /// Damage threshold at or above which an entry counts as high priority.
    pub priority_damage: f32,
    /// Scorch threshold at or above which an entry counts as high priority.
    pub priority_scorch: f32,
}

impl Default for ArmorOverlayLod {
    fn default() -> Self {
        Self {
            detail_distance: 48.0,
            max_distance: 128.0,
            min_dent: 0.05,
            min_damage: 0.15,
            priority_damage: 0.75,
            priority_scorch: 0.50,
        }
    }
}

impl ArmorOverlayLod {
    /// Returns whether `entry` qualifies as high priority (broken seam or heavy scorch).
    #[must_use]
    pub fn is_high_priority(&self, entry: &ArmorOverlayEntry) -> bool {
        let damage = clamp_unit(entry.damage);
        let scorch = clamp_unit(entry.scorch);
        damage >= self.priority_damage.max(0.0) || scorch >= self.priority_scorch.max(0.0)
    }

    /// Returns whether `entry` passes distance and detail thresholds at squared distance `dist_sq`.
    #[must_use]
    pub fn is_visible(&self, entry: &ArmorOverlayEntry, dist_sq: f64) -> bool {
        if !entry.has_visible_effect() || usize::from(entry.face) >= MAX_OVERLAY_FACES {
            return false;
        }
        let max_d = f64::from(self.max_distance.max(0.0));
        if dist_sq > max_d * max_d {
            return false;
        }
        if self.is_high_priority(entry) {
            return true;
        }
        let detail_d = f64::from(self.detail_distance.max(0.0));
        if dist_sq > detail_d * detail_d {
            return false;
        }
        let damage = clamp_unit(entry.damage);
        let dent = clamp_unit(entry.dent);
        let scorch = clamp_unit(entry.scorch);
        let has_seam = (entry.seam_mask & SEAM_ALL) != 0;
        damage >= self.min_damage.max(0.0)
            || dent >= self.min_dent.max(0.0)
            || scorch > 0.0
            || has_seam
    }
}

/// Description of one damaged armor face overlay on a vehicle.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ArmorOverlayEntry {
    /// Vehicle-local voxel cell coordinate (64-bit world coordinate type).
    pub cell: [Coord; 3],
    /// Local face index `0..6` ordered identically to [`ARMOR_FACES`].
    pub face: u8,
    /// In-plane strip direction (`U` or `V`).
    pub strip_axis: StripAxis,
    /// Seam/crack damage in `0.0..=1.0` (`> 0.3` dark fissure, `1.0` broken edge).
    pub damage: f32,
    /// Local plastic dent strength in `0.0..=1.0`.
    pub dent: f32,
    /// Impact scorch intensity in `0.0..=1.0`.
    pub scorch: f32,
    /// Face-local weakened/open seam edge bitmask (`SEAM_*` constants).
    pub seam_mask: u8,
    /// Sampled lighting `[block_light, sky_light]` in `0.0..=1.0`.
    pub light: [f32; 2],
    /// Vehicle world-space pose used to transform the overlay quad.
    pub placement: Placement,
}

impl Default for ArmorOverlayEntry {
    fn default() -> Self {
        Self {
            cell: [0; 3],
            face: 0,
            strip_axis: StripAxis::U,
            damage: 0.0,
            dent: 0.0,
            scorch: 0.0,
            seam_mask: 0,
            light: [0.0, 1.0],
            placement: Placement::REST,
        }
    }
}

impl ArmorOverlayEntry {
    /// Returns whether any visual term (`damage`, `dent`, `scorch`, or `seam_mask`) is active.
    #[must_use]
    pub fn has_visible_effect(&self) -> bool {
        clamp_unit(self.damage) > 0.0
            || clamp_unit(self.dent) > 0.0
            || clamp_unit(self.scorch) > 0.0
            || (self.seam_mask & SEAM_ALL) != 0
    }

    /// Returns the world-space center of the face overlay after applying `placement`.
    #[must_use]
    pub fn world_center(&self) -> DVec3 {
        let Some(&(n, _, _)) = ARMOR_FACES.get(usize::from(self.face)) else {
            return self.placement.at;
        };
        let local = DVec3::new(
            self.cell[0] as f64 + 0.5 + f64::from(n[0]) * (0.5 + f64::from(SURFACE_OFFSET)),
            self.cell[1] as f64 + 0.5 + f64::from(n[1]) * (0.5 + f64::from(SURFACE_OFFSET)),
            self.cell[2] as f64 + 0.5 + f64::from(n[2]) * (0.5 + f64::from(SURFACE_OFFSET)),
        );
        self.placement.at + self.placement.turn * local
    }

    /// Returns sanitized `[damage, dent, scorch, oriented_seam_mask]` for GPU upload.
    #[must_use]
    pub fn sanitized_params(&self) -> [f32; 4] {
        [
            clamp_unit(self.damage),
            clamp_unit(self.dent),
            clamp_unit(self.scorch),
            f32::from(rotate_seam_mask(self.seam_mask, self.strip_axis)),
        ]
    }
}

/// Rotates a face-local UV coordinate so `uv.x` always aligns with `axis`.
#[must_use]
pub fn strip_uv(raw_uv: [f32; 2], axis: StripAxis) -> [f32; 2] {
    match axis {
        StripAxis::U => raw_uv,
        StripAxis::V => [1.0 - raw_uv[1], raw_uv[0]],
    }
}

/// Rotates face-local `SEAM_*` bits to match [`strip_uv`] edge orientation.
#[must_use]
pub fn rotate_seam_mask(mask: u8, axis: StripAxis) -> u8 {
    let m = mask & SEAM_ALL;
    match axis {
        StripAxis::U => m,
        StripAxis::V => {
            let mut out = 0u8;
            if (m & SEAM_POS_V) != 0 {
                out |= SEAM_NEG_U;
            }
            if (m & SEAM_NEG_V) != 0 {
                out |= SEAM_POS_U;
            }
            if (m & SEAM_NEG_U) != 0 {
                out |= SEAM_NEG_V;
            }
            if (m & SEAM_POS_U) != 0 {
                out |= SEAM_POS_V;
            }
            out
        }
    }
}

pub(super) fn clamp_unit(value: f32) -> f32 {
    if value.is_nan() {
        0.0
    } else {
        value.clamp(0.0, 1.0)
    }
}
