//! 站点出货盘：站点做出的东西每次推进后搬进盘里，窗口取出和物流管线都从盘里拿。
//!
//! 站点只需在视图上实现 [`Stocked`] 并认 `unload 物品 件数` 命令；盘由本宿主持有、随档。
//! 盘只出不进；方块拆除时盘里的东西掉落。

mod ports;
mod tray;

use crate::SiteHost;
use mw_items::ItemRegistry;
use mw_logistics::store::ItemStore;
use mw_mod_logistics::site::ChestAccess;
use mw_runtime::sites::world_link::Stocked;
use mw_runtime::sites::SiteViews;
use mw_save::{Reader, Writer};
use mw_world::{BlockAccess, BlockId, BlockPos, World};
use std::sync::{Arc, RwLock};
pub(crate) use tray::Tray;

/// 每种物品在一只盘里最多放多少；放不下的留在站点里。
const PER_ITEM: u32 = 256;

pub(crate) type Shelf = Arc<RwLock<Tray>>;

/// 各站点位置与可出货的（物品名、件数）。
type Stocks = Vec<(BlockPos, Vec<(String, u64)>)>;

/// 一个登记了出货的站点模块。
#[derive(Clone, Copy)]
pub(crate) struct StockWatch {
    stock: fn(&SiteHost) -> Stocks,
    accepts: fn(&SiteHost, BlockPos, &str) -> u64,
    pub(crate) held: fn(&SiteHost, BlockPos) -> Vec<(String, u64)>,
    target: &'static str,
    ports: bool,
}

fn stock<V: Stocked + Send + Sync + 'static>(host: &SiteHost) -> Stocks {
    let Some(views) = host.snapshot::<SiteViews<V>>() else {
        return Vec::new();
    };
    views
        .iter()
        .map(|(p, v)| (BlockPos::new(p.x, p.y, p.z), v.stock()))
        .collect()
}

fn accepts<V: Stocked + Send + Sync + 'static>(host: &SiteHost, pos: BlockPos, item: &str) -> u64 {
    let at = mw_runtime::BlockPos::new(pos.x, pos.y, pos.z);
    host.snapshot::<SiteViews<V>>()
        .and_then(|views| views.get(&at))
        .map_or(0, |v| v.accepts(item))
}

fn held<V: Stocked + Send + Sync + 'static>(host: &SiteHost, pos: BlockPos) -> Vec<(String, u64)> {
    let at = mw_runtime::BlockPos::new(pos.x, pos.y, pos.z);
    host.snapshot::<SiteViews<V>>()
        .and_then(|views| views.get(&at))
        .map_or_else(Vec::new, |v| v.held())
}

pub(crate) fn lock(shelf: &Shelf) -> std::sync::RwLockWriteGuard<'_, Tray> {
    shelf.write().unwrap_or_else(|e| e.into_inner())
}

impl SiteHost {
    /// 登记 `target` 站点（视图类型 `V`）出货：之后它做出的东西进出货盘。
    pub fn watch_stock<V: Stocked + Send + Sync + 'static>(&mut self, target: &'static str) {
        self.register_stock::<V>(target, false);
    }

    /// 和普通出货盘一样，另允许漏斗和库网导入口从相邻方块取成品。
    pub fn watch_port_stock<V: Stocked + Send + Sync + 'static>(&mut self, target: &'static str) {
        self.register_stock::<V>(target, true);
    }

    fn register_stock<V: Stocked + Send + Sync + 'static>(
        &mut self,
        target: &'static str,
        ports: bool,
    ) {
        self.stocks.push(StockWatch {
            ports,
            stock: stock::<V>,
            accepts: accepts::<V>,
            held: held::<V>,
            target,
        });
    }

    fn ships(&self, block: BlockId) -> bool {
        self.binding(block)
            .is_some_and(|b| self.stocks.iter().any(|w| w.target == b.target))
    }

    /// 把各站点现有的产物搬进出货盘。物品表里没有的东西留在站点里。
    pub(crate) fn collect(&mut self, items: &ItemRegistry) {
        if self.is_idle() {
            return;
        }
        self.remember_ids(items);
        for w in self.stocks.clone() {
            for (pos, list) in (w.stock)(self) {
                for (key, have) in list {
                    let Some(id) = items.id(&key) else {
                        continue;
                    };
                    let shelf = self.trays.entry(pos).or_default().clone();
                    let held = lock(&shelf).held(id.0).unwrap_or(0);
                    let n = u32::try_from(have)
                        .unwrap_or(u32::MAX)
                        .min(PER_ITEM.saturating_sub(held));
                    if n == 0 {
                        continue;
                    }
                    match self.command(w.target, "unload", pos, &format!("{key} {n}")) {
                        Ok(_) => *lock(&shelf).0.entry(id.0).or_default() += n,
                        Err(e) => eprintln!("站点出货失败：{e}"),
                    }
                }
            }
        }
    }

    /// `pos` 处的站点还能收几件 `item`；没有站点收它时为 `None`。
    pub(crate) fn room_for(&self, pos: BlockPos, item: &str) -> Option<u32> {
        self.stocks
            .iter()
            .map(|w| (w.accepts)(self, pos, item))
            .find(|&n| n > 0)
            .map(|n| u32::try_from(n).unwrap_or(u32::MAX))
    }

    /// 把玩家交来的物品送进站点；那里没有站点收它时返回 `false`。
    pub(crate) fn store(&mut self, pos: BlockPos, item: &str, n: u32) -> Result<bool, String> {
        let target = self
            .stocks
            .iter()
            .find(|w| (w.accepts)(self, pos, item) >= u64::from(n))
            .map(|w| w.target);
        let Some(target) = target else {
            return Ok(false);
        };
        self.command(target, "store", pos, &format!("{item} {n}"))?;
        Ok(true)
    }

    /// `pos` 处出货盘里某种物品的件数；那里没有盘时为 `None`。
    pub(crate) fn tray_count(&self, pos: BlockPos, item: u32) -> Option<u32> {
        self.trays.get(&pos).map(|t| {
            let t = t.read().unwrap_or_else(|e| e.into_inner());
            t.held(item).unwrap_or(0)
        })
    }

    /// 从出货盘取走至多 `n` 件；那里没有盘时为 `None`。
    pub(crate) fn tray_take(&mut self, pos: BlockPos, item: u32, n: u32) -> Option<u32> {
        self.trays.get(&pos).map(|t| lock(t).remove(item, n))
    }

    /// `pos` 处出货盘的内容（物品编号、件数），按编号升序。
    pub(crate) fn tray(&self, pos: BlockPos) -> Vec<(u32, u32)> {
        self.trays.get(&pos).map_or_else(Vec::new, |t| {
            let t = t.read().unwrap_or_else(|e| e.into_inner());
            t.0.iter().map(|(&i, &n)| (i, n)).collect()
        })
    }

    pub(crate) fn encode_trays(&self) -> Vec<u8> {
        let mut w = Writer::new();
        for (&pos, shelf) in &self.trays {
            let t = shelf.read().unwrap_or_else(|e| e.into_inner());
            for (&item, &n) in &t.0 {
                w.pos(pos).u32(item).u32(n);
            }
        }
        w.finish()
    }

    pub(crate) fn decode_trays(&mut self, bytes: &[u8]) -> Result<(), String> {
        let cut = |_| "出货盘长度错误".to_string();
        let mut r = Reader::new(bytes);
        let mut rows = Vec::new();
        while !r.is_empty() {
            let pos = r.pos().map_err(cut)?;
            rows.push((pos, r.u32().map_err(cut)?, r.u32().map_err(cut)?));
        }
        self.trays.clear();
        for (pos, item, n) in rows {
            lock(self.trays.entry(pos).or_default()).0.insert(item, n);
        }
        Ok(())
    }
}

