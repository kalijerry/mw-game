//! 代理运行模式、MCP 角色与默认拒绝白名单策略。

use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::fmt;

/// 代理命令前缀（冻结，互不重叠）。
pub const CMD_PREFIX_AGENT: &str = "agent.";
/// 音频旁路命令前缀（冻结，互不重叠）。
pub const CMD_PREFIX_AUDIO: &str = "audio.";
/// 预言机旁路命令前缀（冻结，互不重叠）。
pub const CMD_PREFIX_ORACLE: &str = "oracle.";
/// 面向玩家代理的相对方位音效线索命令。
pub const CMD_AUDIO_CUES: &str = "audio.cues";
/// 仅面向预言机的音频异常检测命令。
pub const CMD_AUDIO_ANOMALIES: &str = "audio.anomalies";
/// 所有冻结的顶层扩展命令前缀。
pub const COMMAND_PREFIXES: [&str; 3] = [CMD_PREFIX_AGENT, CMD_PREFIX_AUDIO, CMD_PREFIX_ORACLE];

/// 代理运行模式。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum AgentProfile {
    /// 真实玩家模式：严禁作弊、全知查询与直接状态旁路。
    #[default]
    Authentic,
    /// 开发调试模式：允许额外调试与检查命令。
    Dev,
}

impl AgentProfile {
    /// 返回稳定的小写模式名。
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Authentic => "authentic",
            Self::Dev => "dev",
        }
    }

    /// 从字符串解析运行模式。
    pub fn parse(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "authentic" => Some(Self::Authentic),
            "dev" => Some(Self::Dev),
            _ => None,
        }
    }
}

impl fmt::Display for AgentProfile {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// MCP 暴露角色，决定默认可见的工具与命令范围。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum McpRole {
    /// 玩家角色：只能感知与操作玩家可达能力，看不见预言机与音频异常。
    #[default]
    Player,
    /// 预言机角色：只读观察旁路异常、证据与回放，不直接代替玩家游玩。
    Oracle,
    /// 开发角色：同时具备玩家与预言机能力及开发调试命令。
    Dev,
}

impl McpRole {
    /// 返回稳定的小写角色名。
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Player => "player",
            Self::Oracle => "oracle",
            Self::Dev => "dev",
        }
    }

    /// 从字符串解析角色。
    pub fn parse(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "player" => Some(Self::Player),
            "oracle" => Some(Self::Oracle),
            "dev" => Some(Self::Dev),
            _ => None,
        }
    }
}

impl fmt::Display for McpRole {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// 校验一组命令前缀非空、不含空白且两两互不重叠。
pub fn validate_non_overlapping_prefixes(prefixes: &[&str]) -> Result<(), String> {
    let mut seen: Vec<&str> = Vec::with_capacity(prefixes.len());
    for &prefix in prefixes {
        if prefix.is_empty() || prefix.chars().any(char::is_whitespace) {
            return Err(format!("命令前缀无效：{prefix:?}"));
        }
        for &existing in &seen {
            if existing.starts_with(prefix) || prefix.starts_with(existing) {
                return Err(format!("命令前缀重叠：{existing:?} 与 {prefix:?}"));
            }
        }
        seen.push(prefix);
    }
    Ok(())
}

/// 返回指定命令的默认归属角色。
///
/// 规则：`audio.cues` 归 `player`，`audio.anomalies` 与 `oracle.*` 归 `oracle`，
/// `agent.*` 归 `player`（具体子命令仍受 [`AgentProfile`] 与白名单约束），
/// 其余 `audio.*` 归 `dev`。
pub fn command_owner_role(cmd: &str) -> Option<McpRole> {
    if cmd == CMD_AUDIO_CUES {
        Some(McpRole::Player)
    } else if cmd == CMD_AUDIO_ANOMALIES || cmd.starts_with(CMD_PREFIX_ORACLE) {
        Some(McpRole::Oracle)
    } else if cmd.starts_with(CMD_PREFIX_AGENT) {
        Some(McpRole::Player)
    } else if cmd.starts_with(CMD_PREFIX_AUDIO) {
        Some(McpRole::Dev)
    } else {
        None
    }
}

/// 默认拒绝的命令白名单策略。
///
/// 判定优先级：空命令拒绝 -> 角色硬禁拒绝 -> 显式拒绝表 -> 白名单精确或前缀匹配 -> 默认拒绝。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ToolPolicy {
    /// 目标 MCP 角色。
    pub role: McpRole,
    /// 目标代理运行模式。
    pub profile: AgentProfile,
    /// 显式允许的完整命令名集合。
    #[serde(default)]
    pub allowed_commands: BTreeSet<String>,
    /// 显式允许的命令前缀集合。
    #[serde(default)]
    pub allowed_prefixes: BTreeSet<String>,
    /// 显式拒绝的完整命令名集合。
    #[serde(default)]
    pub denied_commands: BTreeSet<String>,
    /// 显式拒绝的命令前缀集合。
    #[serde(default)]
    pub denied_prefixes: BTreeSet<String>,
}

