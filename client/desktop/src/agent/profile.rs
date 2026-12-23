//! 代理运行模式解析、服务端硬门禁与 `authentic` 事件脱敏。
//!
//! - `--playtest` 默认锁定 [`AgentProfile::Authentic`]，严禁作弊、全知查询与直接状态旁路。
//! - 纯 `--agent` 或 `MW_AGENT=1` 保持 [`AgentProfile::Dev`]，兼容 `#2454` 既有工具流。
//! - 无效 `--playtest-profile` 值按最小权限回退到 `authentic` 并记录告警。

#[cfg(test)]
mod tests;

pub use mw_playtest::AgentProfile;
use mw_playtest::{McpRole, ToolPolicy};
use serde_json::{json, Value};
use std::ffi::OsString;
use std::sync::atomic::{AtomicU8, Ordering};

/// `authentic` 模式下硬性禁用且从 `tools()` 隐藏的工具名清单。
pub const AUTHENTIC_FORBIDDEN: &[&str] = &[
    "agent.command",
    "agent.set_blocks",
    "agent.spawn_actor",
    "agent.blocks",
    "agent.find",
    "agent.actors",
    "agent.drops",
    "agent.goto",
    "agent.action",
    "agent.interact",
    "agent.look",
];

const CHEAT_SLASH_PREFIXES: &[&str] = &[
    "/give",
    "/tp",
    "/teleport",
    "/gamemode",
    "/setblock",
    "/fill",
    "/summon",
    "/time set",
    "/weather",
    "/kill",
    "/effect",
    "/clear",
    "/enchant",
    "/xp",
];

const PROFILE_AUTHENTIC: u8 = 0;
const PROFILE_DEV: u8 = 1;
static ACTIVE_PROFILE: AtomicU8 = AtomicU8::new(PROFILE_AUTHENTIC);

/// 命令行与环境变量解析后的代理启动配置。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LaunchMode {
    /// 是否启用代理控制模式。
    pub enabled: bool,
    /// 解析得到的运行模式。
    pub profile: AgentProfile,
    /// 无效的 `--playtest-profile` 原始值（若存在）。
    pub invalid_profile: Option<String>,
}

/// 纯函数解析 `--agent`、`--playtest` 与 `--playtest-profile=authentic|dev`。
pub fn resolve_launch_mode(args: &[OsString], mw_agent_env: bool) -> LaunchMode {
    let (mut has_agent, mut has_playtest) = (mw_agent_env, false);
    let (mut explicit, mut invalid): (Option<AgentProfile>, Option<String>) = (None, None);
    let mut i = 0;
    while i < args.len() {
        let arg = args[i].to_string_lossy();
        if arg == "--agent" {
            has_agent = true;
        } else if arg == "--playtest" {
            has_playtest = true;
        } else if let Some(raw) = arg.strip_prefix("--playtest-profile=") {
            has_playtest = true;
            match AgentProfile::parse(raw) {
                Some(p) => explicit = Some(p),
                None => invalid = Some(raw.to_owned()),
            }
        } else if arg == "--playtest-profile" {
            has_playtest = true;
            let raw = args.get(i + 1).map(|v| {
                i += 1;
                v.to_string_lossy().into_owned()
            });
            match raw.as_deref().and_then(AgentProfile::parse) {
                Some(p) => explicit = Some(p),
                None => invalid = Some(raw.unwrap_or_default()),
            }
        }
        i += 1;
    }
    if !has_agent && !has_playtest {
        return LaunchMode {
            enabled: false,
            profile: AgentProfile::Authentic,
            invalid_profile: invalid,
        };
    }
    let profile = if invalid.is_some() {
        AgentProfile::Authentic
    } else if let Some(p) = explicit {
        p
    } else if has_playtest {
        AgentProfile::Authentic
    } else {
        AgentProfile::Dev
    };
    LaunchMode {
        enabled: true,
        profile,
        invalid_profile: invalid,
    }
}

/// 设置当前进程生效的代理运行模式。
pub fn set_active_profile(profile: AgentProfile) {
    let val = match profile {
        AgentProfile::Authentic => PROFILE_AUTHENTIC,
        AgentProfile::Dev => PROFILE_DEV,
    };
    ACTIVE_PROFILE.store(val, Ordering::Release);
}

/// 读取当前进程生效的代理运行模式（未配置时按最小权限默认 `Authentic`）。
pub fn active_profile() -> AgentProfile {
    match ACTIVE_PROFILE.load(Ordering::Acquire) {
        PROFILE_DEV => AgentProfile::Dev,
        _ => AgentProfile::Authentic,
    }
}

/// 当前是否处于 `authentic` 真实玩家硬门禁模式。
pub fn is_authentic() -> bool {
    active_profile() == AgentProfile::Authentic
}

