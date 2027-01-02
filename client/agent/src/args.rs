//! 命令行参数解析。

use crate::remote_args::{validate_args, ClockMode, NetTransport, RemoteArgs};
use mw_playtest::AgentProfile;
use std::path::PathBuf;

/// 代理启动时新建世界的玩法包选择。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum PackMode {
    /// 保持服务端默认玩法包集合。
    #[default]
    Default,
    /// 纯底座沙盒模式（`packs: Some(vec![])`，零可选玩法包）。
    Sandbox,
    /// 铁甲蒸汽海战可选玩法包（默认包集合加 `naval`）。
    Naval,
}

impl PackMode {
    /// 解析 `--packs` 参数取值。
    pub fn parse(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "default" => Some(Self::Default),
            "sandbox" => Some(Self::Sandbox),
            "naval" => Some(Self::Naval),
            _ => None,
        }
    }

    /// 规范化字符串标识。
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Default => "default",
            Self::Sandbox => "sandbox",
            Self::Naval => "naval",
        }
    }
}

/// `mw-agent` 启动参数。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Args {
    /// 新建世界的随机种子。
    pub seed: Option<i64>,
    /// 试玩场景标识（见 `mw_trials::TRIALS`）。
    pub trial: Option<String>,
    /// 是否以创造模式开局。
    pub creative: bool,
    /// 新建普通世界时使用超平坦预设。
    pub flat: bool,
    /// 新建世界的玩法包模式（默认 `default`，纯底座主线传 `sandbox`）。
    pub packs: PackMode,
    /// 存档目录；省略时在系统临时目录创建并在退出时清理。
    pub world: Option<PathBuf>,
    /// 探针监听端口；省略或为 0 时由系统分配。
    pub port: u16,
    /// JSONL 脚本文件路径；指定后不开探针，逐行执行并打印应答。
    pub script: Option<PathBuf>,
    /// 试玩运行模式（默认 `dev` 兼容既有代理工具；传 `authentic` 时关作弊并启用门禁）。
    pub playtest_profile: AgentProfile,
    /// 确定性 JSONL 旁路回放输出路径。
    pub replay_out: Option<PathBuf>,
    /// 时钟模式（单机默认 `think_pause`，联机模式强制 `realtime` 并禁止 `think_pause`）。
    pub clock_mode: ClockMode,
    /// 远端联机连接参数；指定 `--connect` 时启用联机客户端模式。
    pub remote: Option<RemoteArgs>,
}

impl Default for Args {
    fn default() -> Self {
        Self {
            seed: None,
            trial: None,
            creative: false,
            flat: false,
            packs: PackMode::Default,
            world: None,
            port: 0,
            script: None,
            // 默认保持 dev 以兼容既有 #2454 MCP 与脚本入口；仅显式 authentic 时收紧门禁。
            playtest_profile: AgentProfile::Dev,
            replay_out: None,
            clock_mode: ClockMode::ThinkPause,
            remote: None,
        }
    }
}

