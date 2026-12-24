//! 子进程生命周期管理与当前目标跟踪。
//!
//! 为每个实例分配独立的临时探针目录、启动并等待 `endpoint.json` 就绪、优雅退出并在
//! `mw-mcp` 退出时清理自己拉起的子进程。当前目标与角色状态保存在进程内，不修改环境变量。

use crate::agent::{fetch_host_tools, AgentTool};
use crate::launch_opts::{validate_launch_opts, LaunchOpts};
use crate::policy;
use crate::process::spawn_and_wait;
use crate::server::{self, ManagedServer};
use crate::targets;
use mw_playtest::McpRole;
use mw_telemetry::client;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::process::Child;
use std::time::Duration;
mod launch_2;

const LAUNCH_WAIT_SECS: u64 = 90;

/// 由 `mw-mcp` 管理的子进程目标。
pub struct ManagedTarget {
    /// 独立探针发现目录。
    pub dir: PathBuf,
    /// 目标类型（`headless` 或 `desktop`）。
    pub kind: String,
    child: Child,
}

impl ManagedTarget {
    /// 返回受管子进程的 PID。
    pub(crate) fn pid(&self) -> u32 {
        self.child.id()
    }

    /// 返回受管子进程句柄的可变引用。
    pub(crate) fn child_mut(&mut self) -> &mut Child {
        &mut self.child
    }
}

/// 进程内目标与子进程管理器。
pub struct Manager {
    targets: Vec<ManagedTarget>,
    servers: Vec<ManagedServer>,
    current: Option<PathBuf>,
    counter: u64,
    cached_tools: Vec<AgentTool>,
    cached_for: Option<PathBuf>,
    role: McpRole,
    allow_think_pause: bool,
    evidence_dir: Option<PathBuf>,
    max_shot_edge: Option<u32>,
}

impl Default for Manager {
    fn default() -> Self {
        Self::with_role(McpRole::Dev)
    }
}

impl Manager {
    /// 创建默认（`dev` 角色）管理器，兼容 `#2454` 既有流程。
    pub fn new() -> Self {
        Self::default()
    }

    /// 创建绑定指定 [`McpRole`] 的管理器。
    pub fn with_role(role: McpRole) -> Self {
        Self {
            targets: Vec::new(),
            servers: Vec::new(),
            current: None,
            counter: 0,
            cached_tools: Vec::new(),
            cached_for: None,
            role,
            allow_think_pause: true,
            evidence_dir: None,
            max_shot_edge: None,
        }
    }

    /// 返回当前 MCP 角色。
    pub const fn role(&self) -> McpRole {
        self.role
    }

    /// 是否允许向 `player` 角色暴露 `agent.think_pause`。
    pub const fn allows_think_pause(&self) -> bool {
        self.allow_think_pause
    }

    /// 配置当前会话的截图长边上限（像素）。
    pub fn set_max_shot_edge(&mut self, edge: Option<u32>) {
        self.max_shot_edge = edge;
    }

    /// 返回当前配置的截图长边上限（像素）。
    pub const fn max_shot_edge(&self) -> Option<u32> {
        self.max_shot_edge
    }

    /// 返回当前配置的证据目录。
    pub fn evidence_dir(&self) -> Option<&Path> {
        self.evidence_dir.as_deref()
    }

    /// 返回当前显式选中的探针目录（未选中时为 `None`）。
    pub fn current_dir(&self) -> Option<&Path> {
        self.current.as_deref()
    }

    /// 返回工具调用应连接的探针目录：优先当前选中，否则看默认探针目录是否已有发现文件。
    pub fn active_dir(&self) -> Option<PathBuf> {
        if let Some(dir) = &self.current {
            return Some(dir.clone());
        }
        let default = mw_telemetry::probe::default_dir();
        default.join("endpoint.json").is_file().then_some(default)
    }

    /// 查询当前在线目标的动态工具，按角色与 `endpoint.json` 的 `profile` 白名单过滤。
    pub fn dynamic_tools(&mut self) -> Vec<AgentTool> {
        let Some(dir) = self.active_dir() else {
            self.clear_cache();
            return Vec::new();
        };
        let ep_profile = client::discover_at(&dir).ok().and_then(|ep| ep.profile);
        if policy::check_endpoint_profile(self.role, ep_profile.as_deref()).is_err() {
            self.clear_cache();
            return Vec::new();
        }
        let allowed =
            policy::dynamic_policy(self.role, ep_profile.as_deref(), self.allow_think_pause);
        match fetch_host_tools(&dir) {
            Ok(tools) => {
                let filtered: Vec<AgentTool> = tools
                    .into_iter()
                    .filter(|t| allowed.is_allowed(&t.host_name))
                    .collect();
                self.cached_tools = filtered.clone();
                self.cached_for = Some(dir);
                filtered
            }
            Err(_) => {
                self.clear_cache();
                Vec::new()
            }
        }
    }

    /// 在缓存里查找动态工具；若未命中则尝试刷新一次。
    pub fn lookup_agent_tool(&mut self, mcp_name: &str) -> Option<AgentTool> {
        let dir = self.active_dir()?;
        if self.cached_for.as_deref() != Some(dir.as_path()) {
            self.dynamic_tools();
        }
        if let Some(found) = self.cached_tools.iter().find(|t| t.mcp_name == mcp_name) {
            return Some(found.clone());
        }
        self.dynamic_tools();
        self.cached_tools
            .iter()
            .find(|t| t.mcp_name == mcp_name)
            .cloned()
    }
}
