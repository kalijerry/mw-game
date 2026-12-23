//! 命令行参数与 `mw_launch` 试玩参数解析校验。
//!
//! 将角色、后端、时钟模式、证据目录与截图边长上限的校验集中于纯函数，
//! 便于在 `mw-mcp` 启动与 `mw_launch` 调用处复用及独立单元测试。

use mw_playtest::{AgentProfile, ClockMode, McpRole};
use serde_json::Value;
use std::path::PathBuf;

/// 默认截图长边上限（像素），与试玩运行器契约一致。
pub const DEFAULT_MAX_SHOT_EDGE: u32 = 1280;
/// 允许配置的最小截图长边（像素）。
pub const MIN_MAX_SHOT_EDGE: u32 = 64;
/// 允许配置的最大截图长边（像素）。
pub const MAX_MAX_SHOT_EDGE: u32 = 8192;

/// `mw-mcp` 进程启动参数。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct McpCliOpts {
    /// 暴露给 AI 的 MCP 角色（默认 `dev` 以兼容 `#2454` 既有流程）。
    pub role: McpRole,
    /// 可选探针端口提示（来自运行器参数，实际连接仍以 `endpoint.json` 为准）。
    pub probe_port: Option<u16>,
    /// 可选截图长边上限（像素）。
    pub max_shot_edge: Option<u32>,
}

impl Default for McpCliOpts {
    fn default() -> Self {
        Self {
            role: McpRole::Dev,
            probe_port: None,
            max_shot_edge: None,
        }
    }
}

/// 从命令行参数（不含程序名）解析 [`McpCliOpts`]。
pub fn parse_cli_args<I, S>(iter: I) -> Result<McpCliOpts, String>
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    let mut opts = McpCliOpts::default();
    let mut it = iter.into_iter().map(|s| s.as_ref().to_owned());
    while let Some(flag) = it.next() {
        if let Some(raw) = flag.strip_prefix("--mcp-role=") {
            opts.role = parse_role(raw)?;
        } else if flag == "--mcp-role" {
            let raw = next_val(&mut it, "--mcp-role")?;
            opts.role = parse_role(&raw)?;
        } else if let Some(raw) = flag.strip_prefix("--probe-port=") {
            opts.probe_port = Some(parse_port(raw)?);
        } else if flag == "--probe-port" {
            let raw = next_val(&mut it, "--probe-port")?;
            opts.probe_port = Some(parse_port(&raw)?);
        } else if let Some(raw) = flag.strip_prefix("--max-shot-edge=") {
            opts.max_shot_edge = Some(parse_shot_edge_str(raw)?);
        } else if flag == "--max-shot-edge" {
            let raw = next_val(&mut it, "--max-shot-edge")?;
            opts.max_shot_edge = Some(parse_shot_edge_str(&raw)?);
        } else {
            return Err(format!("未知启动参数：{flag}"));
        }
    }
    Ok(opts)
}

/// 桌面端渲染后端选项。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RenderBackend {
    /// 默认跨平台 `wgpu` 后端。
    Wgpu,
    /// macOS 原生 Metal 后端。
    Metal,
}

impl RenderBackend {
    /// 返回稳定的命令行后端名。
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Wgpu => "wgpu",
            Self::Metal => "metal",
        }
    }

    /// 解析 `wgpu` 或 `metal`。
    pub fn parse(raw: &str) -> Result<Self, String> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "wgpu" => Ok(Self::Wgpu),
            "metal" => Ok(Self::Metal),
            other => Err(format!(
                "无效的 backend 参数：{other:?}（仅支持 wgpu 或 metal）"
            )),
        }
    }
}

/// `mw_launch` 试玩扩展参数（校验后传递给子进程构建与会话状态）。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LaunchOpts {
    /// 目标代理运行模式（`authentic` 或 `dev`）。
    pub profile: Option<AgentProfile>,
    /// 目标渲染后端（`wgpu` 或 `metal`）。
    pub backend: Option<RenderBackend>,
    /// 目标时钟模式（`realtime` 或 `think-pause`）。
    pub clock: Option<ClockMode>,
    /// 是否为联机模式。
    pub multiplayer: bool,
    /// 是否为性能敏感模式。
    pub perf_sensitive: bool,
    /// 可选证据输出目录。
    pub evidence_dir: Option<PathBuf>,
    /// 可选截图长边上限（像素）。
    pub max_shot_edge: Option<u32>,
}

impl LaunchOpts {
    /// 是否允许在该会话中使用 `agent.think_pause`。
    pub const fn allows_think_pause(&self) -> bool {
        !self.multiplayer
            && !self.perf_sensitive
            && !matches!(self.clock, Some(ClockMode::Realtime))
    }

    /// 将 `ClockMode` 格式化为 CLI/环境变量约定值。
    pub const fn clock_str(mode: ClockMode) -> &'static str {
        match mode {
            ClockMode::Realtime => "realtime",
            ClockMode::ThinkPause => "think-pause",
        }
    }
}

/// 解析时钟模式字符串，兼容 `think-pause` 与 `think_pause`。
pub fn parse_clock_mode(raw: &str) -> Result<ClockMode, String> {
    match raw.trim().to_ascii_lowercase().replace('_', "-").as_str() {
        "realtime" => Ok(ClockMode::Realtime),
        "think-pause" => Ok(ClockMode::ThinkPause),
        other => Err(format!(
            "无效的 clock 参数：{other:?}（仅支持 realtime 或 think-pause）"
        )),
    }
}

