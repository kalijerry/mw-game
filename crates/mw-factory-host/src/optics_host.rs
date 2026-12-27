//! 激光光路的宿主接线：存取状态域，停工工位的原因换算成机器窗口编码。

use crate::domains::{load_domain, OPTICS};
use crate::FactoryState;
use mw_mod_machine::BeamState;
use mw_save::StateStore;
use mw_world::BlockPos;

impl FactoryState {
    /// 读回光路；读不出的跳过并打日志。
    pub(crate) fn load_optics(&mut self, store: &mut dyn StateStore) {
        load_domain(store, OPTICS, "光路状态", |b| {
            self.optics.load(&mut self.industry.shop.factory, b)
        });
    }

    /// 写出光路，失败记进 `failed`。
    pub(crate) fn save_optics(&self, store: &mut dyn StateStore, failed: &mut Vec<String>) {
        if let Err(e) = store.write_state(OPTICS, &self.optics.save()) {
            failed.push(format!("{OPTICS}：{e}"));
        }
    }

    /// 激光工位停着的编码：31 没有光，32 光太弱，33 精度太差；不是这类停工为 `None`。
    pub(crate) fn beam_reason(&self, pos: BlockPos) -> Option<u8> {
        match self.optics.station(pos)? {
            BeamState::Dark => Some(31),
            BeamState::Weak => Some(32),
            BeamState::Scattered => Some(33),
            BeamState::Lit(_) => None,
        }
    }

    /// 那个激光工位现在的光路精度。
    pub fn beam_quality(&self, pos: BlockPos) -> Option<u8> {
        match self.optics.station(pos)? {
            BeamState::Lit(beam) => Some(beam.quality),
            _ => None,
        }
    }
}
