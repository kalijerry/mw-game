//! 确定性 JSONL 回放录制环：记录输入、事件、单步耗时与关联异常序号。
//!
//! 序列化输出不包含墙钟时间戳，相同输入序列必然产出逐字节一致的 JSONL。
#![allow(dead_code)] // 回放环入口留待 #3647 组合接线

use mw_playtest::ReplayFrame;
use serde_json::{json, Value};
use std::collections::VecDeque;
use std::sync::{Mutex, OnceLock};

/// 默认回放环容量上限。
pub const DEFAULT_REPLAY_CAP: usize = 4096;

/// 回放环中的单条记录。
#[derive(Clone, Debug, PartialEq)]
pub struct ReplayEntry {
    /// 符合 `mw-playtest` 契约的回放帧数据。
    pub frame: ReplayFrame,
    /// 记录类别（如 `input`、`event`、`duration`）。
    pub kind: String,
    /// 单步或事件耗时（微秒，仅由调用方传入，不读取墙钟）。
    pub duration_us: u64,
}

impl ReplayEntry {
    /// 编码为单行 JSON；兼容直接反序列化为 [`ReplayFrame`]。
    pub fn to_json_value(&self) -> Value {
        let mut obj = serde_json::to_value(&self.frame).unwrap_or_else(|_| json!({}));
        if let Some(map) = obj.as_object_mut() {
            map.insert("kind".into(), Value::String(self.kind.clone()));
            map.insert("duration_us".into(), json!(self.duration_us));
        }
        obj
    }

    /// 从 JSON 对象解码一条回放记录。
    pub fn from_json_value(value: &Value) -> Result<Self, String> {
        let kind = value
            .get("kind")
            .and_then(Value::as_str)
            .unwrap_or("input")
            .into();
        let duration_us = value
            .get("duration_us")
            .and_then(Value::as_u64)
            .unwrap_or(0);
        let frame =
            serde_json::from_value(value.clone()).map_err(|e| format!("回放帧解码失败：{e}"))?;
        Ok(Self {
            frame,
            kind,
            duration_us,
        })
    }
}

/// 确定性有界 JSONL 回放录制环。
#[derive(Clone)]
pub struct ReplayRecorder {
    cap: usize,
    next_seq: u64,
    dropped: u64,
    entries: VecDeque<ReplayEntry>,
}

impl Default for ReplayRecorder {
    fn default() -> Self {
        Self::new(DEFAULT_REPLAY_CAP)
    }
}

impl ReplayRecorder {
    /// 创建指定容量上限的回放录制环。
    pub fn new(cap: usize) -> Self {
        Self {
            cap: cap.max(1),
            next_seq: 1,
            dropped: 0,
            entries: VecDeque::new(),
        }
    }

    /// 追加一条回放记录并返回分配的递增序号。
    pub fn push(&mut self, kind: &str, mut frame: ReplayFrame, duration_us: u64) -> u64 {
        frame.seq = self.next_seq;
        self.next_seq += 1;
        if self.entries.len() >= self.cap {
            self.entries.pop_front();
            self.dropped += 1;
        }
        let seq = frame.seq;
        self.entries.push_back(ReplayEntry {
            frame,
            kind: kind.into(),
            duration_us,
        });
        seq
    }

    /// 记录一条输入动作及单步耗时。
    pub fn record_input(
        &mut self,
        sim_tick: u64,
        frame_index: u64,
        elapsed_ms: u64,
        duration_us: u64,
        action: impl Into<String>,
        args: Option<Value>,
    ) -> u64 {
        self.push(
            "input",
            ReplayFrame {
                seq: 0,
                sim_tick,
                frame_index,
                elapsed_ms,
                action: action.into(),
                args,
                screenshot_ref: None,
                anomaly_seqs: Vec::new(),
            },
            duration_us,
        )
    }

    /// 将指定异常序号关联到最近匹配帧序号的记录上。
    pub fn attach_anomaly(&mut self, frame_index: u64, anomaly_seq: u64) -> bool {
        let Some(e) = self
            .entries
            .iter_mut()
            .rev()
            .find(|e| e.frame.frame_index == frame_index)
        else {
            return false;
        };
        if !e.frame.anomaly_seqs.contains(&anomaly_seq) {
            e.frame.anomaly_seqs.push(anomaly_seq);
        }
        true
    }

    /// 当前环内记录数。
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// 环是否为空。
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// 因容量封顶被淘汰的累计条数。
    pub fn dropped(&self) -> u64 {
        self.dropped
    }

