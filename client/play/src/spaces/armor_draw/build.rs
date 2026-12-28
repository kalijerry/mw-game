//! 将稀疏 [`ArmorState`] 映射为分区块斜置变形列表、暴露面叠加层与爆裂粒子线索。

use super::super::shell::Shell;
use super::types::VehicleArmorVisual;
use super::{ArmorFxCue, ArmorFxKind};
use glam::{DVec3, Vec3};
use mw_fleet::{ArmorState, SeamId};
use mw_scene::scene::armor_overlay::{
    ArmorOverlayEntry, StripAxis as OverlayStripAxis, ARMOR_FACES, SEAM_ALL, SEAM_NEG_U,
    SEAM_NEG_V, SEAM_POS_U, SEAM_POS_V,
};
use mw_scene::voxel::armor_deform::ArmorFaceDeform;
use mw_scene::voxel::{Placement, CHUNK};
use mw_space_store::{Space, SpaceKey};
use mw_world::{coord, BlockPos, BlockRegistry, ChunkPos, Light, Registry, AIR};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

/// 待消费装甲粒子线索队列上限，超出后淘汰最旧条目以防无人消费时无界增长。
pub(super) const MAX_FX_CUES: usize = 256;

/// 与 `mw-armor` `ArmorTuning::default().dent_quant_scale` 对齐的量化缩放系数。
pub(super) const DENT_QUANT_SCALE: f32 = 1000.0;
/// 与 `mw-armor` `ArmorTuning::default().damage_quant_max` 对齐的接缝损伤上限。
const SEAM_DAMAGE_MAX: f32 = u16::MAX as f32;
/// 产生显著火花/烟尘提示的最小凹陷增量（量化单位）。
pub(super) const FX_DENT_STEP: i16 = 25;

pub(super) fn state_signature(state: &ArmorState) -> (usize, usize, usize, usize) {
    (
        state.cells().len(),
        state.seam_damages().len(),
        state.severed_seams().len(),
        state.patch_anchors().len(),
    )
}

pub(super) fn chunk_of(cell: [i32; 3]) -> ChunkPos {
    ChunkPos::new(
        coord(cell[0].div_euclid(CHUNK)),
        coord(cell[1].div_euclid(CHUNK)),
        coord(cell[2].div_euclid(CHUNK)),
    )
}

pub(super) fn cell_world(place: Placement, cell: [i32; 3]) -> DVec3 {
    let local = DVec3::new(
        cell[0] as f64 + 0.5,
        cell[1] as f64 + 0.5,
        cell[2] as f64 + 0.5,
    );
    place.at + place.turn * local
}

pub(super) fn cell_world_normal(place: Placement, offset: [f32; 3]) -> Vec3 {
    let local = Vec3::from_array(offset);
    let n = if local.length_squared() > 1e-4 {
        local.normalize()
    } else {
        Vec3::Y
    };
    (place.turn * n.as_dvec3()).as_vec3().normalize_or_zero()
}

fn push_fx_cue(
    queue: &mut VecDeque<ArmorFxCue>,
    space: SpaceKey,
    at: DVec3,
    normal: Vec3,
    kind: ArmorFxKind,
    intensity: f32,
) {
    while queue.len() >= MAX_FX_CUES {
        queue.pop_front();
    }
    queue.push_back(ArmorFxCue {
        space,
        at,
        normal,
        kind,
        intensity,
    });
}