impl Args {
    /// 从命令行参数列表解析（不含程序名）。
    pub fn parse<I, S>(iter: I) -> Result<Self, String>
    where
        I: IntoIterator<Item = S>,
        S: AsRef<str>,
    {
        let mut args = Self::default();
        let mut explicit_clock = None;
        let mut it = iter.into_iter().map(|s| s.as_ref().to_owned());
        while let Some(flag) = it.next() {
            let (name, inline) = match flag.split_once('=') {
                Some((k, v)) if k.starts_with("--") => (k, Some(v.to_owned())),
                _ => (flag.as_str(), None),
            };
            let take = |it: &mut _, f: &str| match inline.clone() {
                Some(v) => Ok(v),
                None => next_val(it, f),
            };
            match name {
                "--seed" => {
                    let v = take(&mut it, "--seed")?;
                    args.seed = Some(
                        v.parse::<i64>()
                            .map_err(|_| format!("--seed 需要整数，收到：{v}"))?,
                    );
                }
                "--trial" => args.trial = Some(take(&mut it, "--trial")?),
                "--creative" => args.creative = true,
                "--flat" => args.flat = true,
                "--packs" => {
                    let v = take(&mut it, "--packs")?;
                    args.packs = PackMode::parse(&v).ok_or_else(|| {
                        format!("--packs 仅支持 default、sandbox 或 naval，收到：{v}")
                    })?;
                }
                "--world" => args.world = Some(PathBuf::from(take(&mut it, "--world")?)),
                "--port" => {
                    let v = take(&mut it, "--port")?;
                    args.port = v
                        .parse::<u16>()
                        .map_err(|_| format!("--port 需要 0..=65535 的整数，收到：{v}"))?;
                }
                "--script" => args.script = Some(PathBuf::from(take(&mut it, "--script")?)),
                "--playtest-profile" => {
                    let v = take(&mut it, "--playtest-profile")?;
                    args.playtest_profile = parse_profile(&v)?;
                }
                "--replay-out" => {
                    let v = take(&mut it, "--replay-out")?;
                    args.replay_out = Some(parse_replay_path(&v)?);
                }
                "--clock-mode" => {
                    let v = take(&mut it, "--clock-mode")?;
                    explicit_clock = Some(ClockMode::parse(&v).ok_or_else(|| {
                        format!("--clock-mode 仅支持 realtime 或 think_pause，收到：{v}")
                    })?);
                }
                "--connect" => {
                    let addr = take(&mut it, "--connect")?;
                    let remote = args
                        .remote
                        .get_or_insert_with(|| RemoteArgs::new(addr.clone()));
                    remote.connect = addr;
                }
                "--server-pin" => {
                    let pin = take(&mut it, "--server-pin")?;
                    args.remote
                        .get_or_insert_with(|| RemoteArgs::new(""))
                        .server_pin = Some(pin);
                }
                "--mode" => {
                    let v = take(&mut it, "--mode")?;
                    let mode = NetTransport::parse(&v)
                        .ok_or_else(|| format!("--mode 仅支持 auto、quic 或 tcp，收到：{v}"))?;
                    args.remote.get_or_insert_with(|| RemoteArgs::new("")).mode = mode;
                }
                "--user" => {
                    let user = take(&mut it, "--user")?;
                    args.remote.get_or_insert_with(|| RemoteArgs::new("")).user = Some(user);
                }
                "--password" => {
                    let pwd = take(&mut it, "--password")?;
                    args.remote
                        .get_or_insert_with(|| RemoteArgs::new(""))
                        .password = Some(pwd);
                }
                "--register" => {
                    args.remote
                        .get_or_insert_with(|| RemoteArgs::new(""))
                        .register = true;
                }
                "--invite" => {
                    let invite = take(&mut it, "--invite")?;
                    args.remote
                        .get_or_insert_with(|| RemoteArgs::new(""))
                        .invite = Some(invite);
                }
                "--ticket-file" => {
                    let path = PathBuf::from(take(&mut it, "--ticket-file")?);
                    args.remote
                        .get_or_insert_with(|| RemoteArgs::new(""))
                        .ticket_file = Some(path);
                }
                other => return Err(format!("未知启动参数：{other}")),
            }
        }
        validate_args(&mut args, explicit_clock)?;
        Ok(args)
    }
}

fn parse_profile(raw: &str) -> Result<AgentProfile, String> {
    AgentProfile::parse(raw)
        .ok_or_else(|| format!("--playtest-profile 仅支持 authentic 或 dev，收到：{raw}"))
}

fn parse_replay_path(raw: &str) -> Result<PathBuf, String> {
    if raw.trim().is_empty() {
        return Err("--replay-out 路径不能为空".to_owned());
    }
    Ok(PathBuf::from(raw))
}

fn next_val(it: &mut impl Iterator<Item = String>, flag: &str) -> Result<String, String> {
    it.next().ok_or_else(|| format!("参数 {flag} 缺少取值"))
}

#[cfg(test)]
mod tests;
