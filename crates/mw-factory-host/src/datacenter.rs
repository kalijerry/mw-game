//! 数据中心算力在工厂运行态里的接线：事件、存档和给库网宿主、页面的查询。

use std::collections::BTreeMap;

use mw_mod_datacenter::{DataSite, Halls, Model, Tally};
use mw_mod_plant::Stall;
use mw_world::{BlockPos, BlockRegistry, WorldEvent};

use crate::FactoryState;

/// 交换机柜和服务器机柜方块，不带 `base:`。
const SWITCH: &str = "dc_switch_t6";
const RACK: &str = "dc_rack_t6";
const OPTICAL: &str = "dc_rack_optical";
/// 调度机柜：算力少、订单调度路数多。
const SCHED: &str = "dc_rack_sched";
/// 加速型和风冷机柜。
const ACCEL: &str = "dc_rack_accel";
const AIR: &str = "dc_rack_air";
/// 预测维护机柜算普通机柜，只是服务器在上面服役得更久（见数据中心的工序表）。
const PREDICTIVE: &str = "dc_rack_predictive";

/// 一台交换机柜给库网的算力：组键、每刻份数、订单调度路数。
pub type HallCompute = BTreeMap<BlockPos, (BlockPos, u32, u32)>;

/// 一个世界里的机房算力出口。
pub(crate) struct DataCenters(DataSite);

impl DataCenters {
    pub(crate) fn new(blocks: &dyn BlockRegistry) -> Self {
        let site = DataSite::new(blocks, SWITCH, RACK, OPTICAL);
        let site = site.also_rack(blocks, PREDICTIVE);
        let site = site.also_model(blocks, SCHED, Model::Sched);
        let site = site.also_model(blocks, ACCEL, Model::Accel);
        Self(site.also_model(blocks, AIR, Model::Air))
    }

    pub(crate) fn apply(&mut self, events: &[WorldEvent]) {
        self.0.apply(events);
    }

    pub(crate) fn save(&self) -> Vec<u8> {
        self.0.save()
    }

    pub(crate) fn load(&mut self, bytes: &[u8]) -> Result<(), String> {
        self.0.load(bytes)
    }
}

impl Halls for FactoryState {
    fn hall_of(&self, pos: BlockPos) -> Option<BlockPos> {
        // 只认厂里的工位；交换机柜不是工位，看它在哪间厂房里。
        let own = self.plant_piece(pos).map(|v| v.terminal);
        own.or_else(|| self.plant_at(pos))
    }

    fn running(&self, rack: BlockPos) -> bool {
        // 整间断电时在制批次还挂着，不能算在跑。
        let powered = |at| self.plant.site.hall_power(at).is_some_and(|p| p > 0);
        self.hall_of(rack).is_some_and(powered) && self.plant_device_running(rack) == Some(true)
    }

    fn starved(&self, terminal: BlockPos) -> bool {
        let view = self.plant_view(terminal);
        view.is_some_and(|v| v.stall == Some(Stall::Power))
    }
}

impl FactoryState {
    /// 按版本规则让机柜里的服务器用到底：不再退出退役整机。要在开始推进之前调用。
    pub fn set_keep_servers(&mut self, keep: bool) {
        let retired = self.industry.items().id("retired_server");
        if let Some(id) = retired.filter(|_| keep) {
            self.plant.site.drop_output(id.0);
        }
    }

    /// 此刻各台交换机柜能给库网的算力。库网宿主每步取一次。
    pub fn hall_compute(&self) -> HallCompute {
        let all = self.datacenters.0.sources(self).into_iter();
        let mut out: HallCompute = all
            .map(|s| (s.at, (s.group, s.tally.units, s.tally.slots)))
            .collect();
        self.add_neural_compute(&mut out);
        out
    }

    /// `pos` 这台交换机柜所在机房的账；不是交换机柜或不在机房里为 `None`。
    pub fn switch_view(&self, pos: BlockPos) -> Option<Tally> {
        let switches = &self.datacenters.0;
        switches.is_switch(pos).then_some(())?;
        let all = switches.sources(self);
        all.iter().find(|s| s.at == pos).map(|s| s.tally)
    }
}
