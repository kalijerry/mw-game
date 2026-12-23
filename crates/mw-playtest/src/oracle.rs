//! 旁路预言机、异常事件、复现回放帧与证据包清单契约。

use crate::mission::ClockMode;
use crate::profile::AgentProfile;
use crate::report::Severity;
use mw_coord::Coord;
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// 旁路预言机可检出的异常类别。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AnomalyKind {
    /// 进程或玩法状态陷入软锁。
    SoftLock,
    /// 日志环出现错误级别条目。
    ErrorLog,
    /// 进程崩溃或出现恐慌报告。
    Crash,
    /// 渲染帧接近全黑。
    BlackScreen,
    /// 连续画面定格无变化。
    FrozenFrame,
    /// 画面亮度或内容异常闪烁。
    Flicker,
    /// 音频削波、异常截断或事件大量丢弃。
    AudioClipOrDrop,
    /// 音频异常静音。
    AudioMutedUnexpected,
    /// 帧耗时卡顿尖峰。
    FrameHitch,
    /// 实体或玩家越界。
    OutOfBounds,
    /// 客户端与模拟状态失步。
    Desync,
    /// 其他自定义异常。
    Custom,
}

/// 单条旁路预言机异常事件。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OracleEvent {
    /// 递增事件序号。
    pub seq: u64,
    /// 发生时的模拟拍号。
    pub sim_tick: u64,
    /// 发生时的渲染帧序号。
    pub frame_index: u64,
    /// 异常类别。
    pub kind: AnomalyKind,
    /// 严重程度。
    pub severity: Severity,
    /// 简短摘要。
    pub summary: String,
    /// 结构化附加详情（已脱敏）。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detail: Option<Value>,
    /// 可选关联世界坐标（固定 64 位 [`Coord`]）。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub location: Option<[Coord; 3]>,
}

/// 确定性 JSONL 回放中的单帧动作记录。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ReplayFrame {
    /// 递增步骤序号。
    pub seq: u64,
    /// 对应模拟拍号。
    pub sim_tick: u64,
    /// 对应渲染帧序号。
    pub frame_index: u64,
    /// 相对会话开始经过的毫秒数（非墙钟时间戳）。
    pub elapsed_ms: u64,
    /// 执行的动作或命令名。
    pub action: String,
    /// 可选动作参数（已脱敏）。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub args: Option<Value>,
    /// 可选关联截图相对路径。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub screenshot_ref: Option<String>,
    /// 与该帧关联的预言机事件序号列表。
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub anomaly_seqs: Vec<u64>,
}

/// 脱敏证据目录清单。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EvidenceManifest {
    /// 清单模式版本。
    pub schema_version: u32,
    /// 会话标识。
    pub session_id: String,
    /// 关联任务标识。
    pub mission_id: String,
    /// 试玩运行模式。
    pub profile: AgentProfile,
    /// 实际生效的时钟模式。
    pub clock_mode: ClockMode,
    /// 回放 JSONL 相对路径。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub replay_file: Option<String>,
    /// 关联截图相对路径列表。
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub screenshots: Vec<String>,
    /// 关联预言机事件文件相对路径列表。
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub oracle_events: Vec<String>,
    /// 关联日志快照相对路径列表。
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub logs: Vec<String>,
    /// 是否已完成路径、令牌与个人标识脱敏。
    #[serde(default)]
    pub sanitized: bool,
    /// 回放记录总帧数。
    #[serde(default)]
    pub total_frames: u64,
    /// 检出异常总数。
    #[serde(default)]
    pub total_anomalies: u64,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn oracle_event_and_manifest_roundtrip() {
        let ev = OracleEvent {
            seq: 1,
            sim_tick: 500,
            frame_index: 300,
            kind: AnomalyKind::FrozenFrame,
            severity: Severity::Major,
            summary: "连续 90 帧无像素变化".to_string(),
            detail: Some(serde_json::json!({"frozen_frames": 90})),
            location: Some([10_000_000_000, 64, -5]),
        };
        let decoded: OracleEvent =
            serde_json::from_str(&serde_json::to_string(&ev).unwrap()).unwrap();
        assert_eq!(decoded, ev);

        let manifest = EvidenceManifest {
            schema_version: 1,
            session_id: "sess-001".to_string(),
            mission_id: "boot-save-loop".to_string(),
            profile: AgentProfile::Authentic,
            clock_mode: ClockMode::ThinkPause,
            replay_file: Some("replay.jsonl".to_string()),
            screenshots: vec!["frames/0001.png".to_string()],
            oracle_events: vec!["oracle.jsonl".to_string()],
            logs: vec!["logs.txt".to_string()],
            sanitized: true,
            total_frames: 300,
            total_anomalies: 1,
        };
        let back: EvidenceManifest =
            serde_json::from_str(&serde_json::to_string(&manifest).unwrap()).unwrap();
        assert_eq!(back, manifest);
    }
}
