//! 园区管廊在工厂运行态里的接线：按整刻搬运、读写存档、页面数据和按钮。

use mw_mod_utility::{Class, ParkView, Part};
use mw_save::StateStore;
use mw_world::BlockPos;

use crate::domains::{load_domain, UTILITY};
use crate::FactoryState;

impl FactoryState {
    /// 到点就搬一次流体，返回这一步最多能走多久而不跨过下一次。
    pub(crate) fn apply_park(&mut self) -> u64 {
        let now = self.industry.now_ms();
        let industry = &self.industry;
        self.park
            .tick(&industry.shop.factory, now, |id| industry.fluid_key(id));
        let slice = self.park.slice_left(now);
        self.offer_steam_ports();
        slice
    }

    /// 贴着余热锅炉的进口站收抽出来的蒸汽。
    fn offer_steam_ports(&mut self) {
        let Some(steam) = self.industry.shop.fluid_id("steam") else {
            return;
        };
        let inlets = self.park.inlets();
        self.industry.shop.factory.set_steam_ports(steam, inlets);
    }

    /// `pos` 处管廊站的页面数据；不是进出口站或气柜为 `None`。
    pub fn park_view(&self, pos: BlockPos) -> Option<ParkView> {
        let part = self.park.station(pos)?;
        let reading = self.park.reading(pos);
        let holder = part == Part::Holder;
        let level = holder.then(|| {
            let factory = &self.industry.shop.factory;
            let id = factory.machines.machine_at(pos)?;
            let tank = factory.machine_tank(id, false, 0)?;
            let tank = tank.read().unwrap_or_else(|e| e.into_inner());
            Some((u64::from(tank.amount()), u64::from(tank.capacity())))
        });
        let ledger = self.park.ledger();
        Some(ParkView {
            part,
            priority: self.park.priority(pos),
            fluid: reading
                .fluid
                .and_then(|f| self.industry.fluid_key(f))
                .map(str::to_owned),
            moved: reading.moved,
            short: reading.short,
            level: level.flatten(),
            ledger: ledger
                .accounts
                .iter()
                .map(|(k, a)| (k.clone(), *a))
                .collect(),
            coal: ledger.coal(),
        })
    }

    pub(crate) fn press_park(&mut self, p: BlockPos, key: &str) -> bool {
        key == "park_priority" && self.park.cycle_priority(p)
    }

    pub(crate) fn park_pressable(&self, p: BlockPos, key: &str) -> bool {
        key == "park_priority" && self.park.station(p) == Some(Part::Outlet)
    }

    /// 取走管廊的进展，供任务书计数。
    pub fn take_park_milestones(&mut self) -> Vec<&'static str> {
        self.park.take_milestones()
    }

    pub(crate) fn load_park(&mut self, store: &mut dyn StateStore) {
        load_domain(store, UTILITY, "园区管廊状态", |b| self.park.load(b));
    }

    pub(crate) fn save_park(&self, store: &mut dyn StateStore, failed: &mut Vec<String>) {
        if let Err(e) = store.write_state(UTILITY, &self.park.save()) {
            failed.push(format!("{UTILITY}：{e}"));
        }
    }
}

/// 流体归类，页面和测试共用。
pub fn park_class(fluid: &str) -> Option<Class> {
    mw_mod_utility::class_of(fluid)
}
