//! 默认预设下自然小村的远景轮廓对接 `mw-landmark`。
//!
//! 超出区块流式加载范围的小村通过纯坐标、零区块加载的 [`mw_hamlet::sites_in`] 查询，
//! 再用填实屋子内部的 [`mw_hamlet::silhouette_cells`] 交由 [`Landmarks`] 建两档粗网格并按
//! 已上屏的真区块逐段让开。不改变村子的选址与真实方块布局。

use crate::LandmarkUpdate;
use glam::DVec3;
use mw_hamlet::{silhouette_cells, sites_in, Site, BLOCKS};
use mw_landmark::{Cells, Landmarks, Name};
use mw_scene::voxel::SpaceId;
use mw_stream::SlotMap;
use mw_world::{BlockPos, BlockRegistry, ChunkPos, Registry};
use mw_worldgen::terrain::LayeredTerrain;
use std::collections::BTreeMap;
use std::sync::Arc;

/// 与巨型建筑远景（`3 << 30`）及前沿地标（`+ (1 << 28)`）编号段错开。
const HAMLET_FIRST_ID: u32 = (3 << 30) + (2 << 28);
/// 相机水平移动至少这么多格才重新查询附近小村。
const REFRESH_STEP: i64 = 64;
/// 远景小村查询半径上下限（格）。
const MIN_QUERY_RADIUS: i64 = 256;
const MAX_QUERY_RADIUS: i64 = 1024;
const SITE_LABEL: &str = "hamlet";

/// 把一座小村的远景轮廓转换成 `mw-landmark` 的世界坐标方块清单。
pub fn hamlet_cells(site: &Site, registry: &Registry) -> Cells {
    let ids: Vec<_> = BLOCKS.iter().map(|n| registry.lookup(n)).collect();
    silhouette_cells(site)
        .into_iter()
        .filter_map(|([x, y, z], cell)| {
            let id = ids.get(cell as usize).copied().flatten()?;
            Some((BlockPos::new(x, y, z), id))
        })
        .collect()
}

/// 持有默认预设主世界小村远景的 `Landmarks` 实例与轻量选址缓存。
#[derive(Default)]
pub struct HamletLandmarks {
    landmarks: Option<Landmarks>,
    last_key: Option<(i64, i64, i64, i64)>,
    sites: BTreeMap<Name, Site>,
}

impl HamletLandmarks {
    /// 撤下全部已上传的小村远景地标并返回其空间编号。
    pub fn withdraw(&mut self) -> Vec<SpaceId> {
        self.landmarks
            .as_mut()
            .map_or_else(Vec::new, Landmarks::withdraw)
    }

    /// 返回当前小村远景相对眼睛位置与视距的可达半径。
    pub fn reach(&self, eye: DVec3, sight: f32) -> f32 {
        self.landmarks.as_ref().map_or(0.0, |l| l.reach(eye, sight))
    }

    fn refresh(&mut self, seed: i64, center: [i64; 2], radius: i64) {
        if let Some((ls, lx, lz, lr)) = self.last_key {
            let moved = (center[0] - lx).abs().max((center[1] - lz).abs());
            if ls == seed && moved < REFRESH_STEP && lr >= radius {
                return;
            }
        }
        self.last_key = Some((seed, center[0], center[1], radius));
        let terrain = LayeredTerrain::default();
        let min = [center[0] - radius, center[1] - radius];
        let max = [center[0] + radius, center[1] + radius];
        self.sites.clear();
        for site in sites_in(seed, &terrain, min, max) {
            let pos = BlockPos::new(site.x, site.y, site.z);
            self.sites.insert((SITE_LABEL, pos), site);
        }
    }

    /// 在给定种子与相机视距下推进小村远景地标，返回本帧需要撤下与绘制的更新。
    pub fn paint(
        &mut self,
        seed: Option<i64>,
        eye: DVec3,
        sight: f32,
        registry: Option<&Arc<Registry>>,
        slots: Option<&SlotMap>,
        drawn: impl Fn(ChunkPos) -> bool,
    ) -> LandmarkUpdate {
        let Some(seed) = seed else {
            let gone = self.withdraw();
            *self = Self::default();
            return LandmarkUpdate {
                gone,
                draws: Vec::new(),
            };
        };
        let previous = self.last_key;
        let first = self.landmarks.is_none();
        let radius = (sight as i64).clamp(MIN_QUERY_RADIUS, MAX_QUERY_RADIUS);
        let center = [eye.x.floor() as i64, eye.z.floor() as i64];
        self.refresh(seed, center, radius);
        if self.landmarks.is_none() {
            let (Some(registry), Some(slots)) = (registry, slots) else {
                return LandmarkUpdate::default();
            };
            if self.sites.is_empty() {
                return LandmarkUpdate::default();
            }
            self.landmarks = Some(Landmarks::new(
                registry.clone(),
                slots.clone(),
                HAMLET_FIRST_ID,
            ));
        }
        let Some(all) = &mut self.landmarks else {
            return LandmarkUpdate::default();
        };
        // 在同一选址窗口内只处理网格交接，不必每帧重建站点清单。
        if first || previous != self.last_key {
            let wanted: Vec<Name> = self.sites.keys().copied().collect();
            let sites = &self.sites;
            all.follow(&wanted, |name| {
                let site = sites.get(name).copied();
                move |registry: &Registry| {
                    site.map_or_else(Cells::new, |s| hamlet_cells(&s, registry))
                }
            });
        }
        LandmarkUpdate {
            gone: all.take_gone(),
            draws: all.frame(eye, sight, drawn),
        }
    }
}

#[cfg(test)]
mod tests;
