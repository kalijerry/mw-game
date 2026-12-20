//! 服务端按玩家持有的当前维度与 `dim_epoch`，以及换维命令的桩。
//!
//! 目前服务端只有一个世界，即主维度 `base:overworld`。换到其他维度一律拒绝，直到权威端持有多个维度实例
//! （见 `docs/design/foundation/dimensions.md` 第 9 节第 7 步的后续工作）。时代机制本身已完整：
//! 对主维度的重入也推进时代，旧时代的在途写请求因此不会落到新时代。表不落盘，换开服实例后客户端经入场请求重取。
use super::AuthorityService;
use crate::{serve_scope::verdict, RequestError};
use anyhow::{Context, Result};
use mw_session::PlayerId;
use mw_wire::{seal_dim_changed, DimScope, ScopeCheck, WireDim};
use std::collections::BTreeMap;
use std::sync::Mutex;
use tokio::io::{AsyncRead, AsyncReadExt};

pub(crate) const DIM_REQUEST: &[u8; 4] = b"MWD1";

/// 玩家号到当前作用域。没有记录的玩家处于主维度的首个时代。
#[derive(Default)]
pub(crate) struct DimTable(Mutex<BTreeMap<PlayerId, DimScope>>);

impl DimTable {
    fn lock(&self) -> std::sync::MutexGuard<'_, BTreeMap<PlayerId, DimScope>> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub(crate) fn current(&self, player: PlayerId) -> DimScope {
        self.lock()
            .get(&player)
            .cloned()
            .unwrap_or_else(DimScope::initial)
    }

    pub(crate) fn check(&self, player: PlayerId, incoming: &DimScope) -> ScopeCheck {
        self.current(player).check(incoming)
    }

    /// 请求的作用域恰是当前作用域，且该维度由本服托管。
    pub(crate) fn accepts(&self, player: PlayerId, incoming: &DimScope) -> bool {
        self.check(player, incoming) == ScopeCheck::Current && hosted(&incoming.dim)
    }

    /// 把玩家换到 `target` 并推进时代。未托管的维度返回错误，状态不变。
    pub(crate) fn switch(&self, player: PlayerId, target: &str) -> Result<DimScope> {
        let dim = WireDim::parse(target).map_err(|_| anyhow::anyhow!("invalid dimension id"))?;
        anyhow::ensure!(
            hosted(&dim),
            "dimension {target} is not hosted by this server"
        );
        let mut table = self.lock();
        let next = table
            .get(&player)
            .cloned()
            .unwrap_or_else(DimScope::initial)
            .advance(dim)
            .context("dimension epoch exhausted")?;
        table.insert(player, next.clone());
        Ok(next)
    }
}

/// 服务端托管的维度。多实例落地前只有主维度。
fn hosted(dim: &WireDim) -> bool {
    dim.is_main()
}

impl AuthorityService {
    /// 请求作用域与玩家当前作用域不符时拒绝。无效票据交给各处理函数照旧报错。
    pub(crate) fn gate_scope(&self, ticket: &[u8; 32], scope: &DimScope) -> Result<()> {
        let (player, _) = self
            .grants
            .resolve_ticket(ticket)
            .context("access denied")?;
        verdict(self.dims.check(player, scope))?;
        if !hosted(&scope.dim) {
            return Err(RequestError::Rejected.into());
        }
        Ok(())
    }

    pub(crate) fn current_scope(&self, ticket: &[u8; 32]) -> Option<DimScope> {
        let (player, _) = self.grants.resolve_ticket(ticket)?;
        Some(self.dims.current(player))
    }

    /// `MWD1`：返回玩家当前作用域的“维度已变”帧。客户端落后时用它追上。
    pub(crate) async fn respond_dimension(
        &self,
        reader: &mut (impl AsyncRead + Unpin),
    ) -> Result<Vec<u8>> {
        let mut ticket = [0u8; 32];
        reader.read_exact(&mut ticket).await?;
        let (player, _) = self
            .grants
            .resolve_ticket(&ticket)
            .context("access denied")?;
        self.grants.check_allowed(player)?;
        let mut rest = [0u8; 1];
        anyhow::ensure!(reader.read(&mut rest).await? == 0, "trailing request bytes");
        Ok(seal_dim_changed(&self.dims.current(player)))
    }
}
