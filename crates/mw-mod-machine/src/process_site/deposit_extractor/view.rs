//! 萃取塔窗口使用的实时状态，从公共库存和塔进度读取。

use super::{rate, ProcessSite, WORK_PER_BLOCK};
use mw_machine::ItemId;
use mw_world::BlockPos;
use std::sync::Weak;

/// 地壳萃取塔当前生产进度。
pub struct DepositExtractionProgress {
    /// 当前块的已加工及总毫秒数。
    pub timing: (u64, u64),
    /// 当前块正在获得足够的电力。
    pub powered: bool,
    /// 缓冲中放不下的下一块矿石。
    pub blocked: Option<ItemId>,
}

impl ProcessSite {
    /// 读取指定控制器的萃取进度。
    pub fn deposit_extractor_progress(&self, pos: BlockPos) -> Option<DepositExtractionProgress> {
        let state = self.shared.read().unwrap_or_else(|e| e.into_inner());
        let unit = state.units.get(&pos)?;
        let tower = unit.extractor.as_ref()?;
        if !unit.formed || !tower.has_survey() {
            return Some(DepositExtractionProgress {
                timing: (0, 0),
                powered: false,
                blocked: None,
            });
        }
        let velocity = rate(unit.segments);
        let machine = unit.ctrl_machine.as_ref().and_then(Weak::upgrade);
        let blocked = machine.and_then(|machine| {
            let machine = machine.read().unwrap_or_else(|e| e.into_inner());
            let item = tower.next_item(&machine, state.extractor_medium)?.0;
            (machine.output.space(item) == 0).then_some(item)
        });
        Some(DepositExtractionProgress {
            timing: (tower.work / velocity, WORK_PER_BLOCK / velocity),
            powered: tower.grant.is_some(),
            blocked,
        })
    }
}
