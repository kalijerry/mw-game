//! 自然小村在服务端的接线：玩家走近时让村民住进去。选址与布局在 `mw-hamlet`。
//!
//! 住进去不记日志，随边界存档落盘；所以这里不动村庄的修订号（那是给日志重放用的）。

use super::state::AuthorityState;
use super::terrain::{TerrainSnapshot, TERRAIN_ID};
use crate::dimension::DimensionId;
use anyhow::Result;
use mw_coord::Coord;
use mw_hamlet::{landmarks, residents, sites_in, Site, BLOCKS};
use mw_world::{Aabb, BlockPos, Registry, AIR};
use mw_worldgen::terrain::{HeightSource, LayeredTerrain};
use mw_worldgen::{Palette, WorldGen};
use std::sync::Arc;

/// 固定区块模式下也从钉选的快照复原布局，避免用默认地形寻村。
pub(super) fn fixed_mountains(
    meta: &mw_save::WorldMeta,
    regional: bool,
) -> Result<Option<Arc<dyn HeightSource>>> {
    if regional {
        return Ok(None);
    }
    let Some(def) =
        mw_worldgen::versioning::read_landscape(&meta.records).map_err(anyhow::Error::msg)?
    else {
        return Ok(None);
    };
    let mut reg = Registry::new();
    let p = Palette::register(&mut reg)
        .and_then(|p| p.with_loose_layers(&mut reg))
        .map_err(anyhow::Error::msg)?;
    let gen = WorldGen::mountains(meta.seed, p, &def).map_err(anyhow::Error::msg)?;
    Ok(Some(Arc::from(gen.height)))
}

/// 玩家离村子这么近（格）时让村民住进去。
const NEAR: Coord = 48;
/// 查一次的间隔（游戏毫秒）。
const EVERY_MS: u64 = 1_000;

/// 井对得上才算这里真的生成过村子：别的世界类型和没装载的区块都对不上。
fn built(st: &AuthorityState, site: &Site, mountains: bool) -> bool {
    let Some((_, terrain)) = st.world.snapshot_of::<TerrainSnapshot>(TERRAIN_ID) else {
        return false;
    };
    // 玩家可能已经拆掉台阶或引入积水。地基、脚和头所在区块全部就绪再入住。
    if mountains
        && !residents(site).into_iter().all(|[x, y, z]| {
            let at = |y| {
                let p = BlockPos::new(x, y, z);
                terrain.chunks.get(&p.chunk()).map(|c| c.get(p.local()))
            };
            at(y - 1).is_some_and(|id| st.catalog.block_table.collision_boxes(id) == [Aabb::FULL])
                && at(y) == Some(AIR)
                && at(y + 1) == Some(AIR)
        })
    {
        return false;
    }
    landmarks(site).into_iter().all(|([x, y, z], cell)| {
        let p = BlockPos::new(x as Coord, y as Coord, z as Coord);
        terrain.chunks.get(&p.chunk()).is_some_and(|chunk| {
            st.catalog
                .block_names
                .get(chunk.get(p.local()).0 as usize)
                .is_some_and(|n| n == BLOCKS[cell as usize])
        })
    })
}

impl AuthorityState {
    pub(super) fn step_hamlets(&mut self) -> Result<()> {
        let now = self.world.now_ms();
        if self.route.cur_dim != DimensionId::main() || now < self.wildlife.village.checked_ms {
            return Ok(());
        }
        self.wildlife.village.checked_ms = now + EVERY_MS;
        self.step_wandering()?;
        if self.server.world_info.2 == mw_sites::FRONTIER_PRESET {
            return super::frontier_villages::step_frontier_villages(self);
        }
        let seed = self.tools.angling.dim_seed(&self.route.cur_dim);
        let terrain = LayeredTerrain::default();
        let loader = self.main_loader();
        let fixed = self.server.fixed_mountains.clone();
        let height = loader
            .as_deref()
            .and_then(|l| l.mountain_height())
            .or(fixed.as_deref())
            .unwrap_or(&terrain);
        let mountains = height.mountains().is_some();
        for (_, feet) in self.online_feet() {
            let (x, z) = (feet[0].floor() as Coord, feet[2].floor() as Coord);
            let (min, max) = ([x - NEAR, z - NEAR], [x + NEAR, z + NEAR]);
            for site in sites_in(seed, height, min, max) {
                if self.wildlife.village.state.is_founded(site.cell)
                    || !built(self, &site, mountains)
                {
                    continue;
                }
                let mut moved_in = false;
                for home in residents(&site) {
                    let mm = [home[0] * 1000 + 500, home[1] * 1000, home[2] * 1000 + 500]
                        .map(|v| v as Coord);
                    // 村子所在区块还没进生物活动范围时这次请不来，下次再试。
                    if let Ok(id) = self.wildlife.spawn_villager(mm) {
                        let home = home.map(|v| v as Coord);
                        self.wildlife.village.state.settle(id, home);
                        moved_in = true;
                    }
                }
                if moved_in {
                    self.wildlife.village.state.found(site.cell);
                }
            }
        }
        Ok(())
    }
}
