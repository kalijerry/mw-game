//! 客户端的轻量掉落物同步查询（`MWD2`），支持进程内零编解码直通。

use super::client::LiveClient;
use super::drops_query::{DropAsk, DropFrame};
use crate::{limits::REQUEST_DEADLINE, Mode, Transport};
use anyhow::{Context, Result};
use tokio::time::timeout;

impl LiveClient {
    /// 拉取当前维度可见范围内的掉落物增量或全量帧。
    ///
    /// 进程内会话直接返回权威模拟构造的 `DropFrame`，跳过线格式编解码。
    pub async fn fetch_drops(
        &self,
        mode: Mode,
        last_rev: u64,
        last_event_seq: u64,
        want_full: bool,
    ) -> Result<(Transport, DropFrame)> {
        let ask = DropAsk {
            last_rev,
            last_event_seq,
            want_full,
        };
        if let Some(frame) = self.session.fetch_drops_local(self.ticket, &ask).await? {
            return Ok((Transport::Local, frame));
        }
        let req = ask.encode(&self.ticket);
        let (transport, mut reply) = self.session.request(mode, &req).await?;
        let frame = timeout(REQUEST_DEADLINE, DropFrame::read_from(&mut reply))
            .await
            .context("drops request timed out")??;
        Ok((transport, frame))
    }
}
