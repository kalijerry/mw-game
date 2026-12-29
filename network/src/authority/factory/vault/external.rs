//! 服务端外接口旁的箱子：找出是哪些、里面有多少，以及一次存取怎么分。

use super::ports::PortWorld;
use super::FactoryHost;
use mw_coord::Coord;
use mw_mod_containers::Containers;
use mw_world::{BlockAccess, BlockPos, BlockRegistry};
use std::collections::BTreeMap;

impl FactoryHost {
    /// 玩家的随身终端连不连 `pos` 所在的网。
    pub(in crate::authority) fn vault_accepts(&self, who: u64, pos: [Coord; 3]) -> bool {
        let at = BlockPos::new(pos[0], pos[1], pos[2]);
        let vault = self.vault.as_ref();
        vault.is_some_and(|v| v.net.pocket_accepts(who, at))
    }

    /// 玩家亲自绑定过、且和 `pos` 是同一张网。
    pub(in crate::authority) fn vault_bound(&self, who: u64, pos: [Coord; 3]) -> bool {
        let at = BlockPos::new(pos[0], pos[1], pos[2]);
        let vault = self.vault.as_ref();
        vault.is_some_and(|v| v.net.pocket_bound(who, at))
    }

    pub(in crate::authority) fn vault_dock(&mut self, who: u64, pos: [Coord; 3]) {
        if let Some(v) = self.vault.as_mut() {
            v.net
                .pocket_dock(who, BlockPos::new(pos[0], pos[1], pos[2]));
        }
    }

    pub(in crate::authority) fn vault_charged(&self, who: u64) -> bool {
        self.vault
            .as_ref()
            .is_some_and(|v| v.net.pocket_charge(who) > 0)
    }

    pub(in crate::authority) fn vault_spend(&mut self, who: u64) {
        if let Some(v) = self.vault.as_mut() {
            v.net.pocket_spend(who);
        }
    }

    /// `pos` 处是不是无线接入点。
    /// `pos` 处无线接入点的覆盖半径，格。
    pub(in crate::authority) fn vault_point_radius(&self, pos: [Coord; 3]) -> i64 {
        let at = BlockPos::new(pos[0], pos[1], pos[2]);
        self.vault.as_ref().map_or(0, |v| v.net.point_radius(at))
    }

    pub(in crate::authority) fn vault_is_point(&self, pos: [Coord; 3]) -> bool {
        let at = BlockPos::new(pos[0], pos[1], pos[2]);
        self.vault.as_ref().is_some_and(|v| {
            let id = self.mirror.block(at);
            let def = id.and_then(|id| v.blocks.def(id));
            def.is_some_and(|d| d.name == mw_vault_host::POINT_BLOCK)
        })
    }

    /// 终端 `pos` 经外接口够得着的箱子，以及里面可并进网络的物品。
    pub(in crate::authority) fn vault_external(
        &mut self,
        pos: [Coord; 3],
        chests: &mut Containers,
    ) -> (Vec<[Coord; 3]>, BTreeMap<u32, u64>) {
        let Some(v) = self.vault.as_mut() else {
            return Default::default();
        };
        let at = BlockPos::new(pos[0], pos[1], pos[2]);
        let mut world = PortWorld {
            world: &self.mirror,
            blocks: &v.blocks,
            chests,
            items: &v.items,
            playing_jukeboxes: &self.playing_jukeboxes,
        };
        let boxes = v.net.external_boxes(at, &mut world);
        let stock = mw_vault_host::box_stock(&mut world, &boxes, &v.items);
        (boxes, stock)
    }

    /// 存取 `qty` 件 `item` 时盘里那部分是多少：取出按盘里现有的，存入按盘里装得下的。
    pub(in crate::authority) fn vault_disk_share(
        &mut self,
        pos: [Coord; 3],
        item: &str,
        qty: u32,
        taking: bool,
    ) -> Option<u32> {
        let v = self.vault.as_mut()?;
        let at = BlockPos::new(pos[0], pos[1], pos[2]);
        let key = v.items.resource_id(item)?;
        let share = if taking {
            v.net.disk_total(at, key).min(u64::from(qty))
        } else {
            v.net.disk_room(at, key, u64::from(qty))
        };
        u32::try_from(share).ok()
    }
}
