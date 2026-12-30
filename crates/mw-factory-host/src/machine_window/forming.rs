//! 成型车间换模状态复用机器窗口现有的原因与附带内容字段。

use crate::FactoryState;
use mw_mod_machine::FormingWait;
use mw_world::BlockPos;

/// 所选配方缺模具，原因附带对应物品的键。
pub const FORMING_MISSING_MOLD: u8 = 64;
/// 所选配方需要等全部工位空闲，原因附带换模毫秒数。
pub const FORMING_DRAINING: u8 = 65;
/// 正在换模，原因附带剩余游戏毫秒。
pub const FORMING_CHANGING: u8 = 66;

impl FactoryState {
    /// 预览位于 `pos` 的成型车间顺序完成各配方的换模次数和累计等待毫秒。
    pub fn forming_preview(&self, pos: BlockPos, recipes: &[u32]) -> Option<(u64, u64)> {
        self.process
            .forming_preview(pos, recipes, self.industry.now_ms())
    }

    pub(super) fn forming_reason(&self, pos: BlockPos) -> Option<(u8, String)> {
        match self.process.forming_wait(pos, self.industry.now_ms())? {
            FormingWait::MissingMold(key) => Some((FORMING_MISSING_MOLD, key.to_owned())),
            FormingWait::Busy { wait_ms } => Some((FORMING_DRAINING, wait_ms.to_string())),
            FormingWait::Changing(remaining) => Some((FORMING_CHANGING, remaining.to_string())),
        }
    }
}
