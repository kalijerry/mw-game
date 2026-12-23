//! 真实玩家试玩系统的纯数据契约包。
//!
//! 仅依赖统一世界坐标 `mw-coord`、`serde` 与 `serde_json`，不包含任何图形、窗口、
//! 网络、线程或墙钟调用，供桌面端、无头代理、旁路预言机、MCP 服务与运行器共享同一套
//! 协议类型与策略规则。
#![forbid(unsafe_code)]
#![warn(missing_docs)]

pub mod actuation;
pub mod mission;
pub mod oracle;
pub mod perception;
pub mod profile;
pub mod report;

pub use actuation::{DragButton, DragOp, HoldInput, LookDelta, WidgetAction, WidgetActionKind};
pub use mission::{ClockMode, MissionSpec, PersonaSpec, TokenBudget};
pub use oracle::{AnomalyKind, EvidenceManifest, OracleEvent, ReplayFrame};
pub use perception::{
    AudioChannel, AudioCue, AudioDistanceBand, CrosshairTarget, EgocentricState, UiNode, UiRect,
    UiRole, UiSource,
};
pub use profile::{
    command_owner_role, validate_non_overlapping_prefixes, AgentProfile, McpRole, ToolPolicy,
    CMD_AUDIO_ANOMALIES, CMD_AUDIO_CUES, CMD_PREFIX_AGENT, CMD_PREFIX_AUDIO, CMD_PREFIX_ORACLE,
    COMMAND_PREFIXES,
};
pub use report::{dedup_fingerprint, FeedbackReport, Finding, FindingCategory, Severity};
