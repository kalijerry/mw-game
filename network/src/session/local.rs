//! 进程内的那一端：请求直接交给本进程的分发器，不经过套接字、加密和连接限额。
//! 每名玩家的命令限速在权威服务里，照样生效。
use super::Reply;
use crate::{error::RequestError, limits::REQUEST_DEADLINE, serve::Handlers};
use anyhow::Result;
use std::{io::Cursor, sync::Arc};
use tokio::time::timeout;

pub(super) struct Local(Arc<Handlers>);

impl Local {
    pub(super) fn new(handlers: Arc<Handlers>) -> Self {
        Self(handlers)
    }

    /// 错误按远端会看到的状态归类，上层的重试与核账规则因此不用分两套。
    pub(super) async fn ask(&self, query: &[u8]) -> Result<Reply> {
        let mut reader = query;
        match timeout(REQUEST_DEADLINE, self.0.reply(&mut reader)).await {
            Ok(Ok(body)) => Ok(Reply::Buf(Cursor::new(body.into_vec()))),
            Ok(Err(error)) => {
                // 原因在远端只留在服务端；这里两边是同一个程序，一并带上方便查错。
                let kind = RequestError::of(&error).unwrap_or(RequestError::Rejected);
                Err(anyhow::Error::new(kind).context(format!("{error:#}")))
            }
            Err(_) => Err(RequestError::Timeout.into()),
        }
    }
    /// 进程内成批直传区块：与远端共用鉴权、维度门禁与超时归类，跳过编解码和压缩。
    pub(super) async fn fetch_chunks(
        &self,
        ticket: [u8; 32],
        scope: &crate::dimension::DimScope,
        wanted: &[(mw_world::ChunkPos, Option<&crate::sync::View>)],
        blocks: &dyn mw_world::BlockRegistry,
        local_tables: &crate::sync::LocalTables,
    ) -> Result<Vec<Result<(crate::snapshot::Transfer, crate::sync::View)>>> {
        let authority = self
            .0
            .authority
            .as_ref()
            .ok_or_else(|| anyhow::anyhow!("terrain disabled"))?;
        let work = authority.fetch_chunks_local(ticket, scope, wanted, blocks, local_tables);
        match timeout(REQUEST_DEADLINE, work).await {
            Ok(Ok(items)) => Ok(items),
            Ok(Err(error)) => {
                let kind = RequestError::of(&error).unwrap_or(RequestError::Rejected);
                Err(anyhow::Error::new(kind).context(format!("{error:#}")))
            }
            Err(_) => Err(RequestError::Timeout.into()),
        }
    }

    /// 进程内直传掉落物同步帧：与远端共用鉴权、维度路由与超时归类，跳过线格式编解码。
    pub(super) async fn fetch_drops(
        &self,
        ticket: [u8; 32],
        ask: &crate::authority::DropAsk,
    ) -> Result<crate::authority::DropFrame> {
        let authority = self
            .0
            .authority
            .as_ref()
            .ok_or_else(|| anyhow::anyhow!("drops sync disabled"))?;
        let work = authority.fetch_drops_local(ticket, *ask);
        match timeout(REQUEST_DEADLINE, work).await {
            Ok(Ok(frame)) => Ok(frame),
            Ok(Err(error)) => {
                let kind = RequestError::of(&error).unwrap_or(RequestError::Rejected);
                Err(anyhow::Error::new(kind).context(format!("{error:#}")))
            }
            Err(_) => Err(RequestError::Timeout.into()),
        }
    }

    /// 进程内订阅远端玩家位姿主动推送通道。
    pub(super) async fn subscribe_players(
        &self,
        query: &[u8],
        traffic: Arc<crate::traffic::Traffic>,
    ) -> Result<super::PlayerPushStream> {
        let authority = self
            .0
            .authority
            .as_ref()
            .ok_or_else(|| anyhow::anyhow!("presence push disabled"))?;
        anyhow::ensure!(
            query.starts_with(crate::authority::PRESENCE_PUSH_REQUEST),
            "invalid push request"
        );
        let mut reader = &query[4..];
        match timeout(REQUEST_DEADLINE, authority.open_player_push(&mut reader)).await {
            Ok(Ok(rx)) => Ok(super::PlayerPushStream::local(rx, traffic)),
            Ok(Err(error)) => {
                let kind = RequestError::of(&error).unwrap_or(RequestError::Rejected);
                Err(anyhow::Error::new(kind).context(format!("{error:#}")))
            }
            Err(_) => Err(RequestError::Timeout.into()),
        }
    }
}

#[cfg(test)]
mod tests;
