//! 载具各向异性装甲叠加层更新、局部斜置变形输入汇聚与爆裂反馈事件生成。
//!
//! 本模块不引入 GPU/`mw-blastfx` 依赖：
//! - 联机端消费 `VehicleFrame::armor_deltas`，通过 `mw_fleet` 幂等解码写入本地镜像；
//! - 单机端只读读取 `Fleet::armor_state`，零拷贝判断是否有变化；
//! - 按 [`ArmorOverlayLod`] 裁剪后维护 [`ArmorOverlayList`] 供 WGPU / Metal 双后端共用；
//! - 检测到新增凹陷或新增断缝时产出 [`ArmorFxCue`] 队列，供渲染端 `client/blastfx` 驱动火花、烟尘与断缝爆裂粒子。

mod build;
mod types;

use self::build::{build_visuals, collect_fx_and_dirty, state_signature};
use self::types::VehicleArmorVisual;
pub use self::types::{ArmorFxCue, ArmorFxKind};
use super::SpaceHost;
use crate::game::VoxelGame;
use glam::DVec3;
use mw_fleet::{
    apply_armor_delta, unpack_armor_delta, ArmorBudgetConfig, ArmorDeltaView, ArmorState, SeamId,
};
use mw_scene::scene::armor_overlay::{ArmorOverlayList, ArmorOverlayLod};
use mw_scene::voxel::armor_deform::{rebuild_dirty_armor_chunk, ArmorDeformConfig};
use mw_scene::voxel::{ChunkMesh, Placement};
use mw_space_store::{Space, SpaceKey, Spaces};
use mw_world::{ChunkPos, Light, Registry};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

/// 维护全部载具装甲叠加层、脏区块变形数据与爆裂粒子线索的宿主状态。
#[derive(Default)]
pub(super) struct ArmorDrawHost {
    lod: ArmorOverlayLod,
    deform: ArmorDeformConfig,
    budget: ArmorBudgetConfig,
    vehicles: BTreeMap<SpaceKey, VehicleArmorVisual>,
    combined: ArmorOverlayList,
    fx_queue: VecDeque<ArmorFxCue>,
    seam_cells: BTreeMap<SpaceKey, BTreeMap<SeamId, ([i32; 3], u8)>>,
}

impl ArmorDrawHost {
    pub(super) fn set_lod(&mut self, lod: ArmorOverlayLod) {
        self.lod = lod;
    }

    pub(super) fn lod(&self) -> ArmorOverlayLod {
        self.lod
    }

    pub(super) fn overlay_list(&self) -> &ArmorOverlayList {
        &self.combined
    }

    pub(super) fn take_fx_cues(&mut self) -> Vec<ArmorFxCue> {
        self.fx_queue.drain(..).collect()
    }

    #[cfg_attr(not(test), allow(dead_code))]
    pub(super) fn set_seam_map(&mut self, key: SpaceKey, seams: BTreeMap<SeamId, ([i32; 3], u8)>) {
        if seams.is_empty() {
            self.seam_cells.remove(&key);
        } else {
            self.seam_cells.insert(key, seams);
        }
    }

    /// 消费联机 `VehicleFrame::armor_deltas` 并增量更新对应载具镜像与粒子线索。
    pub(super) fn apply_remote_deltas(
        &mut self,
        deltas: &[ArmorDeltaView],
        spaces: &Spaces,
        registry: Option<&Registry>,
        poses: &dyn Fn(SpaceKey) -> Option<Placement>,
    ) {
        for view in deltas {
            let Ok(delta) = unpack_armor_delta(view, &self.budget) else {
                continue;
            };
            let key = SpaceKey(view.key);
            let vis = self.vehicles.entry(key).or_default();
            if !apply_armor_delta(&mut vis.mirror, &delta) {
                continue;
            }
            let place = poses(key).unwrap_or(vis.place);
            vis.place = place;
            let state = vis.mirror.clone();
            let light = vis.light;
            let dirty = self.ingest_state(key, &state, spaces.get(key), registry, place, light);
            self.vehicles
                .entry(key)
                .or_default()
                .dirty_chunks
                .extend(dirty);
        }
    }

    /// 同步单机/本地只读 `ArmorState`，仅在修订或集合签名变化时重建缓存。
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

    /// 供 `draw.rs` 调用的单行同步包装，返回需重绘的脏区块并写入 `todo`。
    #[allow(clippy::too_many_arguments)]
    pub(super) fn sync_into(
        &mut self,
        key: SpaceKey,
        state: Option<&ArmorState>,
        space: &Space,
        registry: &Registry,
        place: Placement,
        light: Light,
        todo: &mut Vec<ChunkPos>,
    ) {
        let Some(st) = state else { return };
        let lv = [light.block as f32 / 15.0, light.sky as f32 / 15.0];
        todo.extend(self.sync_state(key, st, Some(space), Some(registry), place, lv));
    }

    #[cfg_attr(not(test), allow(dead_code))]
    pub(super) fn update_vehicle_overlay(
        &mut self,
        key: SpaceKey,
        place: Placement,
        light: [f32; 2],
        eye: DVec3,
    ) -> Option<&ArmorOverlayList> {
        let vis = self.vehicles.get_mut(&key)?;
        vis.place = place;
        vis.light = light;
        for entry in &mut vis.entries {
            entry.placement = place;
            entry.light = light;
        }
        vis.overlay = ArmorOverlayList::build(&vis.entries, eye, &self.lod);
        Some(&vis.overlay)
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

impl SpaceHost {
    pub(super) fn apply_remote_armor(
        &mut self,
        frame: &mw_fleet::VehicleFrame,
        registry: &Registry,
    ) {
        let deltas = &frame.armor_deltas;
        if deltas.is_empty() {
            return;
        }
        let yard = self.yard.as_ref();
        self.armor_draw
            .apply_remote_deltas(deltas, &self.spaces, Some(registry), &|key| {
                yard.and_then(|y| y.fleet.shown(key))
                    .map(|p| super::draw::placement(&p))
            });
    }
}

impl VoxelGame {
    /// 返回当前帧合并并经 LOD 裁剪的载具装甲叠加层几何（WGPU 与 Metal 共用）。
    #[must_use]
    pub fn armor_overlay_list(&self) -> &ArmorOverlayList {
        self.dim.spaces.armor_draw.overlay_list()
    }

    /// 配置载具装甲叠加层的 LOD 裁剪距离与阈值。
    pub fn set_armor_overlay_lod(&mut self, lod: ArmorOverlayLod) {
        self.dim.spaces.armor_draw.set_lod(lod);
    }

    /// 读取当前载具装甲叠加层 LOD 配置。
    #[must_use]
    pub fn armor_overlay_lod(&self) -> ArmorOverlayLod {
        self.dim.spaces.armor_draw.lod()
    }

    /// 取走本帧待交给 `client/blastfx` 或粒子系统的装甲火花/烟尘/断缝爆裂反馈。
    pub fn take_armor_fx(&mut self) -> Vec<ArmorFxCue> {
        self.dim.spaces.armor_draw.take_fx_cues()
    }
}

#[cfg(test)]
mod tests;
