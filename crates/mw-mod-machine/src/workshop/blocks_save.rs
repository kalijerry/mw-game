//! 加工与供电方块状态的存取。

use super::Workshop;
use mw_items::ItemId as Item;
use mw_items::ItemRegistry;
use mw_machine::{ItemId, ItemNames, MachinesSave, PowerSave};
use mw_runtime::{StateStore, StoreError};

struct Names<'a>(&'a ItemRegistry);

impl ItemNames for Names<'_> {
    fn name(&self, id: ItemId) -> Option<String> {
        ((id as usize) < self.0.len()).then(|| self.0.get(Item(id)).key.clone())
    }

    fn id(&self, name: &str) -> Option<ItemId> {
        self.0.id(name).map(|i| i.0)
    }
}

impl Workshop {
    /// 按名称和方块坐标保存加工状态与发电机、电池的旧存档域。
    pub fn save_blocks(&mut self, store: &mut dyn StateStore) -> Vec<(String, StoreError)> {
        let snap_m = self
            .pages
            .snapshot_machines(&self.factory, std::sync::Arc::clone(&self.item_keys));
        let mut failed = self.pages.write_machines_snapshot(store, snap_m);
        let snap_p = self.pages.snapshot_power(&self.factory);
        failed.extend(self.pages.write_power_snapshot(store, snap_p));
        failed.extend(self.save_wires(store));
        failed
    }

    /// 采集机器与电力快照并交出分页账本，供后台线程编码落盘；同时写出体量较小的线路域。
    pub fn save_blocks_deferred(
        &mut self,
        store: &mut dyn StateStore,
    ) -> (
        Vec<(String, StoreError)>,
        mw_machine::MachinesSnapshot,
        mw_machine::PowerSnapshot,
        mw_machine::BlockPages,
    ) {
        let snap_m = self
            .pages
            .snapshot_machines(&self.factory, std::sync::Arc::clone(&self.item_keys));
        let snap_p = self.pages.snapshot_power(&self.factory);
        let failed = self.save_wires(store);
        let pages = std::mem::take(&mut self.pages);
        (failed, snap_m, snap_p, pages)
    }

    /// 后台存档成功后收回更新过的分页账本。
    pub fn restore_pages(&mut self, pages: mw_machine::BlockPages) {
        self.pages = pages;
    }
    /// 区块加载之前读取旧域，等待相应的方块到位。
    pub fn load_blocks(&mut self, store: &mut dyn StateStore) -> Vec<String> {
        let names = Names(&self.items);
        let mut machines = MachinesSave {
            factory: &mut self.factory,
            names: &names,
        };
        let mut problems = self.pages.load_machines(store, &mut machines);
        let mut power = PowerSave {
            factory: &mut self.factory,
        };
        problems.extend(self.pages.load_power(store, &mut power));
        problems.extend(self.load_wires(store));
        problems
    }
}
