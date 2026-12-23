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

    /// 读取当前目标 `endpoint.json` 中的 `profile` 字段。
    pub fn active_endpoint_profile(&self) -> Option<String> {
        let dir = self.active_dir()?;
        client::discover_at(&dir).ok().and_then(|ep| ep.profile)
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

    /// 启动无头、桌面代理实例或独立服务端，校验参数并等待就绪。
    pub fn launch(&mut self, args: &Value) -> Result<Value, String> {
        let kind = args["target"]
            .as_str()
            .ok_or("缺少 target 参数（headless、desktop 或 server）")?;
        let opts = validate_launch_opts(kind, args)?;
        self.allow_think_pause = opts.allows_think_pause();
        if let Some(dir) = &opts.evidence_dir {
            self.evidence_dir = Some(dir.clone());
        }
        if let Some(edge) = opts.max_shot_edge {
            self.max_shot_edge = Some(edge);
        }
        self.counter += 1;
        if kind == "server" {
            let (srv, info) = server::launch_server_temp(self.counter, args)?;
            self.servers.push(srv);
            return Ok(info);
        }
        let timeout = Duration::from_secs(LAUNCH_WAIT_SECS);
        let (dir, child, ep) = spawn_and_wait(kind, self.counter, args, &opts, timeout)?;
        let pid = child.id();
        self.targets.push(ManagedTarget {
            dir: dir.clone(),
            kind: kind.to_string(),
            child,
        });
        self.current = Some(dir.clone());
        let tool_names: Vec<String> = self
            .dynamic_tools()
            .into_iter()
            .map(|t| t.mcp_name)
            .collect();
        Ok(json!({
            "ok": true,
            "target": kind,
            "dir": dir,
            "pid": pid,
            "addr": ep.addr,
            "kind": ep.kind,
            "control": ep.control,
            "profile": ep.profile,
            "clock": opts.clock.map(LaunchOpts::clock_str),
            "backend": opts.backend.map(|b| b.as_str()),
            "tools": tool_names,
        }))
    }

    /// 列出已启动和默认目录里发现的目标。
    pub fn list_targets(&mut self) -> Value {
        self.prune_exited();
        let active = self.active_dir();
        targets::format_target_list(&self.targets, &self.servers, active.as_deref())
    }

    /// 切换当前目标目录。
    pub fn select(&mut self, args: &Value) -> Result<Value, String> {
        let dir = PathBuf::from(args["dir"].as_str().ok_or("缺少 dir 参数")?);
        let ep = client::discover_at(&dir)?;
        self.current = Some(dir.clone());
        let tool_names: Vec<String> = self
            .dynamic_tools()
            .into_iter()
            .map(|t| t.mcp_name)
            .collect();
        Ok(json!({
            "ok": true,
            "dir": dir,
            "addr": ep.addr,
            "kind": ep.kind,
            "pid": ep.pid,
            "control": ep.control,
            "profile": ep.profile,
            "tools": tool_names,
        }))
    }

    /// 停止目标进程：先发 `agent.quit`，等待片刻后仍未退出再强制结束。
    pub fn stop(&mut self, args: &Value) -> Result<Value, String> {
        self.prune_exited();
        let spec = args.get("target").and_then(Value::as_str);
        if let Some(res) = server::try_stop(&mut self.servers, spec) {
            return res;
        }
        let dir = targets::resolve_stop_target(&self.targets, self.current.as_deref(), spec)?;
        let (quit_reply, killed) = targets::stop_managed_target(&mut self.targets, &dir);
        if self.current.as_deref() == Some(dir.as_path()) {
            self.current = None;
            self.clear_cache();
        }
        Ok(json!({"ok": true, "stopped": dir, "quit_reply": quit_reply, "killed": killed}))
    }

    /// 结束所有由本进程拉起的子进程，在 stdin 关闭或对象析构时调用。
    pub fn shutdown_all(&mut self) {
        targets::shutdown_targets(&mut self.targets, &mut self.servers);
        self.current = None;
        self.clear_cache();
    }

    fn clear_cache(&mut self) {
        self.cached_tools.clear();
        self.cached_for = None;
    }

    fn prune_exited(&mut self) {
        self.targets
            .retain_mut(|t| matches!(t.child.try_wait(), Ok(None)));
        server::prune_exited(&mut self.servers);
    }
}

impl Drop for Manager {
    fn drop(&mut self) {
        self.shutdown_all();
    }
}
