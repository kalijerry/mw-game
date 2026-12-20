//! 网络客户端：持有镜像，生成 `MWA2` 请求，应用回复。

use super::codec::encode_request;
use super::decode::decode_reply;
use super::msg::*;
use crate::sync::partition::{Mirror, Stage};
use crate::{limits::REQUEST_DEADLINE, session::Session, trust::Trust, Mode, Transport};
use anyhow::{ensure, Context, Result};
use mw_world::ChunkPos;
use std::{collections::BTreeMap, net::SocketAddr};
use tokio::{io::AsyncReadExt, time::timeout};

/// 一次回复应用后的汇总，调用方据此决定下一轮请求哪些区块。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PartReport {
    /// 已追平的区块。
    pub current: Vec<ChunkPos>,
    /// 还有后续内容（帧被截断或快照还有后续页）的区块，应立即继续请求。
    pub more: Vec<ChunkPos>,
    /// 本次没有处理到的区块，稍后再请求。
    pub deferred: Vec<ChunkPos>,
    /// 无权访问的区块：本地实体已清理。
    pub no_access: Vec<ChunkPos>,
}

#[derive(Clone, Copy, Debug)]
struct Pending {
    sub_epoch: u64,
    snapshot: u64,
    next: u32,
}

/// 客户端状态：镜像加每个区块正在进行的快照。
#[derive(Debug, Default)]
pub struct PartClient {
    mirror: Mirror,
    pending: BTreeMap<ChunkPos, Pending>,
}

impl PartClient {
    /// 空客户端。
    pub fn new() -> Self {
        Self::default()
    }

    /// 实体镜像。
    pub fn mirror(&self) -> &Mirror {
        &self.mirror
    }

    /// 为给定区块生成请求项：进行中的快照带游标，已同步的带代次与修订号，其余全零。
    pub fn items(&self, chunks: &[ChunkPos]) -> Vec<Item> {
        chunks
            .iter()
            .map(|&chunk| {
                let mut it = Item::new(chunk);
                if let Some(p) = self.pending.get(&chunk) {
                    it.sub_epoch = p.sub_epoch;
                    it.snapshot = p.snapshot;
                    it.offset = p.next;
                } else if let Some(s) = self.mirror.synced(chunk) {
                    it.sub_epoch = s.sub_epoch;
                    it.stream_epoch = s.stream_epoch;
                    it.rev = s.rev;
                }
                it
            })
            .collect()
    }

    /// 应用一次回复。`items` 是对应请求的各项，回复必须与之逐个对应。
    /// 不合法的回复整体拒绝，已有状态不变（先解码再应用）。
    pub fn apply(&mut self, items: &[Item], raw: &[u8]) -> Result<PartReport> {
        let chunks: Vec<ChunkPos> = items.iter().map(|i| i.chunk).collect();
        let replies = decode_reply(raw, &chunks)?;
        let mut report = PartReport::default();
        for (item, r) in items.iter().zip(replies) {
            let chunk = r.chunk;
            match r.status {
                Status::NoAccess => {
                    self.mirror.no_access(chunk, item.sub_epoch);
                    self.pending.remove(&chunk);
                    report.no_access.push(chunk);
                }
                Status::Deferred => report.deferred.push(chunk),
                Status::Complete | Status::Partial => {
                    let more = r.status == Status::Partial;
                    let ok = self.payload(chunk, r.payload.context("missing payload")?)?;
                    if ok && more {
                        report.more.push(chunk);
                    } else if ok {
                        report.current.push(chunk);
                    } else {
                        // 对不上（漏页、版本不连续）：丢弃进度，下一轮从快照重新开始。
                        report.more.push(chunk);
                    }
                }
            }
        }
        Ok(report)
    }

    fn payload(&mut self, chunk: ChunkPos, p: Payload) -> Result<bool> {
        Ok(match p {
            Payload::Current {
                sub_epoch,
                stream_epoch,
                rev,
            } => self.mirror.synced(chunk).is_some_and(|s| {
                s.sub_epoch == sub_epoch && s.stream_epoch == stream_epoch && s.rev == rev
            }),
            Payload::Frames {
                sub_epoch,
                stream_epoch,
                frames,
            } => {
                let mut ok = true;
                for (rev, events) in &frames {
                    if !self
                        .mirror
                        .apply_frame(chunk, sub_epoch, stream_epoch, *rev, events)
                    {
                        ok = false;
                        break;
                    }
                }
                if !ok {
                    self.mirror.reset_sync(chunk);
                }
                ok
            }
            Payload::Snapshot {
                sub_epoch,
                stream_epoch,
                rev,
                snapshot,
                offset,
                next,
                entities,
            } => {
                if offset == 0
                    && !self
                        .mirror
                        .begin_snapshot(chunk, sub_epoch, stream_epoch, rev)
                {
                    self.pending.remove(&chunk);
                    return Ok(false);
                }
                match self
                    .mirror
                    .stage_page(chunk, sub_epoch, offset as usize, &entities)
                {
                    Stage::Ok => {}
                    Stage::Dropped | Stage::Gap => {
                        self.pending.remove(&chunk);
                        return Ok(false);
                    }
                }
                if next == NO_NEXT {
                    self.pending.remove(&chunk);
                    self.mirror.install_snapshot(chunk, sub_epoch)
                } else {
                    self.pending.insert(
                        chunk,
                        Pending {
                            sub_epoch,
                            snapshot,
                            next,
                        },
                    );
                    true
                }
            }
            Payload::Restart => {
                self.mirror.abandon_snapshot(chunk);
                self.pending.remove(&chunk);
                false
            }
        })
    }
}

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
    ensure!(chunks.len() <= MAX_REQUEST_CHUNKS, "too many chunks");
    let items = client.items(chunks);
    let (transport, mut reply) = session
        .request(mode, &encode_request(&ticket, &items))
        .await?;
    let raw = timeout(REQUEST_DEADLINE, read_reply(&mut reply, chunks.len()))
        .await
        .context("actor sync timed out")??;
    let report = client.apply(&items, &raw)?;
    Ok((transport, report))
}

/// 读回复：长度没有前缀，按格式边读边解析不现实，所以读到流结束，同时限制总量。
async fn read_reply(
    reader: &mut (impl tokio::io::AsyncRead + Unpin),
    _chunks: usize,
) -> Result<Vec<u8>> {
    let mut buf = Vec::new();
    reader
        .take(MAX_REPLY_BYTES as u64 + 1)
        .read_to_end(&mut buf)
        .await?;
    ensure!(buf.len() <= MAX_REPLY_BYTES, "actor reply exceeds budget");
    Ok(buf)
}