pub(super) fn collect_fx_and_dirty(
    key: SpaceKey,
    state: &ArmorState,
    vis: &VehicleArmorVisual,
    seam_map: Option<&BTreeMap<SeamId, ([i32; 3], u8)>>,
    dirty: &mut BTreeSet<ChunkPos>,
    fx_out: &mut VecDeque<ArmorFxCue>,
) -> (BTreeMap<[i32; 3], i16>, BTreeSet<SeamId>) {
    let (prev_dents, prev_severed, place) = (&vis.last_dents, &vis.last_severed, vis.place);
    let mut next_dents = BTreeMap::new();
    for (&cell, dmg) in state.cells() {
        next_dents.insert(cell, dmg.dent_q);
        let prev = prev_dents.get(&cell).copied().unwrap_or(0);
        let delta = dmg.dent_q.saturating_sub(prev).abs();
        if delta >= FX_DENT_STEP {
            dirty.insert(chunk_of(cell));
            let at = cell_world(place, cell);
            let normal = cell_world_normal(place, dmg.normal_offset);
            let intensity = (f32::from(delta) / DENT_QUANT_SCALE).clamp(0.15, 1.0);
            push_fx_cue(fx_out, key, at, normal, ArmorFxKind::Spark, intensity);
            if dmg.strain_q >= 350 || dmg.dent_q.unsigned_abs() >= 400 {
                let smoke_i = (f32::from(dmg.strain_q) / DENT_QUANT_SCALE).clamp(0.25, 1.0);
                push_fx_cue(fx_out, key, at, normal, ArmorFxKind::Smoke, smoke_i);
            }
        }
    }
    for &old_cell in prev_dents.keys() {
        if !next_dents.contains_key(&old_cell) {
            dirty.insert(chunk_of(old_cell));
        }
    }
    for &seam in state.severed_seams() {
        if !prev_severed.contains(&seam) {
            let target_cell = seam_map
                .and_then(|m| m.get(&seam).map(|&(c, _)| c))
                .or_else(|| next_dents.keys().next().copied())
                .unwrap_or([0; 3]);
            dirty.insert(chunk_of(target_cell));
            let at = cell_world(place, target_cell);
            let normal = (place.turn * Vec3::Y.as_dvec3())
                .as_vec3()
                .normalize_or_zero();
            push_fx_cue(fx_out, key, at, normal, ArmorFxKind::SeamBurst, 1.0);
        }
    }
    (next_dents, state.severed_seams().clone())
}

pub(super) fn build_visuals(
    state: &ArmorState,
    space: Option<&Space>,
    registry: Option<&Registry>,
    seam_map: Option<&BTreeMap<SeamId, ([i32; 3], u8)>>,
    place: Placement,
    light: [f32; 2],
) -> (
    BTreeMap<ChunkPos, Vec<ArmorFaceDeform>>,
    Vec<ArmorOverlayEntry>,
) {
    let mut deforms: BTreeMap<ChunkPos, Vec<ArmorFaceDeform>> = BTreeMap::new();
    let mut entries = Vec::new();
    let max_seam_dmg = state
        .seam_damages()
        .values()
        .copied()
        .max()
        .map_or(0.0, |q| (f32::from(q) / SEAM_DAMAGE_MAX).clamp(0.0, 1.0));
    let has_severed = !state.severed_seams().is_empty();

    for (&cell, dmg) in state.cells() {
        let dent_signed = (f32::from(dmg.dent_q) / DENT_QUANT_SCALE).clamp(-1.0, 1.0);
        let strain = (f32::from(dmg.strain_q) / DENT_QUANT_SCALE).clamp(0.0, 1.0);
        let damage = if has_severed {
            max_seam_dmg.max(0.85)
        } else {
            max_seam_dmg.max(strain * 0.65)
        };
        deforms
            .entry(chunk_of(cell))
            .or_default()
            .push(ArmorFaceDeform {
                local_cell: cell,
                dent: dent_signed,
                damage,
                normal_offset: dmg.normal_offset,
            });
        let axis_vec = cell_strip_vec(space, registry, cell);
        let seam_bits = if has_severed || max_seam_dmg > 0.3 {
            SEAM_ALL
        } else {
            SEAM_NEG_V | SEAM_POS_V
        };
        for face in exposed_faces(space, registry, cell) {
            entries.push(ArmorOverlayEntry {
                cell: cell.map(i64::from),
                face,
                strip_axis: project_strip_axis(axis_vec, face),
                damage,
                dent: dent_signed.abs(),
                scorch: strain,
                seam_mask: seam_bits,
                light,
                placement: place,
            });
        }
    }
    append_pure_seams(state, space, registry, seam_map, place, light, &mut entries);
    (deforms, entries)
}

