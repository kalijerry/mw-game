//! 远端联机与时钟模式参数定义及校验。

use crate::args::Args;
use mw_net::Mode;
use std::fmt;
use std::net::{SocketAddr, ToSocketAddrs};
use std::path::{Path, PathBuf};

/// `mw-network host` 默认端口。
pub const DEFAULT_REMOTE_PORT: u16 = 28080;

/// 无头代理时钟模式。
///
/// - [`ClockMode::ThinkPause`]：仅单机本地宿主可用，命令间隙世界时间暂停。
/// - [`ClockMode::Realtime`]：联机模式强制使用，世界随墙钟持续推进且禁止 `think_pause`。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum ClockMode {
    /// 单机思考暂停时钟。
    #[default]
    ThinkPause,
    /// 实时时钟（联机模式强制）。
    Realtime,
}

impl ClockMode {
    /// 解析时钟模式字符串（兼容 `think_pause` 与 `think-pause`）。
    pub fn parse(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "realtime" => Some(Self::Realtime),
            "think_pause" | "think-pause" => Some(Self::ThinkPause),
            _ => None,
        }
    }

    /// 规范化字符串标识。
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::ThinkPause => "think_pause",
            Self::Realtime => "realtime",
        }
    }
}

/// 联机传输模式选择。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum NetTransport {
    /// 自动竞速（默认）。
    #[default]
    Auto,
    /// 仅 QUIC。
    Quic,
    /// 仅 TCP。
    Tcp,
}

impl NetTransport {
    /// 解析传输模式字符串。
    pub fn parse(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "auto" => Some(Self::Auto),
            "quic" => Some(Self::Quic),
            "tcp" => Some(Self::Tcp),
            _ => None,
        }
    }

    /// 转换为 `mw_net::Mode`。
    pub const fn to_net_mode(self) -> Mode {
        match self {
            Self::Auto => Mode::Auto,
            Self::Quic => Mode::Quic,
            Self::Tcp => Mode::Tcp,
        }
    }
}

/// 连接远端或本地 `mw-network` 服务端的参数。
#[derive(Clone, PartialEq, Eq)]
pub struct RemoteArgs {
    /// 服务端地址（`HOST:PORT` 或仅主机名，省略端口时默认 `28080`）。
    pub connect: String,
    /// 可选的服务端公钥指纹（SPKI-SHA256）；省略时首次连接自动读取并固定。
    pub server_pin: Option<String>,
    /// 传输模式。
    pub mode: NetTransport,
    /// 账号用户名（与 `--ticket-file` 互斥）。
    pub user: Option<String>,
    /// 账号密码（仅内存持有，不落盘、不写入回放）。
    pub password: Option<String>,
    /// 首次连接时执行账号注册而非登录。
    pub register: bool,
    /// 注册时可选的邀请码。
    pub invite: Option<String>,
    /// 静态票据文件路径（32 字节原始二进制或 64 位十六进制文本）。
    pub ticket_file: Option<PathBuf>,
}

impl fmt::Debug for RemoteArgs {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("RemoteArgs")
            .field("connect", &self.connect)
            .field("server_pin", &self.server_pin)
            .field("mode", &self.mode)
            .field("user", &self.user)
            .field("password", &self.password.as_ref().map(|_| "[REDACTED]"))
            .field("register", &self.register)
            .field("invite", &self.invite.as_ref().map(|_| "[REDACTED]"))
            .field("ticket_file", &self.ticket_file)
            .finish()
    }
}

impl RemoteArgs {
    /// 创建仅含目标地址的默认远端连接参数。
    pub fn new(connect: impl Into<String>) -> Self {
        Self {
            connect: connect.into(),
            server_pin: None,
            mode: NetTransport::Auto,
            user: None,
            password: None,
            register: false,
            invite: None,
            ticket_file: None,
        }
    }
}

