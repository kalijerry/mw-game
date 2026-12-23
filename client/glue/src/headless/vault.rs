//! 库网终端的查询和操作，发法与桌面端相同。

use super::Headless;
use mw_net::{PlanAsk, PredictionId, SessionCmd, TerminalView, VaultOp};
use mw_play::Tell;
use mw_world::Coord;

/// 一次库网终端查询的回话：内容（那里不是终端时为 `None`），或查询失败的原因。
pub type VaultReply = Result<Option<TerminalView>, String>;

impl Headless {
    /// 向服务端要一次库网终端的内容，顺带可问一份下单计划。
    pub fn query_vault(&mut self, pos: [Coord; 3], plan: Option<PlanAsk>) {
        self.vault = None;
        self.session.query_vault(pos, plan);
    }

    /// 发一个库网操作。
    pub fn vault_op(&mut self, pos: [Coord; 3], op: VaultOp) -> Option<PredictionId> {
        let key = self.session.send(SessionCmd::Vault { pos, op })?;
        self.pending.insert(key, Tell::Use);
        Some(key)
    }
}
