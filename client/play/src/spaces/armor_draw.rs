//! 载具各向异性装甲叠加层更新、局部斜置变形输入汇聚与爆裂反馈事件生成。
//!
//! 本模块不引入 GPU/`mw-blastfx` 依赖：
//! - 联机增量由 `mw_fleet::Mirror` 写进本机车队，这里只按 `Fleet::armor_state` 的修订号判断变化，
//!   变了才取 `Fleet::armor_view`（附着空间坐标）；
//! - 按 [`ArmorOverlayLod`] 裁剪后维护 [`ArmorOverlayList`] 供 WGPU / Metal 双后端共用；
//! - 检测到新增凹陷或新增断缝时产出 [`ArmorFxCue`] 队列，供渲染端 `client/blastfx` 驱动火花、烟尘与断缝爆裂粒子。

mod build;
mod types;

use self::build::{build_visuals, collect_fx_and_dirty, state_signature};
use self::types::VehicleArmorVisual;
pub use self::types::{ArmorFxCue, ArmorFxKind};
use crate::game::VoxelGame;
use glam::DVec3;
use mw_fleet::{ArmorState, Catalog, Fleet, SeamId};
use mw_scene::scene::armor_overlay::{ArmorOverlayList, ArmorOverlayLod, ARMOR_FACES};
use mw_scene::voxel::armor_deform::{rebuild_dirty_armor_chunk, ArmorDeformConfig};
use mw_scene::voxel::{ChunkMesh, Placement};
use mw_space_store::{Space, SpaceKey};
use mw_world::{ChunkPos, Light, Registry};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

/// 接缝所在板面在 `ARMOR_FACES` 里的下标。
fn face_of(normal: [i8; 3]) -> u8 {
    let n = normal.map(i32::from);
    ARMOR_FACES.iter().position(|f| f.0 == n).unwrap_or(2) as u8
}

/// 维护全部载具装甲叠加层、脏区块变形数据与爆裂粒子线索的宿主状态。
#[derive(Default)]
pub(super) struct ArmorDrawHost {
    lod: ArmorOverlayLod,
    deform: ArmorDeformConfig,
    vehicles: BTreeMap<SpaceKey, VehicleArmorVisual>,
    combined: ArmorOverlayList,
    fx_queue: VecDeque<ArmorFxCue>,
    seam_cells: BTreeMap<SpaceKey, BTreeMap<SeamId, ([i32; 3], u8)>>,
}

impl ArmorDrawHost {
    pub(super) fn set_seam_map(&mut self, key: SpaceKey, seams: BTreeMap<SeamId, ([i32; 3], u8)>) {
        if seams.is_empty() {
            self.seam_cells.remove(&key);
        } else {
            self.seam_cells.insert(key, seams);
        }
    }

    /// 同步单机/本地只读 `ArmorState`，仅在修订或集合签名变化时重建缓存。
    #[cfg(test)]
    pub(super) fn sync_state(
        &mut self,
        key: SpaceKey,
        state: &ArmorState,
        space: Option<&Space>,
        registry: Option<&Registry>,
        place: Placement,
        light: [f32; 2],
    ) -> BTreeSet<ChunkPos> {
        if state.is_clean() && !self.vehicles.contains_key(&key) {
            return BTreeSet::new();
        }
        let sig = state_signature(state);
        if let Some(vis) = self.vehicles.get_mut(&key) {
            vis.place = place;
            vis.light = light;
            if vis.last_rev == state.rev() && vis.last_sig == sig {
                return std::mem::take(&mut vis.dirty_chunks);
            }
        }
        self.ingest_state(key, state, space, registry, place, light)
    }

    /// 画一辆载具前同步它的装甲损伤。修订号变了才向车队要一份换好坐标的视图。
    #[allow(clippy::too_many_arguments)]
    pub(super) fn sync_fleet(
        &mut self,
        (fleet, catalog): (&Fleet, &Catalog),
        key: SpaceKey,
        space: &Space,
        registry: &Registry,
        place: Placement,
        light: Light,
        todo: &mut Vec<ChunkPos>,
    ) {
        let Some(raw) = fleet.armor_state(key) else {
            return;
        };
        let lv = [light.block as f32 / 15.0, light.sky as f32 / 15.0];
        let stamp = (raw.rev(), state_signature(raw));
        if let Some(vis) = self.vehicles.get_mut(&key) {
            if (vis.last_rev, vis.last_sig) == stamp {
                (vis.place, vis.light) = (place, lv);
                todo.append(&mut std::mem::take(&mut vis.dirty_chunks).into_iter().collect());
                return;
            }
        }
        if raw.is_clean() && !self.vehicles.contains_key(&key) {
            return;
        }
        // 焊好敲平后视图是空的，照样走一遍把旧的叠加层清掉。
        let view = fleet.armor_view(key, space, catalog).unwrap_or_default();
        let seams = view
            .seams
            .iter()
            .map(|m| (m.seam, (m.cell, face_of(m.normal))));
        self.set_seam_map(key, seams.collect());
        let dirty = self.ingest_state(key, &view.state, Some(space), Some(registry), place, lv);
        todo.extend(dirty);
        if let Some(vis) = self.vehicles.get_mut(&key) {
            (vis.last_rev, vis.last_sig) = stamp;
        }
    }

