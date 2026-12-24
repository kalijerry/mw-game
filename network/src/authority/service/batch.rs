//! 成批取区块：一次请求里逐块鉴权、等待载入、取场景。远端合成一个压缩回复，
//! 进程内会话直接共享发布对象里的 `Arc<Scene>`，跳过编解码和压缩。只读，重发无害。
use super::super::AuthorityService;
use crate::dimension::DimScope;
use crate::snapshot::Transfer;
use crate::sync::{batch, local_mapping, LocalTables, SyncService, View};
use crate::RequestError;
use anyhow::Result;
use mw_world::{BlockRegistry, ChunkPos};
use std::sync::Arc;
use std::time::Duration;
use tokio::io::{AsyncRead, AsyncReadExt};

/// 一批里等地形载入的总时间。到点还没好的按忙回复，客户端下一批再要。
const LOAD_WAIT: Duration = Duration::from_millis(1500);

impl AuthorityService {
    async fn load_batch(
        self: &Arc<Self>,
        ticket: [u8; 32],
        scope: &DimScope,
        wanted: &[ChunkPos],
    ) -> Result<Vec<std::result::Result<(), RequestError>>> {
        let (player, _) = self
            .grants
            .authorize_any(&ticket)
            .ok_or(RequestError::Rejected)?;
        self.dims
            .admit(player, scope)
            .map_err(|rejection| anyhow::Error::from(rejection.status()))?;
        let deadline = tokio::time::Instant::now() + LOAD_WAIT;
        let loads: Vec<_> = wanted
            .iter()
            .map(|&p| {
                let (service, dim) = (self.clone(), scope.dim.clone());
                tokio::spawn(async move {
                    let load = service.prepare_chunk_in(ticket, dim, p);
                    match tokio::time::timeout_at(deadline, load).await {
                        Ok(done) => {
                            done.map_err(|e| RequestError::of(&e).unwrap_or(RequestError::Rejected))
                        }
                        Err(_) => Err(RequestError::Busy),
                    }
                })
            })
            .collect();
        let mut results = Vec::with_capacity(loads.len());
        for load in loads {
            results.push(load.await?);
        }
        Ok(results)
    }

    pub(crate) async fn respond_batch(
        self: &Arc<Self>,
        reader: &mut (impl AsyncRead + Unpin),
        sync: Arc<SyncService>,
    ) -> Result<Vec<u8>> {
        let mut ticket = [0; 32];
        reader.read_exact(&mut ticket).await?;
        let scope = DimScope::read(reader).await?;
        let batch::Ask {
            known,
            defer,
            wanted,
        } = batch::Ask::read(reader).await?;
        let positions: Vec<_> = wanted.iter().map(|&(p, _)| p).collect();
        let loads = self.load_batch(ticket, &scope, &positions).await?;
        let mut items = Vec::with_capacity(wanted.len());
        for ((pos, base), load) in wanted.into_iter().zip(loads) {
            let item = match load {
                Ok(()) => {
                    self.queue
                        .chunk_diag
                        .record(pos, mw_optrace::chunks::ChunkStage::Sending);
                    match sync.snapshot(&ticket, pos, base.unwrap_or_default()) {
                        Some(snap) => Ok(snap),
                        None => {
                            self.queue.chunk_diag.record_failed(pos, "rejected");
                            Err(RequestError::Rejected)
                        }
                    }
                }
                Err(e) => {
                    self.queue.chunk_diag.record_failed(pos, &e.to_string());
                    Err(e)
                }
            };
            items.push(item);
        }
        Ok(tokio::task::spawn_blocking(move || batch::encode_reply(&items, &known, defer)).await?)
    }

    /// 进程内会话成批取区块：与 [`Self::respond_batch`] 走相同的鉴权、维度门禁与加载等待，
    /// 但直接返回共享 `Arc<Scene>` 的视图，跳过线格式编解码与压缩解压。
    pub(crate) async fn fetch_chunks_local(
        self: &Arc<Self>,
        ticket: [u8; 32],
        scope: &DimScope,
        wanted: &[(ChunkPos, Option<&View>)],
        blocks: &dyn BlockRegistry,
        local_tables: &LocalTables,
    ) -> Result<Vec<Result<(Transfer, View)>>> {
        let positions: Vec<_> = wanted.iter().map(|&(p, _)| p).collect();
        let loads = self.load_batch(ticket, scope, &positions).await?;
        let mut mapping_cache = None;
        let mut out = Vec::with_capacity(wanted.len());
        for (&(pos, base), load) in wanted.iter().zip(loads) {
            let one = (|| {
                load.map_err(anyhow::Error::from)?;
                let pub_ = self
                    .publication(&ticket, pos)
                    .ok_or(RequestError::Rejected)?;
                if let Some(prev) = base.filter(|v| v.matches_publication(&pub_)) {
                    return Ok((Transfer::Unchanged, prev.clone()));
                }
                let mapping = local_mapping(&pub_, blocks, &mut mapping_cache);
                let tables = local_tables.get_or_build(pub_.names(), pub_.items())?;
                let view = View::from_publication(&pub_, tables, mapping)?;
                Ok((Transfer::Full, view))
            })();
            out.push(one);
        }
        Ok(out)
    }
}
