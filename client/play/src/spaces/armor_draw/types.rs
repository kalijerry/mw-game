//! 载具装甲视觉缓存与爆裂粒子线索类型定义。

use glam::{DVec3, Vec3};
use mw_fleet::{ArmorState, SeamId};
use mw_scene::scene::armor_overlay::{ArmorOverlayEntry, ArmorOverlayList};
use mw_scene::voxel::armor_deform::ArmorFaceDeform;
use mw_scene::voxel::Placement;
use mw_space_store::SpaceKey;
use mw_world::ChunkPos;
use std::collections::{BTreeMap, BTreeSet};

/// 装甲受击或断缝时发往 `client/blastfx` 与粒子层的反馈种类。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ArmorFxKind {
    /// 金属跳弹或凹陷火花。
    Spark,
    /// 重度受击或焦痕烟尘。
    Smoke,
    /// 平行条带接缝完全断裂爆裂。
    SeamBurst,
}

/// 一条世界空间的装甲粒子反馈线索（不含 GPU 句柄）。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ArmorFxCue {
    /// 所属载具空间编号。
    pub space: SpaceKey,
    /// 世界空间位置（双精度）。
    pub at: DVec3,
    /// 世界空间外法线方向。
    pub normal: Vec3,
    /// 粒子效果种类。
    pub kind: ArmorFxKind,
    /// 归一强度 `0.0..=1.0`。
    pub intensity: f32,
}

/// 单辆载具的装甲叠加层与增量变化缓存。
pub(super) struct VehicleArmorVisual {
    pub(super) mirror: ArmorState,
    pub(super) last_rev: u64,
    pub(super) last_sig: (usize, usize, usize, usize),
    pub(super) last_dents: BTreeMap<[i32; 3], i16>,
    pub(super) last_severed: BTreeSet<SeamId>,
    pub(super) deforms: BTreeMap<ChunkPos, Vec<ArmorFaceDeform>>,
    pub(super) entries: Vec<ArmorOverlayEntry>,
    pub(super) overlay: ArmorOverlayList,
    pub(super) place: Placement,
    pub(super) light: [f32; 2],
    pub(super) dirty_chunks: BTreeSet<ChunkPos>,
}

impl Default for VehicleArmorVisual {
    fn default() -> Self {
        Self {
            mirror: ArmorState::new(),
            last_rev: 0,
            last_sig: (0, 0, 0, 0),
            last_dents: BTreeMap::new(),
            last_severed: BTreeSet::new(),
            deforms: BTreeMap::new(),
            entries: Vec::new(),
            overlay: ArmorOverlayList::new(),
            place: Placement::REST,
            light: [0.0, 1.0],
            dirty_chunks: BTreeSet::new(),
        }
    }
}