    /// 可见载具的装甲叠加层，交给渲染器。
    pub(super) fn combined(&self) -> &ArmorOverlayList {
        &self.combined
    }

    #[cfg(test)]
    pub(super) fn update_vehicle_overlay(
        &mut self,
        key: SpaceKey,
        place: Placement,
        light: [f32; 2],
        eye: DVec3,
    ) -> Option<ArmorOverlayList> {
        let vis = self.vehicles.get_mut(&key)?;
        vis.place = place;
        vis.light = light;
        for entry in &mut vis.entries {
            entry.placement = place;
            entry.light = light;
        }
        Some(ArmorOverlayList::build(&vis.entries, eye, &self.lod))
    }

    /// 汇总当前可见载具的 LOD 裁剪叠加层。
    pub(super) fn rebuild_combined(&mut self, eye: DVec3, visible: &[SpaceKey]) {
        self.combined.clear();
        for &key in visible {
            let Some(vis) = self.vehicles.get_mut(&key) else {
                continue;
            };
            for entry in &mut vis.entries {
                entry.placement = vis.place;
                entry.light = vis.light;
                let dist_sq = entry.world_center().distance_squared(eye);
                if self.lod.is_visible(entry, dist_sq) {
                    self.combined.push(entry);
                }
            }
        }
    }

    /// 对 `level == 0` 脏区块应用局部斜置变形重建。
    pub(super) fn deform_chunk(
        &self,
        key: SpaceKey,
        chunk: ChunkPos,
        mesh: &mut ChunkMesh,
    ) -> usize {
        let Some(deforms) = self.vehicles.get(&key).and_then(|v| v.deforms.get(&chunk)) else {
            return 0;
        };
        rebuild_dirty_armor_chunk(mesh, deforms, &self.deform)
    }

    pub(super) fn remove_vehicle(&mut self, key: SpaceKey) {
        self.vehicles.remove(&key);
        self.seam_cells.remove(&key);
    }

    fn ingest_state(
        &mut self,
        key: SpaceKey,
        state: &ArmorState,
        space: Option<&Space>,
        registry: Option<&Registry>,
        place: Placement,
        light: [f32; 2],
    ) -> BTreeSet<ChunkPos> {
        let seam_map = self.seam_cells.get(&key);
        let vis = self.vehicles.entry(key).or_default();
        vis.place = place;
        vis.light = light;
        vis.last_rev = state.rev();
        vis.last_sig = state_signature(state);

        let mut dirty = std::mem::take(&mut vis.dirty_chunks);
        let (next_dents, next_severed) =
            collect_fx_and_dirty(key, state, vis, seam_map, &mut dirty, &mut self.fx_queue);
        let (deforms, entries) = build_visuals(state, space, registry, seam_map, place, light);
        (vis.last_dents, vis.last_severed) = (next_dents, next_severed);
        (vis.deforms, vis.entries) = (deforms, entries);
        dirty
    }
}

impl VoxelGame {
    /// 一辆载具上凹了几块板、断了几条缝。
    pub fn hull_damage(&self, key: SpaceKey) -> (usize, usize) {
        let fleet = self.dim.spaces.yard.as_ref().map(|y| &y.fleet);
        fleet.and_then(|f| f.armor_state(key)).map_or((0, 0), |s| {
            (s.damaged_cell_count(), s.severed_seams().len())
        })
    }

    /// 这一帧可见载具上的装甲裂缝和凹痕，交给渲染器叠在方块面上。
    pub fn armor_overlay(&self) -> &ArmorOverlayList {
        self.dim.spaces.armor_draw.combined()
    }
}

#[cfg(test)]
mod tests;
