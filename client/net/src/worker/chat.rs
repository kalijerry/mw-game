//! 每次只保留一条已编号输入。按公开游标轮询，命令结论只交给本端。
use super::Worker;
use crate::{ChatStatus, SessionEvent};
use mw_network::RequestError;
use std::{
    sync::mpsc::Receiver,
    time::{Duration, Instant},
};

#[derive(Default)]
pub(super) struct Chat {
    cursor: u64,
    next: Option<u64>,
    pending: Option<String>,
    retries: u32,
    due: Option<Instant>,
}

impl Worker {
    fn chat_error(&self, status: ChatStatus) {
        self.emit(SessionEvent::Chat {
            lines: Vec::new(),
            status: Some(status),
        });
    }

    pub(super) fn reset_chat(&mut self, rx: &Receiver<String>) {
        let queued = rx.try_iter().count();
        if queued > 0 || self.chat.pending.is_some() {
            self.chat_error(ChatStatus::Expired);
        }
        self.chat = Chat::default();
    }

    pub(super) async fn poll_chat(&mut self, rx: &Receiver<String>) {
        let Some(instance) = self.instance else {
            return;
        };
        if self.chat.due.is_some_and(|due| due > Instant::now()) {
            return;
        }
        self.chat.due = Some(Instant::now() + Duration::from_millis(250));
        // 先轮询取服务端高水位。重试时保留原号、原文、原游标。
        if self.chat.next.is_some() && self.chat.pending.is_none() {
            self.chat.pending = rx.try_recv().ok();
        }
        let text = self.chat.pending.as_deref().unwrap_or_default();
        let seq = if text.is_empty() {
            0
        } else {
            self.chat.next.unwrap_or_default()
        };
        let result = self
            .client
            .chat(self.cfg.mode, instance, seq, self.chat.cursor, text)
            .await;
        match result {
            Ok(reply) => {
                let command = text.starts_with('/');
                self.chat.pending = None;
                self.chat.retries = 0;
                self.chat.next = Some(reply.next);
                if reply.cursor < self.chat.cursor
                    || u64::try_from(reply.lines.len()).unwrap_or(u64::MAX)
                        > reply.cursor - self.chat.cursor
                {
                    self.chat_error(ChatStatus::Expired);
                    return;
                }
                self.chat.cursor = reply.cursor;
                if let ChatStatus::Teleport(feet) = reply.status {
                    if command {
                        self.install_spawn(feet);
                    }
                }
                let status = (command || reply.status != ChatStatus::Ok).then_some(reply.status);
                if status.is_some() || !reply.lines.is_empty() {
                    self.emit(SessionEvent::Chat {
                        lines: reply.lines,
                        status,
                    });
                }
            }
            Err(err) => {
                let code = RequestError::of(&err);
                if self.stop_on_protocol_error(code) {
                    self.reset_chat(rx);
                } else if code.is_some_and(RequestError::is_retryable) && self.chat.retries < 3 {
                    self.chat.due =
                        Some(Instant::now() + Duration::from_millis(500 << self.chat.retries));
                    self.chat.retries += 1;
                } else {
                    // 未知结果不能换号重交。重连后先取服务器给出的下一可用号。
                    if self.chat.pending.take().is_some() {
                        self.chat_error(ChatStatus::Expired);
                    }
                    self.chat.next = None;
                    self.chat.retries = 0;
                    self.enter_reconnect(err.to_string());
                }
            }
        }
    }
}
