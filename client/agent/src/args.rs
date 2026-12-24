//! 命令行参数解析。

use crate::remote_args::{validate_args, ClockMode, NetTransport, RemoteArgs};
use mw_playtest::AgentProfile;
use std::path::PathBuf;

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
mod tests {
    use super::*;

    #[test]
    fn parse_all_flags() {
        let parsed = Args::parse([
            "--seed",
            "42",
            "--trial",
            "console",
            "--creative",
            "--flat",
            "--world",
            "/tmp/w",
            "--port",
            "9123",
            "--script",
            "a.jsonl",
            "--playtest-profile=dev",
            "--replay-out",
            "/tmp/replay.jsonl",
        ])
        .unwrap();
        assert_eq!(parsed.seed, Some(42));
        assert_eq!(parsed.trial.as_deref(), Some("console"));
        assert!(parsed.creative);
        assert!(parsed.flat);
        assert_eq!(parsed.world, Some(PathBuf::from("/tmp/w")));
        assert_eq!(parsed.port, 9123);
        assert_eq!(parsed.script, Some(PathBuf::from("a.jsonl")));
        assert_eq!(parsed.playtest_profile, AgentProfile::Dev);
        assert_eq!(parsed.replay_out, Some(PathBuf::from("/tmp/replay.jsonl")));
        assert_eq!(parsed.clock_mode, ClockMode::ThinkPause);
        assert_eq!(parsed.remote, None);
    }

    #[test]
    fn defaults_to_dev_and_accepts_both_forms() {
        let def = Args::parse(std::iter::empty::<&str>()).unwrap();
        assert_eq!(def.playtest_profile, AgentProfile::Dev);
        assert_eq!(def.replay_out, None);

        let eq_form =
            Args::parse(["--playtest-profile=authentic", "--replay-out=/tmp/r.jsonl"]).unwrap();
        assert_eq!(eq_form.playtest_profile, AgentProfile::Authentic);
        assert_eq!(eq_form.replay_out, Some(PathBuf::from("/tmp/r.jsonl")));

        let sp_form = Args::parse(["--playtest-profile", "authentic"]).unwrap();
        assert_eq!(sp_form.playtest_profile, AgentProfile::Authentic);
    }

    #[test]
    fn remote_forces_realtime_and_rejects_think_pause() {
        let ok = Args::parse([
            "--playtest-profile=authentic",
            "--connect=127.0.0.1:59290",
            "--user",
            "alice",
            "--password",
            "pw",
            "--register",
            "--invite",
            "code",
            "--mode=tcp",
            "--server-pin=abc",
        ])
        .unwrap();
        assert_eq!(ok.clock_mode, ClockMode::Realtime);
        let r = ok.remote.unwrap();
        assert_eq!(r.connect, "127.0.0.1:59290");
        assert_eq!(r.user.as_deref(), Some("alice"));
        assert_eq!(r.mode, NetTransport::Tcp);
        assert!(r.register);
        assert_eq!(r.invite.as_deref(), Some("code"));
        assert_eq!(r.server_pin.as_deref(), Some("abc"));

        for flag in ["--clock-mode=think_pause", "--clock-mode=think-pause"] {
            let err = Args::parse(["--connect=127.0.0.1:28080", "--user=a", flag]).unwrap_err();
            assert!(
                err.contains("realtime") && err.contains("think_pause"),
                "{err}"
            );
        }
        assert!(Args::parse(["--connect=127.0.0.1:28080"]).is_err());
        assert!(Args::parse(["--connect=127.0.0.1:28080", "--user=a", "--flat"]).is_err());
        assert!(Args::parse([
            "--connect=127.0.0.1:28080",
            "--ticket-file=/tmp/t",
            "--user=a"
        ])
        .is_err());
        assert!(Args::parse(["--connect=127.0.0.1:28080", "--ticket-file=/tmp/t"]).is_ok());
    }

    #[test]
    fn reject_bad_flags() {
        assert!(Args::parse(["--unknown"]).is_err());
        assert!(Args::parse(["--seed", "abc"]).is_err());
        assert!(Args::parse(["--port"]).is_err());
        assert!(Args::parse(["--playtest-profile=bogus"]).is_err());
        assert!(Args::parse(["--replay-out="]).is_err());
        assert!(Args::parse(["--mode=udp"]).is_err());
        assert!(Args::parse(["--clock-mode=turbo"]).is_err());
    }
}
