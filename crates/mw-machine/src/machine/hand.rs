//! 手动工位：不靠电网，由玩家一下一下地推进当前订单。

use super::*;

impl Machine {
    /// 手动推进 `ms` 毫秒：没有在制批次就按当前订单开一批，做满即交货。
    /// 料不够、出不下或没有订单时什么也不做，返回 `None`；否则返回推进后的
    /// `(进度, 总时长)`。
    pub fn hand_work(&mut self, ms: u64) -> Option<(u64, u64)> {
        if self.batches.is_empty() {
            if self.startable().is_err() {
                return None;
            }
            self.start(1);
        }
        let (_, progress) = self.batches.clock();
        *progress = progress.saturating_add(ms);
        let done = *progress;
        let duration = self.batches.iter().next()?.mode.duration_ms;
        self.advance(0, &[]);
        Some((done.min(duration), duration))
    }
}
