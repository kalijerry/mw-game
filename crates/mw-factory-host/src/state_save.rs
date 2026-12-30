//! 工厂运行态读写各状态域的总入口；每个域的字节格式归各自的模块。

use crate::domains::*;
use crate::{residency, structure_shapes, FactoryState};
use mw_save::StateStore;

/// 后台存档成功后交回主线程复用的机器与电力分页账本。
pub struct SavedBlockPages(mw_machine::BlockPages);

/// 已在模拟线程完成快照、留待后台写盘线程编码落盘的机器与电力域。
pub struct DeferredBlocks {
    machines: mw_machine::MachinesSnapshot,
    power: mw_machine::PowerSnapshot,
    pages: mw_machine::BlockPages,
}

impl DeferredBlocks {
    /// 在写盘线程完成按页编码并写入存储批次，成功时交回更新后的分页账本。
    pub fn write(mut self, store: &mut dyn StateStore) -> Result<SavedBlockPages, Vec<String>> {
        let mut failed: Vec<String> = self
            .pages
            .write_machines_snapshot(store, self.machines)
            .into_iter()
            .chain(self.pages.write_power_snapshot(store, self.power))
            .map(|(d, e)| format!("{d}：{e}"))
            .collect();
        if failed.is_empty() {
            Ok(SavedBlockPages(self.pages))
        } else {
            failed.shrink_to_fit();
            Err(failed)
        }
    }
}

impl FactoryState {
    /// 读档后对齐时钟，把停放的库存、热力与冶炼物料装回。
    pub fn align(&mut self, now_ms: u64, store: &mut dyn StateStore) -> Result<(), String> {
        if let Err(e) = self.industry.shop.factory.plant.advance_to(now_ms) {
            eprintln!("存档里的工厂时钟推进失败，已跳过：{e}");
        }
        if let Some(pending) = self.pending.take() {
            pending.install(&mut self.industry.shop.factory);
        }
        if let Some(wells) = &self.industry.wells {
            wells.settle_to(now_ms);
        }
        if let Err(e) = self.industry.load_transit(store) {
            eprintln!("存档里的管线在途状态读不出，已跳过：{e}");
        }
        load_domain(store, THERMAL, "热力状态", |b| {
            self.thermal.load(b, now_ms)
        });
        load_domain(store, POWERPLANTS, "发电设备状态", |b| {
            for why in self.powerplants.load(b)? {
                eprintln!("存档里有一台发电设备读不出，只跳过这台：{why}");
            }
            Ok(())
        });
        load_domain(store, PLANT_HALLS, "厂房状态", |b| {
            self.plant.site.load(b)
        });
        load_domain(store, SEAPORT, "港口状态", |b| self.seaport.load(b));
        load_domain(store, LAUNCH, "发射场状态", |b| self.launch.load(b));
        load_domain(store, BEAM, "束线状态", |b| self.beams.load(b));
        self.load_hot_line(store);
        self.load_quantum(store);
        self.load_dense_works(store);
        load_domain(store, ANTIMATTER, "反物质状态", |b| {
            self.antimatter.load(b)
        });
        load_domain(store, DATACENTER, "机房状态", |b| {
            self.datacenters.load(b)
        });
        load_domain(store, BIOPROCESS, "神经机架状态", |b| {
            self.neural_racks.load(b)
        });
        load_domain(store, STOCK, "库存传感器状态", |b| {
            self.industry.stock.load(b)
        });
        load_domain(store, REGULATORS, "过程调节器设置", |b| {
            self.industry.regulators.load(b)
        });
        load_domain(store, CONTROL_ROOM, "控制室状态", |b| {
            self.industry.panels.load(b)
        });
        load_domain(store, HIGHBAY, "仓库状态", |b| self.highbay.load(b));
        load_domain(store, GRIDLINE, "线路状态", |b| self.gridline.load(b));
        load_domain(store, RAIL, "铁路状态", |b| self.rail.load(b));
        load_domain(store, HAUL, "大件运输状态", |b| self.haul.load(b));
        load_domain(store, CONTRACT, "工程合同状态", |b| {
            self.contracts.load(b)
        });
        load_domain(store, TETHER, "缆绳状态", |b| self.tether.load(b));
        load_domain(store, STORAGE, "储能阵列状态", |b| {
            self.storage.load(b)
        });
        self.load_works(store);
        self.load_endgame(store);
        self.load_optics(store);
        self.load_cold(store);
        self.load_park(store);
        self.load_outage(store);
        self.load_meters(store);
        self.load_pumped(store);
        self.load_river(store);
        if let Some(sites) = &mut self.sites {
            if let Err(e) = sites.load(store) {
                eprintln!("存档里的站点状态读不出，已跳过：{e}");
            }
        }
        load_domain(store, SMELTER_IO, "冶炼物料状态", |b| {
            self.thermal.load_io(b)
        });
        load_domain(store, PROCESS_SITES, "工艺结构状态", |b| {
            self.process.load(b)
        });
        self.resume_structures();
        self.process.relink(&mut self.industry.shop.factory);
        self.vacuum.restore(store)
    }

