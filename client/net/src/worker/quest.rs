//! 任务书请求：查询只留最新版本号，操作排队逐个发。

use super::Worker;
use crate::{QuestCommand, SessionEvent};
use mw_network::RequestError;
use std::collections::VecDeque;

/// 还没发出去的任务书请求。
#[derive(Default)]
pub(super) struct Queue {
    have: Option<u64>,
    commands: VecDeque<QuestCommand>,
}

impl Queue {
    pub(super) fn push(&mut self, have: u64, command: Option<QuestCommand>) {
        self.have = Some(have);
        self.commands.extend(command);
    }
}

impl Worker {
    pub(super) async fn flush_quests(&mut self) {
        while let Some(have) = self.quests.have {
            let command = self.quests.commands.pop_front();
            let sent = self
                .client
                .quest_sync(self.cfg.mode, have, command.as_ref())
                .await;
            if self.quests.commands.is_empty() {
                self.quests.have = None;
            }
            match sent {
                Ok((_, snapshot)) => self.emit(SessionEvent::Quests(Box::new(snapshot))),
                Err(err) => {
                    // 业务拒绝与忙、超时只让这一次失败；其余错误按连接问题处理。
                    let code = RequestError::of(&err);
                    let local = code.is_some_and(|c| {
                        c == RequestError::Rejected || RequestError::is_retryable(c)
                    });
                    if command.is_some() {
                        self.emit(SessionEvent::QuestFailed(err.to_string()));
                    }
                    if !local && !self.stop_on_protocol_error(code) {
                        self.enter_reconnect(err.to_string());
                        return;
                    }
                }
            }
        }
    }
}
