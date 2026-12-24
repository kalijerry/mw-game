//! 读写机器。直接跑游戏时问本机的工业；接着服务时问服务端、发工厂命令。
//! 两边读的是同一份机器窗口内容。

use crate::bot::{Bot, Stuck};
use mw_items::ItemStack;
use mw_play::{MachineWindow, PipeWindow};
use mw_player::FrameInput;
use mw_world::BlockPos;

/// 工厂命令编码：选配方、从输入口取回。
const CHOOSE: u8 = 3;
const WITHDRAW: u8 = 4;

impl Bot {
    /// `at` 处机器的窗口内容；那里不是机器为 `None`。
    pub(crate) fn window(&mut self, at: BlockPos) -> Option<MachineWindow> {
        if self.link.is_none() {
            return self.game.machine_window(at);
        }
        self.await_server();
        let pos = [at.x, at.y, at.z];
        self.link.as_mut()?.net.query_machine(pos);
        for _ in 0..500 {
            self.tick(FrameInput::default());
            let link = self.link.as_mut()?;
            if link.take_machine_failed(pos) {
                return None;
            }
            if let Some(data) = link.take_machine_reply(pos) {
                let data = data?;
                let (_, data) = mw_play::LockWindow::window(&data).ok()?;
                let inner = PipeWindow::split_covers(data).map_or(data, |(_, d)| d);
                return MachineWindow::decode(inner).ok();
            }
        }
        self.diary.note("机器内容一直没回来");
        None
    }

    /// 机器停着的原因，给报告用。
    pub(crate) fn why(&mut self, at: BlockPos) -> String {
        self.window(at)
            .map_or_else(String::new, |w| self.game.window_status(&w, &self.items))
    }

    /// 把原料格里的 `key` 取回背包。放不下的留在机器里。
    pub(crate) fn withdraw(&mut self, at: BlockPos, key: &str, n: u32) -> Result<(), Stuck> {
        if self.link.is_some() {
            return self.order(at, WITHDRAW, key, n);
        }
        let id = self.id(key)?;
        let ind = self.game.industry().ok_or("没有工业")?;
        let took = ind
            .with_machine(at, |unit| unit.input.extract(id.0, n))
            .unwrap_or(0);
        if took == 0 {
            return Ok(());
        }
        if let Some(over) = self.inv.give(&self.items, ItemStack::new(id, took)) {
            ind.with_machine(at, |unit| unit.input.insert(id.0, over.count));
        }
        Ok(())
    }

    /// 给机器指定配方。
    pub(crate) fn set_recipe(&mut self, at: BlockPos, id: u32) -> Result<(), Stuck> {
        if self.link.is_some() {
            return self.order(at, CHOOSE, &format!("recipe:{id}"), 1);
        }
        let ind = self.game.industry().ok_or("没有工业")?;
        ind.set_machine_recipe(at, Some(id))
    }
}
