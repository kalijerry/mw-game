//! 读写机器：问服务端、发工厂命令。

use crate::bot::{Bot, Stuck};
use mw_play::{MachineWindow, PipeWindow};
use mw_player::FrameInput;
use mw_world::BlockPos;

/// 工厂命令编码：选配方、从输入口取回。
const CHOOSE: u8 = 3;
const WITHDRAW: u8 = 4;

impl Bot {
    /// `at` 处机器的窗口内容；那里不是机器为 `None`。
    pub(crate) fn window(&mut self, at: BlockPos) -> Option<MachineWindow> {
        self.await_server();
        let pos = [at.x, at.y, at.z];
        self.link.net.query_machine(pos);
        for _ in 0..500 {
            self.tick(FrameInput::default());
            let link = &mut self.link;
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
        self.order(at, WITHDRAW, key, n)
    }

    /// 给机器指定配方。
    pub(crate) fn set_recipe(&mut self, at: BlockPos, id: u32) -> Result<(), Stuck> {
        self.order(at, CHOOSE, &format!("recipe:{id}"), 1)
    }
}
