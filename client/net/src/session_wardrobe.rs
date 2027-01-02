//! 面向主线程的造型分享与快照刷新接口。
use super::{NetSession, OutfitRef, WorkerMsg};

impl NetSession {
    /// 上报本机当前分享给同服玩家的造型（`None` 表示撤销分享）。
    pub fn set_wardrobe(&self, look: Option<OutfitRef>) {
        let _ = self.cmd_tx.send(WorkerMsg::SetWardrobe(look));
    }

    /// 主动向服务端拉取当前可见玩家的完整造型快照（解除屏蔽或重新接收时调用）。
    pub fn request_wardrobe_snapshot(&self) {
        let _ = self.cmd_tx.send(WorkerMsg::FetchWardrobeSnapshot);
    }
}
