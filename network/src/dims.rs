//! 客户端的维度作用域：记录当前 `(DimensionId, dim_epoch)`，对迟到的包把关。
//!
//! 所有带维度的请求在票据之后带上 [`DimTracker::current`]，回复体前缀是服务端回显的作用域。
//! [`DimTracker::admit`] 把回显与当前作用域比较：低于当前时代的迟到回复被丢弃，
//! 高于当前时代说明服务端已换维而本端还没收到“维度已变”消息。两者都返回
//! [`RequestError::StaleDimension`]，调用方须先 [`crate::authority::LiveClient::sync_dimension`]。
use crate::RequestError;
use anyhow::{Context, Result};
use mw_wire::{DimScope, ScopeCheck, MAX_DIMENSION_LEN};
use std::sync::{Arc, Mutex};
use tokio::io::{AsyncRead, AsyncReadExt};

/// 同一连接上各请求共享的当前作用域。克隆得到同一份状态。
#[derive(Clone, Debug, Default)]
pub struct DimTracker(Arc<Mutex<Inner>>);

#[derive(Debug, Default)]
struct Inner {
    scope: Option<DimScope>,
    /// 已丢弃的低时代回复数，供测试与诊断。
    dropped: u64,
}

impl DimTracker {
    fn lock(&self) -> std::sync::MutexGuard<'_, Inner> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// 当前作用域；尚未收到服务端通知时是主维度的首个时代。
    pub fn current(&self) -> DimScope {
        self.lock().scope.clone().unwrap_or_else(DimScope::initial)
    }

    /// 已因时代过低而丢弃的回复数。
    pub fn dropped(&self) -> u64 {
        self.lock().dropped
    }

    /// 校验回复回显的作用域。
    pub fn admit(&self, echoed: &DimScope) -> Result<(), RequestError> {
        let mut inner = self.lock();
        let now = inner.scope.clone().unwrap_or_else(DimScope::initial);
        match now.check(echoed) {
            ScopeCheck::Current => Ok(()),
            ScopeCheck::Late => {
                inner.dropped += 1;
                Err(RequestError::StaleDimension)
            }
            ScopeCheck::Ahead => Err(RequestError::StaleDimension),
            ScopeCheck::Invalid => Err(RequestError::Rejected),
        }
    }

    /// 应用“维度已变”消息。只接受更高的时代，迟到或重复的消息返回 `false`。
    pub fn apply_change(&self, to: DimScope) -> bool {
        let mut inner = self.lock();
        let now = inner.scope.clone().unwrap_or_else(DimScope::initial);
        if to.epoch <= now.epoch {
            return false;
        }
        inner.scope = Some(to);
        true
    }

    /// 入场或重连时按服务端当前作用域重置，不要求时代递增（开服实例可能已更换）。
    pub fn reset(&self, to: DimScope) {
        self.lock().scope = Some(to);
    }
}

/// 在已编码的请求（四字节标记加 32 字节票据起头）的票据之后插入作用域。
pub(crate) fn scoped_request(mut request: Vec<u8>, scope: &DimScope) -> Vec<u8> {
    let tail = request.split_off(36);
    scope.encode_into(&mut request);
    request.extend(tail);
    request
}

/// 读一个作用域前缀。
pub(crate) async fn read_scope(reader: &mut (impl AsyncRead + Unpin)) -> Result<DimScope> {
    let len = reader.read_u8().await? as usize;
    anyhow::ensure!(len <= MAX_DIMENSION_LEN, "dimension scope too long");
    let mut bytes = vec![len as u8];
    bytes.resize(1 + len + 8, 0);
    reader.read_exact(&mut bytes[1..]).await?;
    DimScope::decode(&bytes)
        .map_err(|e| anyhow::anyhow!("invalid dimension scope {e:?}"))
        .context("dimension scope")
}

#[cfg(test)]
mod tests {
    use super::*;
    use mw_wire::WireDim;

    fn at(epoch: u64) -> DimScope {
        DimScope::new(WireDim::main(), epoch)
    }

    #[test]
    fn late_replies_are_dropped_and_counted() {
        let dims = DimTracker::default();
        assert_eq!(dims.current(), DimScope::initial());
        assert!(dims.admit(&at(1)).is_ok());
        assert!(dims.apply_change(at(3)));
        // 切维前发出的区块与状态包在新时代到达：丢弃。
        assert_eq!(dims.admit(&at(1)), Err(RequestError::StaleDimension));
        assert_eq!(dims.admit(&at(2)), Err(RequestError::StaleDimension));
        assert_eq!(dims.dropped(), 2);
        assert!(dims.admit(&at(3)).is_ok());
        // 服务端领先：本端还没收到“维度已变”，同样不接受，但不算迟到。
        assert_eq!(dims.admit(&at(4)), Err(RequestError::StaleDimension));
        assert_eq!(dims.dropped(), 2);
        let other = DimScope::new(WireDim::parse("mod_x:far").unwrap(), 3);
        assert_eq!(dims.admit(&other), Err(RequestError::Rejected));
    }

    #[test]
    fn dimension_changes_only_move_forward() {
        let dims = DimTracker::default();
        let shared = dims.clone();
        assert!(dims.apply_change(at(4)));
        assert!(!shared.apply_change(at(4)), "重复消息");
        assert!(!shared.apply_change(at(2)), "迟到的消息");
        assert_eq!(shared.current().epoch, 4);
        // 换开服实例后以入场回复为准，时代可以回到低值。
        dims.reset(at(1));
        assert_eq!(shared.current().epoch, 1);
    }
}
