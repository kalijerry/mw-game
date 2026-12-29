//! `"frontier"` 预设下的远景高塔与奇观轮廓对接 `mw-landmark`。
//!
//! 仅在 `"frontier"` 预设下通过纯坐标、零区块加载的 [`mw_sites::sites_in_rect`]
//! 查询 `Tier 1B` 高塔与预留 `Tier 0` 奇观的 [`CoarseBox`] 剪影，转换为 [`Cells`]
//! 后交由 [`Landmarks`] 执行两档粗网格化与已加载真区块剔除。

use crate::LandmarkUpdate;
use glam::DVec3;
use mw_landmark::{Cells, Landmarks, Name};
use mw_scene::voxel::SpaceId;
use mw_sites::{sites_in_rect, CoarseBox, ExclusionSet, FRONTIER_PRESET};
use mw_stream::SlotMap;
use mw_world::{BlockId, BlockPos, BlockRegistry, ChunkPos, Coord, Registry};
use mw_worldgen::climate::LatticeClimate;
use mw_worldgen::terrain::LayeredTerrain;
use std::collections::BTreeMap;
use std::sync::Arc;

/// 与巨型建筑远景编号段严格错开（`3 << 30` vs `(3 << 30) + (1 << 28)`）。
const FRONTIER_FIRST_ID: u32 = (3 << 30) + (1 << 28);
/// 相机水平移动至少这么多格才重新查询 `sites_in_rect`。
const REFRESH_STEP: i64 = 64;
/// 远景站点查询半径上下限（格）。
const MIN_QUERY_RADIUS: i64 = 256;
const MAX_QUERY_RADIUS: i64 = 768;

/// 静态远景名称映射（严格匹配 `mw_landmark::Name` 生命周期要求）。
pub const fn site_label(tier: u8, archetype: u16) -> &'static str {
    match (tier, archetype) {
        (0, 0) => "frontier_wonder_cavern_citadel",
        (0, 1) => "frontier_wonder_windcarved_arch",
        (0, 2) => "frontier_wonder_resonance_ring",
        (0, 3) => "frontier_wonder_rift_obelisk",
        (0, _) => "frontier_wonder",
        (2, 0) => "frontier_tower_cantilever_beacon",
        (2, 1) => "frontier_tower_spiral_observatory",
        (2, 2) => "frontier_tower_canyon_viaduct",
        (2, 3) => "frontier_tower_geothermal_spire",
        (2, 4) => "frontier_tower_chain_skywatch",
        _ => "frontier_site",
    }
}

/// 将 `CoarseBox` 语义着色索引映射为注册表中的底座方块。
fn shade_block(registry: &Registry, shade: u8) -> Option<BlockId> {
    let primary = match shade {
        0 => "base:stone",
        1 => "base:cobble",
        2 => "base:planks",
        3 => "base:iron_block",
        4 => "base:copper_block",
        5 => "base:cloth_blue",
        6 => "base:cloth_red",
        7 => "base:cooled_basalt",
        _ => "base:stone",
    };
    registry
        .lookup(primary)
        .or_else(|| registry.lookup("base:stone"))
        .or_else(|| registry.lookup("base:cobble"))
}

/// 将一组粗粒度 `CoarseBox` 剪影转换为去重后的外壳 `Cells`（零区块加载）。
pub fn silhouette_to_cells(boxes: &[CoarseBox], registry: &Registry) -> Cells {
    let mut map: BTreeMap<[Coord; 3], BlockId> = BTreeMap::new();
    for bx in boxes {
        let Some(block) = shade_block(registry, bx.shade) else {
            continue;
        };
        let [x0, y0, z0] = bx.min;
        let [x1, y1, z1] = bx.max;
        for y in y0..=y1 {
            for z in z0..=z1 {
                for x in x0..=x1 {
                    let shell = x == x0 || x == x1 || y == y0 || y == y1 || z == z0 || z == z1;
                    if shell {
                        map.insert([x, y, z], block);
                    }
                }
            }
        }
    }
    map.into_iter()
        .map(|([x, y, z], id)| (BlockPos::new(x, y, z), id))
        .collect()
}

