//! 工作线程处理调试器状态检查查询（`MWJ3`），结果写回 [`crate::InspectFeed`]。

use super::Worker;

impl Worker {
    pub(super) async fn flush_inspect_query(&mut self) {
        if !self.connected {
            return;
        }
        let Some(target) = self.queued_inspect.take() else {
            return;
        };
        match self.client.fetch_inspect(self.cfg.mode, target).await {
            Ok(snap) => self.inspect.store_ok(target, snap),
            Err(e) => self.inspect.store_err(target, e.to_string()),
        }
    }
}
