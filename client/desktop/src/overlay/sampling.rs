//! F3+S 开始和结束采样。结果和时间线录制放在同一个目录，调试器窗口的列表里直接能打开，
//! 也能用 `mw-symbolize` 在命令行看热点和汇编。

use mw_chat::Kind;
use mw_sampler::Sampler;
use mw_telemetry::crash::redact_user_paths;
use mw_ui::i18n::{tr, tr_args};
use std::path::PathBuf;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// 每秒次数。
const HZ: u32 = 200;
/// 忘了关时自动停下。
const LIMIT: Duration = Duration::from_secs(30);

/// 一次游玩里的采样开关。
#[derive(Default)]
pub struct Sampling(Option<Sampler>);

impl Sampling {
    /// 开始，或结束并存盘；返回要写进聊天栏的一行。
    pub fn toggle(&mut self) -> (Kind, String) {
        let Some(sampler) = self.0.take() else {
            let build = option_env!("MW_BUILD").unwrap_or_default();
            return match Sampler::start(HZ, LIMIT, build) {
                Ok(sampler) => {
                    self.0 = Some(sampler);
                    (Kind::System, tr("desk.sample.started"))
                }
                Err(e) => (Kind::Error, tr_args("desk.sample.failed", &[("error", &e)])),
            };
        };
        match sampler.stop().and_then(|profile| save(&profile.encode())) {
            Ok(path) => {
                let path = redact_user_paths(&path.display().to_string());
                (
                    Kind::System,
                    tr_args("desk.sample.saved", &[("path", &path)]),
                )
            }
            Err(e) => (Kind::Error, tr_args("desk.sample.failed", &[("error", &e)])),
        }
    }
}

fn save(text: &str) -> Result<PathBuf, String> {
    let dir = mw_telemetry::probe::trace_dir();
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    let path = dir.join(format!("sample-{stamp}.mwprof"));
    std::fs::write(&path, text).map_err(|e| e.to_string())?;
    Ok(path)
}
