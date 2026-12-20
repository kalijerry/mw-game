//! 以开服实例和票据身份隔离聊天序号。轮询不消耗操作号，也不重放任何指令。
mod commands;
mod transport;

use super::{state::AuthorityState, TicketDigest};
use anyhow::{ensure, Context, Result};
use mw_session::PlayerId;
use std::collections::{BTreeMap, VecDeque};
use tokio::sync::oneshot;

pub(crate) const CHAT_REQUEST: &[u8; 4] = b"MWT1";
const MAX_TEXT: usize = 512;
const PAGE: usize = 24;
const HISTORY: usize = 256;

/// 由服务端分配来源的公开发言。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChatLine {
    /// 由票据确定的稳定身份。
    pub player: PlayerId,
    /// 经过长度和控制字符检查的聊天内容。
    pub text: String,
}

/// 输入处理结果。拒绝、不可用或过期时，客户端均不得本地执行。
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ChatStatus {
    /// 成功执行、广播或只读轮询。
    Ok,
    /// 无对应权限。
    Denied,
    /// 内容或参数无效。
    Invalid,
    /// 所需的服务端系统尚未就绪。
    Unavailable,
    /// 序号已过期、越过预期号或与原操作冲突。
    Expired,
    /// 已通过碰撞与权限检查的服务端传送位置。
    Teleport([f32; 3]),
    /// 服务端太阳时间（小时）。
    Time(f32),
}

/// 最多一页聊天和当前操作的私有结果。
#[derive(Debug, Clone, PartialEq)]
pub struct ChatReply {
    /// 当前玩家下一次可用输入号。
    pub next: u64,
    /// 下一次轮询携带的公开消息游标。
    pub cursor: u64,
    /// 按广播顺序返回的消息。
    pub lines: Vec<ChatLine>,
    /// 本次请求的处理结果。
    pub status: ChatStatus,
}

#[derive(Default)]
pub(super) struct Chat {
    tip: u64,
    lines: VecDeque<ChatLine>,
    last: BTreeMap<(PlayerId, u64), (u64, String, ChatStatus)>,
}

impl Chat {
    fn page(&self, cursor: u64, next: u64, status: ChatStatus) -> ChatReply {
        let start = cursor.min(self.tip).max(self.tip - self.lines.len() as u64);
        let offset = self.lines.len() - (self.tip - start) as usize;
        let lines: Vec<_> = self.lines.iter().skip(offset).take(PAGE).cloned().collect();
        ChatReply {
            next,
            cursor: start + lines.len() as u64,
            lines,
            status,
        }
    }
    fn broadcast(&mut self, player: PlayerId, text: String) -> ChatStatus {
        let Some(next) = self.tip.checked_add(1) else {
            return ChatStatus::Unavailable;
        };
        if self.lines.len() == HISTORY {
            self.lines.pop_front();
        }
        self.tip = next;
        self.lines.push_back(ChatLine { player, text });
        ChatStatus::Ok
    }
}

pub(super) struct Query {
    ticket: TicketDigest,
    seq: u64,
    cursor: u64,
    text: String,
    reply: oneshot::Sender<Result<ChatReply>>,
}

impl Query {
    pub(super) fn respond(self, st: &mut AuthorityState) {
        let result = self.execute(st).and_then(|r| {
            st.publish_changes()?;
            Ok(r)
        });
        let _ = self.reply.send(result);
    }
    fn execute(&self, st: &mut AuthorityState) -> Result<ChatReply> {
        let key = st
            .grants
            .authorize_any(&self.ticket)
            .context("invalid chat ticket")?;
        ensure!(
            self.text.is_empty() == (self.seq == 0),
            "invalid chat sequence"
        );
        let prior = st.chat.last.get(&key);
        let next = prior.map_or(1, |(n, _, _)| n.saturating_add(1));
        let status = if self.seq == 0 {
            ChatStatus::Ok
        } else if self.seq != next || self.seq == u64::MAX {
            match prior {
                Some((n, body, result)) if *n == self.seq && body == &self.text => *result,
                _ => ChatStatus::Expired,
            }
        } else {
            let text = self.text.trim();
            let status = if text.is_empty() || self.text.chars().any(char::is_control) {
                ChatStatus::Invalid
            } else if let Some(command) = text.strip_prefix('/') {
                commands::execute(st, key.0, &self.ticket, command)
            } else {
                st.chat.broadcast(key.0, text.to_owned())
            };
            st.chat
                .last
                .insert(key, (self.seq, self.text.clone(), status));
            return Ok(st.chat.page(self.cursor, next + 1, status));
        };
        Ok(st.chat.page(self.cursor, next, status))
    }
}
