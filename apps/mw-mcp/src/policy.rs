//! MCP 角色隔离与默认拒绝白名单策略。
//!
//! 复刻并收紧 `mw-playtest` 的 [`McpRole`] 与 [`ToolPolicy`] 契约：
//! - `player`：静态仅放行 `mw_batch`；动态仅在目标 `endpoint.json` 含
//!   `"profile": "authentic"` 时放行玩家白名单（含 `audio.cues`），硬禁
//!   `oracle.*`、`audio.anomalies` 及全部作弊/全知/生命周期/遥测工具。
//! - `oracle`：仅放行只读遥测、`oracle.*`、`audio.anomalies`、`mw_evidence`、
//!   `mw_report_export`。
//! - `dev`：兼容 `#2454` 既有工具流。

use mw_playtest::{
    AgentProfile, McpRole, ToolPolicy, CMD_AUDIO_ANOMALIES, CMD_AUDIO_CUES, CMD_PREFIX_ORACLE,
};

/// `player` 角色允许的静态工具（仅允许 `mw_batch`，嵌套步骤递归核验）。
pub const PLAYER_STATIC_TOOLS: &[&str] = &["mw_batch"];

/// `player` 角色在目标 `endpoint.json` 为 `authentic` 时允许的宿主命令白名单。
pub const PLAYER_AGENT_COMMANDS: &[&str] = &[
    "agent.state",
    "agent.ego_state",
    "agent.inventory",
    "agent.look_delta",
    "agent.hold",
    "agent.wait",
    "agent.widget_act",
    "agent.drag",
    "agent.interact",
    "agent.window",
    "agent.events",
    "agent.key",
    "agent.mouse",
    "agent.text",
    "agent.screenshot",
    "agent.ui",
    "agent.frames",
    "agent.save",
    "agent.quit",
];

/// 单机思考暂停命令名（仅在未强制实时模式下对 `player` 开放）。
pub const CMD_THINK_PAUSE: &str = "agent.think_pause";

/// `oracle` 角色允许的静态工具（只读遥测与证据/报告导出）。
pub const ORACLE_STATIC_TOOLS: &[&str] = &[
    "mw_status",
    "mw_info",
    "mw_frame_stats",
    "mw_frames",
    "mw_spans",
    "mw_hitches",
    "mw_threads",
    "mw_counters",
    "mw_logs",
    "mw_hotspots",
    "mw_diagnose",
    "mw_report",
    "mw_read_report",
    "mw_evidence",
    "mw_report_export",
];

/// 构造指定角色在当前目标 `profile` 与思考暂停开关下的动态命令策略。
pub fn dynamic_policy(
    role: McpRole,
    endpoint_profile: Option<&str>,
    allow_think_pause: bool,
) -> ToolPolicy {
    match role {
        McpRole::Player => {
            if endpoint_profile != Some(AgentProfile::Authentic.as_str()) {
                return ToolPolicy::deny_all(McpRole::Player, AgentProfile::Dev);
            }
            let mut policy = ToolPolicy::for_role(McpRole::Player, AgentProfile::Authentic);
            for &cmd in PLAYER_AGENT_COMMANDS {
                let _ = policy.allow_command(cmd);
            }
            if allow_think_pause {
                let _ = policy.allow_command(CMD_THINK_PAUSE);
            }
            policy
        }
        McpRole::Oracle => ToolPolicy::for_role(McpRole::Oracle, AgentProfile::Authentic),
        McpRole::Dev => ToolPolicy::for_role(McpRole::Dev, AgentProfile::Dev),
    }
}

/// 判断静态工具名在给定角色下是否允许暴露与调用。
pub fn is_static_tool_allowed(role: McpRole, name: &str) -> bool {
    match role {
        McpRole::Player => PLAYER_STATIC_TOOLS.contains(&name),
        McpRole::Oracle => ORACLE_STATIC_TOOLS.contains(&name),
        McpRole::Dev => true,
    }
}

/// 判断目标 `endpoint.json` 的 `profile` 字段是否允许当前角色转发动态工具。
pub fn check_endpoint_profile(role: McpRole, endpoint_profile: Option<&str>) -> Result<(), String> {
    if role == McpRole::Player && endpoint_profile != Some(AgentProfile::Authentic.as_str()) {
        return Err(format!(
            "player 角色仅允许连接 profile=\"authentic\" 的目标，当前 endpoint profile={endpoint_profile:?}"
        ));
    }
    Ok(())
}

/// 校验指定宿主命令（如 `agent.state`、`audio.cues`、`oracle.events`）是否允许转发。
pub fn check_host_command(
    role: McpRole,
    endpoint_profile: Option<&str>,
    allow_think_pause: bool,
    host_cmd: &str,
) -> Result<(), String> {
    check_endpoint_profile(role, endpoint_profile)?;
    if role == McpRole::Player && host_cmd == CMD_THINK_PAUSE && !allow_think_pause {
        return Err("当前会话已禁用 think-pause（联机/性能/realtime 模式下不可用）".into());
    }
    dynamic_policy(role, endpoint_profile, allow_think_pause).check_command(host_cmd)
}

/// 校验某条 MCP 工具名是否属于硬禁静态工具集合（用于 `player` 报错信息更清晰）。
pub fn is_known_static_tool(name: &str) -> bool {
    matches!(
        name,
        "mw_status"
            | "mw_info"
            | "mw_frame_stats"
            | "mw_frames"
            | "mw_spans"
            | "mw_hitches"
            | "mw_threads"
            | "mw_counters"
            | "mw_logs"
            | "mw_hotspots"
            | "mw_diagnose"
            | "mw_report"
            | "mw_trace"
            | "mw_read_report"
            | "mw_evidence"
            | "mw_report_export"
            | "mw_launch"
            | "mw_batch"
            | "mw_targets"
            | "mw_select"
            | "mw_stop"
    )
}

/// 校验某条静态工具调用在当前角色下是否放行，拒绝时返回可读错误。
pub fn check_static_tool(role: McpRole, name: &str) -> Result<(), String> {
    if is_static_tool_allowed(role, name) {
        Ok(())
    } else {
        Err(format!("角色 {} 禁止调用工具 {name:?}", role.as_str()))
    }
}

/// 将已知的 `mw_audio_*` / `mw_oracle_*` / `mw_agent_*` 名称兜底还原为宿主命令名。
///
/// 还原结果仍必须通过 [`check_host_command`] 白名单核验后才能转发。
pub fn resolve_fallback_host_cmd(mcp_name: &str) -> Option<String> {
    match mcp_name {
        "mw_audio_cues" => Some(CMD_AUDIO_CUES.to_string()),
        "mw_audio_anomalies" => Some(CMD_AUDIO_ANOMALIES.to_string()),
        _ => {
            if let Some(rest) = mcp_name.strip_prefix("mw_oracle_") {
                return (!rest.is_empty()).then(|| format!("{CMD_PREFIX_ORACLE}{rest}"));
            }
            mcp_name
                .strip_prefix("mw_agent_")
                .filter(|rest| !rest.is_empty())
                .map(|rest| format!("agent.{rest}"))
        }
    }
}
