//! 台架向服务端问内容、做窗口操作。回话到了才返回。

use super::Stepper;
use crate::{translate, window_cmd, Window};
use mw_net::{PlanAsk, TerminalView, VaultOp};
use mw_ui::slot_ops::SlotOp;
use mw_world::{BlockPos, AIR};

impl Stepper {
    /// 在打开着的窗口里做一批格子操作（界面会记下的那种），和桌面端一样翻成命令发出。
    /// 服务端拒绝时返回原因。背包和容器内容另行到达，断言前要等。
    pub fn slots(&mut self, window: Window, ops: &[SlotOp]) -> Result<(), String> {
        let aim = self.game.throw_aim();
        let actions = translate(ops, window).ok_or("no action for these slot ops")?;
        for action in actions {
            let cmd = window_cmd(action, aim).ok_or("action is not a command")?;
            let key = self.net.command(cmd).ok_or("command was not sent")?;
            self.settle()?;
            if let Some(Err(e)) = self.net.outcomes.remove(&key) {
                return Err(format!("slot op refused: {e}"));
            }
        }
        Ok(())
    }

    /// 发一个界面里点出来的动作（如容器指令）。服务端拒绝时返回原因。
    pub fn act(&mut self, action: mw_play::Action) -> Result<(), String> {
        let aim = self.game.throw_aim();
        let cmd = window_cmd(action, aim).ok_or("action is not a command")?;
        let key = self.net.command(cmd).ok_or("command was not sent")?;
        self.settle()?;
        match self.net.outcomes.remove(&key) {
            Some(Err(e)) => Err(format!("action refused: {e}")),
            _ => Ok(()),
        }
    }

    /// 向服务端要一次箱子内容；那里没有容器时为 `None`。
    pub fn chest(&mut self, pos: BlockPos) -> Result<Option<Vec<u8>>, String> {
        let at = [pos.x, pos.y, pos.z];
        self.settle()?;
        self.net.query_chest(at);
        self.settle()?;
        Ok(self.net.chest.take().map(|(_, data)| data))
    }

    /// 向服务端要一次库网终端的内容；那里不是能用的终端时为 `None`。
    /// `plan` 顺带问做指定数量要什么料。
    pub fn vault(
        &mut self,
        pos: BlockPos,
        plan: Option<PlanAsk>,
    ) -> Result<Option<TerminalView>, String> {
        self.settle()?;
        self.net.query_vault([pos.x, pos.y, pos.z], plan);
        self.until("vault reply", |b| b.net.vault.is_some())?;
        self.net.vault.take().expect("刚等到")
    }

    /// 对库网终端做一个操作。服务端拒绝时返回原因。
    pub fn vault_op(&mut self, pos: BlockPos, op: VaultOp) -> Result<(), String> {
        let key = self.net.vault_op([pos.x, pos.y, pos.z], op);
        let key = key.ok_or("command was not sent")?;
        self.settle()?;
        self.net.outcomes.remove(&key).ok_or("no reply")?
    }

    /// 向服务端要一次机器内容；那里不是机器时为 `None`。
    pub fn machine(&mut self, pos: BlockPos) -> Result<Option<Vec<u8>>, String> {
        let at = [pos.x, pos.y, pos.z];
        self.settle()?;
        self.net.query_machine(at);
        self.until("machine reply", |b| b.net.machine.is_some())?;
        Ok(self.net.machine.take().and_then(|(_, data)| data))
    }

    /// 等客户端看到此刻为止 `near` 所在区块里的改动。
    ///
    /// 会话在后台收区块，命令有了回执，方块未必已经到手。这里在同一区块找一格空气
    /// 放上石头再拿掉：这两次改动到了，之前的也都到了。要断言“什么都没变”时用它。
    pub fn sync(&mut self, near: BlockPos) -> Result<(), String> {
        self.settle()?;
        let base = near.y - near.y.rem_euclid(16);
        let marker = (0..16)
            .rev()
            .map(|dy| BlockPos::new(near.x, base + dy, near.z))
            .find(|&p| p != near && self.game.block(p) == Some(AIR))
            .ok_or("no free cell to sync with")?;
        for (name, id) in [
            ("base:stone", self.block_id("base:stone")),
            ("base:air", AIR),
        ] {
            let line = format!("/setblock {} {} {} {name}", marker.x, marker.y, marker.z);
            self.command(line, |b| b.game.block(marker) == Some(id))?;
        }
        Ok(())
    }
}
