//! 同轴成条扫描、正交 `0°/90°` 自动止裂判定与战地维修目标校验。

use super::{
    ArmorLinkKind, ArmorPlacementPreview, ArmorStripDir, FieldRepairKind, FieldRepairPlan,
};
use mw_fleet::{ArmorState, SeamId};
use mw_scene::scene::armor_overlay::ARMOR_FACES;
use mw_space_store::{Space, SpaceKey};
use mw_world::{coord, BlockPos, BlockRegistry, Registry, AIR};

/// 单条连通高亮扫描的最大单侧长度（格）。
const MAX_STRIP_SCAN: i32 = 16;

pub(super) fn evaluate_preview(
    dir: ArmorStripDir,
    space: &Space,
    registry: &Registry,
    cell: [i32; 3],
    face: u8,
) -> ArmorPlacementPreview {
    let face = face.min(5);
    let axis = dir.local_axis(face);
    let (n, r, u) = ARMOR_FACES[usize::from(face)];
    let mut connected = Vec::new();
    for sign in [-1i32, 1i32] {
        for step in 1..=MAX_STRIP_SCAN {
            let nb = [
                cell[0] + axis[0] * step * sign,
                cell[1] + axis[1] * step * sign,
                cell[2] + axis[2] * step * sign,
            ];
            let Some(nb_axis) = solid_strip_axis(space, registry, nb) else {
                break;
            };
            if is_parallel(axis, nb_axis) {
                connected.push(nb);
            } else {
                break;
            }
        }
    }
    connected.sort_unstable();

    let ortho_offsets = [
        [-n[0], -n[1], -n[2]],
        r,
        [-r[0], -r[1], -r[2]],
        u,
        [-u[0], -u[1], -u[2]],
    ];
    let mut arrest_neighbors = Vec::new();
    for off in ortho_offsets {
        let nb = [cell[0] + off[0], cell[1] + off[1], cell[2] + off[2]];
        let Some(nb_axis) = solid_strip_axis(space, registry, nb) else {
            continue;
        };
        if is_orthogonal(axis, nb_axis) {
            arrest_neighbors.push(nb);
        }
    }
    arrest_neighbors.sort_unstable();
    arrest_neighbors.dedup();

    let auto_arrest = !arrest_neighbors.is_empty();
    let link_kind = if auto_arrest {
        ArmorLinkKind::CrossPlyArrest
    } else if !connected.is_empty() {
        ArmorLinkKind::CoaxialStrip
    } else {
        ArmorLinkKind::None
    };
    ArmorPlacementPreview {
        cell,
        face,
        strip_dir: dir,
        strip_len: connected.len() as u32 + 1,
        connected_cells: connected,
        auto_arrest,
        arrest_neighbors,
        link_kind,
    }
}

pub(super) fn validate_repair(
    space: SpaceKey,
    kind: FieldRepairKind,
    cell: Option<[i32; 3]>,
    seam: Option<SeamId>,
    state: &ArmorState,
) -> FieldRepairPlan {
    let valid = match kind {
        FieldRepairKind::SpotWeld => {
            seam.is_some_and(|s| state.is_seam_severed(s) || state.seam_damage_q(s) > 0)
        }
        FieldRepairKind::HammerDent => cell.is_some_and(|c| state.dent_q(c) != 0),
        FieldRepairKind::PatchPlate => seam.is_some_and(|s| state.patch_anchor_for(s).is_none()),
    };
    FieldRepairPlan {
        space,
        kind,
        cell,
        seam,
        valid,
    }
}

fn solid_strip_axis(space: &Space, registry: &Registry, cell: [i32; 3]) -> Option<[i32; 3]> {
    let bp = BlockPos::new(coord(cell[0]), coord(cell[1]), coord(cell[2]));
    let id = space.get(bp);
    if id == AIR || !registry.is_solid(id) {
        return None;
    }
    let def = registry.def(id)?;
    let offset = def
        .state
        .and_then(|s| id.0.checked_sub(s.first.0))
        .unwrap_or(0);
    let unit = mw_fleet::strip_orientation_from_def(def, offset)
        .0
        .unit_vec();
    Some(unit.map(i32::from))
}

fn is_parallel(a: [i32; 3], b: [i32; 3]) -> bool {
    (a[0] * b[0] + a[1] * b[1] + a[2] * b[2]).abs() == 1
}

fn is_orthogonal(a: [i32; 3], b: [i32; 3]) -> bool {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2] == 0
}
