//! 多级萃取线在工厂运行态里的接线：推进前停开工不够格的头槽、读写存档。

use mw_mod_machine::SETTLER_STAGE;
use mw_save::StateStore;
use mw_world::BlockPos;

use crate::domains::{load_domain, EXTRACTION};
use crate::FactoryState;

/// 机器窗口原因编码：和厂房缺工序段同一个，物品是澄清槽。
const MISSING_STAGE: u8 = 28;

impl FactoryState {
    /// 推进前把级数不够的头槽停下。
    pub(crate) fn hold_extraction(&mut self) {
        self.extraction.hold(&mut self.industry.shop.factory);
    }

    /// `pos` 是级数不够的头槽时，窗口原因。
    pub(crate) fn extraction_note(&self, pos: BlockPos) -> Option<(u8, Option<String>)> {
        self.extraction.short(&self.industry.shop.factory, pos)?;
        let stage = SETTLER_STAGE.trim_start_matches("base:");
        Some((MISSING_STAGE, Some(stage.into())))
    }

    pub(crate) fn load_extraction(&mut self, store: &mut dyn StateStore) {
        load_domain(store, EXTRACTION, "萃取线状态", |b| {
            self.extraction.load(b)
        });
    }

    pub(crate) fn save_extraction(&self, store: &mut dyn StateStore, failed: &mut Vec<String>) {
        if let Err(e) = store.write_state(EXTRACTION, &self.extraction.save()) {
            failed.push(format!("{EXTRACTION}：{e}"));
        }
    }
}
