//! 调试器状态检查与改动来源的线程安全镜像：主线程只读快照，工作线程写入查询结果。

use mw_optrace::history::{HistoryTarget, InspectSnapshot};
use std::sync::{Arc, Mutex, PoisonError};

/// 最近一次检查请求的结果状态。
#[derive(Clone, Debug, Default)]
pub struct InspectView {
    /// 最近请求的检查目标。
    pub requested: Option<HistoryTarget>,
    /// 服务端返回的最新快照。
    pub snapshot: Option<InspectSnapshot>,
    /// 服务端是否拒绝了本次查询（未共享权限）。
    pub denied: bool,
    /// 最近一次网络或协议错误。
    pub error: Option<String>,
}

/// 跨线程共享的检查结果槽位。
#[derive(Clone, Debug, Default)]
pub struct InspectFeed(Arc<Mutex<InspectView>>);

impl InspectFeed {
    /// 创建空句柄。
    pub fn new() -> Self {
        Self::default()
    }

    /// 读取当前快照副本（非阻塞，供界面和探针读取）。
    pub fn view(&self) -> InspectView {
        self.lock().clone()
    }

    /// 清空已缓存的快照（取消钉住时调用）。
    pub fn clear(&self) {
        *self.lock() = InspectView::default();
    }

    pub(crate) fn mark_requested(&self, target: HistoryTarget) {
        let mut g = self.lock();
        if g.requested != Some(target) {
            g.snapshot = None;
            g.denied = false;
            g.error = None;
        }
        g.requested = Some(target);
    }

    pub(crate) fn store_ok(&self, target: HistoryTarget, snapshot: Option<InspectSnapshot>) {
        let mut g = self.lock();
        g.requested = Some(target);
        match snapshot {
            Some(s) => {
                g.snapshot = Some(s);
                g.denied = false;
                g.error = None;
            }
            None => {
                g.snapshot = None;
                g.denied = true;
                g.error = None;
            }
        }
    }

    pub(crate) fn store_err(&self, target: HistoryTarget, err: String) {
        let mut g = self.lock();
        g.requested = Some(target);
        g.error = Some(err);
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, InspectView> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl crate::NetSession {
    /// 请求权威服务端查询指定方块、生物或掉落物的状态与最近改动来源（异步非阻塞）。
    pub fn request_inspect(&self, target: mw_optrace::history::HistoryTarget) {
        self.inspect.mark_requested(target);
        let _ = self.cmd_tx.send(crate::WorkerMsg::QueryInspect(target));
    }

    /// 读取最近一次状态检查查询的缓存结果（非阻塞）。
    pub fn inspect_view(&self) -> InspectView {
        self.inspect.view()
    }

    /// 清空最近一次状态检查缓存。
    pub fn clear_inspect(&self) {
        self.inspect.clear();
    }
}
