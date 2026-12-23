//! 命令行参数解析。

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
    /// 直接跑旧单机，不经本地宿主。
    pub classic: bool,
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
}

impl Default for Args {
    fn default() -> Self {
        Self {
            seed: None,
            trial: None,
            creative: false,
            flat: false,
            classic: false,
            world: None,
            port: 0,
            script: None,
            // 默认保持 dev 以兼容既有 #2454 MCP 与脚本入口；仅显式 authentic 时收紧门禁。
            playtest_profile: AgentProfile::Dev,
            replay_out: None,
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
        let mut it = iter.into_iter().map(|s| s.as_ref().to_owned());
        while let Some(flag) = it.next() {
            if let Some(v) = flag.strip_prefix("--playtest-profile=") {
                args.playtest_profile = parse_profile(v)?;
                continue;
            }
            if let Some(v) = flag.strip_prefix("--replay-out=") {
                args.replay_out = Some(parse_replay_path(v)?);
                continue;
            }
            match flag.as_str() {
                "--seed" => {
                    let v = next_val(&mut it, "--seed")?;
                    args.seed = Some(
                        v.parse::<i64>()
                            .map_err(|_| format!("--seed 需要整数，收到：{v}"))?,
                    );
                }
                "--trial" => {
                    args.trial = Some(next_val(&mut it, "--trial")?);
                }
                "--creative" => {
                    args.creative = true;
                }
                "--flat" => {
                    args.flat = true;
                }
                "--classic" => {
                    args.classic = true;
                }
                "--world" => {
                    args.world = Some(PathBuf::from(next_val(&mut it, "--world")?));
                }
                "--port" => {
                    let v = next_val(&mut it, "--port")?;
                    args.port = v
                        .parse::<u16>()
                        .map_err(|_| format!("--port 需要 0..=65535 的整数，收到：{v}"))?;
                }
                "--script" => {
                    args.script = Some(PathBuf::from(next_val(&mut it, "--script")?));
                }
                "--playtest-profile" => {
                    let v = next_val(&mut it, "--playtest-profile")?;
                    args.playtest_profile = parse_profile(&v)?;
                }
                "--replay-out" => {
                    let v = next_val(&mut it, "--replay-out")?;
                    args.replay_out = Some(parse_replay_path(&v)?);
                }
                other => return Err(format!("未知启动参数：{other}")),
            }
        }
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
    fn reject_bad_flags() {
        assert!(Args::parse(["--unknown"]).is_err());
        assert!(Args::parse(["--seed", "abc"]).is_err());
        assert!(Args::parse(["--port"]).is_err());
        assert!(Args::parse(["--playtest-profile=bogus"]).is_err());
        assert!(Args::parse(["--replay-out="]).is_err());
    }
}