    /// 返回 `seq >= since` 的最多 `limit` 条记录。
    pub fn since(&self, since: u64, limit: usize) -> Vec<ReplayEntry> {
        self.entries
            .iter()
            .filter(|e| e.frame.seq >= since)
            .take(limit)
            .cloned()
            .collect()
    }

    /// 按确定顺序遍历所有记录。
    pub fn entries(&self) -> &VecDeque<ReplayEntry> {
        &self.entries
    }

    /// 编码为确定性 JSONL 字符串（可选脱敏回调）。
    pub fn to_jsonl_with(&self, redact: impl Fn(&Value) -> Value) -> String {
        self.entries
            .iter()
            .filter_map(|e| serde_json::to_string(&redact(&e.to_json_value())).ok())
            .map(|s| format!("{s}\n"))
            .collect()
    }

    /// 编码为未脱敏 JSONL 字符串。
    pub fn to_jsonl(&self) -> String {
        self.to_jsonl_with(Clone::clone)
    }

    /// 从 JSONL 文本确定性解析回放记录序列。
    pub fn from_jsonl(text: &str) -> Result<Vec<ReplayEntry>, String> {
        text.lines()
            .enumerate()
            .filter(|(_, l)| !l.trim().is_empty())
            .map(|(i, l)| {
                let v: Value = serde_json::from_str(l.trim())
                    .map_err(|e| format!("第 {} 行 JSON 无效：{e}", i + 1))?;
                ReplayEntry::from_json_value(&v)
            })
            .collect()
    }
}

static GLOBAL_REPLAY: OnceLock<Mutex<ReplayRecorder>> = OnceLock::new();

fn global_recorder() -> &'static Mutex<ReplayRecorder> {
    GLOBAL_REPLAY.get_or_init(|| Mutex::new(ReplayRecorder::default()))
}

/// 向全局回放环记录一条输入动作。
pub fn record_global_input(
    sim_tick: u64,
    frame_index: u64,
    elapsed_ms: u64,
    duration_us: u64,
    action: impl Into<String>,
    args: Option<Value>,
) {
    if let Ok(mut r) = global_recorder().lock() {
        r.record_input(sim_tick, frame_index, elapsed_ms, duration_us, action, args);
    }
}

/// 读取全局回放环快照统计：`(条数, 累计丢弃条数)`。
pub fn global_stats() -> (usize, u64) {
    global_recorder()
        .lock()
        .map(|r| (r.len(), r.dropped()))
        .unwrap_or((0, 0))
}

/// 查询全局回放环增量条目。
pub fn global_since(since: u64, limit: usize) -> Vec<ReplayEntry> {
    global_recorder()
        .lock()
        .map(|r| r.since(since, limit))
        .unwrap_or_default()
}

/// 复制一份全局回放环快照，保留每条记录的 `kind` 与 `duration_us`。
pub fn clone_global() -> ReplayRecorder {
    global_recorder()
        .lock()
        .map(|r| r.clone())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn jsonl_recording_is_deterministic_roundtrips_and_caps_ring() {
        let fill = |r: &mut ReplayRecorder| {
            r.record_input(10, 1, 16, 1200, "move", Some(json!({"dir": "fwd"})));
            r.push(
                "event",
                ReplayFrame {
                    seq: 0,
                    sim_tick: 12,
                    frame_index: 2,
                    elapsed_ms: 32,
                    action: "ui.open".into(),
                    args: None,
                    screenshot_ref: None,
                    anomaly_seqs: vec![],
                },
                300,
            );
            assert!(r.attach_anomaly(2, 7));
        };
        let (mut a, mut b) = (ReplayRecorder::new(16), ReplayRecorder::new(16));
        fill(&mut a);
        fill(&mut b);
        let text = a.to_jsonl();
        assert_eq!(text, b.to_jsonl());
        let parsed = ReplayRecorder::from_jsonl(&text).unwrap();
        assert_eq!(
            (
                parsed.len(),
                parsed[0].duration_us,
                parsed[1].frame.anomaly_seqs.as_slice()
            ),
            (2, 1200, &[7][..])
        );
        for l in text.lines() {
            assert!(serde_json::from_str::<ReplayFrame>(l).unwrap().seq >= 1);
        }
        let mut cap = ReplayRecorder::new(2);
        for i in 1..=3u64 {
            cap.record_input(i, i, i * 10, i * 100, "step", None);
        }
        assert_eq!(
            (cap.len(), cap.dropped(), cap.entries()[0].frame.seq),
            (2, 1, 2)
        );
    }
}
