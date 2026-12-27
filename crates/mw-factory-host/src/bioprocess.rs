//! 神经机架在工厂运行态里的接线：事件、存档，和给库网宿主的算力。

use mw_mod_bioprocess::{Halls, NeuralSite};
use mw_mod_plant::Stall;
use mw_world::{BlockPos, BlockRegistry, WorldEvent};

use crate::datacenter::HallCompute;
use crate::FactoryState;

/// 交换机柜和神经机架方块，不带 `base:`。
const SWITCH: &str = "dc_switch_t6";
const RACK: &str = "dc_rack_neural";

/// 一个世界里的神经机架。
pub(crate) struct NeuralRacks(NeuralSite);

impl NeuralRacks {
    pub(crate) fn new(blocks: &dyn BlockRegistry) -> Self {
        Self(NeuralSite::new(blocks, SWITCH, RACK))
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
        mw_mod_datacenter::Halls::hall_of(self, pos)
    }

    fn running(&self, rack: BlockPos) -> bool {
        mw_mod_datacenter::Halls::running(self, rack)
    }

    fn starved(&self, terminal: BlockPos) -> bool {
        self.plant_view(terminal)
            .is_some_and(|v| v.stall == Some(Stall::Power))
    }
}

impl FactoryState {
    /// 把神经机架的算力和调度路数加到各台交换机柜的来源上。
    pub(crate) fn add_neural_compute(&self, out: &mut HallCompute) {
        for s in self.neural_racks.0.sources(self) {
            let entry = out.entry(s.at).or_insert((s.group, 0, 0));
            entry.1 += s.tally.units;
            entry.2 += s.tally.slots;
        }
    }
}
