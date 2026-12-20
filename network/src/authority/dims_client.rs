//! 客户端的维度作用域访问与“维度已变”消息。
use super::{LiveClient, DIM_REQUEST};
use crate::{limits::REQUEST_DEADLINE, DimTracker, Mode};
use anyhow::{ensure, Result};
use mw_wire::{open_dim_changed, DimScope};
use tokio::{io::AsyncReadExt, time::timeout};

impl LiveClient {
    /// 当前维度与 `dim_epoch`。入场时由服务端告知，换维后由“维度已变”消息更新。
    pub fn scope(&self) -> DimScope {
        self.dims.current()
    }

    /// 与场景、生物同步等其他客户端共用的作用域记录。
    pub fn dim_tracker(&self) -> DimTracker {
        self.dims.clone()
    }

    /// 取服务端的“维度已变”消息并应用。作用域前进时返回新作用域，由调用方清空该维度的客户端缓存。
    /// 迟到或重复的消息（时代不高于当前）被丢弃，返回 `None`。
    pub async fn sync_dimension(&self, mode: Mode) -> Result<Option<DimScope>> {
        let req = [DIM_REQUEST.as_slice(), &self.ticket].concat();
        let (_, reply) = self.session.request(mode, &req).await?;
        let mut bytes = Vec::new();
        timeout(REQUEST_DEADLINE, reply.take(257).read_to_end(&mut bytes))
            .await
            .map_err(|_| crate::RequestError::Timeout)??;
        ensure!(bytes.len() <= 256, "dimension frame too large");
        let scope = open_dim_changed(&bytes)
            .map_err(|e| anyhow::anyhow!("invalid dimension frame {e:?}"))?;
        Ok(self.dims.apply_change(scope.clone()).then_some(scope))
    }
}