    /// 保存全部工厂域，返回失败的域与原因。
    pub fn save_domains(&mut self, store: &mut dyn StateStore) -> Vec<String> {
        let (mut failed, deferred) = self.save_domains_deferred(store);
        match deferred.write(store) {
            Ok(saved) => self.restore_block_pages(saved),
            Err(errs) => failed.extend(errs),
        }
        failed
    }

    /// 后台存档成功后收回更新过的机器与电力分页账本。
    pub fn restore_block_pages(&mut self, saved: SavedBlockPages) {
        self.industry.shop.restore_pages(saved.0);
    }

    /// 保存全部轻量工厂域，并采集机器与电力快照供后台线程编码落盘。
    pub fn save_domains_deferred(
        &mut self,
        store: &mut dyn StateStore,
    ) -> (Vec<String>, DeferredBlocks) {
        let (mut failed, machines, power, pages) = self.industry.save_state_deferred(store);
        let deferred = DeferredBlocks {
            machines,
            power,
            pages,
        };
        if let Err(e) = store.write_state(STOCK, &self.industry.stock.save()) {
            failed.push(format!("{STOCK}：{e}"));
        }
        if let Err(e) = store.write_state(REGULATORS, &self.industry.regulators.save()) {
            failed.push(format!("{REGULATORS}：{e}"));
        }
        if let Err(e) = store.write_state(CONTROL_ROOM, &self.industry.panels.save()) {
            failed.push(format!("{CONTROL_ROOM}：{e}"));
        }
        if let Err(e) = self.vacuum.persist(store) {
            failed.push(e);
        }
        if let Err(e) = residency::save(&self.industry.shop.factory, store, &mut self.site_pages) {
            failed.push(e);
        }
        if let Err(e) = structure_shapes::save(&self.structures, store) {
            failed.push(e);
        }
        if let Err(e) = self.industry.save_transit(store) {
            failed.push(e);
        }
        if let Err(e) = store.write_state(THERMAL, &self.thermal.save(self.industry.now_ms())) {
            failed.push(format!("{THERMAL}：{e}"));
        }
        if let Err(e) = store.write_state(SMELTER_IO, &self.thermal.save_io()) {
            failed.push(format!("{SMELTER_IO}：{e}"));
        }
        if let Err(e) = store.write_state(PROCESS_SITES, &self.process.save()) {
            failed.push(format!("{PROCESS_SITES}：{e}"));
        }
        let plants = self.powerplants.save(&self.industry.shop.factory);
        if let Err(e) = store.write_state(POWERPLANTS, &plants) {
            failed.push(format!("{POWERPLANTS}：{e}"));
        }
        if let Err(e) = store.write_state(PLANT_HALLS, &self.plant.site.save()) {
            failed.push(format!("{PLANT_HALLS}：{e}"));
        }
        if let Err(e) = store.write_state(SEAPORT, &self.seaport.save()) {
            failed.push(format!("{SEAPORT}：{e}"));
        }
        if let Err(e) = store.write_state(BEAM, &self.beams.save()) {
            failed.push(format!("{BEAM}：{e}"));
        }
        if let Err(e) = store.write_state(ANTIMATTER, &self.antimatter.save()) {
            failed.push(format!("{ANTIMATTER}：{e}"));
        }
        if let Err(e) = store.write_state(DATACENTER, &self.datacenters.save()) {
            failed.push(format!("{DATACENTER}：{e}"));
        }
        if let Err(e) = store.write_state(BIOPROCESS, &self.neural_racks.save()) {
            failed.push(format!("{BIOPROCESS}：{e}"));
        }
        if let Err(e) = store.write_state(TETHER, &self.tether.save()) {
            failed.push(format!("{TETHER}：{e}"));
        }
        if let Err(e) = store.write_state(HIGHBAY, &self.highbay.save()) {
            failed.push(format!("{HIGHBAY}：{e}"));
        }
        if let Err(e) = store.write_state(GRIDLINE, &self.gridline.save()) {
            failed.push(format!("{GRIDLINE}：{e}"));
        }
        if let Err(e) = store.write_state(RAIL, &self.rail.save()) {
            failed.push(format!("{RAIL}：{e}"));
        }
        if let Err(e) = store.write_state(HAUL, &self.haul.save()) {
            failed.push(format!("{HAUL}：{e}"));
        }
        if let Err(e) = store.write_state(CONTRACT, &self.contracts.save()) {
            failed.push(format!("{CONTRACT}：{e}"));
        }
        if let Err(e) = store.write_state(LAUNCH, &self.launch.save()) {
            failed.push(format!("{LAUNCH}：{e}"));
        }
        let array = self.storage.save(&self.industry.shop.factory);
        if let Err(e) = store.write_state(STORAGE, &array) {
            failed.push(format!("{STORAGE}：{e}"));
        }
        self.save_works(store, &mut failed);
        self.save_endgame(store, &mut failed);
        self.save_optics(store, &mut failed);
        self.save_cold(store, &mut failed);
        self.save_park(store, &mut failed);
        self.save_outage(store, &mut failed);
        self.save_meters(store, &mut failed);
        self.save_pumped(store, &mut failed);
        self.save_river(store, &mut failed);
        if let Some(sites) = &self.sites {
            if let Err(e) = sites.save(store) {
                failed.push(e);
            }
        }
        self.save_logistics(store, &mut failed);
        (failed, deferred)
    }
}
