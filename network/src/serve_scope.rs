//! 维度作用域在分发层的统一处理：请求里紧跟票据读出作用域并核对时代，回复体前缀回显当前作用域。
//! 各服务的处理函数只看到去掉作用域后的请求，作用域以参数传入需要它的地方。
use crate::{dims::read_scope, serve::Handlers, RequestError};
use anyhow::{Context, Result};
use mw_wire::{DimScope, ScopeCheck};
use std::io::Cursor;
use tokio::io::{AsyncRead, AsyncReadExt};

/// 回复体的来源。场景回复由发送方持有原始快照，其他请求沿用已有的独占缓冲。
pub(crate) enum Body {
    Owned(Vec<u8>),
    Scene(crate::sync::SceneReply),
}

/// 带维度作用域的请求，其回复体前缀是服务端回显的当前作用域；其余请求前缀为空。
pub(crate) struct Reply {
    scope: Vec<u8>,
    body: Body,
}

impl Reply {
    /// 依序写出的两段：作用域前缀和回复体。
    pub(crate) fn parts(&self) -> [&[u8]; 2] {
        let body = match &self.body {
            Body::Owned(bytes) => bytes.as_slice(),
            Body::Scene(reply) => &reply.bytes,
        };
        [&self.scope, body]
    }
}

impl From<Body> for Reply {
    fn from(body: Body) -> Self {
        Self {
            scope: Vec::new(),
            body,
        }
    }
}

/// 回复前缀携带作用域的请求：所有维度相关的请求。入场、握手、聊天、名册等会话级请求不在其列。
pub(crate) fn scoped(tag: &[u8]) -> bool {
    tag == crate::sync::REQUEST
        || tag == crate::authority::INTEREST_REQUEST
        || tag == crate::authority::QUERY_REQUEST
        || tag == crate::authority::PRESENCE_REQUEST
        || tag == crate::sync::PARTITION_REQUEST
        || tag == crate::authority::CMD_REQUEST
        || tag == crate::authority::SERVER_CMD_REQUEST
}

/// 写请求在账本里封存未执行，核账查询按原作用域重算摘要，二者由服务自己核对时代。
/// 其余请求没有可封存的操作，时代不符在进队列之前拒绝。
fn gated(tag: &[u8]) -> bool {
    scoped(tag)
        && tag != crate::authority::QUERY_REQUEST
        && tag != crate::authority::CMD_REQUEST
        && tag != crate::authority::SERVER_CMD_REQUEST
}

impl Handlers {
    pub(crate) async fn reply(&self, reader: &mut (impl AsyncRead + Unpin)) -> Result<Reply> {
        let mut message = [0u8; 4];
        reader.read_exact(&mut message).await?;
        if !scoped(&message) {
            return self.route(&message, reader, None).await.map(Reply::from);
        }
        let mut ticket = [0u8; 32];
        reader.read_exact(&mut ticket).await?;
        let scope = read_scope(reader).await.context("request scope")?;
        if gated(&message) {
            self.gate(&ticket, &scope)?;
        }
        // 回显的是处理这个请求时的作用域，在执行之前取得：`/dim` 换维的回执仍然回显旧作用域，
        // 新作用域经“维度已变”消息交付，客户端不会把已执行的换维命令当成迟到的回复丢掉。
        let echo = self.echo(&ticket, &scope).encode();
        // 把票据放回去，处理函数照旧从票据读起。
        let mut rest = Cursor::new(ticket).chain(&mut *reader);
        let body = self.route(&message, &mut rest, Some(&scope)).await?;
        Ok(Reply { scope: echo, body })
    }

    fn gate(&self, ticket: &[u8; 32], scope: &DimScope) -> Result<()> {
        match &self.authority {
            Some(authority) => authority.gate_scope(ticket, scope),
            // 没有权威服务的独立宿主没有换维，只托管主维度。
            None if scope.dim.is_main() => Ok(()),
            None => Err(RequestError::Rejected.into()),
        }
    }

    fn echo(&self, ticket: &[u8; 32], scope: &DimScope) -> DimScope {
        self.authority
            .as_ref()
            .and_then(|a| a.current_scope(ticket))
            .unwrap_or_else(|| scope.clone())
    }
}

/// 请求作用域与服务端当前作用域的比较结果映射为请求级错误。
pub(crate) fn verdict(check: ScopeCheck) -> Result<(), RequestError> {
    match check {
        ScopeCheck::Current => Ok(()),
        ScopeCheck::Late | ScopeCheck::Ahead => Err(RequestError::StaleDimension),
        ScopeCheck::Invalid => Err(RequestError::Rejected),
    }
}
