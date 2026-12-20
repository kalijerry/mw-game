//! 换维：服务端推进玩家的 `dim_epoch` 后，旧时代的请求被拒、迟到的回复被丢弃。
//! 这里取回“维度已变”消息，清掉旧维度的客户端缓存，并把新作用域交给主线程。
use super::Worker;
use crate::SessionEvent;
use mw_network::{authority::DimScope, RequestError};

impl Worker {
    /// `code` 是维度过期（请求时代过低、回复迟到或服务端已换维）时取回当前作用域并清理，返回 `true`，
    /// 调用方应放弃本次请求，稍后按新作用域重来。其他错误返回 `false`，不做任何事。
    pub(super) async fn recover_dimension(&mut self, code: Option<RequestError>) -> bool {
        if code != Some(RequestError::StaleDimension) {
            return false;
        }
        match self.client.sync_dimension(self.cfg.mode).await {
            Ok(Some(scope)) => self.dimension_changed(scope),
            // 已经是最新作用域（迟到的包已被丢弃），无需清理。
            Ok(None) => {}
            Err(e) => self.enter_reconnect(e.to_string()),
        }
        true
    }

    /// 钩子：作用域前进。旧维度的区块、视图、生物镜像和待取队列一律作废，
    /// 随后发出 [`SessionEvent::DimensionChanged`]，渲染与流式加载的重置由主线程接手。
    pub(super) fn dimension_changed(&mut self, scope: DimScope) {
        self.reset_scenes();
        self.reset_actors();
        self.cooldowns.clear();
        self.pending_chunks.clear();
        self.collision.clear();
        self.emit(SessionEvent::DimensionChanged { scope });
    }
}