/// 构造指定运行模式对应的工具策略。
pub fn tool_policy(profile: AgentProfile) -> ToolPolicy {
    match profile {
        AgentProfile::Dev => ToolPolicy::for_role(McpRole::Dev, AgentProfile::Dev),
        AgentProfile::Authentic => {
            let mut policy = ToolPolicy::for_role(McpRole::Player, AgentProfile::Authentic);
            policy.allowed_prefixes.insert("agent.".to_string());
            for cmd in AUTHENTIC_FORBIDDEN {
                policy.deny_command(*cmd);
            }
            policy
        }
    }
}

/// 判断工具名在给定运行模式下是否允许出现在 `tools()` 清单中。
pub fn is_tool_visible(profile: AgentProfile, name: &str) -> bool {
    tool_policy(profile).is_allowed(name)
}

/// 在服务端入口校验单条请求是否允许在指定运行模式下执行。
pub fn check_request(profile: AgentProfile, req: &Value) -> Result<(), String> {
    if profile == AgentProfile::Dev {
        return Ok(());
    }
    let cmd = req
        .get("cmd")
        .and_then(Value::as_str)
        .ok_or_else(|| "缺少 cmd 字段".to_string())?;
    if cmd == "agent.look" {
        return Err(if req.get("at").is_some() {
            "authentic 模式禁止瞬时瞄准世界坐标 agent.look(at)，请使用 agent.look_delta".into()
        } else {
            "authentic 模式禁止直接设置朝向 agent.look，请使用限速原语 agent.look_delta".into()
        });
    }
    tool_policy(profile)
        .check_command(cmd)
        .map_err(|_| format!("authentic 模式禁止调用 {cmd}"))
}

/// 在 `authentic` 模式下过滤与脱敏事件列表。
pub fn sanitize_events(
    events: Vec<Value>,
    profile: AgentProfile,
    coords_visible: bool,
) -> Vec<Value> {
    if profile == AgentProfile::Dev {
        return events;
    }
    events
        .into_iter()
        .filter_map(|ev| {
            let kind = ev.get("kind").and_then(Value::as_str).unwrap_or("");
            let text = ev.get("text").and_then(Value::as_str).unwrap_or("");
            let cleaned = sanitize_event_text(kind, text, coords_visible)?;
            Some(json!({
                "seq": ev.get("seq").cloned().unwrap_or(Value::Null),
                "t_ms": ev.get("t_ms").cloned().unwrap_or(Value::Null),
                "kind": kind,
                "text": cleaned,
            }))
        })
        .collect()
}

/// 对单条事件文本执行脱敏；返回 `None` 表示整条事件应被剔除。
pub fn sanitize_event_text(kind: &str, text: &str, coords_visible: bool) -> Option<String> {
    if kind == "action" {
        return None;
    }
    let lower = text.trim().to_ascii_lowercase();
    if matches!(kind, "chat" | "notice" | "system")
        && CHEAT_SLASH_PREFIXES
            .iter()
            .any(|p| lower.starts_with(p) || lower.contains(&format!(" {p}")))
    {
        return None;
    }
    let without_ids = strip_internal_ids(text);
    let cleaned = if coords_visible {
        without_ids
    } else {
        strip_coords(&without_ids)
    };
    let trimmed = cleaned.trim();
    (!trimmed.is_empty()).then(|| trimmed.to_string())
}

fn strip_internal_ids(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    let keys = ["entity_id=", "actor_id=", "drop_id=", "id="];
    while !rest.is_empty() {
        let found = keys
            .iter()
            .filter_map(|k| find_with_word_boundary(rest, k).map(|i| (i, *k)))
            .min_by_key(|(i, _)| *i);
        let Some((idx, key)) = found else {
            out.push_str(rest);
            break;
        };
        out.push_str(&rest[..idx]);
        let after = &rest[idx + key.len()..];
        let skip = after
            .bytes()
            .take_while(|b| b.is_ascii_alphanumeric() || *b == b'-' || *b == b'_')
            .count();
        rest = after[skip..].trim_start();
    }
    out
}

fn find_with_word_boundary(text: &str, needle: &str) -> Option<usize> {
    let mut start = 0;
    while let Some(rel) = text[start..].find(needle) {
        let idx = start + rel;
        let boundary = text[..idx]
            .chars()
            .next_back()
            .is_none_or(|c| !c.is_ascii_alphanumeric() && c != '_');
        if boundary {
            return Some(idx);
        }
        start = idx + needle.len();
    }
    None
}

fn strip_coords(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find("@[") {
        out.push_str(&rest[..at]);
        let after = &rest[at + 2..];
        let Some(end) = after.find(']') else {
            return out;
        };
        rest = after[end + 1..].trim_start();
    }
    out.push_str(rest);
    out
}