/// 持有 `"frontier"` 预设的远景 `Landmarks` 实例与轻量站点剪影缓存。
#[derive(Default)]
pub struct FrontierLandmarks {
    landmarks: Option<Landmarks>,
    last_key: Option<(i64, i64, i64, i64)>,
    silhouettes: BTreeMap<Name, Vec<CoarseBox>>,
}

impl FrontierLandmarks {
    /// 撤下全部已上传的前沿远景地标并返回其空间编号。
    pub fn withdraw(&mut self) -> Vec<SpaceId> {
        self.landmarks
            .as_mut()
            .map_or_else(Vec::new, Landmarks::withdraw)
    }

    /// 返回当前前沿远景相对眼睛位置与视距的可达半径。
    pub fn reach(&self, eye: DVec3, sight: f32) -> f32 {
        self.landmarks.as_ref().map_or(0.0, |l| l.reach(eye, sight))
    }

    fn refresh(&mut self, seed: i64, center: [i64; 2], radius: i64) {
        let key = (seed, center[0], center[1], radius);
        if let Some((ls, lx, lz, lr)) = self.last_key {
            let moved = (center[0] - lx).abs().max((center[1] - lz).abs());
            if ls == seed && moved < REFRESH_STEP && lr >= radius {
                return;
            }
        }
        self.last_key = Some(key);
        let terrain = LayeredTerrain::default();
        let climate = LatticeClimate::default();
        let ex = ExclusionSet::empty();
        let rect = [
            center[0] - radius,
            center[1] - radius,
            center[0] + radius,
            center[1] + radius,
        ];
        // 查询 Tier <= 2，仅保留 Tier 0（预留奇观）与 Tier 1B（高塔）。
        let sites = sites_in_rect(seed, &terrain, &climate, &ex, rect, 2);
        self.silhouettes.clear();
        for s in sites {
            if s.tier != 0 && s.tier != 2 {
                continue;
            }
            let pos = BlockPos::new(s.anchor[0], s.anchor[1], s.anchor[2]);
            let name: Name = (site_label(s.tier, s.archetype), pos);
            self.silhouettes.insert(name, s.silhouette);
        }
    }

    /// 仅在 `"frontier"` 预设下将附近 `Tier 1B`/`Tier 0` 剪影接入 `mw-landmark`。
    #[allow(clippy::too_many_arguments)]
    pub fn paint(
        &mut self,
        preset: &str,
        seed: i64,
        eye: DVec3,
        sight: f32,
        registry: Option<&Arc<Registry>>,
        slots: Option<&SlotMap>,
        drawn: impl Fn(ChunkPos) -> bool,
    ) -> LandmarkUpdate {
        if preset != FRONTIER_PRESET {
            return LandmarkUpdate::default();
        }
        let radius = (sight as i64).clamp(MIN_QUERY_RADIUS, MAX_QUERY_RADIUS);
        let center = [eye.x.floor() as i64, eye.z.floor() as i64];
        self.refresh(seed, center, radius);
        if self.landmarks.is_none() {
            let (Some(registry), Some(slots)) = (registry, slots) else {
                return LandmarkUpdate::default();
            };
            if self.silhouettes.is_empty() {
                return LandmarkUpdate::default();
            }
            self.landmarks = Some(Landmarks::new(
                registry.clone(),
                slots.clone(),
                FRONTIER_FIRST_ID,
            ));
        }
        let Some(all) = &mut self.landmarks else {
            return LandmarkUpdate::default();
        };
        let wanted: Vec<Name> = self.silhouettes.keys().copied().collect();
        let silhouettes = &self.silhouettes;
        all.follow(&wanted, |name| {
            let boxes = silhouettes.get(name).cloned().unwrap_or_default();
            move |registry: &Registry| silhouette_to_cells(&boxes, registry)
        });
        LandmarkUpdate {
            gone: all.take_gone(),
            draws: all.frame(eye, sight, drawn),
        }
    }
}

#[cfg(test)]
mod tests;