impl crate::FactoryState {
    /// `pos` 处站点出货盘的内容（物品名、件数），供站点页列取出按钮。
    pub fn site_tray(&self, pos: BlockPos) -> Vec<(String, u32)> {
        let items = self.industry.items();
        let tray = self.sites.as_ref().map(|s| s.tray(pos)).unwrap_or_default();
        tray.into_iter()
            .filter(|&(id, _)| (id as usize) < items.len())
            .map(|(id, n)| (items.get(mw_items::ItemId(id)).key.clone(), n))
            .collect()
    }
}

/// 让管线把出货盘当成只出不进的箱子，其余照旧交给宿主的箱子。
pub(crate) struct WithTrays<'a, C> {
    pub chests: &'a mut C,
    pub sites: Option<&'a mut SiteHost>,
}

impl<C: ChestAccess> WithTrays<'_, C> {
    fn ships(&self, world: &World, pos: BlockPos) -> bool {
        self.sites
            .as_ref()
            .zip(world.block(pos))
            .is_some_and(|(s, b)| s.ships(b))
    }
}

impl<C: ChestAccess> ChestAccess for WithTrays<'_, C> {
    fn vacuum_chest(&mut self, world: &World, pos: BlockPos) {
        self.chests.vacuum_chest(world, pos);
    }
    fn ports(&self) -> Option<&mw_logistics::logistics_x_later::Ports> {
        self.chests.ports()
    }
    fn is_chest_block(&self, world: &World, pos: BlockPos) -> bool {
        self.ships(world, pos) || self.chests.is_chest_block(world, pos)
    }
    fn chest_endpoint(
        &mut self,
        world: &World,
        pos: BlockPos,
    ) -> Option<(usize, Arc<RwLock<dyn ItemStore>>)> {
        if self.ships(world, pos) {
            let shelf = self.sites.as_mut()?.trays.entry(pos).or_default().clone();
            let identity = Arc::as_ptr(&shelf) as *const () as usize;
            return Some((identity, shelf));
        }
        self.chests.chest_endpoint(world, pos)
    }
    fn is_collective(&self, world: &World, pos: BlockPos) -> bool {
        self.chests.is_collective(world, pos)
    }
    fn chest_identity(&self, pos: BlockPos) -> Option<usize> {
        let tray = self.sites.as_ref().and_then(|s| s.trays.get(&pos));
        match tray {
            Some(t) => Some(Arc::as_ptr(t) as *const () as usize),
            None => self.chests.chest_identity(pos),
        }
    }
    fn buffer_tier(&self, block: BlockId) -> Option<u8> {
        self.chests.buffer_tier(block)
    }
    fn is_device_block(&self, world: &World, pos: BlockPos) -> bool {
        self.chests.is_device_block(world, pos)
    }
    fn device_endpoint(
        &mut self,
        world: &World,
        pos: BlockPos,
    ) -> Option<Arc<RwLock<dyn ItemStore>>> {
        self.chests.device_endpoint(world, pos)
    }
}
