//! 无头代理运行模式与默认拒绝工具策略，复用 `mw-playtest` 契约。

use crate::session::{OpenOptions, Session};
pub use mw_playtest::{AgentProfile, McpRole, ToolPolicy};
use serde_json::Value;

impl Default for OpenOptions {
    fn default() -> Self {
        Self {
            seed: None,
            trial: None,
            creative: false,
            dir: None,
            flat: false,
            packs: crate::args::PackMode::Default,
            // 默认保持 dev 以兼容既有 #2454 MCP 与脚本入口；仅显式 authentic 时收紧门禁。
            profile: AgentProfile::Dev,
            replay_out: None,
            clock_mode: crate::remote_args::ClockMode::ThinkPause,
            remote: None,
        }
    }
}

impl Session {
    /// 当前会话的试玩运行模式。
    pub const fn profile(&self) -> AgentProfile {
        self.policy.profile
    }

    /// 返回本地宿主实际传入 `Headless::open` 的作弊开关。
    pub fn host_cheats(&self) -> bool {
        self.host.cheats()
    }
}

/// `authentic` 模式下硬性隐藏并拒绝的作弊、全知查询与直接状态旁路命令。
pub const AUTHENTIC_DENIED_COMMANDS: [&str; 9] = [
    "agent.command",
    "agent.set_blocks",
    "agent.spawn_actor",
    "agent.blocks",
    "agent.find",
    "agent.actors",
    "agent.drops",
    "agent.goto",
    "agent.action",
];

/// `authentic` 模式下允许调用的无头代理命令白名单。
///
/// 注：`agent.look` 仅允许提供 `yaw`/`pitch`，请求中若包含 `at` 字段仍会被拒绝。
pub const AUTHENTIC_ALLOWED_COMMANDS: [&str; 15] = [
    "agent.state",
    "agent.inventory",
    "agent.look",
    "agent.act",
    "agent.wait",
    "agent.interact",
    "agent.window",
    "agent.window_click",
    "agent.events",
    "agent.save",
    "agent.quit",
    "agent.world",
    "agent.trials",
    "agent.disconnect",
    "agent.reconnect",
];

/// 返回给定运行模式下本地权威宿主是否开启作弊开关。
///
/// - [`AgentProfile::Authentic`]：必须为 `false`，由服务端硬性拒绝作弊指令。
/// - [`AgentProfile::Dev`]：保持为 `true`，供开发调试与场景搭建使用。
pub const fn cheats_enabled(profile: AgentProfile) -> bool {
    matches!(profile, AgentProfile::Dev)
}

/// 构造无头代理在指定运行模式下的工具策略。
pub fn tool_policy(profile: AgentProfile) -> ToolPolicy {
    match profile {
        AgentProfile::Authentic => {
            let mut policy = ToolPolicy::for_role(McpRole::Player, AgentProfile::Authentic);
            for cmd in AUTHENTIC_DENIED_COMMANDS {
                policy.deny_command(cmd);
            }
            for cmd in AUTHENTIC_ALLOWED_COMMANDS {
                let _ = policy.allow_command(cmd);
            }
            policy
        }
        AgentProfile::Dev => ToolPolicy::for_role(McpRole::Dev, AgentProfile::Dev),
    }
}

/// 判断命令在给定策略下是否允许执行（不检查参数级限制）。
pub fn is_command_allowed(policy: &ToolPolicy, cmd: &str) -> bool {
    policy.is_allowed(cmd)
}

/// 校验整条请求 JSON 是否满足策略与参数级门禁。
///
/// 除 `ToolPolicy` 默认拒绝白名单外，`authentic` 模式额外拒绝 `agent.look` 的 `at`
/// 绝对世界坐标瞄准旁路。
pub fn check_request(policy: &ToolPolicy, req: &Value) -> Result<(), String> {
    let cmd = req
        .get("cmd")
        .and_then(Value::as_str)
        .ok_or_else(|| "请求缺少 cmd 字符串字段".to_owned())?;
    policy.check_command(cmd)?;
    if policy.profile == AgentProfile::Authentic && cmd == "agent.look" && req.get("at").is_some() {
        return Err(
            "authentic 模式下禁止使用 agent.look(at) 绝对坐标瞄准，请改用 yaw/pitch".to_owned(),
        );
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn cheats_follow_profile() {
        assert!(!cheats_enabled(AgentProfile::Authentic));
        assert!(cheats_enabled(AgentProfile::Dev));
    }

    #[test]
    fn authentic_policy_denies_all_bypass_and_omniscient_commands() {
        let policy = tool_policy(AgentProfile::Authentic);
        for cmd in AUTHENTIC_DENIED_COMMANDS {
            assert!(!policy.is_allowed(cmd), "authentic 不应放行 {cmd}");
            assert!(
                check_request(&policy, &json!({"cmd": cmd})).is_err(),
                "authentic 应拒绝请求 {cmd}"
            );
        }
        assert!(check_request(&policy, &json!({"cmd": "oracle.events"})).is_err());
        assert!(check_request(&policy, &json!({"cmd": "audio.anomalies"})).is_err());
        assert!(check_request(&policy, &json!({"cmd": "agent.unknown"})).is_err());
    }

    #[test]
    fn authentic_policy_allows_safe_commands_and_blocks_look_at() {
        let policy = tool_policy(AgentProfile::Authentic);
        for cmd in AUTHENTIC_ALLOWED_COMMANDS {
            assert!(policy.is_allowed(cmd), "authentic 应允许 {cmd}");
        }
        assert!(check_request(
            &policy,
            &json!({"cmd": "agent.look", "yaw": 0.2, "pitch": -0.1})
        )
        .is_ok());
        assert!(check_request(
            &policy,
            &json!({"cmd": "agent.look", "at": [1.0, 2.0, 3.0]})
        )
        .is_err());
        assert!(check_request(&policy, &json!({"cmd": "agent.look", "at": null})).is_err());
    }

    #[test]
    fn dev_policy_allows_debug_commands_and_look_at() {
        let policy = tool_policy(AgentProfile::Dev);
        for cmd in AUTHENTIC_DENIED_COMMANDS {
            assert!(policy.is_allowed(cmd), "dev 应允许 {cmd}");
        }
        assert!(check_request(
            &policy,
            &json!({"cmd": "agent.look", "at": [1.0, 2.0, 3.0]})
        )
        .is_ok());
    }
}
