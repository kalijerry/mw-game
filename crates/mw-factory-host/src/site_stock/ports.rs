//! 只读出货盘的成品，不能经漏斗或库网反向投料。跨宿主物品按稳定名匹配。

use super::{lock, Shelf};
use crate::FactoryState;
use mw_items::ItemId;
use mw_world::{BlockAccess, BlockPos, World};

impl FactoryState {
    fn port_shelf(&self, world: &World, pos: BlockPos) -> Option<&Shelf> {
        let sites = self.sites.as_ref().filter(|s| s.blocked.is_none())?;
        let shelf = sites.trays.get(&pos)?;
        let binding = sites.binding(world.block(pos)?)?;
        sites
            .stocks
            .iter()
            .any(|w| w.ports && w.target == binding.target)
            .then_some(shelf)
    }

    /// 供漏斗预演。实际扣减与窗口手取一样，经过工厂差量和交接日志。
    pub fn port_tray(&self, world: &World, pos: BlockPos) -> Vec<(String, u32)> {
        if self.port_shelf(world, pos).is_some() {
            self.site_tray(pos)
        } else {
            Vec::new()
        }
    }

    /// 工厂推进时导入口即时收货。锁住盘直到接收方返回实际入库数，余货仍可手取。
    pub fn ship_to_port(
        &mut self,
        world: &World,
        pos: BlockPos,
        mut accept: impl FnMut(&str, u32) -> u32,
    ) {
        let Some(shelf) = self.port_shelf(world, pos) else {
            return;
        };
        let items = self.industry.items();
        lock(shelf).0.retain(|&id, count| {
            if (id as usize) < items.len() && *count > 0 {
                let taken = accept(&items.get(ItemId(id)).key, *count);
                *count = count.saturating_sub(taken);
            }
            *count > 0
        });
    }
}
