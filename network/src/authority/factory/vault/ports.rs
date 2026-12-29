//! 服务端的库网导入导出口：规则在 `mw_vault_host`，这里把世界、箱子和储罐接给它。
//!
//! 箱子的改动与工厂线写箱子一样不进交接日志：崩溃重放按游戏时间重新算出。

use super::FactoryHost;
use mw_coord::Coord;
use mw_items::{ItemRegistry, ItemStack};
use mw_mod_containers::hopper::{port, HopperWorld};
use mw_mod_containers::{Chest, Containers};
use mw_world::{BlockAccess, BlockPos, BlockRegistry, World};
use std::collections::BTreeSet;

pub(super) struct PortWorld<'a> {
    pub(super) world: &'a World,
    pub(super) blocks: &'a dyn BlockRegistry,
    pub(super) chests: &'a mut Containers,
    /// 库网自己的物品表。和箱子那份互不相通，进出时附加数据的句柄要换过来。
    pub(super) items: &'a ItemRegistry,
    /// 当前正在播放、禁止库网导入端口抽盘的唱片机坐标集合。
    pub(super) playing_jukeboxes: &'a BTreeSet<[Coord; 3]>,
}

fn at(p: [Coord; 3]) -> BlockPos {
    BlockPos::new(p[0], p[1], p[2])
}

impl HopperWorld for PortWorld<'_> {
    fn block_name(&self, pos: [Coord; 3]) -> Option<&str> {
        let id = self.world.block(at(pos))?;
        self.blocks.def(id).map(|d| d.name.as_str())
    }

    fn slots(&mut self, pos: [Coord; 3]) -> Option<Vec<Option<ItemStack>>> {
        self.block_name(pos).and_then(port)?;
        // 换算抽屉按小件记数，口不直接改。
        let chest = self.chests.get(pos).filter(|c| !Chest::converting(c))?;
        let own = |s: ItemStack| self.items.adopt(s, chest.items());
        Some(chest.slots().iter().map(|s| s.map(own)).collect())
    }

    fn memory(&self, pos: [Coord; 3]) -> Option<mw_mod_containers::Memory> {
        self.chests.get(pos)?.memory().cloned()
    }

    fn set_slots(&mut self, pos: [Coord; 3], slots: Vec<Option<ItemStack>>) {
        let theirs = std::sync::Arc::clone(self.chests.items());
        let back = |s: ItemStack| theirs.adopt(s, self.items);
        let slots = slots.into_iter().map(|s| s.map(back)).collect();
        self.chests.set_slots(pos, slots);
    }

    fn allows(&self, from: [Coord; 3], target: [Coord; 3]) -> bool {
        let locks = &self.chests.locks;
        let owner = locks.get(from).map_or(0, |a| a.owner());
        locks.allows(target, owner)
    }

    fn jukebox_can_extract(&self, pos: [Coord; 3]) -> bool {
        !self.playing_jukeboxes.contains(&pos)
    }
}

impl FactoryHost {
    /// 绑定本刻正在播放的唱片机集合，避免库网导入端口抽走播放中的唱片。
    pub(in crate::authority) fn bind_playing_jukeboxes(&mut self, playing: BTreeSet<[Coord; 3]>) {
        self.playing_jukeboxes = playing;
    }

    /// 恢复开头或日志刚改过地形时，查询接口前先把方块变动交给库网。
    pub(in crate::authority) fn port_mirror_stale(&self, terrain_end: u64) -> bool {
        self.vault.is_some() && self.terrain_cursor != Some(terrain_end)
    }

    pub(in crate::authority) fn has_vault_ports(&mut self) -> bool {
        self.vault.as_mut().is_some_and(|v| v.net.has_ports())
    }

    /// 导入导出口紧挨着的格子；里面的熔炉要先补算到现在，口才能动。
    pub(in crate::authority) fn vault_port_neighbors(&mut self) -> Vec<[Coord; 3]> {
        let Some(v) = self.vault.as_mut() else {
            return Vec::new();
        };
        let mut out = Vec::new();
        for p in v.net.port_positions() {
            for d in [-1, 1] {
                out.push([p.x + d, p.y, p.z]);
                out.push([p.x, p.y + d, p.z]);
                out.push([p.x, p.y, p.z + d]);
            }
        }
        out
    }

    /// 库存信号口现在要送进电路的强度。
    pub(in crate::authority) fn vault_signals(&self) -> Vec<(BlockPos, Option<u8>)> {
        let vault = self.vault.as_ref();
        vault.map_or_else(Vec::new, |v| v.net.signal_outputs().collect())
    }

    pub(in crate::authority::factory) fn vault_port_step(&mut self, left: u64) -> (u64, u64) {
        self.vault
            .as_mut()
            .map_or((left, left), |v| v.net.port_step(left))
    }

    /// 导入导出口按游戏时间搬物品和液体，返回是否搬动过。
    pub(in crate::authority::factory) fn tick_vault_ports(
        &mut self,
        dt_ms: u64,
        chests: &mut Containers,
    ) -> bool {
        let Some(v) = self.vault.as_mut() else {
            return false;
        };
        let mut world = PortWorld {
            world: &self.mirror,
            blocks: &v.blocks,
            chests,
            items: &v.items,
            playing_jukeboxes: &self.playing_jukeboxes,
        };
        let tanks = (&mut self.state, &self.mirror);
        v.net.tick_ports(&mut world, &v.items, dt_ms, Some(tanks))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    #[test]
    fn port_world_blocks_extracting_playing_jukebox() {
        let items = Arc::new(ItemRegistry::from_json(r#"{"items":[],"recipes":[]}"#).unwrap());
        let world = World::new();
        let blocks = mw_world::Registry::new();
        let mut chests = Containers::new(items.clone());
        let jb = [4, 1, 2];
        let mut playing = BTreeSet::new();
        playing.insert(jb);
        let port = PortWorld {
            world: &world,
            blocks: &blocks,
            chests: &mut chests,
            items: &items,
            playing_jukeboxes: &playing,
        };
        assert!(!port.jukebox_can_extract(jb));
        assert!(port.jukebox_can_extract([4, 1, 3]));
        let idle = BTreeSet::new();
        let port_idle = PortWorld {
            world: &world,
            blocks: &blocks,
            chests: &mut chests,
            items: &items,
            playing_jukeboxes: &idle,
        };
        assert!(port_idle.jukebox_can_extract(jb));
    }
}