impl Default for ToolPolicy {
    fn default() -> Self {
        Self::deny_all(McpRole::Player, AgentProfile::Authentic)
    }
}

impl ToolPolicy {
    /// 构造默认拒绝一切命令的空白名单策略。
    pub fn deny_all(role: McpRole, profile: AgentProfile) -> Self {
        Self {
            role,
            profile,
            allowed_commands: BTreeSet::new(),
            allowed_prefixes: BTreeSet::new(),
            denied_commands: BTreeSet::new(),
            denied_prefixes: BTreeSet::new(),
        }
    }

    /// 构造指定角色与模式的基线白名单策略。
    ///
    /// - `Player` 仅预置 `audio.cues`，并硬禁 `oracle.*` 与 `audio.anomalies`；
    ///   具体的 `agent.*` 动作须由宿主或配置显式加入白名单。
    /// - `Oracle` 允许 `oracle.*` 与 `audio.anomalies`。
    /// - `Dev` 允许 `agent.*`、`audio.*` 与 `oracle.*`。
    pub fn for_role(role: McpRole, profile: AgentProfile) -> Self {
        let mut policy = Self::deny_all(role, profile);
        match role {
            McpRole::Player => {
                policy.allowed_commands.insert(CMD_AUDIO_CUES.to_string());
                policy
                    .denied_commands
                    .insert(CMD_AUDIO_ANOMALIES.to_string());
                policy.denied_prefixes.insert(CMD_PREFIX_ORACLE.to_string());
            }
            McpRole::Oracle => {
                policy
                    .allowed_commands
                    .insert(CMD_AUDIO_ANOMALIES.to_string());
                policy
                    .allowed_prefixes
                    .insert(CMD_PREFIX_ORACLE.to_string());
            }
            McpRole::Dev => {
                for prefix in COMMAND_PREFIXES {
                    policy.allowed_prefixes.insert(prefix.to_string());
                }
            }
        }
        policy
    }

    /// 向白名单追加一条完整命令；若被角色硬禁则会返回错误。
    pub fn allow_command(&mut self, cmd: impl Into<String>) -> Result<(), String> {
        let cmd = cmd.into();
        if cmd.is_empty() {
            return Err("命令名不能为空".to_string());
        }
        if self.is_role_forbidden(&cmd) {
            return Err(format!("角色 {} 禁止放行命令 {cmd:?}", self.role));
        }
        self.allowed_commands.insert(cmd);
        Ok(())
    }

    /// 向拒绝表追加一条完整命令。
    pub fn deny_command(&mut self, cmd: impl Into<String>) {
        self.denied_commands.insert(cmd.into());
    }

    /// 检查命令是否属于该角色的硬禁范围（无法被白名单覆盖）。
    pub fn is_role_forbidden(&self, cmd: &str) -> bool {
        matches!(self.role, McpRole::Player)
            && (cmd == CMD_AUDIO_ANOMALIES || cmd.starts_with(CMD_PREFIX_ORACLE))
    }

    /// 判断指定命令是否允许通过策略。
    pub fn is_allowed(&self, cmd: &str) -> bool {
        self.check_command(cmd).is_ok()
    }

    /// 校验命令并返回可读的拒绝原因。
    pub fn check_command(&self, cmd: &str) -> Result<(), String> {
        if cmd.is_empty() {
            return Err("命令名不能为空".to_string());
        }
        if self.is_role_forbidden(cmd) {
            return Err(format!("角色 {} 禁止调用 {cmd:?}", self.role));
        }
        if self.denied_commands.contains(cmd)
            || self.denied_prefixes.iter().any(|p| cmd.starts_with(p))
        {
            return Err(format!("命令 {cmd:?} 已被策略拒绝"));
        }
        if self.allowed_commands.contains(cmd)
            || self.allowed_prefixes.iter().any(|p| cmd.starts_with(p))
        {
            return Ok(());
        }
        Err(format!("命令 {cmd:?} 不在角色 {} 的白名单内", self.role))
    }
}
