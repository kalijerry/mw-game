//! 分区同步的传输入口与回复字节上限。
use super::{codec::encode_request, msg::*, PartClient, PartReport};
use crate::{limits::REQUEST_DEADLINE, session::Session, trust::Trust, Mode, Transport};
use anyhow::{ensure, Context, Result};
use mw_world::ChunkPos;
use std::net::SocketAddr;
use tokio::{io::AsyncReadExt, time::timeout};

/// 通过加密连接同步一批区块（每次新建会话）。
pub async fn sync_partition(
    addr: SocketAddr,
    mode: Mode,
    trust: Trust,
    ticket: [u8; 32],
    client: &mut PartClient,
    chunks: &[ChunkPos],
) -> Result<(Transport, PartReport)> {
    sync_partition_with(&Session::new(addr, trust), mode, ticket, client, chunks).await
}

/// 在调用方持有的会话上同步，轮询时复用同一条连接。
pub async fn sync_partition_with(
    session: &Session,
    mode: Mode,
    ticket: [u8; 32],
    client: &mut PartClient,
    chunks: &[ChunkPos],
) -> Result<(Transport, PartReport)> {
    ensure!(
        chunks.len() <= MAX_REQUEST_CHUNKS,
        "at most {MAX_REQUEST_CHUNKS} chunks per request"
    );
    let req = client.request(chunks);
    let query = encode_request(&ticket, req.have_table, &req.items);
    let (transport, mut reply) = session.request(mode, &query).await?;
    let raw = timeout(REQUEST_DEADLINE, read_reply(&mut reply))
        .await
        .context("actor sync timed out")??;
    let report = client.apply(&req, &raw)?;
    Ok((transport, report))
}

/// 回复没有总长度前缀，读到流结束；总量先限制再收，不信任对端。
async fn read_reply(reader: &mut (impl tokio::io::AsyncRead + Unpin)) -> Result<Vec<u8>> {
    let mut buf = Vec::new();
    reader
        .take(MAX_REPLY_BYTES as u64 + 1)
        .read_to_end(&mut buf)
        .await?;
    ensure!(buf.len() <= MAX_REPLY_BYTES, "actor reply exceeds budget");
    Ok(buf)
}