fn append_pure_seams(
    state: &ArmorState,
    space: Option<&Space>,
    registry: Option<&Registry>,
    seam_map: Option<&BTreeMap<SeamId, ([i32; 3], u8)>>,
    place: Placement,
    light: [f32; 2],
    entries: &mut Vec<ArmorOverlayEntry>,
) {
    let Some(map) = seam_map else {
        return;
    };
    for (&seam, &(cell, face)) in map {
        if state.cells().contains_key(&cell) {
            continue;
        }
        let severed = state.is_seam_severed(seam);
        let seam_dmg = f32::from(state.seam_damage_q(seam)) / SEAM_DAMAGE_MAX;
        if !severed && seam_dmg <= 0.0 && state.patch_anchor_for(seam).is_none() {
            continue;
        }
        let axis_vec = cell_strip_vec(space, registry, cell);
        let clamped = face.min(5);
        let strip_axis = project_strip_axis(axis_vec, clamped);
        // 接缝沿条带走：条带竖着时裂缝在左右两边，横着时在上下两边。
        let seam_mask = match strip_axis {
            OverlayStripAxis::V => SEAM_NEG_U | SEAM_POS_U,
            OverlayStripAxis::U => SEAM_NEG_V | SEAM_POS_V,
        };
        entries.push(ArmorOverlayEntry {
            cell: cell.map(i64::from),
            face: clamped,
            strip_axis,
            damage: if severed {
                1.0
            } else {
                seam_dmg.clamp(0.0, 1.0)
            },
            dent: 0.0,
            scorch: 0.0,
            seam_mask,
            light,
            placement: place,
        });
    }
}

fn cell_strip_vec(space: Option<&Space>, registry: Option<&Registry>, cell: [i32; 3]) -> [i8; 3] {
    let (Some(space), Some(reg)) = (space, registry) else {
        return [1, 0, 0];
    };
    let id = space.get(BlockPos::new(
        coord(cell[0]),
        coord(cell[1]),
        coord(cell[2]),
    ));
    let Some(def) = reg.def(id) else {
        return [1, 0, 0];
    };
    let offset = def
        .state
        .and_then(|s| id.0.checked_sub(s.first.0))
        .unwrap_or(0);
    mw_fleet::strip_orientation_from_def(def, offset)
        .0
        .unit_vec()
}

pub(super) fn project_strip_axis(axis_vec: [i8; 3], face: u8) -> OverlayStripAxis {
    let Some(&(_, r, u)) = ARMOR_FACES.get(usize::from(face)) else {
        return OverlayStripAxis::U;
    };
    let dot_r =
        (axis_vec[0] as i32 * r[0] + axis_vec[1] as i32 * r[1] + axis_vec[2] as i32 * r[2]).abs();
    let dot_u =
        (axis_vec[0] as i32 * u[0] + axis_vec[1] as i32 * u[1] + axis_vec[2] as i32 * u[2]).abs();
    if dot_u > dot_r {
        OverlayStripAxis::V
    } else {
        OverlayStripAxis::U
    }
}

fn exposed_faces(space: Option<&Space>, registry: Option<&Registry>, cell: [i32; 3]) -> Vec<u8> {
    let (Some(space), Some(reg)) = (space, registry) else {
        return vec![2];
    };
    let bp = BlockPos::new(coord(cell[0]), coord(cell[1]), coord(cell[2]));
    if space.get(bp) == AIR {
        return Vec::new();
    }
    let shell = Shell {
        space,
        registry: reg,
        hidden: &[],
        light: Light { sky: 15, block: 0 },
        top: cell[1],
    };
    (0..6u8)
        .filter(|&face| shell.is_exposed_face(bp, usize::from(face)))
        .collect()
}
