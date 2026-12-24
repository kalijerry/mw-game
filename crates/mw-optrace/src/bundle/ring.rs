//! 常驻 60 秒固定内存上限的按键与收发消息头环形缓冲。

use super::{
    truncate_utf8, KeySample, MsgDir, MsgHeader, MAX_KEYS, MAX_MESSAGES, MAX_SMALL_STR, WINDOW_US,
};
use std::collections::VecDeque;
use std::sync::Mutex;

/// 常驻 60 秒固定内存上限的按键与消息头环形缓冲。
pub struct InputNetRings {
    keys: Mutex<VecDeque<(u64, KeySample)>>,
    messages: Mutex<VecDeque<(u64, MsgHeader)>>,
    key_cap: usize,
    msg_cap: usize,
    window_us: u64,
}

impl Default for InputNetRings {
    fn default() -> Self {
        Self::new(MAX_KEYS, MAX_MESSAGES, WINDOW_US)
    }
}

impl InputNetRings {
    /// 创建指定上限与时间窗口（微秒）的环形缓冲。
    pub fn new(key_cap: usize, msg_cap: usize, window_us: u64) -> Self {
        Self {
            keys: Mutex::new(VecDeque::new()),
            messages: Mutex::new(VecDeque::new()),
            key_cap: key_cap.max(1),
            msg_cap: msg_cap.max(1),
            window_us,
        }
    }

    /// 记录一次按键动作（仅物理键名，不传文本字符）。
    pub fn push_key(&self, now_us: u64, key: &str, down: bool, repeat: bool) {
        let Ok(mut q) = self.keys.lock() else {
            return;
        };
        let cutoff = now_us.saturating_sub(self.window_us);
        while q.front().is_some_and(|(ts, _)| *ts < cutoff) {
            q.pop_front();
        }
        if q.len() >= self.key_cap {
            q.pop_front();
        }
        q.push_back((
            now_us,
            KeySample {
                t_us: now_us,
                key: truncate_utf8(key, MAX_SMALL_STR).to_owned(),
                down,
                repeat,
            },
        ));
    }

    /// 记录一次收发消息头（不含消息体、地址或聊天内容）。
    pub fn push_msg(&self, now_us: u64, dir: MsgDir, kind: &str, bytes: u32, ok: bool) {
        let Ok(mut q) = self.messages.lock() else {
            return;
        };
        let cutoff = now_us.saturating_sub(self.window_us);
        while q.front().is_some_and(|(ts, _)| *ts < cutoff) {
            q.pop_front();
        }
        if q.len() >= self.msg_cap {
            q.pop_front();
        }
        q.push_back((
            now_us,
            MsgHeader {
                t_us: now_us,
                dir,
                kind: truncate_utf8(kind, MAX_SMALL_STR).to_owned(),
                bytes,
                ok,
            },
        ));
    }

    /// 导出截至 `now_us` 最近窗口内的按键和消息头，并将时间戳折算为相对 `window_start_us`。
    pub fn snapshot(&self, now_us: u64) -> (Vec<KeySample>, Vec<MsgHeader>, u64) {
        let cutoff = now_us.saturating_sub(self.window_us);
        let keys = self
            .keys
            .lock()
            .map(|q| {
                q.iter()
                    .filter(|(ts, _)| *ts >= cutoff)
                    .map(|(ts, k)| KeySample {
                        t_us: ts.saturating_sub(cutoff),
                        ..k.clone()
                    })
                    .collect()
            })
            .unwrap_or_default();
        let messages = self
            .messages
            .lock()
            .map(|q| {
                q.iter()
                    .filter(|(ts, _)| *ts >= cutoff)
                    .map(|(ts, m)| MsgHeader {
                        t_us: ts.saturating_sub(cutoff),
                        ..m.clone()
                    })
                    .collect()
            })
            .unwrap_or_default();
        (keys, messages, cutoff)
    }

    /// 清空缓冲。
    pub fn clear(&self) {
        if let Ok(mut q) = self.keys.lock() {
            q.clear();
        }
        if let Ok(mut q) = self.messages.lock() {
            q.clear();
        }
    }
}
