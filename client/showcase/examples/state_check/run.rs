//! 载入一份存档副本，用给定线程数在本地服务上逐拍推进，在约定的时刻取各系统的状态。

use mw_network::authority::{AuthorityConfig, AuthorityGrants, AuthorityService};
use mw_runtime::ThreadMode;
use mw_trace_model::states::Track;
use mw_world::ChunkPos;
use std::fs;
use std::path::{Path, PathBuf};

/// 出生区常驻半径的上限（区块）：再大就超过世界强制加载预算。
const MAX_RADIUS: i32 = 4;
/// 服务端一拍的毫秒数。
const BEAT_MS: u64 = 50;

/// 工业线程数。服务端按固定步长走，能变的只有线程。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pace {
    pub threads: usize,
}

/// 从开跑算起，取状态的时刻：`from` 到 `to`，每隔 `every` 毫秒，两端都取。
#[derive(Clone, Copy)]
pub struct Window {
    pub from: u64,
    pub to: u64,
    pub every: u64,
}

#[derive(Debug)]
pub struct Options {
    pub world: PathBuf,
    pub seconds: u64,
    pub radius: i32,
    pub a: Pace,
    pub b: Pace,
    /// 结果另存到这里，给调试器窗口看。
    pub out: Option<PathBuf>,
}

impl Options {
    pub fn parse(mut args: impl Iterator<Item = String>) -> Result<Self, String> {
        let mut o = Self {
            world: PathBuf::new(),
            seconds: 60,
            radius: 4,
            a: Pace { threads: 1 },
            b: Pace { threads: 4 },
            out: None,
        };
        while let Some(flag) = args.next() {
            let value = args.next().ok_or_else(|| format!("{flag} 缺少参数"))?;
            let bad = || format!("{flag} 的值不对：{value}");
            match flag.as_str() {
                "--world" => o.world = value.into(),
                "--seconds" => o.seconds = value.parse().map_err(|_| bad())?,
                "--radius" => o.radius = value.parse().map_err(|_| bad())?,
                "--out" => o.out = Some(value.into()),
                "--a" => o.a = pace(&value).ok_or_else(bad)?,
                "--b" => o.b = pace(&value).ok_or_else(bad)?,
                _ => return Err(format!("未知选项 {flag}")),
            }
        }
        if !o.world.join("world.txt").is_file() {
            return Err("--world 需要指定存档目录（里面有 world.txt）".into());
        }
        if !(1..=86_400).contains(&o.seconds) || !(1..=MAX_RADIUS).contains(&o.radius) {
            return Err("--seconds 为 1 到 86400，--radius 为 1 到 4".into());
        }
        Ok(o)
    }
}

fn pace(text: &str) -> Option<Pace> {
    let threads = text.parse().ok()?;
    (1..=256).contains(&threads).then_some(Pace { threads })
}

/// 用完即删的存档副本。
struct Copy(PathBuf);

impl Copy {
    fn new(src: &Path) -> Result<Self, String> {
        let name = format!("mw-state-check-{}", std::process::id());
        let copy = Self(std::env::temp_dir().join(name));
        fs::create_dir(&copy.0).map_err(|e| format!("建不了临时目录：{e}"))?;
        copy_tree(src, &copy.0).map_err(|e| format!("复制存档失败：{e}"))?;
        Ok(copy)
    }
}

impl Drop for Copy {
    fn drop(&mut self) {
        if let Err(e) = fs::remove_dir_all(&self.0) {
            eprintln!("临时存档 {} 没有删掉：{e}", self.0.display());
        }
    }
}

fn copy_tree(from: &Path, to: &Path) -> std::io::Result<()> {
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        let target = to.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            fs::create_dir(&target)?;
            copy_tree(&entry.path(), &target)?;
        } else {
            fs::copy(entry.path(), &target)?;
        }
    }
    Ok(())
}

/// 开服但不让它自己走拍。出生点周围 `radius` 个区块常驻。
fn open(
    dir: &Path,
    radius: i32,
    threads: usize,
) -> Result<std::sync::Arc<AuthorityService>, String> {
    let origin = [ChunkPos::new(0, 0, 0)].into();
    let grants = AuthorityGrants::for_owner(&[0; 32], "state_check", origin)
        .map_err(|e| format!("{e:#}"))?;
    let mut config = AuthorityConfig::from_saved(dir, grants);
    config.spawn_load_radius = u8::try_from(radius).map_err(|e| e.to_string())?;
    config.thread_mode = Some(ThreadMode::Manual {
        sim: threads,
        chunks: 2,
    });
    AuthorityService::open(config).map_err(|e| format!("打不开存档：{e:#}"))
}

/// 用 `pace` 跑一遍，返回窗口里每个时刻的状态。
pub fn track(o: &Options, pace: Pace, window: Window) -> Result<Track, String> {
    let copy = Copy::new(&o.world)?;
    let service = open(&copy.0, o.radius, pace.threads)?;
    let out = run(&service, window);
    service.close();
    out
}

fn run(service: &AuthorityService, window: Window) -> Result<Track, String> {
    let (mut now, mut out) = (0, Track::new());
    let mut stop = window.from;
    loop {
        let beats = usize::try_from((stop - now) / BEAT_MS).map_err(|e| e.to_string())?;
        let states = service
            .stage(move |scene| {
                scene.beats(beats)?;
                scene.state_domains()
            })
            .map_err(|e| format!("{e:#}"))?;
        now = stop;
        out.push((now, states));
        if stop >= window.to {
            return Ok(out);
        }
        stop = (stop + window.every).min(window.to);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paces_are_checked() {
        assert_eq!(pace("4"), Some(Pace { threads: 4 }));
        assert!(["0", "a", "300", "60x4"].iter().all(|p| pace(p).is_none()));
    }
}