/// 校验并提取 `mw_launch` 的扩展参数；联机、性能敏感或独立服务端强制拒绝 `think-pause`。
pub fn validate_launch_opts(kind: &str, args: &Value) -> Result<LaunchOpts, String> {
    let mut opts = LaunchOpts::default();
    if let Some(raw) = args.get("profile").and_then(Value::as_str) {
        opts.profile =
            Some(AgentProfile::parse(raw).ok_or_else(|| {
                format!("无效的 profile 参数：{raw:?}（仅支持 authentic 或 dev）")
            })?);
    } else if args.get("profile").is_some_and(|v| !v.is_null()) {
        return Err("profile 参数必须是字符串（authentic 或 dev）".into());
    }

    if let Some(raw) = args.get("backend").and_then(Value::as_str) {
        opts.backend = Some(RenderBackend::parse(raw)?);
    } else if args.get("backend").is_some_and(|v| !v.is_null()) {
        return Err("backend 参数必须是字符串（wgpu 或 metal）".into());
    } else if args.get("metal").and_then(Value::as_bool) == Some(true) {
        opts.backend = Some(RenderBackend::Metal);
    }

    opts.multiplayer = is_multiplayer_args(kind, args);
    opts.perf_sensitive = is_perf_args(args);

    if let Some(raw) = args
        .get("clock")
        .or_else(|| args.get("clock_mode"))
        .and_then(Value::as_str)
    {
        opts.clock = Some(parse_clock_mode(raw)?);
    } else if args.get("clock").is_some_and(|v| !v.is_null())
        || args.get("clock_mode").is_some_and(|v| !v.is_null())
    {
        return Err("clock 参数必须是字符串（realtime 或 think-pause）".into());
    }

    if opts.clock == Some(ClockMode::ThinkPause) {
        if kind == "server" {
            return Err("独立服务端模式禁止使用 clock=think-pause，请改用 realtime".into());
        }
        if opts.multiplayer {
            return Err("联机模式强制使用 clock=realtime，拒绝 think-pause".into());
        }
        if opts.perf_sensitive {
            return Err("性能敏感模式强制使用 clock=realtime，拒绝 think-pause".into());
        }
    }

    if let Some(raw) = args.get("evidence_dir").and_then(Value::as_str) {
        if raw.trim().is_empty() || raw.contains('\0') {
            return Err("evidence_dir 不能为空且不能包含空字节".into());
        }
        opts.evidence_dir = Some(PathBuf::from(raw));
    } else if args.get("evidence_dir").is_some_and(|v| !v.is_null()) {
        return Err("evidence_dir 参数必须是字符串".into());
    }

    if let Some(raw) = args.get("max_shot_edge") {
        if !raw.is_null() {
            let n = raw
                .as_u64()
                .ok_or_else(|| "max_shot_edge 参数必须是正整数".to_string())?;
            opts.max_shot_edge = Some(validate_shot_edge(n)?);
        }
    }

    Ok(opts)
}

fn is_multiplayer_args(kind: &str, args: &Value) -> bool {
    if kind == "server" || args.get("multiplayer").and_then(Value::as_bool) == Some(true) {
        return true;
    }
    if args
        .get("mode")
        .and_then(Value::as_str)
        .is_some_and(|m| m.eq_ignore_ascii_case("multiplayer") || m.eq_ignore_ascii_case("remote"))
    {
        return true;
    }
    args.get("remote")
        .and_then(Value::as_str)
        .is_some_and(|s| !s.trim().is_empty())
        || args
            .get("server")
            .and_then(Value::as_str)
            .is_some_and(|s| !s.trim().is_empty())
}

fn is_perf_args(args: &Value) -> bool {
    if args.get("perf_sensitive").and_then(Value::as_bool) == Some(true)
        || args.get("perf").and_then(Value::as_bool) == Some(true)
        || args.get("bench").and_then(Value::as_bool) == Some(true)
    {
        return true;
    }
    args.get("mode")
        .and_then(Value::as_str)
        .is_some_and(|m| m.eq_ignore_ascii_case("perf") || m.eq_ignore_ascii_case("performance"))
}

fn parse_role(raw: &str) -> Result<McpRole, String> {
    McpRole::parse(raw)
        .ok_or_else(|| format!("无效的 --mcp-role：{raw:?}（仅支持 player、oracle 或 dev）"))
}

fn parse_port(raw: &str) -> Result<u16, String> {
    let port = raw
        .parse::<u16>()
        .map_err(|_| format!("--probe-port 需要 1..=65535 的整数，收到：{raw}"))?;
    if port == 0 {
        return Err("--probe-port 不能为 0".into());
    }
    Ok(port)
}

fn parse_shot_edge_str(raw: &str) -> Result<u32, String> {
    let n = raw
        .parse::<u64>()
        .map_err(|_| format!("--max-shot-edge 需要正整数，收到：{raw}"))?;
    validate_shot_edge(n)
}

fn validate_shot_edge(n: u64) -> Result<u32, String> {
    if n < u64::from(MIN_MAX_SHOT_EDGE) || n > u64::from(MAX_MAX_SHOT_EDGE) {
        return Err(format!(
            "max_shot_edge 必须在 {MIN_MAX_SHOT_EDGE}..={MAX_MAX_SHOT_EDGE} 之间，收到：{n}"
        ));
    }
    Ok(n as u32)
}

fn next_val(it: &mut impl Iterator<Item = String>, flag: &str) -> Result<String, String> {
    it.next().ok_or_else(|| format!("参数 {flag} 缺少取值"))
}
