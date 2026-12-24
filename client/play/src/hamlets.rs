//! 自然小村在单机宿主里的接线：生成器接上小村，玩家走近时让村民住进去。
//!
//! 选址与布局在 `mw-hamlet`。每座村子只住一次，记在村庄存档里。

use crate::game::VoxelGame;
use mw_hamlet::{landmarks, residents, sites_in, Cell, BLOCKS};
use mw_world::{BlockAccess, BlockPos, BlockRegistry, Coord};
use mw_worldgen::terrain::LayeredTerrain;

/// 玩家离村子这么近（格）时让村民住进去。
const NEAR: i64 = 48;
/// 查一次的间隔（游戏毫秒）。
const EVERY_MS: u64 = 1_000;

/// 仅在 `"frontier"` 预设下查询小屋宝箱的确定性战利品；默认预设返回空列表。
#[allow(dead_code)]
pub(crate) fn frontier_hut_loot(
    preset: &str,
    seed: i64,
    site_id: u64,
    chest_tag: u16,
) -> Vec<mw_sites::LootEntry> {
    if preset == mw_sites::FRONTIER_PRESET {
        mw_sites::hut_chest_loot(seed, mw_sites::SITE_VERSION, site_id, chest_tag)
    } else {
        Vec::new()
    }
}

/// 仅在 `"frontier"` 预设下查询高塔宝箱的确定性战利品；默认预设返回空列表。
#[allow(dead_code)]
pub(crate) fn frontier_tower_loot(
    preset: &str,
    seed: i64,
    site_id: u64,
    chest_tag: u16,
) -> Vec<mw_sites::LootEntry> {
    if preset == mw_sites::FRONTIER_PRESET {
        mw_sites::tower_chest_loot(seed, mw_sites::SITE_VERSION, site_id, chest_tag)
    } else {
        Vec::new()
    }
}

/// 仅在 `"frontier"` 预设下查询地牢宝箱的确定性战利品；默认预设返回空列表。
#[allow(dead_code)]
pub(crate) fn frontier_dungeon_loot(
    preset: &str,
    seed: i64,
    site_id: u64,
    archetype: u16,
    room_tag: u16,
) -> Vec<mw_sites::LootEntry> {
    if preset == mw_sites::FRONTIER_PRESET {
        mw_sites::dungeon_chest_loot(seed, mw_sites::SITE_VERSION, site_id, archetype, room_tag)
    } else {
        Vec::new()
    }
}

/// 仅在 `"frontier"` 预设下查询奇观宝箱的确定性战利品（挂载空或注入 `SitePackExt`）。
#[allow(dead_code)]
pub(crate) fn frontier_wonder_loot(
    preset: &str,
    seed: i64,
    site_id: u64,
    archetype: u16,
    room_tag: u16,
    ext: &mw_sites::SitePackExt,
) -> Vec<mw_sites::LootEntry> {
    if preset == mw_sites::FRONTIER_PRESET {
        mw_sites::wonder_chest_loot_with_ext(
            seed,
            mw_sites::SITE_VERSION,
            site_id,
            archetype,
            room_tag,
            ext,
        )
    } else {
        Vec::new()
    }
}

impl VoxelGame {
    pub(crate) fn found_hamlets(&mut self) {
        let now = self.actor_sim_ms();
        if now < self.utility.hamlet_check_ms {
            return;
        }
        self.utility.hamlet_check_ms = now + EVERY_MS;
        if self.generator.preset == mw_sites::FRONTIER_PRESET {
            crate::frontier_villages::found_frontier_villages(self);
            return;
        }
        let p = self.player.body.pos;
        let (x, z) = (p.x.floor() as i64, p.z.floor() as i64);
        let terrain = LayeredTerrain::default();
        let near = sites_in(
            self.seed(),
            &terrain,
            [x - NEAR, z - NEAR],
            [x + NEAR, z + NEAR],
        );
        for site in near {
            if self.dim.village.is_founded(site.cell) {
                continue;
            }
            // 井对得上才算这里真的生成过村子：别的世界类型和还没装载的区块都对不上。
            let built = landmarks(&site).into_iter().all(|([x, y, z], cell)| {
                let at = BlockPos::new(x as Coord, y as Coord, z as Coord);
                let want = self.registry.lookup(BLOCKS[cell as usize]);
                cell != Cell::Air && self.dim.streamer.world().block(at) == want
            });
            if !built {
                continue;
            }
            let mut moved_in = false;
            for [x, y, z] in residents(&site) {
                let at = BlockPos::new(x as Coord, y as Coord, z as Coord);
                moved_in |= self.invite_villager(at).is_some();
            }
            if moved_in {
                self.dim.village.found(site.cell);
            }
        }
    }
}