/// 校验远端参数与时钟模式约束；联机模式下强制使用 `realtime` 并拒绝 `think_pause`。
pub fn validate_args(args: &mut Args, explicit_clock: Option<ClockMode>) -> Result<(), String> {
    if let Some(remote) = &args.remote {
        if explicit_clock == Some(ClockMode::ThinkPause) {
            return Err("联机模式强制使用 realtime 时钟，禁止 think_pause".to_owned());
        }
        args.clock_mode = ClockMode::Realtime;
        if remote.connect.trim().is_empty() {
            return Err("--connect 地址不能为空".to_owned());
        }
        if remote
            .server_pin
            .as_deref()
            .is_some_and(|p| p.trim().is_empty())
        {
            return Err("--server-pin 不能为空".to_owned());
        }
        if args.creative {
            return Err("远端联机模式下禁止指定 --creative".to_owned());
        }
        if args.seed.is_some() || args.trial.is_some() || args.flat || args.world.is_some() {
            return Err(
                "远端联机模式使用服务端世界，禁止同时指定 --seed/--trial/--flat/--world".to_owned(),
            );
        }
        if let Some(path) = &remote.ticket_file {
            if path.as_os_str().is_empty() {
                return Err("--ticket-file 路径不能为空".to_owned());
            }
            if remote.user.is_some()
                || remote.password.is_some()
                || remote.register
                || remote.invite.is_some()
            {
                return Err(
                    "--ticket-file 与 --user/--password/--register/--invite 互斥".to_owned(),
                );
            }
        } else {
            let user = remote
                .user
                .as_deref()
                .map(str::trim)
                .filter(|u| !u.is_empty());
            if user.is_none() {
                return Err(
                    "远端联机模式需要提供 --user（账号）或 --ticket-file（票据）".to_owned(),
                );
            }
            if remote.invite.is_some() && !remote.register {
                return Err("--invite 仅在指定 --register 时生效".to_owned());
            }
        }
    } else if let Some(clock) = explicit_clock {
        args.clock_mode = clock;
    }
    Ok(())
}

/// 将地址字符串解析为套接字地址（省略端口时使用 [`DEFAULT_REMOTE_PORT`]）。
pub fn resolve_addr(text: &str) -> Result<SocketAddr, String> {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return Err("服务端地址不能为空".to_owned());
    }
    trimmed
        .parse::<SocketAddr>()
        .ok()
        .or_else(|| trimmed.to_socket_addrs().ok()?.next())
        .or_else(|| {
            (trimmed, DEFAULT_REMOTE_PORT)
                .to_socket_addrs()
                .ok()?
                .next()
        })
        .ok_or_else(|| format!("无法解析服务端地址：{trimmed}"))
}

/// 从文件读取 32 字节认证票据（支持 32 字节二进制或 64 位十六进制文本）。
pub fn read_ticket_file(path: &Path) -> Result<[u8; 32], String> {
    let bytes =
        std::fs::read(path).map_err(|e| format!("无法读取票据文件 {}：{e}", path.display()))?;
    if bytes.len() == 32 {
        let mut ticket = [0u8; 32];
        ticket.copy_from_slice(&bytes);
        return Ok(ticket);
    }
    let text = std::str::from_utf8(&bytes)
        .map_err(|_| {
            format!(
                "票据文件 {} 不是 32 字节二进制或 UTF-8 十六进制",
                path.display()
            )
        })?
        .trim();
    if text.len() != 64 {
        return Err(format!(
            "票据文件 {} 长度无效（需 32 字节原始数据或 64 位十六进制）",
            path.display()
        ));
    }
    let mut ticket = [0u8; 32];
    for (i, slot) in ticket.iter_mut().enumerate() {
        let pair = &text[i * 2..i * 2 + 2];
        *slot = u8::from_str_radix(pair, 16)
            .map_err(|_| format!("票据文件 {} 包含非法十六进制字符", path.display()))?;
    }
    Ok(ticket)
}
