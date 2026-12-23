//! 代理事件环形缓冲：记录聊天、提示、动作结果、死亡与存档提示。

use serde_json::{json, Value};
use std::collections::VecDeque;
use std::time::Instant;

/// 事件日志容量上限（环形保留最新条数）。
const MAX_EVENTS: usize = 512;

/// 代理时间源：单机沿用本地模拟毫秒，接服务端时改用进局累计单调游玩毫秒。
#[derive(Default)]
pub struct PlayClock {
    remote_start: Option<Instant>,
    last_ms: u64,
}

impl PlayClock {
    /// 同步当前游玩模式：首次进入远端局时以 `now` 为起点，后续调用保留起点与 `last_ms` 以保证单调不倒退。
    pub fn sync(&mut self, remote: bool, now: Instant) {
        if !remote {
            self.reset();
        } else if self.remote_start.is_none() {
            self.remote_start = Some(now);
            self.last_ms = 0;
        }
    }

    /// 离开游玩局时复位，非游玩界面沿用调用方传入时间（标题为 0，加载页为加载耗时）。
    pub fn reset(&mut self) {
        self.remote_start = None;
        self.last_ms = 0;
    }

    /// 解析对外暴露的毫秒时间戳：单机透传 `sim_ms`，接服务端时返回不倒退的累计游玩毫秒。
    pub fn resolve(&mut self, sim_ms: u64, now: Instant) -> u64 {
        let Some(start) = self.remote_start else {
            return sim_ms;
        };
        let elapsed = now.saturating_duration_since(start).as_millis() as u64;
        let ms = elapsed.max(self.last_ms);
        self.last_ms = ms;
        ms
    }
}

/// 代理事件条目，供 `agent.events` 增量读取。
#[derive(Clone, Debug)]
pub struct AgentEvent {
    /// 单调递增序号。
    pub seq: u64,
    /// 事件记录时的游戏毫秒（标题界面为 0，单机为本地模拟毫秒，接服务端时为进局累计单调游玩毫秒）。
    pub t_ms: u64,
    /// 事件类别：`chat`、`notice`、`action`、`death`、`save`。
    pub kind: String,
    /// 事件文本。
    pub text: String,
}

impl AgentEvent {
    /// 转为约定 JSON 对象。
    pub fn to_json(&self) -> Value {
        json!({
            "seq": self.seq,
            "t_ms": self.t_ms,
            "kind": self.kind,
            "text": self.text,
        })
    }
}

/// 代理事件环形缓冲。
#[derive(Default)]
pub struct EventLog {
    next_seq: u64,
    last_chat_len: usize,
    items: VecDeque<AgentEvent>,
}

impl EventLog {
    /// 记一条事件。
    pub fn push(&mut self, t_ms: u64, kind: &str, text: impl Into<String>) {
        let seq = self.next_seq;
        self.next_seq += 1;
        if self.items.len() >= MAX_EVENTS {
            self.items.pop_front();
        }
        self.items.push_back(AgentEvent {
            seq,
            t_ms,
            kind: kind.to_string(),
            text: text.into(),
        });
    }

    /// 下一条事件的序号，用于动作前标记起点。
    pub fn next_seq(&self) -> u64 {
        self.next_seq
    }

    /// 读取 `seq >= since` 的增量事件。
    pub fn since(&self, since: u64) -> Vec<Value> {
        self.items
            .iter()
            .filter(|e| e.seq >= since)
            .map(AgentEvent::to_json)
            .collect()
    }

    /// 同步聊天记录增量，防止重复记录。
    pub fn sync_chat(&mut self, t_ms: u64, lines: &[&mw_chat::Line]) {
        if lines.len() < self.last_chat_len {
            self.last_chat_len = 0;
        }
        for line in &lines[self.last_chat_len..] {
            self.push(t_ms, "chat", line.text.clone());
        }
        self.last_chat_len = lines.len();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn play_clock_passes_through_local_sim_time() {
        let mut clock = PlayClock::default();
        let now = Instant::now();
        assert_eq!(clock.resolve(0, now), 0);
        assert_eq!(clock.resolve(1250, now), 1250);
        assert_eq!(clock.resolve(3400, now + Duration::from_secs(10)), 3400);
    }

    #[test]
    fn play_clock_advances_monotonically_when_remote() {
        let t0 = Instant::now();
        let mut clock = PlayClock::default();
        clock.sync(true, t0);

        let first = clock.resolve(0, t0 + Duration::from_millis(1200));
        let second = clock.resolve(0, t0 + Duration::from_millis(3700));
        assert_eq!(first, 1200);
        assert_eq!(second, 3700);
        assert!(second > first);

        // 重复 sync 不重置起点与 last_ms，且时间回拨输入不会倒退。
        clock.sync(true, t0 + Duration::from_secs(10));
        assert_eq!(clock.resolve(0, t0 + Duration::from_millis(3000)), 3700);
        assert_eq!(clock.resolve(0, t0 + Duration::from_millis(4200)), 4200);
    }

    #[test]
    fn play_clock_resets_between_sessions_and_records_monotonic_events() {
        let t0 = Instant::now();
        let mut clock = PlayClock::default();
        let mut log = EventLog::default();

        clock.sync(true, t0);
        log.push(
            clock.resolve(0, t0 + Duration::from_millis(800)),
            "notice",
            "a",
        );
        log.push(
            clock.resolve(0, t0 + Duration::from_millis(2100)),
            "action",
            "b",
        );
        let evs = log.since(0);
        let t1 = evs[0]["t_ms"].as_u64().unwrap();
        let t2 = evs[1]["t_ms"].as_u64().unwrap();
        assert_eq!(t1, 800);
        assert_eq!(t2, 2100);
        assert!(t1 > 0 && t2 >= t1);

        // 离开局复位后回到标题传 0 应保持为 0。
        clock.reset();
        assert_eq!(clock.resolve(0, t0 + Duration::from_secs(60)), 0);

        // 切换新远端会话应重新从新起点计时。
        let t1_start = t0 + Duration::from_secs(10);
        clock.sync(true, t1_start);
        assert_eq!(clock.resolve(0, t1_start + Duration::from_millis(250)), 250);
    }
}
