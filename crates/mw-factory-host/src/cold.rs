//! 冷量网络在工厂运行态里的接线：按整刻切步重算，和读写存档。

use mw_cold::Short;
use mw_save::StateStore;
use mw_world::BlockPos;

use crate::domains::{load_domain, COLD};
use crate::FactoryState;

/// 机器窗口原因编码：冷量不够。原因文本是“千分比:原因键”。
pub const COLD_SHORT: u8 = 31;

impl FactoryState {
    /// 查一批设备此刻有没有深冷（超导磁体分足了液氦），次序和 `devices` 一致。
    ///
    /// 规则见 `mw_mod_cold::ColdSite::cryo`；结果随游戏时间按秒更新。
    pub fn cryo(&self, devices: &[BlockPos]) -> Vec<bool> {
        self.cold.cryo(devices)
    }

    /// 到点就重算冷量，返回这一步最多能走多久而冷量不变。
    pub(crate) fn apply_cold(&mut self) -> u64 {
        let now = self.industry.now_ms();
        let factory = &mut self.industry.shop.factory;
        self.cold.tick(factory, now);
        factory.set_cable_capacity(self.cold.cables());
        self.cool_quantum();
        self.cool_dense_works();
        self.cold.slice_left(now)
    }

    /// `pos` 这台机器冷量不足时的窗口编码和说明；够用或不要冷量为 `None`。
    pub(crate) fn cold_note(&self, pos: BlockPos) -> Option<(u8, Option<String>)> {
        let reading = self.cold.reading(pos).filter(|r| r.permille < 1000)?;
        let cause = match reading.short? {
            Short::NoPipe => "no_pipe",
            Short::NoSource => "no_source",
            Short::Mixed => "mixed",
            Short::Supply => "supply",
            Short::Bore => "bore",
        };
        Some((COLD_SHORT, Some(format!("{}:{cause}", reading.permille))))
    }

    pub(crate) fn load_cold(&mut self, store: &mut dyn StateStore) {
        let factory = &mut self.industry.shop.factory;
        load_domain(store, COLD, "冷量状态", |b| self.cold.load(factory, b));
    }

    pub(crate) fn save_cold(&self, store: &mut dyn StateStore, failed: &mut Vec<String>) {
        if let Err(e) = store.write_state(COLD, &self.cold.save()) {
            failed.push(format!("{COLD}：{e}"));
        }
    }
}
